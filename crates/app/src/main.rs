#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// The Run key is Windows-only; on the host the helpers are kept for tests.
#[cfg_attr(not(windows), allow(dead_code))]
mod startup;

// The network half is Windows-only; parsing and staging stay testable here.
#[cfg_attr(not(windows), allow(dead_code))]
mod update;

#[cfg(windows)]
mod windows_dnd;

#[cfg(windows)]
mod windows_app {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Receiver, TryRecvError};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use eframe::egui::{self, IconData, TextureHandle, ViewportBuilder};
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
    use pungkas_ui::settings_view::{self, SettingsAction};
    use pungkas_ui::{board_view, Lang};
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0,
    };
    use windows::Win32::System::Threading::{
        CreateEventW, SetEvent, WaitForSingleObject, INFINITE,
    };

    use crate::update::{self, Phase, UpdateEvent};
    use crate::windows_dnd::QuietHoursCom;

    const ICON_SIZE: u32 = 256;
    const ICON_RGBA: &[u8] = include_bytes!("../assets/icon-256.rgba");
    /// One-colour ribbon for the in-app header. It is tinted with the theme ink.
    const HEADER_ICON_SIZE: u32 = 128;
    const HEADER_ICON_RGBA: &[u8] = include_bytes!("../assets/icon-mono-128.rgba");
    const TRAY_SHOW: &str = "pungkas-show";
    const TRAY_QUIT: &str = "pungkas-quit";
    /// How often the running session confirms Windows still has DND on.
    const DND_RECHECK_MS: i64 = 4_000;
    /// Set by the single-instance watcher when another launch asks for the window.
    static SHOW_REQUESTED: AtomicBool = AtomicBool::new(false);
    /// The first instance exposes its egui context here so the watcher thread
    /// can wake the UI without waiting for a timer tick.
    static WAKE: Mutex<Option<egui::Context>> = Mutex::new(None);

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

        fn recovery(&self) -> Option<&DndRecovery> {
            match self {
                Self::Manual(_) => None,
                Self::Automatic(session) => session.controller().recovery(),
            }
        }

        /// Read the Windows setting back, not just the last API reply.
        fn is_active(&mut self) -> Result<bool, DndError> {
            match self {
                Self::Manual(session) => session.is_active(),
                Self::Automatic(session) => session.is_active(),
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
        dnd_checked_at_ms: i64,
        auto_unavailable: bool,
        theme_applied: Option<bool>,
        help_tab: Option<HelpTab>,
        history_open: bool,
        settings_open: bool,
        /// Set when the Run key could not be written or removed.
        startup_error: bool,
        /// Last known result of the GitHub release check.
        update: Phase,
        /// In-flight check or download. One thread at a time.
        update_rx: Option<Receiver<UpdateEvent>>,
        header_icon: Option<TextureHandle>,
        tray: Option<TrayIcon>,
        /// True while the window is hidden behind the tray icon.
        hidden: bool,
        /// Set when the tray asks to quit, so the native close is not cancelled.
        quitting: bool,
    }

    impl PungkasApp {
        fn new(cc: &eframe::CreationContext<'_>) -> Self {
            let store = Store::default_location();
            let settings = store.load_settings();
            let pending = store.load_recovery();
            let mut auto_unavailable = false;

            // Rewrite the Run value on every launch so a moved executable still
            // starts correctly. A disabled option removes the value that an
            // earlier run may have written.
            let startup_error = crate::startup::apply(settings.start_with_windows).is_err();

            // A download survives a close, so surface it again next launch.
            // Otherwise check quietly in the background the first time.
            let (update, update_rx) = match update::staged_version() {
                Some(version) => (Phase::Ready(version), None),
                None => (Phase::Checking, Some(update::start_check())),
            };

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

            // The header uses the one-colour ribbon so it can be tinted with the
            // theme ink. The native window icon keeps the full-colour tile.
            let header_icon = {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [HEADER_ICON_SIZE as usize, HEADER_ICON_SIZE as usize],
                    HEADER_ICON_RGBA,
                );
                Some(cc.egui_ctx.load_texture(
                    "pungkas-header-icon",
                    image,
                    egui::TextureOptions::LINEAR,
                ))
            };

            // Let a second launch wake this window immediately.
            if let Ok(mut wake) = WAKE.lock() {
                *wake = Some(cc.egui_ctx.clone());
            }

            Self {
                session,
                lang,
                settings,
                store,
                dnd,
                dnd_running: false,
                dnd_failed: false,
                dnd_checked_at_ms: 0,
                auto_unavailable,
                theme_applied: None,
                help_tab: None,
                history_open: false,
                settings_open: false,
                startup_error,
                update,
                update_rx,
                header_icon,
                tray: build_tray(),
                hidden: false,
                quitting: false,
            }
        }

        /// Advance the background update job without blocking the UI.
        fn poll_update(&mut self, ctx: &egui::Context) {
            let received = self.update_rx.as_ref().map(Receiver::try_recv);
            match received {
                Some(Ok(UpdateEvent::Checked(Ok(Some(release))))) => {
                    self.update = Phase::Available(release);
                    self.update_rx = None;
                }
                Some(Ok(UpdateEvent::Checked(Ok(None)))) => {
                    self.update = Phase::Current(update::current_version());
                    self.update_rx = None;
                }
                Some(Ok(UpdateEvent::Checked(Err(error)))) => {
                    self.update = Phase::Failed(error);
                    self.update_rx = None;
                }
                Some(Ok(UpdateEvent::Downloaded(Ok(version)))) => {
                    self.update = Phase::Ready(version);
                    self.update_rx = None;
                }
                Some(Ok(UpdateEvent::Downloaded(Err(error)))) => {
                    self.update = Phase::Failed(error);
                    self.update_rx = None;
                }
                Some(Err(TryRecvError::Empty)) => {
                    ctx.request_repaint_after(Duration::from_millis(200));
                }
                Some(Err(TryRecvError::Disconnected)) => {
                    self.update = Phase::Failed("update worker stopped".to_owned());
                    self.update_rx = None;
                }
                None => {}
            }
        }

        fn check_updates(&mut self) {
            if matches!(self.update, Phase::Checking | Phase::Downloading(_)) {
                return;
            }
            self.update = Phase::Checking;
            self.update_rx = Some(update::start_check());
        }

        fn download_update(&mut self) {
            if let Phase::Available(release) = self.update.clone() {
                self.update = Phase::Downloading(release.version);
                self.update_rx = Some(update::start_download(release));
            }
        }

        fn restart_for_update(&mut self, ctx: &egui::Context) {
            match update::launch_apply() {
                Ok(()) => {
                    // The helper waits for this process. Bypass the tray rule.
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(error) => self.update = Phase::Failed(error),
            }
        }

        fn update_view(&self) -> settings_view::UpdateView {
            let mut view = settings_view::UpdateView::default();
            match &self.update {
                Phase::Idle => {}
                Phase::Checking => view.checking = true,
                Phase::Current(version) => view.current = Some(version.to_string()),
                Phase::Available(release) => view.available = Some(release.version.to_string()),
                Phase::Downloading(version) => view.downloading = Some(version.to_string()),
                Phase::Ready(version) => view.ready = Some(version.to_string()),
                Phase::Failed(_) => view.failed = true,
            }
            view
        }

        /// Hide the window when the tray can bring it back, otherwise quit.
        fn hide_or_exit(&mut self, ctx: &egui::Context) {
            if self.settings.close_to_tray && self.tray.is_some() {
                self.hidden = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        /// Poll the tray channels. They are filled by tray-icon while the window
        /// is hidden too, and eframe keeps painting invisible windows.
        fn poll_tray(&mut self, ctx: &egui::Context) {
            let mut show = false;
            let mut quit = false;

            while let Ok(event) = MenuEvent::receiver().try_recv() {
                match event.id().as_ref() {
                    TRAY_SHOW => show = true,
                    TRAY_QUIT => quit = true,
                    _ => {}
                }
            }
            while let Ok(event) = TrayIconEvent::receiver().try_recv() {
                if matches!(
                    event,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                ) {
                    show = true;
                }
            }

            if show {
                self.hidden = false;
                restore_window(ctx);
            }
            if quit {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }

            if self.tray.is_some() {
                // Keep a slow tick so tray events are consumed while hidden.
                ctx.request_repaint_after(Duration::from_millis(250));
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

        fn sync_dnd(&mut self, focus_running: bool, now: i64) {
            if focus_running != self.dnd_running {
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
                self.dnd_checked_at_ms = now;
            }

            // The write already reads the profile back, but another app or the
            // user can turn DND off during a long session. Re-check now and
            // then so the banner tells the truth.
            if focus_running
                && self.settings.dnd_mode == DndMode::Automatic
                && now.saturating_sub(self.dnd_checked_at_ms) >= DND_RECHECK_MS
            {
                self.dnd_checked_at_ms = now;
                self.dnd_failed = !matches!(self.dnd.is_active(), Ok(true));
            }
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
        fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            // Alt + F4 and the taskbar close follow the same rule as the X chip:
            // hide while the tray can restore the window, otherwise exit. Check
            // this before the tray can unhide, so a stale close request from the
            // last visible frame does not hide a just-restored window again.
            let close_requested = ctx.input(|input| input.viewport().close_requested());
            if close_requested
                && !self.hidden
                && !self.quitting
                && self.settings.close_to_tray
                && self.tray.is_some()
            {
                self.hidden = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }

            // Time-based state also advances while the window is hidden, so a
            // finished timer restores automatic DND and queues its review.
            let now = SystemClock.now_unix_ms();
            let day = local_day(now);
            self.session.poll(now, &day);
            let focus_running = self.session.board.active_slot.is_some();
            self.sync_dnd(focus_running, now);

            self.poll_tray(ctx);
            self.poll_update(ctx);

            // Another launch signalled the show event instead of opening a
            // second window. Bring this one forward.
            if SHOW_REQUESTED.swap(false, Ordering::SeqCst) {
                self.hidden = false;
                restore_window(ctx);
            }
        }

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

            let focus_running = self.session.board.active_slot.is_some();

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
                self.header_icon.as_ref(),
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
                self.settings_open = false;
                self.help_tab = Some(HelpTab::Help);
            }
            if response.history_request {
                self.settings_open = false;
                self.history_open = true;
            }
            if response.settings_request {
                self.help_tab = None;
                self.history_open = false;
                self.settings_open = true;
            }
            if response.hide_request {
                self.hide_or_exit(ui.ctx());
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

            if self.settings_open {
                match settings_view::show(
                    ui,
                    self.lang,
                    self.settings.close_to_tray,
                    self.settings.start_with_windows,
                    self.startup_error,
                    &self.update_view(),
                ) {
                    SettingsAction::Close => self.settings_open = false,
                    SettingsAction::SetCloseToTray(value) => {
                        self.settings.close_to_tray = value;
                        let _ = self.store.save_settings(&self.settings);
                    }
                    SettingsAction::SetStartWithWindows(value) => {
                        // Only save the choice once Windows accepted it, so the
                        // checkbox cannot claim a startup entry that failed.
                        match crate::startup::apply(value) {
                            Ok(()) => {
                                self.settings.start_with_windows = value;
                                self.startup_error = false;
                                let _ = self.store.save_settings(&self.settings);
                            }
                            Err(_) => self.startup_error = true,
                        }
                    }
                    SettingsAction::UpdateCheck => self.check_updates(),
                    SettingsAction::UpdateDownload => self.download_update(),
                    SettingsAction::UpdateRestart => self.restart_for_update(ui.ctx()),
                    SettingsAction::None => {}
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

    /// Claim the per-session single-instance event.
    ///
    /// A later launch signals `Local\Pungkas.Show` and exits, so the first
    /// window comes forward instead of a second one opening. `Local\` scopes
    /// the event to the signed-in session, which matches one desktop.
    /// Returns false when another instance already owns the window.
    fn claim_single_instance() -> bool {
        let name: Vec<u16> = "Local\\Pungkas.Show"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let event = match unsafe { CreateEventW(None, false, false, PCWSTR(name.as_ptr())) } {
            Ok(handle) => handle,
            // Without the event, opening the app is better than blocking it.
            Err(_) => return true,
        };

        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = SetEvent(event);
                let _ = CloseHandle(event);
            }
            return false;
        }

        // `HANDLE` is a raw pointer, so pass only its value across threads.
        let raw = event.0 as usize;
        std::thread::spawn(move || {
            let event = HANDLE(raw as *mut core::ffi::c_void);
            loop {
                if unsafe { WaitForSingleObject(event, INFINITE) } != WAIT_OBJECT_0 {
                    break;
                }
                SHOW_REQUESTED.store(true, Ordering::SeqCst);
                if let Ok(wake) = WAKE.lock() {
                    if let Some(ctx) = wake.as_ref() {
                        ctx.request_repaint();
                    }
                }
            }
            unsafe {
                let _ = CloseHandle(event);
            }
        });

        true
    }

    pub fn run() -> eframe::Result<()> {
        if !claim_single_instance() {
            return Ok(());
        }

        let icon = IconData {
            rgba: ICON_RGBA.to_vec(),
            width: ICON_SIZE,
            height: ICON_SIZE,
        };

        let options = eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_title("Pungkas")
                .with_inner_size([420.0, 640.0])
                .with_min_inner_size([380.0, 520.0])
                .with_icon(Arc::new(icon))
                .with_resizable(false)
                .with_decorations(false),
            ..Default::default()
        };

        eframe::run_native(
            "Pungkas",
            options,
            Box::new(|cc| Ok(Box::new(PungkasApp::new(cc)))),
        )
    }

    /// Bring the hidden window back to the foreground.
    fn restore_window(ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    /// Build the system tray icon and its bilingual menu.
    ///
    /// Returns `None` when the platform refuses the icon; the X chip then exits
    /// instead of hiding, so the app can never become unreachable.
    fn build_tray() -> Option<TrayIcon> {
        let icon = tray_icon_data()?;

        let show = MenuItem::with_id(TRAY_SHOW, "Buka Pungkas / Open Pungkas", true, None);
        let quit = MenuItem::with_id(TRAY_QUIT, "Keluar / Quit", true, None);
        let menu = Menu::new();
        menu.append(&show).ok()?;
        menu.append(&quit).ok()?;

        TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            // Left click restores the window; right click opens the menu.
            .with_menu_on_left_click(false)
            .with_tooltip("Pungkas")
            .with_icon(icon)
            .build()
            .ok()
    }

    /// Downscale the 256 px window icon to a crisp 32 px tray icon.
    fn tray_icon_data() -> Option<tray_icon::Icon> {
        const SIDE: usize = 32;
        const SOURCE: usize = ICON_SIZE as usize;
        const SCALE: usize = SOURCE / SIDE;

        let mut rgba = Vec::with_capacity(SIDE * SIDE * 4);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let mut sums = [0u32; 4];
                for dy in 0..SCALE {
                    for dx in 0..SCALE {
                        let index = (((y * SCALE + dy) * SOURCE) + x * SCALE + dx) * 4;
                        for (channel, sum) in sums.iter_mut().enumerate() {
                            *sum += u32::from(ICON_RGBA[index + channel]);
                        }
                    }
                }
                let count = (SCALE * SCALE) as u32;
                for sum in sums {
                    rgba.push((sum / count) as u8);
                }
            }
        }

        tray_icon::Icon::from_rgba(rgba, SIDE as u32, SIDE as u32).ok()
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

    // Update helper: the current window has already asked to close. Wait for
    // it, swap the executable, and start the new build. It never owns the
    // single-instance event and never opens a window of its own.
    if args.first().map(String::as_str) == Some("--apply-update") {
        let parent = args
            .get(1)
            .and_then(|pid| pid.parse::<u32>().ok())
            .unwrap_or(0);
        update::apply_pending_update(parent);
        return Ok(());
    }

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
