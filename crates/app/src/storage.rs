//! Small JSON store in `%APPDATA%\Pungkas\`.
//!
//! Writes go to a temporary file first and are then renamed, so a crash in the
//! middle of a save cannot leave a half-written settings file. A damaged file
//! is ignored instead of blocking startup; the app falls back to defaults.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use pungkas_core::{Board, DndRecovery, History, Settings};

const SETTINGS_FILE: &str = "settings.json";
const RECOVERY_FILE: &str = "dnd-recovery.json";
const HISTORY_FILE: &str = "history.json";
const BOARD_FILE: &str = "board.json";

/// Everything the app persists between runs.
#[derive(Debug, Default)]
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
        read_json(&self.dir.join(SETTINGS_FILE)).unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &Settings) -> io::Result<()> {
        write_json(&self.dir.join(SETTINGS_FILE), settings)
    }

    /// Pending DND change from a run that did not finish cleaning up.
    pub fn load_recovery(&self) -> Option<DndRecovery> {
        read_json(&self.dir.join(RECOVERY_FILE))
    }

    pub fn save_recovery(&self, recovery: &DndRecovery) -> io::Result<()> {
        write_json(&self.dir.join(RECOVERY_FILE), recovery)
    }

    /// Completed tasks, newest last. A missing or damaged file is an empty
    /// history, not a startup failure.
    pub fn load_history(&self) -> History {
        read_json(&self.dir.join(HISTORY_FILE)).unwrap_or_default()
    }

    pub fn save_history(&self, history: &History) -> io::Result<()> {
        write_json(&self.dir.join(HISTORY_FILE), history)
    }

    /// Eight task slots, their timer state, and the active slot. A missing or
    /// damaged file is an empty board, not a startup failure.
    pub fn load_board(&self) -> Board {
        read_json(&self.dir.join(BOARD_FILE)).unwrap_or_default()
    }

    pub fn save_board(&self, board: &Board) -> io::Result<()> {
        write_json(&self.dir.join(BOARD_FILE), board)
    }

    pub fn clear_recovery(&self) -> io::Result<()> {
        match fs::remove_file(self.dir.join(RECOVERY_FILE)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let body = serde_json::to_vec_pretty(value)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let temp = path.with_extension("tmp");
    fs::write(&temp, body)?;
    fs::rename(&temp, path)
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
    fn damaged_json_is_ignored() {
        let store = Store::at(temp_dir("damaged"));
        fs::create_dir_all(store.dir()).unwrap();
        fs::write(store.dir().join(SETTINGS_FILE), "{ not json").unwrap();

        assert_eq!(store.load_settings(), Settings::default());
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
