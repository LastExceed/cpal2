use crate::{
    traits::Topology,
    CpalResult,
    config::{
        spec::{
            MultiChannelSpec,
            TopologySpec,
            FlowSpec,
        },
        DataLayout,
    }
};

use super::format;
use enumset::EnumSet;
use std::num::NonZeroU16;

const DEFAULT_DEVICE_NAME: &str = "default";

#[derive(Debug)]
pub struct Device {
    pub pcm_name: String,
    /// None = duplex
    pub dir: Option<alsa::Direction>,
}

impl Device {
    pub(super) fn new(pcm_name: String, dir: Option<alsa::Direction>) -> Self {
        Self {
            pcm_name,
            dir,
        }
    }
}
impl Topology for Device {
    fn topology(&self) -> CpalResult<TopologySpec> {
        Ok(TopologySpec {
            input : flow_spec(&self.pcm_name, alsa::Direction::Capture )?,
            output: flow_spec(&self.pcm_name, alsa::Direction::Playback)?,
        })
    }
}

fn flow_spec(name: &str, direction: alsa::Direction) -> CpalResult<Option<FlowSpec>> {
    // fails on a busy device rather than just hanging (/blocking)
    let pcm = match alsa::PCM::new(name, direction, true) {
        Ok(pcm) => pcm,
        Err(e) if matches!(e.errno() as i32, libc::ENOENT | libc::ENODEV | libc::ENXIO | libc::EINVAL) => {
            return Ok(None);
        }
        Err(e) => return Err(e.into()),
    };
    let hwp = alsa::pcm::HwParams::any(&pcm)?;

    let sample_formats = format::SUPPORTED_FORMATS
        .iter()
        .copied()
        .filter(|&f| {
            format::alsa_from_sample_format(f).is_ok_and(|a| hwp.test_format(a).is_ok())
        })
        .collect();

    let mut data_layouts = EnumSet::empty();
    if hwp.test_access(alsa::pcm::Access::RWInterleaved   ).is_ok() { data_layouts.insert(DataLayout::Interleaved); }
    if hwp.test_access(alsa::pcm::Access::RWNonInterleaved).is_ok() { data_layouts.insert(DataLayout::Planar     ); }

    let max_channels = hwp.get_channels_max()? as u16;
    let multi_channel = NonZeroU16::new(max_channels.saturating_sub(1))
        .map(|additional_channels| MultiChannelSpec { additional_channels, data_layouts });

    Ok(Some(FlowSpec { sample_formats, multi_channel }))
}

/// The 'default' device is a virtual ALSA device which redirects to whatever configured default under the hood.
/// There is no way to know it's capabilities without probing it, so assume it's Duplex capable.
pub fn default_device() -> Device {
    Device::new(DEFAULT_DEVICE_NAME.into(), None)
}