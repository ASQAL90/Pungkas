use serde::{Deserialize, Serialize};

/// Allowed focus durations, in minutes.
pub const DURATIONS: [u16; 7] = [30, 45, 60, 75, 90, 105, 120];

/// Default focus duration.
pub const DEFAULT_MINUTES: u16 = DURATIONS[0];

/// Timer state for a single slot.
///
/// A running timer stores its end timestamp instead of counting ticks, so the
/// remaining time stays correct after sleep, stalls, or skipped frames.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TimerState {
    Idle {
        remaining_secs: u32,
    },
    Running {
        ends_at_unix_ms: i64,
        total_secs: u32,
    },
    Paused {
        remaining_secs: u32,
    },
    Finished,
}

impl TimerState {
    pub fn idle(minutes: u16) -> Self {
        Self::Idle {
            remaining_secs: minutes_to_secs(minutes),
        }
    }

    pub fn is_running(&self) -> bool {
        matches!(self, Self::Running { .. })
    }

    pub fn is_finished(&self) -> bool {
        matches!(self, Self::Finished)
    }

    /// Remaining time, rounded up to the next whole second.
    pub fn remaining_secs(&self, now_unix_ms: i64) -> u32 {
        match *self {
            Self::Idle { remaining_secs } | Self::Paused { remaining_secs } => remaining_secs,
            Self::Running {
                ends_at_unix_ms, ..
            } => {
                // Clamp to zero: after sleeping past the end the delta is
                // negative, and a cast would wrap it into a huge u32.
                let remaining_ms = ends_at_unix_ms.saturating_sub(now_unix_ms).max(0);
                let secs = remaining_ms.saturating_add(999) / 1000;
                secs.min(i64::from(u32::MAX)) as u32
            }
            Self::Finished => 0,
        }
    }

    /// Start or resume. `total_secs` is the configured session length.
    pub fn start(&mut self, now_unix_ms: i64, total_secs: u32) {
        let remaining = match *self {
            Self::Idle { remaining_secs } | Self::Paused { remaining_secs } => remaining_secs,
            Self::Finished => total_secs,
            Self::Running { .. } => return,
        };

        if remaining == 0 {
            *self = Self::Finished;
            return;
        }

        *self = Self::Running {
            ends_at_unix_ms: now_unix_ms.saturating_add(i64::from(remaining) * 1000),
            total_secs,
        };
    }

    pub fn pause(&mut self, now_unix_ms: i64) {
        if self.is_running() {
            let remaining = self.remaining_secs(now_unix_ms);
            *self = if remaining == 0 {
                Self::Finished
            } else {
                Self::Paused {
                    remaining_secs: remaining,
                }
            };
        }
    }

    pub fn reset(&mut self, total_secs: u32) {
        *self = Self::Idle {
            remaining_secs: total_secs,
        };
    }

    /// Returns `true` exactly once, when a running timer crosses its end.
    pub fn poll(&mut self, now_unix_ms: i64) -> bool {
        if let Self::Running {
            ends_at_unix_ms, ..
        } = *self
        {
            if now_unix_ms >= ends_at_unix_ms {
                *self = Self::Finished;
                return true;
            }
        }
        false
    }

    /// Whole seconds actually spent focusing in this session.
    pub fn focused_secs(&self, now_unix_ms: i64, total_secs: u32) -> u32 {
        match *self {
            Self::Finished => total_secs,
            Self::Idle { .. } => 0,
            Self::Paused { remaining_secs } => total_secs.saturating_sub(remaining_secs),
            Self::Running { .. } => total_secs.saturating_sub(self.remaining_secs(now_unix_ms)),
        }
    }
}

pub fn minutes_to_secs(minutes: u16) -> u32 {
    u32::from(minutes) * 60
}

pub fn is_valid_minutes(minutes: u16) -> bool {
    DURATIONS.contains(&minutes)
}

