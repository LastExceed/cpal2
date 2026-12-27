mod device;
mod os;
mod processing;
mod utils;

use std::num::NonZeroU16;
use std::sync::Arc;
use std::mem;
use std::time::Duration;

use anyhow::{anyhow, bail};
use parking_lot::{Condvar, Mutex};
use tap::Pipe;
use wasapi::{AudioClient, Direction as WasapiDirection};
use windows_core::EventRevoker;

use crate::config::DataLayout::Interleaved;
use crate::config::{StreamConfig, Topology};
use crate::config::spec::{FlowSpec, MultiChannelSpec, TopologySpec};
use crate::sample::Format;
use crate::{CpalError, CpalResult, Direction as CpalDirection, StreamInstant, error_cb_type, todo2, traits};

use self::device::Kind::{AutoRouted, Specific};
use self::os::bindings::MediaDevice;
use self::os::WindowsResult;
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

impl traits::Host for Host {
    type Stream = Stream;
    type Device = Device;

    fn new() -> CpalResult<Self> {
        Ok(Self)
    }

    fn devices(&self, filter: Option<CpalDirection>) -> CpalResult<Vec<Self::Device>> {
        let mut devices = vec![];
        
        if filter == Some(CpalDirection::Duplex) {
            bail!("WASAPI is not duplex capable")
        }
        
        let extra_props = device::extra_properties();
        
        if matches!(filter, None | Some(CpalDirection::Input)) {
            devices.extend(device::all_in_direction(WasapiDirection::Capture, &extra_props)?);
        }
        
        if matches!(filter, None | Some(CpalDirection::Output)) {
            devices.extend(device::all_in_direction(WasapiDirection::Render, &extra_props)?);
        }

        Ok(devices)
    }

    fn default_device(&self, direction: CpalDirection) -> CpalResult<Self::Device> {
        let direction = WasapiDirection::try_from(direction)?;

        if device::current_default_id(direction)?.is_empty() {
            bail!("no device connected");
        }
        
        Ok(Device {
            kind: AutoRouted,
            direction
        })
    }

    fn create_stream_raw(
        &self,
        device  : Option<Self::Device>,
        topology: Topology,
        config  : StreamConfig,
        data_cb : impl FnMut(&[&[u8]], &mut [&mut [u8]], &crate::CallbackInfo) + Send + 'static,
        error_cb: impl FnMut(CpalError) + Send + 'static
    ) -> CpalResult<Self::Stream> {
        let Some(device) = device
        else {
            bail!("WASAPI does not support disconnected streams");
        };
        
        let (flow_config, direction) = match topology {
            Topology { input: Some(_)  , output: Some(_)   } => bail!("WASAPI does not support duplex streams"),
            Topology { input: None     , output: None      } => bail!("WASAPI does not support phantom streams"),
            Topology { input: Some(in_), output: None      } => (in_, WasapiDirection::Capture),
            Topology { input: None     , output: Some(out) } => (out, WasapiDirection::Render)
        };

        let mut audio_client = device.activate(config.build_timeout)?;
        
        let waveformat = create_waveformat(flow_config, config.sample_rate.unwrap_or(todo2("default SR")))?;
        audio_client.initialize_client(&waveformat, direction, wasapi::StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 }, None)?;
        
        let error_cb = error_cb.pipe(Mutex::new).pipe(Arc::new);

        let processing_context = processing::Context {
            buffer_event: audio_client.set_get_eventhandle()?,
            scratch     : ScratchBuffer::new( // cannot use Vec<u8> as we need to guarantee stronger alignment
                audio_client.get_buffer_size()? as usize,
                waveformat.get_blockalign() as _
            ),
            data_cb,
            _dcc_revoker: match device.kind {
                AutoRouted  => Some(register_device_change_callback(direction, &error_cb)?),
                Specific(_) => None
            },
            shared: processing::Shared {
                audio_clock : audio_client.get_audioclock()?,
                audio_client,
                stream_state: Mutex::new(Halted),
                condvar     : Condvar::new(),
            }.pipe(Arc::new)
        };
        
        let shared = Arc::clone(&processing_context.shared);
        
        match direction {
            WasapiDirection::Capture => processing::spawn_thread(AudioClient::get_audiocaptureclient, processing::input, processing_context, error_cb)?,
            WasapiDirection::Render  => processing::spawn_thread(AudioClient::get_audiorenderclient , processing::output , processing_context, error_cb)?
        }
        
        shared
            .pipe(Stream)
            .pipe(Ok)
    }
}

fn register_device_change_callback(direction: WasapiDirection, error_cb: &Arc<Mutex<error_cb_type!()>>) -> WindowsResult<EventRevoker> {
    let error_cb  = Arc::clone(error_cb);

    match direction {
        WasapiDirection::Capture => MediaDevice::DefaultAudioCaptureDeviceChanged(move |_, _| error_cb.lock()(anyhow!("device changed"))),
        WasapiDirection::Render  => MediaDevice::DefaultAudioRenderDeviceChanged (move |_, _| error_cb.lock()(anyhow!("device changed")))
    }
}

pub struct Device {
    kind     : device::Kind,
    direction: WasapiDirection
}

impl Device {    
    fn activate(&self, timeout: Option<Duration>) -> CpalResult<AudioClient> {
        match self.kind {
            Specific(ref info) => {
                let iaudioclient = activate_audio_interface(&info.Id()?, timeout)?;

                // workaround until <https://github.com/HEnquist/wasapi-rs/pull/74>
                // wasapi-rs is on an older version of windows-rs than us,
                // so its `IAudioClient` type is distinct from ours.

                // SAFETY:
                // Both versions of `IAudioClient` are `repr(transparent)` around `NonNull<c_void>`
                let old_iaudioclient = unsafe { mem::transmute(iaudioclient) };
                AudioClient::from_iaudioclient(old_iaudioclient, self.direction)
            },
            AutoRouted => AudioClient::new_default_device_client(self.direction)?,
        }.pipe(Ok)
    }
}

impl traits::Device for Device {
    fn topology(&self) -> CpalResult<TopologySpec> {
        let ep_cfg = FlowSpec {
            sample_formats: SUPPORTED_FORMATS.into(),
            multi_channel: Some(MultiChannelSpec {
                additional_channels: NonZeroU16::new(31).unwrap(),
                data_layouts: Interleaved.into()
            }),
        };

        match self.direction {
            WasapiDirection::Capture => TopologySpec { input: Some(ep_cfg), output: None         },
            WasapiDirection::Render  => TopologySpec { input: None        , output: Some(ep_cfg) }
        }.pipe(Ok)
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