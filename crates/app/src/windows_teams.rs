//! Automates Teams' own "When Windows Do not disturb is on" toggle.
//!
//! Teams stores this preference on its server and only updates the local
//! IndexedDB cache after the server accepts a change, so writing the cache
//! directly is fragile and can be overwritten. Instead the optional button in
//! the Teams guide drives Teams' real Settings UI through UI Automation.

use std::os::windows::process::CommandExt;
use std::time::{Duration, Instant};

use pungkas_app::teams::{is_teams_process_name, TeamsNotificationState};
use windows::core::BOOL;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationCacheRequest, IUIAutomationElement,
    IUIAutomationExpandCollapsePattern, IUIAutomationInvokePattern,
    IUIAutomationSelectionItemPattern, IUIAutomationTogglePattern, ToggleState_On,
    TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_ButtonControlTypeId,
    UIA_ClassNamePropertyId, UIA_ControlTypePropertyId, UIA_ExpandCollapsePatternId,
    UIA_HyperlinkControlTypeId, UIA_InvokePatternId, UIA_IsOffscreenPropertyId,
    UIA_MenuItemControlTypeId, UIA_NamePropertyId, UIA_SelectionItemPatternId,
    UIA_TabItemControlTypeId, UIA_TogglePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_CONTROL, VK_OEM_COMMA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowRect, SetForegroundWindow,
    ShowWindow, SW_RESTORE,
};

const TEAMS_APPS_FOLDER: &str = r"shell:AppsFolder\MSTeams_8wekyb3d8bbwe!MSTeams";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MORE_OPTIONS_AUTOMATION_ID: &str = "more-options-header";
const SETTINGS_SEARCH_AUTOMATION_ID: &str = "juno-search-settings-input";

/// Result of an explicit attempt to turn Teams' DND toggle on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamsAutoOutcome {
    AlreadyOn,
    AlreadyMuted,
    Enabled,
}

/// Why an explicit attempt could not confirm the toggle is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamsAutoError {
    TeamsNotRunning,
    SettingsNotOpened,
    ToggleNotFound,
    ToggleDisabled,
    ToggleUnsupported,
    ToggleFailed,
    VerificationFailed,
    ComFailed,
}

impl TeamsAutoError {
    /// Classify failures for the tutorial message without exposing COM details.
    pub fn is_layout_failure(self) -> bool {
        matches!(
            self,
            Self::SettingsNotOpened | Self::ToggleNotFound | Self::ToggleDisabled
        )
    }
}

/// Minimal element shape used by the pure target finder.
#[derive(Debug, Clone, PartialEq, Eq)]
struct UiNode {
    control_type: i32,
    name: String,
    class_name: String,
    automation_id: String,
    offscreen: bool,
    has_toggle: bool,
}

const UIA_BUTTON_CONTROL_TYPE: i32 = UIA_ButtonControlTypeId.0;
const UIA_HYPERLINK_CONTROL_TYPE: i32 = UIA_HyperlinkControlTypeId.0;
#[cfg(test)]
const UIA_TEXT_CONTROL_TYPE: i32 = 50020;

fn is_notifications_tab_name(name: &str) -> bool {
    let name = name.to_lowercase();
    [
        "notifications and activity",
        "notifikasi dan aktivitas",
        "通知和活动",
        "通知與活動",
        "सूचनाएं और गतिविधि",
    ]
    .iter()
    .any(|needle| name.contains(needle))
}

fn is_settings_menu_name(name: &str) -> bool {
    let name = name.to_lowercase();
    ["settings", "pengaturan", "设置", "設定", "सेटिंग्स"]
        .iter()
        .any(|needle| name.contains(needle))
}

fn is_target_toggle_name(name: &str) -> bool {
    let name = name.to_lowercase();
    [
        "do not disturb",
        "jangan ganggu",
        "请勿打扰",
        "請勿打擾",
        "परेशान न करें",
    ]
    .iter()
    .any(|needle| name.contains(needle))
}

