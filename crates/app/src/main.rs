#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![deny(unsafe_op_in_unsafe_fn)]

// The Run key is Windows-only; on the host the helpers are kept for tests.
#[cfg_attr(not(windows), allow(dead_code))]
mod startup;

// The network half is Windows-only; parsing and staging stay testable here.
#[cfg_attr(not(windows), allow(dead_code))]
mod update;

#[cfg(windows)]
mod windows_dnd;

#[cfg(windows)]
mod windows_teams;

#[cfg(windows)]
mod windows_app {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{channel, Receiver, TryRecvError};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use eframe::egui::{self, IconData, TextureHandle, ViewportBuilder};
    use pungkas_app::focus_worker::{FocusOperations, FocusStatus, FocusWorker};
    use pungkas_app::session::Session;
    use pungkas_app::storage::Store;
    use pungkas_app::teams::{self, TeamsNotificationState};
    use pungkas_core::{
        AppNotifications, AutomaticDnd, BackgroundStyle, Clock, DndBegin, DndError, DndMode,
        DndRecovery, DndSession, FocusToggles, Language, ManualDnd, Settings, SystemClock, Theme,
    };
    use pungkas_ui::help_view::{self, HelpAction, HelpTab};
    use pungkas_ui::history_view::{self, HistoryAction, HistoryState};
    use pungkas_ui::session_view::{
        self, BreakAction, BreakView, DndAction, DndBanner, DndView, FinishAction, ReviewAction,
        SwitchAction,
    };
    use pungkas_ui::settings_view::{self, SettingsAction, UpdateDialogAction, UpdateDialogView};
    use pungkas_ui::teams_tutorial_view::{self, TeamsTutorialAction, TeamsWarningAction};
    use pungkas_ui::{board_view, Lang};
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, SetLastError, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, HANDLE,
        WAIT_OBJECT_0,
    };
    use windows::Win32::System::Threading::{
        CreateEventW, SetEvent, WaitForSingleObject, INFINITE,
    };

    use crate::update::{self, Phase, UpdateEvent};
    use crate::windows_dnd::{
        installed_popular_aumids, teams_notification_state, AppNotificationCom, QuietHoursCom,
        RegistryFocusToggles,
    };
    use crate::windows_teams::{self, TeamsAutoError, TeamsAutoOutcome};

    const ICON_SIZE: u32 = 256;
    const ICON_RGBA: &[u8] = include_bytes!("../assets/icon-256.rgba");
    /// One-colour ribbon for the in-app header. It is tinted with the theme ink.
    const HEADER_ICON_SIZE: u32 = 128;
    const HEADER_ICON_RGBA: &[u8] = include_bytes!("../assets/icon-mono-128.rgba");
    const TRAY_SHOW: &str = "pungkas-show";
    const TRAY_QUIT: &str = "pungkas-quit";
    /// How often the running session confirms Windows still has DND on. The
    /// undocumented COM call can block, so keep this well away from frame rate.
    const DND_RECHECK_MS: i64 = 30_000;
    /// Automatic release checks run at launch and then once a day.
    const UPDATE_INTERVAL_MS: i64 = 24 * 60 * 60 * 1_000;
    /// Set by the single-instance watcher when another launch asks for the window.
    static SHOW_REQUESTED: AtomicBool = AtomicBool::new(false);
    /// Set by the tray event handler. Reading these on the next frame avoids a
    /// 250 ms polling timer while the window is hidden.
    static TRAY_SHOW_REQUESTED: AtomicBool = AtomicBool::new(false);
    static TRAY_QUIT_REQUESTED: AtomicBool = AtomicBool::new(false);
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

    /// Windows focus objects, owned and used only by the focus worker thread.
    struct WindowsFocusOps {
        store: Store,
        mode: DndMode,
        dnd: DndBackend,
        focus_toggles: FocusToggles<RegistryFocusToggles>,
        app_notifications: AppNotifications<AppNotificationCom>,
        status: FocusStatus,
    }

    impl WindowsFocusOps {
        fn new(store: Store, mode: DndMode) -> (Self, FocusStatus) {
            let mut status = FocusStatus::default();
            let pending = store.load_recovery();

            // Finish a change left behind by a run that did not exit cleanly,
            // even if automatic mode has been switched off since.
            let mut automatic = match QuietHoursCom::connect() {
                Ok(com) => Some(AutomaticDnd::with_recovery(com, pending)),
                Err(_) => {
                    status.auto_unavailable = true;
                    None
                }
            };
            if let Some(dnd) = automatic.as_mut() {
                if dnd.recovery().is_some() {
                    match dnd.recover() {
                        Ok(()) => {
                            let _ = store.clear_recovery();
                        }
                        Err(_) => status.auto_unavailable = true,
                    }
                }
            }

            let dnd = match (mode, automatic) {
                (DndMode::Automatic, Some(controller)) => {
                    DndBackend::Automatic(DndSession::new(controller))
                }
                (DndMode::Automatic, None) => {
                    status.auto_unavailable = true;
                    DndBackend::Manual(DndSession::new(ManualDnd))
                }
                (DndMode::Manual, _) => DndBackend::Manual(DndSession::new(ManualDnd)),
            };

            // Restore notifications/badges/flashing and per-app switches left
            // changed by an earlier run before the first timer starts.
            let pending_focus = store.load_focus_recovery();
            let mut focus_toggles = FocusToggles::with_recovery(
                RegistryFocusToggles,
                pending_focus.clone().unwrap_or_default(),
            );
            if pending_focus.is_some() {
                match focus_toggles.recover() {
                    Ok(()) => {
                        let _ = store.clear_focus_recovery();
                    }
                    Err(_) => {
                        status.focus_toggle_failed = true;
                        let _ = store.save_focus_recovery(focus_toggles.recovery());
                    }
                }
            }

            let pending_apps = store.load_apps_recovery();
            let popular_apps = installed_popular_aumids();
            let mut app_notifications = AppNotifications::with_recovery(
                AppNotificationCom::connect(),
                popular_apps,
                pending_apps.clone().unwrap_or_default(),
            );
            if pending_apps.is_some() {
                match app_notifications.recover() {
                    Ok(()) => {
                        let _ = store.clear_apps_recovery();
                    }
                    Err(_) => {
                        status.apps_failed = true;
                        let _ = store.save_apps_recovery(app_notifications.recovery());
                    }
                }
            }

            (
                Self {
                    store,
                    mode,
                    dnd,
                    focus_toggles,
                    app_notifications,
                    status,
                },
                status,
            )
        }

        fn persist_focus_recovery(&self) {
            if self.focus_toggles.recovery().is_empty() {
                let _ = self.store.clear_focus_recovery();
            } else {
                let _ = self
                    .store
                    .save_focus_recovery(self.focus_toggles.recovery());
            }
        }

        fn persist_apps_recovery(&self) {
            if self.app_notifications.recovery().is_empty() {
                let _ = self.store.clear_apps_recovery();
            } else {
                let _ = self
                    .store
                    .save_apps_recovery(self.app_notifications.recovery());
            }
        }

        fn rebuild_for_mode(&mut self, mode: DndMode) {
            self.mode = mode;
            self.dnd = match mode {
                DndMode::Automatic => match QuietHoursCom::connect() {
                    Ok(com) => DndBackend::Automatic(DndSession::new(AutomaticDnd::new(com))),
                    Err(_) => DndBackend::Manual(DndSession::new(ManualDnd)),
                },
                DndMode::Manual => DndBackend::Manual(DndSession::new(ManualDnd)),
            };
        }

        /// Restore every change a focus session made, in the order Windows
        /// needs.
        fn restore_changes(&mut self) {
            let (dnd, toggles, apps) = restore_focus_changes(
                || self.dnd.end(),
                || self.focus_toggles.end(),
                || self.app_notifications.end(),
            );

            self.status.focus_toggle_failed = toggles.is_err();
            if toggles.is_ok() {
                let _ = self.store.clear_focus_recovery();
            } else {
                let _ = self
                    .store
                    .save_focus_recovery(self.focus_toggles.recovery());
            }

            self.status.apps_failed = apps.is_err();
            self.persist_apps_recovery();

            if dnd.is_ok() {
                let _ = self.store.clear_recovery();
                self.status.dnd_failed = false;
            } else {
                self.status.dnd_failed = true;
            }
        }
    }

    impl FocusOperations for WindowsFocusOps {
        fn status(&self) -> FocusStatus {
            self.status
        }

        fn begin(&mut self) -> FocusStatus {
            // Refresh the notification service and Teams first. Those steps
            // can invalidate the quiet-hours COM proxy, so DND is applied last
            // on a fresh proxy.
            if self.mode == DndMode::Automatic {
                let toggles = self.focus_toggles.begin();
                self.status.focus_toggle_failed = toggles.is_err();
                self.persist_focus_recovery();

                let teams = self.app_notifications.begin();
                self.status.apps_failed = teams.is_err();
                self.persist_apps_recovery();
            } else {
                self.status.focus_toggle_failed = false;
                self.status.apps_failed = false;
            }

            match self.dnd.begin() {
                Ok(_) => {
                    self.status.dnd_failed = false;
                    if let Some(recovery) = self.dnd.recovery() {
                        let _ = self.store.save_recovery(recovery);
                    }
                }
                Err(_) => {
                    self.status.dnd_failed = true;
                    // The write may have landed even though the read-back
                    // failed. Persist the recovery record so a crash or exit
                    // can still restore the profile.
                    if let Some(recovery) = self.dnd.recovery() {
                        let _ = self.store.save_recovery(recovery);
                    }
                }
            }
            self.status
        }

        fn end(&mut self) -> FocusStatus {
            self.restore_changes();
            self.status
        }

        fn switch_mode(&mut self, mode: DndMode) -> FocusStatus {
            // Restore DND before refreshing the notification service: a
            // service restart while DND is still on leaves the taskbar zZ bell
            // stuck even after DND is turned back off.
            self.restore_changes();
            self.rebuild_for_mode(mode);
            self.status = FocusStatus {
                auto_unavailable: mode == DndMode::Automatic
                    && matches!(self.dnd, DndBackend::Manual(_)),
                ..FocusStatus::default()
            };
            self.status
        }

        fn recheck(&mut self) -> FocusStatus {
            if self.mode == DndMode::Automatic {
                self.status.dnd_failed = !matches!(self.dnd.is_active(), Ok(true));
            }
            self.status
        }

        fn shutdown(&mut self) -> FocusStatus {
            self.restore_changes();
            self.status
        }
    }

    /// Undo the focus-session changes in a fixed order.
    ///
    /// DND must be restored before the notification toggles: restoring
    /// `ToastEnabled` restarts `WpnUserService`, and if that happens while DND
    /// is still on Windows leaves the taskbar zZ bell stuck after DND is turned
    /// back off. The helper keeps the order testable without COM.
    fn restore_focus_changes<D, T, A, E>(
        end_dnd: D,
        end_toggles: T,
        end_apps: A,
    ) -> (Result<(), E>, Result<(), E>, Result<(), E>)
    where
        D: FnOnce() -> Result<(), E>,
        T: FnOnce() -> Result<(), E>,
        A: FnOnce() -> Result<(), E>,
    {
        let dnd = end_dnd();
        let toggles = end_toggles();
        let apps = end_apps();
        (dnd, toggles, apps)
    }

    /// Warning shown after the Teams guide closes while a timer is running and
    /// Teams' own DND toggle is not confirmed on.
    #[derive(Debug, Clone, Copy)]
    struct TeamsStartWarning {
        slot: usize,
        started_at_ms: i64,
    }

    fn teams_warning_slot(active_slot: Option<usize>, teams_confirmed: bool) -> Option<usize> {
        if teams_confirmed {
            None
        } else {
            active_slot
        }
    }

    /// Result of the one-time Teams check when a timer starts.
    #[derive(Debug, Clone, Copy)]
    struct TeamsCheck {
        generation: u64,
        running: bool,
        state: TeamsNotificationState,
    }

    pub struct PungkasApp {
        session: Session,
        lang: Lang,
        settings: Settings,
        store: Store,
        /// DND, notification toggles, and per-app switches live on this worker.
        focus_worker: FocusWorker,
        focus_status: FocusStatus,
        focus_generation: u64,
        focus_requested_running: bool,
        focus_requested_mode: DndMode,
        /// The first sync may resume a timer saved by the previous launch. It
        /// must apply DND, but Teams detection is only for timers started now.
        first_focus_sync: bool,
        dnd_checked_at_ms: i64,
        theme_applied: Option<bool>,
        help_tab: Option<HelpTab>,
        history_open: bool,
        history_state: HistoryState,
        settings_open: bool,
        /// First press of "Delete history" armed the second press.
        settings_clear_armed: bool,
        settings_data_message: Option<String>,
        settings_data_error: bool,
        /// Board contents as last written, so the app can save only on change.
        board_saved: pungkas_core::Board,
        /// Do not hammer a failing disk every frame. Retry after these instants.
        next_board_save_retry_ms: i64,
        next_history_save_retry_ms: i64,
        /// The release popup is only opened by a manual check or by opening
        /// Settings while an update is waiting.
        update_dialog_open: bool,
        /// True while the in-flight check was started by the user.
        update_manual: bool,
        /// Epoch ms of the next automatic check. Zero disables the schedule.
        next_update_check_ms: i64,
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
        /// In-flight check whether Teams is running when a timer starts.
        teams_check_rx: Option<Receiver<TeamsCheck>>,
        /// Open Teams tutorial step, after a timer-start check asked for it.
        teams_tutorial_step: Option<usize>,
        /// When the guide opened right after a timer started, so postponing
        /// does not count time spent reading.
        teams_guide_started_at: Option<i64>,
        /// Warning popup shown after closing the guide while a timer runs.
        teams_start_warning: Option<TeamsStartWarning>,
        /// In-flight explicit "Enable automatically" Teams worker.
        teams_auto_rx: Option<Receiver<Result<TeamsAutoOutcome, TeamsAutoError>>>,
        /// Last automatic Teams enabling error, shown inside the guide.
        teams_auto_error: Option<TeamsAutoError>,
        /// Set when the tray asks to quit, so the native close is not cancelled.
        quitting: bool,
    }

    impl PungkasApp {
        fn new(cc: &eframe::CreationContext<'_>) -> Self {
            // Labels must never start a text selection: dragging the window or
            // a task row should move the window or the row, not paint a cursor.
            // Text edits keep their own selection behaviour. This is global so
            // modal overlays and the tray menu follow the same rule.
            cc.egui_ctx.all_styles_mut(|style| {
                style.interaction.selectable_labels = false;
                // Standard buttons in the overlays get an outline in both
                // themes, so an action never looks like plain text.
                let dark = style.visuals.dark_mode;
                pungkas_ui::theme::style_widgets(style, dark);
            });

            let store = Store::default_location();
            let settings = store.load_settings();

            // Rewrite the Run value on every launch so a moved executable still
            // starts correctly. A disabled option removes the value that an
            // earlier run may have written.
            let startup_error = crate::startup::apply(settings.start_with_windows).is_err();

            let now = SystemClock.now_unix_ms();

            // A download survives a close, so surface it again next launch.
            // A helper that could not swap the executable leaves a reason that
            // must be shown once instead of reopening the old build silently.
            // Otherwise check quietly in the background, but only when the
            // user has left automatic checks on.
            let (update, update_rx) = if let Some(error) = update::take_apply_error() {
                // A failed swap wins over a leftover staging record. The user
                // needs the reason before another restart button is offered.
                (Phase::ApplyFailed(error), None)
            } else if let Some(version) = update::staged_version() {
                (Phase::Ready(version), None)
            } else if settings.auto_check_updates {
                (Phase::Checking, Some(update::start_check()))
            } else {
                (Phase::Idle, None)
            };
            let next_update_check_ms = if settings.auto_check_updates {
                now + UPDATE_INTERVAL_MS
            } else {
                0
            };

            // DND and the notification switches can restart a Windows service.
            // They live on one worker thread; the UI only sends transitions.
            let initial_mode = settings.dnd_mode;
            let worker_store = store.clone();
            let wake_context = cc.egui_ctx.clone();
            let (focus_worker, focus_status) = FocusWorker::spawn(
                initial_mode,
                move || WindowsFocusOps::new(worker_store, initial_mode),
                move || wake_context.request_repaint(),
            );

            let lang = match settings.language {
                Language::En => Lang::En,
                Language::Id => Lang::Id,
            };

            // Restore the board, repairing anything a crash or an old build
            // left behind. A running timer keeps counting by wall clock.
            let mut board = store.load_board();
            board.normalize(now);
            let board_saved = board.clone();

            let mut session = Session::default();
            session.board = board;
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
                focus_worker,
                focus_status,
                focus_generation: 0,
                focus_requested_running: false,
                focus_requested_mode: initial_mode,
                first_focus_sync: true,
                dnd_checked_at_ms: 0,
                theme_applied: None,
                help_tab: None,
                history_open: false,
                history_state: HistoryState::default(),
                settings_open: false,
                settings_clear_armed: false,
                settings_data_message: None,
                settings_data_error: false,
                board_saved,
                next_board_save_retry_ms: 0,
                next_history_save_retry_ms: 0,
                update_dialog_open: false,
                update_manual: false,
                next_update_check_ms,
                startup_error,
                update,
                update_rx,
                header_icon,
                tray: build_tray(),
                hidden: false,
                teams_check_rx: None,
                teams_tutorial_step: None,
                teams_guide_started_at: None,
                teams_start_warning: None,
                teams_auto_rx: None,
                teams_auto_error: None,
                quitting: false,
            }
        }

        /// Start the explicit Teams DND automation, at most one at a time.
        fn start_teams_auto(&mut self) {
            if self.teams_auto_rx.is_some() {
                return;
            }
            self.teams_auto_error = None;
            let (sender, receiver) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = sender.send(windows_teams::auto_enable());
            });
            self.teams_auto_rx = Some(receiver);
        }

        /// Finish the explicit Teams automation job when it reports back.
        fn poll_teams_auto(&mut self) {
            let Some(receiver) = self.teams_auto_rx.as_ref() else {
                return;
            };
            let received = match receiver.try_recv() {
                Ok(result) => result,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Err(TeamsAutoError::ComFailed),
            };
            self.teams_auto_rx = None;
            match received {
                Ok(_) => {
                    self.teams_auto_error = None;
                    self.teams_tutorial_step = None;
                    self.teams_guide_started_at = None;
                    self.teams_start_warning = None;
                    if !self.settings.teams_tutorial_done {
                        self.settings.teams_tutorial_done = true;
                        self.persist_settings();
                    }
                }
                Err(error) => {
                    if self.teams_tutorial_step.is_some() {
                        self.teams_auto_error = Some(error);
                    }
                }
            }
        }

        /// Close the Teams guide. If a focus timer is still running and Teams
        /// is not confirmed quiet (DND On or Mute all On), ask before letting
        /// it continue.
        fn dismiss_teams_tutorial(&mut self, now: i64, finished: bool) {
            self.teams_tutorial_step = None;
            self.teams_auto_error = None;
            if finished {
                self.settings.teams_tutorial_done = true;
                self.persist_settings();
            }
            // A Teams process that has already exited is not a concern.
            let teams_confirmed =
                !windows_teams::teams_running() || teams_notification_state().is_protected();
            if let Some(slot) = teams_warning_slot(self.session.board.active_slot, teams_confirmed)
            {
                self.teams_start_warning = Some(TeamsStartWarning {
                    slot,
                    started_at_ms: self.teams_guide_started_at.unwrap_or(now),
                });
            }
            self.teams_guide_started_at = None;
        }

        /// Advance the background update job without blocking the UI.
        fn poll_update(&mut self, ctx: &egui::Context) {
            let received = self.update_rx.as_ref().map(Receiver::try_recv);
            match received {
                Some(Ok(UpdateEvent::Checked(Ok(Some(release))))) => {
                    self.update = Phase::Available(release);
                    self.update_rx = None;
                    // The automatic check only lights the badge; the popup is
                    // reserved for a manual check or opening the update panel.
                    if self.update_manual {
                        self.update_dialog_open = true;
                    }
                    self.update_manual = false;
                }
                Some(Ok(UpdateEvent::Checked(Ok(None)))) => {
                    self.update = Phase::Current(update::current_version());
                    self.update_rx = None;
                    self.update_manual = false;
                }
                Some(Ok(UpdateEvent::Checked(Err(error)))) => {
                    self.update = Phase::Failed(error);
                    self.update_rx = None;
                    self.update_manual = false;
                }
                Some(Ok(UpdateEvent::Downloaded(Ok(version)))) => {
                    self.update = Phase::Ready(version);
                    self.update_rx = None;
                    self.update_manual = false;
                }
                Some(Ok(UpdateEvent::Downloaded(Err(error)))) => {
                    self.update = Phase::Failed(error);
                    self.update_rx = None;
                    self.update_manual = false;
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

        fn check_updates(&mut self, manual: bool) {
            // A staged build must keep its "Restart" state; checking again
            // would replace it with a fresh download offer.
            if matches!(
                self.update,
                Phase::Checking | Phase::Downloading(_) | Phase::Ready(_)
            ) {
                self.next_update_check_ms = SystemClock.now_unix_ms() + UPDATE_INTERVAL_MS;
                return;
            }
            self.update_manual = manual;
            self.update = Phase::Checking;
            self.update_rx = Some(update::start_check());
            self.next_update_check_ms = SystemClock.now_unix_ms() + UPDATE_INTERVAL_MS;
        }

        /// True when an update is waiting and the user has not skipped it.
        fn update_badge(&self) -> bool {
            match &self.update {
                Phase::Available(release) => {
                    self.settings.ignored_update.as_deref()
                        != Some(release.version.to_string().as_str())
                }
                _ => false,
            }
        }

        /// Persist the board only after a successful write. A failed save keeps
        /// the old `board_saved` value, so the next retry still sees a change.
        fn save_board_if_changed(&mut self, now: i64, force: bool) {
            if self.session.board == self.board_saved {
                return;
            }
            if !force && now < self.next_board_save_retry_ms {
                return;
            }
            match self.store.save_board(&self.session.board) {
                Ok(()) => {
                    self.board_saved = self.session.board.clone();
                    self.next_board_save_retry_ms = 0;
                }
                Err(_) => self.next_board_save_retry_ms = now.saturating_add(5_000),
            }
        }

        /// Persist dirty history. The dirty flag is cleared only after the
        /// store confirms the write, so a full or locked disk can be retried.
        fn save_history_if_dirty(&mut self, now: i64, force: bool) {
            if !self.session.history_dirty() {
                return;
            }
            if !force && now < self.next_history_save_retry_ms {
                return;
            }
            match self.store.save_history(&self.session.history) {
                Ok(()) => {
                    self.session.mark_history_saved();
                    self.next_history_save_retry_ms = 0;
                }
                Err(_) => self.next_history_save_retry_ms = now.saturating_add(5_000),
            }
        }

        fn persist_settings(&mut self) {
            let _ = self.store.save_settings(&self.settings);
        }

        /// When a save fails, keep the UI awake just long enough to retry.
        /// Without this a hidden, idle window could sleep through the retry
        /// and lose the change if Windows shuts down before the next input.
        fn schedule_save_retry(&self, ctx: &egui::Context, now: i64) {
            let mut wait = i64::MAX;
            if self.session.history_dirty() {
                wait = wait.min(self.next_history_save_retry_ms);
            }
            if self.session.board != self.board_saved {
                wait = wait.min(self.next_board_save_retry_ms);
            }
            if wait != i64::MAX {
                let millis = wait.saturating_sub(now).max(0) as u64;
                ctx.request_repaint_after(Duration::from_millis(millis));
            }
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
                Err(error) => self.update = Phase::ApplyFailed(error),
            }
        }

        fn update_view(&self) -> settings_view::UpdateView {
            let mut view = settings_view::UpdateView {
                version: update::current_version().to_string(),
                auto_check: self.settings.auto_check_updates,
                ..settings_view::UpdateView::default()
            };
            match &self.update {
                Phase::Idle => {}
                Phase::Checking => view.checking = true,
                Phase::Current(version) => view.current = Some(version.to_string()),
                Phase::Available(release) => {
                    view.available = Some(release.version.to_string());
                    if self.settings.ignored_update.as_deref()
                        == Some(release.version.to_string().as_str())
                    {
                        view.ignored_version = Some(release.version.to_string());
                    }
                }
                Phase::Downloading(version) => view.downloading = Some(version.to_string()),
                Phase::Ready(version) => view.ready = Some(version.to_string()),
                Phase::Failed(error) => {
                    view.failed = true;
                    view.failure = Some(error.clone());
                }
                Phase::ApplyFailed(error) => {
                    view.failed = true;
                    view.apply_failed = true;
                    view.failure = Some(error.clone());
                }
            }
            view
        }

        fn update_dialog_view(&self) -> Option<UpdateDialogView> {
            let Phase::Available(release) = &self.update else {
                return None;
            };
            Some(UpdateDialogView {
                current: update::current_version().to_string(),
                available: release.version.to_string(),
                notes: release.notes.clone(),
                ignored: self.settings.ignored_update.as_deref()
                    == Some(release.version.to_string().as_str()),
            })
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

        /// Read the flags set by the tray event handler. The handler wakes the
        /// UI, so there is no 250 ms polling timer while the window is hidden.
        fn poll_tray(&mut self, ctx: &egui::Context) {
            let show = TRAY_SHOW_REQUESTED.swap(false, Ordering::SeqCst);
            let quit = TRAY_QUIT_REQUESTED.swap(false, Ordering::SeqCst);

            if show {
                self.hidden = false;
                restore_window(ctx);
            }
            if quit {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        fn set_dnd_mode(&mut self, mode: DndMode) {
            self.settings.dnd_mode = mode;
            self.persist_settings();
        }

        fn poll_focus_worker(&mut self) {
            while let Some(event) = self.focus_worker.poll_event() {
                if event.generation == self.focus_generation {
                    self.focus_status = event.status;
                }
            }
        }

        fn sync_focus(&mut self, focus_running: bool, now: i64) {
            let mode = self.settings.dnd_mode;
            if focus_running != self.focus_requested_running || mode != self.focus_requested_mode {
                let mode_changed = mode != self.focus_requested_mode;
                self.focus_generation = self.focus_generation.wrapping_add(1);
                self.focus_requested_running = focus_running;
                self.focus_requested_mode = mode;
                if mode_changed {
                    self.focus_status = FocusStatus::default();
                } else {
                    self.focus_status.dnd_failed = false;
                    self.focus_status.focus_toggle_failed = false;
                    self.focus_status.apps_failed = false;
                }
                self.focus_worker
                    .set_focus(focus_running, mode, self.focus_generation);
                self.dnd_checked_at_ms = now;
            } else if focus_running
                && mode == DndMode::Automatic
                && now.saturating_sub(self.dnd_checked_at_ms) >= DND_RECHECK_MS
            {
                // Another app or the user can turn DND off during a long
                // session. The worker reads the real state off the UI thread.
                self.dnd_checked_at_ms = now;
                self.focus_worker.recheck(self.focus_generation);
            }
        }

        /// Check Teams once when a timer starts. Installation alone does not
        /// matter; only a running Teams process gets the guide.
        fn start_teams_check(&mut self, ctx: &egui::Context) {
            let generation = self.focus_generation;
            let (sender, receiver) = channel();
            let wake = ctx.clone();
            std::thread::spawn(move || {
                let running = windows_teams::teams_running();
                let state = if running {
                    teams_notification_state()
                } else {
                    TeamsNotificationState::Unknown
                };
                let _ = sender.send(TeamsCheck {
                    generation,
                    running,
                    state,
                });
                wake.request_repaint();
            });
            self.teams_check_rx = Some(receiver);
        }

        fn poll_teams_check(&mut self, now: i64, focus_running: bool) {
            let received = self.teams_check_rx.as_ref().map(Receiver::try_recv);
            match received {
                Some(Ok(check)) => {
                    self.teams_check_rx = None;
                    if check.generation != self.focus_generation
                        || !focus_running
                        || self.settings.dnd_mode != DndMode::Automatic
                        || self.teams_tutorial_step.is_some()
                    {
                        return;
                    }
                    if teams::teams_guide_needed(
                        check.running,
                        self.settings.teams_tutorial_done,
                        check.state,
                    ) {
                        self.teams_tutorial_step = Some(0);
                        self.teams_guide_started_at = Some(now);
                    }
                }
                Some(Err(TryRecvError::Disconnected)) => self.teams_check_rx = None,
                Some(Err(TryRecvError::Empty)) | None => {}
            }
        }

        fn dnd_view(&self, focus_running: bool) -> Option<DndView> {
            if !focus_running {
                return None;
            }
            Some(DndView {
                automatic: self.settings.dnd_mode == DndMode::Automatic,
                banner: if self.focus_status.any_failed() {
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
            let focus_running =
                self.session.board.active_slot.is_some() || self.session.finish_holds_focus();
            let focus_started =
                focus_running && !self.focus_requested_running && !self.first_focus_sync;
            self.first_focus_sync = false;
            self.poll_focus_worker();
            self.sync_focus(focus_running, now);
            if focus_started
                && self.settings.dnd_mode == DndMode::Automatic
                && self.teams_tutorial_step.is_none()
            {
                // One check per timer start, off the UI thread. If Teams is
                // opened later during the session, Pungkas deliberately does
                // nothing until the next timer starts.
                self.start_teams_check(ctx);
            }

            // Persist even while the window is hidden, so a timer that finishes
            // in the tray is already written when the window comes back.
            self.save_history_if_dirty(now, false);
            self.save_board_if_changed(now, false);
            self.schedule_save_retry(ctx, now);

            self.poll_tray(ctx);
            self.poll_update(ctx);
            self.poll_teams_check(now, focus_running);
            self.poll_teams_auto();
            if self.teams_auto_rx.is_some() {
                ctx.request_repaint_after(Duration::from_millis(100));
            }

            // Automatic checks run once a day while the app stays open. Turning
            // the option off clears the schedule; turning it back on checks now.
            if self.settings.auto_check_updates {
                if self.next_update_check_ms == 0 {
                    self.next_update_check_ms = now + UPDATE_INTERVAL_MS;
                } else if now >= self.next_update_check_ms && self.update_rx.is_none() {
                    self.check_updates(false);
                }
            } else {
                self.next_update_check_ms = 0;
            }

            // Another launch signalled the show event instead of opening a
            // second window. Bring this one forward.
            if SHOW_REQUESTED.swap(false, Ordering::SeqCst) {
                self.hidden = false;
                restore_window(ctx);
            }
        }

        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            // Labels must never start a text selection: dragging the window or
            // a task row should move the window or the row, not paint a cursor.
            // Text edits keep their own selection behaviour.
            ui.style_mut().interaction.selectable_labels = false;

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

            let focus_running =
                self.session.board.active_slot.is_some() || self.session.finish_holds_focus();

            let break_view = self
                .session
                .break_status(now)
                .map(|(remaining_secs, finished)| BreakView {
                    remaining_secs,
                    finished,
                });
            let dnd_view = self.dnd_view(focus_running);

            let lang_before = self.lang;
            let settings_badge = self.update_badge();
            let response = board_view::show(
                ui,
                &mut self.session.board,
                &mut self.lang,
                now,
                self.settings.background,
                dnd_view,
                break_view,
                self.header_icon.as_ref(),
                settings_badge,
            );

            if self.lang != lang_before {
                self.settings.language = match self.lang {
                    Lang::Id => Language::Id,
                    Lang::En => Language::En,
                };
                self.persist_settings();
            }

            if response.theme_toggle {
                self.settings.theme = if dark { Theme::Light } else { Theme::Dark };
                self.persist_settings();
            }
            if response.background_toggle {
                self.settings.background = match self.settings.background {
                    BackgroundStyle::Desk => BackgroundStyle::Arc,
                    BackgroundStyle::Arc => BackgroundStyle::Desk,
                };
                self.persist_settings();
            }
            if response.help_request {
                self.settings_open = false;
                self.help_tab = Some(HelpTab::Help);
            }
            if response.history_request {
                self.settings_open = false;
                self.history_open = true;
                // Q9: every visit starts at "all dates".
                self.history_state.reset();
            }
            if response.settings_request {
                self.help_tab = None;
                self.history_open = false;
                self.settings_open = true;
                self.settings_clear_armed = false;
                self.settings_data_message = None;
                self.settings_data_error = false;
                // Opening the update status shows the release summary once.
                if matches!(self.update, Phase::Available(_)) {
                    self.update_dialog_open = true;
                }
            }
            if response.hide_request {
                self.hide_or_exit(ui.ctx());
            }

            if let Some(index) = response.finish_request {
                self.session.request_finish(index, now);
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

            if let Some(title) = self
                .session
                .finish_confirm()
                .map(|pending| pending.title.clone())
            {
                match session_view::finish_dialog(ui, self.lang, &title) {
                    FinishAction::Confirm => self.session.confirm_finish(now),
                    FinishAction::Cancel => self.session.cancel_finish(now),
                    FinishAction::None => {}
                }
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

            if self.history_open {
                match history_view::show(
                    ui,
                    self.lang,
                    &self.session.history,
                    &mut self.history_state,
                ) {
                    HistoryAction::Close => self.history_open = false,
                    HistoryAction::Copy { text, count } => {
                        ui.ctx().copy_text(text);
                        let message = self
                            .lang
                            .strings()
                            .history_copied
                            .replace("{}", &count.to_string());
                        self.history_state.set_message(message);
                    }
                    HistoryAction::Export { csv } => match save_csv(&csv, self.lang) {
                        Ok(true) => {
                            let message = self.lang.strings().history_exported.to_owned();
                            self.history_state.set_message(message);
                        }
                        Ok(false) => {}
                        Err(_) => {
                            let message = self.lang.strings().history_export_failed.to_owned();
                            self.history_state.set_error(message);
                        }
                    },
                    HistoryAction::None => {}
                }
            }

            if let Some(mut tab) = self.help_tab {
                match help_view::show(ui, self.lang, &mut tab) {
                    HelpAction::Close => self.help_tab = None,
                    HelpAction::None => self.help_tab = Some(tab),
                }
            }

            if self.settings_open {
                let data = settings_view::DataView {
                    history_count: self.session.history.entries.len(),
                    clear_history_armed: self.settings_clear_armed,
                    cache_blocked: matches!(self.update, Phase::Downloading(_) | Phase::Ready(_)),
                    message: self.settings_data_message.clone(),
                    message_is_error: self.settings_data_error,
                };
                let action = settings_view::show(
                    ui,
                    self.lang,
                    self.settings.close_to_tray,
                    self.settings.start_with_windows,
                    self.startup_error,
                    &self.update_view(),
                    &data,
                );
                match action {
                    SettingsAction::Close => self.settings_open = false,
                    SettingsAction::SetCloseToTray(value) => {
                        self.settings.close_to_tray = value;
                        self.persist_settings();
                    }
                    SettingsAction::SetStartWithWindows(value) => {
                        // Only save the choice once Windows accepted it, so the
                        // checkbox cannot claim a startup entry that failed.
                        match crate::startup::apply(value) {
                            Ok(()) => {
                                self.settings.start_with_windows = value;
                                self.startup_error = false;
                                self.persist_settings();
                            }
                            Err(_) => self.startup_error = true,
                        }
                    }
                    SettingsAction::SetAutoCheck(value) => {
                        self.settings.auto_check_updates = value;
                        self.persist_settings();
                        if value {
                            self.next_update_check_ms = 0;
                            self.check_updates(false);
                        } else {
                            self.next_update_check_ms = 0;
                        }
                    }
                    SettingsAction::UpdateCheck => self.check_updates(true),
                    SettingsAction::UpdateDownload => self.download_update(),
                    SettingsAction::UpdateRestart => self.restart_for_update(ui.ctx()),
                    SettingsAction::ArmClearHistory => {
                        self.settings_clear_armed = true;
                        self.settings_data_message = None;
                        self.settings_data_error = false;
                    }
                    SettingsAction::ClearHistory => {
                        self.settings_clear_armed = false;
                        self.session.clear_history();
                        self.save_history_if_dirty(now, true);
                        let strings = self.lang.strings();
                        if self.session.history_dirty() {
                            self.settings_data_error = true;
                            self.settings_data_message =
                                Some(strings.data_clear_history_failed.to_owned());
                        } else {
                            self.settings_data_error = false;
                            self.settings_data_message =
                                Some(strings.data_clear_history_done.to_owned());
                        }
                    }
                    SettingsAction::ClearCache => {
                        self.settings_clear_armed = false;
                        let strings = self.lang.strings();
                        if matches!(self.update, Phase::Downloading(_) | Phase::Ready(_)) {
                            self.settings_data_error = true;
                            self.settings_data_message =
                                Some(strings.data_cache_blocked.to_owned());
                        } else {
                            match self.store.clear_cache() {
                                Ok(()) => {
                                    self.settings_data_error = false;
                                    self.settings_data_message =
                                        Some(strings.data_cache_done.to_owned());
                                }
                                Err(_) => {
                                    self.settings_data_error = true;
                                    self.settings_data_message =
                                        Some(strings.data_cache_failed.to_owned());
                                }
                            }
                        }
                    }
                    SettingsAction::None => {}
                }
                if !matches!(
                    action,
                    SettingsAction::ArmClearHistory
                        | SettingsAction::ClearHistory
                        | SettingsAction::None
                ) {
                    self.settings_clear_armed = false;
                }
            }

            if self.update_dialog_open {
                if let Some(view) = self.update_dialog_view() {
                    match settings_view::update_dialog(ui, self.lang, &view) {
                        UpdateDialogAction::Download => {
                            self.update_dialog_open = false;
                            self.download_update();
                        }
                        UpdateDialogAction::Later => self.update_dialog_open = false,
                        UpdateDialogAction::Ignore => {
                            self.settings.ignored_update = Some(view.available.clone());
                            self.persist_settings();
                            self.update_dialog_open = false;
                        }
                        UpdateDialogAction::AllNotes => {
                            ui.ctx()
                                .open_url(egui::OpenUrl::new_tab(update::RELEASES_URL));
                        }
                        UpdateDialogAction::None => {}
                    }
                } else {
                    self.update_dialog_open = false;
                }
            }

            // The undo chip sits above the board but below any modal.
            self.session.expire_undo(now);
            let pending_undo = self.session.undo_pending(now).and_then(|(title, seconds)| {
                self.session
                    .undo_progress(now)
                    .map(|progress| (title.to_owned(), seconds, progress))
            });
            if let Some((title, seconds, progress)) = pending_undo {
                if history_view::undo_toast(ui, self.lang, &title, seconds, progress) {
                    self.session.undo(now);
                }
            }

            if let Some(mut step) = self.teams_tutorial_step {
                let auto_busy = self.teams_auto_rx.is_some();
                let auto_message = if auto_busy {
                    None
                } else {
                    self.teams_auto_error.map(|error| {
                        let strings = self.lang.strings();
                        if error == TeamsAutoError::TeamsNotRunning {
                            strings.teams_tutorial_auto_not_running
                        } else if error.is_layout_failure() {
                            strings.teams_tutorial_auto_failed
                        } else {
                            strings.teams_tutorial_auto_error
                        }
                    })
                };
                match teams_tutorial_view::show(ui, self.lang, &mut step, auto_busy, auto_message) {
                    TeamsTutorialAction::None => self.teams_tutorial_step = Some(step),
                    TeamsTutorialAction::Close => self.dismiss_teams_tutorial(now, false),
                    TeamsTutorialAction::OpenTeams => {
                        open_teams();
                        self.teams_tutorial_step = Some(step);
                    }
                    TeamsTutorialAction::AutoEnable => {
                        self.teams_tutorial_step = Some(step);
                        self.start_teams_auto();
                        ui.ctx().request_repaint();
                    }
                    TeamsTutorialAction::Finish => self.dismiss_teams_tutorial(now, true),
                }
            }

            if let Some(warning) = self.teams_start_warning {
                match teams_tutorial_view::warning(ui, self.lang) {
                    TeamsWarningAction::None => {}
                    TeamsWarningAction::Continue => self.teams_start_warning = None,
                    TeamsWarningAction::Delay => {
                        self.session
                            .postpone_start(warning.slot, warning.started_at_ms, now);
                        self.teams_start_warning = None;
                    }
                }
            }

            self.save_history_if_dirty(now, false);
            self.save_board_if_changed(now, false);
            self.schedule_save_retry(ui.ctx(), now);

            // Starting a focus timer is a clear signal to stop the break.
            self.session.cancel_break_when_working();

            if self.session.undo_progress(now).is_some() {
                // The undo bar shrinks over five seconds; a one-second repaint
                // made it jump in five visible steps. Drive it at frame rate.
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            } else if self.session.needs_repaint() {
                ui.ctx().request_repaint_after(Duration::from_secs(1));
            }
        }
    }

    impl Drop for PungkasApp {
        fn drop(&mut self) {
            // Finish queued focus work and restore every Windows change before
            // the process exits.
            self.focus_worker.shutdown();
            let now = SystemClock.now_unix_ms();
            self.save_history_if_dirty(now, true);
            self.save_board_if_changed(now, true);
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

    /// Open Microsoft Teams (new) from the interactive DND setup guide.
    fn open_teams() {
        use std::os::windows::process::CommandExt;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("explorer.exe")
            .arg("shell:AppsFolder\\MSTeams_8wekyb3d8bbwe!MSTeams")
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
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
        // CreateEventW reports an existing object through GetLastError. Clear
        // it first so a stale value from an earlier Win32 call cannot make a
        // first launch believe another instance is already running.
        unsafe { SetLastError(ERROR_SUCCESS) };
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
        // A previous swap cannot delete the helper it is running from. Once
        // the new build owns the single-instance event, the old copy is free.
        update::cleanup_stale_executables();
        install_tray_handlers();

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

    /// Native Windows Save As dialog for the history CSV.
    ///
    /// Returns `Ok(false)` when the user cancels, so a cancelled dialog does
    /// not report a save failure.
    fn save_csv(csv: &str, lang: Lang) -> Result<bool, String> {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        use windows::core::{PCWSTR, PWSTR};
        use windows::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };
        use windows::Win32::UI::Controls::Dialogs::{
            CommDlgExtendedError, GetSaveFileNameW, OFN_DONTADDTORECENT, OFN_EXPLORER,
            OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
        };

        let (all_files, title, default_name) = match lang {
            Lang::Id => (
                "Semua berkas (*.*)",
                "Ekspor riwayat",
                "pungkas-riwayat.csv",
            ),
            Lang::En => ("All files (*.*)", "Export history", "pungkas-history.csv"),
        };
        let filter: Vec<u16> = format!("CSV (*.csv)\0*.csv\0{all_files}\0*.*\0\0")
            .encode_utf16()
            .collect();
        let title: Vec<u16> = format!("{title}\0").encode_utf16().collect();
        let default_name: Vec<u16> = format!("{default_name}\0").encode_utf16().collect();
        let extension: Vec<u16> = "csv\0".encode_utf16().collect();

        let mut buffer = vec![0u16; 32 * 1024];
        for (slot, value) in buffer.iter_mut().zip(default_name.iter()) {
            *slot = *value;
        }

        let mut dialog = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            lpstrFilter: PCWSTR(filter.as_ptr()),
            lpstrFile: PWSTR(buffer.as_mut_ptr()),
            nMaxFile: buffer.len() as u32,
            lpstrTitle: PCWSTR(title.as_ptr()),
            lpstrDefExt: PCWSTR(extension.as_ptr()),
            Flags: OFN_EXPLORER
                | OFN_OVERWRITEPROMPT
                | OFN_PATHMUSTEXIST
                | OFN_NOCHANGEDIR
                | OFN_DONTADDTORECENT,
            ..Default::default()
        };

        if unsafe { GetSaveFileNameW(&mut dialog) }.0 == 0 {
            let error = unsafe { CommDlgExtendedError() };
            return if error.0 == 0 {
                Ok(false)
            } else {
                Err(format!("Save As failed (0x{:x})", error.0))
            };
        }

        let length = buffer
            .iter()
            .position(|value| *value == 0)
            .unwrap_or_default();
        if length == 0 {
            return Err("Save As returned an empty path".to_owned());
        }
        let path = std::path::PathBuf::from(std::ffi::OsString::from_wide(&buffer[..length]));

        // Write beside the target and replace it atomically, so a failed export
        // never leaves a half-written CSV and never destroys the old file. The
        // per-process suffix avoids clobbering another export's temp file.
        let mut temp_name = path
            .file_name()
            .map(std::ffi::OsStr::to_os_string)
            .unwrap_or_default();
        temp_name.push(format!(".{}.tmp", std::process::id()));
        let temp = path.with_file_name(temp_name);
        let written = (|| -> Result<(), String> {
            use std::io::Write;
            let mut file = std::fs::File::create(&temp).map_err(|error| error.to_string())?;
            file.write_all(csv.as_bytes())
                .map_err(|error| error.to_string())?;
            file.sync_all().map_err(|error| error.to_string())
        })();
        if let Err(error) = written {
            let _ = std::fs::remove_file(&temp);
            return Err(error);
        }
        let wide = |value: &std::path::Path| -> Vec<u16> {
            value
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect()
        };
        let source = wide(&temp);
        let destination = wide(&path);
        let moved = unsafe {
            MoveFileExW(
                PCWSTR(source.as_ptr()),
                PCWSTR(destination.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if let Err(error) = moved {
            let _ = std::fs::remove_file(&temp);
            return Err(error.to_string());
        }
        Ok(true)
    }

    /// Bring the hidden window back to the foreground.
    fn restore_window(ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    /// Wake the UI from the tray callback without waiting for a polling tick.
    fn wake_from_tray() {
        if let Ok(wake) = WAKE.lock() {
            if let Some(ctx) = wake.as_ref() {
                ctx.request_repaint();
            }
        }
    }

    /// Route tray and menu events straight into the UI. The handlers replace
    /// the old 250 ms `try_recv` loop, so a hidden idle window sleeps instead of
    /// waking four times per second.
    fn install_tray_handlers() {
        TrayIconEvent::set_event_handler(Some(|event: TrayIconEvent| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                TRAY_SHOW_REQUESTED.store(true, Ordering::SeqCst);
                wake_from_tray();
            }
        }));
        MenuEvent::set_event_handler(Some(Arc::new(|event: MenuEvent| {
            match event.id().as_ref() {
                TRAY_SHOW => TRAY_SHOW_REQUESTED.store(true, Ordering::SeqCst),
                TRAY_QUIT => TRAY_QUIT_REQUESTED.store(true, Ordering::SeqCst),
                _ => return,
            }
            wake_from_tray();
        })));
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

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::cell::RefCell;

        #[test]
        fn focus_cleanup_restores_dnd_before_refreshing_notifications() {
            let order = RefCell::new(Vec::new());
            let (dnd, toggles, apps) = restore_focus_changes(
                || {
                    order.borrow_mut().push("dnd");
                    Ok::<(), &'static str>(())
                },
                || {
                    order.borrow_mut().push("toggles");
                    Ok::<(), &'static str>(())
                },
                || {
                    order.borrow_mut().push("apps");
                    Ok::<(), &'static str>(())
                },
            );

            assert!(dnd.is_ok() && toggles.is_ok() && apps.is_ok());
            assert_eq!(*order.borrow(), ["dnd", "toggles", "apps"]);
        }

        #[test]
        fn focus_cleanup_still_restores_the_rest_when_dnd_fails() {
            let order = RefCell::new(Vec::new());
            let (dnd, toggles, apps) = restore_focus_changes(
                || {
                    order.borrow_mut().push("dnd");
                    Err::<(), &'static str>("dnd failed")
                },
                || {
                    order.borrow_mut().push("toggles");
                    Ok(())
                },
                || {
                    order.borrow_mut().push("apps");
                    Ok(())
                },
            );

            assert!(dnd.is_err());
            assert!(toggles.is_ok() && apps.is_ok());
            assert_eq!(*order.borrow(), ["dnd", "toggles", "apps"]);
        }

        #[test]
        fn teams_warning_only_applies_to_a_running_timer_that_is_not_confirmed() {
            assert_eq!(teams_warning_slot(Some(2), false), Some(2));
            assert_eq!(teams_warning_slot(Some(2), true), None);
            assert_eq!(teams_warning_slot(None, false), None);
        }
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

/// Headless DND checks for Windows so the COM path can be verified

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
fn focus_selftest(cycle: bool) -> i32 {
    use crate::windows_dnd::RegistryFocusToggles;
    use pungkas_core::{FocusToggle, FocusToggleApi, FocusToggles};

    attach_console();
    let read_all = |toggles: &mut RegistryFocusToggles| {
        [
            toggles.read(FocusToggle::Notifications),
            toggles.read(FocusToggle::TaskbarBadges),
            toggles.read(FocusToggle::TaskbarFlashing),
        ]
    };
    let as_json = |values: &[Result<Option<u32>, pungkas_core::DndError>; 3]| {
        values
            .iter()
            .map(|value| match value {
                Ok(Some(number)) => serde_json::json!(number),
                Ok(None) => serde_json::json!(null),
                Err(_) => serde_json::json!("error"),
            })
            .collect::<Vec<_>>()
    };

    let mut raw = RegistryFocusToggles;
    let before = read_all(&mut raw);
    println!("focus toggles: {:?}", before);
    if !cycle {
        return 0;
    }

    let mut toggles = FocusToggles::new(RegistryFocusToggles);
    let enabled = toggles.begin().is_ok();
    let during = read_all(&mut raw);
    let restored = toggles.end().is_ok();
    let after = read_all(&mut raw);

    let ok = enabled && restored && before == after;
    let report = serde_json::json!({
        "before": as_json(&before),
        "during": as_json(&during),
        "after": as_json(&after),
        "enabled": enabled,
        "restored": restored,
        "ok": ok,
    });
    println!("{report}");

    if let Some(base) = std::env::var_os("APPDATA") {
        let dir = std::path::PathBuf::from(base).join("Pungkas");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("focus-check.json"), report.to_string());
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
    if args.iter().any(|arg| arg == "--focus-check") {
        std::process::exit(focus_selftest(false));
    }
    if args.iter().any(|arg| arg == "--focus-cycle") {
        std::process::exit(focus_selftest(true));
    }

    windows_app::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Pungkas hanya berjalan di Windows.");
}
