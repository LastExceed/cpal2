use std::io::Cursor;

use pipewire::spa::buffer::Data;
use pipewire::spa::param::audio::{AudioFormat as PwFormat, AudioInfoRaw, MAX_CHANNELS};
use pipewire::spa::pod::{Object, Value};
use pipewire::spa::pod::serialize::PodSerializer;
use pipewire::spa::sys::{SPA_AUDIO_CHANNEL_FL, SPA_AUDIO_CHANNEL_FR, SPA_PARAM_EnumFormat, SPA_TYPE_OBJECT_Format};
use tap::Pipe;

use crate::SampleRate;
use crate::config::DataLayout::Planar;
use crate::config::FlowConfig;
use crate::sample::Format as CpalFormat;

const BE: bool = cfg!(target_endian = "big");
impl CpalFormat {
	const PCM_NE_I16          : CpalFormat = if BE { CpalFormat::PCM_BE_I16           } else { CpalFormat::PCM_LE_I16           };
	const PCM_NE_I24_PACKED   : CpalFormat = if BE { CpalFormat::PCM_BE_I24_PACKED    } else { CpalFormat::PCM_LE_I24_PACKED    };
	const PCM_NE_I24_IN_32_LOW: CpalFormat = if BE { CpalFormat::PCM_BE_I24_IN_32_LOW } else { CpalFormat::PCM_LE_I24_IN_32_LOW };
	const PCM_NE_I32          : CpalFormat = if BE { CpalFormat::PCM_BE_I32           } else { CpalFormat::PCM_LE_I32           };
	const PCM_NE_F32          : CpalFormat = if BE { CpalFormat::PCM_BE_F32           } else { CpalFormat::PCM_LE_F32           };
	const PCM_NE_F64          : CpalFormat = if BE { CpalFormat::PCM_BE_F64           } else { CpalFormat::PCM_LE_F64           };
}

fn get_pw_format(flow_config: &FlowConfig) -> PwFormat {
	if flow_config.data_layout() == Some(Planar) {
		match flow_config.sample_format {
			CpalFormat::PCM_U8               => PwFormat::U8P,
			CpalFormat::PCM_I8               => PwFormat::S8P,
			CpalFormat::PCM_NE_I16           => PwFormat::S16P,
			CpalFormat::PCM_NE_I24_PACKED    => PwFormat::S24P,
			CpalFormat::PCM_NE_I24_IN_32_LOW => PwFormat::S24_32P,
			CpalFormat::PCM_NE_I32           => PwFormat::S32P,
			CpalFormat::PCM_NE_F32           => PwFormat::F32P,
			CpalFormat::PCM_NE_F64           => PwFormat::F64P,
			_ => PwFormat::Unknown
		}
	} else {
		match flow_config.sample_format {
			CpalFormat::PCM_I8               => PwFormat::S8,
			CpalFormat::PCM_U8               => PwFormat::U8,
			CpalFormat::PCM_LE_I16           => PwFormat::S16LE,
			CpalFormat::PCM_BE_I16           => PwFormat::S16BE,
			CpalFormat::PCM_LE_U16           => PwFormat::U16LE,
			CpalFormat::PCM_BE_U16           => PwFormat::U16BE,
			CpalFormat::PCM_LE_I18_IN_32_LOW => PwFormat::S18LE,
			CpalFormat::PCM_BE_I18_IN_32_LOW => PwFormat::S18BE,
			CpalFormat::PCM_LE_U18_IN_32_LOW => PwFormat::U18LE,
			CpalFormat::PCM_BE_U18_IN_32_LOW => PwFormat::U18BE,
			CpalFormat::PCM_LE_I20_IN_32_LOW => PwFormat::S20LE,
			CpalFormat::PCM_BE_I20_IN_32_LOW => PwFormat::S20BE,
			CpalFormat::PCM_LE_U20_IN_32_LOW => PwFormat::U20LE,
			CpalFormat::PCM_BE_U20_IN_32_LOW => PwFormat::U20BE,
			CpalFormat::PCM_LE_I24_PACKED    => PwFormat::S24LE,
			CpalFormat::PCM_BE_I24_PACKED    => PwFormat::S24BE,
			CpalFormat::PCM_LE_U24_PACKED    => PwFormat::U24LE,
			CpalFormat::PCM_BE_U24_PACKED    => PwFormat::U24BE,
			CpalFormat::PCM_LE_I24_IN_32_LOW => PwFormat::S24_32LE,
			CpalFormat::PCM_BE_I24_IN_32_LOW => PwFormat::S24_32BE,
			CpalFormat::PCM_LE_U24_IN_32_LOW => PwFormat::U24_32LE,
			CpalFormat::PCM_BE_U24_IN_32_LOW => PwFormat::U24_32BE,
			CpalFormat::PCM_LE_I32           => PwFormat::S32LE,
			CpalFormat::PCM_BE_I32           => PwFormat::S32BE,
			CpalFormat::PCM_LE_U32           => PwFormat::U32LE,
			CpalFormat::PCM_BE_U32           => PwFormat::U32BE,
			CpalFormat::PCM_LE_F32           => PwFormat::F32LE,
			CpalFormat::PCM_BE_F32           => PwFormat::F32BE,
			CpalFormat::PCM_LE_F64           => PwFormat::F64LE,
			CpalFormat::PCM_BE_F64           => PwFormat::F64BE,
			CpalFormat::PCM_U_LAW            => PwFormat::ULAW,
			CpalFormat::PCM_A_LAW            => PwFormat::ALAW,
			_ => PwFormat::Unknown
		}
	}
}

pub fn configure_output_stream_chunk(data: &mut Data, frame_size: usize) {
	let len = data.data().expect("todo").len();
	
	let chunk = data.chunk_mut();
	*chunk.offset_mut() = 0;
	*chunk.stride_mut() = frame_size as _;
	*chunk.  size_mut() = len as _;
}

pub fn make_stream_params(flow_config: &FlowConfig, sample_rate: Option<SampleRate>) -> Vec<u8> {
    let mut audio_info = AudioInfoRaw::new();
    audio_info.set_format(get_pw_format(flow_config));
    audio_info.set_channels(flow_config.channel_count().get() as _);
    // audio_info.set_flags(AudioInfoRawFlags::UNPOSITIONED);
	if let Some(rate) = sample_rate {
		audio_info.set_rate(rate);
	}

    let mut position = [0; MAX_CHANNELS];
    position[0] = SPA_AUDIO_CHANNEL_FL;
    position[1] = SPA_AUDIO_CHANNEL_FR;
    audio_info.set_position(position);

    Object {
        type_: SPA_TYPE_OBJECT_Format,
        id: SPA_PARAM_EnumFormat,
        properties: audio_info.into(),
    }
    .pipe(Value::Object)
    .pipe(|obj| PodSerializer::serialize(Cursor::new(vec![]), &obj))
    .unwrap()
    .0
    .into_inner()
}