mod driver;
mod utils;

use std::num::NonZeroU16;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use anyhow::anyhow;
use azo::driver::Metadata;
use azo::dto::ChannelId;
use tap::{Pipe, TryConv};

use crate::config::DataLayout::Planar;
use crate::config::{ClientConfig, Topology};
use crate::config::spec::{EndpointSpec, MultiChannelSpec, TopologySpec};
use crate::sample::Format;
use crate::{CallbackInfo, CpalResult, Direction, StreamInstant, data_cb_type, error_cb_type, traits};

use self::driver::FriendlyHandle;
use self::driver::callbacks::{Slices, Callbacks};

#[derive(Debug)]
pub struct Host(Arc<driver::Factory>);

impl traits::Host for Host {
	type Device = Device;
	type Client = Client;


	fn new() -> CpalResult<Self> {
		driver::Factory::new()
    		.pipe(Arc::new)
			.pipe(Self)
			.pipe(Ok)
	}

	fn devices(&self, _filter: Option<Direction>) -> CpalResult<Vec<Self::Device>> {
		Metadata
			::enumerate()?
			.into_iter()
			.map(|metadata| Device {
				metadata,
				factory: Arc::clone(&self.0)
			})
			.collect::<Vec<_>>()
			.pipe(Ok)
		
	}

	fn default_device(&self, _direction: Direction) -> CpalResult<Self::Device> {
		Err(anyhow!("ASIO does not have any notion of 'default' devices"))
	}

	fn create_client_raw(
		&self,
		device  : Option<Self::Device>,
		topology: Topology,
		config  : ClientConfig,
		data_cb : data_cb_type!(),
		error_cb: error_cb_type!()
	) -> CpalResult<Self::Client> {
		let driver = device
			.ok_or(anyhow!("ASIO does not support disconnected clients"))?
			.driver()?;
		
		// todo: validate topology
		
		if let Some(sample_rate) = config.sample_rate {
			driver.set_sample_rate(sample_rate)?;
		}

		let chunk_size =
			if let Some(requested) = config.chunk_size {
				requested
			} else {
				driver.buffer_size()?.preferred as _
			};
		
		let (callbacks, context) = Callbacks::new(data_cb, error_cb);
		
		let (cap, ren) = topology.channel_counts();
		
		let capture_ids = (0..cap).map(|i| ChannelId { index: i as _, input: true  });
		let render_ids  = (0..ren).map(|i| ChannelId { index: i as _, input: false });
		let channel_ids = capture_ids.chain(render_ids);
		
		// SAFETY:
        // `Callbacks` is pinned, and kept alive until the buffers got disposed.
        // (see the `Drop` implementation of `Client`)
        let buf_ptrs = unsafe { driver.create_buffers(channel_ids, chunk_size as _, callbacks.fn_pointers())? };

		context.lock().set_slices(Slices::new(buf_ptrs, cap, chunk_size, topology));
		
		Ok(Client { driver, _callbacks: callbacks })
	}
}

#[derive(Debug)]
pub struct Device {
	metadata: Metadata,
	factory: Arc<driver::Factory>,
}

impl Device {
	fn driver(&self) -> CpalResult<Arc<FriendlyHandle>> {
		self.factory.get_driver(&self.metadata.clsid)
	}
}

impl traits::Device for Device {
	fn topology(&self) -> CpalResult<TopologySpec> {
		let driver = self.driver()?;
		
		let channel_counts = driver.channel_counts()?;
        
        let get_ep_spec = |channel_count: i32, input: bool| -> CpalResult<Option<EndpointSpec>> {
			if channel_count == 0 {
				return Ok(None);
			}

			EndpointSpec {
				sample_formats: driver
					.channel_info(ChannelId { input, index: 0 })? // Assume all channels to use the same format since anything else is unrepresentable with cpal's current API
					.sample_type
					.try_conv::<Format>()?
					.pipe(|format| vec![format]),
				multi_channel: (channel_count > 1)
					.then_some(MultiChannelSpec {
						additional_channels: NonZeroU16::new(channel_count as u16 - 1).unwrap(),
						data_layouts: Planar.into(),
					}),
			}
			.pipe(Some)
			.pipe(Ok)
		};

		TopologySpec {
			capture: get_ep_spec(channel_counts.in_, true)?,
			render : get_ep_spec(channel_counts.out, false)?
		}
        .pipe(Ok)
	}
}

#[derive(Debug)]
pub struct Client {
	driver    : Arc<FriendlyHandle>,
	_callbacks: Pin<Box<Callbacks>>
}

impl traits::Client for Client {
	fn start(&mut self) -> CpalResult<()> {
		self.driver.start()
	}

	fn pause(&mut self) -> CpalResult<()> {
		self.driver.stop()
	}

	fn stop(&mut self, _timeout: Option<Duration>) -> CpalResult<()> {
		todo!()
	}

	fn now(&mut self) -> CpalResult<StreamInstant> {
		todo!()
	}
}

impl Drop for Client {
	fn drop(&mut self) {
		_ = self.driver.dispose_buffers();
	}
}