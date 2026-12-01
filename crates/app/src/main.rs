#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod windows_dnd;

#[cfg(windows)]
mod windows_app {
    use std::sync::Arc;
    use std::time::Duration;

    use eframe::egui::{self, IconData, ViewportBuilder};
    use pungkas_app::session::Session;
    use pungkas_app::storage::Store;
    use pungkas_core::{
        AutomaticDnd, BackgroundStyle, Clock, DndBegin, DndError, DndMode, DndRecovery, DndSession,
        Language, ManualDnd, Settings, SystemClock, Theme,
    };
    use pungkas_ui::help_view::{self, HelpAction, HelpTab};
    use pungkas_ui::history_view;
    use pungkas_ui::session_view::{
        self, BreakAction, BreakView, DndAction, DndBanner, DndView, ReviewAction, SwitchAction,
    };
    use pungkas_ui::{board_view, Lang};

    use crate::windows_dnd::QuietHoursCom;

    const ICON_SIZE: u32 = 256;
    const ICON_RGBA: &[u8] = include_bytes!("../assets/icon-256.rgba");

    /// Either the manual reminder or the quiet-hours COM controller.
    enum DndBackend {
        Manual(DndSession<ManualDnd>),
        Automatic(DndSession<AutomaticDnd<QuietHoursCom>>),
    }

    impl DndBackend {
        fn begin(&mut self) -> Result<DndBegin, DndError> {
            match self {
                Self::Manual(session) => session.begin_focus(),
                Self::Automatic(session) => session.begin_focus(),
            }
        }

        fn end(&mut self) -> Result<(), DndError> {
            match self {
                Self::Manual(session) => session.end_focus(),
                Self::Automatic(session) => session.end_focus(),
            }
        }

        fn needs_manual_reminder(&self) -> bool {
            match self {
                Self::Manual(session) => session.needs_manual_reminder(),
                Self::Automatic(session) => session.needs_manual_reminder(),
            }
        }

        fn recovery(&self) -> Option<&DndRecovery> {
            match self {
                Self::Manual(_) => None,
                Self::Automatic(session) => session.controller().recovery(),
            }
        }
    }

    pub struct PungkasApp {
        session: Session,
        lang: Lang,
        settings: Settings,
        store: Store,
        dnd: DndBackend,
        dnd_running: bool,
        dnd_failed: bool,
        auto_unavailable: bool,
        theme_applied: Option<bool>,
        help_tab: Option<HelpTab>,
        history_open: bool,
    }

    impl PungkasApp {
        fn new() -> Self {
            let store = Store::default_location();
            let settings = store.load_settings();
            let pending = store.load_recovery();
            let mut auto_unavailable = false;

            // Finish a change left behind by a run that did not exit cleanly,
            // even if automatic mode has been switched off since.
            let mut automatic = match QuietHoursCom::connect() {
                Ok(com) => Some(AutomaticDnd::with_recovery(com, pending)),
                Err(_) => {
                    auto_unavailable = true;
                    None
                }
            };
            if let Some(dnd) = automatic.as_mut() {
                if dnd.recovery().is_some() {
                    match dnd.recover() {
                        Ok(()) => {
                            let _ = store.clear_recovery();
                        }
                        Err(_) => auto_unavailable = true,
                    }
                }
            }

            let dnd = match (settings.dnd_mode, automatic) {
                (DndMode::Automatic, Some(controller)) => {
                    DndBackend::Automatic(DndSession::new(controller))
                }
                (DndMode::Automatic, None) => {
                    auto_unavailable = true;
                    DndBackend::Manual(DndSession::new(ManualDnd))
                }
                (DndMode::Manual, _) => DndBackend::Manual(DndSession::new(ManualDnd)),
            };

            let lang = match settings.language {
                Language::En => Lang::En,
                Language::Id => Lang::Id,
            };

            let mut session = Session::default();
            session.load_history(store.load_history());

            Self {
                session,
                lang,
                settings,
                store,
                dnd,
                dnd_running: false,
                dnd_failed: false,
                auto_unavailable,
                theme_applied: None,
                help_tab: None,
                history_open: false,
            }
        }

