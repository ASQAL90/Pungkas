//! Domain logic for Pungkas.
//!
//! This crate is pure Rust: no GUI, no Win32, no filesystem, no network.
//! Time is injected through [`Clock`] so timer behavior can be tested
//! deterministically.

#![forbid(unsafe_code)]

pub mod app_notifications;
pub mod board;
pub mod clock;
pub mod dnd;
pub mod focus;
pub mod history;
pub mod session;
pub mod settings;
pub mod timer;

pub use app_notifications::{
    AppNotificationApi, AppNotificationState, AppNotifications, AppProtectionRecovery,
    AppRecoveryEntry,
};
pub use board::{
    truncate_title, Board, CompletedTask, Quadrant, Slot, MAX_TITLE_CHARS, SLOT_COUNT,
};
pub use clock::{Clock, ManualClock, SystemClock};
pub use dnd::{
    AutomaticDnd, DndBegin, DndCapability, DndController, DndError, DndRecovery, DndSession,
    ManualDnd, QuietHoursApi, PROFILE_ALARMS_ONLY, PROFILE_PRIORITY_ONLY, PROFILE_UNRESTRICTED,
};
pub use focus::{FocusToggle, FocusToggleApi, FocusToggleRecovery, FocusToggles, ToggleRecovery};
pub use history::{
    local_day, local_stamp, to_csv, to_text, History, HistoryEntry, TextLabels, MAX_HISTORY,
};
pub use session::{
    BreakOffer, BreakSession, FinishTracker, ReviewDialog, ReviewStage, LONG_BREAK_AFTER,
    LONG_BREAK_CHOICES, SHORT_BREAK_MINUTES,
};
pub use settings::{BackgroundStyle, DndMode, Language, Settings, Theme};
pub use timer::{clamp_minutes, is_valid_minutes, TimerState, DEFAULT_MINUTES, DURATIONS};
