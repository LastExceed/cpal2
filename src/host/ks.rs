use crate::{
	config::{
		spec::TopologySpec,
		StreamConfig,
		FlowConfig,
	},
	CpalResult,
	data_cb_type,
	error_cb_type,
	traits
};

use winks::{
	enumerate::{DeviceSearch, DeviceInterfacePath},
	stream::{LoopingStream, LoopingStreamState},
	filter::WaveFilterInstance,
	formats::AudioFormat,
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
	type Stream = stream::Stream;

	fn new() -> CpalResult<Self> {
		Ok(Self {})
	}
}

impl Host {
	fn peers_for_category(&self, category: windows::core::GUID) -> CpalResult<Vec<Peer>> {
		let audio_interfaces: Vec<String> = DeviceSearch::new(KSCATEGORY_AUDIO)?
			.interfaces()
			.map(|path| path.map(|p| utils::key(&p)))
			.collect::<Result<_, _>>()?;

		let mut peers = vec![];
		for path in DeviceSearch::new(category)?.interfaces() {
			let path = path?;
			if audio_interfaces.contains(&utils::key(&path)) {
				peers.push(Peer { path, filter: None });
			}
		}
		Ok(peers)
	}

	fn create_simplex_stream(
		&self,
		peer: Option<Peer>,
		flow_config: Option<FlowConfig>,
		stream_config: StreamConfig,
		data_cb :  data_cb_type!(),
		error_cb: error_cb_type!(),
		capture: bool,
	) -> CpalResult<stream::Stream>{
		let Some(peer) = peer else {
			bail!("KernelStreaming does not support disconnected streams")
		};

		let filter = WaveFilterInstance::open(&peer.path)?;
		let Some(pin_id) = utils::find_dir_pin(&filter, capture)? else {
			bail!("Peer does not support this direction")
		};

		let desired_access = if capture { GENERIC_READ } else { GENERIC_WRITE};
		let (wave_format, buffer_size) = {
			if let Some(flow_conf) = flow_config {
				utils::config_to_aformat(stream_config, flow_conf)?
			} else {
				let mut wave_fmt = match filter.get_pin_default_format(pin_id) {
					Ok(audio_format) => audio_format,
					Err(_) => filter.negotiate_format_wildcard(pin_id)?,
				};

				// [TODO]: add `set_sample_rate` to winks
				if let Some(sr) = stream_config.sample_rate {
					match &mut wave_fmt {
						AudioFormat::Ex        (wfx        ) => wfx.sample_rate = sr,
						AudioFormat::Extensible(wfe) => wfe.sample_rate = sr,
					}
				}

				let buffer_size = stream_config.chunk_size.unwrap_or(512) as u32
					* 2
					* wave_fmt.block_align() as u32;

				(wave_fmt, buffer_size)
			}
		};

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
				stream::worker_loop(stream, data_cb, error_cb, capture);
			}) {
				Ok(t) => t,
				Err(e) => bail!("Failed to create KS worker thread: {e}")
			};

		Ok(stream::Stream { worker, control: stream::Control::default() })
	}
}

impl traits::Simplex for Host {
	type Source = Peer;
	type Sink = Peer;

	fn sources(&self) -> CpalResult<Vec<Self::Source>> {
		self.peers_for_category(KSCATEGORY_CAPTURE)
	}

	fn sinks(&self) -> CpalResult<Vec<Self::Source>> {
		self.peers_for_category(KSCATEGORY_RENDER)
	}

	fn create_input_stream(
		&self,
		peer    : Option<Self::Source>,
		flow    : Option<crate::config::FlowConfig>,
		config  : StreamConfig,
		data_cb :  data_cb_type!(),
		error_cb: error_cb_type!(),
	) -> CpalResult<Self::Stream>
	{
		self.create_simplex_stream(
			peer,
			flow,
			config,
			data_cb,
			error_cb,
			true,
		)
	}

	fn create_output_stream(
		&self,
		peer    : Option<Self::Sink>,
		flow    : Option<crate::config::FlowConfig>,
		config  : StreamConfig,
		data_cb :  data_cb_type!(),
		error_cb: error_cb_type!(),
	) -> CpalResult<Self::Stream>
	{
		self.create_simplex_stream(
			peer,
			flow,
			config,
			data_cb,
			error_cb,
			false,
		)
	}
}

pub struct Peer {
	path: DeviceInterfacePath,
	filter: Option<WaveFilterInstance>,
}

impl traits::Topology for Peer {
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