use serde::{Deserialize, Serialize};

use crate::timer::{is_valid_minutes, minutes_to_secs, TimerState, DEFAULT_MINUTES};

/// The board always has exactly eight slots.
pub const SLOT_COUNT: usize = 8;

/// Task titles are limited to 60 characters.
pub const MAX_TITLE_CHARS: usize = 60;

/// Eisenhower quadrant. It is derived from the slot position, not stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quadrant {
    Q1,
    Q2,
    Q3,
    Q4,
}

impl Quadrant {
    pub fn from_slot(index: usize) -> Self {
        match index / 2 {
            0 => Self::Q1,
            1 => Self::Q2,
            2 => Self::Q3,
            _ => Self::Q4,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Q1 => 0,
            Self::Q2 => 1,
            Self::Q3 => 2,
            Self::Q4 => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slot {
    pub title: String,
    pub focus_minutes: u16,
    pub timer: TimerState,
}

impl Default for Slot {
    fn default() -> Self {
        Self {
            title: String::new(),
            focus_minutes: DEFAULT_MINUTES,
            timer: TimerState::idle(DEFAULT_MINUTES),
        }
    }
}

/// A task that just left the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletedTask {
    pub title: String,
    pub planned_minutes: u16,
    pub focused_minutes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
    pub slots: [Slot; SLOT_COUNT],
    /// At most one timer runs at a time.
    pub active_slot: Option<usize>,
}

impl Default for Board {
    fn default() -> Self {
        Self {
            slots: std::array::from_fn(|_| Slot::default()),
            active_slot: None,
        }
    }
}

impl Board {
    pub fn quadrant(index: usize) -> Quadrant {
        Quadrant::from_slot(index)
    }

    pub fn set_title(&mut self, index: usize, title: &str) -> bool {
        let Some(slot) = self.slots.get_mut(index) else {
            return false;
        };
        let next = truncate_title(title);
        if slot.title == next {
            return false;
        }
        slot.title = next;
        true
    }

    /// A task needs a non-blank title before it can start or finish. Whitespace
    /// alone does not count as a task.
    pub fn has_title(&self, index: usize) -> bool {
        self.slots
            .get(index)
            .is_some_and(|slot| !slot.title.trim().is_empty())
    }

    /// Change the focus duration. Rejected while the slot timer is running.
    pub fn set_minutes(&mut self, index: usize, minutes: u16) -> bool {
        if !is_valid_minutes(minutes) {
            return false;
        }
        let Some(slot) = self.slots.get_mut(index) else {
            return false;
        };
        if slot.timer.is_running() || slot.focus_minutes == minutes {
            return false;
        }
        slot.focus_minutes = minutes;
        slot.timer.reset(minutes_to_secs(minutes));
        true
    }

    /// Start (or restart) a slot timer, pausing whichever timer was running.
    /// A slot without a title cannot start, and it never pauses another timer.
    pub fn start(&mut self, index: usize, now_unix_ms: i64) -> bool {
        if index >= SLOT_COUNT || !self.has_title(index) {
            return false;
        }

        if let Some(active) = self.active_slot {
            if active != index {
                self.slots[active].timer.pause(now_unix_ms);
            }
        }

        let total_secs = minutes_to_secs(self.slots[index].focus_minutes);
        self.slots[index].timer.start(now_unix_ms, total_secs);

        if self.slots[index].timer.is_running() {
            self.active_slot = Some(index);
            true
        } else {
            if self.active_slot == Some(index) {
                self.active_slot = None;
            }
            false
        }
    }

    pub fn pause(&mut self, index: usize, now_unix_ms: i64) -> bool {
        let Some(slot) = self.slots.get_mut(index) else {
            return false;
        };
        if !slot.timer.is_running() {
            return false;
        }
        slot.timer.pause(now_unix_ms);
        if self.active_slot == Some(index) {
            self.active_slot = None;
        }
        true
    }

    pub fn toggle(&mut self, index: usize, now_unix_ms: i64) -> bool {
        match self.slots.get(index) {
            Some(slot) if slot.timer.is_running() => self.pause(index, now_unix_ms),
            Some(_) => self.start(index, now_unix_ms),
            None => false,
        }
    }

    /// True when starting `index` would pause another running timer.
    ///
    /// The UI asks this before [`Board::toggle`] so it can warn the user that
    /// switching interrupts the current focus.
    pub fn would_switch(&self, index: usize) -> bool {
        if index >= SLOT_COUNT {
            return false;
        }
        matches!(self.active_slot, Some(active) if active != index)
    }

    /// Swap two slots. The category follows the position, so crossing a
    /// segment boundary changes the task's quadrant on purpose.
    pub fn swap(&mut self, a: usize, b: usize) -> bool {
        if a >= SLOT_COUNT || b >= SLOT_COUNT || a == b {
            return false;
        }

        self.slots.swap(a, b);
        self.active_slot = match self.active_slot {
            Some(index) if index == a => Some(b),
            Some(index) if index == b => Some(a),
            other => other,
        };
        true
    }

    /// Finish a task: record it, then clear the slot in place. An empty slot,
    /// or one whose title was erased, cannot be finished.
    pub fn complete(&mut self, index: usize, now_unix_ms: i64) -> Option<CompletedTask> {
        if !self.has_title(index) {
            return None;
        }
        let slot = &self.slots[index];

        let title = slot.title.clone();
        let planned_minutes = slot.focus_minutes;
        let focused_minutes = slot
            .timer
            .focused_secs(now_unix_ms, minutes_to_secs(planned_minutes))
            / 60;

        self.slots[index] = Slot::default();
        if self.active_slot == Some(index) {
            self.active_slot = None;
        }

        Some(CompletedTask {
            title,
            planned_minutes,
            focused_minutes,
        })
    }

    /// Detect a timer that reached zero. Returns the slot index.
    pub fn poll(&mut self, now_unix_ms: i64) -> Option<usize> {
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if slot.timer.poll(now_unix_ms) {
                if self.active_slot == Some(index) {
                    self.active_slot = None;
                }
                return Some(index);
            }
        }
        None
    }
}

pub fn truncate_title(title: &str) -> String {
    title.chars().take(MAX_TITLE_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timer::DURATIONS;

    const T0: i64 = 1_700_000_000_000;

    #[test]
    fn new_board_is_empty_with_default_duration() {
        let board = Board::default();
        assert_eq!(board.slots.len(), 8);
        assert!(board.active_slot.is_none());
        for slot in &board.slots {
            assert!(slot.title.is_empty());
            assert_eq!(slot.focus_minutes, DEFAULT_MINUTES);
            assert_eq!(slot.timer, TimerState::idle(DEFAULT_MINUTES));
        }
    }

    #[test]
    fn quadrant_is_derived_from_position() {
        assert_eq!(Board::quadrant(0), Quadrant::Q1);
        assert_eq!(Board::quadrant(1), Quadrant::Q1);
        assert_eq!(Board::quadrant(2), Quadrant::Q2);
        assert_eq!(Board::quadrant(5), Quadrant::Q3);
        assert_eq!(Board::quadrant(7), Quadrant::Q4);
    }

    #[test]
    fn title_is_truncated_by_characters_not_bytes() {
        let mut board = Board::default();
        let long = "é".repeat(80);
        board.set_title(0, &long);
        assert_eq!(board.slots[0].title.chars().count(), MAX_TITLE_CHARS);

        board.set_title(1, "  tugas  ");
        assert_eq!(board.slots[1].title, "  tugas  ");
    }

    #[test]
    fn minutes_must_be_one_of_the_allowed_values() {
        let mut board = Board::default();
        assert!(board.set_minutes(0, 45));
        assert_eq!(board.slots[0].focus_minutes, 45);
        assert!(!board.set_minutes(0, 61));
        assert_eq!(board.slots[0].focus_minutes, 45);
        // Every allowed duration must be accepted. Switch away first so the
        // call is never a no-op (a no-op reports `false`, like `set_title`).
        for duration in DURATIONS {
            let other = *DURATIONS
                .iter()
                .find(|d| **d != duration)
                .expect("at least two durations");
            if board.slots[1].focus_minutes == duration {
                assert!(board.set_minutes(1, other));
            }
            assert!(board.set_minutes(1, duration));
            assert_eq!(board.slots[1].focus_minutes, duration);
        }
    }

    #[test]
    fn minutes_are_locked_while_running() {
        let mut board = Board::default();
        board.set_title(0, "Tulis proposal");
        board.start(0, T0);
        assert!(!board.set_minutes(0, 60));
        assert_eq!(board.slots[0].focus_minutes, DEFAULT_MINUTES);
    }

    #[test]
    fn only_one_timer_runs_at_a_time() {
        let mut board = Board::default();
        board.set_title(0, "Tulis proposal");
        board.set_title(3, "Balas email");
        board.start(0, T0);
        board.start(3, T0 + 60_000);

        assert_eq!(board.active_slot, Some(3));
        assert!(!board.slots[0].timer.is_running());
        assert!(board.slots[0].timer.remaining_secs(T0 + 60_000) > 0);
        assert!(board.slots[3].timer.is_running());
    }

    #[test]
    fn swap_moves_the_running_timer_with_its_task() {
        let mut board = Board::default();
        board.set_title(0, "Tulis proposal");
        board.start(0, T0);
        assert!(board.swap(0, 1));

        assert_eq!(board.active_slot, Some(1));
        assert_eq!(board.slots[1].title, "Tulis proposal");
        assert!(board.slots[1].timer.is_running());
        assert!(!board.slots[0].timer.is_running());
    }

    #[test]
    fn swap_across_segments_changes_category() {
        let mut board = Board::default();
        board.set_title(1, "Tugas batas");
        assert_eq!(Board::quadrant(1), Quadrant::Q1);
        board.swap(1, 2);
        assert_eq!(Board::quadrant(2), Quadrant::Q2);
        assert_eq!(board.slots[2].title, "Tugas batas");
    }

    #[test]
    fn complete_records_and_clears_the_slot() {
        let mut board = Board::default();
        board.set_title(4, "Balas email");
        board.set_minutes(4, 60);
        board.start(4, T0);
        board.poll(T0 + 60 * 60 * 1000);

        let done = board.complete(4, T0 + 60 * 60 * 1000).unwrap();
        assert_eq!(done.title, "Balas email");
        assert_eq!(done.planned_minutes, 60);
        assert_eq!(done.focused_minutes, 60);
        assert_eq!(board.slots[4], Slot::default());
        assert!(board.active_slot.is_none());
    }

    #[test]
    fn empty_idle_slot_cannot_be_completed() {
        let mut board = Board::default();
        assert!(board.complete(0, T0).is_none());
    }

    #[test]
    fn blank_title_cannot_start_or_finish() {
        let mut board = Board::default();
        assert!(!board.start(0, T0));
        assert!(!board.toggle(0, T0));
        assert!(!board.has_title(0));

        board.set_title(0, "   ");
        assert!(!board.has_title(0));
        assert!(!board.start(0, T0));
        assert!(board.complete(0, T0).is_none());

        board.set_title(0, "Tulis catatan");
        assert!(board.has_title(0));
        assert!(board.start(0, T0));
        assert!(board.slots[0].timer.is_running());

        board.set_title(0, "");
        assert!(board.complete(0, T0 + 1000).is_none());
        assert!(board.slots[0].timer.is_running());
        assert_eq!(board.active_slot, Some(0));
    }

    #[test]
    fn starting_a_blank_slot_does_not_pause_the_running_timer() {
        let mut board = Board::default();
        board.set_title(0, "Tulis proposal");
        board.start(0, T0);

        assert!(!board.start(1, T0 + 1000));
        assert!(board.slots[0].timer.is_running());
        assert_eq!(board.active_slot, Some(0));
    }

    #[test]
    fn would_switch_only_when_another_timer_runs() {
        let mut board = Board::default();
        assert!(!board.would_switch(1));

        board.set_title(0, "Tulis proposal");
        board.start(0, T0);
        assert!(!board.would_switch(0));
        assert!(board.would_switch(1));
        assert!(!board.would_switch(SLOT_COUNT));

        board.pause(0, T0 + 1000);
        assert!(!board.would_switch(1));
    }

    #[test]
    fn poll_reports_a_finished_slot_once() {
        let mut board = Board::default();
        board.set_title(2, "Tulis proposal");
        board.start(2, T0);
        assert_eq!(board.poll(T0 + 1000), None);
        assert_eq!(board.poll(T0 + 30 * 60 * 1000), Some(2));
        assert_eq!(board.poll(T0 + 30 * 60 * 1000), None);
        assert!(board.slots[2].timer.is_finished());
        assert!(board.active_slot.is_none());
    }
}