fn is_mute_all_toggle_name(name: &str) -> bool {
    let name = name.to_lowercase();
    [
        "mute all notifications",
        "bisukan semua notifikasi",
        "senyapkan semua notifikasi",
        "matikan semua notifikasi",
        "将所有通知静音",
        "將所有通知靜音",
        "सभी सूचनाएं म्यूट करें",
        "सभी सूचनाओं को म्यूट करें",
    ]
    .iter()
    .any(|needle| name.contains(needle))
        || (name.contains("semua")
            && (name.contains("notifikasi") || name.contains("pemberitahuan"))
            && (name.contains("bisukan") || name.contains("senyapkan") || name.contains("matikan")))
        || ((name.contains("静音") || name.contains("靜音")) && name.contains("通知"))
}

fn is_switch(node: &UiNode) -> bool {
    node.has_toggle
        && !node.offscreen
        && node.control_type == UIA_BUTTON_CONTROL_TYPE
        && node.class_name.to_lowercase().contains("switch")
}

fn target_toggle_index(nodes: &[UiNode], allow_hyperlink: bool) -> Option<usize> {
    let switches: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| is_switch(node))
        .map(|(index, _)| index)
        .collect();

    let named: Vec<usize> = switches
        .iter()
        .copied()
        .filter(|&index| is_target_toggle_name(&nodes[index].name))
        .collect();
    if named.len() == 1 {
        return Some(named[0]);
    }
    if named.len() > 1 || !allow_hyperlink {
        return None;
    }

    // Hanya dipakai setelah tab Notifikasi dipastikan lewat nama tabnya.
    // Baris DND punya Hyperlink (di UI Inggris: "Open Windows Do not disturb
    // settings") tepat sebelum switch-nya. Jika satu Hyperlink diikuti lebih
    // dari satu switch dalam jendela jarak, anggap ambigu dan jangan klik.
    let mut linked: Vec<usize> = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        if node.control_type != UIA_HYPERLINK_CONTROL_TYPE {
            continue;
        }
        let end = (index + 3).min(nodes.len().saturating_sub(1));
        let found: Vec<usize> = ((index + 1)..=end)
            .filter(|&other| is_switch(&nodes[other]))
            .collect();
        match found.as_slice() {
            [] => {}
            [only] => {
                if !linked.contains(only) {
                    linked.push(*only);
                }
            }
            _ => return None,
        }
    }
    if linked.len() == 1 {
        Some(linked[0])
    } else {
        None
    }
}

fn mute_all_toggle_index(nodes: &[UiNode]) -> Option<usize> {
    let mut matches = nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| is_switch(node) && is_mute_all_toggle_name(&node.name));
    let first = matches.next()?.0;
    if matches.next().is_some() {
        None
    } else {
        Some(first)
    }
}

struct ComApartment {
    uninitialize: bool,
}

impl ComApartment {
    fn join() -> Self {
        let result = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self {
            uninitialize: result.is_ok(),
        }
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.uninitialize {
            unsafe { CoUninitialize() };
        }
    }
}

struct RestoreForeground {
    previous: HWND,
}

impl Drop for RestoreForeground {
    fn drop(&mut self) {
        if !self.previous.is_invalid() {
            let _ = unsafe { SetForegroundWindow(self.previous) };
        }
    }
}

/// Ask an already-running Teams instance to show its main window.
///
/// Callers must check [`teams_running`] first so this never starts Teams from
/// a cold state. A process that only lives in the system tray still counts.
fn show_teams_window() {
    let _ = std::process::Command::new("explorer.exe")
        .arg(TEAMS_APPS_FOLDER)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

/// True when new or classic Teams is running, including tray-only mode.
pub fn teams_running() -> bool {
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let length = entry
                    .szExeFile
                    .iter()
                    .position(|&unit| unit == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..length]);
                if is_teams_process_name(&name) {
                    found = true;
                    break;
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
        found
    }
}

struct BestTeamsWindow {
    hwnd: HWND,
    area: i64,
}

unsafe extern "system" fn collect_teams_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let best = unsafe { &mut *(lparam.0 as *mut BestTeamsWindow) };
    let mut class = [0u16; 64];
    let length = unsafe { GetClassNameW(hwnd, &mut class) };
    if length <= 0 || String::from_utf16_lossy(&class[..length as usize]) != "TeamsWebView" {
        return BOOL(1);
    }
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() {
        let area = i64::from(rect.right - rect.left) * i64::from(rect.bottom - rect.top);
        if area > best.area {
            best.hwnd = hwnd;
            best.area = area;
        }
    }
    BOOL(1)
}

