pub mod scratch_buffer;

use super::utils::*;
use crate::*;
use std::fmt::Debug;
use std::mem::MaybeUninit;
use std::sync::Arc;
use windows_core::EventRevoker;
use parking_lot::{Condvar, Mutex};
use wasapi::{AudioCaptureClient, AudioClient, AudioClock, AudioRenderClient, Handle};
use super::bindings::{QueryPerformanceCounter, QueryPerformanceFrequency};
use self::StreamState::{Exit, Halted};
use self::scratch_buffer::ScratchBuffer;

pub type ProcessorGetter<Processor> = fn(&AudioClient) -> Result<Processor, WasapiRsError>;

pub type FnProcess<Processor, DataCallback> = fn(
    audio_client : &AudioClient,
    processor    : &Processor,
    scratch_buf  : &mut ScratchBuffer,
    data_callback: &mut DataCallback
) -> Result<(), WasapiRsError>;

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

impl<DataCb> Context<DataCb> {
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

impl Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shared").field("audio_clock", &self.audio_clock).field("audio_client", &self.audio_client).field("stream_state", &self.stream_state).field("condvar", &self.condvar).finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamState {
    Running,
    Halted, 
    Exit
}

pub fn capture(
    _audio_client : &AudioClient, // only here to match the function signature of [`output`]
    capture_client: &AudioCaptureClient,
    scratch       : &mut ScratchBuffer,
    data_callback : &mut (impl FnMut(&[&[u8]], &CallbackInfo) + Send + 'static)
) -> Result<(), WasapiRsError> {
    let (frame_count, buffer_info) = capture_client.read_from_device(scratch.full())?;
    let packet = scratch.n_frames(frame_count as _);

    if buffer_info.flags.silent {
        packet.fill(0); // all sample formats that WASAPI supports use zero for silence
    }

    data_callback(&[packet], &todo2("cbi"));

    Ok(())
}

pub fn render(
    audio_client : &AudioClient,
    render_client: &AudioRenderClient,
    scratch      : &mut ScratchBuffer,
    data_callback: &mut (impl FnMut(&mut [&mut [u8]], &CallbackInfo) + Send + 'static)
) -> Result<(), WasapiRsError> {
    let frame_count  = audio_client.get_available_space_in_frames()?;
    let data = scratch.n_frames(frame_count as _);

    data_callback(&mut [data], &todo2("cbi"));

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