use winks::stream::{LoopingStream, LoopingStreamState};

use crate::{traits, data_cb_type, error_cb_type, CpalResult};
use crate::time::{Correlation, StreamInstant};

use std::thread::JoinHandle;
use std::sync::atomic::AtomicBool;

// ack I forgot to make LoopingStream `Send` in winks v0.5.0
unsafe impl Send for SendableLoopingStream {}

pub const DUMMY_TS: Correlation = Correlation { position: 0, timestamp: StreamInstant(0) };

pub struct SendableLoopingStream(pub LoopingStream);

pub struct Control {
    quit:   AtomicBool,
    paused: AtomicBool,
}

impl Default for Control {
    fn default() -> Self {
        Self {
            quit:   AtomicBool::new(false),
            paused: AtomicBool::new(true ),
        }
    }
}

pub struct Stream {
	pub(crate) worker: JoinHandle<()>,
	pub(crate) control: Control,
}

impl traits::Stream for Stream {
	fn now(&mut self) -> CpalResult<crate::time::Correlation> {
		todo!()
	}
}

impl traits::Pause for Stream {
	fn start(&mut self) -> CpalResult<()> { self.control.paused.store(false, std::sync::atomic::Ordering::Relaxed); Ok(()) }
	fn pause(&mut self) -> CpalResult<()> { self.control.paused.store(true , std::sync::atomic::Ordering::Relaxed); Ok(()) }
}


pub fn worker_loop(
    stream: SendableLoopingStream,
    mut data_cb :  data_cb_type!(),
    mut error_cb: error_cb_type!(),
    capture: bool,
) {
    let SendableLoopingStream(mut stream) = stream;

    if let Err(e) = stream.set_state(LoopingStreamState::Aquire) {
        error_cb(e.into());
        return;
    }
    if let Err(e) = stream.set_state(LoopingStreamState::Pause) {
        error_cb(e.into());
        return;
    }

    // Stream was made with 2 notifs ('double buffering')
    // pre-fill both halves before Run
    let buffer_size = stream.buffer_size();
    let half = buffer_size / 2;

    for i in 0..2 {
        if capture {
            let ptr = unsafe { stream.buffer_ptr().add(i * half) };
            let slice = unsafe { std::slice::from_raw_parts(ptr, half) };
            let input = [slice];
            data_cb(&input, &mut [], &DUMMY_TS);
        } else {
            let ptr = unsafe { stream.buffer_ptr_mut().add(i * half) };
            let slice = unsafe { std::slice::from_raw_parts_mut(ptr, half) };
            let mut output = [slice];
            data_cb(&[], &mut output, &DUMMY_TS);
        }
    }

    if let Err(e) = stream.set_state(LoopingStreamState::Run) {
        error_cb(e.into());
        return;
    }

    // stream cycle
    loop {
        match stream.wait_for_notification(1000) { // magic numbers
            Ok(()) => {
                let hw_offset = if capture {
                    match stream.write_offset() {
                        Ok(o) => o,
                        Err(e) => { error_cb(e.into()); break; }
                    }
                } else {
                    match stream.play_offset() {
                        Ok(o) => o,
                        Err(e) => { error_cb(e.into()); break; }
                    }
                };
                let half_idx = 1 - (hw_offset >= half) as usize;

                if capture {
                    let ptr = unsafe { stream.buffer_ptr().add(half_idx * half) };
                    let slice = unsafe { std::slice::from_raw_parts(ptr, half) };
                    let input = [slice];
                    let mut output: [&mut [u8]; 0] = [];
                    data_cb(&input, &mut output, &DUMMY_TS);
                } else {
                    let ptr = unsafe { stream.buffer_ptr_mut().add(half_idx * half) };
                    let slice = unsafe { std::slice::from_raw_parts_mut(ptr, half) };
                    let mut output = [slice];
                    data_cb(&[], &mut output, &DUMMY_TS);
                }

                if stream.barrier() {
                    std::sync::atomic::fence(std::sync::atomic::Ordering::SeqCst);
                }
            }
            Err(e) => {
                error_cb(e.into());
                break;
            }
        }
    }
}