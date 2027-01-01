use anyhow::anyhow;
use azo::sys::{Bool, MessageSelector, Time};
use tap::{Conv, Pipe};

use crate::utils::demote;
use crate::{data_cb_type, error_cb_type};
use crate::time::{Correlation, StreamInstant};

pub fn buffer_switch(
	time: &Time,
	buffers: &mut [&mut [u8]],
	direct_process: bool,
	partition_at: usize,
	data_cb: &mut data_cb_type!(),
	error_cb: &mut error_cb_type!()
) {
	if !direct_process {
		error_cb(anyhow!("direct process forbidden"));
	}

	let correlation = Correlation {
		position : time.time_info.sample_position.conv::<i64>() as _,
		timestamp: time.time_info.system_time    .conv::<i64>().pipe(|nanos| StreamInstant(nanos as _)),
	};
	
	let [in_bufs, out_bufs] = buffers
		.get_disjoint_mut([
			0..partition_at,
			partition_at..buffers.len()
		])
		.unwrap();
	
	data_cb(demote(in_bufs), out_bufs, &correlation);
}

const SUPPORTED_SELECTORS: [MessageSelector; 7] = [
	MessageSelector::SELECTOR_SUPPORTED,
	MessageSelector::ENGINE_VERSION,
	MessageSelector::RESET_REQUEST,
	MessageSelector::BUFFER_SIZE_CHANGE,
	MessageSelector::RESYNC_REQUEST,
	// MessageSelector::LATENCIES_CHANGED,
	MessageSelector::SUPPORTS_TIME_INFO,
	// MessageSelector::SUPPORTS_TIME_CODE,
	MessageSelector::OVERLOAD
];

pub fn process(selector: MessageSelector, value: i32, error_cb: &mut error_cb_type!()) -> i32 {
	match selector {
		MessageSelector::SELECTOR_SUPPORTED =>
			SUPPORTED_SELECTORS
				.contains(&MessageSelector(value))
				.conv::<Bool>()
				.0,

		MessageSelector::ENGINE_VERSION =>
			2,

		MessageSelector::SUPPORTS_TIME_INFO =>
			Bool::TRUE.0,
		
		MessageSelector::RESET_REQUEST      |
		MessageSelector::BUFFER_SIZE_CHANGE |
		MessageSelector::RESYNC_REQUEST     |
		MessageSelector::OVERLOAD => {
			error_cb(anyhow!("stream invalidated - received '{selector}'"));
			Bool::TRUE.0
		},

		_ => Bool::FALSE.0
	}
}