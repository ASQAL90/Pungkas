//! Platform-independent state for the Pungkas desktop app.
//!
//! The Windows shell in `main.rs` is a thin wrapper around this module, so the
//! review and break flow can be tested on any platform.

pub mod focus_worker;
pub mod session;
pub mod storage;
pub mod teams;
