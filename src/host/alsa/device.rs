use crate::traits::Topology;

const DEFAULT_DEVICE_NAME: &str = "default";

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
    fn topology(&self) -> crate::CpalResult<crate::config::spec::TopologySpec> {
        todo!()
    }
}

/// The 'default' device is a virtual ALSA device which redirects to whatever configured default under the hood.
/// There is no way to know it's capabilities without probing it, so assume it's Duplex capable.
pub fn default_device() -> Device {
    Device::new(DEFAULT_DEVICE_NAME.into(), None)
}