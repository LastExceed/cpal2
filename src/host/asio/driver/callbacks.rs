use anyhow::anyhow;
use azo::sys::{
    AsioMessage, Bool, BufferSwitch, BufferSwitchTimeInfo, Callbacks as FnPointers,
    MessageSelector, SampleRateDidChange, Time,
};
use closure_ffi::BareFnMutSync;
use parking_lot::Mutex;
use std::ffi::{c_long, c_void};
use std::fmt::{self, Debug, Formatter};
use std::marker::PhantomPinned;
use std::pin::Pin;
use std::ptr::{NonNull, slice_from_raw_parts_mut};
use std::slice;
use std::sync::Arc;
use tap::{Conv, Pipe};
use crate::config::{FlowConfig, TopologyConfig};
use crate::time::{Correlation, StreamInstant};
use crate::*;

/// workaround until `#![feature(type_alias_impl_trait)]` is stabilized
macro_rules! context_handle_type {
    () => { Arc<Mutex<Context<data_cb_type!(), error_cb_type!()>>> };
}

const ASIO_VERSION_MAJOR: c_long = 2;

const SUPPORTED_MESSAGE_SELECTORS: &[MessageSelector] = &[
    MessageSelector::SELECTOR_SUPPORTED,
    MessageSelector::ENGINE_VERSION,
    MessageSelector::RESET_REQUEST,
    MessageSelector::BUFFER_SIZE_CHANGE,
    MessageSelector::RESYNC_REQUEST,
    MessageSelector::LATENCIES_CHANGED,
    MessageSelector::SUPPORTS_TIME_INFO,
    MessageSelector::SUPPORTS_TIME_CODE,
    MessageSelector::OVERLOAD,
];

type Bare<T> = BareFnMutSync<'static, T>;

#[derive(Debug)]
pub struct Callbacks {
    pointers: FnPointers,
    closures: Closures,
    _marker : PhantomPinned,
}

impl Callbacks {
    #[expect(clippy::clone_on_ref_ptr, reason = "sufficiently obvious from name")]
    #[expect(clippy::type_complexity, reason = "see `context_handle_type!()`")]
    pub fn new(
        data_cb    : data_cb_type!(),
        error_cb   : error_cb_type!()
    ) -> (Pin<Box<Self>>, context_handle_type!()) {
        let context_handle = Context {
            data_cb,
            error_cb,
            slices: None // we only get the buffer pointers *after* we handed over the callback pointers
        }
        .pipe(Mutex::new)
        .pipe(Arc::new);

        // We can only assign the fn pointers *after* the struct is pinned, but unlike regular raw pointers,
        // fn pointers are implicitly non-nullable, so letting them dangle even momentarily is UB.
        // We avoid this by filling in static no-op functions as placeholders.
        let mut pinned = Self {
            pointers: FnPointers::NOOP,
            closures: Closures::new(context_handle.clone()),
            _marker: PhantomPinned
        }
        .pipe(Box::pin);
    
        // SAFETY:
        // We just created the struct, so there is nothing relying on it being pinned yet.
        let mutable = unsafe { pinned.as_mut().get_unchecked_mut() };
        mutable.pointers = mutable.closures.to_pointers();
        
        (pinned, context_handle)
    }
    
    pub const fn fn_pointers(&self) -> &FnPointers {
        &self.pointers
    }

}

struct Closures {
    buffer_switch          : Bare<BufferSwitch>,
    sample_rate_did_change : Bare<SampleRateDidChange>,
    asio_message           : Bare<AsioMessage>,
    buffer_switch_time_info: Bare<BufferSwitchTimeInfo>,
}

impl Closures {
    #[expect(clippy::clone_on_ref_ptr, reason = "sufficiently obvious from name")]
    fn new(context_handle: context_handle_type!()) -> Self {
        let context_handle2 = context_handle.clone();
        let context_handle3 = context_handle.clone();
        let context_handle4 = context_handle.clone();

        Self {
            buffer_switch          : Bare::new_system(move |buffer_side, direct_process          | context_handle .lock().on_cb_buffer_switch(buffer_side, direct_process)                    ),
            sample_rate_did_change : Bare::new_system(move |new_rate                             | context_handle2.lock().on_cb_sample_rate_did_change(new_rate)                              ),
            asio_message           : Bare::new_system(move |selector, value, message, opt        | context_handle3.lock().on_cb_asio_message(selector, value, message, opt)                   ),
            buffer_switch_time_info: Bare::new_system(move |time_ptr, buffer_side, direct_process| context_handle4.lock().on_cb_buffer_switch_time_info(time_ptr, buffer_side, direct_process))
        }
    }

    fn to_pointers(&self) -> FnPointers {
        FnPointers {
            buffer_switch          : self.buffer_switch          .bare(),
            buffer_switch_time_info: self.buffer_switch_time_info.bare(),
            sample_rate_did_change : self.sample_rate_did_change .bare(),
            asio_message           : self.asio_message           .bare(),
        }
    }
}

impl Debug for Closures {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct(stringify!(Closures))
            .field("buffer_switch"          , &self.buffer_switch          .bare())
            .field("sample_rate_did_change" , &self.sample_rate_did_change .bare())
            .field("asio_message"           , &self.asio_message           .bare())
            .field("buffer_switch_time_info", &self.buffer_switch_time_info.bare())
            .finish()
    }
}

pub struct Context<DataCb, ErrorCb> {
    error_cb: ErrorCb,
    data_cb : DataCb,
    slices : Option<Slices>
}

