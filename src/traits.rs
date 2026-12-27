use crate::config::spec::TopologySpec;
use crate::{CallbackInfo, StreamConfig, CpalError, CpalResult, Direction, StreamInstant, Topology};

pub trait Host: Sized {
    type Stream: Stream;
    type Peer: Peer;

    fn new() -> CpalResult<Self>;

    fn peers(&self, filter: Option<Direction>) -> CpalResult<Vec<Self::Peer>>;
    // todo: peer_by_id
    fn default_peer(&self, direction: Direction) -> CpalResult<Self::Peer>;

    fn create_stream_raw(
        &self,
        peer    : Option<Self::Peer>,
        topology: Topology,
        config  : StreamConfig,
        data_cb : impl FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static,
        error_cb: impl FnMut(CpalError) + Send + 'static
    ) -> CpalResult<Self::Stream>;
}

pub trait Suspend: Host {
    fn suspend(&self) -> CpalResult<()>;
    fn resume(&self) -> CpalResult<()>;
}

pub trait Peer {
    // todo: id, description, SR, chunk_size, hints
    fn topology(&self) -> CpalResult<TopologySpec>;
}

pub trait Stream {
    fn now(&mut self) -> CpalResult<StreamInstant>;
}

pub trait Pause: Stream {
    fn start(&mut self) -> CpalResult<()>;
    fn pause(&mut self) -> CpalResult<()>;
}

pub trait Drain: Pause {
    fn drain(&mut self) -> CpalResult<()>;
}