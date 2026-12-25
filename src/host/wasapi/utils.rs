use crate::config::DataLayout::Planar;
use crate::config::FlowConfig;
use crate::sample::{BitSignificance, Format, Pcm};
use crate::utils::SendSync;
use crate::{CpalError, Direction as CpalDirection, SampleRate};
use std::mem::MaybeUninit;
use std::time::Duration;
use anyhow::{anyhow, bail};
use tap::Pipe;
use wasapi::{Direction as WasapiDirection, SampleType, WaveFormat};
use super::os::{Event, WindowsResult};
use super::os::bindings::{ActivateAudioInterfaceAsync, E_POINTER, HANDLE, IActivateAudioInterfaceAsyncOperation, IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl, IAudioClient, SetEvent };
use windows_core::{HRESULT, PCWSTR, Param, Ref, implement};

pub type WasapiRsError = wasapi::WasapiError;

impl From<WasapiDirection> for CpalDirection {
    fn from(value: WasapiDirection) -> Self {
        match value {
            WasapiDirection::Capture => Self::Input,
            WasapiDirection::Render  => Self::Output
        }
    }
}

impl TryFrom<CpalDirection> for WasapiDirection {
    type Error = CpalError;

    fn try_from(value: CpalDirection) -> Result<Self, Self::Error> {
        match value {
            CpalDirection::Input  => Ok(Self::Capture),
            CpalDirection::Output => Ok(Self::Render),
            CpalDirection::Duplex => Err(anyhow!("WASAPI is not duplex capable")),
        }
    }
}

pub fn create_waveformat(flow_config: FlowConfig, sample_rate: SampleRate) -> Result<WaveFormat, CpalError> {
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
        Pcm::Float { .. } => (SampleType::Float, None),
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

pub fn activate_audio_interface(id: impl Param<PCWSTR>, timeout: Option<Duration>) -> WindowsResult<IAudioClient> {
    use windows_core::Interface;
    let event = Event::new();

    let operation = event
        .as_raw()
        .pipe(SendSync)
        .pipe(CompletionHandler)
        .pipe(IActivateAudioInterfaceCompletionHandler::from)
        .pipe(|handler| unsafe { ActivateAudioInterfaceAsync(id, &IAudioClient::IID, None, &handler) })?;

    event.wait_single(timeout)?;

    let mut hresult  = MaybeUninit::uninit();
    let mut iunknown = MaybeUninit::uninit();

    unsafe {
        operation.GetActivateResult(hresult.as_mut_ptr(), iunknown.as_mut_ptr()).ok()?;
        hresult .assume_init().ok()?;
        iunknown.assume_init().ok_or(E_POINTER)?.cast()
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct CompletionHandler(SendSync<HANDLE>);

impl IActivateAudioInterfaceCompletionHandler_Impl for CompletionHandler_Impl {
    fn ActivateCompleted(&self, _activateoperation: Ref<'_, IActivateAudioInterfaceAsyncOperation>) -> HRESULT {
        unsafe { SetEvent(self.0.0).ok().into() }
    }
}