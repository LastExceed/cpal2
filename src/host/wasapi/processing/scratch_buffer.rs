use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::slice;

pub struct ScratchBuffer {
    ptr: *mut u8,
    layout: Layout,
    frame_size: usize,
    total_frames: usize,
}

unsafe impl Send for ScratchBuffer {}
unsafe impl Sync for ScratchBuffer {}

impl ScratchBuffer {
    pub fn new(total_frames: usize, frame_size: usize) -> Self {
        let layout = Layout::from_size_align(total_frames * frame_size, frame_size).unwrap();
        let ptr    = unsafe { alloc_zeroed(layout) };

        Self { ptr, layout, frame_size, total_frames }
    }

    pub fn full(&mut self) -> &mut [u8] {
        self.n_frames(self.total_frames)
    }
    
    pub fn n_frames(&mut self, n: usize) -> &mut [u8] {
        assert!(n <= self.total_frames, "allocation capacity exceeded");
        
        unsafe { slice::from_raw_parts_mut(self.ptr, n * self.frame_size) }
    }
}

impl Drop for ScratchBuffer {
    fn drop(&mut self) {
        unsafe { dealloc(self.ptr, self.layout); }
    }
}