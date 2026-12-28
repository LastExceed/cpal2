use std::ffi::CString;
use std::num::NonZeroU16;

use anyhow::bail;
use pollster::FutureExt;
use pulseaudio::protocol::sample_spec::MAX_CHANNELS;
use pulseaudio::{AsPlaybackSource, Client, PlaybackStream, RecordStream};
use pulseaudio::protocol::stream::StreamFlags;
use pulseaudio::protocol::{DEFAULT_SINK, DEFAULT_SOURCE, PlaybackStreamParams, RecordStreamParams, SampleSpec, SinkInfo, SourceInfo};
use tap::Pipe;

use crate::config::DataLayout::Interleaved;
use crate::config::spec::{FlowSpec, MultiChannelSpec};
use crate::config::{FlowConfig, StreamConfig};
use crate::{CallbackInfo, CpalError, CpalResult, StreamInstant, todo2, traits};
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

pub struct Host(Client);

impl traits::Host for Host {
	type Stream = Stream;

	fn new() -> CpalResult<Self> {
		"cpal"
			.parse::<CString>()
			.unwrap() // infallible
			.pipe(Client::from_env)?
			.pipe(Self)
			.pipe(Ok)
	}
}
impl traits::Simplex for Host {
	type Source = SourceInfo;
	type Sink   = SinkInfo;
	
	fn sources(&self) -> CpalResult<Vec<Self::Source>> {
		self.0
			.list_sources()
			.block_on()?
			.pipe(Ok)
	}
	
	fn sinks(&self) -> CpalResult<Vec<Self::Sink>> {
		self.0
			.list_sinks()
			.block_on()?
			.pipe(Ok)
	}
	
	fn create_input_stream(
		&self,
		peer       : Option<Self::Source>,
		flow       : Option<FlowConfig>,
		config     : StreamConfig,
		mut data_cb: impl FnMut(&[&[u8]], &CallbackInfo) + Send + 'static,
		_error_cb  : impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Self::Stream> {
		let Some(flow_config) = flow
		else {
			todo!("does PulseAudio support phantom streams?");
		};

		let sample_spec = SampleSpec {
		    format: flow_config.sample_format.into(),
		    channels: flow_config.channel_count().get() as _,
		    sample_rate: config.sample_rate.unwrap_or(todo2("default SR")) as _,
		};
		let channel_map = todo2("channel map");
		let buffer_attr = todo2("buffer size");
		let flags = StreamFlags {
		    start_corked: true,
		    ..Default::default()
		};
		
		let params = RecordStreamParams {
			sample_spec,
			channel_map,
			source_index: peer.map(|info| info.index),
			buffer_attr,
			flags,
			..Default::default()
		};

		let callback = move |buf: &[u8]| {
			data_cb(&[buf], todo2("cbi"));
		};

		self.0
			.create_record_stream(params, callback)
			.block_on()?
			.pipe(Stream::Record)
			.pipe(Ok)
	}
	
	fn create_output_stream(
		&self,
		peer       : Option<Self::Sink>,
		flow       : Option<FlowConfig>,
		config     : StreamConfig,
		mut data_cb: impl FnMut(&mut [&mut [u8]], &CallbackInfo) + Send + 'static,
		_error_cb  : impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Self::Stream> {
		let Some(flow_config) = flow
		else {
			todo!("does PulseAudio support phantom streams?");
		};

		let sample_spec = SampleSpec {
		    format: flow_config.sample_format.into(),
		    channels: flow_config.channel_count().get() as _,
		    sample_rate: config.sample_rate.unwrap_or(todo2("default SR")) as _,
		};
		let channel_map = todo2("channel map");
		let buffer_attr = todo2("buffer size");
		let flags = StreamFlags {
		    start_corked: true,
		    ..Default::default()
		};
		
		let params = PlaybackStreamParams {
			sample_spec,
			channel_map,
			sink_index: peer.map(|info| info.index),
			buffer_attr,
			flags,
			..Default::default()
		};
		
		let callback = move |buf: &mut [u8]| {
			data_cb(&mut [buf], todo2("cbi"));
			buf.len()
		};

		self.0
			.create_playback_stream(params, callback.as_playback_source())
			.block_on()?
			.pipe(Stream::Playback)
			.pipe(Ok)
	}
}

impl traits::DefaultPeers for Host {
	fn default_source(&self) -> CpalResult<Self::Source> {
		self.0
			.source_info_by_name(DEFAULT_SOURCE.to_owned())
			.block_on()?
			.pipe(Ok)
	}

	fn default_sink(&self) -> CpalResult<Self::Sink  > {
		self.0
			.sink_info_by_name(DEFAULT_SINK.to_owned())
			.block_on()?
			.pipe(Ok)
	}
}

impl traits::Flow<true> for SourceInfo {
	fn flow(&self) -> CpalResult<Option<FlowSpec>> {
		default_flow_spec()
			.pipe(Some)
			.pipe(Ok)
	}
}

impl traits::Flow<false> for SinkInfo {
	fn flow(&self) -> CpalResult<Option<FlowSpec>> {
		default_flow_spec()
			.pipe(Some)
			.pipe(Ok)
	}
}

fn default_flow_spec() -> FlowSpec {
	FlowSpec {
		sample_formats: SUPPORTED_FORMATS.into(),
		multi_channel : Some(MultiChannelSpec {
			additional_channels: NonZeroU16::new(MAX_CHANNELS as u16 - 1).unwrap(),
			data_layouts       : Interleaved.into()
		})
	}
}

pub enum Stream {
	Record(RecordStream),
	Playback(PlaybackStream)
}

impl traits::Stream for Stream {
	fn now(&mut self) -> CpalResult<StreamInstant> {
		todo!()
	}
}

impl traits::Pause for Stream {
	fn start(&mut self) -> CpalResult<()> {
		match self {
		    Stream::Record  (  record_stream) =>   record_stream.uncork().block_on()?,
		    Stream::Playback(playback_stream) => playback_stream.uncork().block_on()?,
		}
		
		Ok(())
	}

	fn pause(&mut self) -> CpalResult<()> {
		match self {
		    Stream::Record  (  record_stream) =>   record_stream.cork().block_on()?,
		    Stream::Playback(playback_stream) => playback_stream.cork().block_on()?,
		}
		
		Ok(())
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
			PulseFormat::Invalid   => bail!("invalid format")
        }.pipe(Ok)
	}
}