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

use std::sync::atomic::{AtomicBool, Ordering};

use pungkas_core::{
    AppNotificationApi, AppNotificationState, DndError, FocusToggle, FocusToggleApi, QuietHoursApi,
};
use windows::core::{GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, WIN32_ERROR,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_READ,
    KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_VALUE_TYPE,
};
use windows::Win32::System::Services::{
    CloseServiceHandle, ControlService, OpenSCManagerW, OpenServiceW, QueryServiceStatusEx,
    StartServiceW, SC_HANDLE, SC_MANAGER_CONNECT, SC_STATUS_PROCESS_INFO, SERVICE_CONTROL_STOP,
    SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_START, SERVICE_START_PENDING, SERVICE_STATUS,
    SERVICE_STATUS_CURRENT_STATE, SERVICE_STATUS_PROCESS, SERVICE_STOP, SERVICE_STOPPED,
    SERVICE_STOP_PENDING,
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
    fn create_settings() -> windows::core::Result<IQuietHoursSettings> {
        unsafe { CoCreateInstance(&CLSID_QUIET_HOURS_SETTINGS, None, CLSCTX_LOCAL_SERVER) }
    }

    pub fn connect() -> Result<Self, DndError> {
        let apartment = Apartment::join();
        let settings = Self::create_settings().map_err(|error| {
            log(&format!("CoCreateInstance failed: {error}"));
            DndError::Failed
        })?;

        Ok(Self {
            settings,
            _apartment: apartment,
        })
    }

    /// Re-create the COM proxy after the notification service restarts. The
    /// per-user service can take a moment to register its class again.
    fn reconnect(&mut self) -> Result<(), DndError> {
        let mut last_error = None;
        for attempt in 0..10 {
            match Self::create_settings() {
                Ok(settings) => {
                    self.settings = settings;
                    return Ok(());
                }
                Err(error) => {
                    last_error = Some(error);
                    if attempt < 9 {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                }
            }
        }
        if let Some(error) = last_error {
            log(&format!("CoCreateInstance reconnect failed: {error}"));
        }
        Err(DndError::Failed)
    }

    fn read_profile_once(&mut self) -> Result<String, String> {
        let mut raw = PWSTR::null();
        unsafe { self.settings.UserSelectedProfile(&mut raw) }
            .map_err(|error| format!("UserSelectedProfile failed: {error}"))?;
        // `to_string` can fail on malformed UTF-16. Free the COM allocation in
        // every case, including that error path.
        let converted = unsafe { raw.to_string() };
        unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(raw.0 as *const _)) };
        converted.map_err(|error| format!("profile string failed: {error}"))
    }

    fn read_profile(&mut self) -> Result<String, DndError> {
        match self.read_profile_once() {
            Ok(text) => Ok(text),
            Err(first) => {
                log(&format!("{first}; reconnecting quiet hours"));
                self.reconnect()?;
                self.read_profile_once().map_err(|error| {
                    log(&error);
                    DndError::Failed
                })
            }
        }
    }
}

impl QuietHoursApi for QuietHoursCom {
    fn current_profile(&mut self) -> Result<String, DndError> {
        self.read_profile()
    }

    fn set_profile(&mut self, profile: &str) -> Result<(), DndError> {
        let wide: Vec<u16> = profile.encode_utf16().chain(std::iter::once(0)).collect();
        if let Err(first) = unsafe { self.settings.SetUserSelectedProfile(PCWSTR(wide.as_ptr())) } {
            log(&format!(
                "SetUserSelectedProfile failed: {first}; reconnecting"
            ));
            self.reconnect()?;
            unsafe { self.settings.SetUserSelectedProfile(PCWSTR(wide.as_ptr())) }.map_err(
                |error| {
                    log(&format!("SetUserSelectedProfile failed: {error}"));
                    DndError::Failed
                },
            )?;
        }
        Ok(())
    }
}

