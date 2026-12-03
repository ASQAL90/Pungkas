//! Platform-neutral Do Not Disturb control.
//!
//! Windows 10 has no public API for turning Focus Assist on. Windows 11 has a
//! public read-only API, but starting a focus session is a Limited Access
//! Feature. The first release therefore uses [`ManualDnd`]: the app reminds the
//! user and opens the right Settings page.
//!
//! Pungkas does not pretend to be a game. Windows decides "when playing a game"
//! from Xbox Game Bar's own list plus fullscreen/D3D heuristics, and it has no
//! public setter. Writing `GameConfigStore` or faking fullscreen is rejected.
//!
//! An optional Windows-only controller implements [`DndController`] on top of
//! the undocumented `QuietHoursSettings` COM API. The policy lives in
//! [`AutomaticDnd`] and is platform-neutral, so the risky part (when to restore,
//! when to leave the user's choice alone) is unit tested. Only the thin COM
//! wrapper is Windows-specific.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Windows profile IDs used by the quiet-hours settings store.
pub const PROFILE_UNRESTRICTED: &str = "Microsoft.QuietHoursProfile.Unrestricted";
/// The profile behind the Windows 11 "Do not disturb" toggle.
pub const PROFILE_PRIORITY_ONLY: &str = "Microsoft.QuietHoursProfile.PriorityOnly";
/// Stricter than priority only: only alarms come through.
pub const PROFILE_ALARMS_ONLY: &str = "Microsoft.QuietHoursProfile.AlarmsOnly";

/// How much control the current strategy has over DND.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DndCapability {
    /// The app can only remind the user.
    #[default]
    Manual,
    /// The app can enable and restore DND itself.
    Automatic,
}

/// What happened when a focus session began.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DndBegin {
    /// DND must be turned on by the user.
    Manual,
    /// The controller turned DND on.
    Enabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum DndError {
    #[error("DND must be turned on manually")]
    ManualRequired,
    #[error("DND operation failed")]
    Failed,
}

/// One strategy for controlling DND.
pub trait DndController {
    fn capability(&self) -> DndCapability;
    fn enable(&mut self) -> Result<(), DndError>;
    fn restore(&mut self) -> Result<(), DndError>;
    /// Whether Windows is currently silencing notifications.
    fn is_enabled(&mut self) -> Result<bool, DndError>;
    /// True when a failed enable may still have changed the profile, so the
    /// caller must keep the restore record instead of reporting "nothing to do".
    fn has_pending_restore(&self) -> bool {
        false
    }
}

/// Default strategy. It never changes Windows settings.
#[derive(Debug, Clone, Copy, Default)]
pub struct ManualDnd;

impl DndController for ManualDnd {
    fn capability(&self) -> DndCapability {
        DndCapability::Manual
    }

    fn enable(&mut self) -> Result<(), DndError> {
        Err(DndError::ManualRequired)
    }

    fn restore(&mut self) -> Result<(), DndError> {
        Ok(())
    }

    fn is_enabled(&mut self) -> Result<bool, DndError> {
        Ok(false)
    }
}

/// Tracks whether the app changed DND during the current focus session.
///
/// Only a change made by the app is restored. If enabling fails, the app falls
/// back to the manual reminder for the rest of that session.
#[derive(Debug, Clone)]
pub struct DndSession<C: DndController> {
    controller: C,
    changed_by_app: bool,
    manual_fallback: bool,
}

impl<C: DndController> DndSession<C> {
    pub fn new(controller: C) -> Self {
        Self {
            controller,
            changed_by_app: false,
            manual_fallback: false,
        }
    }

    pub fn capability(&self) -> DndCapability {
        self.controller.capability()
    }

    pub fn controller(&self) -> &C {
        &self.controller
    }

    pub fn changed_by_app(&self) -> bool {
        self.changed_by_app
    }

    /// Ask the controller whether DND is on right now. Manual mode always
    /// reports false because the app cannot see the Windows setting.
    pub fn is_active(&mut self) -> Result<bool, DndError> {
        if self.capability() == DndCapability::Manual {
            return Ok(false);
        }
        self.controller.is_enabled()
    }