        fn build_backend(&self) -> DndBackend {
            match self.settings.dnd_mode {
                DndMode::Automatic => match QuietHoursCom::connect() {
                    Ok(com) => DndBackend::Automatic(DndSession::new(AutomaticDnd::new(com))),
                    Err(_) => DndBackend::Manual(DndSession::new(ManualDnd)),
                },
                DndMode::Manual => DndBackend::Manual(DndSession::new(ManualDnd)),
            }
        }

        fn set_dnd_mode(&mut self, mode: DndMode) {
            // Restore anything the old controller changed before swapping.
            let restored = self.dnd.end().is_ok();
            if restored {
                let _ = self.store.clear_recovery();
            }

            self.settings.dnd_mode = mode;
            let _ = self.store.save_settings(&self.settings);

            self.dnd = self.build_backend();
            self.dnd_running = false;
            self.dnd_failed = false;
            self.auto_unavailable =
                mode == DndMode::Automatic && matches!(self.dnd, DndBackend::Manual(_));
        }

        fn sync_dnd(&mut self, focus_running: bool) {
            if focus_running == self.dnd_running {
                return;
            }

            if focus_running {
                match self.dnd.begin() {
                    Ok(_) => {
                        self.dnd_failed = false;
                        if let Some(recovery) = self.dnd.recovery() {
                            let _ = self.store.save_recovery(recovery);
                        }
                    }
                    Err(_) => self.dnd_failed = true,
                }
            } else {
                match self.dnd.end() {
                    Ok(()) => {
                        let _ = self.store.clear_recovery();
                        self.dnd_failed = false;
                    }
                    Err(_) => self.dnd_failed = true,
                }
            }

            self.dnd_running = focus_running;
        }

        fn dnd_view(&self, focus_running: bool) -> Option<DndView> {
            if !focus_running {
                return None;
            }
            Some(DndView {
                automatic: self.settings.dnd_mode == DndMode::Automatic,
                banner: if self.dnd_failed || self.auto_unavailable {
                    DndBanner::Failed
                } else if self.settings.dnd_mode == DndMode::Automatic {
                    DndBanner::Active
                } else {
                    DndBanner::Reminder
                },
            })
        }
    }

    impl eframe::App for PungkasApp {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            let system_dark = ui
                .ctx()
                .system_theme()
                .map(|theme| theme == egui::Theme::Dark)
                .unwrap_or(false);
            let dark = match self.settings.theme {
                Theme::Light => false,
                Theme::Dark => true,
                Theme::System => system_dark,
            };
            if self.theme_applied != Some(dark) {
                ui.ctx().set_theme(if dark {
                    egui::ThemePreference::Dark
                } else {
                    egui::ThemePreference::Light
                });
                ui.visuals_mut().dark_mode = dark;
                self.theme_applied = Some(dark);
            }

            let now = SystemClock.now_unix_ms();
            let day = local_day(now);
            self.session.poll(now, &day);

            let focus_running = self.session.board.active_slot.is_some();
            self.sync_dnd(focus_running);
            let _ = self.dnd.needs_manual_reminder();

            let break_view = self
                .session
                .break_status(now)
                .map(|(remaining_secs, finished)| BreakView {
                    remaining_secs,
                    finished,
                });
            let dnd_view = self.dnd_view(focus_running);

            let lang_before = self.lang;
            let response = board_view::show(
                ui,
                &mut self.session.board,
                &mut self.lang,
                now,
                self.settings.background,
                dnd_view,
                break_view,
            );

            if self.lang != lang_before {
                self.settings.language = match self.lang {
                    Lang::Id => Language::Id,
                    Lang::En => Language::En,
                };
                let _ = self.store.save_settings(&self.settings);
            }

