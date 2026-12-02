//! The history panel and the 5-second undo toast.
//!
//! Both are drawn inside the main window. The panel is a modal, the toast is a
//! full-width bar pinned to the bottom, and neither one needs a second window.

use std::collections::BTreeSet;

use chrono::{Datelike, Local, NaiveDate};
use egui::{
    pos2, Align, Align2, Color32, CornerRadius, Id, Layout, Margin, RichText, Stroke, Vec2,
};
use pungkas_core::{local_stamp, to_csv, to_text, History, HistoryEntry};

use crate::i18n::{Lang, Strings};
use crate::theme;

/// How many history rows one page holds.
pub const PAGE_SIZE: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum HistoryAction {
    #[default]
    None,
    Close,
    /// Copy the filtered entries to the clipboard.
    Copy {
        text: String,
        count: usize,
    },
    /// Save the filtered entries as CSV through the native dialog.
    Export {
        csv: String,
    },
}

/// Persistent panel state. The app resets it whenever the panel is opened, so
/// the date filter always starts at "all dates".
#[derive(Debug, Default, Clone)]
pub struct HistoryState {
    pub day: Option<String>,
    pub page: usize,
    /// Month shown by the calendar, as `YYYY-MM`.
    pub month: String,
    pub message: Option<String>,
    pub message_is_error: bool,
}

impl HistoryState {
    pub fn reset(&mut self) {
        self.day = None;
        self.page = 0;
        self.month.clear();
        self.message = None;
        self.message_is_error = false;
    }

    pub fn set_message(&mut self, text: String) {
        self.message = Some(text);
        self.message_is_error = false;
    }

    pub fn set_error(&mut self, text: String) {
        self.message = Some(text);
        self.message_is_error = true;
    }
}

/// The history modal, newest first, filtered by one local calendar day.
pub fn show(
    ui: &mut egui::Ui,
    lang: Lang,
    history: &History,
    state: &mut HistoryState,
) -> HistoryAction {
    let strings = lang.strings();
    let dark = ui.visuals().dark_mode;
    let mut action = HistoryAction::None;
    let accent = theme::quadrant_accent(pungkas_core::Quadrant::Q3, dark);

    let days: BTreeSet<String> = history
        .newest_first()
        .map(HistoryEntry::local_day)
        .collect();
    let filtered = history.matching_newest_first(state.day.as_deref());
    let pages = filtered.len().div_ceil(PAGE_SIZE).max(1);
    state.page = state.page.min(pages - 1);

    let frame = egui::Frame::new()
        .fill(theme::background(dark))
        .stroke(Stroke::new(1.5, theme::edge(dark)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12));

    let response = egui::Modal::new(Id::unique("pungkas-history"))
        .frame(frame)
        .backdrop_color(Color32::from_black_alpha(160))
        .show(ui.ctx(), |ui| {
            ui.set_width(340.0);
            ui.set_max_height(520.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(strings.history)
                        .size(18.0)
                        .strong()
                        .color(theme::ink(dark)),
                );
                ui.label(
                    RichText::new(
                        strings
                            .history_count
                            .replace("{}", &filtered.len().to_string()),
                    )
                    .size(11.5)
                    .color(theme::muted(dark)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("×").size(16.0))
                                .min_size(Vec2::new(26.0, 24.0)),
                        )
                        .on_hover_text(strings.close)
                        .clicked()
                    {
                        action = HistoryAction::Close;
                    }
                });
            });

            ui.add_space(2.0);
            ui.label(
                RichText::new(strings.history_hint)
                    .size(11.5)
                    .color(theme::muted(dark)),
            );
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(4.0);

            filter_row(ui, strings, dark, accent, state, &days);
            ui.add_space(4.0);
            action_row(ui, strings, dark, &filtered, &mut action);

            if let Some(message) = &state.message {
                ui.add_space(2.0);
                ui.label(
                    RichText::new(message)
                        .size(11.0)
                        .color(if state.message_is_error {
                            theme::finished(dark)
                        } else {
                            theme::muted(dark)
                        }),
                );
            }

            ui.add_space(4.0);

            if history.is_empty() {
                empty_note(ui, strings.history_empty, dark);
                return;
            }
            if filtered.is_empty() {
                empty_note(ui, strings.history_empty_day, dark);
                return;
            }

            let start = state.page * PAGE_SIZE;
            let end = (start + PAGE_SIZE).min(filtered.len());
            egui::ScrollArea::vertical()
                .max_height(292.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for entry in &filtered[start..end] {
                        row(ui, entry, strings, dark, accent, 36.0);
                    }
                });

            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
            pagination(ui, strings, dark, state, pages);
        });

    if response.should_close() {
        action = HistoryAction::Close;
    }
    action
}

