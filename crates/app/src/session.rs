//! Testable state for the finish review and breaks.
//!
//! Kept free of egui and Win32 so the whole flow can be tested on any platform.

use pungkas_core::{
    Board, BreakOffer, BreakSession, FinishTracker, History, HistoryEntry, ReviewDialog,
    ReviewStage, LONG_BREAK_CHOICES, SHORT_BREAK_MINUTES,
};

#[derive(Debug, Clone)]
struct BreakState {
    slot: usize,
    title: String,
    session: BreakSession,
}

#[derive(Debug, Default)]
pub struct Session {
    pub board: Board,
    pub history: History,
    pub review: Option<ReviewDialog>,
    tracker: FinishTracker,
    break_state: Option<BreakState>,
    /// Slot the user wants to start while another timer runs. The switch only
    /// happens after the warning is confirmed.
    pending_switch: Option<usize>,
}

impl Session {
    /// Check for a timer that just reached zero. It opens the finish review.
    pub fn poll(&mut self, now_unix_ms: i64, day: &str) {
        let Some(index) = self.board.poll(now_unix_ms) else {
            return;
        };
        // The warning is about interrupting a running timer. Once that timer
        // expires there is nothing left to interrupt.
        self.pending_switch = None;
        let title = self.board.slots[index].title.clone();
        let offer = self.tracker.record_expiry(day, &title);
        if self.review.is_none() {
            self.review = Some(ReviewDialog {
                slot: index,
                title,
                confirm: false,
                stage: ReviewStage::Ask,
                offer,
            });
        }
    }

    /// Open the review for a finished slot, e.g. when the user presses ✓ after
    /// choosing "Nanti" earlier.
    pub fn open_review(&mut self, index: usize, day: &str) {
        if self.review.is_some() {
            return;
        }
        let Some(slot) = self.board.slots.get(index) else {
            return;
        };
        if slot.title.is_empty() {
            return;
        }
        let offer = self.tracker.offer_for(day, &slot.title);
        self.review = Some(ReviewDialog {
            slot: index,
            title: slot.title.clone(),
            confirm: false,
            stage: ReviewStage::Ask,
            offer,
        });
    }

    /// First call arms the button. Second call clears the slot and records it.
    pub fn confirm(&mut self, now_unix_ms: i64) {
        let Some(dialog) = self.review.as_mut() else {
            return;
        };
        if !dialog.confirm {
            dialog.confirm = true;
            return;
        }

        let dialog = self.review.take().expect("checked just above");
        if let Some(done) = self.board.complete(dialog.slot, now_unix_ms) {
            self.history.push(HistoryEntry {
                completed_at_unix_ms: now_unix_ms,
                title: done.title,
                planned_minutes: done.planned_minutes,
                focused_minutes: done.focused_minutes,
            });
        }
        self.tracker.reset();
    }

    /// "Belum selesai": show the break offer.
    pub fn not_yet(&mut self) {
        if let Some(dialog) = &mut self.review {
            dialog.stage = ReviewStage::OfferBreak;
            dialog.confirm = false;
        }
    }

    pub fn dismiss_review(&mut self) {
        self.review = None;
    }

    /// Start a break. The minutes are guarded by the offer so the UI cannot
    /// start a 45-minute "short" break by accident.
    pub fn start_break(&mut self, minutes: u16, now_unix_ms: i64) {
        let Some(dialog) = self.review.take() else {
            return;
        };
        let minutes = match dialog.offer {
            BreakOffer::Short => SHORT_BREAK_MINUTES,
            BreakOffer::Long if LONG_BREAK_CHOICES.contains(&minutes) => minutes,
            BreakOffer::Long => LONG_BREAK_CHOICES[0],
        };
        let mut session = BreakSession::new(minutes, dialog.offer);
        session.start(now_unix_ms);
        self.break_state = Some(BreakState {
            slot: dialog.slot,
            title: dialog.title,
            session,
        });
    }

    /// Remaining seconds and finished flag for the banner. Polls the break.
    pub fn break_status(&mut self, now_unix_ms: i64) -> Option<(u32, bool)> {
        let state = self.break_state.as_mut()?;
        state.session.poll(now_unix_ms);
        Some((
            state.session.remaining_secs(now_unix_ms),
            state.session.is_finished(),
        ))
    }

