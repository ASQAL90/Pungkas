use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Id,
    En,
}

/// Main background artwork. Both styles have light and dark variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundStyle {
    /// Warm paper desk with a soft glow and a faint dot grid.
    #[default]
    Desk,
    /// Navy arc with an amber bloom, taken from the ring in the icon.
    Arc,
}

/// How Pungkas treats Windows Do Not Disturb.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DndMode {
    /// Show a reminder and open the Settings page. Never changes Windows.
    Manual,
    /// Use the undocumented quiet-hours COM API while a focus timer runs.
    #[default]
    Automatic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub background: BackgroundStyle,
    pub opacity_percent: u8,
    pub language: Language,
    pub dnd_mode: DndMode,
    pub sound_enabled: bool,
    pub toast_enabled: bool,
    pub hotkey: String,
    /// The X button hides the window while the tray icon keeps the app alive.
    /// When off, X exits.
    pub close_to_tray: bool,
    /// Open Pungkas at sign-in through the per-user Run key. On by default.
    pub start_with_windows: bool,
    /// Check GitHub at launch and every 24 hours while the app runs.
    pub auto_check_updates: bool,
    /// A release the user asked to skip. A newer version notifies again.
    pub ignored_update: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            background: BackgroundStyle::Desk,
            opacity_percent: 100,
            language: Language::Id,
            dnd_mode: DndMode::Automatic,
            sound_enabled: true,
            toast_enabled: true,
            hotkey: "Ctrl+Alt+F".to_owned(),
            close_to_tray: true,
            start_with_windows: true,
            auto_check_updates: true,
            ignored_update: None,
        }
    }
}

impl Settings {
    pub fn set_opacity(&mut self, percent: u8) {
        self.opacity_percent = percent.clamp(60, 100);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_spec() {
        let settings = Settings::default();
        assert_eq!(settings.theme, Theme::System);
        assert_eq!(settings.background, BackgroundStyle::Desk);
        assert_eq!(settings.language, Language::Id);
        assert_eq!(settings.opacity_percent, 100);
        assert_eq!(settings.dnd_mode, DndMode::Automatic);
        assert!(settings.close_to_tray);
        assert!(settings.start_with_windows);
        assert!(settings.auto_check_updates);
        assert!(settings.ignored_update.is_none());
    }

    #[test]
    fn old_settings_default_to_close_to_tray() {
        let settings: Settings = serde_json::from_str(r#"{"language":"en"}"#).unwrap();
        assert!(settings.close_to_tray);
        assert_eq!(settings.language, Language::En);
        assert_eq!(settings.dnd_mode, DndMode::Automatic);
        assert!(settings.start_with_windows);
        assert!(settings.auto_check_updates);
        assert!(settings.ignored_update.is_none());
    }

    #[test]
    fn ignored_update_is_saved_explicitly() {
        let settings = Settings {
            auto_check_updates: false,
            ignored_update: Some("0.2.0".to_owned()),
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert!(!back.auto_check_updates);
        assert_eq!(back.ignored_update.as_deref(), Some("0.2.0"));
    }

    #[test]
    fn opacity_is_clamped() {
        let mut settings = Settings::default();
        settings.set_opacity(10);
        assert_eq!(settings.opacity_percent, 60);
        settings.set_opacity(250);
        assert_eq!(settings.opacity_percent, 100);
        settings.set_opacity(75);
        assert_eq!(settings.opacity_percent, 75);
    }

    #[test]
    fn startup_choice_is_saved_explicitly() {
        let settings = Settings {
            start_with_windows: false,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert!(!back.start_with_windows);
    }

    #[test]
    fn settings_round_trip_through_json() {
        let settings = Settings {
            theme: Theme::Dark,
            language: Language::En,
            dnd_mode: DndMode::Automatic,
            ..Settings::default()
        };

        let json = serde_json::to_string(&settings).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back, settings);
    }
}
