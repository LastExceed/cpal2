use winks::pin::{PinDataflow, PinCommunication};
use winks::enumerate::DeviceInterfacePath;
use winks::filter::WaveFilterInstance;
use winks::formats::AudioFormat;
use winks::errors::WinResult;
use winks::formats::{WaveFormatEx, WaveFormatExtensible};

use crate::config::{StreamConfig, FlowConfig};
use crate::sample::Format;
use crate::sample::Pcm;
use crate::CpalResult;
use crate::sample::MultiByte;
use crate::sample::BitSignificance;
use crate::sample::Precision;
use crate::sample::Companding;
use crate::sample::SubSet;

use windows::Win32::Media::KernelStreaming::KSDATAFORMAT_SUBTYPE_WAVEFORMATEX;
use windows::Win32::Media::Multimedia::{
    WAVE_FORMAT_ALAW, WAVE_FORMAT_IEEE_FLOAT, WAVE_FORMAT_MULAW, KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
};

use anyhow::bail;

/// The interface path without its category GUID
pub fn key(path: &DeviceInterfacePath) -> String {
    let wide = path.as_utf16();
    let full = String::from_utf16_lossy(&wide[..wide.len() - 1]).to_ascii_lowercase();
    if let Some(start) = full.rfind("#{") {
        if let Some(len) = full[start..].find('}') {
            return format!("{}{}", &full[..start], &full[start + len + 1..]);
        }
    }
    full
}

pub fn number_of_dir_pins(filter: &WaveFilterInstance) -> WinResult<(Vec<u32>, Vec<u32>)> { // (inputs, outputs)
    let mut inputs  = vec![];
    let mut outputs = vec![];

    for pin_id in 0..filter.npins()? {
        let dataflow           = filter.get_pin_dataflow     (pin_id)?;
        let communication = filter.get_pin_communication(pin_id)?;

        // [TODO]: I wanna use pin_is_dir here, but it would do twice as many calls as required
        if dataflow == PinDataflow::Out && communication == PinCommunication::Source { // data flows out of the pin = capture
            inputs.push(pin_id)
        } else if dataflow == PinDataflow::In  && communication == PinCommunication::Sink { // data flows into the pin   = render
            outputs.push(pin_id)
        }
    };
    Ok((inputs, outputs))
}

/// converts a `StreamConfig` to `winks::AudioFormat`.
/// currently ignores build_timeout, because KS is non-blocking on open
/// ignores name hint because KS doesn't have stream names
/// 
/// returns: (audio_format, buffer_size) where the buffer size is for double buffering
pub fn config_to_aformat(stream_config: StreamConfig, flow_config: FlowConfig) -> CpalResult<(AudioFormat, u32)> {
    let Format::Pcm(pcm) = flow_config.sample_format else {
        bail!("DSD is not supported by KS")
    };

    let sample_rate: u32 = stream_config.sample_rate.unwrap_or(48_000); // None means don't specify, should probably do something better here
    let channels = flow_config.channel_count().get();

    // il grande albero
    let format = match pcm {
        // 8bit wave pcm is always unsigned
        Pcm::Linear { signed: false, multi_byte: None } => {
            AudioFormat::pcm(sample_rate, channels, 8, None, None)
        }
        Pcm::Linear {
            signed: true,
            multi_byte: Some(MultiByte { big_endian: false, storage_bits, subset }),
        } => {
            let container = storage_bits as u16;
            let valid = match subset {
                None => None,
                // valid bits are MSB-aligned in WAVEFORMATEXTENSIBLE
                Some(SubSet { data_bits, justification: BitSignificance::High }) => {
                    Some(u16::try_from(data_bits)?)
                }
                Some(_) => bail!("KS does not support low-justified samples"),
            };
            AudioFormat::pcm(sample_rate, channels, container, valid, None)
        }
        Pcm::Float { big_endian: false, precision} => {
            let bits = match precision {
                Precision::Single => 32,
                Precision::Double => 64,
            };
            if channels <= 2 {
                AudioFormat::Ex(WaveFormatEx { sample_rate, channels, bits, format_tag: WAVE_FORMAT_IEEE_FLOAT as u16})
            } else {
                AudioFormat::Extensible(WaveFormatExtensible {
                    sample_rate,
                    channels,
                    container_bits: bits,
                    valid_bits: bits,
                    channel_mask: 0,
                    sub_format: KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
                })
            }
        }
        Pcm::Companding(law) => {
            let format_tag = match law {
                Companding::ALaw => WAVE_FORMAT_ALAW,
                Companding::ULaw => WAVE_FORMAT_MULAW,
            } as u16;

            if channels <= 2 {
                AudioFormat::Ex(WaveFormatEx { sample_rate, channels, bits: 8, format_tag })
            } else {
                let mut sub_format = KSDATAFORMAT_SUBTYPE_WAVEFORMATEX;
                sub_format.data1 = u32::from(format_tag);
                AudioFormat::Extensible(WaveFormatExtensible {
                    sample_rate,
                    channels,
                    container_bits: 8,
                    valid_bits    : 8,
                    channel_mask: 0,
                    sub_format,
                })
            }
        }
        _ => bail!("Sample format unsupported by KS: {pcm:?}")
    };

    // nts: chunk_size is in frames
    let buffer_size = stream_config.chunk_size.unwrap_or(512) as u32 * 2 * format.block_align() as u32; // 2 because of double buffering, hardcoded default (see above)

    Ok((format, buffer_size))
}

pub fn find_dir_pin(filter: &WaveFilterInstance, capture: bool) -> WinResult<Option<u32>> {
    for pin_id in 0..filter.npins()? {
        if pin_is_dir(filter, pin_id, capture)? {
            return Ok(Some(pin_id))
        }
    }
    Ok(None)
}

fn pin_is_dir(filter: &WaveFilterInstance, pin_id: u32, capture: bool) -> WinResult<bool> {
    let dataflow           = filter.get_pin_dataflow     (pin_id)?;
    let communication = filter.get_pin_communication(pin_id)?;

    if         capture && dataflow == PinDataflow::Out && communication == PinCommunication::Source { // data flows out of the pin = capture
        return Ok(true);
    } else if !capture && dataflow == PinDataflow::In  && communication == PinCommunication::Sink   { // data flows into the pin   = render
        return Ok(true);
    }
    Ok(false)
}