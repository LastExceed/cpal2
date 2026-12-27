use anyhow::bail;
use jack::{AudioIn, AudioOut, Client, ClientOptions, ClientStatus, Control, Frames, NotificationHandler, Port, PortId, PortSpec, ProcessHandler, ProcessScope};
use tap::Pipe;

use crate::config::spec::TopologySpec;
use crate::config::{StreamConfig, DataLayout, FlowConfig, Topology};
use crate::sample::Format;
use crate::utils::PreAlloc;
use crate::{CallbackInfo, CpalError, CpalResult, Direction, StreamInstant, data_cb_type, todo2, traits};

const FORMAT: Format =
		if cfg!(target_endian = "big") { Format::PCM_BE_F32 }
		else                           { Format::PCM_LE_F32 };

pub struct Host(Client);

impl traits::Host for Host {
	type Device = Device;
	type Stream = Stream;


	fn new() -> CpalResult<Self> {
		let (client, mut status) = Client::new("cpal_host", ClientOptions::default())?;
		
		status.remove(ClientStatus::NAME_NOT_UNIQUE | ClientStatus::SERVER_STARTED); // we don't care about these
		if !status.is_empty() {
			bail!("todo")
		}
		
		Ok(Self(client))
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
		topology : Topology,
		config   : StreamConfig,
		data_cb  : impl FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static,
		_error_cb: impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Self::Stream> {
		validate_flow_config(topology.input )?;
		validate_flow_config(topology.output)?;
		
		let (client, status) = config
			.name_hint
			.as_ref()
			.map_or(
				("cpal_stream", ClientOptions::default()),
				|name| (name, ClientOptions::USE_EXACT_NAME)
			)
			.pipe(|(name, opts)| Client::new(name, opts))?;
		
		if !status.is_empty() {
			bail!("todo");
		}
		
		let (in_, out) = topology.channel_counts();
		
		let input_ports  = register_ports::<AudioIn >(&client, in_, "in" )?;
		let output_ports = register_ports::<AudioOut>(&client, out, "out")?;
		
		let async_client = client.activate_async(CpalNotificationHandler, CpalProcessHandler::new(data_cb, input_ports, output_ports))?;
		// todo: connect
		
		Ok(Stream(async_client))
	}
}

impl traits::Suspend for Host {
	fn suspend(&self) -> CpalResult<()> {
		self.0.transport().stop()?.pipe(Ok)
	}

	fn resume(&self) -> CpalResult<()> {
		self.0.transport().start()?.pipe(Ok)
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

fn register_ports<PS: PortSpec + Default>(client: &Client, count: usize, prefix: &str) -> Result<Vec<Port<PS>>, jack::Error> {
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
#[derive(Debug)]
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
	fn thread_init(&self, _: &Client) {}

	unsafe fn shutdown(&mut self, _status: ClientStatus, _reason: &str) {}

	fn freewheel(&mut self, _: &Client, _is_freewheel_enabled: bool) {}

	fn sample_rate(&mut self, _: &Client, _srate: Frames) -> Control {
		Control::Continue
	}

	fn client_registration(&mut self, _: &Client, _name: &str, _is_registered: bool) {}

	fn port_registration(&mut self, _: &Client, _port_id: PortId, _is_registered: bool) {}

	fn port_rename(
		&mut self,
		_: &Client,
		_port_id: PortId,
		_old_name: &str,
		_new_name: &str,
	) -> Control {
		Control::Continue
	}

	fn ports_connected(
		&mut self,
		_: &Client,
		_port_id_a: PortId,
		_port_id_b: PortId,
		_are_connected: bool,
	) {
	}

	fn graph_reorder(&mut self, _: &Client) -> Control {
		Control::Continue
	}

	fn xrun(&mut self, _: &Client) -> Control {
		Control::Continue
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
	fn process(&mut self, _: &Client, scope: &ProcessScope) -> Control {
		let mut input_slices  = Vec::with_capacity_in(self.input_ports .len(), &self.input_alloc);
		let mut output_slices = Vec::with_capacity_in(self.output_ports.len(), &self.output_alloc);
		input_slices .extend(self.input_ports .iter    ().map(|port| port.as_slice    (scope).pipe(bytemuck::cast_slice    )));
		output_slices.extend(self.output_ports.iter_mut().map(|port| port.as_mut_slice(scope).pipe(bytemuck::cast_slice_mut)));
		
		(self.data_callback)(&input_slices, &mut output_slices, todo2("cbi"));
		Control::Continue
	}
}