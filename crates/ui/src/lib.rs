//! egui views and copy for Pungkas.

#![forbid(unsafe_code)]

pub mod board_view;
pub mod cursor;
pub mod help_view;
pub mod history_view;
pub mod i18n;
pub mod session_view;
pub mod settings_view;
pub mod teams_tutorial_view;
pub mod theme;
pub mod widgets;

pub use i18n::{Lang, Strings};
