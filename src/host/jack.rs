use anyhow::bail;
use jack::{AudioIn, AudioOut, ClientOptions, NotificationHandler, Port, PortSpec, ProcessHandler, ProcessScope};
use tap::Pipe;

use crate::config::spec::TopologySpec;
use crate::config::{StreamConfig, DataLayout, FlowConfig, Topology};
use crate::sample::Format;
use crate::utils::PreAlloc;
use crate::{CallbackInfo, CpalError, CpalResult, Direction, StreamInstant, data_cb_type, todo2, traits};

const FORMAT: Format =
		if cfg!(target_endian = "big") { Format::PCM_BE_F32 }
		else                           { Format::PCM_LE_F32 };

pub struct Host;

impl traits::Host for Host {
	type Device = Device;
	type Stream = Stream;


	fn new() -> CpalResult<Self> {
		Ok(Self)
	}

	fn devices(&self, _filter: Option<Direction>) -> CpalResult<Vec<Self::Device>> {
		let (_client, _status) = jack::Client::new("cpal_probe", ClientOptions::default())?;
		
		todo!()
	}

	fn default_device(&self, _direction: Direction) -> CpalResult<Self::Device> {
		todo!()
	}

	fn create_client_raw(
		&self,
		_device : Option<Self::Device>,
		topology: Topology,
		_config : StreamConfig,
		data_cb : impl FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static,
		_error_cb: impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Self::Stream> {
		let (jack_client, _status) = jack::Client::new(todo2("stream_name"), ClientOptions::default())?;
		
		validate_flow_config(topology.input )?;
		validate_flow_config(topology.output)?;
		
		let (in_, out) = topology.channel_counts();
		
		let input_ports  = register_ports::<AudioIn >(&jack_client, in_, "in" )?;
		let output_ports = register_ports::<AudioOut>(&jack_client, out, "out")?;
		
		let async_client = jack_client.activate_async(CpalNotificationHandler, CpalProcessHandler::new(data_cb, input_ports, output_ports))?;
		// todo: connect
		
		Ok(Stream(async_client))
	}
}

fn validate_flow_config(flow_config: Option<FlowConfig>) -> CpalResult<()> {
	let Some(ep) = flow_config else {
		return Ok(());
	};
	
	if ep.sample_format != FORMAT {
		bail!("JACK requires f32 data")
	}

	let Some(mc) = ep.multi_channel else {
		return Ok(());
	};
	
	if mc.data_layout != DataLayout::Planar {
		bail!("JACK requires planar data");
	}
	
	Ok(())
}

fn register_ports<PS: PortSpec + Default>(client: &jack::Client, count: usize, prefix: &str) -> Result<Vec<Port<PS>>, jack::Error> {
	(0..count)
		.map(|i| client.register_port(&format!("{prefix} {i}"), PS::default()))
		.collect()
	
}

pub struct Device {
	
}

impl traits::Device for Device {
	fn topology(&self) -> CpalResult<TopologySpec> {
		todo!()
	}
}

#[expect(dead_code, reason = "todo")]
pub struct Stream(jack::AsyncClient<CpalNotificationHandler, CpalProcessHandler>);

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

struct CpalNotificationHandler;

impl NotificationHandler for CpalNotificationHandler {
	fn thread_init(&self, _: &jack::Client) {}

	unsafe fn shutdown(&mut self, _status: jack::ClientStatus, _reason: &str) {}

	fn freewheel(&mut self, _: &jack::Client, _is_freewheel_enabled: bool) {}

	fn sample_rate(&mut self, _: &jack::Client, _srate: jack::Frames) -> jack::Control {
		jack::Control::Continue
	}

	fn client_registration(&mut self, _: &jack::Client, _name: &str, _is_registered: bool) {}

	fn port_registration(&mut self, _: &jack::Client, _port_id: jack::PortId, _is_registered: bool) {}

	fn port_rename(
		&mut self,
		_: &jack::Client,
		_port_id: jack::PortId,
		_old_name: &str,
		_new_name: &str,
	) -> jack::Control {
		jack::Control::Continue
	}

	fn ports_connected(
		&mut self,
		_: &jack::Client,
		_port_id_a: jack::PortId,
		_port_id_b: jack::PortId,
		_are_connected: bool,
	) {
	}

	fn graph_reorder(&mut self, _: &jack::Client) -> jack::Control {
		jack::Control::Continue
	}

	fn xrun(&mut self, _: &jack::Client) -> jack::Control {
		jack::Control::Continue
	}
}

type DynDataCb = dyn FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static;

struct CpalProcessHandler {
	data_callback: Box<DynDataCb>,
	input_alloc  : PreAlloc,
	output_alloc : PreAlloc,
	input_ports  : Vec<Port<AudioIn>>,
	output_ports : Vec<Port<AudioOut>>
}

impl CpalProcessHandler {
	fn new(data_callback: data_cb_type!(), input_ports: Vec<Port<AudioIn>>, output_ports: Vec<Port<AudioOut>>) -> Self {
		Self {
			data_callback: Box::new(data_callback),
			input_alloc: PreAlloc::new(input_ports.len()),
			output_alloc : PreAlloc::new(output_ports.len()),
			input_ports,
			output_ports
		}
	}
}

impl ProcessHandler for CpalProcessHandler {
	fn process(&mut self, _: &jack::Client, scope: &ProcessScope) -> jack::Control {
		let mut input_slices  = Vec::with_capacity_in(self.input_ports .len(), &self.input_alloc);
		let mut output_slices = Vec::with_capacity_in(self.output_ports.len(), &self.output_alloc);
		input_slices .extend(self.input_ports .iter    ().map(|port| port.as_slice    (scope).pipe(bytemuck::cast_slice    )));
		output_slices.extend(self.output_ports.iter_mut().map(|port| port.as_mut_slice(scope).pipe(bytemuck::cast_slice_mut)));
		
		(self.data_callback)(&input_slices, &mut output_slices, todo2("cbi"));
		jack::Control::Continue
	}
}