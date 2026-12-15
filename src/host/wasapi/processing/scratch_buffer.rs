use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::slice;

pub struct ScratchBuffer {
    pub ptr: *mut u8,
    pub layout: Layout
}

unsafe impl Send for ScratchBuffer {}
unsafe impl Sync for ScratchBuffer {}

impl ScratchBuffer {
    pub fn new(size: usize, align: usize) -> Self {
        let layout = Layout::from_size_align(size, align).unwrap();
        let ptr    = unsafe { alloc_zeroed(layout) };

        Self { ptr, layout }
    }

    pub fn slice(&mut self) -> &mut [u8] {
        unsafe {
            slice::from_raw_parts_mut(
                self.ptr,
                self.layout.size()
            )
        }
    }
}

impl Drop for ScratchBuffer {
    fn drop(&mut self) {
        unsafe { dealloc(self.ptr, self.layout) };
    }
}