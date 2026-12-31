pub mod scratch_buffer;

use super::utils::*;
use crate::time::{Correlation, StreamInstant};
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
#[derive(Debug)]
pub struct Shared {
    pub audio_clock : AudioClock,
    pub audio_client: AudioClient,
    pub stream_state: Mutex<StreamState>,
    pub condvar     : Condvar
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
    data_callback : &mut (impl FnMut(&[&[u8]], &Correlation) + Send + 'static)
) -> Result<(), WasapiRsError> {
    let (frame_count, buffer_info) = capture_client.read_from_device(scratch.full())?;
    let packet = scratch.n_frames(frame_count as _);

    if buffer_info.flags.silent {
        packet.fill(0); // all sample formats that WASAPI supports use zero for silence
    }
    
    let time = Correlation {
        position : buffer_info.index as _,
        timestamp: StreamInstant::from_hns(buffer_info.timestamp),
    };

    data_callback(&[packet], &time);

    Ok(())
}

pub fn render(
    audio_client : &AudioClient,
    render_client: &AudioRenderClient,
    scratch      : &mut ScratchBuffer,
    data_callback: &mut (impl FnMut(&mut [&mut [u8]], &Correlation) + Send + 'static)
) -> Result<(), WasapiRsError> {
    let frame_count  = audio_client.get_available_space_in_frames()?;
    let data = scratch.n_frames(frame_count as _);

    let time = Correlation {
        position : todo2("dunno where to get this, IAudioClock is not rt safe"),
        timestamp: StreamInstant::from_hns(now_hns())
    };
    
    data_callback(&mut [data], &time);

    render_client.write_to_device(data, None)
}

fn now_hns() -> u64 {
    let mut count = MaybeUninit::uninit();
    let mut freq  = MaybeUninit::uninit();

    let hns = unsafe {
        QueryPerformanceCounter (count.as_mut_ptr()).unwrap(); // infallible since Windows XP
        QueryPerformanceFrequency(freq.as_mut_ptr()).unwrap(); // infallible since Windows XP

        count.assume_init().QuadPart as i128
            * 10_000_000
            / freq.assume_init().QuadPart as i128
    };

    hns as _
}