            if response.theme_toggle {
                self.settings.theme = if dark { Theme::Light } else { Theme::Dark };
                let _ = self.store.save_settings(&self.settings);
            }
            if response.background_toggle {
                self.settings.background = match self.settings.background {
                    BackgroundStyle::Desk => BackgroundStyle::Arc,
                    BackgroundStyle::Arc => BackgroundStyle::Desk,
                };
                let _ = self.store.save_settings(&self.settings);
            }
            if response.help_request {
                self.help_tab = Some(HelpTab::Help);
            }
            if response.history_request {
                self.history_open = true;
            }

            if let Some(done) = response.completed {
                self.session.record_completion(done.slot, done.task, now);
            }

            if let Some(index) = response.review_request {
                self.session.open_review(index, &day);
            }

            if let Some(index) = response.switch_request {
                self.session.request_switch(index);
            }

            match response.dnd_action {
                DndAction::OpenSettings => open_dnd_settings(),
                DndAction::ToggleAutomatic => {
                    let next = match self.settings.dnd_mode {
                        DndMode::Manual => DndMode::Automatic,
                        DndMode::Automatic => DndMode::Manual,
                    };
                    self.set_dnd_mode(next);
                }
                DndAction::None => {}
            }

            match response.break_action {
                BreakAction::Skip | BreakAction::Dismiss => self.session.clear_break(),
                BreakAction::Resume => self.session.resume_after_break(now),
                BreakAction::None => {}
            }

            let action = self
                .session
                .review
                .as_ref()
                .map(|dialog| session_view::review_dialog(ui, self.lang, dialog))
                .unwrap_or_default();
            match action {
                ReviewAction::Confirm => self.session.confirm(now),
                ReviewAction::NotYet => self.session.not_yet(),
                ReviewAction::Break(minutes) => self.session.start_break(minutes, now),
                ReviewAction::Later => self.session.dismiss_review(),
                ReviewAction::None => {}
            }

            let switch_view = self.session.pending_switch().map(|target| {
                let from = self
                    .session
                    .board
                    .active_slot
                    .and_then(|index| self.session.board.slots.get(index))
                    .map(|slot| slot.title.clone())
                    .unwrap_or_default();
                let to = self
                    .session
                    .board
                    .slots
                    .get(target)
                    .map(|slot| slot.title.clone())
                    .unwrap_or_default();
                (from, to)
            });
            if let Some((from, to)) = switch_view {
                match session_view::switch_dialog(ui, self.lang, &from, &to) {
                    SwitchAction::Confirm => self.session.confirm_switch(now),
                    SwitchAction::Cancel => self.session.cancel_switch(),
                    SwitchAction::None => {}
                }
            }

            if self.history_open
                && history_view::show(ui, self.lang, &self.session.history)
                    == history_view::HistoryAction::Close
            {
                self.history_open = false;
            }

            if let Some(mut tab) = self.help_tab {
                match help_view::show(ui, self.lang, &mut tab) {
                    HelpAction::Close => self.help_tab = None,
                    HelpAction::None => self.help_tab = Some(tab),
                }
            }

            // The undo chip sits above the board but below any modal.
            self.session.expire_undo(now);
            let pending_undo = self
                .session
                .undo_pending(now)
                .map(|(title, seconds)| (title.to_owned(), seconds));
            if let Some((title, seconds)) = pending_undo {
                if history_view::undo_toast(ui, self.lang, &title, seconds) {
                    self.session.undo(now);
                }
            }

            if self.session.take_history_dirty() {
                let _ = self.store.save_history(&self.session.history);
            }

            // Starting a focus timer is a clear signal to stop the break.
            self.session.cancel_break_when_working();

