//! Small JSON store in `%APPDATA%\Pungkas\`.
//!
//! Writes go to a temporary file, are flushed to disk, and are then renamed, so
//! a crash in the middle of a save cannot leave a half-written settings file.
//! Damaged or oversized files are moved aside with a `.corrupt-<timestamp>`
//! suffix instead of being silently overwritten; the app falls back to defaults
//! for the current launch and leaves the original bytes available for recovery.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use pungkas_core::{
    AppProtectionRecovery, Board, DndRecovery, FocusToggleRecovery, History, Settings,
};

const SETTINGS_FILE: &str = "settings.json";
const RECOVERY_FILE: &str = "dnd-recovery.json";
const FOCUS_RECOVERY_FILE: &str = "focus-recovery.json";
const APPS_RECOVERY_FILE: &str = "apps-recovery.json";
const HISTORY_FILE: &str = "history.json";
const BOARD_FILE: &str = "board.json";
/// Large enough for 5000 history entries, small enough to stop a runaway file.
const MAX_STATE_BYTES: u64 = 8 * 1024 * 1024;
/// Recovery and pending files never need more than this.
const MAX_SMALL_STATE_BYTES: u64 = 1024 * 1024;
const MAX_LOG_BYTES: u64 = 256 * 1024;

/// Everything the app persists between runs.
#[derive(Debug, Default, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// Use `%APPDATA%\Pungkas`, or a local folder when the variable is absent.
    pub fn default_location() -> Self {
        let dir = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Pungkas");
        Self::at(dir)
    }

    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn load_settings(&self) -> Settings {
        read_json(&self.dir.join(SETTINGS_FILE), MAX_STATE_BYTES).unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &Settings) -> io::Result<()> {
        write_json(&self.dir.join(SETTINGS_FILE), settings)
    }

    /// Pending DND change from a run that did not finish cleaning up.
    pub fn load_recovery(&self) -> Option<DndRecovery> {
        read_json(&self.dir.join(RECOVERY_FILE), MAX_SMALL_STATE_BYTES)
    }

    pub fn save_recovery(&self, recovery: &DndRecovery) -> io::Result<()> {
        write_json(&self.dir.join(RECOVERY_FILE), recovery)
    }

    /// Completed tasks, newest last. A missing or damaged file is an empty
    /// history, not a startup failure. Valid entries are normalised before the
    /// UI sees them.
    pub fn load_history(&self) -> History {
        let mut history: History =
            read_json(&self.dir.join(HISTORY_FILE), MAX_STATE_BYTES).unwrap_or_default();
        history.normalize();
        history
    }

    pub fn save_history(&self, history: &History) -> io::Result<()> {
        write_json(&self.dir.join(HISTORY_FILE), history)
    }

    /// Eight task slots, their timer state, and the active slot. A missing or
    /// damaged file is an empty board, not a startup failure.
    pub fn load_board(&self) -> Board {
        read_json(&self.dir.join(BOARD_FILE), MAX_STATE_BYTES).unwrap_or_default()
    }

    pub fn save_board(&self, board: &Board) -> io::Result<()> {
        write_json(&self.dir.join(BOARD_FILE), board)
    }

    pub fn clear_recovery(&self) -> io::Result<()> {
        remove_file_if_exists(&self.dir.join(RECOVERY_FILE))
    }

    /// Notification, badge, and flashing tweaks from a run that did not
    /// finish restoring them.
    pub fn load_focus_recovery(&self) -> Option<FocusToggleRecovery> {
        read_json(&self.dir.join(FOCUS_RECOVERY_FILE), MAX_SMALL_STATE_BYTES)
    }

    pub fn save_focus_recovery(&self, recovery: &FocusToggleRecovery) -> io::Result<()> {
        write_json(&self.dir.join(FOCUS_RECOVERY_FILE), recovery)
    }

    pub fn clear_focus_recovery(&self) -> io::Result<()> {
        remove_file_if_exists(&self.dir.join(FOCUS_RECOVERY_FILE))
    }

    /// Per-app notification settings that still need restoring.
    pub fn load_apps_recovery(&self) -> Option<AppProtectionRecovery> {
        read_json(&self.dir.join(APPS_RECOVERY_FILE), MAX_SMALL_STATE_BYTES)
    }

    pub fn save_apps_recovery(&self, recovery: &AppProtectionRecovery) -> io::Result<()> {
        write_json(&self.dir.join(APPS_RECOVERY_FILE), recovery)
    }

    pub fn clear_apps_recovery(&self) -> io::Result<()> {
        remove_file_if_exists(&self.dir.join(APPS_RECOVERY_FILE))
    }

    /// Remove temporary downloads and diagnostic logs. Settings, board,
    /// history, the DND recovery note, and quarantined files are kept: they
    /// are user state, not cache. An update that is already staged is also
    /// treated as state, and the caller blocks this action while it is ready.
    pub fn clear_cache(&self) -> io::Result<()> {
        let mut first_error = None;
        let mut remember = |result: io::Result<()>| {
            if first_error.is_none() {
                if let Err(error) = result {
                    first_error = Some(error);
                }
            }
        };

        remember(remove_dir_if_exists(&self.dir.join("update")));
        for name in ["storage.log", "storage.log.old", "dnd.log", "dnd.log.1"] {
            remember(remove_file_if_exists(&self.dir.join(name)));
        }

        // A crash during an atomic write can leave a `.tmp` beside the state
        // files. Those are safe to drop; the next save recreates them.
        match fs::read_dir(&self.dir) {
            Ok(entries) => {
                for entry in entries.flatten() {
                    let path = entry.path();
                    // Focus recovery is written by the worker thread, so its
                    // temporary files may be in use while settings is open.
                    let recovery_temp = matches!(
                        path.file_name().and_then(|name| name.to_str()),
                        Some("dnd-recovery.tmp" | "focus-recovery.tmp" | "apps-recovery.tmp")
                    );
                    if !recovery_temp
                        && path.extension().and_then(|ext| ext.to_str()) == Some("tmp")
                    {
                        remember(remove_file_if_exists(&path));
                    }
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => remember(Err(error)),
        }

        first_error.map_or(Ok(()), Err)
    }
}

fn remove_file_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn remove_dir_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path, max_bytes: u64) -> Option<T> {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            note(&format!("cannot read {}: {error}", path.display()));
            return None;
        }
    };
    if !metadata.is_file() {
        note(&format!("{} is not a regular file", path.display()));
        return None;
    }
    if metadata.len() > max_bytes {
        quarantine(path, "file is larger than the state limit");
        return None;
    }

    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::InvalidData => {
            quarantine(path, "file is not valid UTF-8");
            return None;
        }
        Err(error) => {
            note(&format!("cannot read {}: {error}", path.display()));
            return None;
        }
    };
    match serde_json::from_str(&text) {
        Ok(value) => Some(value),
        Err(error) => {
            quarantine(path, &format!("invalid JSON: {error}"));
            None
        }
    }
}

fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> io::Result<()> {
    write_json_inner(path, value).inspect_err(|error| {
        note(&format!("cannot write {}: {error}", path.display()));
    })
}

fn write_json_inner<T: serde::Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let body = serde_json::to_vec_pretty(value)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let temp = path.with_extension("tmp");
    let mut file = fs::File::create(&temp)?;
    file.write_all(&body)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temp, path)
}

/// Move a damaged file aside so the next save cannot destroy the only copy.
fn quarantine(path: &Path, reason: &str) {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("state");
    let target = path.with_file_name(format!("{name}.corrupt-{stamp}-{}", std::process::id()));
    match fs::rename(path, &target) {
        Ok(()) => note(&format!(
            "quarantined {} as {} ({reason})",
            path.display(),
            target.display()
        )),
        Err(error) => note(&format!(
            "could not quarantine {} ({reason}): {error}",
            path.display()
        )),
    }
}

/// Append a line to `storage.log`, rotating once at the cap.
fn note(message: &str) {
    let Some(base) = std::env::var_os("APPDATA") else {
        return;
    };
    let dir = PathBuf::from(base).join("Pungkas");
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("storage.log");
    if fs::metadata(&path).is_ok_and(|metadata| metadata.len() >= MAX_LOG_BYTES) {
        let old = dir.join("storage.log.old");
        let _ = fs::remove_file(&old);
        let _ = fs::rename(&path, old);
    }
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{message}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pungkas_core::{DndMode, Language, Theme};

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pungkas-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn missing_files_fall_back_to_defaults() {
        let store = Store::at(temp_dir("missing"));

        assert_eq!(store.load_settings(), Settings::default());
        assert!(store.load_recovery().is_none());
        assert!(store.load_history().is_empty());
        assert_eq!(store.load_board(), Board::default());
    }

    #[test]
    fn settings_round_trip() {
        let store = Store::at(temp_dir("settings"));
        let settings = Settings {
            theme: Theme::Dark,
            language: Language::En,
            dnd_mode: DndMode::Automatic,
            ..Settings::default()
        };

        store.save_settings(&settings).unwrap();
        assert_eq!(store.load_settings(), settings);
        assert!(!store.dir().join("settings.tmp").exists());
    }

    #[test]
    fn history_round_trip() {
        use pungkas_core::HistoryEntry;

        let store = Store::at(temp_dir("history"));
        let mut history = History::default();
        history.push(HistoryEntry {
            completed_at_unix_ms: 1_700_000_000_000,
            title: "Tulis proposal".to_owned(),
            planned_minutes: 30,
            focused_minutes: 27,
        });

        store.save_history(&history).unwrap();
        assert_eq!(store.load_history(), history);
        assert!(store.load_history().latest().is_some());
    }

    #[test]
    fn board_round_trip_keeps_titles_and_timer_state() {
        let store = Store::at(temp_dir("board"));
        let mut board = Board::default();
        board.set_title(0, "Tulis proposal");
        board.set_minutes(0, 45);
        board.start(0, 1_700_000_000_000);

        store.save_board(&board).unwrap();
        let back = store.load_board();
        assert_eq!(back, board);
        assert_eq!(back.active_slot, Some(0));
        assert!(back.slots[0].timer.is_running());
        assert!(!store.dir().join("board.tmp").exists());
    }

    #[test]
    fn damaged_json_is_quarantined_not_overwritten() {
        let store = Store::at(temp_dir("damaged"));
        fs::create_dir_all(store.dir()).unwrap();
        fs::write(store.dir().join(SETTINGS_FILE), "{ not json").unwrap();

        assert_eq!(store.load_settings(), Settings::default());
        assert!(!store.dir().join(SETTINGS_FILE).exists());
        let quarantined = fs::read_dir(store.dir())
            .unwrap()
            .filter_map(Result::ok)
            .find(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("settings.json.corrupt-")
            })
            .expect("damaged file should be moved aside");
        assert_eq!(
            fs::read_to_string(quarantined.path()).unwrap(),
            "{ not json"
        );
    }

    #[test]
    fn invalid_utf8_is_quarantined() {
        let store = Store::at(temp_dir("invalid-utf8"));
        fs::create_dir_all(store.dir()).unwrap();
        let path = store.dir().join(SETTINGS_FILE);
        fs::write(&path, [0xff, 0xfe, 0x00, 0x01]).unwrap();

        assert_eq!(store.load_settings(), Settings::default());
        assert!(!path.exists());
        assert!(fs::read_dir(store.dir()).unwrap().any(|entry| {
            entry.is_ok_and(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("settings.json.corrupt-")
            })
        }));
    }

    #[test]
    fn oversized_json_is_rejected_before_reading() {
        let store = Store::at(temp_dir("oversized"));
        fs::create_dir_all(store.dir()).unwrap();
        let path = store.dir().join(SETTINGS_FILE);
        fs::write(&path, r#"{"language":"en"}"#).unwrap();

        let value: Option<Settings> = read_json(&path, 4);
        assert!(value.is_none());
        assert!(!path.exists());
    }

    #[test]
    fn history_is_normalized_when_loaded() {
        use pungkas_core::HistoryEntry;

        let store = Store::at(temp_dir("normalize-history"));
        fs::create_dir_all(store.dir()).unwrap();
        let mut history = History::default();
        history.entries.push(HistoryEntry {
            completed_at_unix_ms: 1_700_000_000_000,
            title: format!("{}\nbaris", "x".repeat(80)),
            planned_minutes: 999,
            focused_minutes: 999,
        });
        fs::write(
            store.dir().join(HISTORY_FILE),
            serde_json::to_vec(&history).unwrap(),
        )
        .unwrap();

        let loaded = store.load_history();
        let entry = loaded.latest().unwrap();
        assert_eq!(entry.title.chars().count(), 60);
        assert!(!entry.title.contains('\n'));
        assert_eq!(entry.planned_minutes, 120);
        assert_eq!(entry.focused_minutes, 120);
    }

    #[test]
    fn recovery_round_trip_and_clear() {
        let store = Store::at(temp_dir("recovery"));
        let recovery = DndRecovery {
            previous_profile: "Microsoft.QuietHoursProfile.Unrestricted".to_owned(),
            applied_profile: "Microsoft.QuietHoursProfile.PriorityOnly".to_owned(),
        };

        store.save_recovery(&recovery).unwrap();
        assert_eq!(store.load_recovery(), Some(recovery));

        store.clear_recovery().unwrap();
        assert!(store.load_recovery().is_none());
        // Clearing twice is fine.
        store.clear_recovery().unwrap();
    }

    #[test]
    fn focus_recovery_round_trip_and_clear() {
        use pungkas_core::{FocusToggleRecovery, ToggleRecovery};

        let store = Store::at(temp_dir("focus-recovery"));
        let recovery = FocusToggleRecovery {
            notifications: Some(ToggleRecovery { previous: Some(1) }),
            taskbar_badges: None,
            taskbar_flashing: Some(ToggleRecovery { previous: None }),
        };

        store.save_focus_recovery(&recovery).unwrap();
        assert_eq!(store.load_focus_recovery(), Some(recovery));

        store.clear_focus_recovery().unwrap();
        assert!(store.load_focus_recovery().is_none());
        // Clearing twice is fine.
        store.clear_focus_recovery().unwrap();
    }

    #[test]
    fn apps_recovery_round_trip_and_clear() {
        use pungkas_core::{AppNotificationState, AppRecoveryEntry};

        let store = Store::at(temp_dir("apps-recovery"));
        let recovery = AppProtectionRecovery {
            apps: vec![AppRecoveryEntry {
                aumid: "MSTeams_8wekyb3d8bbwe!MSTeams".to_owned(),
                previous: AppNotificationState {
                    enabled: 1,
                    show_banner: 1,
                    allow_urgent: 0,
                },
            }],
        };

        store.save_apps_recovery(&recovery).unwrap();
        assert_eq!(store.load_apps_recovery(), Some(recovery));

        store.clear_apps_recovery().unwrap();
        assert!(store.load_apps_recovery().is_none());
        store.clear_apps_recovery().unwrap();
    }

    #[test]
    fn clear_cache_removes_logs_and_staging_but_keeps_state() {
        let store = Store::at(temp_dir("clear-cache"));
        let update = store.dir().join("update").join("x64");
        fs::create_dir_all(&update).unwrap();
        fs::write(update.join("pending.json"), "{}").unwrap();
        for name in ["storage.log", "storage.log.old", "dnd.log", "dnd.log.1"] {
            fs::write(store.dir().join(name), "line").unwrap();
        }
        fs::write(store.dir().join("settings.tmp"), "{}").unwrap();
        for name in [
            "dnd-recovery.tmp",
            "focus-recovery.tmp",
            "apps-recovery.tmp",
        ] {
            fs::write(store.dir().join(name), "{}").unwrap();
        }
        for name in [
            SETTINGS_FILE,
            BOARD_FILE,
            HISTORY_FILE,
            RECOVERY_FILE,
            FOCUS_RECOVERY_FILE,
            APPS_RECOVERY_FILE,
            "board.json.corrupt-123-45",
        ] {
            fs::write(store.dir().join(name), "{}").unwrap();
        }

        store.clear_cache().unwrap();

        assert!(!store.dir().join("update").exists());
        for name in ["storage.log", "storage.log.old", "dnd.log", "dnd.log.1"] {
            assert!(!store.dir().join(name).exists(), "{name} should be gone");
        }
        assert!(!store.dir().join("settings.tmp").exists());
        // The focus worker writes recovery files while the window is open.
        for name in [
            "dnd-recovery.tmp",
            "focus-recovery.tmp",
            "apps-recovery.tmp",
        ] {
            assert!(store.dir().join(name).exists(), "{name} may be in use");
        }
        for name in [
            SETTINGS_FILE,
            BOARD_FILE,
            HISTORY_FILE,
            RECOVERY_FILE,
            FOCUS_RECOVERY_FILE,
            APPS_RECOVERY_FILE,
            "board.json.corrupt-123-45",
        ] {
            assert!(store.dir().join(name).exists(), "{name} should be kept");
        }

        // Clearing an already empty cache is fine.
        store.clear_cache().unwrap();

        // A missing data folder is already clean, not an error.
        let missing = Store::at(temp_dir("clear-cache-missing"));
        assert!(!missing.dir().exists());
        missing.clear_cache().unwrap();
    }

    #[test]
    fn settings_without_dnd_mode_default_to_automatic() {
        let store = Store::at(temp_dir("legacy"));
        fs::create_dir_all(store.dir()).unwrap();
        fs::write(
            store.dir().join(SETTINGS_FILE),
            r#"{"theme":"dark","language":"en","opacity_percent":80}"#,
        )
        .unwrap();

        let settings = store.load_settings();
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.dnd_mode, DndMode::Automatic);
        assert!(settings.start_with_windows);
    }
}
