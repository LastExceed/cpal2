use crate::config::spec::TopologySpec;
use crate::{CallbackInfo, ClientConfig, CpalError, CpalResult, Direction, Duration, StreamInstant, Topology};

pub trait Host: Sized {
    type Client: Client;
    type Device: Device;

    fn new() -> CpalResult<Self>;

    fn devices(&self, filter: Option<Direction>) -> CpalResult<Vec<Self::Device>>;
    // todo: device_by_id
    fn default_device(&self, direction: Direction) -> CpalResult<Self::Device>;

    fn create_client_raw(
        &self,
        device  : Option<Self::Device>,
        topology: Topology,
        config  : ClientConfig,
        data_cb : impl FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static,
        error_cb: impl FnMut(CpalError) + Send + 'static
    ) -> CpalResult<Self::Client>;
}

pub trait Device {
    // todo: id, desription, SR, chunk_size, hints
    fn topology(&self) -> CpalResult<TopologySpec>;
}

pub trait Client {
    fn start(&mut self) -> CpalResult<()>;
    fn pause(&mut self) -> CpalResult<()>;
    fn stop(&mut self, timeout: Option<Duration>) -> CpalResult<()>;
    fn now(&mut self) -> CpalResult<StreamInstant>;
}