fn filter_row(
    ui: &mut egui::Ui,
    strings: &Strings,
    dark: bool,
    accent: Color32,
    state: &mut HistoryState,
    days: &BTreeSet<String>,
) {
    ui.horizontal(|ui| {
        let label = state.day.as_deref().unwrap_or(strings.history_all_dates);
        let button = egui::Button::new(
            RichText::new(format!("{}: {label}", strings.history_calendar))
                .size(12.0)
                .color(theme::ink(dark)),
        )
        .min_size(Vec2::new(150.0, 26.0));
        let response = ui.add(button);
        response.clone().on_hover_text(strings.history_date_filter);

        egui::Popup::menu(&response)
            .width(226.0)
            .show(|ui| calendar(ui, strings, dark, accent, state, days));

        if state.day.is_some()
            && ui
                .add(
                    egui::Button::new(
                        RichText::new(strings.history_all_dates)
                            .size(11.5)
                            .color(theme::muted(dark)),
                    )
                    .frame(false),
                )
                .clicked()
        {
            state.day = None;
            state.page = 0;
            state.message = None;
        }
    });
}

fn action_row(
    ui: &mut egui::Ui,
    strings: &Strings,
    dark: bool,
    filtered: &[&HistoryEntry],
    action: &mut HistoryAction,
) {
    ui.horizontal(|ui| {
        let enabled = !filtered.is_empty();
        if ui
            .add_enabled(
                enabled,
                egui::Button::new(RichText::new(strings.history_copy).size(11.5)),
            )
            .clicked()
        {
            *action = HistoryAction::Copy {
                text: to_text(filtered),
                count: filtered.len(),
            };
        }
        if ui
            .add_enabled(
                enabled,
                egui::Button::new(RichText::new(strings.history_export).size(11.5)),
            )
            .clicked()
        {
            *action = HistoryAction::Export {
                csv: to_csv(filtered),
            };
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(strings.history_export_hint)
                    .size(10.5)
                    .color(theme::muted(dark)),
            );
        });
    });
}

fn empty_note(ui: &mut egui::Ui, text: &str, dark: bool) {
    ui.add_space(16.0);
    ui.label(RichText::new(text).size(13.0).color(theme::muted(dark)));
    ui.add_space(16.0);
}

fn pagination(
    ui: &mut egui::Ui,
    strings: &Strings,
    dark: bool,
    state: &mut HistoryState,
    pages: usize,
) {
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                state.page > 0,
                egui::Button::new(RichText::new("<").size(13.0)),
            )
            .on_hover_text(strings.history_previous)
            .clicked()
        {
            state.page -= 1;
        }

        let label = strings
            .history_page
            .replacen("{}", &(state.page + 1).to_string(), 1)
            .replacen("{}", &pages.to_string(), 1);
        ui.label(RichText::new(label).size(11.5).color(theme::muted(dark)));

        if ui
            .add_enabled(
                state.page + 1 < pages,
                egui::Button::new(RichText::new(">").size(13.0)),
            )
            .on_hover_text(strings.history_next)
            .clicked()
        {
            state.page += 1;
        }
    });
}

