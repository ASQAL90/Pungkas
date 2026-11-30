use std::cell::Cell;

/// Source of the current time.
///
/// Domain code never calls `Instant::now` or `Utc::now` directly; it asks a
/// clock. That keeps timer tests deterministic and makes sleep/wake jumps
/// easy to simulate.
pub trait Clock {
    /// Current time as milliseconds since the Unix epoch.
    fn now_unix_ms(&self) -> i64;
}

/// Wall clock backed by the operating system.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_unix_ms(&self) -> i64 {
        chrono::Utc::now().timestamp_millis()
    }
}

/// Clock you move by hand. Used by tests and by the UI preview.
#[derive(Debug, Default)]
pub struct ManualClock {
    now_unix_ms: Cell<i64>,
}

impl ManualClock {
    pub fn new(now_unix_ms: i64) -> Self {
        Self {
            now_unix_ms: Cell::new(now_unix_ms),
        }
    }

    pub fn set(&self, now_unix_ms: i64) {
        self.now_unix_ms.set(now_unix_ms);
    }

    pub fn advance(&self, delta_ms: i64) {
        self.now_unix_ms.set(self.now_unix_ms.get() + delta_ms);
    }
}

impl Clock for ManualClock {
    fn now_unix_ms(&self) -> i64 {
        self.now_unix_ms.get()
    }
}
