use crate::config::DataLayout;
use crate::sample;

pub fn alsa_from_sample_format(sample_format: sample::Format) -> Option<alsa::pcm::Format> {
    match sample_format {
        // where applicable: LE->BE, U->I
        // [TODO] finish this off, especially 18 and 20 bit, and research if 24bit is packed high or low
        sample::Format::PCM_A_LAW  => Some(alsa::pcm::Format::ALaw),
        sample::Format::PCM_U_LAW  => Some(alsa::pcm::Format::MuLaw),

        sample::Format::PCM_U8     => Some(alsa::pcm::Format::U8),
        sample::Format::PCM_I8     => Some(alsa::pcm::Format::S8),
    
        sample::Format::PCM_LE_U16 => Some(alsa::pcm::Format::U16LE),
        sample::Format::PCM_BE_U16 => Some(alsa::pcm::Format::U16BE),

        sample::Format::PCM_LE_I16 => Some(alsa::pcm::Format::S16LE),
        sample::Format::PCM_BE_I16 => Some(alsa::pcm::Format::S16LE),

        sample::Format::PCM_LE_U24_PACKED => Some(alsa::pcm::Format::U24LE),
        sample::Format::PCM_BE_U24_PACKED => Some(alsa::pcm::Format::U24BE),

        sample::Format::PCM_LE_I24_PACKED => Some(alsa::pcm::Format::S24LE),
        sample::Format::PCM_BE_I24_PACKED => Some(alsa::pcm::Format::S24BE),
        
        sample::Format::PCM_LE_U24_IN_32_LOW => Some(alsa::pcm::Format::U243LE),
        sample::Format::PCM_BE_U24_IN_32_LOW => Some(alsa::pcm::Format::U243BE),
    
        sample::Format::PCM_BE_I24_IN_32_LOW => Some(alsa::pcm::Format::S243LE),
        sample::Format::PCM_LE_I24_IN_32_LOW => Some(alsa::pcm::Format::S243BE),
    
        sample::Format::PCM_LE_U32 => Some(alsa::pcm::Format::U32LE),
        sample::Format::PCM_BE_U32 => Some(alsa::pcm::Format::U32BE),

        sample::Format::PCM_LE_I32 => Some(alsa::pcm::Format::S32LE),
        sample::Format::PCM_BE_I32 => Some(alsa::pcm::Format::S32BE),
    
        sample::Format::PCM_LE_F32 => Some(alsa::pcm::Format::ALaw),
        sample::Format::PCM_BE_F32 => Some(alsa::pcm::Format::ALaw),

        sample::Format::DSD_8     => Some(alsa::pcm::Format::DSDU8),
        _ => None
        // [TODO] consider making this return Result<> so I can early return on it and
        // never have to type out the error message multiple times, downside is it's slightly
        // less idiomatic? and also it means I can't be specific with the error message unless I
        // pass direction etc which doesn't sit right
    }
}

pub fn alsa_access_from_data_layout(data_layout: DataLayout) -> alsa::pcm::Access {
    match data_layout {
        DataLayout::Interleaved => alsa::pcm::Access::RWInterleaved,
        DataLayout::Planar      => alsa::pcm::Access::RWNonInterleaved,
    }
}