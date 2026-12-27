mod driver;
mod utils;

use std::num::NonZeroU16;
use std::pin::Pin;
use std::sync::Arc;

use anyhow::anyhow;
use azo::driver::Metadata;
use azo::dto::ChannelId;
use tap::{Pipe, TryConv};

use crate::config::DataLayout::Planar;
use crate::config::{StreamConfig, Topology};
use crate::config::spec::{FlowSpec, MultiChannelSpec, TopologySpec};
use crate::sample::Format;
use crate::{CpalResult, Direction, StreamInstant, data_cb_type, error_cb_type, todo2, traits};

use self::driver::FriendlyHandle;
use self::driver::callbacks::{Slices, Callbacks};

#[derive(Debug)]
pub struct Host(Arc<driver::Factory>);

impl traits::Host for Host {
	type Device = Device;
	type Stream = Stream;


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

	fn create_stream_raw(
		&self,
		device  : Option<Self::Device>,
		topology: Topology,
		config  : StreamConfig,
		data_cb : data_cb_type!(),
		error_cb: error_cb_type!()
	) -> CpalResult<Self::Stream> {
		let driver = device
			.ok_or(anyhow!("ASIO does not support disconnected streams"))?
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
		
		let (in_, out) = topology.channel_counts();
		
		let input_ids   = (0..in_).map(|i| ChannelId { index: i as _, input: true  });
		let output_ids  = (0..out).map(|i| ChannelId { index: i as _, input: false });
		let channel_ids = input_ids.chain(output_ids);
		
		// SAFETY:
        // `Callbacks` is pinned, and kept alive until the buffers got disposed.
        // (see the `Drop` implementation of `Stream`)
        let buf_ptrs = unsafe { driver.create_buffers(channel_ids, chunk_size as _, callbacks.fn_pointers())? };

		context.lock().set_slices(Slices::new(buf_ptrs, in_, chunk_size, topology));
		
		Ok(Stream { driver, _callbacks: callbacks })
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
        
        let get_ep_spec = |channel_count: i32, input: bool| -> CpalResult<Option<FlowSpec>> {
			if channel_count == 0 {
				return Ok(None);
			}

			FlowSpec {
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
			input: get_ep_spec(channel_counts.in_, true)?,
			output : get_ep_spec(channel_counts.out, false)?
		}
        .pipe(Ok)
	}
}

#[derive(Debug)]
pub struct Stream {
	driver    : Arc<FriendlyHandle>,
	_callbacks: Pin<Box<Callbacks>>
}

impl traits::Stream for Stream {
	fn now(&mut self) -> CpalResult<StreamInstant> {
		self.driver
			.sample_position()?
			.pipe(|_| todo2::<StreamInstant>(""))
			.pipe(Ok)
	}
}

impl traits::Pause for Stream {
	fn start(&mut self) -> CpalResult<()> {
		self.driver.start()
	}

	fn pause(&mut self) -> CpalResult<()> {
		self.driver.stop()
	}
}

impl Drop for Stream {
	fn drop(&mut self) {
		_ = self.driver.dispose_buffers();
	}
}