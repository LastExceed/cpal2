pub mod scratch_buffer;
pub mod stream_state;

use super::os::{Event, WindowsResult};
use super::utils::*;
use crate::sample::Scalar;
use crate::*;
use std::mem::MaybeUninit;
use tap::Pipe;
use wasapi::{AudioCaptureClient, AudioClient, AudioClock, AudioRenderClient, Handle};
use super::os::bindings::{QueryPerformanceCounter, QueryPerformanceFrequency};
use self::scratch_buffer::ScratchBuffer;
use self::stream_state::{StreamState::*, WaitableStreamState};

/// Shared between the `Client` struct and the processing thread
pub struct Session {
    pub audio_client: SendSync<AudioClient>,
    pub audio_clock : SendSync<AudioClock>,
    pub stream_state: WaitableStreamState,
}

impl Session {
    #[expect(clippy::too_many_arguments, reason = "this is basically just the capture context of the thread spawn closure written out")]
    pub fn run_loop<Processor, DataCallback>(
        &self,
        buffer_event : &Handle,
        processor    : &Processor,
        scratch_buf  : &mut ScratchBuffer,
        data_callback: &mut DataCallback,
        fn_process   : FnProcess<Processor, DataCallback>,
        sample_format: sample::Pcm,
        channel_count: usize
    ) -> Result<(), CpalError> {    
        loop {
            wait_event(&self.stream_state, buffer_event, None)?;

            #[deny(nonstandard_style, reason = "prevent accidental wildcard patterns")]
            match self.stream_state.get() {
                Running => fn_process(
                    &self.audio_client,
                    processor,
                    data_callback,
                    scratch_buf,
                    sample_format,
                    channel_count
                )?,

                Draining if self.audio_client.get_current_padding()? > 0
                         => continue,

                Draining => self.stream_state.set(Halted, true)?,

                Halted   => continue,

                Exit     => break Ok(())
            }
        }
    }
}

fn wait_event(
    stream_state: &WaitableStreamState,
    buffer_event: &Handle,
    timeout     : Option<Duration>
) -> WindowsResult<Option<usize>> {
    let state_event = stream_state.event();

    if stream_state.get() == Halted {
        // The engine signals the buffer event even if the stream is halted
        // So we need to ignore it here
        return state_event
            .wait_single(timeout)?
            .then_some(0)
            .pipe(Ok);
    }

    let events = [
        buffer_event.as_handle().0,
        state_event.as_raw()
    ];

    Event::wait_multiple(&events, timeout)
}

pub type FnGetProcessor<Processor> = fn(&AudioClient) -> Result<Processor, WasapiRsError>;

pub type FnProcess<Processor, DataCallback> = fn(
    audio_client : &AudioClient,
    processor    : &Processor,
    data_callback: &mut DataCallback,
    scratch_buf  : &mut ScratchBuffer,
    sample_format: sample::Pcm,
    channel_count: usize
) -> Result<(), WasapiRsError>;

pub fn capture(
    _audio_client : &AudioClient, // only here to match the function signature of [`render`]
    capture_client: &AudioCaptureClient,
    data_callback : &mut data_cb_type!(),
    scratch_buf   : &mut ScratchBuffer,
    sample_format : sample::Pcm,
    channel_count : usize
) -> Result<(), WasapiRsError> {
    let scratch = scratch_buf.slice();
    
    let (frame_count, buffer_info) = capture_client.read_from_device(scratch)?;
    let byte_count = frame_count as usize * channel_count * sample_format.scalar.align();
    let data = &mut scratch[..byte_count];

    if buffer_info.flags.silent {
        // all sample formats that WASAPI supports use zero for silence
        data.fill(0);
    } else if let Scalar::Integer { align: 4, bits: 24 } = sample_format.scalar {
        // WASAPI stores I24 in the upper bits
        shift_down(data);
    }

    data_callback(&[data], &mut [], &todo2("cbi"));

    Ok(())
}

pub fn render(
    audio_client : &AudioClient,
    render_client: &AudioRenderClient,
    data_callback: &mut data_cb_type!(),
    scratch_buf  : &mut ScratchBuffer,
    sample_format: sample::Pcm,
    channel_count: usize
) -> Result<(), WasapiRsError> {
    let frame_count  = audio_client.get_available_space_in_frames()? as usize;
    let byte_count = frame_count * channel_count * sample_format.scalar.align();

    let data = &mut scratch_buf.slice()[..byte_count];
    data_callback(&[], &mut [data], &todo2("cbi"));

    if let Scalar::Integer { align: 4, bits: 24 } = sample_format.scalar {
        // WASAPI stores I24 in the upper bits
        shift_up(data);
    }

    render_client.write_to_device(data, None)
}

fn shift_down(data: &mut [u8]) {
    for sample in bytemuck::cast_slice_mut::<u8, i32>(data) {
        *sample >>= u8::BITS;
    }
}

fn shift_up(data: &mut [u8]) {
    for sample in bytemuck::cast_slice_mut::<u8, i32>(data) {
        *sample <<= u8::BITS;
    }
}

fn now_hns() -> u64 {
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