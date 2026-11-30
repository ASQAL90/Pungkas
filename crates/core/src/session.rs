//! What happens after a focus session ends.
//!
//! A timer reaching zero does not finish a task by itself. It opens a review:
//! the user either confirms completion (in two steps) or admits the task is not
//! done and takes a break. Two expired sessions for the same task on the same
//! day offer a longer break.

use crate::timer::{minutes_to_secs, TimerState};

/// Short break after a focus session that did not finish the task.
pub const SHORT_BREAK_MINUTES: u16 = 10;

/// Long break choices after two expired sessions in a row.
pub const LONG_BREAK_CHOICES: [u16; 2] = [20, 30];

/// Two expired sessions for one task trigger the long-break offer.
pub const LONG_BREAK_AFTER: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakOffer {
    Short,
    Long,
}

impl BreakOffer {
    pub fn is_long(self) -> bool {
        matches!(self, Self::Long)
    }
}

/// Which step of the finish review is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReviewStage {
    /// "Is this task finished?"
    #[default]
    Ask,
    /// "You said not yet. Take a break."
    OfferBreak,
}

/// State for the popup shown when a timer reaches zero.
///
/// The first confirm only arms the button. The task stays on the board until
/// the user presses the same button a second time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewDialog {
    pub slot: usize,
    pub title: String,
    pub confirm: bool,
    pub stage: ReviewStage,
    pub offer: BreakOffer,
}

/// Counts expired focus sessions that were not completed.
///
/// The counter is keyed by local day and task title. Changing the day, changing
/// the title, or confirming completion resets it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FinishTracker {
    day: String,
    title: String,
    expiries: u8,
}

impl FinishTracker {
    /// Record one expired session and return the break offer for it.
    pub fn record_expiry(&mut self, day: &str, title: &str) -> BreakOffer {
        self.roll_to(day, title);
        self.expiries = self.expiries.saturating_add(1);
        self.offer()
    }

    /// Offer for the current streak, without recording a new expiry.
    pub fn offer_for(&self, day: &str, title: &str) -> BreakOffer {
        if self.day == day && self.title == title {
            self.offer()
        } else {
            BreakOffer::Short
        }
    }

    pub fn offer(&self) -> BreakOffer {
        if self.expiries >= LONG_BREAK_AFTER {
            BreakOffer::Long
        } else {
            BreakOffer::Short
        }
    }

    pub fn expiries(&self) -> u8 {
        self.expiries
    }

    /// Call after the task is completed or removed.
    pub fn reset(&mut self) {
        self.expiries = 0;
        self.title.clear();
    }

    fn roll_to(&mut self, day: &str, title: &str) {
        if self.day != day || self.title != title {
            self.day.clear();
            self.day.push_str(day);
            self.title.clear();
            self.title.push_str(title);
            self.expiries = 0;
        }
    }
}

/// A break timer. It is independent from the eight board slots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreakSession {
    pub minutes: u16,
    pub offer: BreakOffer,
    pub timer: TimerState,
}

impl BreakSession {
    pub fn new(minutes: u16, offer: BreakOffer) -> Self {
        Self {
            minutes,
            offer,
            timer: TimerState::idle(minutes),
        }
    }

    pub fn start(&mut self, now_unix_ms: i64) {
        self.timer.start(now_unix_ms, minutes_to_secs(self.minutes));
    }

    pub fn remaining_secs(&self, now_unix_ms: i64) -> u32 {
        self.timer.remaining_secs(now_unix_ms)
    }

    pub fn is_finished(&self) -> bool {
        self.timer.is_finished()
    }

    /// Returns `true` once when the break reaches zero.
    pub fn poll(&mut self, now_unix_ms: i64) -> bool {
        self.timer.poll(now_unix_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: i64 = 1_700_000_000_000;
    const DAY: &str = "2026-11-30";

    #[test]
    fn first_expiry_offers_a_short_break() {
        let mut tracker = FinishTracker::default();
        assert_eq!(
            tracker.record_expiry(DAY, "Tulis proposal"),
            BreakOffer::Short
        );
        assert_eq!(tracker.expiries(), 1);
    }

    #[test]
    fn second_expiry_same_task_same_day_offers_a_long_break() {
        let mut tracker = FinishTracker::default();
        tracker.record_expiry(DAY, "Tulis proposal");
        assert_eq!(
            tracker.record_expiry(DAY, "Tulis proposal"),
            BreakOffer::Long
        );
        assert_eq!(tracker.expiries(), 2);
    }

    #[test]
    fn other_day_resets_the_streak() {
        let mut tracker = FinishTracker::default();
        tracker.record_expiry(DAY, "Tulis proposal");
        assert_eq!(
            tracker.record_expiry("2026-12-01", "Tulis proposal"),
            BreakOffer::Short
        );
        assert_eq!(tracker.expiries(), 1);
    }

    #[test]
    fn other_title_resets_the_streak() {
        let mut tracker = FinishTracker::default();
        tracker.record_expiry(DAY, "Tulis proposal");
        assert_eq!(tracker.record_expiry(DAY, "Balas email"), BreakOffer::Short);
        assert_eq!(tracker.expiries(), 1);
    }

    #[test]
    fn completing_the_task_resets_the_streak() {
        let mut tracker = FinishTracker::default();
        tracker.record_expiry(DAY, "Tulis proposal");
        tracker.record_expiry(DAY, "Tulis proposal");
        tracker.reset();
        assert_eq!(tracker.expiries(), 0);
        assert_eq!(
            tracker.record_expiry(DAY, "Tulis proposal"),
            BreakOffer::Short
        );
    }

    #[test]
    fn offer_for_does_not_increment() {
        let mut tracker = FinishTracker::default();
        assert_eq!(tracker.offer_for(DAY, "Tulis proposal"), BreakOffer::Short);
        assert_eq!(tracker.expiries(), 0);
        tracker.record_expiry(DAY, "Tulis proposal");
        tracker.record_expiry(DAY, "Tulis proposal");
        assert_eq!(tracker.offer_for(DAY, "Tulis proposal"), BreakOffer::Long);
        assert_eq!(tracker.expiries(), 2);
    }

    #[test]
    fn break_counts_down_and_finishes_once() {
        let mut session = BreakSession::new(SHORT_BREAK_MINUTES, BreakOffer::Short);
        assert_eq!(session.remaining_secs(T0), 600);
        session.start(T0);
        assert_eq!(session.remaining_secs(T0 + 60_000), 540);
        assert!(!session.poll(T0 + 599_000));
        assert!(session.poll(T0 + 600_000));
        assert!(session.is_finished());
        assert!(!session.poll(T0 + 601_000));
    }
}
