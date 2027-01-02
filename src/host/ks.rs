use std::thread::JoinHandle;

use crate::{
	config::{
		spec::TopologySpec,
		StreamConfig,
		Topology,
	},
	StreamInstant,
	CpalResult,
	data_cb_type,
	error_cb_type,
	Direction,
	traits
};

use winks::{
	enumerate::{DeviceSearch, DeviceInterfacePath},
	stream::{LoopingStream, LoopingStreamState},
	filter::WaveFilterInstance,
};

use windows::Win32::{
	Media::KernelStreaming::{
		KSINTERFACE_STANDARD_LOOPED_STREAMING,
		KSCATEGORY_AUDIO,
		KSCATEGORY_CAPTURE,
		KSCATEGORY_RENDER,
	},
	Foundation::{
		GENERIC_READ,
		GENERIC_WRITE,
	},
};

mod stream;
mod utils;

use anyhow::bail;

pub struct Host;

impl traits::Host for Host {
	type Peer = Peer;
	type Stream = Stream;

	fn new() -> CpalResult<Self> {
		Ok(Self {})
	}

	fn peers(&self, filter: Option<Direction>) -> CpalResult<Vec<Self::Peer>> {
		if filter == Some(Direction::Duplex) {
			bail!("KernelStreaming is not duplex capable");
		}

		let audio_interfaces: Vec<String> = DeviceSearch::new(KSCATEGORY_AUDIO)?
			.interfaces()
			.map(|path| path.map(|p| utils::key(&p)))
			.collect::<Result<_, _>>()?;

		let mut peers = vec![];
		for (direction, category) in [
			(Direction::Input, KSCATEGORY_CAPTURE),
			(Direction::Output, KSCATEGORY_RENDER),
		] {
			if filter.is_some_and(|wanted| wanted != direction) {
				continue;
			}
			for path in DeviceSearch::new(category)?.interfaces() {
				let path = path?;
				if audio_interfaces.contains(&utils::key(&path)) {
					peers.push(Peer { path, filter: None });
				}
			}
		}

		Ok(peers)
	}

	fn default_peer(&self, _direction: Direction) -> CpalResult<Self::Peer> {
		bail!("WDM-KS has no sense of 'default' peers")
	}

	fn create_stream_raw(
		&self,
		peer    : Option<Self::Peer>,
		topology: Topology,
		config  : StreamConfig,
		data_cb :  data_cb_type!,
		error_cb: error_cb_type!,
	) -> CpalResult<Self::Stream> {
		let Some(peer) = peer else {
			bail!("KernelStreaming does not support disconnected streams")
		};

		if topology.input.is_some() && topology.output.is_some() {
			bail!("KernelStreaming does not support duplex streams")
		}

		if topology.input.is_none() && topology.output.is_none() {
			bail!("Invalid Topology: Atleast input or output must exist")
		}

		let capture = topology.input.is_some();
		let simplex_flow_config = topology.input.unwrap_or(topology.output.unwrap()); // This is infallible as both being `None` is guared against above

		let filter = WaveFilterInstance::open(&peer.path)?;
		let Some(pin_id) = utils::find_dir_pin(&filter, capture)? else {
			bail!("Peer does not support this direction")
		};

		let desired_access = if capture { GENERIC_READ } else { GENERIC_WRITE};
		let (wave_format, buffer_size) = utils::config_to_aformat(config, simplex_flow_config)?;

		let pin_instance = filter.open_pin(pin_id, KSINTERFACE_STANDARD_LOOPED_STREAMING, desired_access, &wave_format)?;

		let stream = match LoopingStream::new(pin_instance, buffer_size, 2, wave_format.block_align()) {
			Ok(stream) => stream,
			Err(e) => {
				bail!("Failed to create stream: {e}")
			}
		};

		let stream = stream::SendableLoopingStream(stream);

		let worker = match std::thread::Builder::new()
			.name("cpal_ks".to_string())
			.spawn(move || {
				stream::worker_loop(stream, data_cb, error_cb);
			}) {
				Ok(t) => t,
				Err(e) => bail!("Failed to create KS worker thread: {e}")
			};

		Ok(Stream { worker })
	}
}

pub struct Peer {
	path: DeviceInterfacePath,
	filter: Option<WaveFilterInstance>,
}

impl traits::Peer for Peer {
	fn topology(&self) -> CpalResult<TopologySpec> {
		// some filters (e.g., usb (global) support input and output (are capture and render). this is not true duplex though
		let wave_filter = WaveFilterInstance::open(&self.path)?;
		let (input_pins, output_pins) = utils::number_of_dir_pins(&wave_filter)?;

		if input_pins.is_empty() && output_pins.is_empty() {
			return Ok(TopologySpec { input: None, output: None });
		}
		todo!()
	}
}

pub struct Stream {
	worker: JoinHandle<()>,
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