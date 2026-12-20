mod device;
mod os;
mod processing;
mod utils;

use std::num::NonZeroU16;
use std::sync::Arc;
use std::{mem, thread};
use std::time::Duration;

use anyhow::{anyhow, bail};
use parking_lot::Mutex;
use tap::Pipe;
use wasapi::{AudioClient, Direction as WasapiDirection};
use windows_core::PCWSTR;

use crate::config::DataLayout::Interleaved;
use crate::config::{ClientConfig, EndpointConfig, Topology};
use crate::config::spec::{EndpointSpec, MultiChannelSpec, TopologySpec};
use crate::sample::Format;
use crate::{CpalError, CpalResult, Direction as CpalDirection, StreamInstant, todo2, traits};

use self::device::Kind::{AutoRouted, Specific};
use self::os::bindings::MediaDevice;
use self::os::{RtPriority, WindowsResult};
use self::processing::scratch_buffer::ScratchBuffer;
use self::processing::stream_state::{StreamState, WaitableStreamState};
use self::processing::{FnGetProcessor, FnProcess, Session};
use self::utils::{SendSync, activate_audio_interface, create_waveformat};

pub struct Host;

impl traits::Host for Host {
    type Client = Client;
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
        
        if matches!(filter, None | Some(CpalDirection::Capture)) {
            devices.extend(device::all_in_direction(WasapiDirection::Capture, &extra_props)?);
        }
        
