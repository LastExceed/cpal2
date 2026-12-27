#![allow(clippy::todo, clippy::empty_structs_with_brackets, reason = "todo")]

pub mod config;
pub mod host;
pub mod sample;
pub mod traits;
pub mod host_ext;
mod utils;

fn todo2<T>(_s: &str) -> T {
    todo!()
}

// pub fn default_host() -> impl traits::Host {
// 	todo!()
// }

use crate::config::{StreamConfig, Topology};

pub type ChannelCount = usize;
pub type SampleRate   = u32;
pub type SampleCount  = usize;
pub type FrameCount   = usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CallbackInfo; // todo
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StreamInstant; // todo

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
	Input,
	Output,
	Duplex
}

pub type CpalError = anyhow::Error;
pub type CpalResult<T> = anyhow::Result<T>;

/// workaround until `#![feature(type_alias_impl_trait)]` is stabilized
#[macro_export]
macro_rules! data_cb_type {
    () => { impl FnMut(&[&[u8]], &mut [&mut [u8]], &$crate::CallbackInfo) + Send + 'static }
}
/// workaround until `#![feature(type_alias_impl_trait)]` is stabilized
#[macro_export]
macro_rules! error_cb_type {
    () => { impl FnMut($crate::CpalError) + Send + 'static };
}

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