    /// True when the user must enable DND by hand.
    pub fn needs_manual_reminder(&self) -> bool {
        self.capability() == DndCapability::Manual || self.manual_fallback
    }

    /// Enable DND when the strategy supports it. Manual mode is not an error;
    /// it returns [`DndBegin::Manual`] so the caller can show the reminder.
    pub fn begin_focus(&mut self) -> Result<DndBegin, DndError> {
        if self.capability() == DndCapability::Manual {
            return Ok(DndBegin::Manual);
        }
        if self.changed_by_app {
            return Ok(DndBegin::Enabled);
        }

        match self.controller.enable() {
            Ok(()) => {
                self.changed_by_app = true;
                self.manual_fallback = false;
                Ok(DndBegin::Enabled)
            }
            Err(error) => {
                self.manual_fallback = true;
                // A write that failed after it was sent might still have
                // landed. Keep the restore path alive so `end_focus` can put
                // the user's profile back even though enable reported failure.
                self.changed_by_app = self.controller.has_pending_restore();
                Err(error)
            }
        }
    }

    /// Restore DND only if this session changed it. A failed restore keeps the
    /// flag set so the next call can retry.
    pub fn end_focus(&mut self) -> Result<(), DndError> {
        if !self.changed_by_app {
            return Ok(());
        }

        self.controller.restore()?;
        self.changed_by_app = false;
        self.manual_fallback = false;
        Ok(())
    }
}

impl<C: DndController + Default> Default for DndSession<C> {
    fn default() -> Self {
        Self::new(C::default())
    }
}

/// Minimal view of the Windows quiet-hours store.
///
/// The real implementation calls `IQuietHoursSettings` in `QuietHours.dll`.
/// Keeping it behind a trait means the decision logic below can be tested on
/// any platform, with no COM and no Windows.
pub trait QuietHoursApi {
    /// The profile the user selected, for example
    /// [`PROFILE_UNRESTRICTED`].
    fn current_profile(&mut self) -> Result<String, DndError>;
    fn set_profile(&mut self, profile: &str) -> Result<(), DndError>;
}

/// What the app changed, persisted so a crash can be repaired on next launch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DndRecovery {
    pub previous_profile: String,
    pub applied_profile: String,
}

impl DndRecovery {
    /// True when the stored change is still the one in effect.
    pub fn matches(&self, current_profile: &str) -> bool {
        current_profile == self.applied_profile
    }
}

/// DND controller for the `QuietHoursSettings` COM strategy.
///
/// Rules:
/// 1. Never change a profile that is already silent. `AlarmsOnly` is stricter
///    than `PriorityOnly`, so touching it would loosen the user's setting.
/// 2. Record the previous profile before writing, so a crash can be undone.
/// 3. On restore, only overwrite the profile this controller set. If the user
///    or an automatic rule changed it in the meantime, leave it alone.
/// 4. Read back after every write. `S_OK` alone is not proof.
pub struct AutomaticDnd<A: QuietHoursApi> {
    api: A,
    recovery: Option<DndRecovery>,
}

impl<A: QuietHoursApi> AutomaticDnd<A> {
    pub fn new(api: A) -> Self {
        Self {
            api,
            recovery: None,
        }
    }

    /// Resume with a change left behind by an earlier run.
    pub fn with_recovery(api: A, recovery: Option<DndRecovery>) -> Self {
        Self { api, recovery }
    }

    pub fn recovery(&self) -> Option<&DndRecovery> {
        self.recovery.as_ref()
    }

    pub fn api(&self) -> &A {
        &self.api
    }

    pub fn api_mut(&mut self) -> &mut A {
        &mut self.api
    }

    /// Undo a change from an earlier run, if it is still in effect.
    pub fn recover(&mut self) -> Result<(), DndError> {
        self.restore()
    }

    fn is_already_silent(current: &str) -> bool {
        current == PROFILE_PRIORITY_ONLY || current == PROFILE_ALARMS_ONLY
    }

