use std::collections::HashMap;
use std::ptr::null_mut;
use std::sync::{Arc, Weak};

use anyhow::bail;
use azo::driver::Driver;
use azo::driver::Proxy;
use azo::Host as AzoHost;
use azo::dto::SamplePosition;
use azo::opinionated::FriendlyHandle;
use azo::windows_core::GUID;
use parking_lot::Mutex;
use tap::Pipe;

use crate::time::{Correlation, StreamInstant};
use crate::{CpalError, CpalResult};

use crate::sample::Format as CpalFormat;
use azo::sys::SampleType as AsioFormat;

impl TryFrom<AsioFormat> for CpalFormat {
    type Error = CpalError;
    fn try_from(value: AsioFormat) -> CpalResult<Self> {
        match value {
        	// Confusingly, ASIO uses `MSB`/`LSB` to refer to BYTE alignment!
         	// Bits are aligned towards the low end in padded formats, and towards the high end otherwise.
            AsioFormat::PCM_I16_MSB    => Self::PCM_BE_I16,
            AsioFormat::PCM_I24_MSB    => Self::PCM_BE_I24_PACKED,
            AsioFormat::PCM_I32_MSB    => Self::PCM_BE_I32,
            AsioFormat::PCM_F32_MSB    => Self::PCM_BE_F32,
            AsioFormat::PCM_F64_MSB    => Self::PCM_BE_F64,
            AsioFormat::PCM_I32_MSB_16 => Self::PCM_BE_I16_IN_32_LOW,
            AsioFormat::PCM_I32_MSB_18 => Self::PCM_BE_I18_IN_32_LOW,
            AsioFormat::PCM_I32_MSB_20 => Self::PCM_BE_I20_IN_32_LOW,
            AsioFormat::PCM_I32_MSB_24 => Self::PCM_BE_I24_IN_32_LOW,

            AsioFormat::PCM_I16_LSB    => Self::PCM_LE_I16,
            AsioFormat::PCM_I24_LSB    => Self::PCM_LE_I24_PACKED,
            AsioFormat::PCM_I32_LSB    => Self::PCM_LE_I32,
            AsioFormat::PCM_F32_LSB    => Self::PCM_LE_F32,
            AsioFormat::PCM_F64_LSB    => Self::PCM_LE_F64,
            AsioFormat::PCM_I32_LSB_16 => Self::PCM_LE_I16_IN_32_LOW,
            AsioFormat::PCM_I32_LSB_18 => Self::PCM_LE_I18_IN_32_LOW,
            AsioFormat::PCM_I32_LSB_20 => Self::PCM_LE_I20_IN_32_LOW,
            AsioFormat::PCM_I32_LSB_24 => Self::PCM_LE_I24_IN_32_LOW,

            AsioFormat::DSD_I8_LSB_1   => Self::DSD_1_LOW,
            AsioFormat::DSD_I8_MSB_1   => Self::DSD_1_HIGH,
            AsioFormat::DSD_I8_NER_8   => Self::DSD_8,
            _ => bail!("driver reported invalid sample type")
        }.pipe(Ok)
    }
}

impl From<SamplePosition> for Correlation {
    fn from(SamplePosition { position, time_stamp }: SamplePosition) -> Self {
        Self {
            position: position as _,
            timestamp: StreamInstant(time_stamp as _),
        }
    }
}

/// Keeps track of all created [`Session`]s to prevent creating
/// multiple instances of the same driver in the same [`AzoHost`]
#[derive(Debug)]
pub struct DriverFactory {
    azo_host: Arc<AzoHost>,
    cache: Mutex<HashMap<GUID, Weak<FriendlyHandle<Proxy>>>>,
}

impl DriverFactory {
    pub fn new() -> Self {
        Self {
            azo_host: AzoHost::new(),
            cache: Mutex::default(),
        }
    }

    pub fn get_driver(&self, clsid: &GUID) -> CpalResult<Arc<FriendlyHandle<Proxy>>> {
        let mut cache = self.cache.lock();

        if let Some(existing) = cache.get(clsid).and_then(Weak::upgrade) {
            return Ok(existing);
        }

        let driver = self
            .azo_host
            .create_driver(clsid)?;
        
        if !driver.init(null_mut()) {
            bail!("driver failed to initialize");
        }

        let new = driver
            .pipe(FriendlyHandle::new)
            .pipe(Arc::new);

        cache.insert(*clsid, Arc::downgrade(&new));

        Ok(new)
    }
}