    pub fn break_active(&self) -> bool {
        self.break_state.is_some()
    }

    pub fn clear_break(&mut self) {
        self.break_state = None;
    }

    /// Start the same task again after a break. If its title changed, fall back
    /// to the original slot.
    pub fn resume_after_break(&mut self, now_unix_ms: i64) {
        let Some(state) = self.break_state.take() else {
            return;
        };
        if let Some(index) = self.find_task(state.slot, &state.title) {
            self.board.start(index, now_unix_ms);
        }
    }

    /// Starting a focus timer cancels the break.
    pub fn cancel_break_when_working(&mut self) {
        if self.break_state.is_some() && self.board.active_slot.is_some() {
            self.break_state = None;
        }
    }

    /// Ask to start `index`. Returns `true` when another timer is running and
    /// the caller must confirm the switch first.
    pub fn request_switch(&mut self, index: usize) -> bool {
        if !self.board.would_switch(index) {
            return false;
        }
        self.pending_switch = Some(index);
        true
    }

    pub fn pending_switch(&self) -> Option<usize> {
        self.pending_switch
    }

    /// Keep the current timer running.
    pub fn cancel_switch(&mut self) {
        self.pending_switch = None;
    }

    /// Confirm the switch: start the pending slot, which pauses the old timer.
    pub fn confirm_switch(&mut self, now_unix_ms: i64) {
        let Some(index) = self.pending_switch.take() else {
            return;
        };
        self.board.start(index, now_unix_ms);
        self.cancel_break_when_working();
    }

    pub fn needs_repaint(&self) -> bool {
        self.board.active_slot.is_some()
            || self
                .break_state
                .as_ref()
                .is_some_and(|state| !state.session.is_finished())
    }

