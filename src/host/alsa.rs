use crate::{
    traits,
    CpalResult,
};

use alsa::device_name::HintIter;

mod stream;
mod device;

use stream;
use device;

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

    fn create_duplex_stream(
        &self,
        peer    : Option<Self::Peer>,
        topology: crate::config::TopologyConfig,
        config  : crate::config::StreamConfig,
        data_cb : impl FnMut(&[&[u8]], &mut [&mut [u8]], &crate::CallbackInfo) + Send + 'static,
        error_cb: impl FnMut(crate::CpalError) + Send + 'static
    ) -> CpalResult<Self::Stream>
    {
        todo!()
    }
}

impl traits::DefaultPeers for Host {
    fn default_sink  (&self) -> CpalResult<Self::Sink  > { Ok(device::default_device()) }
    fn default_source(&self) -> CpalResult<Self::Source> { Ok(device::default_device()) }
}