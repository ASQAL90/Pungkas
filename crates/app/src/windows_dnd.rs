//! Thin COM wrapper around `QuietHoursSettings` (Windows only).
//!
//! This is the undocumented interface behind the Windows 10 "Focus assist" and
//! Windows 11 "Do not disturb" toggles. It is hosted by `WpnUserService`.
//! Everything decision-shaped lives in [`pungkas_core::AutomaticDnd`]; this
//! module only moves strings in and out of COM.
//!
//! The interface layout comes from the public IDL reconstructed by Rafael
//! Rivera and from the LoudToast and focus-time-app projects. Only the two
//! `UserSelectedProfile` members are declared, because they are the only ones
//! this app needs. Keeping the vtable short avoids declaring members with
//! unknown signatures.

#![allow(non_snake_case)]

use pungkas_core::{DndError, QuietHoursApi};
use windows::core::{GUID, PCWSTR, PWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
};

/// `CLSID_QuietHoursSettings` from `QuietHours.dll`.
const CLSID_QUIET_HOURS_SETTINGS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);

#[windows::core::interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
unsafe trait IQuietHoursSettings: windows::core::IUnknown {
    /// `get_UserSelectedProfile`. COM returns the string through `value` and
    /// an `HRESULT`; the wrapper turns that into `Result<()>`.
    unsafe fn UserSelectedProfile(&self, value: *mut PWSTR) -> windows::core::Result<()>;
    unsafe fn SetUserSelectedProfile(&self, value: PCWSTR) -> windows::core::Result<()>;
}

/// Holds the COM apartment for as long as the controller lives.
struct Apartment {
    uninitialize: bool,
}

impl Apartment {
    fn join() -> Self {
        // `RPC_E_CHANGED_MODE` means another part of the process already picked
        // a different apartment. COM still works; just do not uninitialize it.
        let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self {
            uninitialize: result.is_ok(),
        }
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.uninitialize {
            unsafe { CoUninitialize() };
        }
    }
}

/// Live connection to the quiet-hours settings object.
pub struct QuietHoursCom {
    settings: IQuietHoursSettings,
    _apartment: Apartment,
}

impl QuietHoursCom {
    pub fn connect() -> Result<Self, DndError> {
        let apartment = Apartment::join();
        let settings: IQuietHoursSettings =
            unsafe { CoCreateInstance(&CLSID_QUIET_HOURS_SETTINGS, None, CLSCTX_LOCAL_SERVER) }
                .map_err(|error| {
                    log(&format!("CoCreateInstance failed: {error}"));
                    DndError::Failed
                })?;

        Ok(Self {
            settings,
            _apartment: apartment,
        })
    }
}

impl QuietHoursApi for QuietHoursCom {
    fn current_profile(&mut self) -> Result<String, DndError> {
        let mut raw = PWSTR::null();
        unsafe { self.settings.UserSelectedProfile(&mut raw) }.map_err(|error| {
            log(&format!("UserSelectedProfile failed: {error}"));
            DndError::Failed
        })?;
        // `to_string` can fail on malformed UTF-16. Free the COM allocation in
        // every case, including that error path.
        let converted = unsafe { raw.to_string() };
        unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(raw.0 as *const _)) };
        let text = converted.map_err(|error| {
            log(&format!("profile string failed: {error}"));
            DndError::Failed
        })?;
        Ok(text)
    }

    fn set_profile(&mut self, profile: &str) -> Result<(), DndError> {
        let wide: Vec<u16> = profile.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { self.settings.SetUserSelectedProfile(PCWSTR(wide.as_ptr())) }.map_err(|error| {
            log(&format!("SetUserSelectedProfile failed: {error}"));
            DndError::Failed
        })
    }
}

/// Keep the diagnostic log small even if a COM call fails every 30 seconds.
const MAX_LOG_BYTES: u64 = 256 * 1024;
/// Truncate pathological error strings so one line cannot fill the log.
const MAX_LOG_LINE_CHARS: usize = 1_000;

/// Append one line to `%APPDATA%\Pungkas\dnd.log`.
///
/// The app has no console, so this is the only way to explain a failed COM call
/// during a live Windows session. It is local, rotated, and never sent anywhere.
fn log(message: &str) {
    use std::io::Write;

    let Some(base) = std::env::var_os("APPDATA") else {
        return;
    };
    let dir = std::path::PathBuf::from(base).join("Pungkas");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }

    let path = dir.join("dnd.log");
    if std::fs::metadata(&path).is_ok_and(|metadata| metadata.len() > MAX_LOG_BYTES) {
        let old = dir.join("dnd.log.1");
        let _ = std::fs::remove_file(&old);
        let _ = std::fs::rename(&path, &old);
    }

    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let line: String = message.chars().take(MAX_LOG_LINE_CHARS).collect();
        let _ = writeln!(file, "{line}");
    }
}