impl<DataCb, ErrorCb> Context<DataCb, ErrorCb>
where
    DataCb : FnMut(&[&[u8]], &mut [&mut [u8]], &Correlation) + Send + 'static,
    ErrorCb: FnMut(CpalError) + Send + 'static,
{
    fn on_cb_buffer_switch(&mut self, buffer_side: i32, direct_process: Bool) {
        self.buffer_switch_either(direct_process, buffer_side as _, todo2("time"));
    }
    
    fn on_cb_sample_rate_did_change(&mut self, new_rate: f64) {
        self.throw(anyhow!("ASIO driver changed the sample rate (to {new_rate})"));
    }
    
    fn on_cb_asio_message(&mut self, selector: MessageSelector, value: i32, _message: *const c_void, _opt: *const f64) -> i32 {
        match selector {
            MessageSelector::SELECTOR_SUPPORTED => {
                SUPPORTED_MESSAGE_SELECTORS
                    .contains(&MessageSelector(value))
                    .conv::<Bool>()
                    .0
            }

            MessageSelector::ENGINE_VERSION => {
                ASIO_VERSION_MAJOR
            }

            MessageSelector::RESET_REQUEST => {
                self.throw(anyhow!("ASIO driver requested a reset. Drop and re-create the stream"));
                Bool::TRUE.0
            }

            MessageSelector::BUFFER_SIZE_CHANGE => {
                self.throw(anyhow!("ASIO driver changed its buffer size (to {value})"));
                Bool::TRUE.0
            }

            MessageSelector::RESYNC_REQUEST => {
                self.throw(anyhow!("ASIO driver requested a resync"));
                Bool::TRUE.0
            }

            MessageSelector::LATENCIES_CHANGED => {
                // todo
                Bool::TRUE.0
            }

            MessageSelector::SUPPORTS_TIME_INFO => {
                Bool::TRUE.0
            }

            _ => Bool::FALSE.0,
        }
    }
    
    fn on_cb_buffer_switch_time_info(&mut self, time_ptr: *mut Time, buffer_side: c_long, direct_process: Bool) -> *mut Time {
        let Some(asio_time) = (unsafe { time_ptr.as_ref() })
        else {
            self.throw(anyhow!("ASIO driver produced invalid time pointer. This is a driver bug"));
            return time_ptr;
        };
        
        let time = Correlation {
            position : asio_time.time_info.sample_position.conv::<i64>() as _,
            timestamp: asio_time.time_info.system_time    .conv::<i64>().pipe(|nanos| StreamInstant(nanos as _)),
        };
        

        self.buffer_switch_either(direct_process, buffer_side as _, &time);

        time_ptr
    }

    pub fn set_slices(&mut self, slices: Slices) {
        self.slices = Some(slices);
    }
    
    /// Called by either [`BufferSwitch`] or [`BufferSwitchTimeInfo`]
    fn buffer_switch_either(&mut self, direct_process: Bool, side: usize, time: &Correlation) {
        if !direct_process.try_into().unwrap_or(true) { // assume C-style truthiness for compatibility
            self.throw(anyhow!("ASIO driver prohibits processing within the buffer switch callback"));
            return;
        }

        let (input, output) = self
            .slices
            .as_mut()
            .expect("BUG! buffer switch callback should not be called before buffers are created")
            .get(side);
        
        (self.data_cb)(input, output, time);

    }

    fn throw(&mut self, error: CpalError) {
        (self.error_cb)(error);
    }
}

pub struct Slices {
    input : [Box<[NonNull<[u8]>]>; 2],
    output: [Box<[NonNull<[u8]>]>; 2]
}

unsafe impl Send for Slices {}
unsafe impl Sync for Slices {}

impl Slices {
    pub fn new(
        mut buf_ptrs: impl Iterator<Item = [*mut c_void; 2]>,
        partition_at: usize,
        chunk_size  : usize,
        topology    : TopologyConfig
    ) -> Self {
		let input_ptrs = buf_ptrs.by_ref().take(partition_at);
        // let output_ptrs = <the rest>

		Self {
			input : arrange_slices(input_ptrs, chunk_size, topology.input),
			output: arrange_slices(  buf_ptrs, chunk_size, topology.output)
		}
    }

    fn get<'data>(&mut self, side: usize) -> (&[&'data [u8]], &mut [&'data mut [u8]]) {
        let in_  = &    self.input [side];        
        let out  = &mut self.output[side];        
        
        (
            unsafe { slice::from_raw_parts    (in_.as_ptr    ().cast(), in_.len()) },
            unsafe { slice::from_raw_parts_mut(out.as_mut_ptr().cast(), out.len()) }
        )
    }
}

#[expect(clippy::tuple_array_conversions, reason = "from/into would be more noisy in this case")]
#[expect(clippy::min_ident_chars, reason = "only for pattern matching")]
fn arrange_slices(
	buf_ptrs  : impl Iterator<Item = [*mut c_void; 2]>,
	chunk_size: usize,
	flow      : Option<FlowConfig>
) -> [Box<[NonNull<[u8]>]>; 2] {
	buf_ptrs
		.map(|dbuf| {
			let align = flow
				.as_ref()
				.unwrap() // if `buf_ptrs` isn't empty, then neither is this
				.sample_format
				.align();
		
			dbuf.map(|ptr|
				slice_from_raw_parts_mut(ptr.cast(), chunk_size * align)
					.pipe(NonNull::new)
					.unwrap()
			)
		})
		.map(|[a,b]| (a,b))
		.unzip()
		.pipe(|(a,b)| [a,b])
		.map(Vec::into_boxed_slice)
}