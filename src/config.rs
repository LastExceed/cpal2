#![allow(clippy::module_name_repetitions, reason = "todo")]

use std::num::NonZeroU16;
use std::time::Duration;

use enumset::EnumSetType;
use crate::{FrameCount, SampleRate, sample};

pub mod spec;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientConfig {
    pub sample_rate : Option<SampleRate>,
    pub chunk_size  : Option<FrameCount>,
    // pub buffer_depth: Option<???>,
    // pub system_fx   : Option<SystemFx>,
    // pub access_mode : Option<AccessMode>,
    // pub ducking     : Option<bool>,
    // pub name_hint   : Option<String>,
    pub build_timeout: Option<Duration>
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Topology {
    pub capture: Option<EndpointConfig>,
    pub render : Option<EndpointConfig>
}

impl Topology {
    #[must_use]
    pub fn channel_counts(&self) -> (usize, usize) {
        let cap = self.capture.as_ref().map_or(0, |ep| ep.channel_count().get() as usize);
        let ren = self.render .as_ref().map_or(0, |ep| ep.channel_count().get() as usize);
        
        (cap, ren)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EndpointConfig {
    pub sample_format: sample::Format,
    pub multi_channel: Option<MultiChannelConfig>,
}

impl EndpointConfig {
    #[must_use]
    pub const fn new(channels: usize, sample_format: sample::Format, data_layout: DataLayout) -> Option<Self> {
        // `bool::then_some()` is not yet stable as a const fn :(
        if channels == 0 {
            return None;
        }
        
        Some(Self {
            sample_format,
            multi_channel: MultiChannelConfig::new(channels - 1, data_layout)
        })
    } 
    
    #[must_use]
    pub const fn channel_count(&self) -> NonZeroU16 {
        let mut count = 1;
        
        if let Some(ref mc_cfg) = self.multi_channel {
            count += mc_cfg.additional_channels.get();
        }
        
        NonZeroU16::new(count).unwrap()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MultiChannelConfig {
    pub additional_channels: NonZeroU16,
    pub data_layout: DataLayout
}

impl MultiChannelConfig {
    #[must_use]
    pub const fn new(ex_channels: usize, data_layout: DataLayout) -> Option<Self> {
        // `bool::then_some()` is not yet stable as a const fn :(
        if ex_channels == 0 {
            return None;
        }

        Some(Self {
            additional_channels: unsafe { NonZeroU16::new_unchecked(ex_channels as _) },
            data_layout
        })
    }
}

#[derive(Debug, Hash, EnumSetType)]
pub enum DataLayout {
    Interleaved,
    Planar,
    // Sequential
}

// pub enum SystemFx {
//     Default,
//     Raw,
//     Aec,
// }

// pub enum AccessMode {
//     Shared,
//     Exclusive
// }