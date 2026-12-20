use std::ffi::CString;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail};
use pollster::FutureExt;
use pulseaudio::{PlaybackStream, RecordStream};
use pulseaudio::protocol::stream::StreamFlags;
use pulseaudio::protocol::{DEFAULT_SOURCE, PlaybackStreamParams, RecordStreamParams, SampleFormat, SampleSpec, SinkInfo, SourceInfo};
use tap::Pipe;

use crate::config::spec::{EndpointSpec, TopologySpec};
use crate::config::{ClientConfig, Topology};
use crate::sample::Endianness::{Big, Little};
use crate::sample::Precision::Single;
use crate::sample::{Pcm, Quantization};
use crate::{CallbackInfo, CpalError, CpalResult, Direction, StreamInstant, sample, todo2, traits};

pub struct Host(Arc<pulseaudio::Client>);

impl traits::Host for Host {
	type Device = Device;
	type Client = Client;


	fn new() -> CpalResult<Self> {
		todo!()
	}

	fn devices(&self, filter: Option<Direction>) -> CpalResult<Vec<Self::Device>> {
		if filter == Some(Direction::Duplex) {
			bail!("PulseAudio is not duplex capable");
		}
		
		let name = "cpal_probe".parse().unwrap();
		let pa_client = pulseaudio::Client::from_env(name).unwrap();

		let mut devices = vec![];

		if matches!(filter, None | Some(Direction::Capture)) {
			pa_client
				.list_sources()
				.block_on()?
				.into_iter()
				.map(Device::Source)
				.pipe(|sources| devices.extend(sources));
		}

		if matches!(filter, None | Some(Direction::Render)) {
			pa_client
				.list_sinks()
				.block_on()?
				.into_iter()
				.map(Device::Sink)
				.pipe(|sources| devices.extend(sources));
		}

		Ok(devices)
	}

	fn default_device(&self, direction: Direction) -> CpalResult<Self::Device> {
		match direction {
		    Direction::Capture => self.0
				.source_info_by_name(DEFAULT_SOURCE.to_owned())
				.block_on()?
				.pipe(Device::Source)
				.pipe(Ok),
		    Direction::Render => self.0
				.sink_info_by_name(DEFAULT_SINK.to_owned())
				.block_on()?
				.pipe(Device::Sink)
				.pipe(Ok),
		    Direction::Duplex => Err(anyhow!("PulseAudio is not duplex capable")),
		}
	}

	fn create_client_raw(
		&self,
		device  : Option<Self::Device>,
		topology: Topology,
		config  : ClientConfig,
		data_cb : impl FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static,
		error_cb: impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Self::Client> {
		let name = "cpal_pa_client".parse().unwrap();
		let pa_client = pulseaudio::Client::from_env(name).unwrap();

		let (is_capture, endpoint_config) = match topology {
			Topology { capture: Some(_)     , render: Some(_)      } => bail!("PulseAudio is not duplex capable"),
			Topology { capture: Some(ep_cfg), render: None         } => (true, ep_cfg),
			Topology { capture: None        , render: Some(render) } => (false, render),
			Topology { capture: None        , render: None         } => bail!("PulseAudio does not support phantom streams")
		};

		let sample_spec = SampleSpec {
		    format: endpoint_config.sample_format.into(),
		    channels: endpoint_config.channel_count().get() as _,
		    sample_rate: config.sample_rate.ok_or(anyhow!("PulseAudio does not support implicit sample rate"))? as _,
		};
		let channel_map = todo2("channel map");
		let buffer_attr = todo2("buffer size");
		let flags = StreamFlags {
		      start_corked: true,
		      ..Default::default()
		  };

		if is_capture {
			let params = RecordStreamParams {
			    sample_spec,
			    channel_map,
			    source_index: match device {
				    Some(Device::Source(source)) => Some(source.index),
					Some(Device::Sink(sink))     => bail!("cannot record a sink"),
				    None                         => None,
				},
			    buffer_attr,
			    flags,
				..Default::default()
			};

			let record_stream = pa_client.create_record_stream(params, todo2("my sink")).block_on()?;
		} else {
			let params = PlaybackStreamParams {
			    sample_spec,
			    channel_map,
			    sink_index: match device {
				    Some(Device::Source(source)) => bail!("cannot play on a source"),
					Some(Device::Sink(sink))     => Some(sink.index),
				    None                         => None,
				},
			    buffer_attr,
			    flags,
				..Default::default()
			};

			let playback_stream = pa_client.create_playback_stream(params, todo2("my source")).block_on()?;
		}

		todo!()
	}
}

pub enum Device {
	Source(SourceInfo),
	Sink(SinkInfo)
}

impl traits::Device for Device {
	fn topology(&self) -> CpalResult<TopologySpec> {
		match self {
		    Device::Source(source_info) => source_info.,
		    Device::Sink  (  sink_info) => todo!(),
		}
		
		TopologySpec {
		    capture: Some(EndpointSpec {
		        sample_format: todo!(),
		        data_layout  : todo!(),
		    }),
		    render: todo!(),
		}
	}
}

pub enum Client {
	Record(RecordStream),
	Playback(PlaybackStream)
}

impl traits::Client for Client {
	fn start(&mut self) -> CpalResult<()> {
		match self {
		    Client::Record  (  record_stream) =>   record_stream.uncork().block_on(),
		    Client::Playback(playback_stream) => playback_stream.uncork().block_on(),
		}.into()
	}

	fn pause(&mut self) -> CpalResult<()> {
		match self {
		    Client::Record  (  record_stream) =>   record_stream.cork().block_on(),
		    Client::Playback(playback_stream) => playback_stream.cork().block_on(),
		}.into()
	}

	fn stop(&mut self, timeout: Option<Duration>) -> CpalResult<()> {
		match self {
		    Client::Record  (  record_stream) => todo!(),
		    Client::Playback(playback_stream) => playback_stream.drain(),
		}.into()
	}

	fn now(&mut self) -> CpalResult<StreamInstant> {
		todo!()
	}
}

impl From<sample::Format> for SampleFormat {
    fn from(value: sample::Format) -> Self {
    	match value {
	        sample::Format::PCM_U8 => SampleFormat::U8,
	        sample::Format::PCM_I16_LE => SampleFormat::S16Le,
	        sample::Format::PCM_I16_BE => SampleFormat::S16Be,
	        sample::Format::PCM_F32_LE => SampleFormat::Float32Le,
	        sample::Format::PCM_F32_BE => SampleFormat::Float32Be,
	        sample::Format::PCM_I32_LE => SampleFormat::S32Le,
	        sample::Format::PCM_I32_BE => SampleFormat::S32Be,
	        sample::Format::PCM_I24 => SampleFormat::S24Le,
	        sample::Format:: => SampleFormat::S24Be,
	        sample::Format:: => SampleFormat::S24In32Le,
	        sample::Format:: => SampleFormat::S24In32Be,
			_ => SampleFormat::Invalid
        }
    }
}

impl From<SampleFormat> for sample::Format {
	
}