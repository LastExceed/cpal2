mod utils;

use parking_lot::Mutex;
use pipewire::registry::Listener;
use pipewire::spa::buffer::Data;
use pipewire::types::ObjectType;
use crate::{CallbackInfo, CpalError, CpalResult, StreamInstant, traits, todo2};
use crate::config::{FlowConfig, StreamConfig};
use crate::config::DataLayout::{Interleaved, Planar};
use crate::config::spec::FlowSpec;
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
	_name: String,
	_media_class: MediaClass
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
	_registry_listener: Listener,
	_nodes: Arc<Mutex<HashMap<u32, Node>>>,
	core: SendSync<CoreRc>
}

impl Host {
	fn create_stream(
		&self,
		direction  : PwDirection,
		peer       : Option<()>,
		flow_config: Option<FlowConfig>,
		config     : StreamConfig,
		mut proc_cb: impl FnMut(&mut [Data], &PreAlloc, usize) + 'static
	) -> CpalResult<Stream> {
		let Some(flow_config) = flow_config
		else {
			todo!("check if pipewire supports phantom streams")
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
				proc_cb(datas, &pre_alloc, frame_size);
			})
			.register()?;
		
		let bytes = utils::make_stream_params(&flow_config, config.sample_rate);
		let param = Pod::from_bytes(&bytes).unwrap();
		
		let mut stream_flags = StreamFlags::MAP_BUFFERS | StreamFlags::RT_PROCESS;
		if peer.is_some() {
			// todo: set target
			stream_flags |= StreamFlags::AUTOCONNECT;
		}

		stream.connect(direction, None, stream_flags, &mut [param])?;

		Stream {
			thread_loop: Arc::clone(&self.thread_loop),
			stream     : SendSync(stream),
			_listener  : SendSync(listener),
		}
		.pipe(Ok)
	}
}

impl traits::Host for Host {
	type Stream = Stream;

	fn new() -> CpalResult<Self> {
		pipewire::init(); // no-op when already initialized
		let thread_loop = unsafe { ThreadLoopRc::new(None, None)? };
		let context = ContextRc::new(&thread_loop, None)?;
    	let core = context.connect_rc(None)?;
		
		let nodes = HashMap::<u32, Node>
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
					_name: name.to_owned(),
					_media_class: class
				};
				
				nodes2.lock().insert(glob_obj.id, node);
			})
			.global_remove(move |id| {
				nodes3.lock().remove(&id);
			})
			.register();
		
		Self {
			thread_loop: thread_loop.pipe(SendSync).pipe(Arc::new),
			_registry_listener: listener,
			_nodes: nodes,
			core: SendSync(core)
		}
		.pipe(Ok)
	}
}

impl traits::Simplex for Host {
	type Source = Peer;
	type Sink = Peer;

	fn sources(&self) -> CpalResult<Vec<Self::Source>> {
		todo!()
	}
	
	fn sinks(&self) -> CpalResult<Vec<Self::Sink>> {
		todo!()
	}
	
	fn create_input_stream(
			&self,
			_peer      : Option<Self::Source>,
			flow_cfg   : Option<crate::config::FlowConfig>,
			config     : StreamConfig,
			mut data_cb: impl FnMut(&[&[u8]], &CallbackInfo) + Send + 'static,
			_error_cb  : impl FnMut(CpalError) + Send + 'static
		) -> CpalResult<Self::Stream> {
			let proc_cb = move |datas: &mut [Data], alloc: &PreAlloc, _frame_size| {
				let mut vec = Vec::with_capacity_in(datas.len(), alloc);

				for data in datas {
					let size = data.chunk().size() as usize;
					vec.push(&data.data().unwrap()[..size]);
				}
				
				data_cb(&vec, todo2("cbi"));
			};

			self.create_stream(PwDirection::Input, todo2("peer"), flow_cfg, config, proc_cb)
		}
	
	fn create_output_stream(
			&self,
			_peer      : Option<Self::Sink>,
			flow_cfg   : Option<crate::config::FlowConfig>,
			config     : StreamConfig,
			mut data_cb: impl FnMut(&mut [&mut [u8]], &CallbackInfo) + Send + 'static,
			_error_cb  : impl FnMut(CpalError) + Send + 'static
		) -> CpalResult<Self::Stream> {
			let proc_cb = move |datas: &mut [Data], alloc: &PreAlloc, frame_size| {
				let mut vec = Vec::with_capacity_in(datas.len(), alloc);

				for data in datas {
					utils::configure_output_stream_chunk(data, frame_size);
					vec.push(data.data().unwrap());
				}
				
				data_cb(&mut vec, todo2("cbi"));
			};
			
			self.create_stream(PwDirection::Output, todo2("peer"), flow_cfg, config, proc_cb)
		}

	
}

pub struct Peer {
	
}

impl<const INPUT: bool> traits::Flow<INPUT> for Peer {
	fn flow(&self) -> CpalResult<Option<FlowSpec>> {
		todo!()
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