//! Test for duplex on ALSA
//! [NOTE]: on my laptop the default endpoint doesn't support `snd_pcm_link`, I refuse duplex streams
//! otherwise as they're not in true sync, (full-duplex not true-duplex), whether or not this is the
//! wanted behaviour is up to debate.

use std::f32::consts::TAU;
use std::time::Duration;
use std::thread;

use cpal2::config::{DataLayout, FlowConfig, StreamConfig, TopologyConfig};
use cpal2::traits::{Duplex, Host, DefaultPeers};
use cpal2::sample::Format;
use cpal2::CpalResult;

const RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const FREQ: f32 = 440.0;
const AMPLITUDE: f32 = 0.3;

fn main() -> CpalResult<()> {
    let host = cpal2::host::alsa::Host::new().unwrap();
    let device = host.default_sink()?;

    let topology = TopologyConfig {
        input : FlowConfig::new(CHANNELS, Format::PCM_LE_F32, DataLayout::Interleaved),
        output: FlowConfig::new(CHANNELS, Format::PCM_LE_F32, DataLayout::Interleaved),
    };

    let config = StreamConfig {
        sample_rate  : Some(RATE),
        chunk_size   : Some(512),
        name_hint    : Some("duplex-example".into()),
        build_timeout: None,
    };

    let mut phase = 0.0_f32;
    let step = TAU * FREQ / RATE as f32;

    let stream = host.create_duplex_stream(
        Some(device),
        topology,
        config,
        move |inputs, outputs, _info| {
            let  in_samples: &    [f32] = bytemuck::cast_slice    (       inputs[0]);
            let out_samples: &mut [f32] = bytemuck::cast_slice_mut(&mut *outputs[0]);

            let avg = in_samples.iter().map(|&s| s.abs()).sum::<f32>() / in_samples.len() as f32;
            println!("avg={avg} ({} samples)", in_samples.len());

            for frame in out_samples.chunks_exact_mut(CHANNELS) {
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