use std::f64::consts::TAU;
use std::io::Cursor;
use std::mem::size_of;
use std::{slice, thread};

use pipewire::spa::param::audio::{AudioFormat, AudioInfoRaw, AudioInfoRawFlags, MAX_CHANNELS};
use pipewire::spa::pod::serialize::PodSerializer;
use pipewire::spa::utils::Direction;
use pipewire::stream::{StreamBox, StreamFlags};
use pipewire::properties::PropertiesBox;
use pipewire::context::ContextBox;
use pipewire::spa::pod::{Object, Pod, Value};
use pipewire::spa::sys::*;
use pipewire::thread_loop::ThreadLoopBox;
use tap::Pipe;

type Sample = i16;
type Frame = [Sample; 1 as usize];
const SAMPLE_MAX: Sample = i16::MAX;

const SAMPLE_RATE: u32 = 48000;
const CHANNEL_COUNT: u32 = 2;
const SAMPLE_SIZE: usize = size_of::<Sample>();
const FRAME_SIZE: usize = SAMPLE_SIZE * CHANNEL_COUNT as usize;

pub fn main() -> Result<(), pipewire::Error> {
    pipewire::init();
    let thread_loop = unsafe { ThreadLoopBox::new(None, None) }.unwrap();
    
    // let mainloop = MainLoopBox::new(None).unwrap();
    let context = ContextBox::new(&thread_loop.loop_(), None).unwrap();
    let core = context.connect(None).unwrap();
    let registry = core.get_registry().unwrap();
    let _listener = registry
        .add_listener_local()
        .global(|global_object| {
            dbg!(&global_object.type_);
        })
        .register();

    let data: f64 = 0.0;

    let stream = StreamBox::new(&core, "audio-src", PropertiesBox::default()).unwrap();

    let _listener = stream
        .add_local_listener_with_user_data(data)
        .process(|stream, acc| {
	        let mut buffer = stream.dequeue_buffer().unwrap();
            
            for data in buffer.datas_mut() {
                let slice_u8 = data.data().unwrap();
                let n_frames = slice_u8.len() / size_of::<Frame>();
                let ptr      = slice_u8.as_mut_ptr().cast::<Frame>();
                let frames   = unsafe { slice::from_raw_parts_mut(ptr, n_frames) };

                for frame in frames {
                    *acc += TAU * 330.0 / SAMPLE_RATE as f64;
                    *acc %= TAU;

                    let val = (acc.sin() * SAMPLE_MAX as f64) as Sample;
                    frame.fill(val);
                    // frame[0] = val;
                }

                let chunk = data.chunk_mut();
                *chunk.offset_mut() = 0;
                // *chunk.stride_mut() = FRAME_SIZE as _;
                // *chunk.size_mut() = (FRAME_SIZE * n_frames) as _;
                *chunk.stride_mut() = FRAME_SIZE as _;
                *chunk.size_mut() = (FRAME_SIZE * n_frames) as _;
            }
        })
        .register().unwrap();

    let bytes = make_stream_params();
    let param = Pod::from_bytes(&bytes).unwrap();
    
    stream.connect(
        Direction::Output,
        None,
        StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS | StreamFlags::RT_PROCESS,
        &mut [param],
    ).unwrap();

    // mainloop.run();
    thread_loop.start();
    println!("started");
    thread::park();

    Ok(())
}

fn make_stream_params() -> Vec<u8> {
    let mut audio_info = AudioInfoRaw::new();
    audio_info.set_format(AudioFormat::S16P);
    // audio_info.set_rate(SAMPLE_RATE);
    audio_info.set_channels(CHANNEL_COUNT);
    audio_info.set_flags(AudioInfoRawFlags::UNPOSITIONED);

    let mut position = [0; MAX_CHANNELS];
    position[0] = SPA_AUDIO_CHANNEL_FL;
    position[1] = SPA_AUDIO_CHANNEL_FR;
    audio_info.set_position(position);

    Object {
        type_: SPA_TYPE_OBJECT_Format,
        id: SPA_PARAM_EnumFormat,
        properties: audio_info.into(),
    }
    .pipe(Value::Object)
    .pipe(|obj| PodSerializer::serialize(Cursor::new(vec![]), &obj))
    .unwrap()
    .0
    .into_inner()
}