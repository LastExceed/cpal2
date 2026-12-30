use crate::{
    traits,
    CpalResult,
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
            let alsa::device_name::Hint { name, desc, direction } = hint;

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

    
//     fn create_duplex_stream(
//         &self,
//         peer    : Option<Self::Peer>,
//         topology: crate::config::TopologyConfig,
//         config  : crate::config::StreamConfig,
//         data_cb : impl FnMut(&[&[u8]], &mut [&mut [u8]], &crate::CallbackInfo) + Send + 'static,
//         error_cb: impl FnMut(crate::CpalError) + Send + 'static
//     ) -> CpalResult<Self::Stream>
//     {
//         let Some(device) = peer else {
//             bail!("ALSA does not support disconnected streams")
//         };

//         if topology.input.is_none() && topology.output.is_none() {
//             bail!("ALSA does not support phantom streams")
//         };

//         // ALSA PCM handles are simplex. A duplex stream is simply two handles opened on the same PCM, linked
//         let playback = alsa::PCM::new(&device.pcm_name, alsa::Direction::Playback, false)?;
//         let capture  = alsa::PCM::new(&device.pcm_name, alsa::Direction::Capture,  false)?;

//         // Ensure both handles are configured identically
//         for pcm in [&playback, &capture] {
//             let hwp = HwParams::any(pcm)?;
//             hwp.set_access(alsa::pcm::Access::RWInterleaved)?; // [TODO] allow differentiation once `StreamConfig` gains `access_mode`
//             hwp.set_channels(topology.channels as u32)?;
//             hwp.set_rate(config.sample_rate, alsa::ValueOr::Nearest)?;
//             hwp.set_format(Format::s16())?; // TODO: map from topology.sample_format
//             hwp.set_period_size_near(config.period_size as alsa::pcm::Frames, alsa::ValueOr::Nearest)?;
//             pcm.hw_params(&hwp)?;
//         }

//         // put both handles into PREPARED mode
//         playback.prepare()?;
//         capture .prepare()?;

//         // Hand off the handles (tongue twister) to the worker thread which runs the IO
//         stream::Stream::spawn(playback, capture, topology, config, data_cb, error_cb)
//     }
// }
    fn create_duplex_stream(
        &self,
        peer    : Option<Self::Peer>,
        topology: crate::config::TopologyConfig,
        config  : crate::config::StreamConfig,
        data_cb : impl FnMut(&[&[u8]], &mut [&mut [u8]], &crate::CallbackInfo) + Send + 'static,
        error_cb: impl FnMut(crate::CpalError) + Send + 'static
    ) -> CpalResult<Self::Stream>
    {
        let Some(device) = peer else {
            bail!("ALSA does not support disconnected streams")
        };

        if topology.input.is_none() && topology.output.is_none() {
            bail!("ALSA does not support phantom streams")
        };

        // ALSA PCM handles are simplex. A duplex stream is simply two handles opened on the same PCM, linked
        let playback_handle = if let Some(flow_config) = topology.output {
            let pcm = alsa::PCM::new(&device.pcm_name, alsa::Direction::Playback, false)?;
            let hwp = alsa::pcm::HwParams::any(&pcm)?;
            hwp.set_access(alsa::pcm::Access::RWInterleaved)?; // [TODO] allow differentiation once `StreamConfig` gains `access_mode`
            hwp.set_channels(flow_config.channel_count().get() as u32)?;
            
            if let Some(sample_rate) = config.sample_rate {
                hwp.set_rate(sample_rate, alsa::ValueOr::Nearest)?;
            };
            hwp.set_format(format::alsa_from_sample_format(flow_config.sample_format))?;
            hwp.set_period_size_near(config.period_size as alsa::pcm::Frames, alsa::ValueOr::Nearest)?;
            pcm.hw_params(&hwp)?;

            Some(pcm)
        } else {
            None
        };
        let capture_handle  = if topology.input.is_some() {
            let pcm = alsa::PCM::new(&device.pcm_name, alsa::Direction::Capture,  false)?;
            let hwp = HwParams::any(pcm)?;
            hwp.set_access(alsa::pcm::Access::RWInterleaved)?; // [TODO] allow differentiation once `StreamConfig` gains `access_mode`
            hwp.set_channels(topology.channels as u32)?;
            hwp.set_rate(config.sample_rate, alsa::ValueOr::Nearest)?;
            hwp.set_format(Format::s16())?; // TODO: map from topology.sample_format
            hwp.set_period_size_near(config.period_size as alsa::pcm::Frames, alsa::ValueOr::Nearest)?;
            pcm.hw_params(&hwp)?;

            Some(pcm)
        } else {
            None
        };

        // put both handles into PREPARED mode
        playback.prepare()?;
        capture .prepare()?;

        // Hand off the handles (tongue twister) to the worker thread which runs the IO
        stream::Stream::spawn(playback, capture, topology, config, data_cb, error_cb)
    }
}

impl traits::DefaultPeers for Host {
    fn default_sink  (&self) -> CpalResult<Self::Sink  > { Ok(device::default_device()) }
    fn default_source(&self) -> CpalResult<Self::Source> { Ok(device::default_device()) }
}