fn calendar(
    ui: &mut egui::Ui,
    strings: &Strings,
    dark: bool,
    accent: Color32,
    state: &mut HistoryState,
    days: &BTreeSet<String>,
) {
    let today = Local::now().date_naive();
    let selected = state
        .day
        .as_deref()
        .and_then(|day| NaiveDate::parse_from_str(day, "%Y-%m-%d").ok());
    let mut month = month_start(state, selected, today);

    ui.horizontal(|ui| {
        if ui
            .add(egui::Button::new(RichText::new("<").size(13.0)).frame(false))
            .clicked()
        {
            month = shift_month(month, -1);
            state.month = month.format("%Y-%m").to_string();
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(egui::Button::new(RichText::new(">").size(13.0)).frame(false))
                .clicked()
            {
                month = shift_month(month, 1);
                state.month = month.format("%Y-%m").to_string();
            }
        });
        ui.label(
            RichText::new(format!(
                "{} {}",
                strings.months[month.month0() as usize],
                month.year()
            ))
            .size(12.0)
            .strong()
            .color(theme::ink(dark)),
        );
    });

    ui.add_space(2.0);
    egui::Grid::new(("pungkas-calendar", state.month.as_str()))
        .num_columns(7)
        .spacing(Vec2::new(1.0, 1.0))
        .show(ui, |ui| {
            for weekday in strings.weekdays {
                ui.allocate_ui_with_layout(
                    Vec2::new(28.0, 14.0),
                    Layout::centered_and_justified(egui::Direction::TopDown),
                    |ui| {
                        ui.label(RichText::new(weekday).size(9.5).color(theme::muted(dark)));
                    },
                );
            }
            ui.end_row();

            let offset = month.weekday().num_days_from_monday() as usize;
            for _ in 0..offset {
                ui.label("");
            }
            let mut column = offset;
            for day in 1..=days_in_month(month) {
                let date = NaiveDate::from_ymd_opt(month.year(), month.month(), day)
                    .expect("day comes from the month length");
                let key = date.format("%Y-%m-%d").to_string();
                let has_entries = days.contains(&key);
                let is_selected = state.day.as_deref() == Some(key.as_str());
                let is_today = date == today;
                let color = if is_selected {
                    theme::background(dark)
                } else if has_entries {
                    theme::ink(dark)
                } else {
                    theme::muted(dark)
                };
                let mut text = RichText::new(day.to_string()).size(11.0).color(color);
                if is_today {
                    text = text.strong();
                }
                let button = egui::Button::new(text)
                    .frame(is_selected)
                    .fill(if is_selected {
                        accent
                    } else {
                        Color32::TRANSPARENT
                    })
                    .min_size(Vec2::new(28.0, 22.0));
                if ui.add(button).clicked() {
                    state.day = Some(key);
                    state.page = 0;
                    state.month = month.format("%Y-%m").to_string();
                    state.message = None;
                    ui.close();
                }
                column += 1;
                if column.is_multiple_of(7) {
                    ui.end_row();
                }
            }
        });
}

fn month_start(state: &HistoryState, selected: Option<NaiveDate>, today: NaiveDate) -> NaiveDate {
    if let Ok(parsed) = NaiveDate::parse_from_str(&format!("{}-01", state.month), "%Y-%m-%d") {
        return parsed;
    }
    let base = selected.unwrap_or(today);
    NaiveDate::from_ymd_opt(base.year(), base.month(), 1).unwrap_or(today)
}

fn shift_month(month: NaiveDate, delta: i32) -> NaiveDate {
    let zero = month.year() * 12 + month.month0() as i32 + delta;
    let year = zero.div_euclid(12);
    let month_index = zero.rem_euclid(12) as u32 + 1;
    NaiveDate::from_ymd_opt(year, month_index, 1).unwrap_or(month)
}

fn days_in_month(month: NaiveDate) -> u32 {
    let next = shift_month(month, 1);
    (next - month).num_days() as u32
}

fn row(
    ui: &mut egui::Ui,
    entry: &HistoryEntry,
    strings: &Strings,
    dark: bool,
    accent: Color32,
    height: f32,
) {
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), height),
        Layout::left_to_right(Align::Center),
        |ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
            ui.painter().circle_filled(dot.center(), 3.0, accent);
            ui.add_space(2.0);
            ui.vertical(|ui| {
                let title = if entry.title.trim().is_empty() {
                    strings.untitled_task
                } else {
                    entry.title.as_str()
                };
                ui.add(
                    egui::Label::new(
                        RichText::new(title)
                            .size(13.0)
                            .strong()
                            .color(theme::ink(dark)),
                    )
                    .truncate(),
                );
                ui.label(
                    RichText::new(meta(entry, strings))
                        .size(11.0)
                        .color(theme::muted(dark)),
                );
            });
        },
    );
}

fn meta(entry: &HistoryEntry, strings: &Strings) -> String {
    format!(
        "{} · {} {} {} · {} {} {}",
        local_stamp(entry.completed_at_unix_ms),
        entry.planned_minutes,
        strings.minutes,
        strings.history_planned,
        entry.focused_minutes,
        strings.minutes,
        strings.history_focused,
    )
}

