use crate::config::DataLayout::Planar;
use crate::config::FlowConfig;
use crate::sample::{BitSignificance, Format, Pcm};
use crate::time::StreamInstant;
use crate::{CpalError, CpalResult, SampleRate};
use anyhow::bail;
use audio_thread_priority::{RtPriorityHandle, demote_current_thread_from_real_time, promote_current_thread_to_real_time};
use tap::Pipe;
use wasapi::{Direction, SampleType, WaveFormat};

use super::bindings::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_IDLE, THREAD_PRIORITY_TIME_CRITICAL};

pub type WindowsResult<T> = Result<T, WindowsError>;
pub type WindowsError     = windows_core::Error;
pub type WasapiRsError    = wasapi::WasapiError;

pub const fn direction<const CAPTURE: bool>() -> Direction {
    if CAPTURE { Direction::Capture }
    else       { Direction::Render  }
}

pub fn create_waveformat(flow_config: Option<FlowConfig>, sample_rate: SampleRate) -> Result<WaveFormat, CpalError> {
    let Some(flow_config) = flow_config else {
        bail!("WASAPI does not support phantom streams")
    };

    if flow_config.data_layout() == Some(Planar) {
        bail!("WASAPI does not support planar streams");
    }
    
    let Format::Pcm(pcm) = flow_config.sample_format
    else {
        bail!("WASAPI does not support DSD streams");
    };
    
    if pcm.big_endian().is_some_and(|big| big != cfg!(target_endian = "big")) {
        bail!("WASAPI requires native endian");
    }
    
    let (sample_type, bit_count) = match pcm {
        Pcm::Linear { signed, multi_byte } => {
            if signed != multi_byte.is_some() {
                bail!("WASAPI requires LPCM to be unsigned if 8-bit, and signed otherwise");
            }
            
            let subset = multi_byte.and_then(|mb| mb.subset);
            
            if subset.is_some_and(|ss| ss.justification == BitSignificance::Low) {
                bail!("WASAPI requires samples to be justified towards the high end");
            }
            
            (SampleType::Int, subset.map(|subset| subset.data_bits as usize))
        },
        Pcm::Float { .. }  => (SampleType::Float, None),
        Pcm::Companding(_) => bail!("TODO: wasapi-rs limitation"),
    };
    
    let store_bits = pcm.align() * u8::BITS as usize;
    let valid_bits = bit_count.unwrap_or(store_bits);

    WaveFormat::new(
        store_bits,
        valid_bits,
        sample_type,
        sample_rate as _,
        flow_config.channel_count().get() as _,
        None
    )
    .pipe(Ok)
}

impl StreamInstant {
    pub fn from_hns(hns: u64) -> Self {
        Self(hns as u128 * 100)
    }
}

pub struct RtPriority(Option<RtPriorityHandle>);

impl RtPriority {
	pub fn new() -> CpalResult<Self> {
		if let Ok(handle) = promote_current_thread_to_real_time(1, 1) {
            Some(handle)
        } else {
            unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL).ok()?; }
            None
        }
		.pipe(Self)
		.pipe(Ok)
	}
}

impl Drop for RtPriority {
    fn drop(&mut self) {
        if let Some(handle) = self.0.take() {
            let _ = demote_current_thread_from_real_time(handle);
        } else {
			let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_IDLE) };
		}
    }
}