use std::alloc::{AllocError, Allocator, Global, Layout};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};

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