            if self.session.needs_repaint() {
                ui.ctx().request_repaint_after(Duration::from_secs(1));
            }
        }
    }

    impl Drop for PungkasApp {
        fn drop(&mut self) {
            if self.dnd.end().is_ok() {
                let _ = self.store.clear_recovery();
            }
        }
    }

    /// Local calendar day, used to reset the long-break streak at midnight.
    fn local_day(now_unix_ms: i64) -> String {
        use chrono::{Local, TimeZone};
        Local
            .timestamp_millis_opt(now_unix_ms)
            .single()
            .map(|time| time.format("%Y-%m-%d").to_string())
            .unwrap_or_default()
    }

    /// Open the DND/Focus Assist page in Windows Settings.
    fn open_dnd_settings() {
        use std::os::windows::process::CommandExt;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("explorer.exe")
            .arg("ms-settings:quiethours")
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    pub fn run() -> eframe::Result<()> {
        let icon = IconData {
            rgba: ICON_RGBA.to_vec(),
            width: ICON_SIZE,
            height: ICON_SIZE,
        };

        let options = eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_title("Pungkas")
                .with_inner_size([420.0, 640.0])
                .with_min_inner_size([360.0, 560.0])
                .with_icon(Arc::new(icon))
                .with_decorations(false),
            ..Default::default()
        };

        eframe::run_native(
            "Pungkas",
            options,
            Box::new(|_cc| Ok(Box::new(PungkasApp::new()))),
        )
    }
}

/// Reconnect stdout and stderr to a console for the headless DND flags.
///
/// A release build uses the Windows GUI subsystem, so the process starts with
/// no console. When launched from a terminal, attach to the parent console;
/// otherwise create one. The standard handles are rebound to `CONOUT$` because
/// Rust reads them lazily on the first `println!`.
#[cfg(windows)]
fn attach_console() {
    use std::os::windows::io::AsRawHandle;

    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const STD_ERROR_HANDLE: u32 = -12i32 as u32;

    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn AllocConsole() -> i32;
        fn SetStdHandle(which: u32, handle: *mut core::ffi::c_void) -> i32;
    }

    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            AllocConsole();
        }
    }

    if let Ok(file) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
        let handle = file.as_raw_handle();
        unsafe {
            SetStdHandle(STD_OUTPUT_HANDLE, handle);
            SetStdHandle(STD_ERROR_HANDLE, handle);
        }
        // Keep the handle open for the rest of the process.
        std::mem::forget(file);
    }
}

/// Headless DND checks for the Windows trial. They let an agent verify the COM
/// path without clicking through the UI.
///
/// `--dnd-check` reads the profile. `--dnd-cycle` turns DND on, reads back,
/// restores, and writes `%APPDATA%\Pungkas\dnd-check.json`.
#[cfg(windows)]
fn dnd_selftest(cycle: bool) -> i32 {
    use pungkas_core::{AutomaticDnd, DndController, QuietHoursApi};

    attach_console();

    let mut controller = match windows_dnd::QuietHoursCom::connect() {
        Ok(controller) => AutomaticDnd::new(controller),
        Err(_) => return 2,
    };

    let before = match controller.api_mut().current_profile() {
        Ok(profile) => profile,
        Err(_) => return 2,
    };

    if !cycle {
        println!("{before}");
        return 0;
    }

    let enabled = controller.enable().is_ok();
    let during = controller
        .api_mut()
        .current_profile()
        .unwrap_or_else(|_| "unreadable".to_owned());
    let restored = controller.restore().is_ok();
    let after = controller
        .api_mut()
        .current_profile()
        .unwrap_or_else(|_| "unreadable".to_owned());

    let ok = enabled && restored && after == before;
    let report = serde_json::json!({
        "before": before,
        "during": during,
        "after": after,
        "enabled": enabled,
        "restored": restored,
        "ok": ok,
    });
    println!("{report}");

    if let Some(base) = std::env::var_os("APPDATA") {
        let dir = std::path::PathBuf::from(base).join("Pungkas");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("dnd-check.json"), report.to_string());
    }

    if ok {
        0
    } else {
        1
    }
}

#[cfg(windows)]
fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--dnd-check") {
        std::process::exit(dnd_selftest(false));
    }
    if args.iter().any(|arg| arg == "--dnd-cycle") {
        std::process::exit(dnd_selftest(true));
    }

    windows_app::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Pungkas hanya berjalan di Windows.");
}
