use std::num::NonZeroUsize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
	Pcm(Pcm),
    Dsd(Dsd)
}

impl Format {
	pub const PCM_U8               : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: None });
	pub const PCM_I8               : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: None });
	pub const PCM_A_LAW            : Self = Self::Pcm(Pcm::Companding(Companding::ALaw));
	pub const PCM_U_LAW            : Self = Self::Pcm(Pcm::Companding(Companding::ULaw));
	pub const PCM_BE_U16           : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: true , extra_bytes: NonZeroUsize::new(1).unwrap(), bits: None }) });
	pub const PCM_LE_U16           : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: false, extra_bytes: NonZeroUsize::new(1).unwrap(), bits: None }) });
	pub const PCM_BE_I16           : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , extra_bytes: NonZeroUsize::new(1).unwrap(), bits: None }) });
	pub const PCM_LE_I16           : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, extra_bytes: NonZeroUsize::new(1).unwrap(), bits: None }) });
	pub const PCM_BE_U32           : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: true , extra_bytes: NonZeroUsize::new(3).unwrap(), bits: None }) });
	pub const PCM_LE_U32           : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: false, extra_bytes: NonZeroUsize::new(3).unwrap(), bits: None }) });
	pub const PCM_BE_I32           : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , extra_bytes: NonZeroUsize::new(3).unwrap(), bits: None }) });
	pub const PCM_LE_I32           : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, extra_bytes: NonZeroUsize::new(3).unwrap(), bits: None }) });
	pub const PCM_BE_F32           : Self = Self::Pcm(Pcm::Float { big_endian: true , precision: Precision::Single });
	pub const PCM_LE_F32           : Self = Self::Pcm(Pcm::Float { big_endian: false, precision: Precision::Single });
	pub const PCM_BE_I24_PACKED    : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , extra_bytes: NonZeroUsize::new(2).unwrap(), bits: None }) });
	pub const PCM_LE_I24_PACKED    : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, extra_bytes: NonZeroUsize::new(2).unwrap(), bits: None }) });
	pub const PCM_BE_I24_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , extra_bytes: NonZeroUsize::new(3).unwrap(), bits: Some(Bits { count: 24, high_order_bits: true  }) }) });
	pub const PCM_LE_I24_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, extra_bytes: NonZeroUsize::new(3).unwrap(), bits: Some(Bits { count: 24, high_order_bits: true  }) }) });
	pub const PCM_BE_I24_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , extra_bytes: NonZeroUsize::new(3).unwrap(), bits: Some(Bits { count: 24, high_order_bits: false }) }) });
	pub const PCM_LE_I24_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, extra_bytes: NonZeroUsize::new(3).unwrap(), bits: Some(Bits { count: 24, high_order_bits: false }) }) });
	pub const DSD_1_LOW            : Self = Self::Dsd(Dsd::LowFirst);
	pub const DSD_1_HIGH           : Self = Self::Dsd(Dsd::LowFirst);
	pub const DSD_8                : Self = Self::Dsd(Dsd::BytePadded);
}

impl Format {
	pub fn align(&self) -> usize {
		todo!()
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pcm {
	Linear {
		signed: bool,
		multi_byte: Option<MultiByte>,
	},
	Float {
		big_endian: bool,
		precision: Precision
	},
	Companding(Companding)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MultiByte {
	pub big_endian: bool,
	pub extra_bytes: NonZeroUsize,
	pub bits: Option<Bits>
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Precision {
	Single,
	Double
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Companding {
	ALaw,
	ULaw
}

impl Pcm {
	pub fn align(self) -> usize {
		todo!()
	}
}

pub type PrecisionExponent = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Bits {
	pub count: u32,
	pub high_order_bits: bool,
	
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dsd {
	LowFirst,
	HighFirst,
	BytePadded
}