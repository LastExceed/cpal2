use crate::config::DataLayout::Planar;
use crate::config::EndpointConfig;
use crate::sample::Precision::Single;
use crate::sample::{Endian, Pcm, Scalar};
use crate::{CpalError, Direction as CpalDirection, SampleRate, sample};
use std::mem::MaybeUninit;
use std::{
    ops::{Deref, DerefMut},
    time::Duration,
    fmt::Debug
};
use anyhow::anyhow;
use tap::Pipe;
use wasapi::{Direction as WasapiDirection, SampleType, WaveFormat};
use super::os::{Event, WindowsResult};
use super::os::bindings::{ActivateAudioInterfaceAsync, E_POINTER, HANDLE, IActivateAudioInterfaceAsyncOperation, IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl, IAudioClient, SetEvent };
use windows_core::{HRESULT, PCWSTR, Param, Ref, implement};

pub type WasapiRsError = wasapi::WasapiError;

impl From<WasapiDirection> for CpalDirection {
    fn from(value: WasapiDirection) -> Self {
        match value {
            WasapiDirection::Capture => CpalDirection::Capture,
            WasapiDirection::Render  => CpalDirection::Render
        }
    }
}

impl TryFrom<CpalDirection> for WasapiDirection {
    type Error = CpalError;

    fn try_from(value: CpalDirection) -> Result<Self, Self::Error> {
        match value {
            CpalDirection::Capture => Ok(WasapiDirection::Capture),
            CpalDirection::Render  => Ok(WasapiDirection::Render),
            CpalDirection::Duplex  => Err(anyhow!("WASAPI is not duplex capable")),
        }
    }
}

/// Workaround for https://github.com/HEnquist/wasapi-rs/issues/95
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SendSync<T>(pub T);

unsafe impl<T> Send for SendSync<T> {}
unsafe impl<T> Sync for SendSync<T> {}

impl<T> Deref for SendSync<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T> DerefMut for SendSync<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

pub fn create_waveformat(endpoint_config: EndpointConfig, sample_rate: SampleRate) -> Result<WaveFormat, CpalError> {
    let sample::Format::Pcm(Pcm { scalar, endian }) = endpoint_config.sample_format
    else {
        return Err(anyhow!("WASAPI does not support DSD streams"));
    };
    
    if endian != Endian::system_native() {
        return Err(anyhow!("WASAPI does not support non-native endianness"));
    }
    
    let (sample_type, align, bits) = match scalar {
        Scalar::Integer { align, bits } => (SampleType::Int, align, bits),
        Scalar::Float(Single)           => (SampleType::Float, size_of::<f32>(), size_of::<f32>() as u32 * u8::BITS),
        Scalar::Float(precision)        => return Err(anyhow!("WASAPI does not support {precision:?} precision float samples"))
    };
    
    if endpoint_config.multi_channel.as_ref().is_some_and(|mc_cfg| mc_cfg.data_layout == Planar) {
        return Err(anyhow!("WASAPI does not support planar streams"));
    }

    WaveFormat::new(
        align * u8::BITS as usize,
        bits as _,
        sample_type,
        sample_rate,
        endpoint_config.channel_count().get() as _,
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