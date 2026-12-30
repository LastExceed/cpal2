use crate::sample;

pub fn alsa_from_sample_format(sample_format: sample::Format) -> Option<alsa::pcm::Format> {
    match sample_format {
        sample::Format::PCM_A_LAW  => Some(alsa::pcm::Format::ALaw),
        sample::Format::PCM_U_LAW  => Some(alsa::pcm::Format::MuLaw),
        sample::Format::PCM_U8     => Some(alsa::pcm::Format::U8),
        sample::Format::PCM_I8     => Some(alsa::pcm::Format::S8),
        sample::Format::PCM_LE_U16 => Some(alsa::pcm::Format::U16LE),
        sample::Format::PCM_BE_U16 => Some(alsa::pcm::Format::U16BE),
        sample::Format::PCM_A_LAW => Some(alsa::pcm::Format::ALaw),
        sample::Format::PCM_A_LAW => Some(alsa::pcm::Format::ALaw),
        sample::Format::PCM_A_LAW => Some(alsa::pcm::Format::ALaw),
        sample::Format::PCM_A_LAW => Some(alsa::pcm::Format::ALaw),
        sample::Format::PCM_A_LAW => Some(alsa::pcm::Format::ALaw),
        sample::Format::PCM_A_LAW => Some(alsa::pcm::Format::ALaw),
        sample::Format::PCM_A_LAW => Some(alsa::pcm::Format::ALaw),
        sample::Format::PCM_A_LAW => Some(alsa::pcm::Format::ALaw),
        sample::Format::DSD_8     => Some(alsa::pcm::Format::DSDU8),
    }
}