fn find_teams_window(automation: &IUIAutomation) -> Option<IUIAutomationElement> {
    // Teams can have several top-level TeamsWebView windows (for example a
    // small pinned chat window); the largest one is the main Teams window.
    let mut best = BestTeamsWindow {
        hwnd: HWND::default(),
        area: 0,
    };
    let _ = unsafe {
        EnumWindows(
            Some(collect_teams_window),
            LPARAM(&mut best as *mut BestTeamsWindow as isize),
        )
    };
    if best.hwnd.is_invalid() {
        return None;
    }
    unsafe { automation.ElementFromHandle(best.hwnd) }.ok()
}

fn ensure_teams_window(automation: &IUIAutomation) -> Result<IUIAutomationElement, TeamsAutoError> {
    if let Some(window) = find_teams_window(automation) {
        return Ok(window);
    }
    // Opening a tray-only Teams is allowed, but a cold launch is not: the
    // guide only runs when Teams is already running.
    if !teams_running() {
        return Err(TeamsAutoError::TeamsNotRunning);
    }
    show_teams_window();
    let deadline = Instant::now() + Duration::from_secs(25);
    loop {
        if let Some(window) = find_teams_window(automation) {
            return Ok(window);
        }
        if Instant::now() >= deadline {
            return Err(TeamsAutoError::TeamsNotRunning);
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

fn activate_window(hwnd: HWND) -> RestoreForeground {
    let previous = unsafe { GetForegroundWindow() };
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetForegroundWindow(hwnd);
    }
    let deadline = Instant::now() + Duration::from_millis(300);
    while unsafe { GetForegroundWindow() } != hwnd && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    RestoreForeground { previous }
}

/// Send `Ctrl+,` only when Teams is actually foreground, so the shortcut can
/// never leak into another application. Returns whether it was sent.
fn send_ctrl_comma(hwnd: HWND) -> bool {
    if unsafe { GetForegroundWindow() } != hwnd {
        return false;
    }
    let control = VK_CONTROL.0 as u8;
    let comma = VK_OEM_COMMA.0 as u8;
    unsafe {
        keybd_event(control, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(comma, 0, KEYBD_EVENT_FLAGS(0), 0);
        std::thread::sleep(Duration::from_millis(30));
        keybd_event(comma, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(control, 0, KEYEVENTF_KEYUP, 0);
    }
    true
}

fn build_cache(automation: &IUIAutomation) -> Result<IUIAutomationCacheRequest, TeamsAutoError> {
    let cache =
        unsafe { automation.CreateCacheRequest() }.map_err(|_| TeamsAutoError::ComFailed)?;
    for property in [
        UIA_ControlTypePropertyId,
        UIA_NamePropertyId,
        UIA_ClassNamePropertyId,
        UIA_AutomationIdPropertyId,
        UIA_IsOffscreenPropertyId,
    ] {
        unsafe { cache.AddProperty(property) }.map_err(|_| TeamsAutoError::ComFailed)?;
    }
    Ok(cache)
}

fn node_from_element(element: &IUIAutomationElement) -> UiNode {
    let control_type = unsafe { element.CachedControlType() }
        .map(|value| value.0)
        .unwrap_or(-1);
    let offscreen = unsafe { element.CachedIsOffscreen() }
        .map(|value| value.as_bool())
        .unwrap_or(false);
    let name = unsafe { element.CachedName() }
        .map(|value| value.to_string())
        .unwrap_or_default();
    let class_name = unsafe { element.CachedClassName() }
        .map(|value| value.to_string())
        .unwrap_or_default();
    let automation_id = unsafe { element.CachedAutomationId() }
        .map(|value| value.to_string())
        .unwrap_or_default();
    // Pattern sengaja tidak diminta lewat cache: meminta TogglePattern untuk
    // semua elemen WebView membuat satu scan pohon memakan ratusan milidetik.
    // Kandidat switch diverifikasi live sebelum diklik.
    let has_toggle = control_type == UIA_BUTTON_CONTROL_TYPE
        && !offscreen
        && class_name.to_lowercase().contains("switch");
    UiNode {
        control_type,
        name,
        class_name,
        automation_id,
        offscreen,
        has_toggle,
    }
}

struct WindowScan {
    elements: Vec<IUIAutomationElement>,
    nodes: Vec<UiNode>,
    settings_search_visible: bool,
    tabs: Vec<usize>,
    more_button: Option<usize>,
}

fn scan_window(
    automation: &IUIAutomation,
    cache: &IUIAutomationCacheRequest,
    window: &IUIAutomationElement,
) -> Result<WindowScan, TeamsAutoError> {
    let condition =
        unsafe { automation.CreateTrueCondition() }.map_err(|_| TeamsAutoError::ComFailed)?;
    let array = unsafe { window.FindAllBuildCache(TreeScope_Descendants, &condition, cache) }
        .map_err(|_| TeamsAutoError::ComFailed)?;
    let length = unsafe { array.Length() }.map_err(|_| TeamsAutoError::ComFailed)?;
    let mut elements = Vec::with_capacity(length.max(0) as usize);
    let mut nodes = Vec::with_capacity(length.max(0) as usize);
    for index in 0..length {
        if let Ok(element) = unsafe { array.GetElement(index) } {
            let node = node_from_element(&element);
            elements.push(element);
            nodes.push(node);
        }
    }
    let settings_search_visible = nodes
        .iter()
        .any(|node| node.automation_id == SETTINGS_SEARCH_AUTOMATION_ID && !node.offscreen);
    let tabs = nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| node.control_type == UIA_TabItemControlTypeId.0)
        .map(|(index, _)| index)
        .collect();
    let more_button = nodes
        .iter()
        .position(|node| node.automation_id == MORE_OPTIONS_AUTOMATION_ID && !node.offscreen);
    Ok(WindowScan {
        elements,
        nodes,
        settings_search_visible,
        tabs,
        more_button,
    })
}

fn tabs_from_scan(scan: &WindowScan) -> Vec<IUIAutomationElement> {
    scan.tabs
        .iter()
        .filter_map(|&index| scan.elements.get(index).cloned())
        .collect()
}

fn find_toggle_in_scan(scan: &WindowScan, allow_hyperlink: bool) -> Option<IUIAutomationElement> {
    target_toggle_index(&scan.nodes, allow_hyperlink)
        .and_then(|index| scan.elements.get(index).cloned())
}

fn find_mute_all_toggle_in_scan(scan: &WindowScan) -> Option<IUIAutomationElement> {
    mute_all_toggle_index(&scan.nodes).and_then(|index| scan.elements.get(index).cloned())
}

fn find_mute_all_toggle(
    automation: &IUIAutomation,
    cache: &IUIAutomationCacheRequest,
    window: &IUIAutomationElement,
) -> Option<IUIAutomationElement> {
    let scan = scan_window(automation, cache, window).ok()?;
    find_mute_all_toggle_in_scan(&scan)
}

fn element_name(element: &IUIAutomationElement) -> String {
    unsafe { element.CurrentName() }
        .map(|name| name.to_string())
        .unwrap_or_default()
}

fn wait_for_tabs(
    automation: &IUIAutomation,
    cache: &IUIAutomationCacheRequest,
    window: &IUIAutomationElement,
    timeout: Duration,
) -> Result<(WindowScan, Vec<IUIAutomationElement>), TeamsAutoError> {
    let deadline = Instant::now() + timeout;
    loop {
        let scan = scan_window(automation, cache, window)?;
        if scan.settings_search_visible && scan.tabs.len() >= 3 {
            let tabs = tabs_from_scan(&scan);
            return Ok((scan, tabs));
        }
        if Instant::now() >= deadline {
            return Err(TeamsAutoError::SettingsNotOpened);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn open_settings_menu(
    automation: &IUIAutomation,
    cache: &IUIAutomationCacheRequest,
    window: &IUIAutomationElement,
    scan: Option<&WindowScan>,
) -> Result<(), TeamsAutoError> {
    let more_index = match scan.and_then(|scan| scan.more_button) {
        Some(index) => Some(index),
        None => scan_window(automation, cache, window)?.more_button,
    };
    let more = match (scan, more_index) {
        (Some(scan), Some(index)) => scan.elements.get(index).cloned(),
        (None, Some(index)) => find_more_button(automation, cache, window, index),
        _ => None,
    }
    .ok_or(TeamsAutoError::SettingsNotOpened)?;
    let expand = unsafe {
        more.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)
    }
    .map_err(|_| TeamsAutoError::SettingsNotOpened)?;
    let _ = unsafe { expand.Expand() };

    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        let menu = scan_window(automation, cache, window)?;
        let settings_item = menu.nodes.iter().enumerate().find(|(_, node)| {
            node.control_type == UIA_MenuItemControlTypeId.0
                && !node.offscreen
                && is_settings_menu_name(&node.name)
        });
        if let Some((index, _)) = settings_item {
            if let Some(element) = menu.elements.get(index) {
                let invoke = unsafe {
                    element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                }
                .map_err(|_| TeamsAutoError::SettingsNotOpened)?;
                unsafe { invoke.Invoke() }.map_err(|_| TeamsAutoError::SettingsNotOpened)?;
                return Ok(());
            }
        }
        if Instant::now() >= deadline {
            return Err(TeamsAutoError::SettingsNotOpened);
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

fn find_more_button(
    automation: &IUIAutomation,
    cache: &IUIAutomationCacheRequest,
    window: &IUIAutomationElement,
    index: usize,
) -> Option<IUIAutomationElement> {
    scan_window(automation, cache, window)
        .ok()
        .and_then(|scan| scan.elements.get(index).cloned())
}

fn settings_tabs(
    automation: &IUIAutomation,
    cache: &IUIAutomationCacheRequest,
    window: &IUIAutomationElement,
    hwnd: HWND,
    scan: WindowScan,
) -> Result<(WindowScan, Vec<IUIAutomationElement>), TeamsAutoError> {
    if scan.settings_search_visible && scan.tabs.len() >= 3 {
        let tabs = tabs_from_scan(&scan);
        return Ok((scan, tabs));
    }
    if send_ctrl_comma(hwnd) {
        if let Ok(result) = wait_for_tabs(automation, cache, window, Duration::from_millis(3000)) {
            return Ok(result);
        }
    }
    open_settings_menu(automation, cache, window, Some(&scan))?;
    wait_for_tabs(automation, cache, window, Duration::from_millis(2500))
}

fn select_tab(tab: &IUIAutomationElement) -> bool {
    let Ok(pattern) = (unsafe {
        tab.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
    }) else {
        return false;
    };
    unsafe { pattern.Select().is_ok() }
}

fn wait_for_target(
    automation: &IUIAutomation,
    cache: &IUIAutomationCacheRequest,
    window: &IUIAutomationElement,
    timeout: Duration,
    allow_hyperlink: bool,
) -> Result<Option<IUIAutomationElement>, TeamsAutoError> {
    let deadline = Instant::now() + timeout;
    loop {
        let scan = scan_window(automation, cache, window)?;
        if let Some(target) = find_toggle_in_scan(&scan, allow_hyperlink) {
            return Ok(Some(target));
        }
        if Instant::now() >= deadline {
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn find_toggle(
    automation: &IUIAutomation,
    cache: &IUIAutomationCacheRequest,
    window: &IUIAutomationElement,
    hwnd: HWND,
) -> Result<IUIAutomationElement, TeamsAutoError> {
    let scan = scan_window(automation, cache, window)?;
    // Halaman saat ini: hanya cocokkan nama lokal. Heuristik hyperlink belum
    // boleh dipakai karena tab aktif belum tentu halaman Notifikasi.
    if scan.settings_search_visible {
        if let Some(target) = find_toggle_in_scan(&scan, false) {
            return Ok(target);
        }
    }
    let (_, tabs) = settings_tabs(automation, cache, window, hwnd, scan)?;

    for tab in &tabs {
        if is_notifications_tab_name(&element_name(tab)) && select_tab(tab) {
            if let Some(target) =
                wait_for_target(automation, cache, window, Duration::from_millis(1500), true)?
            {
                return Ok(target);
            }
        }
    }

    // Tab mungkin berbahasa yang tidak dikenal atau urutannya berubah. Pindai
    // semua tab hanya dengan nama toggle lokal; jangan pernah memakai
    // heuristik hyperlink di tab yang belum dipastikan halaman Notifikasi.
    for tab in &tabs {
        if select_tab(tab) {
            if let Some(target) =
                wait_for_target(automation, cache, window, Duration::from_millis(250), false)?
            {
                return Ok(target);
            }
        }
    }
    Err(TeamsAutoError::ToggleNotFound)
}

fn confirm_already_on(
    verify_cache: impl FnOnce() -> Result<(), TeamsAutoError>,
) -> Result<TeamsAutoOutcome, TeamsAutoError> {
    verify_cache()?;
    Ok(TeamsAutoOutcome::AlreadyOn)
}

fn wait_for_toggle_on(
    pattern: &IUIAutomationTogglePattern,
    timeout: Duration,
) -> Result<(), TeamsAutoError> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Ok(state) = unsafe { pattern.CurrentToggleState() } {
            if state == ToggleState_On {
                return Ok(());
            }
        }
        if Instant::now() >= deadline {
            return Err(TeamsAutoError::VerificationFailed);
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn toggle_is_on(element: &IUIAutomationElement) -> Result<bool, TeamsAutoError> {
    let pattern =
        unsafe { element.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) }
            .map_err(|_| TeamsAutoError::ToggleUnsupported)?;
    let state =
        unsafe { pattern.CurrentToggleState() }.map_err(|_| TeamsAutoError::ToggleFailed)?;
    Ok(state == ToggleState_On)
}

fn disabled_toggle_outcome(mute_all_on: bool) -> Result<TeamsAutoOutcome, TeamsAutoError> {
    if mute_all_on {
        Ok(TeamsAutoOutcome::AlreadyMuted)
    } else {
        Err(TeamsAutoError::ToggleDisabled)
    }
}

fn verify_local_cache(timeout: Duration) -> Result<(), TeamsAutoError> {
    let deadline = Instant::now() + timeout;
    loop {
        match crate::windows_dnd::teams_notification_state() {
            TeamsNotificationState::DndOff => {
                if Instant::now() >= deadline {
                    return Err(TeamsAutoError::VerificationFailed);
                }
                std::thread::sleep(Duration::from_millis(75));
            }
            TeamsNotificationState::DndOn
            | TeamsNotificationState::MutedAll
            | TeamsNotificationState::Unknown => return Ok(()),
        }
    }
}

/// Turn Teams' internal DND toggle on through its real Settings UI.
///
/// The caller must invoke this only after an explicit user action (the
/// tutorial button). The local cache is checked first: when it already says
/// `On` or Mute all is active, Teams is not opened at all.
pub fn auto_enable() -> Result<TeamsAutoOutcome, TeamsAutoError> {
    match crate::windows_dnd::teams_notification_state() {
        TeamsNotificationState::DndOn => return Ok(TeamsAutoOutcome::AlreadyOn),
        TeamsNotificationState::MutedAll => return Ok(TeamsAutoOutcome::AlreadyMuted),
        TeamsNotificationState::DndOff | TeamsNotificationState::Unknown => {}
    }
    // Never cold-start Teams from the automatic button.
    if !teams_running() {
        return Err(TeamsAutoError::TeamsNotRunning);
    }
    let _apartment = ComApartment::join();
    let automation: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
            .map_err(|_| TeamsAutoError::ComFailed)?;
    let cache = build_cache(&automation)?;
    let window = ensure_teams_window(&automation)?;
    let hwnd =
        unsafe { window.CurrentNativeWindowHandle() }.map_err(|_| TeamsAutoError::ComFailed)?;
    let _restore = activate_window(hwnd);

    let target = find_toggle(&automation, &cache, &window, hwnd)?;
    let enabled = unsafe { target.CurrentIsEnabled() }
        .map(|value| value.as_bool())
        .unwrap_or(false);
    if !enabled {
        let mute_all_on = find_mute_all_toggle(&automation, &cache, &window)
            .and_then(|element| toggle_is_on(&element).ok())
            .unwrap_or(false);
        let outcome = disabled_toggle_outcome(mute_all_on)?;
        verify_local_cache(Duration::from_secs(6))?;
        return Ok(outcome);
    }
    let pattern =
        unsafe { target.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) }
            .map_err(|_| TeamsAutoError::ToggleUnsupported)?;
    let state =
        unsafe { pattern.CurrentToggleState() }.map_err(|_| TeamsAutoError::ToggleFailed)?;
    if state == ToggleState_On {
        return confirm_already_on(|| verify_local_cache(Duration::from_secs(6)));
    }

    unsafe { pattern.Toggle() }.map_err(|_| TeamsAutoError::ToggleFailed)?;
    wait_for_toggle_on(&pattern, Duration::from_secs(5))?;
    verify_local_cache(Duration::from_secs(6))?;
    Ok(TeamsAutoOutcome::Enabled)
}

#[cfg(test)]
fn node(control_type: i32, name: &str) -> UiNode {
    UiNode {
        control_type,
        name: name.to_owned(),
        class_name: String::new(),
        automation_id: String::new(),
        offscreen: false,
        has_toggle: false,
    }
}

#[cfg(test)]
fn switch(name: &str) -> UiNode {
    UiNode {
        control_type: UIA_BUTTON_CONTROL_TYPE,
        name: name.to_owned(),
        class_name: "fui-Switch__input r12ojtgy".to_owned(),
        automation_id: String::new(),
        offscreen: false,
        has_toggle: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_notifications_tab_in_supported_languages() {
        for name in [
            "Notifications and activity",
            "Notifikasi dan aktivitas",
            "通知和活动",
            "通知與活動",
            "सूचनाएं और गतिविधि",
        ] {
            assert!(is_notifications_tab_name(name), "{name}");
        }
        assert!(!is_notifications_tab_name("General"));
        assert!(!is_notifications_tab_name("Appearance"));
    }

    #[test]
    fn recognizes_target_toggle_in_supported_languages() {
        for name in [
            "When Windows Do not disturb is on, don't show Teams notifications",
            "Saat Jangan ganggu Windows aktif, jangan tampilkan pemberitahuan Teams",
            "当 Windows 专注助手/请勿打扰开启时，不显示 Teams 通知",
            "जब Windows परेशान न करें चालू हो, तो Teams सूचनाएं न दिखाएं",
        ] {
            assert!(is_target_toggle_name(name), "{name}");
        }
        assert!(!is_target_toggle_name(
            "Mute all notifications (except for calls and meetings)"
        ));
        assert!(!is_target_toggle_name("Meeting start notifications"));
    }

    #[test]
    fn recognizes_settings_menu_in_supported_languages() {
        for name in ["Settings", "Pengaturan", "设置", "設定", "सेटिंग्स"] {
            assert!(is_settings_menu_name(name), "{name}");
        }
        assert!(!is_settings_menu_name("Zoom"));
    }

    #[test]
    fn finds_target_by_hyperlink_adjacency_even_when_rows_move() {
        let target_row = [
            node(
                UIA_TEXT_CONTROL_TYPE,
                "Baris pengaturan yang bahasanya tidak dikenal",
            ),
            node(UIA_HYPERLINK_CONTROL_TYPE, "Tautan apa pun"),
            switch("Nama switch yang tidak dikenal"),
            node(UIA_TEXT_CONTROL_TYPE, "On"),
        ];
        let mute_row = [
            node(UIA_TEXT_CONTROL_TYPE, "Baris lain"),
            switch("Switch lain"),
            node(UIA_TEXT_CONTROL_TYPE, "Off"),
        ];

        let mut nodes = Vec::new();
        nodes.extend(mute_row.clone());
        nodes.extend(target_row.clone());
        assert_eq!(target_toggle_index(&nodes, true), Some(mute_row.len() + 2));

        let mut moved = Vec::new();
        moved.extend(target_row.clone());
        moved.extend(mute_row);
        assert_eq!(target_toggle_index(&moved, true), Some(2));

        // Heuristik hyperlink tidak boleh dipakai saat tab belum dipastikan
        // sebagai halaman Notifikasi.
        assert_eq!(target_toggle_index(&target_row, false), None);
    }

    #[test]
    fn localized_name_wins_when_the_hyperlink_is_missing() {
        let nodes = [
            switch("Mute all notifications"),
            switch("When Windows Do not disturb is on, don't show Teams notifications"),
        ];
        assert_eq!(target_toggle_index(&nodes, false), Some(1));
    }

    #[test]
    fn rejects_ambiguous_layout_without_a_known_name() {
        let nodes = [
            node(UIA_HYPERLINK_CONTROL_TYPE, "Link A"),
            switch("Tidak dikenal A"),
            node(UIA_HYPERLINK_CONTROL_TYPE, "Link B"),
            switch("Tidak dikenal B"),
        ];
        assert_eq!(target_toggle_index(&nodes, true), None);
    }

    #[test]
    fn rejects_two_switches_after_one_hyperlink() {
        let nodes = [
            node(UIA_TEXT_CONTROL_TYPE, "Baris"),
            node(UIA_HYPERLINK_CONTROL_TYPE, "Link"),
            switch("Tidak dikenal A"),
            switch("Tidak dikenal B"),
        ];
        assert_eq!(target_toggle_index(&nodes, true), None);
    }

    #[test]
    fn rejects_duplicate_localized_names_even_when_hyperlink_matches_one() {
        let nodes = [
            node(UIA_HYPERLINK_CONTROL_TYPE, "Link"),
            switch("When Windows Do not disturb is on, don't show Teams notifications"),
            switch("Saat Jangan ganggu Windows aktif, jangan tampilkan pemberitahuan Teams"),
        ];
        assert_eq!(target_toggle_index(&nodes, true), None);
    }

    #[test]
    fn ignores_offscreen_switches() {
        let mut hidden =
            switch("When Windows Do not disturb is on, don't show Teams notifications");
        hidden.offscreen = true;
        assert_eq!(target_toggle_index(&[hidden], false), None);
    }

    #[test]
    fn already_on_outcome_requires_cache_verification_to_pass() {
        assert_eq!(
            confirm_already_on(|| Err(TeamsAutoError::VerificationFailed)),
            Err(TeamsAutoError::VerificationFailed)
        );
        assert_eq!(
            confirm_already_on(|| Ok(())),
            Ok(TeamsAutoOutcome::AlreadyOn)
        );
    }

    #[test]
    fn recognizes_mute_all_toggle_in_supported_languages() {
        for name in [
            "Mute all notifications (except for calls and meetings)",
            "Bisukan semua notifikasi (kecuali panggilan dan rapat)",
            "Senyapkan semua notifikasi (kecuali panggilan dan rapat)",
            "将所有通知静音（通话和会议除外）",
            "सभी सूचनाएं म्यूट करें (कॉल और मीटिंग के अलावा)",
        ] {
            assert!(is_mute_all_toggle_name(name), "{name}");
        }
        assert!(!is_mute_all_toggle_name(
            "When Windows Do not disturb is on, don't show Teams notifications"
        ));
    }

    #[test]
    fn finds_mute_all_switch_only_when_the_name_is_unique() {
        let nodes = [
            switch("When Windows Do not disturb is on, don't show Teams notifications"),
            switch("Mute all notifications (except for calls and meetings)"),
        ];
        assert_eq!(mute_all_toggle_index(&nodes), Some(1));
        assert_eq!(mute_all_toggle_index(&nodes[..1]), None);

        let mut hidden = switch("Mute all notifications (except for calls and meetings)");
        hidden.offscreen = true;
        assert_eq!(mute_all_toggle_index(&[hidden]), None);

        let duplicates = [
            switch("Mute all notifications (except for calls and meetings)"),
            switch("Bisukan semua notifikasi (kecuali panggilan dan rapat)"),
        ];
        assert_eq!(mute_all_toggle_index(&duplicates), None);
    }

    #[test]
    fn disabled_dnd_toggle_succeeds_only_when_mute_all_is_confirmed_on() {
        assert_eq!(
            disabled_toggle_outcome(true),
            Ok(TeamsAutoOutcome::AlreadyMuted)
        );
        assert_eq!(
            disabled_toggle_outcome(false),
            Err(TeamsAutoError::ToggleDisabled)
        );
    }
}
