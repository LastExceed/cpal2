mod utils;

use anyhow::bail;
use parking_lot::Mutex;
use pipewire::registry::Listener;
use pipewire::types::ObjectType;
use crate::{CallbackInfo, CpalError, CpalResult, Direction as CpalDirection, StreamInstant, traits, todo2};
use crate::config::{StreamConfig, Topology};
use crate::config::DataLayout::{Interleaved, Planar};
use crate::config::spec::TopologySpec;
use crate::utils::PreAlloc;
use crate::utils::SendSync;
use pipewire::context::ContextRc;
use pipewire::core::CoreRc;
use pipewire::properties::PropertiesBox;
use pipewire::spa::pod::Pod;
use pipewire::spa::utils::Direction as PwDirection;
use pipewire::stream::{StreamFlags, StreamListener, StreamRc};
use pipewire::thread_loop::ThreadLoopRc;
use std::collections::HashMap;
use std::ops::Deref;
use std::str::FromStr;
use std::sync::Arc;
use tap::Pipe;

struct Node {
	name: String,
	media_class: MediaClass
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum MediaClass {
	Sink,
	Source,
	Duplex,
	StreamOut,
	StreamIn
}

impl FromStr for MediaClass {
	type Err = ();

	fn from_str(s: &str) -> Result<Self, Self::Err> {
		match s {
			"Audio/Sink" => Self::Sink,
			"Audio/Source" => Self::Source,
			"Audio/Duplex" => Self::Duplex,
			"Stream/Output/Audio" => Self::StreamOut,
			"Stream/Input/Audio" => Self::StreamIn,
			_ => return Err(()),
		}.pipe(Ok)
	}
}

pub struct Host {
	thread_loop: Arc<SendSync<ThreadLoopRc>>,
	registry_listener: Listener,
	nodes: Arc<Mutex<HashMap<u32, Node>>>,
	core: SendSync<CoreRc>
}

impl traits::Host for Host {
	type Device = Device;
	type Stream = Stream;

	fn new() -> CpalResult<Self> {
		pipewire::init(); // no-op when already initialized
		let thread_loop = unsafe { ThreadLoopRc::new(None, None)? };
		let context = ContextRc::new(&thread_loop, None)?;
    	let core = context.connect_rc(None)?;
		
		let mut nodes = HashMap::<u32, Node>
			::new()
			.pipe(Mutex::new)
			.pipe(Arc::new);
		let nodes2 = Arc::clone(&nodes);
		let nodes3 = Arc::clone(&nodes);
			
		let listener = core
			.get_registry()?
			.add_listener_local()
			.global(move |glob_obj| {
				if glob_obj.type_ != ObjectType::Node {
					return;
				}
				
				let Some(props) = glob_obj.props           else { return; };
				let Some(name ) = props.get("node.name")   else { return; };
				let Some(class) = props.get("media.class") else { return; };
				let   Ok(class) = class.parse()            else { return; };
				
				let node = Node {
					name: name.to_owned(),
					media_class: class
				};
				
				nodes2.lock().insert(glob_obj.id, node);
			})
			.global_remove(move |id| {
				nodes3.lock().remove(&id);
			})
			.register();
		
		Self {
			thread_loop: thread_loop.pipe(SendSync).pipe(Arc::new),
			registry_listener: listener,
			nodes,
			core: SendSync(core)
		}
		.pipe(Ok)
	}

	fn devices(&self, _filter: Option<CpalDirection>) -> CpalResult<Vec<Self::Device>> {
		todo!()
	}

	fn default_device(&self, _direction: CpalDirection) -> CpalResult<Self::Device> {
		todo!()
	}

	fn create_stream_raw(
		&self,
		_device    : Option<Self::Device>,
		topology   : Topology,
		config     : StreamConfig,
		mut data_cb: impl FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static,
		_error_cb  : impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Self::Stream> {
		let (is_input, flow_config) = match topology {
			Topology { input: Some(_  ), output: Some(_  ) } => bail!("Pipewire is not duplex capable"),
			Topology { input: Some(in_), output: None      } => (true , in_),
			Topology { input: None     , output: Some(out) } => (false, out),
			Topology { input: None     , output: None      } => bail!("Pipewire does not support phantom streams"),
		};
		
		let n_channels = flow_config.channel_count().get() as _;
		let (frame_width, n_lanes) = match flow_config.data_layout() {
			Some(Interleaved) => (n_channels, 1),
			Some(Planar)      => (1, n_channels),
			None              => (1, 1)
		};
		let frame_size = frame_width * flow_config.sample_format.align();
		let pre_alloc  = PreAlloc::new(n_lanes);
		
		let _guard   = self.thread_loop.lock();
		let stream   = StreamRc::new(self.core.deref().clone(), todo2("stream name"), PropertiesBox::default())?;
		let listener = stream
			.add_local_listener()
			.process(move |stream, &mut ()| {
				let mut buffer = stream.dequeue_buffer().unwrap();
				let     datas  = buffer.datas_mut();
				
				if is_input {
					let mut vec = Vec::with_capacity_in(n_lanes, &pre_alloc);
					
					for data in datas {
						let size = data.chunk().size() as usize;
						vec.push(&data.data().unwrap()[..size]);
					}
					
					data_cb(&vec, &mut [], todo2("cbi"));
				} else {
					let mut vec = Vec::with_capacity_in(n_lanes, &pre_alloc);
					
					for data in datas {
						utils::configure_output_stream_chunk(data, frame_size);
						vec.push(data.data().unwrap());
					}
					
					data_cb(&[], &mut vec, todo2("cbi"));
				}
			})
			.register()?;
		
		let bytes = utils::make_stream_params(&flow_config, config.sample_rate);
		let param = Pod::from_bytes(&bytes).unwrap();
		
		stream.connect(
			if is_input { PwDirection::Input } else { PwDirection::Output },
			None,
			StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS | StreamFlags::RT_PROCESS,
			&mut [param],
		)?;

		Stream {
			thread_loop: Arc::clone(&self.thread_loop),
			stream     : SendSync(stream),
			_listener  : SendSync(listener),
		}
		.pipe(Ok)
	}
}

pub struct Device {
	
}

impl traits::Device for Device {
	fn topology(&self) -> CpalResult<TopologySpec> {
		TopologySpec {
			input: None,
			output: None,
		}
		.pipe(Ok)
	}
}

pub struct Stream {
	thread_loop: Arc<SendSync<ThreadLoopRc>>,
	stream: SendSync<StreamRc>,
	_listener: SendSync<StreamListener<()>>
}

impl traits::Stream for Stream {
	fn now(&mut self) -> CpalResult<StreamInstant> {
		todo!()
	}
}

impl traits::Pause for Stream {
	fn start(&mut self) -> CpalResult<()> {
		let _guard = self.thread_loop.lock();
		self.stream.set_active(true)?;
		Ok(())
	}

	fn pause(&mut self) -> CpalResult<()> {
		let _guard = self.thread_loop.lock();
		self.stream.set_active(false)?;
		Ok(())
	}
}