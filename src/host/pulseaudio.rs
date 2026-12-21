use std::ffi::CString;
use std::num::NonZeroU16;

use anyhow::{anyhow, bail};
use pollster::FutureExt;
use pulseaudio::protocol::sample_spec::MAX_CHANNELS;
use pulseaudio::{AsPlaybackSource, PlaybackStream, RecordStream};
use pulseaudio::protocol::stream::StreamFlags;
use pulseaudio::protocol::{DEFAULT_SINK, DEFAULT_SOURCE, PlaybackStreamParams, RecordStreamParams, SampleSpec, SinkInfo, SourceInfo};
use tap::Pipe;

use crate::config::DataLayout::Interleaved;
use crate::config::spec::{EndpointSpec, MultiChannelSpec, TopologySpec};
use crate::config::{ClientConfig, Topology};
use crate::{CallbackInfo, CpalError, CpalResult, Direction, StreamInstant, todo2, traits};
use pulseaudio::protocol::SampleFormat as PulseFormat;
use crate::sample::Format as CpalFormat;

const SUPPORTED_FORMATS: [CpalFormat; 13] = [
	CpalFormat::PCM_U8,
	CpalFormat::PCM_A_LAW,
	CpalFormat::PCM_U_LAW,
	CpalFormat::PCM_LE_I16,
	CpalFormat::PCM_BE_I16,
	CpalFormat::PCM_LE_F32,
	CpalFormat::PCM_BE_F32,
	CpalFormat::PCM_LE_I32,
	CpalFormat::PCM_BE_I32,
	CpalFormat::PCM_LE_I24_PACKED,
	CpalFormat::PCM_BE_I24_PACKED,
	CpalFormat::PCM_LE_I24_IN_32_LOW,
	CpalFormat::PCM_BE_I24_IN_32_LOW
];

pub struct Host(pulseaudio::Client);

impl traits::Host for Host {
	type Device = Device;
	type Client = Client;


	fn new() -> CpalResult<Self> {
		"cpal_probe"
			.parse::<CString>()
			.unwrap() // infallible
			.pipe(pulseaudio::Client::from_env)?
			.pipe(Self)
			.pipe(Ok)
	}

	fn devices(&self, filter: Option<Direction>) -> CpalResult<Vec<Self::Device>> {
		if filter == Some(Direction::Duplex) {
			bail!("PulseAudio is not duplex capable");
		}

		let mut devices = vec![];

		if matches!(filter, None | Some(Direction::Capture)) {
			self.0
				.list_sources()
				.block_on()?
				.into_iter()
				.map(Device::Source)
				.pipe(|sources| devices.extend(sources));
		}

		if matches!(filter, None | Some(Direction::Render)) {
			self.0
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
		device     : Option<Self::Device>,
		topology   : Topology,
		config     : ClientConfig,
		mut data_cb: impl FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static,
		_error_cb  : impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Self::Client> {
		let name: CString = "cpal_pa_client".parse().unwrap();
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
					Some(Device::Sink(_))        => bail!("cannot record a sink"),
				    None                         => None,
				},
			    buffer_attr,
			    flags,
				..Default::default()
			};

			let callback = move |buf: &[u8]| {
				data_cb(&[buf], &mut [], todo2("cbi"));
			};

			pa_client
				.create_record_stream(params, callback)
				.block_on()?
				.pipe(Client::Record)
		} else {
			let params = PlaybackStreamParams {
			    sample_spec,
			    channel_map,
			    sink_index: match device {
				    Some(Device::Source(_))  => bail!("cannot play on a source"),
					Some(Device::Sink(sink)) => Some(sink.index),
				    None                     => None,
				},
			    buffer_attr,
			    flags,
				..Default::default()
			};
			
			let callback = move |buf: &mut [u8]| {
				data_cb(&[], &mut [buf], todo2("cbi"));
				buf.len()
			};

			pa_client
				.create_playback_stream(params, callback.as_playback_source())
				.block_on()?
				.pipe(Client::Playback)
		}.pipe(Ok)
	}
}

