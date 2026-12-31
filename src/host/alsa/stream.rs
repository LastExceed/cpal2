use crate::{
    time::Correlation,
    error_cb_type,
    data_cb_type,
    CpalResult,
    CpalError,
    traits,
};

use alsa::pcm::{Frames, PCM};

use std::sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}};
use std::thread::{self, JoinHandle};

struct Control {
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
    control: Arc<Control>,
    thread: Option<JoinHandle<()>>,
}

impl Stream {
    pub fn spawn(
        capture : Option<PCM>,
        playback: Option<PCM>,
        data_cb     :  data_cb_type!(),
        mut error_cb: error_cb_type!(),
    ) -> CpalResult<Self> {
        let control = Arc::new(Control::default());
        let shared = control.clone();
        let thread = thread::Builder::new()
        .name("cpal_alsa_io".into())
        .spawn(move || {
            if let Err(e) = run(capture, playback, &shared, data_cb, &mut error_cb) {
                error_cb(e.into()); // [TODO] proper mapping once errors are established
            }
        })
        .map_err(|e| {
            anyhow::anyhow!("Failed to spawn ALSA worker thread: {e}")
        })?;

        Ok(Self { control, thread: Some(thread) })
    }

    pub fn pause(&self) { self.control.paused.store(true , Relaxed) }
    pub fn play (&self) { self.control.paused.store(false, Relaxed) }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.control.quit.store(true, Relaxed);
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

impl traits::Stream for Stream {
    fn now(&mut self) -> crate::CpalResult<Correlation> {
        todo!()
    }
}

fn period_bytes(pcm: &PCM) -> alsa::Result<usize> {
    let hwp = pcm.hw_params_current()?;
    let period = hwp.get_period_size()?;
    Ok(pcm.frames_to_bytes(period) as usize)
}

/// (Re)start from any state.
/// note: so that this is generic for simplex and duplex, calls are repeated,
/// so for linked handles they're redundant
fn restart(capture: Option<&PCM>, playback: Option<&PCM>) -> alsa::Result<()> {
    for p in [capture, playback].into_iter().flatten() { let _ = p.drop(); }
    for p in [capture, playback].into_iter().flatten() { p.prepare()?; }
    if let Some(p) = playback {
        let hwp = p.hw_params_current()?;
        let buffer = hwp.get_buffer_size()?;
        let period = hwp.get_period_size()?;

        // [TODO]: cpal2 equivalent of cpal1's `fill_equilibrium`
        let silence = vec![0u8; p.frames_to_bytes((buffer - period) as Frames) as usize];
        p.io_bytes().writei(&silence)?;
    }
    // starting capture also starts linked playback
    match capture.or(playback) {
        Some(p) => p.start(),
        None => Ok(()),
    }
}

fn run(
    capture : Option<PCM>,
    playback: Option<PCM>,
    control: &Control,
    mut data_cb: data_cb_type!(),
    error_cb   : &mut (impl FnMut(CpalError) + Send),
) -> alsa::Result<()> {
    let (play, cap) = (playback.as_ref(), capture.as_ref());
    let mut input  = vec![0; cap .map(period_bytes).transpose()?.unwrap_or(0)];
    let mut output = vec![0; play.map(period_bytes).transpose()?.unwrap_or(0)];

    let Some(clock) = cap.or(play) else { return Ok(()) };
    let mut running = false;

    while !control.quit.load(Relaxed) {
        if control.paused.load(Relaxed) {
            if running {
                for p in [cap, play].into_iter().flatten() { let _ = p.drop(); }
                running = false;
            }
            thread::sleep(std::time::Duration::from_millis(10));
            continue;
        }
        if !running {
            restart(play, cap)?;
            running = true;
        }

        let result = (|| -> alsa::Result<()> {
            if !clock.wait(Some(100))? { return Ok(()); }

            let mut in_len = 0;
            let mut out_len = output.len();
            if let Some(c) = cap {
                let frames = c.io_bytes().readi(&mut input)? as Frames;
                in_len = c.frames_to_bytes(frames) as usize;
                if let Some(p) = play {
                    out_len = out_len.min(p.frames_to_bytes(frames) as usize);
                }
            }

            output[..out_len].fill(0);

            // [TODO]: currently interleaved only, one per dir (none if absent)
            let      inputs     = [&     input[.. in_len]];
            let mut outputs = [&mut output[..out_len]];
            data_cb(
                &inputs[..usize::from(cap.is_some())],
                &mut outputs[..usize::from(play.is_some())],
                &Correlation {
                    timestamp: crate::time::StreamInstant(0),
                    position: 0,
                },
            );

            if let Some(p) = play {
                p.io_bytes().writei(&output[..out_len])?;
            }
            Ok(())
        })();

        if let Err(e) = result {
            // [TODO, after error types are added]: conversion from alsa::Error to a proper stream error type
            error_cb(e.into());
            running = false;
        }
    }
    Ok(())
}