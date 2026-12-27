use serde::{Deserialize, Serialize};

use crate::dnd::DndError;

/// The three per-app notification switches that can let an app interrupt a
/// Windows focus session. `show_in_action_center` and lock-screen flags are
/// left alone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppNotificationState {
    pub enabled: u32,
    pub show_banner: u32,
    pub allow_urgent: u32,
}

impl AppNotificationState {
    pub const SILENT: Self = Self {
        enabled: 0,
        show_banner: 0,
        allow_urgent: 0,
    };

    pub fn is_silent(self) -> bool {
        self == Self::SILENT
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppRecoveryEntry {
    pub aumid: String,
    pub previous: AppNotificationState,
}

/// Values that must be restored for protected apps after a focus session,
/// including one interrupted by a crash.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppProtectionRecovery {
    #[serde(default)]
    pub apps: Vec<AppRecoveryEntry>,
}

impl AppProtectionRecovery {
    pub fn is_empty(&self) -> bool {
        self.apps.is_empty()
    }
}

/// Per-app notification backend, implemented by the Windows notification COM
/// controller and by a fake in tests.
pub trait AppNotificationApi {
    fn read_app(&mut self, aumid: &str) -> Result<AppNotificationState, DndError>;
    fn write_app(&mut self, aumid: &str, state: AppNotificationState) -> Result<(), DndError>;
}

/// Temporarily silence the target apps while focus is running.
///
/// Only fields that are still zero at restore time are put back; a field the
/// user turned back on during the session is left alone.
pub struct AppNotifications<A: AppNotificationApi> {
    api: A,
    app_ids: Vec<String>,
    recovery: AppProtectionRecovery,
}

impl<A: AppNotificationApi> AppNotifications<A> {
    pub fn new(api: A, app_ids: Vec<String>) -> Self {
        Self {
            api,
            app_ids,
            recovery: AppProtectionRecovery::default(),
        }
    }

    pub fn with_recovery(api: A, app_ids: Vec<String>, recovery: AppProtectionRecovery) -> Self {
        Self {
            api,
            app_ids,
            recovery,
        }
    }

    pub fn recovery(&self) -> &AppProtectionRecovery {
        &self.recovery
    }

    pub fn api(&self) -> &A {
        &self.api
    }

    pub fn begin(&mut self) -> Result<(), DndError> {
        let mut outcome = Ok(());
        for aumid in self.app_ids.clone() {
            if let Err(error) = self.begin_one(&aumid) {
                outcome = Err(error);
            }
        }
        outcome
    }

    fn begin_one(&mut self, aumid: &str) -> Result<(), DndError> {
        let current = self.api.read_app(aumid)?;
        if current.is_silent() {
            return Ok(());
        }
        if !self.recovery.apps.iter().any(|entry| entry.aumid == aumid) {
            self.recovery.apps.push(AppRecoveryEntry {
                aumid: aumid.to_owned(),
                previous: current,
            });
        }
        self.api.write_app(aumid, AppNotificationState::SILENT)
    }

    pub fn end(&mut self) -> Result<(), DndError> {
        let mut outcome = Ok(());
        for aumid in self.recovery_app_ids() {
            if let Err(error) = self.end_one(&aumid) {
                outcome = Err(error);
            }
        }
        outcome
    }

    fn recovery_app_ids(&self) -> Vec<String> {
        self.recovery
            .apps
            .iter()
            .map(|entry| entry.aumid.clone())
            .collect()
    }

    fn end_one(&mut self, aumid: &str) -> Result<(), DndError> {
        let Some(index) = self
            .recovery
            .apps
            .iter()
            .position(|entry| entry.aumid == aumid)
        else {
            return Ok(());
        };
        let previous = self.recovery.apps[index].previous;
        let current = self.api.read_app(aumid)?;
        let mut restore = current;
        if current.enabled == 0 {
            restore.enabled = previous.enabled;
        }
        if current.show_banner == 0 {
            restore.show_banner = previous.show_banner;
        }
        if current.allow_urgent == 0 {
            restore.allow_urgent = previous.allow_urgent;
        }
        if restore != current {
            self.api.write_app(aumid, restore)?;
        }
        self.recovery.apps.retain(|entry| entry.aumid != aumid);
        Ok(())
    }

