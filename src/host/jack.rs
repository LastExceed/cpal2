use std::time::Duration;
use anyhow::bail;
use jack::{AudioIn, AudioOut, ClientOptions, NotificationHandler, Port, PortSpec, ProcessHandler, ProcessScope};
use tap::Pipe;

use crate::config::spec::TopologySpec;
use crate::config::{ClientConfig, DataLayout, EndpointConfig, Topology};
use crate::sample::Format;
use crate::utils::PreAlloc;
use crate::{CallbackInfo, CpalError, CpalResult, Direction, StreamInstant, data_cb_type, todo2, traits};

const FORMAT: Format =
		if cfg!(target_endian = "big") { Format::PCM_BE_F32 }
		else                           { Format::PCM_LE_F32 };

pub struct Host;

impl traits::Host for Host {
	type Device = Device;
	type Client = Client;


	fn new() -> CpalResult<Self> {
		Ok(Self)
	}

	fn devices(&self, filter: Option<Direction>) -> CpalResult<Vec<Self::Device>> {
		let (client, status) = jack::Client::new("cpal_probe", ClientOptions::default())?;
		
		todo!()
	}

	fn default_device(&self, direction: Direction) -> CpalResult<Self::Device> {
		todo!()
	}

	fn create_client_raw(
		&self,
		device  : Option<Self::Device>,
		topology: Topology,
		config  : ClientConfig,
		data_cb : impl FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static,
		error_cb: impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Self::Client> {
		let (jack_client, _status) = jack::Client::new(todo2("client_name"), ClientOptions::default())?;
		
		validate_endpoint_config(topology.capture)?;
		validate_endpoint_config(topology.render )?;
		
		let (cap, ren) = topology.channel_counts();
		
		let capture_ports = register_ports::<AudioIn >(&jack_client, cap, "in" )?;
		let  render_ports = register_ports::<AudioOut>(&jack_client, ren, "out")?;
		
		let async_client = jack_client.activate_async(CpalNotificationHandler, CpalProcessHandler::new(data_cb, capture_ports, render_ports))?;
		
		Ok(Client(async_client))
	}
}

fn validate_endpoint_config(endpoint_config: Option<EndpointConfig>) -> CpalResult<()> {
	let Some(ep) = endpoint_config else {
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

pub struct Client(jack::AsyncClient<CpalNotificationHandler, CpalProcessHandler>);

impl traits::Client for Client {
	fn start(&mut self) -> CpalResult<()> {
		todo!()
	}

	fn pause(&mut self) -> CpalResult<()> {
		todo!()
	}

	fn stop(&mut self, timeout: Option<Duration>) -> CpalResult<()> {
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

struct CpalProcessHandler {
	data_callback: Box<dyn FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static>,
	capture_alloc: PreAlloc,
	render_alloc : PreAlloc,
	capture_ports: Vec<Port<AudioIn>>,
	render_ports : Vec<Port<AudioOut>>
}

impl CpalProcessHandler {
	fn new(data_callback: data_cb_type!(), capture_ports: Vec<Port<AudioIn>>, render_ports: Vec<Port<AudioOut>>) -> Self {
		CpalProcessHandler {
			data_callback: Box::new(data_callback),
			capture_alloc: PreAlloc::new(capture_ports.len()),
			render_alloc : PreAlloc::new(render_ports.len()),
			capture_ports,
			render_ports
		}
	}
}

impl ProcessHandler for CpalProcessHandler {
	fn process(&mut self, _: &jack::Client, scope: &ProcessScope) -> jack::Control {
		let mut capture_slices = Vec::with_capacity_in(self.capture_ports.len(), &self.capture_alloc);
		let mut  render_slices = Vec::with_capacity_in(self. render_ports.len(), &self.render_alloc);
		capture_slices.extend(self.capture_ports.iter    ().map(|port| port.as_slice    (scope).pipe(bytemuck::cast_slice    )));
		render_slices .extend(self. render_ports.iter_mut().map(|port| port.as_mut_slice(scope).pipe(bytemuck::cast_slice_mut)));
		
		(self.data_callback)(&capture_slices[..], &mut render_slices[..], todo2("cbi"));
		jack::Control::Continue
	}
}