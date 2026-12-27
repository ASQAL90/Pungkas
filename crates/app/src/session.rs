//! Testable state for the finish review and breaks.
//!
//! Kept free of egui and Win32 so the whole flow can be tested on any platform.

use pungkas_core::{
    truncate_title, Board, BreakOffer, BreakSession, CompletedTask, FinishTracker, History,
    HistoryEntry, ReviewDialog, ReviewStage, Slot, TimerState, LONG_BREAK_CHOICES,
    SHORT_BREAK_MINUTES,
};

/// How long the undo chip stays on screen.
pub const UNDO_WINDOW_MS: i64 = 5_000;

/// The last completion, kept only while its undo window is open.
#[derive(Debug, Clone)]
pub struct Undo {
    pub title: String,
    pub slot: usize,
    pub planned_minutes: u16,
    pub at_ms: i64,
}

/// A direct ✓ that is waiting for the user to confirm it.
#[derive(Debug, Clone)]
pub struct FinishConfirm {
    pub slot: usize,
    pub title: String,
    /// The timer was running when the dialog opened and should resume if the
    /// user cancels.
    resume: bool,
}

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
    /// The completion that can still be undone.
    undo: Option<Undo>,
    /// A direct finish waiting for confirmation.
    finish_confirm: Option<FinishConfirm>,
    /// Set when the history changed and the app should write it to disk.
    history_dirty: bool,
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

        let Some(dialog) = self.review.take() else {
            return;
        };
        if let Some(done) = self.board.complete(dialog.slot, now_unix_ms) {
            self.record_completion(dialog.slot, done, now_unix_ms);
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

    /// Postpone a just-started slot after the Teams guide warning. Pausing at
    /// the instant the guide opened avoids charging time spent reading it.
    pub fn postpone_start(&mut self, slot: usize, started_at_ms: i64, now_unix_ms: i64) -> bool {
        if self.board.active_slot != Some(slot) {
            return false;
        }
        self.board.pause(slot, started_at_ms.min(now_unix_ms))
    }

    pub fn needs_repaint(&self) -> bool {
        self.board.active_slot.is_some()
            || self
                .break_state
                .as_ref()
                .is_some_and(|state| !state.session.is_finished())
            || self.undo.is_some()
    }

    /// Ask before finishing a task that is not done yet. A running timer is
    /// paused for the duration of the dialog.
    pub fn request_finish(&mut self, index: usize, now_unix_ms: i64) -> bool {
        if self.review.is_some() || self.finish_confirm.is_some() || !self.board.has_title(index) {
            return false;
        }
        let (resume, title) = {
            let Some(slot) = self.board.slots.get(index) else {
                return false;
            };
            if slot.timer.is_finished() {
                return false;
            }
            (slot.timer.is_running(), slot.title.clone())
        };

        if resume {
            self.board.pause(index, now_unix_ms);
        }
        self.finish_confirm = Some(FinishConfirm {
            slot: index,
            title,
            resume,
        });
        true
    }

    pub fn finish_confirm(&self) -> Option<&FinishConfirm> {
        self.finish_confirm.as_ref()
    }

    /// True while a finish dialog is holding a timer that was running. DND
    /// should stay on for this short pause, then end when the task is done.
    pub fn finish_holds_focus(&self) -> bool {
        self.finish_confirm
            .as_ref()
            .is_some_and(|pending| pending.resume)
    }

    /// Cancel the dialog and continue the timer that was running before.
    pub fn cancel_finish(&mut self, now_unix_ms: i64) {
        let Some(pending) = self.finish_confirm.take() else {
            return;
        };
        if pending.resume && self.board.has_title(pending.slot) {
            self.board.start(pending.slot, now_unix_ms);
        }
    }

    /// Confirm the direct finish and record it like the review path.
    pub fn confirm_finish(&mut self, now_unix_ms: i64) {
        let Some(pending) = self.finish_confirm.take() else {
            return;
        };
        if let Some(done) = self.board.complete(pending.slot, now_unix_ms) {
            self.record_completion(pending.slot, done, now_unix_ms);
        }
        self.tracker.reset();
    }

    /// Record a completion from either path: the two-step review or a direct
    /// ✓ on a task that was not finished yet.
    pub fn record_completion(&mut self, slot: usize, done: CompletedTask, now_unix_ms: i64) {
        self.history.push(HistoryEntry {
            completed_at_unix_ms: now_unix_ms,
            title: done.title.clone(),
            planned_minutes: done.planned_minutes,
            focused_minutes: done.focused_minutes,
        });
        self.undo = Some(Undo {
            title: done.title,
            slot,
            planned_minutes: done.planned_minutes,
            at_ms: now_unix_ms,
        });
        self.history_dirty = true;
    }

    /// Whole seconds left in the undo window, or `None` once it has closed.
    pub fn undo_seconds_left(&self, now_unix_ms: i64) -> Option<u32> {
        let undo = self.undo.as_ref()?;
        let elapsed = now_unix_ms.saturating_sub(undo.at_ms);
        if elapsed >= UNDO_WINDOW_MS {
            return None;
        }
        let left = UNDO_WINDOW_MS - elapsed;
        Some(u32::try_from((left + 999) / 1000).unwrap_or(5))
    }

    /// Title and whole seconds left, while the toolbar may show the undo chip.
    pub fn undo_pending(&self, now_unix_ms: i64) -> Option<(&str, u32)> {
        let undo = self.undo.as_ref()?;
        Some((undo.title.as_str(), self.undo_seconds_left(now_unix_ms)?))
    }

    /// Remaining fraction of the five-second window, from 1.0 down to 0.0.
    pub fn undo_progress(&self, now_unix_ms: i64) -> Option<f32> {
        let undo = self.undo.as_ref()?;
        let elapsed = now_unix_ms.saturating_sub(undo.at_ms);
        if elapsed >= UNDO_WINDOW_MS {
            return None;
        }
        Some(1.0 - elapsed as f32 / UNDO_WINDOW_MS as f32)
    }

    /// Drop the pending undo once its window has closed, so the app stops
    /// repainting for it.
    pub fn expire_undo(&mut self, now_unix_ms: i64) {
        if self.undo_seconds_left(now_unix_ms).is_none() {
            self.undo = None;
        }
    }

    /// Undo the newest completion: drop its history entry and put the task back
    /// on the board with a fresh timer.
    pub fn undo(&mut self, now_unix_ms: i64) -> bool {
        if self.undo_seconds_left(now_unix_ms).is_none() {
            self.undo = None;
            return false;
        }
        let Some(undo) = self.undo.clone() else {
            return false;
        };

        // Prefer the slot the task left. If the user already started another
        // task there, use the first empty slot instead of overwriting it.
        let empty = |slot: &Slot| slot.title.trim().is_empty();
        let target = if self.board.slots.get(undo.slot).is_some_and(empty) {
            Some(undo.slot)
        } else {
            self.board.slots.iter().position(empty)
        };
        let Some(target) = target else {
            return false;
        };

        let Some(slot) = self.board.slots.get_mut(target) else {
            return false;
        };
        self.undo = None;
        self.history.undo_last();
        *slot = Slot {
            title: truncate_title(&undo.title),
            focus_minutes: undo.planned_minutes,
            timer: TimerState::idle(undo.planned_minutes),
        };
        self.history_dirty = true;
        true
    }

    /// True while the history has changes that are not safely on disk.
    ///
    /// The flag is cleared by [`Self::mark_history_saved`] only after a
    /// successful write, so a full disk or a locked file is retried instead of
    /// silently dropping the entry.
    pub fn history_dirty(&self) -> bool {
        self.history_dirty
    }

    /// Clear the dirty flag after the store confirmed the write.
    pub fn mark_history_saved(&mut self) {
        self.history_dirty = false;
    }

    /// Remove every completed session from memory. The board is untouched.
    /// A pending undo is dropped too, so it cannot put an entry back into the
    /// history that the user just cleared.
    pub fn clear_history(&mut self) {
        let had_entries = !self.history.is_empty();
        self.history.clear();
        self.undo = None;
        if had_entries {
            self.history_dirty = true;
        }
    }

    /// Fill the in-memory history from disk at startup.
    pub fn load_history(&mut self, history: History) {
        self.history = history;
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
    fn direct_completion_records_history_and_undo_restores_the_task() {
        let mut session = Session::default();
        session.board.set_title(2, "Balas email");

        let done = session.board.complete(2, T0).unwrap();
        session.record_completion(2, done, T0);
        assert_eq!(session.history.len(), 1);
        assert!(session.board.slots[2].title.is_empty());
        assert_eq!(session.undo_seconds_left(T0), Some(5));

        assert!(session.undo(T0 + 2_000));
        assert_eq!(session.history.len(), 0);
        assert_eq!(session.board.slots[2].title, "Balas email");
        assert_eq!(session.board.slots[2].timer.remaining_secs(T0), 1800);
        assert!(!session.undo(T0 + 2_000));
    }

    #[test]
    fn undo_does_not_overwrite_a_slot_already_in_use() {
        let mut session = Session::default();
        session.board.set_title(1, "Tulis proposal");
        let done = session.board.complete(1, T0).unwrap();
        session.record_completion(1, done, T0);

        session.board.set_title(1, "Tugas baru");
        assert!(session.undo(T0 + 1_000));
        assert_eq!(session.board.slots[1].title, "Tugas baru");
        assert_eq!(session.board.slots[0].title, "Tulis proposal");
        assert_eq!(session.history.len(), 0);
    }

    #[test]
    fn history_dirty_survives_until_a_successful_save() {
        let mut session = Session::default();
        session.board.set_title(0, "Tulis proposal");
        let done = session.board.complete(0, T0).unwrap();
        session.record_completion(0, done, T0);
        assert!(session.history_dirty());

        session.mark_history_saved();
        assert!(!session.history_dirty());

        assert!(session.undo(T0 + 1_000));
        assert!(session.history_dirty());
    }

    #[test]
    fn clearing_history_drops_entries_and_pending_undo() {
        let mut session = Session::default();
        session.board.set_title(0, "Tulis proposal");
        let done = session.board.complete(0, T0).unwrap();
        session.record_completion(0, done, T0);
        assert_eq!(session.history.len(), 1);
        assert!(session.undo_pending(T0).is_some());

        session.clear_history();
        assert!(session.history.is_empty());
        assert!(session.undo_pending(T0).is_none());
        assert!(session.history_dirty());

        session.mark_history_saved();
        session.clear_history();
        assert!(!session.history_dirty());
    }

    #[test]
    fn undo_closes_after_five_seconds() {
        let mut session = Session::default();
        session.board.set_title(0, "Tulis proposal");
        let done = session.board.complete(0, T0).unwrap();
        session.record_completion(0, done, T0);

        assert_eq!(session.undo_seconds_left(T0 + 4_001), Some(1));
        assert_eq!(session.undo_seconds_left(T0 + 5_000), None);
        assert!(!session.undo(T0 + 5_000));
        assert_eq!(session.history.len(), 1);
        assert!(session.board.slots[0].title.is_empty());
    }

    #[test]
    fn undo_progress_moves_smoothly_and_stops_at_the_end() {
        let mut session = Session::default();
        session.board.set_title(0, "Tulis proposal");
        let done = session.board.complete(0, T0).unwrap();
        session.record_completion(0, done, T0);

        let mut previous = session.undo_progress(T0).unwrap();
        assert!((previous - 1.0).abs() < f32::EPSILON);
        for step in 1..=49 {
            let now = T0 + step * 100;
            let next = session.undo_progress(now).unwrap();
            assert!(next < previous, "progress must keep shrinking");
            assert!(next >= 0.0);
            previous = next;
        }
        assert_eq!(session.undo_progress(T0 + UNDO_WINDOW_MS), None);
    }

    #[test]
    fn review_completion_also_arms_the_undo() {
        let mut session = finished_session();
        let now = T0 + THIRTY_MIN;

        session.confirm(now);
        session.confirm(now);

        assert_eq!(session.history.len(), 1);
        assert_eq!(session.undo_seconds_left(now), Some(5));
        assert!(session.undo(now + 1_000));
        assert_eq!(session.board.slots[0].title, "Tulis proposal");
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
        session.board.set_title(3, "Balas email");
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
        session.board.set_title(0, "Tulis proposal");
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
        session.board.set_title(0, "Tulis proposal");
        session.board.start(0, T0);
        assert!(session.request_switch(1));

        session.poll(T0 + THIRTY_MIN, DAY);

        assert_eq!(session.pending_switch(), None);
        assert!(session.review.is_some());
    }

    #[test]
    fn direct_finish_pauses_until_confirmed() {
        let mut session = Session::default();
        session.board.set_title(0, "Tulis proposal");
        session.board.start(0, T0);

        assert!(session.request_finish(0, T0 + 60_000));
        assert!(session.finish_confirm().is_some());
        assert!(session.finish_holds_focus());
        assert!(!session.board.slots[0].timer.is_running());
        assert_eq!(session.board.active_slot, None);
        assert!(session.history.is_empty());

        session.confirm_finish(T0 + 61_000);
        assert!(session.finish_confirm().is_none());
        assert!(!session.finish_holds_focus());
        assert!(session.board.slots[0].title.is_empty());
        assert_eq!(session.history.len(), 1);
        assert_eq!(session.undo_seconds_left(T0 + 61_000), Some(5));
    }

    #[test]
    fn cancelling_a_direct_finish_resumes_the_timer() {
        let mut session = Session::default();
        session.board.set_title(0, "Tulis proposal");
        session.board.start(0, T0);

        assert!(session.request_finish(0, T0 + 60_000));
        session.cancel_finish(T0 + 90_000);

        assert!(session.finish_confirm().is_none());
        assert_eq!(session.board.active_slot, Some(0));
        assert!(session.board.slots[0].timer.is_running());
        assert_eq!(
            session.board.slots[0].timer.remaining_secs(T0 + 90_000),
            1740
        );
        assert!(session.history.is_empty());
    }

    #[test]
    fn direct_finish_is_rejected_for_blank_and_finished_tasks() {
        let mut session = Session::default();
        assert!(!session.request_finish(0, T0));

        session.board.set_title(0, "Tulis proposal");
        session.board.start(0, T0);
        session.poll(T0 + THIRTY_MIN, DAY);
        session.dismiss_review();
        assert!(!session.request_finish(0, T0 + THIRTY_MIN));
    }

    #[test]
    fn postponing_teams_start_pauses_without_charging_guide_time() {
        let mut session = Session::default();
        session.board.set_title(0, "Tulis proposal");
        session.board.start(0, T0);
        let guide_opened_at = T0 + 100;

        // The user reads the guide for ten minutes before choosing Postpone.
        assert!(session.postpone_start(0, guide_opened_at, T0 + 600_000));
        assert_eq!(session.board.active_slot, None);
        assert_eq!(
            session.board.slots[0].timer.remaining_secs(T0 + 600_000),
            1800
        );
    }
}