    pub fn recover(&mut self) -> Result<(), DndError> {
        self.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct FakeApps {
        apps: Vec<(String, AppNotificationState)>,
        writes: Vec<(String, AppNotificationState)>,
        fail_write: Vec<String>,
        fail_read: Vec<String>,
    }

    impl FakeApps {
        fn with(apps: &[(&str, AppNotificationState)]) -> Self {
            Self {
                apps: apps
                    .iter()
                    .map(|(id, state)| ((*id).to_owned(), *state))
                    .collect(),
                ..Self::default()
            }
        }

        fn get(&self, aumid: &str) -> AppNotificationState {
            self.apps
                .iter()
                .find(|(id, _)| id == aumid)
                .map(|(_, state)| *state)
                .unwrap_or_default()
        }

        fn set(&mut self, aumid: &str, state: AppNotificationState) {
            if let Some((_, current)) = self.apps.iter_mut().find(|(id, _)| id == aumid) {
                *current = state;
            } else {
                self.apps.push((aumid.to_owned(), state));
            }
        }
    }

    impl AppNotificationApi for FakeApps {
        fn read_app(&mut self, aumid: &str) -> Result<AppNotificationState, DndError> {
            if self.fail_read.iter().any(|id| id == aumid) {
                return Err(DndError::Failed);
            }
            Ok(self.get(aumid))
        }

        fn write_app(&mut self, aumid: &str, state: AppNotificationState) -> Result<(), DndError> {
            if self.fail_write.iter().any(|id| id == aumid) {
                return Err(DndError::Failed);
            }
            self.writes.push((aumid.to_owned(), state));
            self.set(aumid, state);
            Ok(())
        }
    }

    fn talking() -> AppNotificationState {
        AppNotificationState {
            enabled: 1,
            show_banner: 1,
            allow_urgent: 0,
        }
    }

    const TEAMS: &str = "MSTeams_8wekyb3d8bbwe!MSTeams";
    const WHATSAPP: &str = "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App";

    fn ids() -> Vec<String> {
        vec![TEAMS.to_owned()]
    }

    #[test]
    fn silences_an_app_and_restores_previous_values() {
        let api = FakeApps::with(&[(TEAMS, talking())]);
        let mut apps = AppNotifications::new(api, ids());

        assert_eq!(apps.begin(), Ok(()));
        assert_eq!(apps.api().get(TEAMS), AppNotificationState::SILENT);
        assert_eq!(apps.recovery().apps.len(), 1);
        assert_eq!(apps.recovery().apps[0].previous, talking());

        assert_eq!(apps.end(), Ok(()));
        assert_eq!(apps.api().get(TEAMS), talking());
        assert!(apps.recovery().is_empty());
    }

    #[test]
    fn silences_and_restores_multiple_apps_independently() {
        let api = FakeApps::with(&[(TEAMS, talking()), (WHATSAPP, talking())]);
        let mut apps = AppNotifications::new(api, vec![TEAMS.to_owned(), WHATSAPP.to_owned()]);

        assert_eq!(apps.begin(), Ok(()));
        assert_eq!(apps.api().get(TEAMS), AppNotificationState::SILENT);
        assert_eq!(apps.api().get(WHATSAPP), AppNotificationState::SILENT);
        assert_eq!(apps.recovery().apps.len(), 2);

        assert_eq!(apps.end(), Ok(()));
        assert_eq!(apps.api().get(TEAMS), talking());
        assert_eq!(apps.api().get(WHATSAPP), talking());
        assert!(apps.recovery().is_empty());
    }

    #[test]
    fn an_already_silent_app_is_left_untouched() {
        let api = FakeApps::with(&[(TEAMS, AppNotificationState::SILENT)]);
        let mut apps = AppNotifications::new(api, ids());

        assert_eq!(apps.begin(), Ok(()));
        assert!(apps.api().writes.is_empty());
        assert!(apps.recovery().is_empty());

        assert_eq!(apps.end(), Ok(()));
        assert!(apps.api().writes.is_empty());
    }

    #[test]
    fn restore_leaves_a_field_the_user_turned_back_on() {
        let api = FakeApps::with(&[(TEAMS, talking())]);
        let mut apps = AppNotifications::new(api, ids());
        apps.begin().unwrap();

        // The user re-enabled Teams banners during the session.
        apps.api.set(
            TEAMS,
            AppNotificationState {
                enabled: 0,
                show_banner: 1,
                allow_urgent: 0,
            },
        );
        let writes_before = apps.api.writes.len();
        assert_eq!(apps.end(), Ok(()));
        assert_eq!(
            apps.api().get(TEAMS),
            AppNotificationState {
                enabled: 1,
                show_banner: 1,
                allow_urgent: 0,
            }
        );
        assert_eq!(apps.api.writes.len(), writes_before + 1);
        assert_eq!(
            apps.api.writes.last().unwrap().1,
            AppNotificationState {
                enabled: 1,
                show_banner: 1,
                allow_urgent: 0,
            }
        );
        assert!(apps.recovery().is_empty());
    }

    #[test]
    fn failed_write_keeps_recovery_for_a_retry() {
        let mut api = FakeApps::with(&[(TEAMS, talking())]);
        api.fail_write.push(TEAMS.to_owned());
        let mut apps = AppNotifications::new(api, ids());

        assert_eq!(apps.begin(), Err(DndError::Failed));
        assert_eq!(apps.recovery().apps.len(), 1);
        assert_eq!(apps.api.get(TEAMS), talking());

        apps.api.fail_write.clear();
        assert_eq!(apps.end(), Ok(()));
        assert_eq!(apps.api.get(TEAMS), talking());
        assert!(apps.recovery().is_empty());
    }

    #[test]
    fn failed_restore_keeps_the_record_for_a_retry() {
        let api = FakeApps::with(&[(TEAMS, talking())]);
        let mut apps = AppNotifications::new(api, ids());
        apps.begin().unwrap();

        apps.api.fail_write.push(TEAMS.to_owned());
        assert_eq!(apps.end(), Err(DndError::Failed));
        assert_eq!(apps.api().get(TEAMS), AppNotificationState::SILENT);
        assert_eq!(apps.recovery().apps.len(), 1);

        apps.api.fail_write.clear();
        assert_eq!(apps.end(), Ok(()));
        assert_eq!(apps.api().get(TEAMS), talking());
        assert!(apps.recovery().is_empty());
    }

    #[test]
    fn saved_recovery_is_undone_without_a_new_begin() {
        let recovery = AppProtectionRecovery {
            apps: vec![AppRecoveryEntry {
                aumid: TEAMS.to_owned(),
                previous: talking(),
            }],
        };
        let api = FakeApps::with(&[(TEAMS, AppNotificationState::SILENT)]);
        let mut apps = AppNotifications::with_recovery(api, ids(), recovery);

        assert_eq!(apps.recover(), Ok(()));
        assert_eq!(apps.api().get(TEAMS), talking());
        assert!(apps.recovery().is_empty());
    }

    #[test]
    fn recovery_round_trips_through_json() {
        let recovery = AppProtectionRecovery {
            apps: vec![AppRecoveryEntry {
                aumid: TEAMS.to_owned(),
                previous: talking(),
            }],
        };
        let json = serde_json::to_string(&recovery).unwrap();
        let back: AppProtectionRecovery = serde_json::from_str(&json).unwrap();
        assert_eq!(back, recovery);
    }
}
