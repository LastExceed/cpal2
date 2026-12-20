use std::num::{NonZeroU16, NonZeroU32};
use std::range::RangeInclusive;

use enumset::EnumSet;

use crate::{FrameCount, SampleRate, sample};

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
    pub capture: Option<EndpointSpec>,
    pub render : Option<EndpointSpec>
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct EndpointSpec {
    pub sample_formats: Vec<sample::Format>,
    pub multi_channel : Option<MultiChannelSpec>
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MultiChannelSpec {
	pub additional_channels: NonZeroU16,
	pub data_layouts       : EnumSet<DataLayout>
}