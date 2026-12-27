use anyhow::bail;
use tap::Pipe;
use web_sys::wasm_bindgen::closure::Closure;
use web_sys::{AudioContext, AudioProcessingEvent};
use web_sys::wasm_bindgen::{JsCast, JsValue};

use crate::config::spec::TopologySpec;
use crate::config::{StreamConfig, Topology};
use crate::utils::PreAlloc;
use crate::{CallbackInfo, CpalError, CpalResult, Direction, StreamInstant, todo2, traits};

fn js_error(_js: JsValue) -> CpalError {
	todo!()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Host(AudioContext);

impl traits::Host for Host {
	type Device = Device;
	type Stream = Stream;

	fn new() -> CpalResult<Self> {
		AudioContext::new()
			.map(Self)
			.map_err(js_error)
	}

	fn devices(&self, _filter: Option<Direction>) -> CpalResult<Vec<Self::Device>> {
		todo!()
	}

	fn default_device(&self, _direction: Direction) -> CpalResult<Self::Device> {
		todo!()
	}

	fn create_client_raw(
		&self,
		device  : Option<Self::Device>,
		topology: Topology,
		config  : StreamConfig,
		mut data_cb: impl FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static,
		_error_cb: impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Self::Stream> {
		let (in_, out) = topology.channel_counts();
		if in_ != out {
			bail!("WebAudio requires an equal number of input and output channels");
		}
		 // 256, 512, 1024, 2048, 4096, 8192, 16384
		let node =
			config
			.chunk_size
			.map_or_else(
				| | self.0.create_script_processor(),
				|n| self.0.create_script_processor_with_buffer_size(n as _)
			)
			.map_err(js_error)?;
	
		if device.is_some() {
			node.connect_with_audio_node(&self.0.destination()).map_err(js_error)?;
		}
	
		node.set_channel_count(in_ as _);
		let buffer_size = node.buffer_size() as usize;
		
		let mut scratch_in  = vec![vec![0.0; buffer_size]; in_];
		let mut scratch_out = vec![vec![0.0; buffer_size]; out];
		let   pre_alloc_in  = PreAlloc::new(in_);
		let   pre_alloc_out = PreAlloc::new(out);
		
		let closure = Closure::<dyn FnMut(AudioProcessingEvent)>::own(move |event: AudioProcessingEvent| {
			let  input_buffer = event. input_buffer().unwrap();
			let output_buffer = event.output_buffer().unwrap();
			
			for (i, scratch) in scratch_in.iter_mut().enumerate() {
				input_buffer.copy_from_channel(scratch, i as _).unwrap();
			}

			data_cb(
				&    create_refs(&    scratch_in , &pre_alloc_in ),
				&mut create_muts(&mut scratch_out, &pre_alloc_out),
				todo2("cbi")
			);

			for (i, scratch) in scratch_out.iter_mut().enumerate() {
				output_buffer.copy_to_channel(scratch, i as _).unwrap();
			}
		});
		
		node.set_onaudioprocess(Some(closure.as_ref().unchecked_ref()));
		
		todo!()
	}
}

fn create_refs<'scratch, 'alloc>(scratch: &'scratch [Vec<f32>], alloc: &'alloc PreAlloc) -> Vec<&'scratch [u8], &'alloc PreAlloc> {
	let mut refs = Vec::with_capacity_in(scratch.len(), alloc);
	
	let iter = scratch
		.iter()
		.map(|vec_ref| vec_ref
			.as_slice()
			.pipe(bytemuck::cast_slice::<f32, u8>)
		);
	
	// `.collect()` does not support custom allocators
	refs.extend(iter);
	refs
}

// mostly a copypaste of the above, because rust cannot be generic over mutability yet (keyword generics when?)
fn create_muts<'scratch, 'alloc>(scratch: &'scratch mut [Vec<f32>], alloc: &'alloc PreAlloc) -> Vec<&'scratch mut [u8], &'alloc PreAlloc> {
	let mut muts = Vec::with_capacity_in(scratch.len(), alloc);
	
	let iter = scratch
		.iter_mut()
		.map(|vec_ref| vec_ref
			.as_mut_slice()
			.pipe(bytemuck::cast_slice_mut::<f32, u8>)
		);

	// `.collect()` does not support custom allocators
	muts.extend(iter);
	muts
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Device;

impl traits::Device for Device {
	fn topology(&self) -> CpalResult<TopologySpec> {
		todo!()
	}
}

#[derive(Debug)]
pub struct Stream {
	
}

impl traits::Stream for Stream {
	fn start(&mut self) -> CpalResult<()> {
		todo!()
	}

	fn stop(&mut self) -> CpalResult<()> {
		todo!()
	}

	fn now(&mut self) -> CpalResult<StreamInstant> {
		todo!()
	}
}