use egui::{Align, Color32, CornerRadius, Layout, Margin, RichText, Vec2};
use pungkas_core::{Board, Quadrant, DURATIONS, MAX_TITLE_CHARS, SLOT_COUNT};

use crate::i18n::{Lang, Strings};
use crate::session_view::{self, BreakAction, BreakView, DndAction};
use crate::theme;

/// What the board asks the app to do after this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BoardResponse {
    /// The user pressed ✓ on a slot whose timer already finished. The app
    /// should open the finish review instead of clearing the slot.
    pub review_request: Option<usize>,
    /// The user pressed ▶ on another slot while a timer runs. The app should
    /// ask for confirmation before switching.
    pub switch_request: Option<usize>,
    pub break_action: BreakAction,
    pub dnd_action: DndAction,
}

/// Draw the whole board inside the provided root `Ui`.
pub fn show(
    ui: &mut egui::Ui,
    board: &mut Board,
    lang: &mut Lang,
    now_unix_ms: i64,
    show_dnd_reminder: bool,
    break_view: Option<BreakView>,
) -> BoardResponse {
    let dark = ui.visuals().dark_mode;
    let strings = lang.strings();
    let mut response = BoardResponse::default();

    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, theme::background(dark));
    ui.add_space(4.0);

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(strings.app_name)
                .size(17.0)
                .strong()
                .color(theme::ink(dark)),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .small_button(lang.button_label())
                .on_hover_text(strings.language)
                .clicked()
            {
                *lang = lang.toggle();
            }
        });
    });

    ui.add_space(4.0);

    if show_dnd_reminder {
        response.dnd_action = session_view::dnd_banner(ui, strings, dark);
        ui.add_space(4.0);
    }

    if let Some(view) = break_view {
        response.break_action = session_view::break_banner(ui, strings, dark, view);
        ui.add_space(4.0);
    }

    let gap = 8.0;
    let available = ui.available_height();
    let available = if available.is_finite() && available > 0.0 {
        available
    } else {
        520.0
    };
    let segment_height = ((available - gap * 3.0) / 4.0).max(84.0);

    for quadrant_index in 0..4 {
        let color = theme::quadrant(Quadrant::from_slot(quadrant_index * 2), dark);
        egui::Frame::new()
            .fill(color)
            .corner_radius(CornerRadius::same(3))
            .inner_margin(Margin::symmetric(6, 6))
            .show(ui, |ui| {
                ui.set_min_height((segment_height - 12.0).max(64.0));
                ui.horizontal_top(|ui| {
                    let label_height = ui.available_height();
                    vertical_label(
                        ui,
                        strings.categories[quadrant_index],
                        theme::ink(dark),
                        label_height,
                    )
                    .on_hover_text(strings.category_details[quadrant_index]);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        for row_index in 0..2 {
                            slot_row(
                                ui,
                                board,
                                quadrant_index * 2 + row_index,
                                now_unix_ms,
                                strings,
                                dark,
                                &mut response,
                            );
                        }
                    });
                });
            });
        if quadrant_index < 3 {
            ui.add_space(gap);
        }
    }

    response
}

/// Category label, drawn bottom-to-top along the left edge of a sticky note.
///
/// It is one widget with one accessible name, so screen readers and UI tests
/// see "Lakukan sekarang" instead of a pile of single letters.
fn vertical_label(ui: &mut egui::Ui, text: &str, color: Color32, height: f32) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(18.0, height.max(24.0)), egui::Sense::hover());

    let room = (rect.height() - 4.0).max(8.0);
    let mut font_size = 11.0_f32;
    let mut galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        egui::FontId::proportional(font_size),
        color,
    );
    if galley.size().x > room {
        font_size = (font_size * room / galley.size().x).clamp(7.5, 11.0);
        galley = ui.painter().layout_no_wrap(
            text.to_owned(),
            egui::FontId::proportional(font_size),
            color,
        );
    }

    if rect.is_positive() {
        let angle = -std::f32::consts::FRAC_PI_2;
        let center_offset = egui::emath::Rot2::from_angle(angle) * galley.rect.center().to_vec2();
        let shape = egui::epaint::TextShape::new(rect.center() - center_offset, galley, color)
            .with_angle(angle);
        ui.painter().add(shape);
    }

    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    response
}