    fn find_task(&self, slot: usize, title: &str) -> Option<usize> {
        if !title.is_empty() {
            if let Some(index) = self
                .board
                .slots
                .iter()
                .position(|candidate| candidate.title == title)
            {
                return Some(index);
            }
        }
        let candidate = self.board.slots.get(slot)?;
        if candidate.title.is_empty() {
            None
        } else {
            Some(slot)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: i64 = 1_700_000_000_000;
    const DAY: &str = "2026-11-30";
    const THIRTY_MIN: i64 = 30 * 60 * 1000;

    fn finished_session() -> Session {
        let mut session = Session::default();
        session.board.set_title(0, "Tulis proposal");
        session.board.start(0, T0);
        session.poll(T0 + THIRTY_MIN, DAY);
        session
    }

    #[test]
    fn expiry_opens_review_without_clearing_the_task() {
        let session = finished_session();
        let review = session.review.as_ref().unwrap();
        assert_eq!(review.title, "Tulis proposal");
        assert_eq!(review.offer, BreakOffer::Short);
        assert!(!review.confirm);
        assert_eq!(session.board.slots[0].title, "Tulis proposal");
        assert!(session.board.slots[0].timer.is_finished());
    }

    #[test]
    fn completion_needs_two_presses_and_records_history() {
        let mut session = finished_session();
        let now = T0 + THIRTY_MIN + 1000;

        session.confirm(now);
        assert!(session.review.as_ref().unwrap().confirm);
        assert_eq!(session.history.len(), 0);
        assert_eq!(session.board.slots[0].title, "Tulis proposal");

        session.confirm(now);
        assert!(session.review.is_none());
        assert!(session.board.slots[0].title.is_empty());
        assert_eq!(session.history.len(), 1);
        let entry = session.history.latest().unwrap();
        assert_eq!(entry.title, "Tulis proposal");
        assert_eq!(entry.planned_minutes, 30);
        assert_eq!(entry.focused_minutes, 30);
    }

    #[test]
    fn not_yet_offers_a_short_break_and_break_runs_out() {
        let mut session = finished_session();
        let now = T0 + THIRTY_MIN;

        session.not_yet();
        assert_eq!(
            session.review.as_ref().unwrap().stage,
            ReviewStage::OfferBreak
        );

        session.start_break(SHORT_BREAK_MINUTES, now);
        assert!(session.review.is_none());
        assert!(session.break_active());

        let (remaining, finished) = session.break_status(now).unwrap();
        assert_eq!(remaining, 600);
        assert!(!finished);

        let (remaining, finished) = session.break_status(now + 600_000).unwrap();
        assert_eq!(remaining, 0);
        assert!(finished);
        assert!(!session.needs_repaint());
    }

    #[test]
    fn two_expiries_same_task_same_day_offer_a_long_break() {
        let mut session = finished_session();
        let now = T0 + THIRTY_MIN;

        session.not_yet();
        session.start_break(SHORT_BREAK_MINUTES, now);
        session.clear_break();

        session.board.start(0, now);
        session.poll(now + THIRTY_MIN, DAY);

        let review = session.review.as_ref().unwrap();
        assert_eq!(review.offer, BreakOffer::Long);
    }

    #[test]
    fn next_day_starts_with_a_short_break_again() {
        let mut session = finished_session();
        let now = T0 + THIRTY_MIN;

        session.not_yet();
        session.start_break(SHORT_BREAK_MINUTES, now);
        session.clear_break();

        session.board.start(0, now);
        session.poll(now + THIRTY_MIN, "2026-12-01");

        assert_eq!(session.review.as_ref().unwrap().offer, BreakOffer::Short);
    }

    #[test]
    fn manual_review_reuses_the_streak_without_counting_again() {
        let mut session = finished_session();
        session.dismiss_review();
        session.open_review(0, DAY);
        assert!(session.review.is_some());

        session.not_yet();
        session.dismiss_review();
        session.open_review(0, DAY);
        assert_eq!(session.review.as_ref().unwrap().offer, BreakOffer::Short);
    }

    #[test]
    fn break_resume_starts_the_same_task() {
        let mut session = finished_session();
        let now = T0 + THIRTY_MIN;

        session.not_yet();
        session.start_break(SHORT_BREAK_MINUTES, now);
        session.resume_after_break(now + 1000);

        assert!(!session.break_active());
        assert_eq!(session.board.active_slot, Some(0));
        assert_eq!(
            session.board.slots[0].timer.remaining_secs(now + 1000),
            1800
        );
    }

    #[test]
    fn starting_a_task_cancels_the_break() {
        let mut session = finished_session();
        let now = T0 + THIRTY_MIN;

        session.not_yet();
        session.start_break(SHORT_BREAK_MINUTES, now);
        session.board.start(3, now);
        session.cancel_break_when_working();

        assert!(!session.break_active());
        assert_eq!(session.board.active_slot, Some(3));
    }

    #[test]
    fn switching_waits_for_confirmation_and_keeps_the_old_timer_running() {
        let mut session = Session::default();
        session.board.set_title(0, "Tulis proposal");
        session.board.set_title(1, "Balas email");
        session.board.start(0, T0);

        assert!(session.request_switch(1));
        assert_eq!(session.pending_switch(), Some(1));
        assert_eq!(session.board.active_slot, Some(0));
        assert!(session.board.slots[0].timer.is_running());
        assert!(!session.board.slots[1].timer.is_running());

        session.confirm_switch(T0 + 60_000);
        assert_eq!(session.pending_switch(), None);
        assert_eq!(session.board.active_slot, Some(1));
        assert!(!session.board.slots[0].timer.is_running());
        assert!(session.board.slots[1].timer.is_running());
    }

    #[test]
    fn cancelling_the_switch_leaves_the_current_timer_alone() {
        let mut session = Session::default();
        session.board.start(0, T0);

        assert!(session.request_switch(2));
        session.cancel_switch();

        assert_eq!(session.pending_switch(), None);
        assert_eq!(session.board.active_slot, Some(0));
        assert!(session.board.slots[0].timer.is_running());
    }

    #[test]
    fn request_switch_is_ignored_when_no_other_timer_runs() {
        let mut session = Session::default();
        assert!(!session.request_switch(1));
        assert_eq!(session.pending_switch(), None);
    }

    #[test]
    fn expiry_clears_a_pending_switch() {
        let mut session = Session::default();
        session.board.start(0, T0);
        assert!(session.request_switch(1));

        session.poll(T0 + THIRTY_MIN, DAY);

        assert_eq!(session.pending_switch(), None);
        assert!(session.review.is_some());
    }
}
