use std::mem::transmute;
use std::sync::atomic::{AtomicU8, Ordering};

use tap::Pipe;

use crate::host::wasapi::os::WindowsResult;

use super::super::os::Event;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamState {
    Running,
    Draining,
    Halted,
    Exit
}

#[derive(Debug)]
pub struct WaitableStreamState {
    atomic: AtomicU8,
    event: Event
}

impl WaitableStreamState {
    pub fn new() -> WindowsResult<Self> {
        Self {
            atomic: AtomicU8::new(StreamState::Halted as _),
            event: Event::new()
        }
        .pipe(Ok)
    }

    #[must_use]
    pub fn get(&self) -> StreamState {
        unsafe { transmute(self.atomic.load(Ordering::Relaxed)) }
    }

    pub fn set(&self, value: StreamState, signal: bool) -> WindowsResult<()> {
        self.atomic.store(value as _, Ordering::Relaxed);
        if signal {
            self.event.set_signaled()?;
        }
        Ok(())
    }

    #[must_use]
    pub const fn event(&self) -> &Event {
        &self.event
    }
}