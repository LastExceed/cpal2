#![allow(dead_code, reason = "template")]

use crate::config::spec::TopologySpec;
use crate::config::{StreamConfig, Topology};
use crate::{CallbackInfo, CpalError, CpalResult, Direction, StreamInstant, traits};

pub struct Host;

impl traits::Host for Host {
	type Device = Device;
	type Stream = Stream;


	fn new() -> CpalResult<Self> {
		todo!()
	}

	fn devices(&self, _filter: Option<Direction>) -> CpalResult<Vec<Self::Device>> {
		todo!()
	}

	fn default_device(&self, _direction: Direction) -> CpalResult<Self::Device> {
		todo!()
	}

	fn create_stream_raw(
		&self,
		_device  : Option<Self::Device>,
		_topology: Topology,
		_config  : StreamConfig,
		_data_cb : impl FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static,
		_error_cb: impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Self::Stream> {
		todo!()
	}
}

impl traits::Suspend for Host {
	fn suspend(&self) -> CpalResult<()> {
		todo!()
	}

	fn resume(&self) -> CpalResult<()> {
		todo!()
	}
}

pub struct Device {
	
}

impl traits::Device for Device {
	fn topology(&self) -> CpalResult<TopologySpec> {
		todo!()
	}
}

pub struct Stream {
	
}

impl traits::Stream for Stream {
	fn now(&mut self) -> CpalResult<StreamInstant> {
		todo!()
	}
}

impl traits::Pause for Stream {
	fn start(&mut self) -> CpalResult<()> {
		todo!()
	}

	fn pause(&mut self) -> CpalResult<()> {
		todo!()
	}
}

impl traits::Drain for Stream {
	fn drain(&mut self) -> CpalResult<()> {
		todo!()
	}
}