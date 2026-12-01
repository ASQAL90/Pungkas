//! The history panel and the 5-second undo toast.
//!
//! Both are drawn inside the main window. The panel is a modal, the toast is a
//! small area pinned to the bottom, and neither one needs a second window.

use egui::{Align, Align2, Color32, CornerRadius, Id, Layout, Margin, RichText, Stroke, Vec2};
use pungkas_core::{local_stamp, History};

use crate::i18n::{Lang, Strings};
use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HistoryAction {
    #[default]
    None,
    Close,
}

/// The history modal, newest first.
///
/// Rows are virtualised with [`egui::ScrollArea::show_rows`], so a history at
/// the 5000-entry cap costs the same per frame as a short one.
pub fn show(ui: &mut egui::Ui, lang: Lang, history: &History) -> HistoryAction {
    let strings = lang.strings();
    let dark = ui.visuals().dark_mode;
    let mut action = HistoryAction::None;
    let accent = theme::quadrant_accent(pungkas_core::Quadrant::Q3, dark);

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
            ui.set_max_height(500.0);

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
                            .replace("{}", &history.len().to_string()),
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

            if history.is_empty() {
                ui.add_space(12.0);
                ui.label(
                    RichText::new(strings.history_empty)
                        .size(13.0)
                        .color(theme::muted(dark)),
                );
                return;
            }

            let rows: Vec<_> = history.newest_first().collect();
            let row_height = 36.0;
            egui::ScrollArea::vertical()
                .max_height(376.0)
                .auto_shrink([false, false])
                .show_rows(ui, row_height, rows.len(), |ui, range| {
                    for index in range {
                        row(ui, rows[index], strings, dark, accent, row_height);
                    }
                });
        });

    if response.should_close() {
        action = HistoryAction::Close;
    }
    action
}

fn row(
    ui: &mut egui::Ui,
    entry: &pungkas_core::HistoryEntry,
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
                ui.label(
                    RichText::new(title)
                        .size(13.0)
                        .strong()
                        .color(theme::ink(dark)),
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

fn meta(entry: &pungkas_core::HistoryEntry, strings: &Strings) -> String {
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

/// The undo toast. Returns `true` when the user presses undo.
///
/// `seconds` is the whole seconds left in the five-second window; the caller
/// closes the toast when the window runs out.
pub fn undo_toast(ui: &mut egui::Ui, lang: Lang, title: &str, seconds: u32) -> bool {
    let strings = lang.strings();
    let dark = ui.visuals().dark_mode;
    let mut undone = false;

    egui::Area::new(Id::unique("pungkas-undo"))
        .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -12.0))
        // Above the board, below the modal overlays.
        .order(egui::Order::Middle)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(theme::background(dark))
                .stroke(Stroke::new(1.5, theme::edge(dark)))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(strings.task_completed)
                                    .size(11.0)
                                    .color(theme::muted(dark)),
                            );
                            ui.label(
                                RichText::new(if title.trim().is_empty() {
                                    strings.untitled_task
                                } else {
                                    title
                                })
                                .size(12.5)
                                .strong()
                                .color(theme::ink(dark)),
                            );
                        });
                        ui.add_space(10.0);
                        let label = format!("{} ({seconds})", strings.undo);
                        if ui
                            .add(
                                egui::Button::new(RichText::new(label).size(12.0))
                                    .min_size(Vec2::new(0.0, 24.0)),
                            )
                            .clicked()
                        {
                            undone = true;
                        }
                    });
                });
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
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, Lang::Id, &history);
        });
        harness.run();

        let _ = harness.get_by_label("Belum ada riwayat.");
    }

    #[test]
    fn rows_show_the_title_and_the_breakdown() {
        let mut history = History::default();
        history.push(entry("Tulis proposal", 30));
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, Lang::Id, &history);
        });
        harness.run();

        let _ = harness.get_by_label("Tulis proposal");
        let _ = harness.get_by_label("1 sesi");
        let _ = harness.get_by_label_contains("30 mnt rencana");
    }

    #[test]
    fn close_button_reports_the_action() {
        let history = History::default();
        let action = std::cell::Cell::new(HistoryAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, &history);
            if next != HistoryAction::None {
                action.set(next);
            }
        });
        harness.run();

        harness.get_by_label("×").click();
        harness.run();
        assert_eq!(action.get(), HistoryAction::Close);
    }

    #[test]
    fn toast_reports_undo() {
        let clicked = std::cell::Cell::new(false);
        let mut harness = Harness::new_ui(|ui| {
            if undo_toast(ui, Lang::Id, "Tulis proposal", 5) {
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