        if matches!(filter, None | Some(CpalDirection::Render)) {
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

    fn create_client_raw(
        &self,
        device  : Option<Self::Device>,
        topology: Topology,
        config  : ClientConfig,
        data_cb : impl FnMut(&[&[u8]], &mut [&mut [u8]], &crate::CallbackInfo) + Send + 'static,
        error_cb: impl FnMut(CpalError) + Send + 'static
    ) -> CpalResult<Self::Client> {
        let Some(dev) = device
        else {
            bail!("WASAPI does not support disconnected clients");
        };
        
        match topology {
            Topology { capture: Some(_)     , render: Some(_)      } => bail!("WASAPI does not support duplex clients"),
            Topology { capture: None        , render: None         } => bail!("WASAPI does not support phantom streams"),
            Topology { capture: Some(ep_cfg), render: None         } => Client::new(config, ep_cfg, dev, AudioClient::get_audiocaptureclient, processing::capture, data_cb, error_cb),
            Topology { capture: None        , render: Some(ep_cfg) } => Client::new(config, ep_cfg, dev, AudioClient::get_audiorenderclient , processing::render , data_cb, error_cb)
        }
    }
}

pub struct Device {
    kind     : device::Kind,
    direction: WasapiDirection
}

impl Device {    
    fn activate(&self, timeout: Option<Duration>) -> WindowsResult<AudioClient> {
        match self.kind {
            Specific(ref info) => activate_audio_interface(&info.Id()?, timeout),
            AutoRouted => {
                // duplicating the `activate_audio_interface()` call
                // because the above uses `HSTRING`, but here we use `OleString`,
                // which we then convert to `PCWSTR` because there can never be enough string types.
                let ole_string = device::autorouting_id(self.direction)?;
                let pcwstr = PCWSTR::from_raw(ole_string.0);
                activate_audio_interface(pcwstr, timeout)
            },
        }
        .map(|iaudioclient| {
            // workaround until <https://github.com/HEnquist/wasapi-rs/pull/74>
            // wasapi-rs is on an older version of windows-rs than us,
            // so its `IAudioClient` type is distinct from ours.

            // SAFETY:
            // Both versions of `IAudioClient` are `repr(transparent)`
            let old_iaudioclient = unsafe { mem::transmute(iaudioclient) };
            AudioClient::from_iaudioclient(old_iaudioclient, self.direction)
        })
    }
}

impl traits::Device for Device {
    fn topology(&self) -> CpalResult<TopologySpec> {
        let ep_cfg = EndpointSpec {
            sample_formats: vec![
                Format::PCM_U8,
                Format::PCM_LE_I16,
                Format::PCM_LE_I24_PACKED,
                Format::PCM_LE_I24_IN_32_HIGH,
                Format::PCM_LE_I32,
                Format::PCM_LE_F32
            ],
            multi_channel: Some(MultiChannelSpec {
                additional_channels: NonZeroU16::new(31).unwrap(),
                data_layouts: Interleaved.into()
            }),
        };

        match self.direction {
            WasapiDirection::Capture => TopologySpec { capture: Some(ep_cfg), render: None         },
            WasapiDirection::Render  => TopologySpec { capture: None        , render: Some(ep_cfg) }
        }.pipe(Ok)
    }
}

pub struct Client(Arc<Session>); // session is shared with processing thread

impl Client {
    #[expect(clippy::clone_on_ref_ptr, reason = "sufficiently obvious from name")]
    fn new<DataCb, Processor: 'static>(
        client_config  : ClientConfig,
        endpoint_config: EndpointConfig,
        device         : Device,
        fn_get_proc    : FnGetProcessor<Processor>,
        fn_process     : FnProcess<Processor, DataCb>,
        mut data_cb    : DataCb,
        error_cb       : impl FnMut(CpalError) + Send + 'static
    ) -> CpalResult<Self>
    where
        DataCb: FnMut(&[&[u8]], &mut [&mut [u8]], &crate::CallbackInfo) + Send + 'static
    {
        let Format::Pcm(pcm) = endpoint_config.sample_format
        else {
            bail!("WASAPI only supports PCM formats");
        };
        let waveformat   = create_waveformat(endpoint_config, client_config.sample_rate.unwrap_or(todo2("default SR")))?;
        let audio_client = device.activate(client_config.build_timeout)?.pipe(SendSync);
        let processor    = audio_client.pipe_deref(fn_get_proc)?        .pipe(SendSync);
        let audio_clock  = audio_client.get_audioclock()?               .pipe(SendSync);
        let buffer_event = audio_client.set_get_eventhandle()?          .pipe(SendSync);
        let total_frames = audio_client.get_buffer_size()?;
        let scratch_len  = total_frames as usize * waveformat.get_nchannels() as usize * pcm.align();
        let mut scratch  = ScratchBuffer::new(scratch_len, pcm.align()); // cannot use Vec<u8> since we need to guarantee stronger alignment
        let stream_state = WaitableStreamState::new()?;
        let err_cb_arc   = error_cb.pipe(Mutex::new).pipe(Arc::new);
        let session_arc1 = Session { audio_client, audio_clock, stream_state }.pipe(Arc::new);
        let session_arc2 = session_arc1.clone();
        
        let revoker = if device.kind == AutoRouted {
            let err_cb_arc2  = err_cb_arc.clone();

            match device.direction {
                WasapiDirection::Capture => MediaDevice::DefaultAudioCaptureDeviceChanged(move |_, _| err_cb_arc2.lock()(anyhow!("device changed"))),
                WasapiDirection::Render  => MediaDevice::DefaultAudioRenderDeviceChanged (move |_, _| err_cb_arc2.lock()(anyhow!("device changed")))
            }
            .pipe(SendSync)
            .pipe(Some)
        } else {
            None
        };
        
        thread::Builder::new()
            .name("cpal_wasapi_processing".to_owned())
            .spawn(move || {
                 // RAII guards
                let _revoker = revoker;
                let _priority = RtPriority::new();

                _ = session_arc1.run_loop(
                    &buffer_event,
                    &{ processor }.0, // because move semantics
                    &mut scratch,
                    &mut data_cb,
                    fn_process,
                    pcm,
                    endpoint_config.channel_count().get() as _,
                )
                .map_err(|error| err_cb_arc.lock()(error));
            })?;

        Ok(Self(session_arc2))
    }
}

impl traits::Client for Client {
    fn start(&mut self) -> CpalResult<()> {
        self.0.audio_client.start_stream().map_err(CpalError::from)
    }

    fn pause(&mut self) -> CpalResult<()> {
        self.0.audio_client.stop_stream().map_err(CpalError::from)
    }

    fn stop(&mut self, timeout: Option<Duration>) -> CpalResult<()> {
        if self.0.stream_state.get() == StreamState::Halted {
            return Ok(());
        }

        self.0.stream_state.set(StreamState::Draining, false)?;

        let wait_success = self
            .0
            .stream_state
            .event()
            .wait_single(timeout)?;

        self.0.audio_client.stop_stream()?;
        self.0.audio_client.reset_stream()?;

        wait_success.ok_or(anyhow!("timeout expired"))
    }

    fn now(&mut self) -> CpalResult<StreamInstant> {
        self.0
            .audio_clock
            .get_position()?
            .1
            .pipe(|_hns| todo2::<StreamInstant>(""))
            .pipe(Ok)
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        _ = self.0.stream_state.set(StreamState::Exit, false);
    }
}