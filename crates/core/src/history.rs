use serde::{Deserialize, Serialize};

/// Keep at most 5000 completed tasks on disk.
pub const MAX_HISTORY: usize = 5000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    /// Local wall-clock time when the task was completed, in Unix milliseconds.
    pub completed_at_unix_ms: i64,
    pub title: String,
    pub planned_minutes: u16,
    pub focused_minutes: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub entries: Vec<HistoryEntry>,
}

impl History {
    /// Append one entry, dropping the oldest when the cap is reached.
    pub fn push(&mut self, entry: HistoryEntry) {
        if self.entries.len() >= MAX_HISTORY {
            self.entries.remove(0);
        }
        self.entries.push(entry);
    }

    /// Remove and return the newest entry. Used by the 5-second undo.
    pub fn undo_last(&mut self) -> Option<HistoryEntry> {
        self.entries.pop()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn latest(&self) -> Option<&HistoryEntry> {
        self.entries.last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str) -> HistoryEntry {
        HistoryEntry {
            completed_at_unix_ms: 0,
            title: title.to_owned(),
            planned_minutes: 30,
            focused_minutes: 30,
        }
    }

    #[test]
    fn history_keeps_the_newest_entries() {
        let mut history = History::default();
        for i in 0..(MAX_HISTORY + 10) {
            history.push(entry(&format!("tugas {i}")));
        }
        assert_eq!(history.len(), MAX_HISTORY);
        assert_eq!(history.entries[0].title, "tugas 10");
        assert_eq!(
            history.latest().unwrap().title,
            format!("tugas {}", MAX_HISTORY + 9)
        );
    }

    #[test]
    fn undo_removes_the_latest_entry() {
        let mut history = History::default();
        history.push(entry("pertama"));
        history.push(entry("kedua"));

        let undone = history.undo_last().unwrap();
        assert_eq!(undone.title, "kedua");
        assert_eq!(history.len(), 1);
        assert_eq!(history.latest().unwrap().title, "pertama");
        assert!(history.undo_last().is_some());
        assert!(history.undo_last().is_none());
    }
}