/// The undo bar. Returns `true` when the user presses undo.
///
/// `seconds` is the whole seconds left in the five-second window and
/// `progress` is the remaining fraction, drawn as the bottom progress bar.
pub fn undo_toast(ui: &mut egui::Ui, lang: Lang, title: &str, seconds: u32, progress: f32) -> bool {
    let strings = lang.strings();
    let dark = ui.visuals().dark_mode;
    let mut undone = false;
    let width = (ui.ctx().content_rect().width() - 16.0).max(280.0);
    let fill = theme::ink(dark);
    let fg = theme::background(dark);

    egui::Area::new(Id::unique("pungkas-undo"))
        .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -8.0))
        // Above the board, below the modal overlays.
        .order(egui::Order::Middle)
        .show(ui.ctx(), |ui| {
            let frame = egui::Frame::new()
                .fill(fill)
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(12, 7))
                .show(ui, |ui| {
                    ui.set_width(width - 24.0);
                    ui.horizontal(|ui| {
                        let button_width = 96.0;
                        let text_width = (ui.available_width() - button_width - 10.0).max(40.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(text_width, 30.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.label(RichText::new(strings.task_completed).size(10.5).color(
                                    Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 190),
                                ));
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(if title.trim().is_empty() {
                                            strings.untitled_task
                                        } else {
                                            title
                                        })
                                        .size(12.5)
                                        .strong()
                                        .color(fg),
                                    )
                                    .truncate(),
                                );
                            },
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let label = format!("{} ({seconds})", strings.undo);
                            let button =
                                egui::Button::new(RichText::new(label).size(12.0).color(fill))
                                    .fill(fg)
                                    .min_size(Vec2::new(button_width, 26.0));
                            if ui.add(button).clicked() {
                                undone = true;
                            }
                        });
                    });
                });

            let rect = frame.response.rect;
            let track = egui::Rect::from_min_max(
                pos2(rect.left() + 3.0, rect.bottom() - 3.5),
                pos2(rect.right() - 3.0, rect.bottom() - 0.5),
            );
            ui.painter().rect_filled(
                track,
                CornerRadius::same(1),
                Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 46),
            );
            let done = egui::Rect::from_min_max(
                track.min,
                pos2(
                    track.left() + track.width() * progress.clamp(0.0, 1.0),
                    track.bottom(),
                ),
            );
            ui.painter().rect_filled(done, CornerRadius::same(1), fg);
        });

    undone
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};
    use pungkas_core::HistoryEntry;

    fn entry(title: &str, minutes: u16) -> HistoryEntry {
        HistoryEntry {
            completed_at_unix_ms: 1_700_000_000_000,
            title: title.to_owned(),
            planned_minutes: minutes,
            focused_minutes: u32::from(minutes),
        }
    }

    #[test]
    fn empty_history_says_so() {
        let history = History::default();
        let mut state = HistoryState::default();
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, Lang::Id, &history, &mut state);
        });
        harness.run();

        let _ = harness.get_by_label("Belum ada riwayat.");
    }

    #[test]
    fn rows_show_the_title_and_the_breakdown() {
        let mut history = History::default();
        history.push(entry("Tulis proposal", 30));
        let mut state = HistoryState::default();
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, Lang::Id, &history, &mut state);
        });
        harness.run();

        let _ = harness.get_by_label("Tulis proposal");
        let _ = harness.get_by_label("1 sesi");
        let _ = harness.get_by_label_contains("30 mnt rencana");
    }

    #[test]
    fn close_button_reports_the_action() {
        let history = History::default();
        let mut state = HistoryState::default();
        let action = std::cell::RefCell::new(HistoryAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, &history, &mut state);
            if next != HistoryAction::None {
                *action.borrow_mut() = next;
            }
        });
        harness.run();

        harness.get_by_label("×").click();
        harness.run();
        assert_eq!(*action.borrow(), HistoryAction::Close);
    }

    #[test]
    fn copy_returns_the_filtered_rows() {
        let mut history = History::default();
        history.push(entry("Tulis proposal", 30));
        history.push(entry("Balas email", 45));
        let mut state = HistoryState::default();
        let action = std::cell::RefCell::new(HistoryAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, &history, &mut state);
            if next != HistoryAction::None {
                *action.borrow_mut() = next;
            }
        });
        harness.run();

        harness.get_by_label("Salin").click();
        harness.run();
        let action = action.borrow().clone();
        match action {
            HistoryAction::Copy { text, count } => {
                assert_eq!(count, 2);
                assert!(text.contains("Tulis proposal"));
                assert!(text.contains("Balas email"));
            }
            other => panic!("unexpected action: {other:?}"),
        }
    }

    #[test]
    fn pagination_limits_each_page_to_ten_rows() {
        let mut history = History::default();
        for index in 0..12 {
            history.push(entry(&format!("tugas {index}"), 30));
        }
        let mut state = HistoryState::default();
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, Lang::Id, &history, &mut state);
        });
        harness.run();

        let _ = harness.get_by_label("1 / 2");
        harness.get_by_label(">").click();
        harness.run();
        let _ = harness.get_by_label("2 / 2");
    }

    #[test]
    fn toast_reports_undo() {
        let clicked = std::cell::Cell::new(false);
        let mut harness = Harness::new_ui(|ui| {
            if undo_toast(ui, Lang::Id, "Tulis proposal", 5, 0.8) {
                clicked.set(true);
            }
        });
        harness.run();

        let _ = harness.get_by_label("Tulis proposal");
        harness.get_by_label("Batalkan (5)").click();
        harness.run();
        assert!(clicked.get());
    }
}
