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

    /// Newest first, the order the history panel reads.
    pub fn newest_first(&self) -> impl Iterator<Item = &HistoryEntry> {
        self.entries.iter().rev()
    }

    /// Newest first, optionally limited to one local calendar day.
    pub fn matching_newest_first(&self, day: Option<&str>) -> Vec<&HistoryEntry> {
        self.newest_first()
            .filter(|entry| day.is_none_or(|day| entry.local_day() == day))
            .collect()
    }
}

impl HistoryEntry {
    /// Local calendar day, e.g. `2026-12-02`.
    pub fn local_day(&self) -> String {
        local_day(self.completed_at_unix_ms)
    }
}

/// Local calendar day for a Unix millisecond stamp.
pub fn local_day(unix_ms: i64) -> String {
    use chrono::{Local, TimeZone};
    Local
        .timestamp_millis_opt(unix_ms)
        .single()
        .map(|time| time.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// Labels the UI supplies for the plain-text copy body.
#[derive(Debug, Clone, Copy)]
pub struct TextLabels<'a> {
    pub planned: &'a str,
    pub focused: &'a str,
    pub minutes: &'a str,
    pub untitled: &'a str,
}

/// Plain-text copy body for the selected entries, one line per task.
///
/// The clipboard keeps the same order as the panel and stays free of tabs or
/// markup, so it pastes cleanly into a note or a message. Each line carries the
/// planned and focused minutes, matching the CSV columns.
pub fn to_text(entries: &[&HistoryEntry], labels: TextLabels<'_>) -> String {
    let mut text = String::new();
    for entry in entries {
        let title = if entry.title.trim().is_empty() {
            labels.untitled
        } else {
            entry.title.trim()
        };
        text.push_str(&local_stamp(entry.completed_at_unix_ms));
        text.push_str(" — ");
        text.push_str(title);
        text.push_str(&format!(
            " · {} {} {} · {} {} {}",
            entry.planned_minutes,
            labels.minutes,
            labels.planned,
            entry.focused_minutes,
            labels.minutes,
            labels.focused,
        ));
        text.push('\n');
    }
    text
}

/// CSV body for the selected entries, with a UTF-8 BOM so Excel opens it
/// correctly. Titles are quoted and escaped.
pub fn to_csv(entries: &[&HistoryEntry]) -> String {
    let mut text = String::from("\u{feff}completed_at,title,planned_minutes,focused_minutes\n");
    for entry in entries {
        text.push_str(&csv_field(&local_stamp(entry.completed_at_unix_ms)));
        text.push(',');
        text.push_str(&csv_field(&entry.title));
        text.push(',');
        text.push_str(&entry.planned_minutes.to_string());
        text.push(',');
        text.push_str(&entry.focused_minutes.to_string());
        text.push('\n');
    }
    text
}

fn csv_field(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

/// Local time for a history row, e.g. `2026-12-01 09:14`.
///
/// Kept in the core so the UI crate stays free of chrono and every surface
/// formats the stamp the same way.
pub fn local_stamp(unix_ms: i64) -> String {
    use chrono::{Local, TimeZone};
    Local
        .timestamp_millis_opt(unix_ms)
        .single()
        .map(|time| time.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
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

    #[test]
    fn matching_filters_by_local_day() {
        let mut history = History::default();
        let mut first = entry("pertama");
        first.completed_at_unix_ms = 1_700_000_000_000;
        let mut second = entry("kedua");
        second.completed_at_unix_ms = first.completed_at_unix_ms + 24 * 60 * 60 * 1000;
        history.push(first.clone());
        history.push(second.clone());

        let all = history.matching_newest_first(None);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].title, "kedua");

        let day = first.local_day();
        let filtered = history.matching_newest_first(Some(&day));
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].title, "pertama");
        assert!(history.matching_newest_first(Some("1999-01-01")).is_empty());
    }

    #[test]
    fn plain_text_has_one_line_per_task() {
        let mut history = History::default();
        let mut task = entry("Tulis proposal");
        task.completed_at_unix_ms = 1_700_000_000_000;
        history.push(task);
        history.push(entry("Balas email"));

        let rows = history.matching_newest_first(None);
        let text = to_text(
            &rows,
            TextLabels {
                planned: "rencana",
                focused: "fokus",
                minutes: "mnt",
                untitled: "(tanpa judul)",
            },
        );
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("Balas email"));
        assert!(lines[1].contains("Tulis proposal"));
        assert!(lines[1].contains(" — "));
        assert!(lines[1].contains("30 mnt rencana"));
        assert!(lines[1].contains("30 mnt fokus"));
    }

    #[test]
    fn csv_has_a_bom_and_escapes_titles() {
        let mut history = History::default();
        let mut task = entry("Tulis, \"rapi\"");
        task.completed_at_unix_ms = 1_700_000_000_000;
        history.push(task);
        let rows = history.matching_newest_first(None);
        let csv = to_csv(&rows);

        assert!(csv.starts_with('\u{feff}'));
        assert!(csv.contains("completed_at,title,planned_minutes,focused_minutes"));
        assert!(csv.contains("\"Tulis, \"\"rapi\"\"\""));
        assert!(csv.ends_with('\n'));
    }
}
