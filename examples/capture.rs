use std::time::Duration;
use std::thread;

use cpal2::config::{DataLayout, FlowConfig, StreamConfig};
use cpal2::traits::{DefaultPeers, Host, Simplex};
use cpal2::sample::Format;
use cpal2::CpalResult;

const RATE: u32 = 48_000;
const CHANNELS: usize = 2;

fn main() -> CpalResult<()> {
    let host = cpal2::host::alsa::Host::new().unwrap();
    let device = host.default_sink()?;

    let flow_config = FlowConfig::new(CHANNELS, Format::PCM_LE_F32, DataLayout::Interleaved);

    let stream_config = StreamConfig {
        sample_rate  : Some(RATE),
        chunk_size   : Some(512),
        name_hint    : Some("level-meter".into()),
        build_timeout: None,
    };

    let stream = host.create_input_stream(
        Some(device),
        flow_config,
        stream_config,
        move |inputs, _info| {
            let samples: &[f32] = bytemuck::cast_slice(inputs[0]);

            let avg = samples.iter().map(|&s| s.abs()).sum::<f32>() / samples.len() as f32;
            println!("avg={avg} ({} samples)", samples.len());
        },
        |e| eprintln!("stream error: {e}"),
    )?;

    stream.play();
    thread::sleep(Duration::from_secs(3));
    Ok(())
}