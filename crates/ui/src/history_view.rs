//! The history panel and the 5-second undo toast.
//!
//! Both are drawn inside the main window. The panel is a modal, the toast is a
//! full-width bar pinned to the bottom, and neither one needs a second window.

use std::collections::BTreeSet;

use chrono::{Datelike, Local, NaiveDate};
use egui::{
    pos2, Align, Align2, Color32, CornerRadius, Id, Layout, Margin, PopupCloseBehavior, RichText,
    Sense, Stroke, Vec2,
};
use pungkas_core::{local_stamp, to_csv, to_text, History, HistoryEntry, TextLabels};

use crate::i18n::{Lang, Strings};
use crate::theme;
use crate::widgets::close_chip;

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

/// Cached filter result. Recomputed only when the history revision or the
/// selected day changes, not on every repaint.
#[derive(Debug, Clone)]
struct HistoryCache {
    revision: u64,
    day: Option<String>,
    days: BTreeSet<String>,
    /// Indices into `History::entries`, newest first.
    indices: Vec<usize>,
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
    cache: Option<HistoryCache>,
}

impl HistoryState {
    pub fn reset(&mut self) {
        self.day = None;
        self.page = 0;
        self.month.clear();
        self.message = None;
        self.message_is_error = false;
        self.cache = None;
    }

