use crate::config::DataLayout;
use crate::CpalError;

pub const SUPPORTED_FORMATS: [CpalFormat; 27] = {
    use CpalFormat as F;
    [
        F::PCM_A_LAW, F::PCM_U_LAW,
        F::PCM_U8, F::PCM_I8,
        F::PCM_LE_U16, F::PCM_BE_U16, F::PCM_LE_I16, F::PCM_BE_I16,
        F::PCM_LE_I20_IN_32_LOW, F::PCM_BE_I20_IN_32_LOW,
        F::PCM_LE_U24_PACKED, F::PCM_BE_U24_PACKED,
        F::PCM_LE_I24_PACKED, F::PCM_BE_I24_PACKED,
        F::PCM_LE_U24_IN_32_LOW, F::PCM_BE_U24_IN_32_LOW,
        F::PCM_LE_I24_IN_32_LOW, F::PCM_BE_I24_IN_32_LOW,
        F::PCM_LE_U32, F::PCM_BE_U32, F::PCM_LE_I32, F::PCM_BE_I32,
        F::PCM_LE_F32, F::PCM_BE_F32,
        F::PCM_LE_F64, F::PCM_BE_F64,
        F::DSD_8,
    ]
};

use alsa::pcm::{Access, Format as AlsaFormat};
use crate::sample::Format as CpalFormat;

impl TryFrom<CpalFormat> for AlsaFormat {
    type Error = CpalError;

    fn try_from(value: CpalFormat) -> Result<Self, Self::Error> {
        match value {
            // where applicable: LE->BE, U->I(/S)
            // [NOTE]: ALSA naming _3  means packed into 3 bytes, definitely got that right the first time round :/
            // [TODO]: Add 18/20 in 24 varients to CpalFormat consts
            CpalFormat::PCM_A_LAW  => Ok(Self::ALaw),
            CpalFormat::PCM_U_LAW  => Ok(Self::MuLaw),

            CpalFormat::PCM_U8     => Ok(Self::U8),
            CpalFormat::PCM_I8     => Ok(Self::S8),
        
            CpalFormat::PCM_LE_U16 => Ok(Self::U16LE),
            CpalFormat::PCM_BE_U16 => Ok(Self::U16BE),
            CpalFormat::PCM_LE_I16 => Ok(Self::S16LE),
            CpalFormat::PCM_BE_I16 => Ok(Self::S16BE),

            CpalFormat::PCM_LE_I20_IN_32_LOW => Ok(Self::S20LE),
            CpalFormat::PCM_BE_I20_IN_32_LOW => Ok(Self::S20BE),

            CpalFormat::PCM_LE_U24_PACKED => Ok(Self::U243LE),
            CpalFormat::PCM_BE_U24_PACKED => Ok(Self::U243BE),
            CpalFormat::PCM_LE_I24_PACKED => Ok(Self::S243LE),
            CpalFormat::PCM_BE_I24_PACKED => Ok(Self::S243BE),
            
            CpalFormat::PCM_LE_U24_IN_32_LOW => Ok(Self::U24LE),
            CpalFormat::PCM_BE_U24_IN_32_LOW => Ok(Self::U24BE),
            CpalFormat::PCM_LE_I24_IN_32_LOW => Ok(Self::S24LE),
            CpalFormat::PCM_BE_I24_IN_32_LOW => Ok(Self::S24BE),
        
            CpalFormat::PCM_LE_U32 => Ok(Self::U32LE),
            CpalFormat::PCM_BE_U32 => Ok(Self::U32BE),
            CpalFormat::PCM_LE_I32 => Ok(Self::S32LE),
            CpalFormat::PCM_BE_I32 => Ok(Self::S32BE),
        
            CpalFormat::PCM_LE_F32 => Ok(Self::FloatLE),
            CpalFormat::PCM_BE_F32 => Ok(Self::FloatBE),

            CpalFormat::PCM_LE_F64 => Ok(Self::Float64LE),
            CpalFormat::PCM_BE_F64 => Ok(Self::Float64BE),

            CpalFormat::DSD_8     => Ok(Self::DSDU8),

            _ => Err(anyhow::anyhow!("Sample format unsupported by ALSA: {value:?}"))
        }
    }
}

impl From<DataLayout> for Access {
    fn from(value: DataLayout) -> Self {
        match value {
            DataLayout::Interleaved => Self::RWInterleaved,
            DataLayout::Planar      => Self::RWNonInterleaved,
        }
    }
}