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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub opacity_percent: u8,
    pub language: Language,
    pub dnd_enabled: bool,
    pub sound_enabled: bool,
    pub toast_enabled: bool,
    pub hotkey: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            opacity_percent: 100,
            language: Language::Id,
            dnd_enabled: false,
            sound_enabled: true,
            toast_enabled: true,
            hotkey: "Ctrl+Alt+F".to_owned(),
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
        assert_eq!(settings.language, Language::Id);
        assert_eq!(settings.opacity_percent, 100);
        assert!(!settings.dnd_enabled);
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
    fn settings_round_trip_through_json() {
        let settings = Settings {
            theme: Theme::Dark,
            language: Language::En,
            dnd_enabled: true,
            ..Settings::default()
        };

        let json = serde_json::to_string(&settings).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back, settings);
    }
}
