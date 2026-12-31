use std::f32::consts::TAU;
use std::time::Duration;
use std::thread;

use cpal2::config::{DataLayout, FlowConfig, StreamConfig};
use cpal2::traits::{DefaultPeers, Host, Simplex};
use cpal2::sample::Format;
use cpal2::CpalResult;

const RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const FREQ: f32 = 440.0;
const AMPLITUDE: f32 = 0.3;

fn main() -> CpalResult<()> {
    let host = cpal2::host::alsa::Host::new().unwrap();
    let device = host.default_sink()?;

    let flow_config = FlowConfig::new(CHANNELS, Format::PCM_LE_F32, DataLayout::Interleaved);

    let stream_config = StreamConfig {
        sample_rate  : Some(RATE),
        chunk_size   : Some(512),
        name_hint    : Some("sine-player".into()),
        build_timeout: None,
    };

    let mut phase = 0.0_f32;
    let step = TAU * FREQ / RATE as f32;

    let stream = host.create_output_stream(
        Some(device),
        flow_config,
        stream_config,
        move |outputs, _info| {
            let samples: &mut [f32] = bytemuck::cast_slice_mut(&mut *outputs[0]);

            for frame in samples.chunks_exact_mut(CHANNELS) {
                frame.fill(phase.sin() * AMPLITUDE);
                phase = (phase + step) % TAU;
            }
        },
        |e| eprintln!("stream error: {e}"),
    )?;

    stream.play();
    thread::sleep(Duration::from_secs(3));
    Ok(())
}