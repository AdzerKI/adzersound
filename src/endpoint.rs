use crate::Result;
use crate::upnp::Volume;
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::sync::Mutex;
use std::thread::sleep;
use std::time::Duration;
use wasapi::{Device, DeviceEnumerator, DeviceState, Direction, SampleType, WaveFormat};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GETIDLIST_DONOTGENERATE, CM_GETIDLIST_FILTER_PRESENT, CM_GETIDLIST_FILTER_SERVICE,
    CM_Get_Device_ID_List_SizeW, CONFIGRET, CR_NO_SUCH_VALUE, CR_SUCCESS,
};
use windows::Win32::Devices::FunctionDiscovery::{
    PKEY_Device_DeviceDesc, PKEY_DeviceInterface_FriendlyName,
};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    DEVICE_STATE, DEVICE_STATE_ACTIVE, DEVICE_STATE_DISABLED, IMMDevice, IMMDeviceEnumerator,
    MMDeviceEnumerator, PKEY_AudioEndpoint_FormFactor, Speakers, eAll,
};
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::Win32::System::Variant::VT_LPWSTR;
use windows_core::{GUID, HRESULT, HSTRING, IUnknown, PCWSTR, PWSTR, interface, w};

const CABLE: &str = "VB-Audio Virtual Cable";
const SERVICE: PCWSTR = w!("VBAudioVACMME");
pub const MAKER_LABEL: &str = "CABLE Input";
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const ROLES: u32 = 3;
const SETTLE: Duration = Duration::from_millis(500);
static KNOWN: Mutex<Option<String>> = Mutex::new(None);

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn get_mix_format(&self) -> HRESULT;
    fn get_device_format(&self) -> HRESULT;
    fn reset_device_format(&self) -> HRESULT;
    fn set_device_format(&self, id: PCWSTR, device: *const c_void, mix: *const c_void) -> HRESULT;
    fn get_processing_period(&self) -> HRESULT;
    fn set_processing_period(&self) -> HRESULT;
    fn get_share_mode(&self) -> HRESULT;
    fn set_share_mode(&self) -> HRESULT;
    fn get_property_value(&self) -> HRESULT;
    fn set_property_value(
        &self,
        id: PCWSTR,
        effects: i32,
        key: *const PROPERTYKEY,
        value: *const PROPVARIANT,
    ) -> HRESULT;
    fn set_default_endpoint(&self, id: PCWSTR, role: u32) -> HRESULT;
    fn set_endpoint_visibility(&self, id: PCWSTR, visible: i32) -> HRESULT;
}

fn outputs() -> Result<Vec<Device>> {
    let devices = DeviceEnumerator::new()?.get_device_collection(Direction::Render)?;
    (0..devices.get_nbr_devices()?)
        .map(|index| Ok(devices.get_device_at_index(index)?))
        .collect()
}

fn wired(device: &Device) -> bool {
    device
        .get_interface_friendlyname()
        .is_ok_and(|name| name == CABLE)
}

fn stereo(device: &IMMDevice) -> bool {
    property(device, &PKEY_AudioEndpoint_FormFactor)
        .and_then(|form| Ok(u32::try_from(&form)?))
        .is_ok_and(|form| form == Speakers.0 as u32)
}

fn property(device: &IMMDevice, key: &PROPERTYKEY) -> Result<PROPVARIANT> {
    Ok(unsafe { device.OpenPropertyStore(STGM_READ)?.GetValue(key)? })
}

fn devices() -> Result<IMMDeviceEnumerator> {
    Ok(unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? })
}

fn system(device: &Device) -> Result<IMMDevice> {
    let id = HSTRING::from(device.get_id()?);
    Ok(unsafe { devices()?.GetDevice(&id)? })
}

fn cables() -> Result<Vec<IMMDevice>> {
    let states = DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_DISABLED.0);
    let every = unsafe { devices()?.EnumAudioEndpoints(eAll, states)? };
    let every = (0..unsafe { every.GetCount()? }).map(|index| unsafe { every.Item(index) });
    let every: Vec<_> = every.collect::<windows_core::Result<_>>()?;
    let named = |device: &IMMDevice| {
        property(device, &PKEY_DeviceInterface_FriendlyName)
            .is_ok_and(|name| name.to_string() == CABLE)
    };
    Ok(every.into_iter().filter(named).collect())
}

pub fn installed() -> Result<bool> {
    let flags =
        CM_GETIDLIST_FILTER_SERVICE | CM_GETIDLIST_FILTER_PRESENT | CM_GETIDLIST_DONOTGENERATE;
    let mut length = 0;
    match unsafe { CM_Get_Device_ID_List_SizeW(&mut length, SERVICE, flags) } {
        CR_SUCCESS => Ok(length > 1),
        CR_NO_SUCH_VALUE => Ok(false),
        CONFIGRET(code) => Err(format!("device manager: {code}").into()),
    }
}

fn id(device: &IMMDevice) -> Result<String> {
    unsafe {
        let id = device.GetId()?;
        let text = id.to_string();
        CoTaskMemFree(Some(id.0.cast()));
        Ok(text?)
    }
}

