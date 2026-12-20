use crate::config::DataLayout::Planar;
use crate::config::EndpointConfig;
use crate::sample::{Bits, Format, MultiByte, Pcm};
use crate::{CpalError, Direction as CpalDirection, SampleRate};
use std::mem::MaybeUninit;
use std::{
    ops::{Deref, DerefMut},
    time::Duration,
    fmt::Debug
};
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
            WasapiDirection::Capture => Self::Capture,
            WasapiDirection::Render  => Self::Render
        }
    }
}

impl TryFrom<CpalDirection> for WasapiDirection {
    type Error = CpalError;

    fn try_from(value: CpalDirection) -> Result<Self, Self::Error> {
        match value {
            CpalDirection::Capture => Ok(Self::Capture),
            CpalDirection::Render  => Ok(Self::Render),
            CpalDirection::Duplex  => Err(anyhow!("WASAPI is not duplex capable")),
        }
    }
}

/// Workaround for <https://github.com/HEnquist/wasapi-rs/issues/95>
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
    if endpoint_config.data_layout() == Some(Planar) {
        bail!("WASAPI does not support planar streams");
    }
    
    let Format::Pcm(pcm) = endpoint_config.sample_format
    else {
        bail!("WASAPI does not support DSD streams");
    };
    
    let (sample_type, bit_count) = match endpoint_config.sample_format {
        Format::PCM_U8     => (SampleType::Int, None),
        Format::PCM_LE_F32 => (SampleType::Float, None),
        Format::Pcm(Pcm::Linear {
            signed: true,
            multi_byte: Some(MultiByte {
                big_endian: false,
                bits,
                ..
            })
        }) => match bits {
            Some(Bits { high_order_bits: true , count }) => (SampleType::Int, Some(count as usize)),
            Some(Bits { high_order_bits: false, ..    }) => bail!("WASAPI requires bits to be aligned towards the high end"),
            None                                         => (SampleType::Int, None)
        },
        _ => bail!("unsupported format")
    };
    
    let store_bits = pcm.align() * u8::BITS as usize;
    let valid_bits = bit_count.unwrap_or(store_bits);

    WaveFormat::new(
        store_bits,
        valid_bits,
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