pub enum Device {
	Source(SourceInfo),
	Sink(SinkInfo)
}

impl traits::Device for Device {
	fn topology(&self) -> CpalResult<TopologySpec> {		
		let endpoint_config = EndpointSpec {
			sample_formats: SUPPORTED_FORMATS.into(),
			multi_channel : Some(MultiChannelSpec {
				additional_channels: NonZeroU16::new(MAX_CHANNELS as u16 - 1).unwrap(),
				data_layouts       : Interleaved.into()
			})
		};
		
		match self {
			Self::Source(_) => TopologySpec { capture: Some(endpoint_config), render: None },
			Self::Sink(_)   => TopologySpec { capture: None, render: Some(endpoint_config) }
		}.pipe(Ok)
	}
}

pub enum Client {
	Record(RecordStream),
	Playback(PlaybackStream)
}

impl traits::Client for Client {
	fn start(&mut self) -> CpalResult<()> {
		match self {
		    Client::Record  (  record_stream) =>   record_stream.uncork().block_on()?,
		    Client::Playback(playback_stream) => playback_stream.uncork().block_on()?,
		}
		
		Ok(())
	}

	fn stop(&mut self) -> CpalResult<()> {
		match self {
		    Client::Record  (  record_stream) =>   record_stream.cork().block_on()?,
		    Client::Playback(playback_stream) => playback_stream.cork().block_on()?,
		}
		
		Ok(())
	}

	fn now(&mut self) -> CpalResult<StreamInstant> {
		todo!()
	}
}

impl From<CpalFormat> for PulseFormat {
    fn from(value: CpalFormat) -> Self {
    	match value {
	        CpalFormat::PCM_U8               => Self::U8,
			CpalFormat::PCM_A_LAW            => Self::Alaw,
			CpalFormat::PCM_U_LAW            => Self::Ulaw,
	        CpalFormat::PCM_LE_I16           => Self::S16Le,
	        CpalFormat::PCM_BE_I16           => Self::S16Be,
	        CpalFormat::PCM_LE_F32           => Self::Float32Le,
	        CpalFormat::PCM_BE_F32           => Self::Float32Be,
	        CpalFormat::PCM_LE_I32           => Self::S32Le,
	        CpalFormat::PCM_BE_I32           => Self::S32Be,
	        CpalFormat::PCM_LE_I24_PACKED    => Self::S24Le,
	        CpalFormat::PCM_BE_I24_PACKED    => Self::S24Be,
	        CpalFormat::PCM_LE_I24_IN_32_LOW => Self::S24In32Le,
	        CpalFormat::PCM_BE_I24_IN_32_LOW => Self::S24In32Be,
			_                                => Self::Invalid
        }
    }
}

impl TryFrom<PulseFormat> for CpalFormat {
	type Error = CpalError;

	fn try_from(value: PulseFormat) -> Result<Self, Self::Error> {
		match value {
	        PulseFormat::U8        => Self::PCM_U8              ,
			PulseFormat::Alaw      => Self::PCM_A_LAW           ,
			PulseFormat::Ulaw      => Self::PCM_U_LAW           ,
	        PulseFormat::S16Le     => Self::PCM_LE_I16          ,
	        PulseFormat::S16Be     => Self::PCM_BE_I16          ,
	        PulseFormat::Float32Le => Self::PCM_LE_F32          ,
	        PulseFormat::Float32Be => Self::PCM_BE_F32          ,
	        PulseFormat::S32Le     => Self::PCM_LE_I32          ,
	        PulseFormat::S32Be     => Self::PCM_BE_I32          ,
	        PulseFormat::S24Le     => Self::PCM_LE_I24_PACKED   ,
	        PulseFormat::S24Be     => Self::PCM_BE_I24_PACKED   ,
	        PulseFormat::S24In32Le => Self::PCM_LE_I24_IN_32_LOW,
	        PulseFormat::S24In32Be => Self::PCM_BE_I24_IN_32_LOW,
			PulseFormat::Invalid   => todo!()
        }.pipe(Ok)
	}
}