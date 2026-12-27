use serde::{Deserialize, Serialize};

use crate::timer::{clamp_minutes, is_valid_minutes, minutes_to_secs, TimerState, DEFAULT_MINUTES};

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
        // The first slot is the one being moved; the destination may be an
        // empty slot. A blank source has no task to move.
        if !self.has_title(a) {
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

    /// Move a slot to another position, shifting the slots in between. The
    /// active timer follows its task, so dragging a row never loses focus.
    pub fn move_to(&mut self, from: usize, to: usize) -> bool {
        if from >= SLOT_COUNT || to >= SLOT_COUNT || from == to {
            return false;
        }
        if !self.has_title(from) {
            return false;
        }

        if from < to {
            self.slots[from..=to].rotate_left(1);
        } else {
            self.slots[to..=from].rotate_right(1);
        }

        self.active_slot = self.active_slot.map(|active| {
            if active == from {
                to
            } else if from < to && active > from && active <= to {
                active - 1
            } else if to < from && active >= to && active < from {
                active + 1
            } else {
                active
            }
        });
        true
    }

    /// Make a board loaded from disk safe to use. Titles are capped, durations
    /// are snapped to an allowed value, only one timer may keep running, and
    /// `active_slot` must point at that timer.
    pub fn normalize(&mut self, now_unix_ms: i64) {
        let saved_active = self.active_slot;

        for slot in &mut self.slots {
            slot.title = truncate_title(&slot.title);
            slot.focus_minutes = clamp_minutes(slot.focus_minutes);
            let total_secs = minutes_to_secs(slot.focus_minutes);

            if slot.title.trim().is_empty() {
                slot.timer = TimerState::idle(slot.focus_minutes);
                continue;
            }

            slot.timer = match &slot.timer {
                TimerState::Idle { remaining_secs } | TimerState::Paused { remaining_secs }
                    if *remaining_secs == 0 || *remaining_secs > total_secs =>
                {
                    TimerState::idle(slot.focus_minutes)
                }
                // A zero total has no meaningful progress; repair it to a
                // fresh idle timer instead of resurrecting a running one.
                TimerState::Running { total_secs: 0, .. } => TimerState::idle(slot.focus_minutes),
                // A hand-edited or corrupt end timestamp must not keep a timer
                // alive for years, and the stored total must match the duration
                // the user sees in the slot.
                TimerState::Running {
                    ends_at_unix_ms, ..
                } => TimerState::Running {
                    ends_at_unix_ms: (*ends_at_unix_ms)
                        .min(now_unix_ms.saturating_add(i64::from(total_secs) * 1000)),
                    total_secs,
                },
                TimerState::Idle { .. } | TimerState::Paused { .. } => slot.timer.clone(),
                TimerState::Finished => TimerState::Finished,
            };
        }

        let running: Vec<usize> = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| slot.timer.is_running().then_some(index))
            .collect();
        let active = saved_active
            .filter(|index| running.contains(index))
            .or_else(|| running.first().copied());

        if let Some(active) = active {
            for index in running {
                if index != active {
                    self.slots[index].timer.pause(now_unix_ms);
                }
            }
        }
        self.active_slot = active;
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

/// Cap a title and replace control characters with spaces.
///
/// The title field is single-line, but data loaded from disk or pasted text can
/// still contain tabs and newlines. Sanitising here keeps board and history
/// rows from breaking their layout.
pub fn truncate_title(title: &str) -> String {
    title
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .take(MAX_TITLE_CHARS)
        .collect()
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
    fn titles_are_single_line_and_capped() {
        let mut board = Board::default();
        board.set_title(0, &format!("{}\nbaris kedua", "x".repeat(80)));
        assert_eq!(board.slots[0].title.chars().count(), MAX_TITLE_CHARS);
        assert!(!board.slots[0].title.contains('\n'));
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
    fn an_empty_slot_cannot_be_swapped_by_the_priority_arrows() {
        let mut board = Board::default();
        board.set_title(0, "Tulis proposal");
        board.set_minutes(1, 75);
        let before = board.clone();

        assert!(!board.swap(1, 0));

        assert_eq!(board, before);
        assert_eq!(board.slots[0].title, "Tulis proposal");
        assert_eq!(board.slots[1].focus_minutes, 75);
    }

    #[test]
    fn an_empty_slot_cannot_be_dragged_over_a_task() {
        let mut board = Board::default();
        board.set_title(0, "Tulis proposal");
        board.set_minutes(1, 75);
        let before = board.clone();

        assert!(!board.move_to(1, 0));

        assert_eq!(board, before);
        assert_eq!(board.slots[0].title, "Tulis proposal");
        assert_eq!(board.slots[1].focus_minutes, 75);
    }

    #[test]
    fn a_titled_task_can_still_move_onto_an_empty_slot() {
        let mut board = Board::default();
        board.set_title(0, "Tulis proposal");
        board.set_minutes(0, 45);
        board.set_minutes(1, 75);

        assert!(board.move_to(0, 1));

        assert_eq!(board.slots[0].title, "");
        assert_eq!(board.slots[0].focus_minutes, 75);
        assert_eq!(board.slots[1].title, "Tulis proposal");
        assert_eq!(board.slots[1].focus_minutes, 45);
    }

    #[test]
    fn move_to_shifts_the_slots_between_and_keeps_the_timer() {
        let mut board = Board::default();
        for index in 0..5 {
            board.set_title(index, &format!("tugas {index}"));
        }
        board.start(0, T0);
        assert!(board.move_to(0, 3));

        assert_eq!(
            board
                .slots
                .iter()
                .map(|s| s.title.as_str())
                .collect::<Vec<_>>()[..4],
            ["tugas 1", "tugas 2", "tugas 3", "tugas 0"]
        );
        assert_eq!(board.active_slot, Some(3));
        assert!(board.slots[3].timer.is_running());

        assert!(board.move_to(4, 1));
        assert_eq!(
            board
                .slots
                .iter()
                .map(|s| s.title.as_str())
                .collect::<Vec<_>>()[..5],
            ["tugas 1", "tugas 4", "tugas 2", "tugas 3", "tugas 0"]
        );
        assert_eq!(board.active_slot, Some(4));
        assert!(board.slots[4].timer.is_running());
        assert!(!board.move_to(2, 2));
    }

    #[test]
    fn normalize_repairs_a_board_loaded_from_disk() {
        let mut board = Board::default();
        board.slots[0].title = "x".repeat(80);
        board.slots[0].focus_minutes = 61;
        board.slots[0].timer = TimerState::Idle { remaining_secs: 0 };
        board.slots[1].title = "Dua".to_owned();
        board.slots[1].timer = TimerState::Running {
            ends_at_unix_ms: T0 + 60_000,
            total_secs: 1800,
        };
        board.slots[2].title = "Tiga".to_owned();
        board.slots[2].timer = TimerState::Running {
            ends_at_unix_ms: T0 + 90_000,
            total_secs: 1800,
        };
        board.active_slot = Some(2);

        board.normalize(T0);

        assert_eq!(board.slots[0].title.chars().count(), MAX_TITLE_CHARS);
        assert_eq!(board.slots[0].focus_minutes, 60);
        assert_eq!(board.slots[0].timer, TimerState::idle(60));
        assert!(!board.slots[1].timer.is_running());
        assert!(board.slots[2].timer.is_running());
        assert_eq!(board.active_slot, Some(2));
    }

    #[test]
    fn normalize_treats_a_zero_total_as_idle() {
        let mut board = Board::default();
        board.slots[0].title = "Tugas".to_owned();
        board.slots[0].timer = TimerState::Running {
            ends_at_unix_ms: T0 + 60_000,
            total_secs: 0,
        };
        board.active_slot = Some(0);

        board.normalize(T0);

        assert_eq!(board.slots[0].timer, TimerState::idle(DEFAULT_MINUTES));
        assert!(board.active_slot.is_none());
    }

    #[test]
    fn normalize_clamps_running_timers_and_their_total() {
        let mut board = Board::default();
        board.slots[0].title = "Tugas".to_owned();
        board.slots[0].timer = TimerState::Running {
            ends_at_unix_ms: i64::MAX,
            total_secs: 1,
        };
        board.active_slot = Some(0);

        board.normalize(T0);

        assert_eq!(
            board.slots[0].timer,
            TimerState::Running {
                ends_at_unix_ms: T0 + 30 * 60 * 1000,
                total_secs: 30 * 60,
            }
        );
    }

    #[test]
    fn normalize_clears_blank_slots_and_orphan_active_timer() {
        let mut board = Board::default();
        board.slots[0].title = "   ".to_owned();
        board.slots[0].timer = TimerState::Running {
            ends_at_unix_ms: T0 + 60_000,
            total_secs: 1800,
        };
        board.active_slot = Some(0);

        board.normalize(T0);
        assert_eq!(board.active_slot, None);
        assert_eq!(board.slots[0].timer, TimerState::idle(DEFAULT_MINUTES));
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
