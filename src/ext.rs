use std::array;
use std::range::RangeInclusive;

use bytemuck::Pod;
use extend::ext;

use crate::time::Correlation;
use crate::{CpalError, CpalResult, traits};
use crate::config::*;
use crate::sample::{Format, Pcm};

#[ext]
pub impl<Host: traits::Simplex> Host {
	fn create_input_stream_typed<In: for<'raw> Input<'raw>>(
		&mut self,
		peer       : Option<Host::Source>,
        config     : StreamConfig,
        mut data_cb: impl FnMut(In, &Correlation) + Send + 'static,
        error_cb   : impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Host::Stream> {
		self.create_input_stream(
			peer,
			In::FLOW_CONFIG,
			config,
			move |cap_raw, cbi| data_cb(In::from_raw(cap_raw), cbi),
			error_cb
		)
	}
	
	fn create_output_stream_typed<Out: for<'raw> Output<'raw>>(
		&mut self,
		peer       : Option<Host::Sink>,
        config     : StreamConfig,
        mut data_cb: impl FnMut(Out, &Correlation) + Send + 'static,
        error_cb   : impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Host::Stream> {
		self.create_output_stream(
			peer,
			Out::FLOW_CONFIG,
			config,
			move |cap_raw, cbi| data_cb(Out::from_raw(cap_raw), cbi),
			error_cb
		)
	}
}

#[ext]
pub impl<Loopback: traits::Loopback> Loopback {
	fn create_input_stream_typed<In: for<'raw> Input<'raw>>(
		&mut self,
		peer       : Option<Loopback::Source>,
        config     : StreamConfig,
        mut data_cb: impl FnMut(In, &Correlation) + Send + 'static,
        error_cb   : impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Loopback::Stream> {
		self.create_input_stream(
			peer,
			In::FLOW_CONFIG,
			config,
			move |cap_raw, cbi| data_cb(In::from_raw(cap_raw), cbi),
			error_cb
		)
	}
}

#[ext]
pub impl <Duplex: traits::Duplex> Duplex {
	fn create_duplex_stream_typed<In: for<'raw> Input<'raw>, Out: for<'raw> Output<'raw>>(
		&mut self,
		peer       : Option<Duplex::Peer>,
        config     : StreamConfig,
        mut data_cb: impl FnMut(In, Out, &Correlation) + Send + 'static,
        error_cb   : impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Duplex::Stream> {
		self.create_duplex_stream(
			peer,
			TopologyConfig { input: In::FLOW_CONFIG, output: Out::FLOW_CONFIG },
			config,
			move |cap_raw, ren_raw, cbi| data_cb(In::from_raw(cap_raw), Out::from_raw(ren_raw), cbi),
			error_cb
		)
	}
}

pub trait Input<'raw> {
	const FLOW_CONFIG: Option<FlowConfig>;
    fn from_raw(raw: &'raw [&[u8]]) -> Self;
}

// no input
impl<'raw> Input<'raw> for () {
	const FLOW_CONFIG: Option<FlowConfig> = None;
	fn from_raw(_raw: &'raw [&[u8]]) -> Self {}
}

// mono input (optional, just for better ergonomics)
impl<'raw, S: PcmSample> Input<'raw> for &'raw [S] {
	const FLOW_CONFIG: Option<FlowConfig> = FlowConfig::new(1, Format::Pcm(S::PCM), DataLayout::Interleaved);

	fn from_raw(raw: &'raw [&[u8]]) -> Self {
		bytemuck::cast_slice(raw[0])
	}
}

// interleaved input
impl<'raw, S: PcmSample, const CHANNELS: usize> Input<'raw> for &'raw [[S; CHANNELS]]
where
	[S; CHANNELS]: Pod
{
	const FLOW_CONFIG: Option<FlowConfig> = FlowConfig::new(CHANNELS, Format::Pcm(S::PCM), DataLayout::Interleaved);
	
    fn from_raw(raw: &'raw [&[u8]]) -> Self {
		bytemuck::cast_slice(raw[0])
	}
}

// planar input
impl<'raw, S: PcmSample, const CHANNELS: usize> Input<'raw> for [&'raw [S]; CHANNELS] {
	const FLOW_CONFIG: Option<FlowConfig> = FlowConfig::new(CHANNELS, Format::Pcm(S::PCM), DataLayout::Planar);
	
    fn from_raw(raw: &'raw [&[u8]]) -> Self {
		array::from_fn(|i| bytemuck::cast_slice(raw[i]))
	}
}

// Since Rust does not have keyword generics yet (which would allow us to be generic over mutability)
// we unfortunately have to do everything twice. The below is an almost exact copy-paste of the above,
// except that all references are `&mut T` instead of `&T` (and the trait name is different of course).

pub trait Output<'raw> {
	const FLOW_CONFIG: Option<FlowConfig>;
    fn from_raw(raw: &'raw mut [&mut [u8]]) -> Self;
}

// no output
impl<'raw> Output<'raw> for () {
	const FLOW_CONFIG: Option<FlowConfig> = None;
	fn from_raw(_raw: &'raw mut [&mut[u8]]) -> Self {}
}

// mono output (optional, just for better ergonomics)
impl<'raw, S: PcmSample> Output<'raw> for &'raw mut [S] {
	const FLOW_CONFIG: Option<FlowConfig> = FlowConfig::new(1, Format::Pcm(S::PCM), DataLayout::Interleaved);

	fn from_raw(raw: &'raw mut [&mut [u8]]) -> Self {
		bytemuck::cast_slice_mut(raw[0])
	}
}

// interleaved output
impl<'raw, S: PcmSample, const CHANNELS: usize> Output<'raw> for &'raw mut [[S; CHANNELS]]
where
	[S; CHANNELS]: Pod
{
	const FLOW_CONFIG: Option<FlowConfig> = FlowConfig::new(CHANNELS, Format::Pcm(S::PCM), DataLayout::Interleaved);
	
    fn from_raw(raw: &'raw mut [&mut [u8]]) -> Self {
		bytemuck::cast_slice_mut(raw[0])
	}
}

// planar output
impl<'raw, S: PcmSample, const CHANNELS: usize> Output<'raw> for [&'raw mut [S]; CHANNELS] {
	const FLOW_CONFIG: Option<FlowConfig> = FlowConfig::new(CHANNELS, Format::Pcm(S::PCM), DataLayout::Planar);
	
    fn from_raw(raw: &'raw mut [&mut [u8]]) -> Self {
		// array::from_fn(|i| bytemuck::cast_slice_mut(raw[i]))
		
		// The borrow checker is unfortunately not smart enough yet to allow a &mut version of the above,
		// so we need to fall back to a manual implemenation

		// `MaybeUninit::array_assume_init` is not yet stable either,
		// so we need to initialize the array with empty slices as placeholders
		let mut array: [&mut [S]; CHANNELS] = array::from_fn(|_| &mut [][..]);
	
		for (i, ch) in raw.iter_mut().enumerate() {
			array[i] = bytemuck::cast_slice_mut(ch);
		}

		array
	}
}

pub trait PcmSample: Sized + Pod {
	const PCM: Pcm;
	const RANGE: RangeInclusive<Self>;
	const EQUILLIBRIUM: Self;
}