    fn cache_for(&mut self, history: &History) -> HistoryCache {
        if let Some(cache) = self.cache.take() {
            if cache.revision == history.revision() && cache.day == self.day {
                return cache;
            }
        }

        let days = history
            .newest_first()
            .map(HistoryEntry::local_day)
            .collect();
        let indices = history
            .entries
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, entry)| {
                self.day
                    .as_deref()
                    .is_none_or(|day| entry.local_day() == day)
            })
            .map(|(index, _)| index)
            .collect();
        HistoryCache {
            revision: history.revision(),
            day: self.day.clone(),
            days,
            indices,
        }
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

    let cache = state.cache_for(history);
    let pages = cache.indices.len().div_ceil(PAGE_SIZE).max(1);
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
                            .replace("{}", &cache.indices.len().to_string()),
                    )
                    .size(11.5)
                    .color(theme::muted(dark)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if close_chip(ui, dark, strings.close).clicked() {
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

            filter_row(ui, strings, dark, accent, state, &cache.days);
            ui.add_space(4.0);
            action_row(ui, strings, dark, &cache.indices, history, &mut action);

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
            if cache.indices.is_empty() {
                empty_note(ui, strings.history_empty_day, dark);
                return;
            }

            let start = state.page * PAGE_SIZE;
            let end = (start + PAGE_SIZE).min(cache.indices.len());
            egui::ScrollArea::vertical()
                .max_height(292.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for index in &cache.indices[start..end] {
                        row(ui, &history.entries[*index], strings, dark, accent, 36.0);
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
    state.cache = Some(cache);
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

        // A toggle popup rather than a menu: menu popups close on any click,
        // which made the month arrows dismiss the calendar. This one only
        // closes on an outside click or after a date is picked.
        let frame = egui::Frame::new()
            .fill(theme::background(dark))
            .stroke(Stroke::new(1.0, theme::edge(dark)))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(Margin::same(8));
        egui::Popup::from_toggle_button_response(&response)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .width(252.0)
            .gap(4.0)
            .frame(frame)
            .show(|ui| {
                ui.set_width(236.0);
                calendar(ui, strings, dark, accent, state, days);
            });

        if state.day.is_some()
            && ui
                .add(
                    egui::Button::new(
                        RichText::new(strings.history_all_dates)
                            .size(11.5)
                            .color(theme::ink(dark)),
                    )
                    .min_size(Vec2::new(0.0, 24.0)),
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
    indices: &[usize],
    history: &History,
    action: &mut HistoryAction,
) {
    ui.horizontal(|ui| {
        let enabled = !indices.is_empty();
        if ui
            .add_enabled(
                enabled,
                egui::Button::new(RichText::new(strings.history_copy).size(11.5)),
            )
            .clicked()
        {
            let filtered: Vec<&HistoryEntry> = indices
                .iter()
                .map(|index| &history.entries[*index])
                .collect();
            *action = HistoryAction::Copy {
                text: to_text(
                    &filtered,
                    TextLabels {
                        planned: strings.history_planned,
                        focused: strings.history_focused,
                        minutes: strings.minutes,
                        untitled: strings.untitled_task,
                    },
                ),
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
            let filtered: Vec<&HistoryEntry> = indices
                .iter()
                .map(|index| &history.entries[*index])
                .collect();
            *action = HistoryAction::Export {
                csv: to_csv(&filtered),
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
    let nav = Vec2::new(26.0, 24.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if calendar_nav(ui, dark, "<", strings.history_prev_month, nav).clicked() {
            month = shift_month(month, -1);
            state.month = month.format("%Y-%m").to_string();
        }
        // Reserve the middle column before the right arrow. Painting the
        // label at the centre of that column is deliberate: a justified
        // label stretches to the full column but still paints its text from
        // the left edge, which left the month sitting against the arrow.
        let label_width = (ui.available_width() - nav.x - 4.0).max(80.0);
        let (label_rect, label_response) =
            ui.allocate_exact_size(Vec2::new(label_width, nav.y), Sense::hover());
        let label = format!(
            "{} {}",
            strings.months[month.month0() as usize],
            month.year()
        );
        let galley = egui::WidgetText::from(
            RichText::new(&label)
                .size(12.5)
                .strong()
                .color(theme::ink(dark)),
        )
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Body,
        );
        ui.painter().galley(
            label_rect.center() - galley.size() * 0.5,
            galley,
            theme::ink(dark),
        );
        label_response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &label));
        if calendar_nav(ui, dark, ">", strings.history_next_month, nav).clicked() {
            month = shift_month(month, 1);
            state.month = month.format("%Y-%m").to_string();
        }
    });

    ui.add_space(4.0);
    egui::Grid::new(("pungkas-calendar", month.format("%Y-%m").to_string()))
        .num_columns(7)
        .spacing(Vec2::new(2.0, 2.0))
        .show(ui, |ui| {
            for (index, weekday) in strings.weekdays.iter().enumerate() {
                let weekend = index >= 5;
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(32.0, 16.0), Sense::hover());
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    *weekday,
                    egui::FontId::proportional(9.5),
                    if weekend { accent } else { theme::muted(dark) },
                );
                response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, *weekday));
            }
            ui.end_row();

            let offset = month.weekday().num_days_from_monday() as usize;
            for _ in 0..offset {
                ui.allocate_exact_size(Vec2::new(32.0, 28.0), Sense::hover());
            }

            let mut column = offset;
            for day in 1..=days_in_month(month) {
                let Some(date) = NaiveDate::from_ymd_opt(month.year(), month.month(), day) else {
                    continue;
                };
                let key = date.format("%Y-%m-%d").to_string();
                let has_entries = days.contains(&key);
                let is_selected = state.day.as_deref() == Some(key.as_str());
                let is_today = date == today;
                let weekend = column % 7 >= 5;

                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(32.0, 28.0), Sense::click());
                let hovered = response.hovered();
                let fill = if is_selected {
                    Some(accent)
                } else if hovered {
                    Some(Color32::from_rgba_unmultiplied(
                        accent.r(),
                        accent.g(),
                        accent.b(),
                        if dark { 40 } else { 30 },
                    ))
                } else if weekend {
                    Some(Color32::from_rgba_unmultiplied(
                        accent.r(),
                        accent.g(),
                        accent.b(),
                        if dark { 20 } else { 14 },
                    ))
                } else {
                    None
                };
                if let Some(fill) = fill {
                    ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
                }
                if is_today && !is_selected {
                    ui.painter().rect_stroke(
                        rect.shrink(1.0),
                        CornerRadius::same(4),
                        Stroke::new(1.2, accent),
                        egui::StrokeKind::Inside,
                    );
                }

                let color = if is_selected {
                    theme::background(dark)
                } else if has_entries {
                    theme::ink(dark)
                } else {
                    theme::muted(dark)
                };
                let text_y = if has_entries {
                    rect.center().y - 2.5
                } else {
                    rect.center().y
                };
                ui.painter().text(
                    pos2(rect.center().x, text_y),
                    Align2::CENTER_CENTER,
                    day.to_string(),
                    egui::FontId::proportional(if is_today || is_selected { 11.5 } else { 11.0 }),
                    color,
                );
                if has_entries {
                    ui.painter().circle_filled(
                        pos2(rect.center().x, rect.bottom() - 5.0),
                        1.6,
                        if is_selected {
                            theme::background(dark)
                        } else {
                            accent
                        },
                    );
                }

                let mut full_date = format!(
                    "{} {} {}",
                    day,
                    strings.months[month.month0() as usize],
                    month.year()
                );
                if has_entries {
                    full_date.push_str(" · ");
                    full_date.push_str(strings.history_marker_hint);
                }
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Button, true, is_selected, &full_date)
                });
                crate::cursor::pointing(&response);
                if response.clicked() {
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

    ui.add_space(5.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let (dot, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
        ui.painter().circle_filled(dot.center(), 2.0, accent);
        ui.label(
            RichText::new(strings.history_marker_hint)
                .size(10.0)
                .color(theme::muted(dark)),
        );
    });
}

fn calendar_nav(
    ui: &mut egui::Ui,
    dark: bool,
    label: &str,
    hint: &str,
    size: Vec2,
) -> egui::Response {
    let response = ui.add_sized(
        size,
        egui::Button::new(RichText::new(label).size(13.0).color(theme::ink(dark))),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    response.on_hover_text(hint)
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
    const UNDO_WINDOW_MS: f32 = 5_000.0;
    const ENTRANCE_MS: f32 = 160.0;

    let strings = lang.strings();
    let dark = ui.visuals().dark_mode;
    let mut undone = false;
    let width = (ui.ctx().content_rect().width() - 16.0).max(280.0);
    let fill = theme::ink(dark);
    let fg = theme::background(dark);

    // Slide up from just below the edge when the toast first appears. The
    // progress fraction is continuous, so the bar itself moves at the frame
    // rate instead of jumping once a second.
    let age = (1.0 - progress.clamp(0.0, 1.0)) * UNDO_WINDOW_MS;
    let t = (age / ENTRANCE_MS).clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - t).powi(3);
    let rise = (1.0 - ease) * 12.0;

    egui::Area::new(Id::unique("pungkas-undo"))
        .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -8.0 + rise))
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

        harness.get_by_label("Tutup").click();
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
                assert!(text.contains("30 mnt rencana"));
                assert!(text.contains("30 mnt fokus"));
            }
            other => panic!("unexpected action: {other:?}"),
        }
    }

    #[test]
    fn calendar_marks_days_with_history_and_keeps_navigation_open() {
        let mut history = History::default();
        history.push(entry("Tulis proposal", 30));
        let day = history.latest().unwrap().local_day();
        let date = NaiveDate::parse_from_str(&day, "%Y-%m-%d").unwrap();
        let strings = Lang::Id.strings();
        let marked = format!(
            "{} {} {} · {}",
            date.day(),
            strings.months[date.month0() as usize],
            date.year(),
            strings.history_marker_hint,
        );

        let mut state = HistoryState {
            month: day[..7].to_string(),
            ..HistoryState::default()
        };
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, Lang::Id, &history, &mut state);
        });
        harness.run();

        harness.get_by_label("Kalender: Semua tanggal").click();
        harness.run();

        let _ = harness.get_by_label(&marked);
        let _ = harness.get_by_label("Sab");
        let _ = harness.get_by_label("Min");
        let _ = harness.get_by_label("Ada riwayat");

        let month = format!("{} {}", strings.months[date.month0() as usize], date.year());
        let _ = harness.get_by_label(&month);

        harness.get_by_label("Bulan berikutnya").click();
        harness.run();

        let next = shift_month(
            NaiveDate::from_ymd_opt(date.year(), date.month(), 1).unwrap(),
            1,
        );
        let next_label = format!("{} {}", strings.months[next.month0() as usize], next.year());
        let _ = harness.get_by_label(&next_label);

        // Going back and picking the marked day must apply the filter and
        // dismiss the popup.
        harness.get_by_label("Bulan sebelumnya").click();
        harness.run();
        harness.get_by_label(&marked).click();
        harness.run();
        let _ = harness.get_by_label("Riwayat");
        drop(harness);
        assert_eq!(state.day.as_deref(), Some(day.as_str()));
    }

    #[test]
    fn calendar_month_label_is_centred_between_the_month_arrows() {
        let strings = Lang::Id.strings();
        let history = History::default();
        let mut state = HistoryState {
            month: "2026-12".to_owned(),
            ..HistoryState::default()
        };
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, Lang::Id, &history, &mut state);
        });
        harness.run();

        harness.get_by_label("Kalender: Semua tanggal").click();
        harness.run();

        let prev = harness.get_by_label(strings.history_prev_month).rect();
        let next = harness.get_by_label(strings.history_next_month).rect();
        let label = "Desember 2026";
        let painted_center = harness
            .output()
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("the month label should be painted");

        let midpoint = (prev.right() + next.left()) * 0.5;
        assert!(
            (painted_center.x - midpoint).abs() <= 1.5,
            "month text centre {} should sit between the arrows at {midpoint}",
            painted_center.x
        );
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