fn ids(chosen: impl Fn(&IMMDevice) -> bool) -> Result<Vec<String>> {
    let cables = cables()?.into_iter().filter(chosen);
    cables.map(|device| id(&device)).collect()
}

pub fn spare() -> Result<Vec<String>> {
    ids(|device| !stereo(device))
}

pub fn hidden() -> Result<Vec<String>> {
    ids(|device| unsafe { device.GetState() }.is_ok_and(|state| state == DEVICE_STATE_DISABLED))
}

pub fn hide(hidden: &[String]) -> Result<()> {
    let policy = policy()?;
    for id in ids(|_| true)? {
        let visible = !hidden.contains(&id);
        let id = HSTRING::from(id);
        unsafe { policy.set_endpoint_visibility(PCWSTR(id.as_ptr()), visible as i32) }.ok()?;
    }
    Ok(())
}

pub fn cable() -> Result<Device> {
    let mut known = KNOWN.lock().unwrap();
    if let Some(id) = known.as_deref()
        && let Ok(device) = DeviceEnumerator::new()?.get_device(id)
        && matches!(device.get_state(), Ok(DeviceState::Active))
    {
        return Ok(device);
    }
    let device = outputs()?
        .into_iter()
        .find(|device| wired(device) && system(device).is_ok_and(|device| stereo(&device)))
        .ok_or("no VB-CABLE device")?;
    *known = Some(device.get_id()?);
    Ok(device)
}

pub fn on_cable() -> bool {
    let cable = cable().and_then(|device| Ok(device.get_id()?));
    matches!((current(), cable), (Ok(current), Ok(cable)) if current == cable)
}

pub fn own() -> Result<Vec<(String, String)>> {
    outputs()?
        .iter()
        .filter(|device| !wired(device))
        .map(|device| Ok((device.get_id()?, device.get_friendlyname()?)))
        .collect()
}

pub fn current() -> Result<String> {
    Ok(DeviceEnumerator::new()?
        .get_default_device(Direction::Render)?
        .get_id()?)
}

fn policy() -> Result<IPolicyConfig> {
    Ok(unsafe { CoCreateInstance(&POLICY, None, CLSCTX_ALL)? })
}

pub fn select(id: &str) -> Result<()> {
    let id = HSTRING::from(id);
    let policy = policy()?;
    for role in 0..ROLES {
        unsafe { policy.set_default_endpoint(PCWSTR(id.as_ptr()), role) }.ok()?;
    }
    Ok(())
}

fn output() -> Result<IMMDevice> {
    let output = cables()?.into_iter().find(stereo);
    Ok(output.ok_or("no VB-CABLE device")?)
}

pub fn name() -> Result<String> {
    Ok(property(&output()?, &PKEY_Device_DeviceDesc)?.to_string())
}

pub fn label(name: &str) -> Result<()> {
    if self::name()? == name {
        return Ok(());
    }
    let (id, name) = (HSTRING::from(id(&output()?)?), HSTRING::from(name));
    let text = PROPVARIANT_0_0 {
        vt: VT_LPWSTR,
        Anonymous: PROPVARIANT_0_0_0 {
            pwszVal: PWSTR(name.as_ptr().cast_mut()),
        },
        ..Default::default()
    };
    let value = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(text),
        },
    });
    let id = PCWSTR(id.as_ptr());
    unsafe { policy()?.set_property_value(id, 0, &PKEY_Device_DeviceDesc, &*value) }.ok()?;
    Ok(())
}

pub fn tune(rate: u32) -> Result<()> {
    let cable = cable()?;
    if cable.get_device_format()?.get_samplespersec() == rate {
        return Ok(());
    }
    let id = HSTRING::from(cable.get_id()?);
    let device = WaveFormat::new(24, 24, SampleType::Int, rate as usize, 2, None);
    let mix = WaveFormat::new(32, 32, SampleType::Float, rate as usize, 2, None);
    unsafe { policy()?.set_device_format(PCWSTR(id.as_ptr()), device.as_raw(), mix.as_raw()) }
        .ok()?;
    sleep(SETTLE);
    Ok(())
}

pub struct Knob(IAudioEndpointVolume);

impl Knob {
    pub fn open() -> Result<Self> {
        let cable = system(&cable()?)?;
        Ok(Self(unsafe { cable.Activate(CLSCTX_ALL, None)? }))
    }

    pub fn volume(&self) -> Result<Volume> {
        unsafe {
            Ok(Volume {
                level: (self.0.GetMasterVolumeLevelScalar()? * 100.0).round() as u8,
                muted: self.0.GetMute()?.as_bool(),
            })
        }
    }

    pub fn set(&self, volume: Volume) -> Result<()> {
        unsafe {
            self.0
                .SetMasterVolumeLevelScalar(volume.level as f32 / 100.0, std::ptr::null())?;
            self.0.SetMute(volume.muted, std::ptr::null())?;
        }
        Ok(())
    }
}
