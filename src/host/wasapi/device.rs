use crate::{DeviceType, InterfaceType};

use super::Device;
use itertools::Itertools;
use std::hash::{Hash, Hasher};
use tap::Pipe;
use wasapi::Direction;
use super::os::{OleString, WindowsError, bindings::*};
use windows_collections::{IIterable, IMapView, IVectorView};
use windows_core::{Array, HSTRING, IInspectable, Interface, h};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    AutoRouted,
    Specific(DeviceInformation)
}

impl Hash for Kind {
    fn hash<H: Hasher>(&self, state: &mut H) {
        core::mem::discriminant(self).hash(state);
        if let Self::Specific(info) = self {
            info.as_raw().hash(state);
        }
    }
}

pub fn autorouting_id(direction: Direction) -> Result<OleString, WindowsError> {
    let guid = match direction {
        Direction::Render  => DEVINTERFACE_AUDIO_RENDER,
        Direction::Capture => DEVINTERFACE_AUDIO_CAPTURE,
    };
    
    OleString::from_iid(&guid)
}

pub fn current_default_id(direction: Direction) -> Result<HSTRING, WindowsError> {
    let role = AudioDeviceRole::Default;

    match direction {
        Direction::Capture => { MediaDevice::GetDefaultAudioRenderId(role) },
        Direction::Render  => { MediaDevice::GetDefaultAudioCaptureId(role) },
    } 
}

pub fn format_aqs(PROPERTYKEY { fmtid, pid }: &PROPERTYKEY) -> HSTRING {
    format!("{{{fmtid:?}}} {pid}").into()
}

fn extra_properties() -> IIterable<HSTRING> {
    vec![
        format_aqs(&PKEY_AudioEndpoint_FormFactor),
        format_aqs(&PKEY_AudioEndpoint_JackSubType),
    ]
    .into()
}

pub fn all() -> Result<Vec<Device>, WindowsError> {
    let extra_properties = extra_properties();

    let capture = all_in_direction(Direction::Capture, &extra_properties)?;
    let render  = all_in_direction(Direction::Render, &extra_properties)?;

    capture
        .chain(render)
        .collect_vec()
        .pipe(Ok)
}

fn all_in_direction(direction: Direction, extra_props: &IIterable<HSTRING>) -> Result<impl Iterator<Item = Device>, WindowsError> {
    let fn_get_selector = match direction {
        Direction::Capture => MediaDevice::GetAudioCaptureSelector,
        Direction::Render => MediaDevice::GetAudioRenderSelector
    };

    DeviceInformation
        ::FindAllAsyncAqsFilterAndAdditionalProperties(&fn_get_selector()?, extra_props)?
        .join()?
        .pipe(IVectorView::from)
        .into_iter()
        .map(move |info| Device { kind: Kind::Specific(info), direction })
        .pipe(Ok)
}


pub fn current_default_info(direction: Direction) -> Result<DeviceInformation, WindowsError> {
    let default_device_id = current_default_id(direction)?;
    let extra_properties  = extra_properties();

    DeviceInformation::CreateFromIdAsyncAdditionalProperties(&default_device_id, &extra_properties)?.join()
}

pub struct PropertyReader(pub IMapView<HSTRING, IInspectable>);

