use crate::dnd::DndError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusToggle {
    Notifications,
    TaskbarBadges,
    TaskbarFlashing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToggleRecovery {
    pub previous: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusToggleRecovery {
    pub notifications: Option<ToggleRecovery>,
    pub taskbar_badges: Option<ToggleRecovery>,
    pub taskbar_flashing: Option<ToggleRecovery>,
}

impl FocusToggleRecovery {
    pub fn is_empty(&self) -> bool {
        self.notifications.is_none()
            && self.taskbar_badges.is_none()
            && self.taskbar_flashing.is_none()
    }

    fn get(&self, toggle: FocusToggle) -> Option<ToggleRecovery> {
        match toggle {
            FocusToggle::Notifications => self.notifications,
            FocusToggle::TaskbarBadges => self.taskbar_badges,
            FocusToggle::TaskbarFlashing => self.taskbar_flashing,
        }
    }

    fn set(&mut self, toggle: FocusToggle, recovery: Option<ToggleRecovery>) {
        match toggle {
            FocusToggle::Notifications => self.notifications = recovery,
            FocusToggle::TaskbarBadges => self.taskbar_badges = recovery,
            FocusToggle::TaskbarFlashing => self.taskbar_flashing = recovery,
        }
    }
}

const ALL_TOGGLES: [FocusToggle; 3] = [
    FocusToggle::Notifications,
    FocusToggle::TaskbarBadges,
    FocusToggle::TaskbarFlashing,
];

pub trait FocusToggleApi {
    fn read(&mut self, toggle: FocusToggle) -> Result<Option<u32>, DndError>;
    fn write(&mut self, toggle: FocusToggle, value: u32) -> Result<(), DndError>;
    fn delete(&mut self, toggle: FocusToggle) -> Result<(), DndError>;
}

pub struct FocusToggles<A: FocusToggleApi> {
    api: A,
    recovery: FocusToggleRecovery,
}

impl<A: FocusToggleApi> FocusToggles<A> {
    pub fn new(api: A) -> Self {
        Self {
            api,
            recovery: FocusToggleRecovery::default(),
        }
    }

    pub fn with_recovery(api: A, recovery: FocusToggleRecovery) -> Self {
        Self { api, recovery }
    }

    pub fn recovery(&self) -> &FocusToggleRecovery {
        &self.recovery
    }

    pub fn api(&self) -> &A {
        &self.api
    }

    pub fn begin(&mut self) -> Result<(), DndError> {
        let mut outcome = Ok(());
        for toggle in ALL_TOGGLES {
            if let Err(error) = self.begin_one(toggle) {
                outcome = Err(error);
            }
        }
        outcome
    }

    fn begin_one(&mut self, toggle: FocusToggle) -> Result<(), DndError> {
        let current = self.api.read(toggle)?;
        if current == Some(0) {
            return Ok(());
        }
        if self.recovery.get(toggle).is_none() {
            self.recovery
                .set(toggle, Some(ToggleRecovery { previous: current }));
        }
        self.api.write(toggle, 0)
    }

    pub fn end(&mut self) -> Result<(), DndError> {
        let mut outcome = Ok(());
        for toggle in ALL_TOGGLES {
            if let Err(error) = self.end_one(toggle) {
                outcome = Err(error);
            }
        }
        outcome
    }

    fn end_one(&mut self, toggle: FocusToggle) -> Result<(), DndError> {
        let Some(entry) = self.recovery.get(toggle) else {
            return Ok(());
        };
        let current = self.api.read(toggle)?;
        if current != Some(0) {
            // Someone else changed the setting during the session. Their
            // choice wins and there is nothing left to restore.
            self.recovery.set(toggle, None);
            return Ok(());
        }
        let restored = match entry.previous {
            Some(previous) => self.api.write(toggle, previous),
            None => self.api.delete(toggle),
        };
        restored?;
        self.recovery.set(toggle, None);
        Ok(())
    }

    pub fn recover(&mut self) -> Result<(), DndError> {
        self.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(toggle: FocusToggle) -> usize {
        match toggle {
            FocusToggle::Notifications => 0,
            FocusToggle::TaskbarBadges => 1,
            FocusToggle::TaskbarFlashing => 2,
        }
    }

    #[derive(Debug, Default)]
    struct FakeToggles {
        values: [Option<u32>; 3],
        writes: Vec<(FocusToggle, u32)>,
        deletes: Vec<FocusToggle>,
        fail_read: [bool; 3],
        fail_write: [bool; 3],
    }

    impl FocusToggleApi for FakeToggles {
        fn read(&mut self, toggle: FocusToggle) -> Result<Option<u32>, DndError> {
            let slot = index(toggle);
            if self.fail_read[slot] {
                return Err(DndError::Failed);
            }
            Ok(self.values[slot])
        }

        fn write(&mut self, toggle: FocusToggle, value: u32) -> Result<(), DndError> {
            let slot = index(toggle);
            if self.fail_write[slot] {
                return Err(DndError::Failed);
            }
            self.writes.push((toggle, value));
            self.values[slot] = Some(value);
            Ok(())
        }

        fn delete(&mut self, toggle: FocusToggle) -> Result<(), DndError> {
            let slot = index(toggle);
            if self.fail_write[slot] {
                return Err(DndError::Failed);
            }
            self.deletes.push(toggle);
            self.values[slot] = None;
            Ok(())
        }
    }

    fn enabled() -> FakeToggles {
        FakeToggles {
            values: [Some(1), Some(1), Some(1)],
            ..FakeToggles::default()
        }
    }

    #[test]
    fn hides_enabled_settings_and_restores_their_previous_values() {
        let mut toggles = FocusToggles::new(enabled());

        assert_eq!(toggles.begin(), Ok(()));
        assert_eq!(toggles.api.values, [Some(0), Some(0), Some(0)]);
        assert_eq!(
            toggles.recovery(),
            &FocusToggleRecovery {
                notifications: Some(ToggleRecovery { previous: Some(1) }),
                taskbar_badges: Some(ToggleRecovery { previous: Some(1) }),
                taskbar_flashing: Some(ToggleRecovery { previous: Some(1) }),
            }
        );

        assert_eq!(toggles.end(), Ok(()));
        assert_eq!(toggles.api.values, [Some(1), Some(1), Some(1)]);
        assert!(toggles.recovery().is_empty());
    }

    #[test]
    fn absent_values_are_defaults_on_and_are_deleted_again_on_restore() {
        let mut toggles = FocusToggles::new(FakeToggles {
            values: [None, None, None],
            ..FakeToggles::default()
        });

        assert_eq!(toggles.begin(), Ok(()));
        assert_eq!(toggles.api.values, [Some(0), Some(0), Some(0)]);
        assert_eq!(
            toggles.recovery().notifications,
            Some(ToggleRecovery { previous: None })
        );

        assert_eq!(toggles.end(), Ok(()));
        assert_eq!(toggles.api.values, [None, None, None]);
        assert_eq!(toggles.api.deletes.len(), 3);
        assert!(toggles.recovery().is_empty());
    }

    #[test]
    fn settings_already_off_are_left_untouched() {
        let mut toggles = FocusToggles::new(FakeToggles {
            values: [Some(0), Some(0), Some(0)],
            ..FakeToggles::default()
        });

        assert_eq!(toggles.begin(), Ok(()));
        assert!(toggles.api.writes.is_empty());
        assert!(toggles.recovery().is_empty());

        assert_eq!(toggles.end(), Ok(()));
        assert!(toggles.api.writes.is_empty());
        assert!(toggles.api.deletes.is_empty());
    }

    #[test]
    fn restore_leaves_a_setting_the_user_turned_back_on() {
        let mut toggles = FocusToggles::new(enabled());
        toggles.begin().unwrap();

        // The user re-enabled badges during the focus session. Their choice wins.
        toggles.api.values[1] = Some(1);
        let writes_before = toggles.api.writes.len();

        assert_eq!(toggles.end(), Ok(()));
        assert_eq!(toggles.api.values[0], Some(1));
        assert_eq!(toggles.api.values[1], Some(1));
        assert_eq!(toggles.api.values[2], Some(1));
        assert_eq!(toggles.api.writes.len(), writes_before + 2);
        assert_eq!(
            toggles.api.writes[writes_before..],
            [
                (FocusToggle::Notifications, 1),
                (FocusToggle::TaskbarFlashing, 1),
            ]
        );
        assert!(toggles.recovery().is_empty());
    }

    #[test]
    fn failed_toggle_write_keeps_its_recovery_and_still_applies_the_others() {
        let mut api = enabled();
        api.fail_write[0] = true;
        let mut toggles = FocusToggles::new(api);

        assert_eq!(toggles.begin(), Err(DndError::Failed));
        assert_eq!(toggles.api.values, [Some(1), Some(0), Some(0)]);
        assert_eq!(
            toggles.recovery().notifications,
            Some(ToggleRecovery { previous: Some(1) })
        );

        toggles.api.fail_write[0] = false;
        assert_eq!(toggles.end(), Ok(()));
        assert_eq!(toggles.api.values, [Some(1), Some(1), Some(1)]);
        assert!(toggles.recovery().is_empty());
    }

    #[test]
    fn failed_restore_keeps_the_record_for_a_retry() {
        let mut toggles = FocusToggles::new(enabled());
        toggles.begin().unwrap();

        toggles.api.fail_write[0] = true;
        assert_eq!(toggles.end(), Err(DndError::Failed));
        assert_eq!(toggles.api.values[0], Some(0));
        assert_eq!(
            toggles.recovery().notifications,
            Some(ToggleRecovery { previous: Some(1) })
        );
        assert!(toggles.recovery().taskbar_badges.is_none());

        toggles.api.fail_write[0] = false;
        assert_eq!(toggles.end(), Ok(()));
        assert_eq!(toggles.api.values, [Some(1), Some(1), Some(1)]);
        assert!(toggles.recovery().is_empty());
    }

    #[test]
    fn saved_recovery_is_undone_without_a_new_begin() {
        let recovery = FocusToggleRecovery {
            notifications: Some(ToggleRecovery { previous: Some(1) }),
            taskbar_badges: None,
            taskbar_flashing: Some(ToggleRecovery { previous: None }),
        };
        let mut toggles = FocusToggles::with_recovery(
            FakeToggles {
                values: [Some(0), Some(1), Some(0)],
                ..FakeToggles::default()
            },
            recovery,
        );

        assert_eq!(toggles.recover(), Ok(()));
        assert_eq!(toggles.api.values, [Some(1), Some(1), None]);
        assert!(toggles.recovery().is_empty());
    }

    #[test]
    fn recovery_round_trips_through_json() {
        let recovery = FocusToggleRecovery {
            notifications: Some(ToggleRecovery { previous: Some(1) }),
            taskbar_badges: Some(ToggleRecovery { previous: None }),
            taskbar_flashing: None,
        };
        let json = serde_json::to_string(&recovery).unwrap();
        let back: FocusToggleRecovery = serde_json::from_str(&json).unwrap();
        assert_eq!(back, recovery);
    }
}
