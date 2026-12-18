use anyhow::{anyhow, bail};
use azo::driver::Driver;
use parking_lot::{Condvar, Mutex};
use tap::Pipe;
use std::ffi::c_void;
use std::time::Instant;

use crate::{CpalError, CpalResult};
use crate::sample::Endian::{Big, Little};
use crate::sample::Precision::{Double, Single};
use crate::sample::Scalar::{Float, Integer};
use crate::sample::{Dsd, Pcm};

use crate::sample::Format as CpalFormat;
use azo::sys::SampleType as AsioFormat;

impl TryFrom<AsioFormat> for CpalFormat {
    type Error = CpalError;
    fn try_from(value: AsioFormat) -> CpalResult<Self> {
        match value {
            AsioFormat::PCM_I16_MSB    => Self::Pcm(Pcm { endian: Big   , scalar: Integer { align: align_of::<i16>(), bits: i16::BITS } }),
            AsioFormat::PCM_I24_MSB    => Self::Pcm(Pcm { endian: Big   , scalar: Integer { align: 3                , bits: 24        } }),
            AsioFormat::PCM_I32_MSB    => Self::Pcm(Pcm { endian: Big   , scalar: Integer { align: align_of::<i32>(), bits: i32::BITS } }),
            AsioFormat::PCM_F32_MSB    => Self::Pcm(Pcm { endian: Big   , scalar: Float(Single)                                         }),
            AsioFormat::PCM_F64_MSB    => Self::Pcm(Pcm { endian: Big   , scalar: Float(Double)                                         }),
            AsioFormat::PCM_I32_MSB_16 => Self::Pcm(Pcm { endian: Big   , scalar: Integer { align: align_of::<i32>(), bits: i16::BITS } }),
            AsioFormat::PCM_I32_MSB_18 => Self::Pcm(Pcm { endian: Big   , scalar: Integer { align: align_of::<i32>(), bits: 18        } }),
            AsioFormat::PCM_I32_MSB_20 => Self::Pcm(Pcm { endian: Big   , scalar: Integer { align: align_of::<i32>(), bits: 20        } }),
            AsioFormat::PCM_I32_MSB_24 => Self::Pcm(Pcm { endian: Big   , scalar: Integer { align: align_of::<i32>(), bits: 24        } }),
            AsioFormat::PCM_I16_LSB    => Self::Pcm(Pcm { endian: Little, scalar: Integer { align: align_of::<i16>(), bits: i16::BITS } }),
            AsioFormat::PCM_I24_LSB    => Self::Pcm(Pcm { endian: Little, scalar: Integer { align: 3                , bits: 24        } }),
            AsioFormat::PCM_I32_LSB    => Self::Pcm(Pcm { endian: Little, scalar: Integer { align: align_of::<i32>(), bits: i32::BITS } }),
            AsioFormat::PCM_F32_LSB    => Self::Pcm(Pcm { endian: Little, scalar: Float(Single)                                         }),
            AsioFormat::PCM_F64_LSB    => Self::Pcm(Pcm { endian: Little, scalar: Float(Double)                                         }),
            AsioFormat::PCM_I32_LSB_16 => Self::Pcm(Pcm { endian: Little, scalar: Integer { align: align_of::<i32>(), bits: i16::BITS } }),
            AsioFormat::PCM_I32_LSB_18 => Self::Pcm(Pcm { endian: Little, scalar: Integer { align: align_of::<i32>(), bits: 18        } }),
            AsioFormat::PCM_I32_LSB_20 => Self::Pcm(Pcm { endian: Little, scalar: Integer { align: align_of::<i32>(), bits: 20        } }),
            AsioFormat::PCM_I32_LSB_24 => Self::Pcm(Pcm { endian: Little, scalar: Integer { align: align_of::<i32>(), bits: 24        } }),
            AsioFormat::DSD_I8_LSB_1   => Self::Dsd(Dsd::Lsb1),
            AsioFormat::DSD_I8_MSB_1   => Self::Dsd(Dsd::Msb1),
            AsioFormat::DSD_I8_NER_8   => Self::Dsd(Dsd::Ner8),
            _ => bail!("driver reported invalid sample type")
        }.pipe(Ok)
    }
}

pub trait Decorate {
    type OkValue;
    fn decorate(self, driver: &impl Driver, method_name: &'static str) -> CpalResult<Self::OkValue>;
}

impl<T> Decorate for azo::Result<T> {
    type OkValue = T;
    fn decorate(self, driver: &impl Driver, function_name: &'static str) -> CpalResult<Self::OkValue> {
        let azo_error = match self {
            Ok(value) => return Ok(value),
            Err(error) => error,
        };

        let last_error = driver.last_error();

        Err(anyhow!("[ASIO] {function_name}() failed with `{azo_error}` - {last_error:?}"))
    }
}