impl PropertyReader {
    pub fn types(&self) -> Result<(DeviceType, InterfaceType), WindowsError> {
        let form_factor = self
            .0
            .Lookup(&format_aqs(&PKEY_AudioEndpoint_FormFactor))?
            .cast::<IPropertyValue>()?
            .GetUInt32()?
            as EndpointFormFactor;

        let mut device_type    = DeviceType   ::Unknown;
        let mut interface_type = InterfaceType::Unknown;

        #[deny(nonstandard_style, reason = "prevent accidental wildcards")]
        #[expect(non_upper_case_globals, reason = "https://github.com/rust-lang/rust/issues/25207")]
        match form_factor {
            DigitalAudioDisplayDevice => interface_type = InterfaceType::DisplayPort,
            UnknownDigitalPassthrough => interface_type = InterfaceType::Virtual,
            RemoteNetworkDevice       => interface_type = InterfaceType::Network,
            UnknownFormFactor         => interface_type = InterfaceType::Unknown,
            LineLevel                 => interface_type = InterfaceType::Line,
            SPDIF                     => interface_type = InterfaceType::Spdif,
            Headphones                => device_type    = DeviceType::Headphones,
            Microphone                => device_type    = DeviceType::Microphone,
            Speakers                  => device_type    = DeviceType::Speaker,
            Headset                   => device_type    = DeviceType::Headset,
            Handset                   => device_type    = DeviceType::Handset,
            _                         => unreachable!() // winapi contract
        };

        let jack_sub_type = self
            .0
            .Lookup(&format_aqs(&PKEY_AudioEndpoint_JackSubType))?
            .cast::<IPropertyValue>()?
            .GetString()?
            .to_string_lossy()
            .trim_matches(['{', '}'])
            .try_into()?;

        #[deny(nonstandard_style, reason = "prevent accidental wildcards")]
        match jack_sub_type {
            KSNODETYPE_BIDIRECTIONAL_UNDEFINED        => interface_type = InterfaceType::Aggregate,
            KSNODETYPE_DISPLAYPORT_INTERFACE          => interface_type = InterfaceType::DisplayPort,
            KSNODETYPE_SPDIF_INTERFACE                => interface_type = InterfaceType::Spdif,
            KSNODETYPE_HDMI_INTERFACE                 => interface_type = InterfaceType::Hdmi,

            KSNODETYPE_AUDIO_LOOPBACK                 |
            KSNODETYPE_AUDIO_ENGINE                   => interface_type = InterfaceType::Virtual,

            KSNODETYPE_ANALOG_CONNECTOR               |
            KSNODETYPE_LINE_CONNECTOR                 |
            KSNODETYPE_PHONE_LINE                     |
            KSNODETYPE_ADC                            |
            KSNODETYPE_DAC                            => interface_type = InterfaceType::Line,

            KSNODETYPE_DIGITAL_AUDIO_INTERFACE        => device_type    = DeviceType::Dock,

            KSNODETYPE_HEADPHONES                     => device_type    = DeviceType::Headphones,

            KSNODETYPE_TV_TUNER_AUDIO                 |
            KSNODETYPE_CABLE_TUNER_AUDIO              => device_type    = DeviceType::Tuner,

            KSNODETYPE_HEADSET                        |
            KSNODETYPE_HEAD_MOUNTED_DISPLAY_AUDIO     => device_type    = DeviceType::Headset,

            KSNODETYPE_TELEPHONY_UNDEFINED            |
            KSNODETYPE_DOWN_LINE_PHONE                |
            KSNODETYPE_TELEPHONY_BIDI                 |
            KSNODETYPE_TELEPHONE                      |
            KSNODETYPE_HANDSET                        => device_type    = DeviceType::Handset,

            KSNODETYPE_OMNI_DIRECTIONAL_MICROPHONE    |
            KSNODETYPE_PROCESSING_MICROPHONE_ARRAY    |
            KSNODETYPE_PERSONAL_MICROPHONE            |
            KSNODETYPE_DESKTOP_MICROPHONE             |
            KSNODETYPE_MICROPHONE_ARRAY               |
            KSNODETYPE_MICROPHONE                     => device_type    = DeviceType::Microphone,

            KSNODETYPE_SPEAKERPHONE_NO_ECHO_REDUCTION |
            KSNODETYPE_ECHO_SUPPRESSING_SPEAKERPHONE  |
            KSNODETYPE_LOW_FREQUENCY_EFFECTS_SPEAKER  |
            KSNODETYPE_ECHO_CANCELING_SPEAKERPHONE    |
            KSNODETYPE_COMMUNICATION_SPEAKER          |
            KSNODETYPE_SPEAKERS_STATIC_JACK           |
            KSNODETYPE_DESKTOP_SPEAKER                |
            KSNODETYPE_ROOM_SPEAKER                   |
            KSNODETYPE_PHONOGRAPH                     |
            KSNODETYPE_SPEAKER                        => device_type    = DeviceType::Speaker,

            _ => ()
        }

        Ok((device_type, interface_type))
    }

    pub fn physical_location(&self) -> Result<Option<String>, WindowsError> {
        const PHYSICAL_DEVICE_LOCATION: &HSTRING = h!("System.Devices.PhysicalDeviceLocation");
        
        match self.0.Lookup(PHYSICAL_DEVICE_LOCATION) {
            Err(error) if error.code() == S_OK => Ok(None), // https://github.com/microsoft/windows-rs/issues/4858

            Err(error) => Err(error),

            Ok(inspectable) => {
                let mut buf = Array::new();
                inspectable
                    .cast::<IPropertyValue>()?
                    .GetUInt8Array(&mut buf)?;
                Ok(Some(format!("{:x?}", buf.as_slice())))
            }
        }
    }
}
