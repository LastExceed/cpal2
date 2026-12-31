use crate::{
    CpalResult,
    config::{
        StreamConfig,
        FlowConfig,
        DataLayout,
    },
    data_cb_type,
    error_cb_type,
    traits,
};

use anyhow::bail;

use alsa::device_name::HintIter;

mod stream;
mod device;
mod format;

pub struct Host {}

impl traits::Host for Host {
    type Stream = stream::Stream;
    
    fn new() -> CpalResult<Self> {
        Ok(Self {})
    }
}

impl traits::Duplex for Host {
    type Peer = device::Device;

    fn peers(&self) -> CpalResult<Vec<Self::Peer>> {
        let mut peers = Vec::new();
        let mut seen = std::collections::HashSet::new();

        let hints = HintIter::new_str(None, "pcm")?;

        for hint in hints {
            let alsa::device_name::Hint { name, desc: _, direction } = hint;

            let Some(pcm_name) = name else {
                continue;
            };

            if pcm_name.is_empty() {
                continue;
            }

            // name-based dedup, different hints can hint at the same PCM device
            if !seen.insert(pcm_name.clone()) {
                continue;
            }

            // https://alsa-project.org/alsa-doc/alsa-lib/group___hint.html#:~:text=(%22Input%22%20or%20%22Output%22)%2C%20NULL%20means%20both
            // None = duplex
            // Some(Direction::Playback)
            // Some(Direction::Capture)
            let peer = device::Device::new(pcm_name, direction);

            peers.push(peer);
        }

        Ok(peers)
    }

    fn create_duplex_stream(
        &self,
        peer    : Option<Self::Peer>,
        topology: crate::config::TopologyConfig,
        config  : crate::config::StreamConfig,
        data_cb :  data_cb_type!(),
        error_cb: error_cb_type!(),
    ) -> CpalResult<Self::Stream>
    {
        let Some(device) = peer else {
            bail!("ALSA does not support disconnected streams")
        };

        if topology.input.is_none() && topology.output.is_none() {
            bail!("ALSA does not support phantom streams")
        };

        if topology.input .is_some_and(|flow_config| flow_config.data_layout() == Some(DataLayout::Planar))
        || topology.output.is_some_and(|flow_config| flow_config.data_layout() == Some(DataLayout::Planar)) {
            bail!("The ALSA host currently doesn't support planar buffers")
        }

        fn configure_handle(handle: &alsa::PCM, flow_config: &FlowConfig, stream_config: &StreamConfig) -> CpalResult<()> {
            let hwp = alsa::pcm::HwParams::any(handle)?;
            if let Some(data_layout) = flow_config.data_layout() { // multi-channel stream (on this dir)
                hwp.set_access(format::alsa_access_from_data_layout(data_layout))?;
            }
            hwp.set_channels(flow_config.channel_count().get() as u32)?;
            
            if let Some(sample_rate) = stream_config.sample_rate {
                hwp.set_rate(sample_rate, alsa::ValueOr::Nearest)?;
            };
            hwp.set_format(format::alsa_from_sample_format(flow_config.sample_format)?)?;
            if let Some(period_size) = stream_config.chunk_size {
                hwp.set_period_size_near(period_size as alsa::pcm::Frames, alsa::ValueOr::Nearest)?;
            };

            handle.hw_params(&hwp)?;
            drop(hwp);
            {
                let swp = handle.sw_params_current()?;
                swp.set_start_threshold(alsa::pcm::Frames::MAX)?; // stops it from auto starting, only an explicit start() can begin it now
                handle.sw_params(&swp)?;
            }
            Ok(())
        }

        // ALSA PCM handles are simplex. A duplex stream is simply two handles opened on the same PCM, linked
        let capture_handle = if let Some(flow_config) = topology.input {
            let pcm = alsa::PCM::new(&device.pcm_name, alsa::Direction::Capture, false)?;
            configure_handle(&pcm, &flow_config, &config)?;
            Some(pcm)
        } else {
            None
        };
        // copypaste of above
        let playback_handle = if let Some(flow_config) = topology.output {
            let pcm = alsa::PCM::new(&device.pcm_name, alsa::Direction::Playback, false)?;
            configure_handle(&pcm, &flow_config, &config)?;
            Some(pcm)
        } else {
            None
        };

        // put both handles into PREPARED mode
        if let Some(h) = &capture_handle  { h.prepare()?; };
        if let Some(h) = &playback_handle { h.prepare()?; };

        // if duplex, ensure they are linked in true-duplex rather than full-duplex
        if let (Some(capture), Some(playback)) = (&capture_handle, &playback_handle) {
            capture.link(playback)?;
        }
        
        // Hand off the handles (tongue twister) to the worker thread which runs the IO
        stream::Stream::spawn(capture_handle, playback_handle, data_cb, error_cb)
    }
}

impl traits::DefaultPeers for Host {
    fn default_sink  (&self) -> CpalResult<Self::Sink  > { Ok(device::default_device()) }
    fn default_source(&self) -> CpalResult<Self::Source> { Ok(device::default_device()) }
}