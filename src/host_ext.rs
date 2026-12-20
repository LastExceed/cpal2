use std::array;
use std::range::RangeInclusive;

use bytemuck::Pod;

use crate::{CallbackInfo, CpalError, CpalResult};
use crate::config::*;
use crate::sample::{Format, Pcm};
use crate::traits::Host;

pub trait HostExt: Host {
	fn create_client<Cap: for<'raw> Capture<'raw>, Ren: for<'raw> Render<'raw>>(
		&mut self,
		peer       : Option<Self::Device>,
        config     : ClientConfig,
        mut data_cb: impl FnMut(Cap, Ren, &CallbackInfo) + Send + 'static,
        error_cb   : impl FnMut(CpalError) + Send + 'static
	) -> CpalResult<Self::Client> {
		self.create_client_raw(
			peer,
			Topology { capture: Cap::ENDPOINT_CONFIG, render: Ren::ENDPOINT_CONFIG },
			config,
			move |cap_raw, ren_raw, cbi| data_cb(Cap::from_raw(cap_raw), Ren::from_raw(ren_raw), cbi),
			error_cb
		)
	}
}

impl<H: Host> HostExt for H {}

pub trait Capture<'raw> {
	const ENDPOINT_CONFIG: Option<EndpointConfig>;
    fn from_raw(raw: &'raw [&[u8]]) -> Self;
}

// no capture
impl<'raw> Capture<'raw> for () {
	const ENDPOINT_CONFIG: Option<EndpointConfig> = None;
	fn from_raw(_raw: &'raw [&[u8]]) -> Self {}
}

// mono capture (optional, just for better ergonomics)
impl<'raw, S: PcmSample> Capture<'raw> for &'raw [S] {
	const ENDPOINT_CONFIG: Option<EndpointConfig> = EndpointConfig::new(1, Format::Pcm(S::PCM), DataLayout::Interleaved);

	fn from_raw(raw: &'raw [&[u8]]) -> Self {
		bytemuck::cast_slice(raw[0])
	}
}

// interleaved capture
impl<'raw, S: PcmSample, const CHANNELS: usize> Capture<'raw> for &'raw [[S; CHANNELS]]
where
	[S; CHANNELS]: Pod
{
	const ENDPOINT_CONFIG: Option<EndpointConfig> = EndpointConfig::new(CHANNELS, Format::Pcm(S::PCM), DataLayout::Interleaved);
	
    fn from_raw(raw: &'raw [&[u8]]) -> Self {
		bytemuck::cast_slice(raw[0])
	}
}

// planar capture
impl<'raw, S: PcmSample, const CHANNELS: usize> Capture<'raw> for [&'raw [S]; CHANNELS] {
	const ENDPOINT_CONFIG: Option<EndpointConfig> = EndpointConfig::new(CHANNELS, Format::Pcm(S::PCM), DataLayout::Planar);
	
    fn from_raw(raw: &'raw [&[u8]]) -> Self {
		array::from_fn(|i| bytemuck::cast_slice(raw[i]))
	}
}

// Since Rust does not have keyword generics yet (which would allow us to be generic over mutability)
// we unfortunately have to do everything twice. The below is an almost exact copy-paste of the above,
// except that all references are `&mut T` instead of `&T` (and the trait name is different of course).

pub trait Render<'raw> {
	const ENDPOINT_CONFIG: Option<EndpointConfig>;
    fn from_raw(raw: &'raw mut [&mut [u8]]) -> Self;
}

// no render
impl<'raw> Render<'raw> for () {
	const ENDPOINT_CONFIG: Option<EndpointConfig> = None;
	fn from_raw(_raw: &'raw mut [&mut[u8]]) -> Self {}
}

// mono render (optional, just for better ergonomics)
impl<'raw, S: PcmSample> Render<'raw> for &'raw mut [S] {
	const ENDPOINT_CONFIG: Option<EndpointConfig> = EndpointConfig::new(1, Format::Pcm(S::PCM), DataLayout::Interleaved);

	fn from_raw(raw: &'raw mut [&mut [u8]]) -> Self {
		bytemuck::cast_slice_mut(raw[0])
	}
}

// interleaved render
impl<'raw, S: PcmSample, const CHANNELS: usize> Render<'raw> for &'raw mut [[S; CHANNELS]]
where
	[S; CHANNELS]: Pod
{
	const ENDPOINT_CONFIG: Option<EndpointConfig> = EndpointConfig::new(CHANNELS, Format::Pcm(S::PCM), DataLayout::Interleaved);
	
    fn from_raw(raw: &'raw mut [&mut [u8]]) -> Self {
		bytemuck::cast_slice_mut(raw[0])
	}
}

// planar render
impl<'raw, S: PcmSample, const CHANNELS: usize> Render<'raw> for [&'raw mut [S]; CHANNELS] {
	const ENDPOINT_CONFIG: Option<EndpointConfig> = EndpointConfig::new(CHANNELS, Format::Pcm(S::PCM), DataLayout::Planar);
	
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