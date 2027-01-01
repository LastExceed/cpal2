#![allow(dead_code, reason = "host dependent")]

use std::alloc::{AllocError, Allocator, Global, Layout};
use std::ops::{Deref, DerefMut};
use std::ptr::NonNull;
use std::slice;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::SampleRate;

pub const COMMON_SAMPLE_RATES: &[SampleRate] = &[
         5_512,              8_000,
        11_025,     12_000, 16_000,
        22_050,     24_000, 32_000,
        44_100,     48_000, 64_000,
        88_200,     96_000,
       176_400,    192_000,
       352_800,    384_000,
       705_600,    768_000,
     1_411_200,  1_536_000,
     2_822_400,  3_072_000,
     5_644_800,  6_144_000,
    11_289_600, 12_288_000,
    22_579_200, 24_576_000,
];

pub struct PreAlloc {
	layout  : Layout,
	ptr     : NonNull<[u8]>,
	occupied: AtomicBool
}

unsafe impl Send for PreAlloc {}

impl PreAlloc {
	pub fn new(capacity: usize) -> Self {
		let layout = Layout::array::<&mut [u8]>(capacity).unwrap();
		let ptr = Global.allocate(layout).unwrap();
		Self { layout, ptr, occupied: AtomicBool::new(false) }
	}
}

unsafe impl Allocator for PreAlloc {
	fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
		if layout != self.layout || self.occupied.swap(true, Ordering::AcqRel) {
			return Err(AllocError);
		}
		
		Ok(self.ptr)
	}

	unsafe fn deallocate(&self, _: NonNull<u8>, _: Layout) {
		self.occupied.store(false, Ordering::Release);
	}
}

impl Drop for PreAlloc {
	fn drop(&mut self) {
		unsafe { Global.deallocate(self.ptr.cast(), self.layout); }
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SendSync<T>(pub T);

unsafe impl<T> Send for SendSync<T> {}
unsafe impl<T> Sync for SendSync<T> {}

impl<T> Deref for SendSync<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T> DerefMut for SendSync<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

pub const fn demote<'outer, 'inner: 'outer>(mutable: &'outer mut [&'inner mut [u8]]) -> &'outer [&'inner [u8]] {
    // SAFETY:
	// The clankers tell me this is illegal,
	// but miri sees nothing wrong with it, and neither do I.
    unsafe {
        slice::from_raw_parts(mutable.as_ptr().cast(), mutable.len())
    }
}