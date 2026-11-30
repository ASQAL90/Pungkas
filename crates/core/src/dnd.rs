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
//! A future Windows-only controller can implement [`DndController`] with the
//! undocumented `QuietHoursSettings` COM API or with a Microsoft-approved
//! `FocusSessionManager` LAF token. [`DndSession`] already keeps the restore
//! bookkeeping needed for that.

use thiserror::Error;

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

    pub fn changed_by_app(&self) -> bool {
        self.changed_by_app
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
    fn manual_controller_rejects_enable_directly() {
        let mut manual = ManualDnd;
        assert_eq!(manual.enable(), Err(DndError::ManualRequired));
        assert_eq!(manual.restore(), Ok(()));
    }
}
