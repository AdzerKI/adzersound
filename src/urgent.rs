use crate::Result;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW,
};
use windows_core::w;

pub struct Urgent(HANDLE);

impl Urgent {
    pub fn enter() -> Result<Self> {
        let mut index = 0;
        Ok(Self(unsafe {
            AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut index)?
        }))
    }
}

impl Drop for Urgent {
    fn drop(&mut self) {
        let _ = unsafe { AvRevertMmThreadCharacteristics(self.0) };
    }
}
