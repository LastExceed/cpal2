#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
	Pcm(Pcm),
    Dsd(Dsd)
}

impl Format {
	pub const PCM_A_LAW            : Self = Self::Pcm(Pcm::Companding(Companding::ALaw));
	pub const PCM_U_LAW            : Self = Self::Pcm(Pcm::Companding(Companding::ULaw));
	pub const PCM_U8               : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: None });
	pub const PCM_I8               : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: None });
	pub const PCM_BE_U16           : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_16, subset: None }) });
	pub const PCM_LE_U16           : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_16, subset: None }) });
	pub const PCM_BE_I16           : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_16, subset: None }) });
	pub const PCM_LE_I16           : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_16, subset: None }) });
	pub const PCM_BE_I16_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 16, justification: BitSignificance::High }) }) });
	pub const PCM_LE_I16_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 16, justification: BitSignificance::High }) }) });
	pub const PCM_BE_I16_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 16, justification: BitSignificance::Low  }) }) });
	pub const PCM_LE_I16_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 16, justification: BitSignificance::Low  }) }) });
	pub const PCM_BE_U16_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 16, justification: BitSignificance::High }) }) });
	pub const PCM_LE_U16_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 16, justification: BitSignificance::High }) }) });
	pub const PCM_BE_U16_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 16, justification: BitSignificance::Low  }) }) });
	pub const PCM_LE_U16_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 16, justification: BitSignificance::Low  }) }) });
	pub const PCM_BE_I18_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 18, justification: BitSignificance::High }) }) });
	pub const PCM_LE_I18_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 18, justification: BitSignificance::High }) }) });
	pub const PCM_BE_I18_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 18, justification: BitSignificance::Low  }) }) });
	pub const PCM_LE_I18_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 18, justification: BitSignificance::Low  }) }) });
	pub const PCM_BE_U18_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 18, justification: BitSignificance::High }) }) });
	pub const PCM_LE_U18_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 18, justification: BitSignificance::High }) }) });
	pub const PCM_BE_U18_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 18, justification: BitSignificance::Low  }) }) });
	pub const PCM_LE_U18_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 18, justification: BitSignificance::Low  }) }) });
	pub const PCM_BE_I20_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 20, justification: BitSignificance::High }) }) });
	pub const PCM_LE_I20_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 20, justification: BitSignificance::High }) }) });
	pub const PCM_BE_I20_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 20, justification: BitSignificance::Low  }) }) });
	pub const PCM_LE_I20_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 20, justification: BitSignificance::Low  }) }) });
	pub const PCM_BE_U20_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 20, justification: BitSignificance::High }) }) });
	pub const PCM_LE_U20_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 20, justification: BitSignificance::High }) }) });
	pub const PCM_BE_U20_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 20, justification: BitSignificance::Low  }) }) });
	pub const PCM_LE_U20_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 20, justification: BitSignificance::Low  }) }) });
	pub const PCM_BE_I24_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 24, justification: BitSignificance::High }) }) });
	pub const PCM_LE_I24_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 24, justification: BitSignificance::High }) }) });
	pub const PCM_BE_I24_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 24, justification: BitSignificance::Low  }) }) });
	pub const PCM_LE_I24_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 24, justification: BitSignificance::Low  }) }) });
	pub const PCM_BE_U24_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 24, justification: BitSignificance::High }) }) });
	pub const PCM_LE_U24_IN_32_HIGH: Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 24, justification: BitSignificance::High }) }) });
	pub const PCM_BE_U24_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 24, justification: BitSignificance::Low  }) }) });
	pub const PCM_LE_U24_IN_32_LOW : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: Some(SubSet { data_bits: 24, justification: BitSignificance::Low  }) }) });
	pub const PCM_BE_I24_PACKED    : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_24, subset: None }) });
	pub const PCM_LE_I24_PACKED    : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_24, subset: None }) });
	pub const PCM_BE_U24_PACKED    : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_24, subset: None }) });
	pub const PCM_LE_U24_PACKED    : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_24, subset: None }) });
	pub const PCM_BE_U32           : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: None }) });
	pub const PCM_LE_U32           : Self = Self::Pcm(Pcm::Linear { signed: false, multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: None }) });
	pub const PCM_BE_I32           : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: true , storage_bits: StorageBits::_32, subset: None }) });
	pub const PCM_LE_I32           : Self = Self::Pcm(Pcm::Linear { signed: true , multi_byte: Some(MultiByte { big_endian: false, storage_bits: StorageBits::_32, subset: None }) });
	pub const PCM_BE_F32           : Self = Self::Pcm(Pcm::Float { big_endian: true , precision: Precision::Single });
	pub const PCM_LE_F32           : Self = Self::Pcm(Pcm::Float { big_endian: false, precision: Precision::Single });
	pub const PCM_BE_F64           : Self = Self::Pcm(Pcm::Float { big_endian: true , precision: Precision::Double });
	pub const PCM_LE_F64           : Self = Self::Pcm(Pcm::Float { big_endian: false, precision: Precision::Double });
	pub const DSD_1_LOW            : Self = Self::Dsd(Dsd::Packed { first: BitSignificance::Low });
	pub const DSD_1_HIGH           : Self = Self::Dsd(Dsd::Packed { first: BitSignificance::High });
	pub const DSD_8                : Self = Self::Dsd(Dsd::BytePadded);
}

impl Format {
	#[must_use]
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

impl Pcm {
	#[must_use]
	pub const fn big_endian(&self) -> Option<bool> {
		let (
			Self::Linear { multi_byte: Some(MultiByte { big_endian, .. }), .. }
			| Self::Float { big_endian, .. }
		) = self
		else {
			return None;
		};
		
		Some(*big_endian)
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MultiByte {
	pub big_endian: bool,
	pub storage_bits: StorageBits,
	pub subset: Option<SubSet>
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StorageBits {
	_16 = 16,
	_24 = 24,
	_32 = 32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SubSet {
	pub data_bits: u32,
	pub justification: BitSignificance
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BitSignificance {
	High,
	Low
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
	#[must_use]
	pub fn align(self) -> usize {
		todo!()
	}
}

pub type PrecisionExponent = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dsd {
	Packed { first: BitSignificance },
	BytePadded
}