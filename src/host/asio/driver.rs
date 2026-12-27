use anyhow::bail;
use azo::driver::{Driver, Proxy};
use azo::dto::{BufferSize, ChannelCounts, ChannelId, ChannelInfoResponse, SamplePosition};
use azo::Host as AzoHost;
use azo::sys::Callbacks;
use azo::windows_core::GUID;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::os::raw::c_void;
use std::sync::{Arc, Weak};
use tap::Pipe;

use crate::config::spec::SampleRateSpec;
use crate::utils::COMMON_SAMPLE_RATES;
use crate::*;

use super::utils::Decorate;

pub mod callbacks;

/// Keeps track of all created [`Session`]s to prevent creating
/// multiple instances of the same driver in the same [`AzoHost`]
#[derive(Debug)]
pub struct Factory {
    azo_host: Arc<AzoHost>,
    cache: Mutex<HashMap<GUID, Weak<FriendlyHandle>>>,
}

impl Factory {
    pub fn new() -> Self {
        Self {
            azo_host: AzoHost::new(),
            cache: Mutex::default(),
        }
    }

    pub fn get_driver(&self, clsid: &GUID) -> CpalResult<Arc<FriendlyHandle>> {
        let mut cache = self.cache.lock();

        if let Some(existing) = cache.get(clsid).and_then(Weak::upgrade) {
            return Ok(existing);
        }

        let driver = self
            .azo_host
            .create_driver(clsid)?;
        
        if !driver.init(None) {
            bail!("driver failed to initialize");
        }

        let new = driver
            .pipe(FriendlyHandle)
            .pipe(Arc::new);

        cache.insert(*clsid, Arc::downgrade(&new));

        Ok(new)
    }
}

/// A "cpal-ified" driver handle where relevant types (such as errors) are mapped to cpal's equivalents
#[derive(Debug)]
pub struct FriendlyHandle(Proxy);

impl FriendlyHandle {
    pub fn _name(&self) -> String {
        self.0
            .name()
            .to_string_lossy()
            .into_owned()
    }
    
    pub fn channel_info(&self, channel_id: ChannelId) -> CpalResult<ChannelInfoResponse> {
        self.0
            .channel_info(channel_id)
            .decorate(&self.0, stringify!(Driver::channel_info))
    }

    pub fn channel_counts(&self) -> CpalResult<ChannelCounts> {
        self.0
            .channel_counts()
            .decorate(&self.0, stringify!(Driver::channel_counts))
    }

    pub fn _sample_rates(&self) -> SampleRateSpec {
        COMMON_SAMPLE_RATES
            .iter()
            .copied()
            .filter(|rate| self.0.can_sample_rate(*rate as _).is_ok())
            .collect::<Vec<_>>()
            .pipe(SampleRateSpec::Discrete)
    }

    pub fn buffer_size(&self) -> CpalResult<BufferSize> {
        self.0
            .buffer_size()
            .decorate(&self.0, stringify!(Driver::buffer_size))
    }

    pub fn _get_sample_rate(&self) -> CpalResult<SampleRate> {
        self.0
            .get_sample_rate()
            .decorate(&self.0, stringify!(Driver::get_sample_rate))
            .map(|rate| rate as _)
    }
    
    pub fn set_sample_rate(&self, sample_rate: SampleRate) -> CpalResult<()> {
        self.0
            .set_sample_rate(sample_rate as _)
            .decorate(&self.0, stringify!(Driver::set_sample_rate))
    }

    pub fn start(&self) -> CpalResult<()> {
        self.0
            .start()
            .decorate(&self.0, stringify!(Driver::start))
    }

    pub fn stop(&self) -> CpalResult<()> {
        self.0
            .stop()
            .decorate(&self.0, stringify!(Driver::stop))
    }
    
    pub fn sample_position(&self) -> CpalResult<SamplePosition> {
        self.0
            .sample_position()
            .decorate(&self.0, stringify!(Driver::sample_position))
    }
    
    pub unsafe fn create_buffers(
        &self,
        channels: impl IntoIterator<Item=ChannelId>,
		buffer_size: i32,
		callbacks: *const Callbacks
    ) -> CpalResult<impl Iterator<Item=[*mut c_void; 2]>> {
        unsafe {
            self.0
                .create_buffers(channels, buffer_size, callbacks)
                .decorate(&self.0, stringify!(Driver::create_buffers))
        }
    }

    pub fn dispose_buffers(&self) -> CpalResult<()> {
        self.0
            .dispose_buffers()
            .decorate(&self.0, stringify!(Driver::dispose_all_buffers))
    }
}