fn slot_row(
    ui: &mut egui::Ui,
    board: &mut Board,
    index: usize,
    now_unix_ms: i64,
    strings: &Strings,
    dark: bool,
    response: &mut BoardResponse,
) {
    let running = board.slots[index].timer.is_running();
    let finished = board.slots[index].timer.is_finished();
    let remaining = board.slots[index].timer.remaining_secs(now_unix_ms);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;

        ui.add(
            egui::TextEdit::singleline(&mut board.slots[index].title)
                .hint_text(format!("{} {}", strings.task, index + 1))
                .char_limit(MAX_TITLE_CHARS)
                .desired_width(118.0),
        );

        let current_minutes = board.slots[index].focus_minutes;
        let mut selected_minutes = current_minutes;
        let combo = egui::ComboBox::from_id_salt(("minutes", index))
            .selected_text(format!("{current_minutes}"))
            .width(46.0)
            .show_ui(ui, |ui| {
                for duration in DURATIONS {
                    ui.selectable_value(&mut selected_minutes, duration, format!("{duration}"));
                }
            });
        // ComboBox only sets its current value, not a name. Give screen readers
        // and the UI test something to announce ("mnt 1").
        combo.response.widget_info(|| {
            let mut info = egui::WidgetInfo::new(egui::Role::ComboBox);
            info.label = Some(format!("{} {}", strings.minutes, index + 1));
            info.current_text_value = Some(current_minutes.to_string());
            info
        });
        if selected_minutes != current_minutes {
            board.set_minutes(index, selected_minutes);
        }

        let time_text = if finished {
            strings.finished.to_owned()
        } else {
            format_time(remaining)
        };
        let time_color = if finished {
            theme::finished(dark)
        } else {
            theme::ink(dark)
        };
        ui.add_sized(
            Vec2::new(46.0, 20.0),
            egui::Label::new(
                RichText::new(time_text)
                    .monospace()
                    .size(13.0)
                    .color(time_color),
            ),
        );

        let play_label = if running { "||" } else { ">" };
        let play_hint = if running {
            strings.pause
        } else {
            strings.start
        };
        let play = ui
            .add_sized(Vec2::new(26.0, 22.0), egui::Button::new(play_label))
            .on_hover_text(play_hint);
        play.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, play_hint));
        if play.clicked() {
            if board.would_switch(index) {
                // Do not pause the running timer until the user confirms.
                response.switch_request = Some(index);
            } else {
                board.toggle(index, now_unix_ms);
            }
        }

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if ui
                .add_enabled(
                    index > 0,
                    egui::Button::new("^").min_size(Vec2::new(24.0, 17.0)),
                )
                .on_hover_text(strings.up)
                .clicked()
            {
                board.swap(index, index - 1);
            }
            if ui
                .add_enabled(
                    index + 1 < SLOT_COUNT,
                    egui::Button::new("v").min_size(Vec2::new(24.0, 17.0)),
                )
                .on_hover_text(strings.down)
                .clicked()
            {
                board.swap(index, index + 1);
            }
        });

        let can_complete = !board.slots[index].title.is_empty() || running;
        if ui
            .add_enabled(
                can_complete,
                egui::Button::new(RichText::new("OK").size(11.0)).min_size(Vec2::new(28.0, 28.0)),
            )
            .on_hover_text(strings.done)
            .clicked()
        {
            if finished {
                // A finished timer must go through the two-step review.
                response.review_request = Some(index);
            } else {
                board.complete(index, now_unix_ms);
            }
        }
    });
}

fn format_time(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    #[test]
    fn renders_brand_and_all_quadrants() {
        let mut board = Board::default();
        let mut lang = Lang::Id;
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, &mut board, &mut lang, 0, false, None);
        });
        harness.run();

        let _ = harness.get_by_label("Pungkas");
        let _ = harness.get_by_label("Lakukan sekarang");
        let _ = harness.get_by_label("Hapus / tunda");
    }

    #[test]
    fn manual_dnd_reminder_is_visible_while_focusing() {
        let mut board = Board::default();
        let mut lang = Lang::Id;
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, &mut board, &mut lang, 0, true, None);
        });
        harness.run();

        let _ = harness.get_by_label("Fokus jalan. Nyalakan DND dari pusat notifikasi.");
        let _ = harness.get_by_label("Buka pengaturan");
    }

    #[test]
    fn pressing_play_on_another_slot_asks_before_switching() {
        use std::cell::{Cell, RefCell};

        let board = RefCell::new(Board::default());
        board.borrow_mut().start(0, 0);
        let switch = Cell::new(None);
        let mut lang = Lang::Id;
        let mut harness = Harness::new_ui(|ui| {
            let response = show(ui, &mut board.borrow_mut(), &mut lang, 0, false, None);
            if response.switch_request.is_some() {
                switch.set(response.switch_request);
            }
        });
        harness.run();

        {
            let mut starts = harness.get_all_by_label("Mulai");
            starts.next().expect("a start button").click();
        }
        harness.run();

        assert_eq!(switch.get(), Some(1));
        assert_eq!(board.borrow().active_slot, Some(0));
        assert!(board.borrow().slots[0].timer.is_running());
        assert!(!board.borrow().slots[1].timer.is_running());
    }
}
