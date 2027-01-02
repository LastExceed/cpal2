use winks::stream::{LoopingStream, LoopingStreamState};

use crate::{CallbackInfo, data_cb_type, error_cb_type};

// ack I forgot to make LoopingStream `Send` in winks v0.5.0
unsafe impl Send for SendableLoopingStream {}

pub struct SendableLoopingStream(pub LoopingStream);

pub fn worker_loop(
    stream: SendableLoopingStream,
    mut data_cb :  data_cb_type!(),
    mut error_cb: error_cb_type!(),
    input: bool,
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

    // Stream was made with 2 notifcs ('double buffering')
    // pre-fill both halves before Run
    let buffer_size = stream.buffer_size();
    let half = buffer_size / 2;

    for i in 0..2 {
        let ptr = unsafe { stream.buffer_ptr_mut().add(i * half) };
        let slice = unsafe { std::slice::from_raw_parts_mut(ptr, half) };
        let mut output = [slice];
        data_cb(&[], &mut output, time::Correlation::NYI);
    }

    if let Err(e) = stream.set_state(LoopingStreamState::Run) {
        error_cb(e.into());
        return;
    }

    // stream cycle
    loop {
        match stream.wait_for_notification(1000) {
            Ok(()) => {
                // Render logic only atm
                let playing_half = match stream.play_offset() {
                    Ok(offset) => (offset >= half) as usize,
                    Err(e) => {
                        error_cb(e.into());
                        break;
                    }
                };
                let fill_half = 1 - playing_half;

                let ptr = unsafe { stream.buffer_ptr_mut().add(fill_half * half) };
                let slice = unsafe { std::slice::from_raw_parts_mut(ptr, half) };

                // invert for cap
                let mut output = [slice];
                data_cb(&[], &mut output, time::Correlation::NYI);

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