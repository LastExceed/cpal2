use std::num::NonZeroU16;
use std::time::Duration;

use enumset::EnumSetType;
use crate::{FrameCount, SampleRate, sample};

pub mod spec;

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

pub struct Topology {
    pub capture: Option<EndpointConfig>,
    pub render : Option<EndpointConfig>
}

impl Topology {
    pub fn channel_counts(&self) -> (usize, usize) {
        let cap = self.capture.as_ref().map(|ep| ep.channel_count().get() as usize).unwrap_or(0);
        let ren = self.render .as_ref().map(|ep| ep.channel_count().get() as usize).unwrap_or(0);
        
        (cap, ren)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EndpointConfig {
    pub sample_format: sample::Format,
    pub multi_channel: Option<MultiChannelConfig>,
}

impl EndpointConfig {
    pub const fn new(channels: usize, sample_format: sample::Format, data_layout: DataLayout) -> Option<EndpointConfig> {
        // `bool::then_some()` is not yet stable as a const fn :(
        if channels == 0 {
            return None;
        }
        
        Some(EndpointConfig {
            sample_format,
            multi_channel: MultiChannelConfig::new(channels - 1, data_layout)
        })
    } 
    
    pub fn channel_count(&self) -> NonZeroU16 {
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
    pub const fn new(ex_channels: usize, data_layout: DataLayout) -> Option<MultiChannelConfig> {
        // `bool::then_some()` is not yet stable as a const fn :(
        if ex_channels == 0 {
            return None;
        }

        Some(MultiChannelConfig {
            additional_channels: NonZeroU16::new(ex_channels as _).unwrap(),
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