pub mod scratch_buffer;

use super::os::RtPriority;
use super::utils::*;
use crate::utils::SendSync;
use crate::*;
use std::mem::MaybeUninit;
use std::sync::Arc;
use std::thread;
use windows_core::EventRevoker;
use parking_lot::{Condvar, Mutex};
use tap::Pipe;
use wasapi::{AudioCaptureClient, AudioClient, AudioClock, AudioRenderClient, Handle};
use super::os::bindings::{QueryPerformanceCounter, QueryPerformanceFrequency};
use self::StreamState::{Exit, Halted};
use self::scratch_buffer::ScratchBuffer;

pub type FnGetProcessor<Processor> = fn(&AudioClient) -> Result<Processor, WasapiRsError>;

pub type FnProcess<Processor, DataCallback> = fn(
    audio_client : &AudioClient,
    processor    : &Processor,
    scratch_buf  : &mut ScratchBuffer,
    data_callback: &mut DataCallback
) -> Result<(), WasapiRsError>;


pub fn spawn_thread<Processor, DataCb, ErrorCb>(
    get_processor: FnGetProcessor<Processor>,
    process      : FnProcess<Processor, DataCb>,
    mut context  : Context<DataCb>,
    error_cb     : Arc<Mutex<ErrorCb>>
) -> CpalResult<()>
where
    Processor: 'static,
    DataCb: FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static,
    ErrorCb: FnMut(CpalError) + Send + 'static
{
    let processor = context
        .shared
        .audio_client
        .pipe_ref(get_processor)?
        .pipe(SendSync);
    
    thread::Builder::new()
        .name("cpal_wasapi_processing".to_owned())
        .spawn(move || {
            let _priority = RtPriority::new(); // RAII guard

            _ = context.run_loop(&{ processor }.0, process)
                .map_err(|error| error_cb.lock()(error));
        })?;

        Ok(())
}

pub struct Context<DataCb> {
    pub buffer_event : Handle,
    pub scratch      : ScratchBuffer,
    pub data_cb      : DataCb,
    pub _dcc_revoker : Option<EventRevoker>,
    pub shared       : Arc<Shared>
}

// TODO: verify that `EventRevoker`is agile
unsafe impl<DataCb> Send for Context<DataCb> {}
unsafe impl<DataCb> Sync for Context<DataCb> {}

impl<DataCb: FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static> Context<DataCb> {
    pub fn run_loop<Processor>(
        &mut self,
        processor    : &Processor,
        fn_process   : FnProcess<Processor, DataCb>
    ) -> Result<(), CpalError> { 
        loop {
            let mut guard = self.shared.stream_state.lock();
            self.shared.condvar.wait_while(&mut guard, |ss| *ss == Halted);
            if *guard == Exit {
                break;
            }
            drop(guard);

            fn_process(&self.shared.audio_client, processor, &mut self.scratch, &mut self.data_cb)?;
            
            self.buffer_event.wait_for_event(u32::MAX)?;
        }
        
        Ok(())
    }
}

/// Shared between the `Stream` struct and the processing thread
pub struct Shared {
    pub audio_clock : AudioClock,
    pub audio_client: AudioClient,
    pub stream_state: Mutex<StreamState>,
    pub condvar     : Condvar
}

// SAFETY: <https://github.com/HEnquist/wasapi-rs/issues/95>
unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamState {
    Running,
    Halted, 
    Exit
}

pub fn input(
    _audio_client : &AudioClient, // only here to match the function signature of [`output`]
    capture_client: &AudioCaptureClient,
    scratch       : &mut ScratchBuffer,
    data_callback : &mut data_cb_type!()
) -> Result<(), WasapiRsError> {
    let (frame_count, buffer_info) = capture_client.read_from_device(scratch.full())?;
    let packet = scratch.n_frames(frame_count as _);

    if buffer_info.flags.silent {
        packet.fill(0); // all sample formats that WASAPI supports use zero for silence
    }

    data_callback(&[packet], &mut [], &todo2("cbi"));

    Ok(())
}

pub fn output(
    audio_client : &AudioClient,
    render_client: &AudioRenderClient,
    scratch      : &mut ScratchBuffer,
    data_callback: &mut data_cb_type!()
) -> Result<(), WasapiRsError> {
    let frame_count  = audio_client.get_available_space_in_frames()?;
    let data = scratch.n_frames(frame_count as _);

    data_callback(&[], &mut [data], &todo2("cbi"));

    render_client.write_to_device(data, None)
}

fn _now_hns() -> u64 {
    let mut count = MaybeUninit::uninit();
    let mut freq = MaybeUninit::uninit();

    let hns = unsafe {
        QueryPerformanceCounter (count.as_mut_ptr()).unwrap(); // infallible since Windows XP
        QueryPerformanceFrequency(freq.as_mut_ptr()).unwrap(); // infallible since Windows XP

        count.assume_init().QuadPart as i128
            * 10_000_000
            / freq.assume_init().QuadPart as i128
    };

    hns as _
}