const CLSID_NOTIFICATION_SETTINGS: GUID = GUID::from_u128(0xd18705be_fc2f_44c8_aeff_1cd49aea8fc1);
const NEW_TEAMS_AUMID: &str = "MSTeams_8wekyb3d8bbwe!MSTeams";
const CLASSIC_TEAMS_AUMID: &str = "MSTeams_8wekyb3d8bbwe!App";
const WHATSAPP_AUMID: &str = "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App";
const TELEGRAM_AUMID: &str = "Telegram.TelegramDesktop";
const SLACK_AUMID: &str = "com.squirrel.slack.Slack";
const DISCORD_AUMID: &str = "com.squirrel.Discord.Discord";
const SIGNAL_AUMID: &str = "org.whispersystems.signal-desktop";
const SKYPE_AUMID: &str = "Microsoft.SkypeApp_kzf8qxf38zg5c!App";
const NEW_OUTLOOK_AUMID: &str =
    "Microsoft.OutlookForWindows_8wekyb3d8bbwe!Microsoft.OutlookforWindows";

#[windows::core::interface("443b1739-3779-4aba-953b-9e4ff84dd4b6")]
unsafe trait INotificationSettings: windows::core::IUnknown {
    unsafe fn GetSettingsForAumid(
        &self,
        aumid: PCWSTR,
        settings: *mut Option<IAumidNotificationSettings>,
    ) -> windows::core::Result<()>;
}

#[windows::core::interface("9dca8f00-cb98-434b-9473-5a0691200dc4")]
unsafe trait IAumidNotificationSettings: windows::core::IUnknown {
    unsafe fn get_Aumid(&self, value: *mut PWSTR) -> windows::core::Result<()>;
    unsafe fn get_PackageFullName(&self, value: *mut PWSTR) -> windows::core::Result<()>;
    unsafe fn get_Enabled(&self, value: *mut i32) -> windows::core::Result<()>;
    unsafe fn put_Enabled(&self, value: i32) -> windows::core::Result<()>;
    unsafe fn get_ShowBanner(&self, value: *mut i32) -> windows::core::Result<()>;
    unsafe fn put_ShowBanner(&self, value: i32) -> windows::core::Result<()>;
    unsafe fn get_ShowInActionCenter(&self, value: *mut i32) -> windows::core::Result<()>;
    unsafe fn put_ShowInActionCenter(&self, value: i32) -> windows::core::Result<()>;
    unsafe fn get_AllowContentAboveLock(&self, value: *mut i32) -> windows::core::Result<()>;
    unsafe fn put_AllowContentAboveLock(&self, value: i32) -> windows::core::Result<()>;
    unsafe fn get_AllowUrgentNotifications(&self, value: *mut i32) -> windows::core::Result<()>;
    unsafe fn put_AllowUrgentNotifications(&self, value: i32) -> windows::core::Result<()>;
}

/// COM connection to `NotificationController.dll` for per-app notification
/// switches. Each call creates a fresh proxy so it keeps working after the
/// notification service is refreshed for `ToastEnabled`.
pub struct AppNotificationCom {
    _apartment: Apartment,
}

impl AppNotificationCom {
    pub fn connect() -> Self {
        Self {
            _apartment: Apartment::join(),
        }
    }

