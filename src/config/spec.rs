use std::num::NonZeroU32;
use std::range::RangeInclusive;

use enumset::EnumSet;

use crate::{ChannelCount, FrameCount, SampleRate, sample};

use super::DataLayout;

pub struct ClientSpec {
    pub sample_rate: SampleRateSpec,
    pub chunk_size : Option<ChunkSizeSpec>
    // buffer_depth : ???,
    // system_fx    : EnumSet<SystemFx>,
    // access_mode  : EnumSet<AccessMode>,
    // ducking      : bool,
}

pub enum SampleRateSpec {
    Discrete(Vec<SampleRate>),
    Continuous(RangeInclusive<SampleRate>)
}

pub struct ChunkSizeSpec {
    pub default: FrameCount,
    pub min    : FrameCount,
    pub max    : FrameCount,
    pub stride : Stride
}

pub enum Stride {
    Linear(NonZeroU32),
    Exponential
}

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