    fn enable(&mut self) -> Result<(), DndError> {
        let current = self.api.current_profile()?;

        if Self::is_already_silent(&current) {
            // Windows or the user is already silencing notifications. Nothing
            // to restore later, because the app changed nothing.
            self.recovery = None;
            return Ok(());
        }

        self.recovery = Some(DndRecovery {
            previous_profile: current,
            applied_profile: PROFILE_PRIORITY_ONLY.to_owned(),
        });
        self.api.set_profile(PROFILE_PRIORITY_ONLY)?;

        if self.api.current_profile()? != PROFILE_PRIORITY_ONLY {
            return Err(DndError::Failed);
        }
        Ok(())
    }
}

impl<A: QuietHoursApi> DndController for AutomaticDnd<A> {
    fn capability(&self) -> DndCapability {
        DndCapability::Automatic
    }

    fn enable(&mut self) -> Result<(), DndError> {
        AutomaticDnd::enable(self)
    }

    fn is_enabled(&mut self) -> Result<bool, DndError> {
        let current = self.api.current_profile()?;
        Ok(Self::is_already_silent(&current))
    }

    fn has_pending_restore(&self) -> bool {
        self.recovery.is_some()
    }

    fn restore(&mut self) -> Result<(), DndError> {
        let Some(recovery) = self.recovery.clone() else {
            return Ok(());
        };

        let current = self.api.current_profile()?;
        if !recovery.matches(&current) {
            // Someone else changed the profile after the app did. Their choice
            // wins; drop the bookkeeping instead of fighting it.
            self.recovery = None;
            return Ok(());
        }

        self.api.set_profile(&recovery.previous_profile)?;
        if self.api.current_profile()? == recovery.applied_profile {
            // The write was accepted but did not stick. Keep the record so the
            // next call can retry.
            return Err(DndError::Failed);
        }

        self.recovery = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[derive(Debug, Default)]
    struct FakeDnd {
        capability: DndCapability,
        enabled: bool,
        enables: Cell<u32>,
        restores: Cell<u32>,
        fail_enable: bool,
        fail_restore: bool,
    }

    impl FakeDnd {
        fn automatic() -> Self {
            Self {
                capability: DndCapability::Automatic,
                ..Self::default()
            }
        }
    }

    impl DndController for FakeDnd {
        fn capability(&self) -> DndCapability {
            self.capability
        }

        fn enable(&mut self) -> Result<(), DndError> {
            self.enables.set(self.enables.get() + 1);
            if self.fail_enable {
                return Err(DndError::Failed);
            }
            self.enabled = true;
            Ok(())
        }

        fn restore(&mut self) -> Result<(), DndError> {
            self.restores.set(self.restores.get() + 1);
            if self.fail_restore {
                return Err(DndError::Failed);
            }
            self.enabled = false;
            Ok(())
        }

        fn is_enabled(&mut self) -> Result<bool, DndError> {
            Ok(self.enabled)
        }
    }

    fn automatic_session() -> DndSession<FakeDnd> {
        DndSession::new(FakeDnd::automatic())
    }

    #[test]
    fn manual_strategy_never_calls_enable() {
        let mut session = DndSession::new(ManualDnd);

        assert_eq!(session.capability(), DndCapability::Manual);
        assert_eq!(session.begin_focus(), Ok(DndBegin::Manual));
        assert!(session.needs_manual_reminder());
        assert!(!session.changed_by_app());
        assert_eq!(session.end_focus(), Ok(()));
    }

    #[test]
    fn automatic_strategy_enables_once_and_restores_once() {
        let mut session = automatic_session();

        assert_eq!(session.begin_focus(), Ok(DndBegin::Enabled));
        assert!(session.controller.enabled);
        assert!(session.changed_by_app());
        assert_eq!(session.controller.enables.get(), 1);

        assert_eq!(session.begin_focus(), Ok(DndBegin::Enabled));
        assert_eq!(session.controller.enables.get(), 1);

        assert_eq!(session.end_focus(), Ok(()));
        assert!(!session.controller.enabled);
        assert!(!session.changed_by_app());
        assert_eq!(session.controller.restores.get(), 1);

        assert_eq!(session.end_focus(), Ok(()));
        assert_eq!(session.controller.restores.get(), 1);
    }

    #[test]
    fn failed_enable_falls_back_to_the_manual_reminder() {
        let mut controller = FakeDnd::automatic();
        controller.fail_enable = true;
        let mut session = DndSession::new(controller);

        assert_eq!(session.begin_focus(), Err(DndError::Failed));
        assert!(session.needs_manual_reminder());
        assert!(!session.changed_by_app());

        assert_eq!(session.end_focus(), Ok(()));
        assert_eq!(session.controller.restores.get(), 0);
    }

    #[test]
    fn failed_restore_can_be_retried() {
        let mut controller = FakeDnd::automatic();
        controller.fail_restore = true;
        let mut session = DndSession::new(controller);

        session.begin_focus().unwrap();
        assert_eq!(session.end_focus(), Err(DndError::Failed));
        assert!(session.changed_by_app());

        session.controller.fail_restore = false;
        assert_eq!(session.end_focus(), Ok(()));
        assert!(!session.controller.enabled);
        assert_eq!(session.controller.restores.get(), 2);
    }

    #[test]
    fn session_reports_whether_dnd_is_active() {
        let mut manual = DndSession::new(ManualDnd);
        assert_eq!(manual.is_active(), Ok(false));

        let mut session = automatic_session();
        assert_eq!(session.is_active(), Ok(false));
        session.begin_focus().unwrap();
        assert_eq!(session.is_active(), Ok(true));
        session.end_focus().unwrap();
        assert_eq!(session.is_active(), Ok(false));
    }

    #[test]
    fn manual_controller_rejects_enable_directly() {
        let mut manual = ManualDnd;
        assert_eq!(manual.enable(), Err(DndError::ManualRequired));
        assert_eq!(manual.restore(), Ok(()));
    }

    #[derive(Debug, Default)]
    struct FakeQuietHours {
        profile: String,
        writes: Vec<String>,
        fail_read: bool,
        fail_write: bool,
        /// When set, a write is accepted but the next read shows this value.
        ignore_writes: bool,
    }

    impl FakeQuietHours {
        fn at(profile: &str) -> Self {
            Self {
                profile: profile.to_owned(),
                ..Self::default()
            }
        }
    }

    impl QuietHoursApi for FakeQuietHours {
        fn current_profile(&mut self) -> Result<String, DndError> {
            if self.fail_read {
                return Err(DndError::Failed);
            }
            Ok(self.profile.clone())
        }

        fn set_profile(&mut self, profile: &str) -> Result<(), DndError> {
            if self.fail_write {
                return Err(DndError::Failed);
            }
            self.writes.push(profile.to_owned());
            if !self.ignore_writes {
                self.profile = profile.to_owned();
            }
            Ok(())
        }
    }

    #[test]
    fn automatic_dnd_sets_priority_only_and_saves_the_previous_profile() {
        let mut dnd = AutomaticDnd::new(FakeQuietHours::at(PROFILE_UNRESTRICTED));

        assert_eq!(dnd.enable(), Ok(()));
        assert_eq!(
            dnd.recovery(),
            Some(&DndRecovery {
                previous_profile: PROFILE_UNRESTRICTED.to_owned(),
                applied_profile: PROFILE_PRIORITY_ONLY.to_owned(),
            })
        );
        assert_eq!(dnd.api.writes, vec![PROFILE_PRIORITY_ONLY.to_owned()]);
        assert_eq!(dnd.api.profile, PROFILE_PRIORITY_ONLY);
    }

    #[test]
    fn automatic_dnd_leaves_a_silent_profile_untouched() {
        for profile in [PROFILE_PRIORITY_ONLY, PROFILE_ALARMS_ONLY] {
            let mut dnd = AutomaticDnd::new(FakeQuietHours::at(profile));

            assert_eq!(dnd.enable(), Ok(()));
            assert!(dnd.recovery().is_none());
            assert!(dnd.api.writes.is_empty());
            assert_eq!(dnd.api.profile, profile);
        }
    }

    #[test]
    fn ignored_write_is_reported_as_a_failure() {
        let mut api = FakeQuietHours::at(PROFILE_UNRESTRICTED);
        api.ignore_writes = true;
        let mut dnd = AutomaticDnd::new(api);

        assert_eq!(dnd.enable(), Err(DndError::Failed));
        assert!(dnd.recovery().is_some(), "the write may still have landed");
    }

    #[test]
    fn session_still_restores_after_a_partial_enable_failure() {
        let mut api = FakeQuietHours::at(PROFILE_UNRESTRICTED);
        api.ignore_writes = true;
        let mut session = DndSession::new(AutomaticDnd::new(api));

        assert_eq!(session.begin_focus(), Err(DndError::Failed));
        assert!(session.changed_by_app(), "the write may have landed");
        assert!(session.controller().recovery().is_some());

        // The next attempt works and must put the original profile back.
        session.controller.api.ignore_writes = false;
        assert_eq!(session.end_focus(), Ok(()));
        assert_eq!(session.controller.api.profile, PROFILE_UNRESTRICTED);
        assert!(!session.changed_by_app());
    }

    #[test]
    fn read_error_before_enabling_changes_nothing() {
        let mut api = FakeQuietHours::at(PROFILE_UNRESTRICTED);
        api.fail_read = true;
        let mut dnd = AutomaticDnd::new(api);

        assert_eq!(dnd.enable(), Err(DndError::Failed));
        assert!(dnd.recovery().is_none());
        assert!(dnd.api.writes.is_empty());
    }

    #[test]
    fn restore_puts_the_previous_profile_back() {
        let mut dnd = AutomaticDnd::new(FakeQuietHours::at(PROFILE_UNRESTRICTED));
        dnd.enable().unwrap();

        assert_eq!(dnd.restore(), Ok(()));
        assert_eq!(dnd.api.profile, PROFILE_UNRESTRICTED);
        assert!(dnd.recovery().is_none());
    }

    #[test]
    fn restore_does_not_overwrite_a_profile_the_user_changed() {
        let mut dnd = AutomaticDnd::new(FakeQuietHours::at(PROFILE_UNRESTRICTED));
        dnd.enable().unwrap();
        dnd.api.profile = PROFILE_ALARMS_ONLY.to_owned();

        assert_eq!(dnd.restore(), Ok(()));
        assert_eq!(dnd.api.profile, PROFILE_ALARMS_ONLY);
        assert!(dnd.recovery().is_none());
        assert_eq!(dnd.api.writes, vec![PROFILE_PRIORITY_ONLY.to_owned()]);
    }

    #[test]
    fn ignored_restore_keeps_the_record_for_a_retry() {
        let mut dnd = AutomaticDnd::new(FakeQuietHours::at(PROFILE_UNRESTRICTED));
        dnd.enable().unwrap();
        dnd.api.ignore_writes = true;

        assert_eq!(dnd.restore(), Err(DndError::Failed));
        assert!(dnd.recovery().is_some());

        dnd.api.ignore_writes = false;
        assert_eq!(dnd.restore(), Ok(()));
        assert!(dnd.recovery().is_none());
        assert_eq!(dnd.api.profile, PROFILE_UNRESTRICTED);
    }

    #[test]
    fn pending_recovery_is_undone_on_the_next_start() {
        let recovery = DndRecovery {
            previous_profile: PROFILE_UNRESTRICTED.to_owned(),
            applied_profile: PROFILE_PRIORITY_ONLY.to_owned(),
        };
        let mut dnd =
            AutomaticDnd::with_recovery(FakeQuietHours::at(PROFILE_PRIORITY_ONLY), Some(recovery));

        assert_eq!(dnd.recover(), Ok(()));
        assert_eq!(dnd.api.profile, PROFILE_UNRESTRICTED);
        assert!(dnd.recovery().is_none());
    }

    #[test]
    fn session_round_trip_restores_after_a_focus_block() {
        let api = FakeQuietHours::at(PROFILE_UNRESTRICTED);
        let mut session = DndSession::new(AutomaticDnd::new(api));

        assert_eq!(session.begin_focus(), Ok(DndBegin::Enabled));
        assert!(session.changed_by_app());
        assert!(!session.needs_manual_reminder());

        assert_eq!(session.end_focus(), Ok(()));
        assert!(!session.changed_by_app());
        assert_eq!(session.controller.api.profile, PROFILE_UNRESTRICTED);
    }
}