    fn settings(aumid: &str) -> Result<IAumidNotificationSettings, DndError> {
        let wide_aumid: Vec<u16> = aumid.encode_utf16().chain(std::iter::once(0)).collect();
        let mut last_error = None;
        for attempt in 0..5 {
            let result = (|| -> windows::core::Result<Option<IAumidNotificationSettings>> {
                let service: INotificationSettings = unsafe {
                    CoCreateInstance(&CLSID_NOTIFICATION_SETTINGS, None, CLSCTX_LOCAL_SERVER)?
                };
                let mut settings = None;
                unsafe {
                    service.GetSettingsForAumid(PCWSTR(wide_aumid.as_ptr()), &mut settings)?;
                }
                Ok(settings)
            })();
            match result {
                Ok(Some(settings)) => return Ok(settings),
                Ok(None) => last_error = Some("GetSettingsForAumid returned null".to_owned()),
                Err(error) => last_error = Some(error.to_string()),
            }
            if attempt < 4 {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
        log(&format!(
            "notification settings unavailable for {aumid}: {}",
            last_error.unwrap_or_else(|| "unknown error".to_owned())
        ));
        Err(DndError::Failed)
    }
}

impl AppNotificationApi for AppNotificationCom {
    fn read_app(&mut self, aumid: &str) -> Result<AppNotificationState, DndError> {
        let settings = Self::settings(aumid)?;
        let mut enabled = 0i32;
        let mut show_banner = 0i32;
        let mut allow_urgent = 0i32;
        let result = (|| -> windows::core::Result<()> {
            unsafe {
                settings.get_Enabled(&mut enabled)?;
                settings.get_ShowBanner(&mut show_banner)?;
                settings.get_AllowUrgentNotifications(&mut allow_urgent)?;
            }
            Ok(())
        })();
        result.map_err(|error| {
            log(&format!(
                "reading app notifications failed for {aumid}: {error}"
            ));
            DndError::Failed
        })?;
        Ok(AppNotificationState {
            enabled: enabled.max(0) as u32,
            show_banner: show_banner.max(0) as u32,
            allow_urgent: allow_urgent.max(0) as u32,
        })
    }

    fn write_app(&mut self, aumid: &str, state: AppNotificationState) -> Result<(), DndError> {
        let settings = Self::settings(aumid)?;
        let result = (|| -> windows::core::Result<()> {
            unsafe {
                settings.put_ShowBanner(state.show_banner as i32)?;
                settings.put_AllowUrgentNotifications(state.allow_urgent as i32)?;
                settings.put_Enabled(state.enabled as i32)?;
            }
            Ok(())
        })();
        result.map_err(|error| {
            log(&format!(
                "writing app notifications failed for {aumid}: {error}"
            ));
            DndError::Failed
        })
    }
}

fn env_dir(name: &str) -> Option<std::path::PathBuf> {
    std::env::var_os(name)
        .map(std::path::PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
}

fn package_present(package_family: &str) -> bool {
    env_dir("LOCALAPPDATA")
        .map(|base| base.join("Packages").join(package_family).is_dir())
        .unwrap_or(false)
}

fn dir_present(base: Option<std::path::PathBuf>, parts: &[&str]) -> bool {
    let Some(mut path) = base else {
        return false;
    };
    for part in parts {
        path.push(part);
    }
    path.is_dir()
}

fn notification_key_exists(aumid: &str) -> bool {
    let subkey = wide(&format!(
        r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\{aumid}"
    ));
    let mut key = HKEY::default();
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            None,
            KEY_QUERY_VALUE,
            &mut key,
        )
    };
    if opened == ERROR_SUCCESS {
        let _ = unsafe { RegCloseKey(key) };
        true
    } else {
        false
    }
}

/// Popular distracting apps that are actually present for this user. Standard
/// install/data folders are checked first; an existing Windows notification
/// settings key also counts, which covers custom install locations.
pub fn installed_popular_aumids() -> Vec<String> {
    let local = env_dir("LOCALAPPDATA");
    let roaming = env_dir("APPDATA");
    let mut aumids: Vec<String> = Vec::new();
    let mut add = |aumid: &str, present: bool| {
        if present && !aumids.iter().any(|existing| existing == aumid) {
            aumids.push(aumid.to_owned());
        }
    };

    add(
        NEW_TEAMS_AUMID,
        package_present("MSTeams_8wekyb3d8bbwe") || notification_key_exists(NEW_TEAMS_AUMID),
    );
    add(
        CLASSIC_TEAMS_AUMID,
        dir_present(local.clone(), &["Microsoft", "Teams"])
            || notification_key_exists(CLASSIC_TEAMS_AUMID),
    );
    add(
        WHATSAPP_AUMID,
        package_present("5319275A.WhatsAppDesktop_cv1g1gvanyjgm")
            || notification_key_exists(WHATSAPP_AUMID),
    );
    add(
        TELEGRAM_AUMID,
        dir_present(roaming.clone(), &["Telegram Desktop"])
            || dir_present(local.clone(), &["Programs", "Telegram Desktop"])
            || notification_key_exists(TELEGRAM_AUMID),
    );
    add(
        SLACK_AUMID,
        dir_present(local.clone(), &["slack"])
            || dir_present(roaming.clone(), &["Slack"])
            || notification_key_exists(SLACK_AUMID),
    );
    add(
        DISCORD_AUMID,
        dir_present(local.clone(), &["Discord"])
            || dir_present(roaming.clone(), &["discord"])
            || notification_key_exists(DISCORD_AUMID),
    );
    add(
        SIGNAL_AUMID,
        dir_present(roaming.clone(), &["Signal"])
            || dir_present(local.clone(), &["Programs", "signal-desktop"])
            || notification_key_exists(SIGNAL_AUMID),
    );
    add(
        SKYPE_AUMID,
        package_present("Microsoft.SkypeApp_kzf8qxf38zg5c") || notification_key_exists(SKYPE_AUMID),
    );
    add(
        NEW_OUTLOOK_AUMID,
        package_present("Microsoft.OutlookForWindows_8wekyb3d8bbwe")
            || notification_key_exists(NEW_OUTLOOK_AUMID),
    );

    aumids
}

/// Registry-backed control for the extra switches a Windows Focus session
/// temporarily changes: the Notifications master toggle plus taskbar badges
/// and flashing. These are ordinary per-user values, so no administrator
/// rights are needed; the values are restored exactly as they were found.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegistryFocusToggles;

const PUSH_NOTIFICATIONS_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\PushNotifications";
const EXPLORER_ADVANCED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";

fn focus_target(toggle: FocusToggle) -> (&'static str, &'static str) {
    match toggle {
        FocusToggle::Notifications => (PUSH_NOTIFICATIONS_KEY, "ToastEnabled"),
        FocusToggle::TaskbarBadges => (EXPLORER_ADVANCED_KEY, "TaskbarBadges"),
        FocusToggle::TaskbarFlashing => (EXPLORER_ADVANCED_KEY, "TaskbarFlashing"),
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn check_registry(status: WIN32_ERROR, action: &str) -> Result<(), DndError> {
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        log(&format!("{action} failed: win32 error {}", status.0));
        Err(DndError::Failed)
    }
}

/// Registry writes alone do not reach the running notification service on
/// current Windows 11 builds. Windows Settings refreshes `WpnUserService` when
/// the master Notifications toggle changes, so Pungkas does the same for the
/// signed-in session. The service DACL grants interactive users stop/start.
const SERVICES_KEY: &str = r"SYSTEM\CurrentControlSet\Services";
const WPN_USER_SERVICE_PREFIX: &str = "WpnUserService_";
const SERVICE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
static NOTIFICATION_REFRESH_PENDING: AtomicBool = AtomicBool::new(false);

struct ScHandle(SC_HANDLE);

impl Drop for ScHandle {
    fn drop(&mut self) {
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

fn wpn_user_service_names() -> Result<Vec<Vec<u16>>, DndError> {
    let subkey = wide(SERVICES_KEY);
    let mut key = HKEY::default();
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey.as_ptr()),
            None,
            KEY_READ,
            &mut key,
        )
    };
    check_registry(opened, "RegOpenKeyExW(services)")?;

    let mut names = Vec::new();
    let mut index = 0u32;
    loop {
        let mut buffer = [0u16; 256];
        let mut length = buffer.len() as u32;
        let status = unsafe {
            RegEnumKeyExW(
                key,
                index,
                Some(PWSTR(buffer.as_mut_ptr())),
                &mut length,
                None,
                None,
                None,
                None,
            )
        };
        if status == ERROR_NO_MORE_ITEMS {
            break;
        }
        if status != ERROR_SUCCESS {
            let _ = unsafe { RegCloseKey(key) };
            return check_registry(status, "RegEnumKeyExW(services)").map(|_| names);
        }
        let name = String::from_utf16_lossy(&buffer[..length as usize]);
        if name.starts_with(WPN_USER_SERVICE_PREFIX) {
            names.push(wide(&name));
        }
        index += 1;
    }
    let _ = unsafe { RegCloseKey(key) };
    Ok(names)
}

fn query_service_process(
    service: SC_HANDLE,
) -> Result<(u32, SERVICE_STATUS_CURRENT_STATE), DndError> {
    let mut info = SERVICE_STATUS_PROCESS::default();
    let bytes = unsafe {
        std::slice::from_raw_parts_mut(
            &mut info as *mut SERVICE_STATUS_PROCESS as *mut u8,
            std::mem::size_of::<SERVICE_STATUS_PROCESS>(),
        )
    };
    let mut needed = 0u32;
    unsafe { QueryServiceStatusEx(service, SC_STATUS_PROCESS_INFO, Some(bytes), &mut needed) }
        .map_err(|error| {
            log(&format!("QueryServiceStatusEx failed: {error}"));
            DndError::Failed
        })?;
    Ok((info.dwProcessId, info.dwCurrentState))
}

fn wait_for_service_running(service: SC_HANDLE, old_process_id: u32) -> Result<(), DndError> {
    let started = std::time::Instant::now();
    loop {
        let (process_id, state) = query_service_process(service)?;
        if state == SERVICE_RUNNING && process_id != 0 && process_id != old_process_id {
            return Ok(());
        }
        if started.elapsed() >= SERVICE_TIMEOUT {
            log(&format!(
                "WpnUserService did not reach RUNNING with a new process (state {}, pid {process_id})",
                state.0
            ));
            return Err(DndError::Failed);
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
}

/// Restart the per-session notifications service so `ToastEnabled` takes effect
/// immediately. Only the `WpnUserService_*` instance exposed to this session
/// opens; stale instances from earlier sessions are skipped.
fn refresh_notification_service() -> Result<(), DndError> {
    let names = wpn_user_service_names()?;
    let scm = unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) }
        .map_err(|error| {
            log(&format!("OpenSCManagerW failed: {error}"));
            DndError::Failed
        })?;
    let scm = ScHandle(scm);

    let mut service = None;
    for name in &names {
        match unsafe {
            OpenServiceW(
                scm.0,
                PCWSTR(name.as_ptr()),
                SERVICE_QUERY_STATUS | SERVICE_STOP | SERVICE_START,
            )
        } {
            Ok(handle) => {
                service = Some(ScHandle(handle));
                break;
            }
            Err(_) => continue,
        }
    }
    let service = service.ok_or_else(|| {
        log("WpnUserService for this session was not found");
        DndError::Failed
    })?;

    let (old_process_id, state) = query_service_process(service.0)?;
    if state == SERVICE_RUNNING {
        let mut stop_status = SERVICE_STATUS::default();
        unsafe { ControlService(service.0, SERVICE_CONTROL_STOP, &mut stop_status) }.map_err(
            |error| {
                log(&format!("ControlService(stop) failed: {error}"));
                DndError::Failed
            },
        )?;

        // Wait until the old process is gone. Windows may restart the user
        // service on its own; if that already happened with a new pid, the
        // registry value has been re-read and there is nothing left to start.
        let started = std::time::Instant::now();
        loop {
            let (process_id, state) = query_service_process(service.0)?;
            if state == SERVICE_RUNNING && process_id != 0 && process_id != old_process_id {
                return Ok(());
            }
            if state == SERVICE_STOPPED {
                break;
            }
            if started.elapsed() >= SERVICE_TIMEOUT {
                log(&format!(
                    "WpnUserService did not stop (state {}, pid {process_id})",
                    state.0
                ));
                return Err(DndError::Failed);
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    } else if state == SERVICE_STOP_PENDING {
        let started = std::time::Instant::now();
        loop {
            let (_, state) = query_service_process(service.0)?;
            if state == SERVICE_STOPPED {
                break;
            }
            if started.elapsed() >= SERVICE_TIMEOUT {
                log("WpnUserService did not finish stopping");
                return Err(DndError::Failed);
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    } else if state != SERVICE_STOPPED && state != SERVICE_START_PENDING {
        log(&format!(
            "WpnUserService is in unexpected state {}",
            state.0
        ));
        return Err(DndError::Failed);
    }

    if state != SERVICE_START_PENDING {
        let old_process_id = if state == SERVICE_STOPPED {
            0
        } else {
            old_process_id
        };
        unsafe { StartServiceW(service.0, None) }.map_err(|error| {
            log(&format!("StartServiceW failed: {error}"));
            DndError::Failed
        })?;
        wait_for_service_running(service.0, old_process_id)
    } else {
        wait_for_service_running(service.0, old_process_id)
    }
}

/// Remember a refresh that failed so the next recovery attempt applies the
/// registry value that is already on disk before trusting the setting.
fn apply_notification_registry_change() -> Result<(), DndError> {
    NOTIFICATION_REFRESH_PENDING.store(true, Ordering::SeqCst);
    refresh_notification_service()?;
    NOTIFICATION_REFRESH_PENDING.store(false, Ordering::SeqCst);
    Ok(())
}

fn retry_notification_refresh_if_pending() -> Result<(), DndError> {
    if NOTIFICATION_REFRESH_PENDING.load(Ordering::SeqCst) {
        refresh_notification_service()?;
        NOTIFICATION_REFRESH_PENDING.store(false, Ordering::SeqCst);
    }
    Ok(())
}

impl FocusToggleApi for RegistryFocusToggles {
    fn read(&mut self, toggle: FocusToggle) -> Result<Option<u32>, DndError> {
        if toggle == FocusToggle::Notifications {
            retry_notification_refresh_if_pending()?;
        }
        let (subkey, name) = focus_target(toggle);
        let subkey = wide(subkey);
        let name = wide(name);
        let mut handle = HKEY::default();
        let opened = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                None,
                KEY_QUERY_VALUE,
                &mut handle,
            )
        };
        if opened == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check_registry(opened, "RegOpenKeyExW(read)")?;

        let mut value: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let mut kind = REG_VALUE_TYPE(0);
        let status = unsafe {
            RegQueryValueExW(
                handle,
                PCWSTR(name.as_ptr()),
                None,
                Some(&mut kind),
                Some(&mut value as *mut u32 as *mut u8),
                Some(&mut size),
            )
        };
        let closed = unsafe { RegCloseKey(handle) };
        let _ = closed;
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check_registry(status, "RegQueryValueExW")?;
        if kind != REG_DWORD || size != std::mem::size_of::<u32>() as u32 {
            log(&format!(
                "focus toggle {toggle:?} has an unexpected registry type {kind:?} or size {size}"
            ));
            return Err(DndError::Failed);
        }
        Ok(Some(value))
    }

    fn write(&mut self, toggle: FocusToggle, value: u32) -> Result<(), DndError> {
        let (subkey, name) = focus_target(toggle);
        let subkey = wide(subkey);
        let name = wide(name);
        let mut handle = HKEY::default();
        let status = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut handle,
                None,
            )
        };
        check_registry(status, "RegCreateKeyExW")?;
        let bytes = value.to_le_bytes();
        let status =
            unsafe { RegSetValueExW(handle, PCWSTR(name.as_ptr()), None, REG_DWORD, Some(&bytes)) };
        let _ = unsafe { RegCloseKey(handle) };
        check_registry(status, "RegSetValueExW")?;
        if toggle == FocusToggle::Notifications {
            apply_notification_registry_change()?;
        }
        Ok(())
    }

    fn delete(&mut self, toggle: FocusToggle) -> Result<(), DndError> {
        let (subkey, name) = focus_target(toggle);
        let subkey = wide(subkey);
        let name = wide(name);
        let mut handle = HKEY::default();
        let opened = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                None,
                KEY_SET_VALUE,
                &mut handle,
            )
        };
        if opened == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check_registry(opened, "RegOpenKeyExW(delete)")?;
        let status = unsafe { RegDeleteValueW(handle, PCWSTR(name.as_ptr())) };
        let _ = unsafe { RegCloseKey(handle) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check_registry(status, "RegDeleteValueW")?;
        if toggle == FocusToggle::Notifications {
            apply_notification_registry_change()?;
        }
        Ok(())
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

const TEAMS_DND_NEEDLE: &[u8] = b"respectOsDnDForCustomToasts";

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn parse_teams_dnd_toggle(bytes: &[u8]) -> Option<bool> {
    let mut offset = 0;
    let mut last = None;
    while let Some(found) = find_subslice(&bytes[offset..], TEAMS_DND_NEEDLE) {
        let index = offset + found;
        last = Some(index);
        offset = index + TEAMS_DND_NEEDLE.len();
    }
    let index = last?;
    let start = index + TEAMS_DND_NEEDLE.len();
    let end = (start + 24).min(bytes.len());
    let tail = &bytes[start..end];
    let on = find_subslice(tail, b"On");
    let off = find_subslice(tail, b"Off");
    match (on, off) {
        (Some(on), Some(off)) => Some(on < off),
        (Some(_), None) => Some(true),
        (None, Some(_)) => Some(false),
        (None, None) => None,
    }
}

/// Best-effort read of Teams' own "respect Windows DND" preference. New Teams
/// keeps it in its WebView IndexedDB log; there is no Windows API for it.
/// `Some(true)` = On, `Some(false)` = Off, `None` = could not find the record.
pub fn teams_respects_windows_dnd() -> Option<bool> {
    let base = env_dir("LOCALAPPDATA")?
        .join("Packages")
        .join("MSTeams_8wekyb3d8bbwe")
        .join("LocalCache")
        .join("Microsoft")
        .join("MSTeams")
        .join("EBWebView");
    let mut files = Vec::new();
    let profiles = std::fs::read_dir(&base).ok()?;
    for profile in profiles.flatten() {
        let name = profile.file_name();
        if !name.to_string_lossy().starts_with("WV2Profile_") {
            continue;
        }
        let Some(origins) = std::fs::read_dir(profile.path().join("IndexedDB")).ok() else {
            continue;
        };
        for origin in origins.flatten() {
            let Ok(files_in_origin) = std::fs::read_dir(origin.path()) else {
                continue;
            };
            for file in files_in_origin.flatten() {
                let path = file.path();
                let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
                if extension == "log" || extension == "ldb" {
                    if let Ok(metadata) = file.metadata() {
                        if metadata.len() <= 16 * 1024 * 1024 {
                            let modified = metadata.modified().unwrap_or(std::time::UNIX_EPOCH);
                            files.push((modified, path));
                        }
                    }
                }
            }
        }
    }
    files.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    for (_, path) in files {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        if let Some(state) = parse_teams_dnd_toggle(&bytes) {
            return Some(state);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_targets_are_the_per_user_settings_windows_writes() {
        assert_eq!(
            focus_target(FocusToggle::Notifications),
            (
                r"Software\Microsoft\Windows\CurrentVersion\PushNotifications",
                "ToastEnabled"
            )
        );
        assert_eq!(
            focus_target(FocusToggle::TaskbarBadges),
            (
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
                "TaskbarBadges"
            )
        );
        assert_eq!(
            focus_target(FocusToggle::TaskbarFlashing),
            (
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
                "TaskbarFlashing"
            )
        );
    }

    #[test]
    fn reads_the_latest_teams_dnd_preference_from_indexeddb_bytes() {
        let mut bytes = b"junkrespectOsDnDForCustomToasts\"\x03On{Cmore".to_vec();
        bytes.extend_from_slice(b"junkrespectOsDnDForCustomToasts\"\x03Off{Cmore");
        assert_eq!(parse_teams_dnd_toggle(&bytes), Some(false));

        let on = b"junkrespectOsDnDForCustomToasts\"\x03On{Cmore";
        assert_eq!(parse_teams_dnd_toggle(on), Some(true));
        assert_eq!(parse_teams_dnd_toggle(b"no setting here"), None);
    }
}
