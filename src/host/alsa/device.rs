const DEFAULT_DEVICE: &str = "default";
const DOUBLE_PERIODS: alsa::pcm::Frames = 2;

pub struct Device {
    pcm_name: String,
    /// None = duplex
    dir: Option<alsa::Direction>,
}

impl Device {
    pub(super) fn new(pcm_name: String, dir: Option<alsa::Direction>) -> Self {
        Self {
            pcm_name,
            dir,
        }
    }
}