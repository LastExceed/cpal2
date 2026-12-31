use crate::config::DataLayout;
use crate::CpalResult;
use crate::sample;

pub const SUPPORTED_FORMATS: [sample::Format; 27] = {
    use sample::Format as F;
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

pub fn alsa_from_sample_format(sample_format: sample::Format) -> CpalResult<alsa::pcm::Format> {
    match sample_format {
        // where applicable: LE->BE, U->I(/S)
        // [NOTE]: ALSA naming _3  means packed into 3 bytes, definitely got that right the first time round :/
        // [TODO]: Add 18/20 in 24 varients to sample::Format consts
        sample::Format::PCM_A_LAW  => Ok(alsa::pcm::Format::ALaw),
        sample::Format::PCM_U_LAW  => Ok(alsa::pcm::Format::MuLaw),

        sample::Format::PCM_U8     => Ok(alsa::pcm::Format::U8),
        sample::Format::PCM_I8     => Ok(alsa::pcm::Format::S8),
    
        sample::Format::PCM_LE_U16 => Ok(alsa::pcm::Format::U16LE),
        sample::Format::PCM_BE_U16 => Ok(alsa::pcm::Format::U16BE),
        sample::Format::PCM_LE_I16 => Ok(alsa::pcm::Format::S16LE),
        sample::Format::PCM_BE_I16 => Ok(alsa::pcm::Format::S16BE),

        sample::Format::PCM_LE_I20_IN_32_LOW => Ok(alsa::pcm::Format::S20LE),
        sample::Format::PCM_BE_I20_IN_32_LOW => Ok(alsa::pcm::Format::S20BE),

        sample::Format::PCM_LE_U24_PACKED => Ok(alsa::pcm::Format::U243LE),
        sample::Format::PCM_BE_U24_PACKED => Ok(alsa::pcm::Format::U243BE),
        sample::Format::PCM_LE_I24_PACKED => Ok(alsa::pcm::Format::S243LE),
        sample::Format::PCM_BE_I24_PACKED => Ok(alsa::pcm::Format::S243BE),
        
        sample::Format::PCM_LE_U24_IN_32_LOW => Ok(alsa::pcm::Format::U24LE),
        sample::Format::PCM_BE_U24_IN_32_LOW => Ok(alsa::pcm::Format::U24BE),
        sample::Format::PCM_LE_I24_IN_32_LOW => Ok(alsa::pcm::Format::S24LE),
        sample::Format::PCM_BE_I24_IN_32_LOW => Ok(alsa::pcm::Format::S24BE),
    
        sample::Format::PCM_LE_U32 => Ok(alsa::pcm::Format::U32LE),
        sample::Format::PCM_BE_U32 => Ok(alsa::pcm::Format::U32BE),
        sample::Format::PCM_LE_I32 => Ok(alsa::pcm::Format::S32LE),
        sample::Format::PCM_BE_I32 => Ok(alsa::pcm::Format::S32BE),
    
        sample::Format::PCM_LE_F32 => Ok(alsa::pcm::Format::FloatLE),
        sample::Format::PCM_BE_F32 => Ok(alsa::pcm::Format::FloatBE),

        sample::Format::PCM_LE_F64 => Ok(alsa::pcm::Format::Float64LE),
        sample::Format::PCM_BE_F64 => Ok(alsa::pcm::Format::Float64BE),

        sample::Format::DSD_8     => Ok(alsa::pcm::Format::DSDU8),

        _ => Err(anyhow::anyhow!("Sample format unsupported by ALSA: {sample_format:?}"))
    }
}

pub fn alsa_access_from_data_layout(data_layout: DataLayout) -> alsa::pcm::Access {
    match data_layout {
        DataLayout::Interleaved => alsa::pcm::Access::RWInterleaved,
        DataLayout::Planar      => alsa::pcm::Access::RWNonInterleaved,
    }
}