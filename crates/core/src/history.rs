use serde::{Deserialize, Serialize};

use crate::board::truncate_title;
use crate::timer::clamp_minutes;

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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub entries: Vec<HistoryEntry>,
    /// Changes whenever the history is modified. The UI uses this to cache
    /// date filters instead of formatting every entry on every frame.
    #[serde(skip)]
    revision: u64,
}

impl PartialEq for History {
    fn eq(&self, other: &Self) -> bool {
        // Revisions are an in-memory cache detail, not persisted data.
        self.entries == other.entries
    }
}

impl Eq for History {}

impl History {
    /// Append one entry, dropping the oldest when the cap is reached.
    pub fn push(&mut self, entry: HistoryEntry) {
        let overflow = self.entries.len().saturating_sub(MAX_HISTORY - 1);
        if overflow > 0 {
            self.entries.drain(..overflow);
        }
        self.entries.push(entry);
        self.bump_revision();
    }

    /// Remove and return the newest entry. Used by the 5-second undo.
    pub fn undo_last(&mut self) -> Option<HistoryEntry> {
        let entry = self.entries.pop();
        if entry.is_some() {
            self.bump_revision();
        }
        entry
    }

    /// Remove every completed session. The revision keeps moving forward so a
    /// UI cache cannot mistake the empty history for an older, unmodified one.
    pub fn clear(&mut self) {
        if !self.entries.is_empty() {
            self.entries.clear();
            self.bump_revision();
        }
    }

    /// Monotonic in-memory revision for cache invalidation.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Make history loaded from disk safe to use: cap the list, strip control
    /// characters from titles, snap durations to supported values, and stop
    /// focused minutes from exceeding the planned duration.
    pub fn normalize(&mut self) {
        let overflow = self.entries.len().saturating_sub(MAX_HISTORY);
        if overflow > 0 {
            self.entries.drain(..overflow);
        }
        for entry in &mut self.entries {
            entry.title = truncate_title(&entry.title);
            entry.planned_minutes = clamp_minutes(entry.planned_minutes);
            entry.focused_minutes = entry.focused_minutes.min(u32::from(entry.planned_minutes));
        }
        self.bump_revision();
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.wrapping_add(1);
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
        let title = single_line(&entry.title);
        let title = if title.is_empty() {
            labels.untitled
        } else {
            title.as_str()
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
        text.push_str(&csv_field(&single_line(&entry.title)));
        text.push(',');
        text.push_str(&entry.planned_minutes.to_string());
        text.push(',');
        text.push_str(&entry.focused_minutes.to_string());
        text.push('\n');
    }
    text
}

/// Neutralise spreadsheet formulas before quoting. A title such as `=1+1`
/// must stay text when the CSV is opened in Excel or LibreOffice.
fn csv_field(value: &str) -> String {
    let mut value = value.to_owned();
    if value
        .chars()
        .next()
        .is_some_and(|first| matches!(first, '=' | '+' | '-' | '@' | '\t' | '\r' | '\n'))
    {
        value.insert(0, '\'');
    }
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value
    }
}

/// Replace embedded line breaks and other control characters so a title can
/// never break the one-line copy format or a CSV row.
fn single_line(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect::<String>()
        .trim()
        .to_owned()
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
        .unwrap_or_else(|| "—".to_owned())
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

    #[test]
    fn csv_neutralises_spreadsheet_formulas() {
        let mut history = History::default();
        for title in ["=1+1", "+1+1", "-1+1", "@SUM(A1)", "\t=1+1", "\r=1+1"] {
            history.push(entry(title));
        }
        let rows = history.matching_newest_first(None);
        let csv = to_csv(&rows);

        for line in csv.lines().skip(1) {
            let title = line.split(',').nth(1).unwrap_or_default();
            assert!(
                title.starts_with('\'') || title.starts_with("\"'"),
                "formula prefix was not neutralised: {line:?}"
            );
        }
    }

    #[test]
    fn copied_text_never_contains_embedded_newlines() {
        let mut history = History::default();
        history.push(entry("Tulis\nproposal\r\nbaru"));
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

        assert_eq!(text.lines().count(), 1);
        assert!(text.contains("Tulis proposal  baru"));
    }

    #[test]
    fn normalize_caps_sanitizes_and_clamps_history() {
        let mut history = History::default();
        for index in 0..(MAX_HISTORY + 2) {
            history.entries.push(entry(&format!("tugas {index}")));
        }
        // Normalise drains the oldest entries first, so put the damaged entry
        // at the end where it is guaranteed to survive the cap.
        let damaged = history.entries.last_mut().unwrap();
        damaged.title = format!("{}\nrusak", "x".repeat(80));
        damaged.planned_minutes = 999;
        damaged.focused_minutes = 999;

        history.normalize();

        assert_eq!(history.len(), MAX_HISTORY);
        let damaged = history.entries.last().unwrap();
        assert_eq!(damaged.title.chars().count(), 60);
        assert!(!damaged.title.contains('\n'));
        assert_eq!(damaged.planned_minutes, 120);
        assert_eq!(damaged.focused_minutes, 120);
        assert!(history.revision() > 0);
    }

    #[test]
    fn revision_changes_only_when_history_changes() {
        let mut history = History::default();
        let start = history.revision();
        history.push(entry("pertama"));
        let after_push = history.revision();
        assert_ne!(start, after_push);

        assert!(history.undo_last().is_some());
        assert_ne!(after_push, history.revision());
        let after_undo = history.revision();
        assert!(history.undo_last().is_none());
        assert_eq!(after_undo, history.revision());
    }

    #[test]
    fn clear_removes_entries_and_moves_the_revision_forward() {
        let mut history = History::default();
        history.push(entry("pertama"));
        history.push(entry("kedua"));
        let before = history.revision();

        history.clear();

        assert!(history.is_empty());
        assert!(history.revision() > before);

        let after = history.revision();
        history.clear();
        assert_eq!(history.revision(), after);
    }

    #[test]
    fn invalid_timestamps_render_as_a_dash() {
        assert_eq!(local_stamp(i64::MAX), "—");
    }
}
