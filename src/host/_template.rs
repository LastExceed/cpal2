use std::time::Duration;

use crate::config::{ClientConfig, Topology};
use crate::config::spec::ClientSpec;
use crate::device_description::DeviceDescription;
use crate::{CallbackInfo, CpalError, CpalResult, DeviceId, Direction, StreamInstant, traits};

pub struct Host;

impl traits::Host for Host {
	type Device = Device;
	type Client = Client;


	fn new() -> CpalResult<Self> {
		todo!()
	}

	fn devices(&self) -> CpalResult<Vec<Self::Device>> {
		todo!()
	}

	fn device_by_id(&self, id: &DeviceId) -> CpalResult<Self::Device> {
		todo!()
	}

	fn default_device(&self, direction: Direction) -> CpalResult<Self::Device> {
		todo!()
	}

	fn create_client_raw(
		&self,
		device  : Option<Self::Device>,
		topology: Topology,
		config  : ClientConfig,
		data_cb : impl FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static,
		error_cb: impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Self::Client> {
		todo!()
	}
}

pub struct Device {
	
}

impl traits::Device for Device {
	fn supports_direction(&self, direction: Direction) -> bool {
		todo!()
	}

	fn description(&self) -> CpalResult<DeviceDescription> {
		todo!()
	}

	fn id(&self) -> CpalResult<DeviceId> {
		todo!()
	}

	fn client_spec(&self) -> CpalResult<ClientSpec> {
		todo!()
	}

	fn default_config(&self) -> CpalResult<(Topology, ClientConfig)> {
		todo!()
	}
}

pub struct Client {
	
}

impl traits::Client for Client {
	fn start(&mut self) -> CpalResult<()> {
		todo!()
	}

	fn pause(&mut self) -> CpalResult<()> {
		todo!()
	}

	fn stop(&mut self, timeout: Option<Duration>) -> CpalResult<()> {
		todo!()
	}

	fn now(&mut self) -> CpalResult<StreamInstant> {
		todo!()
	}
}