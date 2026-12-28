mod device;
mod os;
mod processing;
mod utils;

use std::num::NonZeroU16;
use std::sync::Arc;
use std::{mem, thread};
use std::time::Duration;

use anyhow::{anyhow, bail};
use parking_lot::{Condvar, Mutex};
use tap::Pipe;
use wasapi::{AudioClient, Direction as WasapiDirection};
use windows_core::EventRevoker;

use crate::config::DataLayout::Interleaved;
use crate::config::{FlowConfig, StreamConfig};
use crate::config::spec::{FlowSpec, MultiChannelSpec};
use crate::sample::Format;
use crate::utils::SendSync;
use crate::{CallbackInfo, CpalError, CpalResult, StreamInstant, error_cb_type, todo2, traits};

use self::os::bindings::{DeviceInformation, MediaDevice};
use self::os::{RtPriority, WindowsResult};
use self::processing::{FnProcess, ProcessorGetter};
use self::processing::StreamState::{Exit, Halted, Running};
use self::processing::scratch_buffer::ScratchBuffer;
use self::utils::{activate_audio_interface, create_waveformat};

const SUPPORTED_FORMATS: [Format; 6] = [
    Format::PCM_U8,
    Format::PCM_LE_I16,
    Format::PCM_LE_I24_PACKED,
    Format::PCM_LE_I24_IN_32_HIGH,
    Format::PCM_LE_I32,
    Format::PCM_LE_F32
];

pub struct Host;

impl Host {
    fn create_stream<const SOURCE: bool, DataCb: 'static, Processor: 'static>(
        &self,
        peer       : Option<Peer<SOURCE>>,
        flow       : Option<FlowConfig>,
        config     : StreamConfig,
        data_cb    : DataCb,
        error_cb   : impl FnMut(CpalError) + Send + 'static,
        proc_getter: ProcessorGetter<Processor>,
        process_fn : FnProcess<Processor, DataCb>
    ) -> CpalResult<Stream> {
        let Some(peer) = peer
        else {
            bail!("WASAPI does not support disconnected streams");
        };

        let mut audio_client = peer.activate(config.build_timeout)?;
        let waveformat = create_waveformat(flow, config.sample_rate.unwrap_or(todo2("default SR")))?;
        audio_client.initialize_client(&waveformat, peer.direction(), wasapi::StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 }, None)?;
        let processor = audio_client.pipe_ref(proc_getter)?.pipe(SendSync);
        
        let error_cb = error_cb.pipe(Mutex::new).pipe(Arc::new);

        let mut processing_context = processing::Context {
            buffer_event: audio_client.set_get_eventhandle()?,
            scratch     : ScratchBuffer::new( // cannot use Vec<u8> as we need to guarantee stronger alignment
                audio_client.get_buffer_size()? as usize,
                waveformat.get_blockalign() as _
            ),
            data_cb,
            _dcc_revoker: match peer {
                Peer::AutoRouted        => Some(register_device_change_callback::<SOURCE>(&error_cb)?),
                Peer::SpecificDevice(_) => None
            },
            shared: processing::Shared {
                audio_clock : audio_client.get_audioclock()?,
                audio_client,
                stream_state: Mutex::new(Halted),
                condvar     : Condvar::new(),
            }.pipe(Arc::new)
        };
        
        let shared = Arc::clone(&processing_context.shared);
    
        thread::Builder::new()
            .name("cpal_wasapi_stream".to_owned())
            .spawn(move || {
                let _priority = RtPriority::new(); // RAII guard

                _ = processing_context.run_loop(&{ processor }.0, process_fn)
                    .map_err(|error| error_cb.lock()(error));
            })?;
            
        Ok(Stream(shared))
    }
}

impl traits::Host for Host {
    type Stream = Stream;

    fn new() -> CpalResult<Self> {
        Ok(Self)
    }
}

impl traits::Simplex for Host {
    type Source = Peer<true>;
    type Sink   = Peer<false>;
    
    fn sources(&self) -> CpalResult<Vec<Self::Source>> {
        device::all::<true>()
    }
    
    fn sinks(&self) -> CpalResult<Vec<Self::Sink>> {
        device::all::<false>()
    }

