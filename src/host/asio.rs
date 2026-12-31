mod driver;
mod utils;

use std::num::NonZeroU16;
use std::pin::Pin;
use std::sync::Arc;

use anyhow::anyhow;
use azo::driver::Metadata;
use azo::dto::ChannelId;
use tap::{Conv, Pipe, TryConv};

use crate::config::DataLayout::Planar;
use crate::config::{StreamConfig, TopologyConfig};
use crate::config::spec::{FlowSpec, MultiChannelSpec, TopologySpec};
use crate::sample::Format;
use crate::time::Correlation;
use crate::{CpalResult, data_cb_type, error_cb_type, todo2, traits};

use self::driver::FriendlyHandle;
use self::driver::callbacks::{Slices, Callbacks};

#[derive(Debug)]
pub struct Host(Arc<driver::Factory>);

impl traits::Host for Host {
	type Stream = Stream;

	fn new() -> CpalResult<Self> {
		driver::Factory::new()
    		.pipe(Arc::new)
			.pipe(Self)
			.pipe(Ok)
	}
}

impl traits::Duplex for Host {
	type Peer = Peer;

	fn peers(&self) -> CpalResult<Vec<Self::Peer>> {
		Metadata
			::enumerate()?
			.into_iter()
			.map(|metadata| Peer {
				metadata,
				factory: Arc::clone(&self.0)
			})
			.collect::<Vec<_>>()
			.pipe(Ok)
		
	}

	fn create_duplex_stream(
		&self,
		peer    : Option<Self::Peer>,
		topology: TopologyConfig,
		config  : StreamConfig,
		data_cb : data_cb_type!(),
		error_cb: error_cb_type!()
	) -> CpalResult<Self::Stream> {
		let driver = peer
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
pub struct Peer {
	metadata: Metadata,
	factory: Arc<driver::Factory>,
}

impl Peer {
	fn driver(&self) -> CpalResult<Arc<FriendlyHandle>> {
		self.factory.get_driver(&self.metadata.clsid)
	}
}

impl traits::Topology for Peer {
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
			input : get_ep_spec(channel_counts.in_, true )?,
			output: get_ep_spec(channel_counts.out, false)?,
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
	fn now(&mut self) -> CpalResult<Correlation> {
		self.driver
			.sample_position()?
			.conv::<Correlation>()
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