use std::num::NonZeroU32;
use std::range::RangeInclusive;

use enumset::EnumSet;

use crate::{ChannelCount, FrameCount, SampleRate, sample};

use super::DataLayout;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ClientSpec {
    pub sample_rate: SampleRateSpec,
    pub chunk_size : Option<ChunkSizeSpec>
    // buffer_depth : ???,
    // system_fx    : EnumSet<SystemFx>,
    // access_mode  : EnumSet<AccessMode>,
    // ducking      : bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SampleRateSpec {
    Discrete(Vec<SampleRate>),
    Continuous(RangeInclusive<SampleRate>)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkSizeSpec {
    pub default: FrameCount,
    pub min    : FrameCount,
    pub max    : FrameCount,
    pub stride : Stride
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stride {
    Linear(NonZeroU32),
    Exponential
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TopologySpec {
    pub capture: EndpointSpec,
    pub render : EndpointSpec
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct EndpointSpec {
    pub channel_count: ChannelCount,
    pub sample_format: Vec<sample::Format>,
    pub data_layout  : EnumSet<DataLayout>
}