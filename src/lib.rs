pub mod config;
pub mod host;
pub mod sample;
pub mod traits;
pub mod host_ext;
mod utils;

fn todo2<T>(_s: &str) -> T {
    todo!()
}

pub fn default_host() -> impl traits::Host {
	todo2::<host::wasapi::Host>("")
}

use std::time::Duration;

use crate::config::{ClientConfig, Topology};

pub type ChannelCount = usize;
pub type SampleRate   = usize;
pub type SampleCount  = usize;
pub type FrameCount   = usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CallbackInfo; // todo
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StreamInstant; // todo

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
	Capture,
	Render,
	Duplex
}

pub type CpalError = anyhow::Error;
pub type CpalResult<T> = anyhow::Result<T>;

/// workaround until `#![feature(type_alias_impl_trait)]` is stabilized
#[macro_export]
macro_rules! data_cb_type {
    () => { impl FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static }
}
/// workaround until `#![feature(type_alias_impl_trait)]` is stabilized
#[macro_export]
macro_rules! error_cb_type {
    () => { impl FnMut($crate::CpalError) + Send + 'static };
}

pub(crate) const COMMON_SAMPLE_RATES: &[SampleRate] = &[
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceType {
    Speaker,
    Microphone,
    Headphones,
    Headset,
    Earpiece,
    Handset,
    HearingAid,
    Dock,
    Tuner,
    Virtual,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InterfaceType {
    BuiltIn,
    Usb,
    Bluetooth,
    Pci,
    FireWire,
    Thunderbolt,
    Hdmi,
    Line,
    Spdif,
    Network,
    Virtual,
    DisplayPort,
    Aggregate,
    Unknown,
}