/// Nearest allowed duration. Used when loading data from disk or older versions.
pub fn clamp_minutes(minutes: u16) -> u16 {
    DURATIONS
        .iter()
        .copied()
        .min_by_key(|d| d.abs_diff(minutes))
        .unwrap_or(DEFAULT_MINUTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: i64 = 1_700_000_000_000;

    #[test]
    fn idle_starts_at_configured_duration() {
        let timer = TimerState::idle(60);
        assert_eq!(timer.remaining_secs(T0), 3600);
        assert!(!timer.is_running());
    }

    #[test]
    fn running_counts_down_from_end_timestamp() {
        let mut timer = TimerState::idle(30);
        timer.start(T0, 1800);
        assert!(timer.is_running());
        assert_eq!(timer.remaining_secs(T0), 1800);
        assert_eq!(timer.remaining_secs(T0 + 60_000), 1740);
        assert_eq!(timer.remaining_secs(T0 + 1_799_000), 1);
    }

    #[test]
    fn pause_keeps_remaining_time() {
        let mut timer = TimerState::idle(30);
        timer.start(T0, 1800);
        timer.pause(T0 + 600_000);
        assert!(!timer.is_running());
        assert_eq!(timer.remaining_secs(T0 + 5_000_000), 1200);
    }

    #[test]
    fn resume_continues_from_paused_remaining() {
        let mut timer = TimerState::idle(30);
        timer.start(T0, 1800);
        timer.pause(T0 + 600_000);
        timer.start(T0 + 900_000, 1800);
        assert_eq!(timer.remaining_secs(T0 + 900_000), 1200);
        assert_eq!(timer.remaining_secs(T0 + 1_200_000), 900);
    }

    #[test]
    fn long_sleep_jump_finishes_without_ticks() {
        let mut timer = TimerState::idle(30);
        timer.start(T0, 1800);
        // PC slept for three hours.
        let woke = T0 + 3 * 60 * 60 * 1000;
        assert_eq!(timer.remaining_secs(woke), 0);
        assert!(timer.poll(woke));
        assert!(timer.is_finished());
        // Polling again does not fire another completion event.
        assert!(!timer.poll(woke + 1_000));
    }

    #[test]
    fn reset_returns_to_idle() {
        let mut timer = TimerState::idle(45);
        timer.start(T0, 2700);
        timer.reset(3600);
        assert_eq!(
            timer,
            TimerState::Idle {
                remaining_secs: 3600
            }
        );
    }

    #[test]
    fn finished_timer_restarts_from_full_duration() {
        let mut timer = TimerState::Finished;
        timer.start(T0, 1800);
        assert_eq!(timer.remaining_secs(T0), 1800);
    }

    #[test]
    fn focused_time_only_counts_elapsed_part() {
        let mut timer = TimerState::idle(60);
        assert_eq!(timer.focused_secs(T0, 3600), 0);
        timer.start(T0, 3600);
        assert_eq!(timer.focused_secs(T0 + 600_000, 3600), 600);
        timer.pause(T0 + 600_000);
        assert_eq!(timer.focused_secs(T0 + 10_000_000, 3600), 600);
        // A paused timer does not finish on its own, even hours later.
        assert!(!timer.poll(T0 + 10_000_000));
        assert_eq!(timer.focused_secs(T0 + 10_000_000, 3600), 600);

        // A session that runs to the end counts its full length.
        timer.reset(3600);
        timer.start(T0, 3600);
        assert_eq!(timer.focused_secs(T0 + 3_600_000, 3600), 3600);
        assert!(timer.poll(T0 + 3_600_000));
        assert_eq!(timer.focused_secs(T0 + 3_600_000, 3600), 3600);
    }

    #[test]
    fn durations_are_validated_and_clamped() {
        assert!(is_valid_minutes(30));
        assert!(is_valid_minutes(120));
        assert!(!is_valid_minutes(29));
        assert!(!is_valid_minutes(61));
        assert_eq!(clamp_minutes(29), 30);
        assert_eq!(clamp_minutes(61), 60);
        assert_eq!(clamp_minutes(200), 120);
    }
}
