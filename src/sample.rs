use std::range::RangeInclusive;
use bytemuck::Pod;

use self::Precision::Single;

pub trait Sample: Sized + Pod {
	const FORMAT: Format;
	const QUANTIZATION: RangeInclusive<Self>;
}

impl Sample for f32 {
	const FORMAT: Format = Format::Pcm(Pcm {
		scalar: Scalar::Float(Single),
		endian: Endian::system_native()
	});

	const QUANTIZATION: RangeInclusive<Self> = RangeInclusive { start: -1.0, last: 1.0 };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
	Pcm(Pcm),
    Dsd(Dsd)
}

impl Format {
	pub fn align(&self) -> usize {
		todo!()
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pcm {
	pub endian: Endian,
	pub scalar: Scalar
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scalar {
	Integer {
		align: usize,
		bits: u32
	},
	Float(Precision)
}

impl Scalar {
	pub fn align(self) -> usize {
		match self {
			Self::Integer { align, .. } => align,
			Self::Float(precision) => precision.align(),
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Precision {
	Half,
	Single,
	Double,
	Quadruple
}

impl Precision {
	pub fn align(self) -> usize {
		match self {
			Self::Half      => 2,
			Self::Single    => align_of::<f32>(),
			Self::Double    => align_of::<f64>(),
			Self::Quadruple => 16, // size_of::<f128>() not yet stable
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Endian {
    Little,
    Big
}

impl Endian {
	pub const fn system_native() -> Self {
		if cfg!(target_endian = "little") { Self::Little }
		else                              { Self::Big }
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dsd {
	Lsb1,
	Msb1,
	Ner8
}