    fn create_input_stream(
        &self,
        peer    : Option<Self::Source>,
        flow    : Option<FlowConfig>,
        config  : StreamConfig,
        data_cb : impl FnMut(&[&[u8]], &CallbackInfo) + Send + 'static,
        error_cb: impl FnMut(CpalError) + Send + 'static
    ) -> CpalResult<Stream> {
        self.create_stream(peer, flow, config, data_cb, error_cb, AudioClient::get_audiocaptureclient, processing::capture)
    }
    
    fn create_output_stream(
        &self,
        peer    : Option<Self::Sink>,
        flow    : Option<FlowConfig>,
        config  : StreamConfig,
        data_cb : impl FnMut(&mut [&mut [u8]], &CallbackInfo) + Send + 'static,
        error_cb: impl FnMut(CpalError) + Send + 'static
    ) -> CpalResult<Self::Stream> {
        self.create_stream(peer, flow, config, data_cb, error_cb, AudioClient::get_audiorenderclient, processing::render)
    }
}

impl traits::DefaultPeers for Host {
    fn default_source(&self) -> CpalResult<Self::Source> {
        if device::current_default_id::<true>()?.is_empty() {
            bail!("no device connected");
        }
        
        Ok(Peer::AutoRouted)
    }

    fn default_sink(&self) -> CpalResult<Self::Sink> {
        if device::current_default_id::<false>()?.is_empty() {
            bail!("no device connected");
        }
        
        Ok(Peer::AutoRouted)
    }
}

fn register_device_change_callback<const SOURCE: bool>(error_cb: &Arc<Mutex<error_cb_type!()>>) -> WindowsResult<EventRevoker> {
    let error_cb  = Arc::clone(error_cb);

    if SOURCE { MediaDevice::DefaultAudioCaptureDeviceChanged(move |_, _| error_cb.lock()(anyhow!("device changed"))) }
    else      { MediaDevice::DefaultAudioRenderDeviceChanged (move |_, _| error_cb.lock()(anyhow!("device changed"))) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Peer<const SOURCE: bool> {
    AutoRouted,
    SpecificDevice(DeviceInformation)
}

impl<const SOURCE: bool> Peer<SOURCE> {
    const fn direction(&self) -> WasapiDirection {
        if SOURCE { WasapiDirection::Capture }
        else      { WasapiDirection::Render  }
    }

    fn activate(&self, timeout: Option<Duration>) -> CpalResult<AudioClient> {
        match self {
            Self::SpecificDevice(info) => {
                let iaudioclient = activate_audio_interface(&info.Id()?, timeout)?;

                // workaround until <https://github.com/HEnquist/wasapi-rs/pull/74>
                // wasapi-rs is on an older version of windows-rs than us,
                // so its `IAudioClient` type is distinct from ours.

                // SAFETY:
                // Both versions of `IAudioClient` are `repr(transparent)` around `NonNull<c_void>`
                let old_iaudioclient = unsafe { mem::transmute(iaudioclient) };
                AudioClient::from_iaudioclient(old_iaudioclient, self.direction())
            },
            Self::AutoRouted => AudioClient::new_default_device_client(self.direction())?,
        }.pipe(Ok)
    }
}

impl<const SOURCE: bool> traits::Flow<SOURCE> for Peer<SOURCE> {
    fn flow(&self) -> CpalResult<Option<FlowSpec>> {
        FlowSpec {
            sample_formats: SUPPORTED_FORMATS.into(),
            multi_channel: Some(MultiChannelSpec {
                additional_channels: NonZeroU16::new(31).unwrap(),
                data_layouts: Interleaved.into()
            }),
        }
        .pipe(Some)
        .pipe(Ok)
    }
}

pub struct Stream(Arc<processing::Shared>);

impl traits::Stream for Stream {
    fn now(&mut self) -> CpalResult<StreamInstant> {
        self.0
            .audio_clock
            .get_position()?
            .1
            .pipe(|_hns| todo2::<StreamInstant>(""))
            .pipe(Ok)
    }
}

impl traits::Pause for Stream {
    fn start(&mut self) -> CpalResult<()> {
        *self.0.stream_state.lock() = Running;
        self.0.audio_client.start_stream()?;
        Ok(())
    }

    fn pause(&mut self) -> CpalResult<()> {
        self.0.audio_client.stop_stream()?;
        *self.0.stream_state.lock() = Halted;
        Ok(())
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        *self.0.stream_state.lock() = Exit;
    }
}