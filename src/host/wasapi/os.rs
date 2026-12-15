pub mod bindings;

use crate::CpalResult;
use self::bindings::{CreateEventW, DWORD, HANDLE, INFINITE, SetEvent, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT, WaitForMultipleObjects, WaitForSingleObject, CloseHandle, CoTaskMemFree, GetCurrentThread, LPOLESTR, SetThreadPriority, StringFromIID, THREAD_PRIORITY_IDLE, THREAD_PRIORITY_TIME_CRITICAL};
use std::time::Duration;
use audio_thread_priority::{RtPriorityHandle, demote_current_thread_from_real_time, promote_current_thread_to_real_time};
use tap::Pipe;
use windows_core::GUID;

pub type WindowsError     = windows_core::Error;
pub type WindowsResult<T> = Result<T, WindowsError>;

pub struct RtPriority(Option<RtPriorityHandle>);

impl RtPriority {
	pub fn new() -> CpalResult<Self> {
		match promote_current_thread_to_real_time(1, 1) {
			Ok(handle) => Some(handle),
			Err(_) => {
				unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL).ok()? };
				None
			},
		}
		.pipe(Self)
		.pipe(Ok)
	}
}

impl Drop for RtPriority {
    fn drop(&mut self) {
        if let Some(handle) = self.0.take() {
            let _ = demote_current_thread_from_real_time(handle);
        } else {
			let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_IDLE) };
		}
    }
}

#[derive(Debug)]
pub struct Event(HANDLE);

unsafe impl Send for Event {}
unsafe impl Sync for Event {}

// because the windows SDK is very consistent and would obviously never use
// 3 distinct types for constants returned by the same function
const WAIT_OBJECT_0_: DWORD = WAIT_OBJECT_0.0 as _;
const WAIT_TIMEOUT_ : DWORD = WAIT_TIMEOUT as _;
const WAIT_FAILED_  : DWORD = WAIT_FAILED;

impl Event {
    pub fn new() -> Self {
        unsafe { CreateEventW(None, false, false, None) }.pipe(Self)
    }

    pub const fn as_raw(&self) -> HANDLE {
        self.0
    }

    pub fn set_signaled(&self) -> Result<(), WindowsError> {
        unsafe { SetEvent(self.0).ok() }
    }

    pub fn wait_single(&self, timeout: Option<Duration>) -> WindowsResult<bool> {
        let millis = timeout.map_or(INFINITE, |duration| duration.as_millis() as _);
        match unsafe { WaitForSingleObject(self.0, millis) } {
            WAIT_OBJECT_0_ => Ok(true),
            WAIT_TIMEOUT_ => Ok(false),
            WAIT_FAILED_ => Err(windows_core::Error::from_thread()),
            _           => unreachable!()
        }
    }

    pub fn wait_multiple(events: &[HANDLE], timeout: Option<Duration>) -> WindowsResult<Option<usize>> {
        let dwmilliseconds = timeout.map_or(INFINITE, |duration| duration.as_millis() as _);
        let wait_event = unsafe { WaitForMultipleObjects(events.len() as _, events.as_ptr(), false, dwmilliseconds) };

        #[deny(nonstandard_style, reason = "prevent accidental wildcards")]
        match wait_event {
            WAIT_TIMEOUT_ => Ok(None),
            WAIT_FAILED_  => Err(windows_core::Error::from_thread()),
            i             => Ok(Some(i as _))
        }
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        _ = unsafe { CloseHandle(self.0) };
    }
}

pub struct OleString(pub LPOLESTR);

impl OleString {
    pub fn from_iid(iid: &GUID) -> Result<Self, WindowsError> {
        let mut out = LPOLESTR::default();
        unsafe {
            StringFromIID(iid, &raw mut out).ok()?;
            
        }
        
        Ok(Self(out))
    }
}

impl Drop for OleString {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(self.0.cast()) };
    }
}