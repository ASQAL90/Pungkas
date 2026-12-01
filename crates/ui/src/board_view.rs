use egui::{Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke, Vec2};
use pungkas_core::{
    BackgroundStyle, Board, CompletedTask, Quadrant, DURATIONS, MAX_TITLE_CHARS, SLOT_COUNT,
};

use crate::i18n::{Lang, Strings};
use crate::session_view::{self, BreakAction, BreakView, DndAction, DndView};
use crate::theme;

/// A task the user completed with a direct ✓, plus the slot it left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletedSlot {
    pub slot: usize,
    pub task: CompletedTask,
}

/// What the board asks the app to do after this frame.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoardResponse {
    /// The user pressed ✓ on a slot whose timer already finished. The app
    /// should open the finish review instead of clearing the slot.
    pub review_request: Option<usize>,
    /// The user pressed ✓ on a slot that was still running or idle. The app
    /// should record the task and offer the 5-second undo.
    pub completed: Option<CompletedSlot>,
    /// The user pressed ▶ on another slot while a timer runs. The app should
    /// ask for confirmation before switching.
    pub switch_request: Option<usize>,
    pub break_action: BreakAction,
    pub dnd_action: DndAction,
    pub theme_toggle: bool,
    pub background_toggle: bool,
    pub help_request: bool,
    pub history_request: bool,
}

/// Draw the whole board inside the provided root `Ui`.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    board: &mut Board,
    lang: &mut Lang,
    now_unix_ms: i64,
    background: BackgroundStyle,
    dnd_view: Option<DndView>,
    break_view: Option<BreakView>,
) -> BoardResponse {
    let dark = ui.visuals().dark_mode;
    let strings = lang.strings();
    let mut response = BoardResponse::default();

    theme::paint_background(ui.painter(), ui.max_rect(), dark, background);
    ui.add_space(4.0);

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(strings.app_name)
                .size(17.0)
                .strong()
                .color(theme::ink(dark)),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("?").on_hover_text(strings.help).clicked() {
                response.help_request = true;
            }

            if history_button(ui, dark, strings.history).clicked() {
                response.history_request = true;
            }

            let theme_hint = if dark {
                strings.theme_light
            } else {
                strings.theme_dark
            };
            if theme_button(ui, dark, theme_hint).clicked() {
                response.theme_toggle = true;
            }

            let (bg_short, bg_hint) = match background {
                BackgroundStyle::Desk => (strings.bg_desk_short, strings.bg_arc),
                BackgroundStyle::Arc => (strings.bg_arc_short, strings.bg_desk),
            };
            if ui.small_button(bg_short).on_hover_text(bg_hint).clicked() {
                response.background_toggle = true;
            }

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

    if let Some(view) = dnd_view {
        response.dnd_action = session_view::dnd_banner(ui, strings, dark, view);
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
        let quadrant = Quadrant::from_slot(quadrant_index * 2);
        let color = theme::quadrant(quadrant, dark);
        let accent = theme::quadrant_accent(quadrant, dark);
        let border = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 70);
        egui::Frame::new()
            .fill(color)
            .stroke(Stroke::new(1.0, border))
            .corner_radius(CornerRadius::same(4))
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
                        quadrant,
                        dark,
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
                                quadrant,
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
/// A small drawn light/dark toggle.
///
/// The bundled egui font has no sun or moon glyph, and a missing glyph would
/// render as tofu. The icon is painted with shapes instead, so it looks the
/// same on every Windows install.
fn theme_button(ui: &mut egui::Ui, dark: bool, hint: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(26.0, 22.0), egui::Sense::click());
    let bg = theme::background(dark);
    let edge = if response.hovered() {
        theme::quadrant_accent(Quadrant::Q2, dark)
    } else {
        theme::edge(dark)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(5), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );

    let center = rect.center();
    let ink = theme::ink(dark);
    if dark {
        // Sun: circle and eight rays, the target when the UI is dark.
        painter.circle_stroke(center, 4.0, Stroke::new(1.4, ink));
        for step in 0..8 {
            let angle = step as f32 * std::f32::consts::TAU / 8.0;
            let dir = Vec2::new(angle.cos(), angle.sin());
            painter.line_segment(
                [center + dir * 6.2, center + dir * 8.2],
                Stroke::new(1.4, ink),
            );
        }
    } else {
        // Moon: an ink disc with a bite taken out of it. The bite is painted
        // with the opaque button fill, so it blends with the chip.
        painter.circle_filled(center, 5.6, ink);
        painter.circle_filled(center + Vec2::new(2.6, -1.8), 5.0, bg);
    }

    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    response.on_hover_text(hint)
}

/// A small drawn history chip: a clock face.
fn history_button(ui: &mut egui::Ui, dark: bool, hint: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(26.0, 22.0), egui::Sense::click());
    let bg = theme::background(dark);
    let edge = if response.hovered() {
        theme::quadrant_accent(Quadrant::Q3, dark)
    } else {
        theme::edge(dark)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(5), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );

    let centre = rect.center();
    let ink = theme::ink(dark);
    painter.circle_stroke(centre, 5.4, Stroke::new(1.4, ink));
    painter.line_segment(
        [centre, centre + Vec2::new(0.0, -3.6)],
        Stroke::new(1.4, ink),
    );
    painter.line_segment(
        [centre, centre + Vec2::new(2.8, 1.4)],
        Stroke::new(1.4, ink),
    );

    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    response.on_hover_text(hint)
}

fn vertical_label(
    ui: &mut egui::Ui,
    text: &str,
    color: Color32,
    height: f32,
    quadrant: Quadrant,
    dark: bool,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(18.0, height.max(24.0)), egui::Sense::hover());

    if rect.is_positive() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), theme::label_strip(dark));
        let bar = egui::Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height()));
        ui.painter().rect_filled(
            bar,
            CornerRadius::same(2),
            theme::quadrant_accent(quadrant, dark),
        );
    }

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

#[allow(clippy::too_many_arguments)]
fn slot_row(
    ui: &mut egui::Ui,
    board: &mut Board,
    index: usize,
    now_unix_ms: i64,
    strings: &Strings,
    dark: bool,
    quadrant: Quadrant,
    response: &mut BoardResponse,
) {
    let running = board.slots[index].timer.is_running();
    let finished = board.slots[index].timer.is_finished();
    let remaining = board.slots[index].timer.remaining_secs(now_unix_ms);
    let accent = theme::quadrant_accent(quadrant, dark);

    let fill = if running {
        theme::row_active(dark)
    } else {
        theme::row_veil(dark)
    };
    let stroke = if running {
        Stroke::new(1.0, accent)
    } else {
        Stroke::NONE
    };

    let frame = egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(3, 1))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;

                ui.add(
                    egui::TextEdit::singleline(&mut board.slots[index].title)
                        .hint_text(format!("{} {}", strings.task, index + 1))
                        .char_limit(MAX_TITLE_CHARS)
                        .desired_width(110.0),
                );

                let current_minutes = board.slots[index].focus_minutes;
                let mut selected_minutes = current_minutes;
                let combo = egui::ComboBox::from_id_salt(("minutes", index))
                    .selected_text(format!("{current_minutes}"))
                    .width(42.0)
                    .show_ui(ui, |ui| {
                        for duration in DURATIONS {
                            ui.selectable_value(
                                &mut selected_minutes,
                                duration,
                                format!("{duration}"),
                            );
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
                    Vec2::new(42.0, 20.0),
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
                    .add_sized(Vec2::new(24.0, 22.0), egui::Button::new(play_label))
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
                            egui::Button::new("^").min_size(Vec2::new(22.0, 16.0)),
                        )
                        .on_hover_text(strings.up)
                        .clicked()
                    {
                        board.swap(index, index - 1);
                    }
                    if ui
                        .add_enabled(
                            index + 1 < SLOT_COUNT,
                            egui::Button::new("v").min_size(Vec2::new(22.0, 16.0)),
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
                        egui::Button::new(RichText::new("OK").size(11.0))
                            .min_size(Vec2::new(26.0, 26.0)),
                    )
                    .on_hover_text(strings.done)
                    .clicked()
                {
                    if finished {
                        // A finished timer must go through the two-step review.
                        response.review_request = Some(index);
                    } else if let Some(task) = board.complete(index, now_unix_ms) {
                        response.completed = Some(CompletedSlot { slot: index, task });
                    }
                }
            });
        });

    if frame.response.hovered() && !running {
        ui.painter().rect_stroke(
            frame.response.rect,
            CornerRadius::same(4),
            Stroke::new(1.0, accent),
            egui::StrokeKind::Inside,
        );
    }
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
            let _ = show(
                ui,
                &mut board,
                &mut lang,
                0,
                BackgroundStyle::Desk,
                None,
                None,
            );
        });
        harness.run();

        let _ = harness.get_by_label("Pungkas");
        let _ = harness.get_by_label("Lakukan sekarang");
        let _ = harness.get_by_label("Hapus / tunda");
    }

    #[test]
    fn header_buttons_report_theme_background_and_help() {
        use std::cell::Cell;

        let mut board = Board::default();
        let mut lang = Lang::Id;
        let flags = Cell::new((false, false, false));
        let mut harness = Harness::new_ui(|ui| {
            let response = show(
                ui,
                &mut board,
                &mut lang,
                0,
                BackgroundStyle::Desk,
                None,
                None,
            );
            flags.set((
                flags.get().0 || response.theme_toggle,
                flags.get().1 || response.background_toggle,
                flags.get().2 || response.help_request,
            ));
        });
        harness.run();

        // The harness may start in either system theme; the drawn toggle names
        // the mode you can switch to.
        let theme_label = if harness.query_by_label("Mode gelap").is_some() {
            "Mode gelap"
        } else {
            "Mode terang"
        };
        harness.get_by_label(theme_label).click();
        harness.run();
        assert!(flags.get().0);

        harness.get_by_label("A").click();
        harness.run();
        assert!(flags.get().1);

        harness.get_by_label("?").click();
        harness.run();
        assert!(flags.get().2);
    }

    #[test]
    fn manual_dnd_reminder_is_visible_while_focusing() {
        let mut board = Board::default();
        let mut lang = Lang::Id;
        let mut harness = Harness::new_ui(|ui| {
            let view = DndView {
                automatic: false,
                banner: session_view::DndBanner::Reminder,
            };
            let _ = show(
                ui,
                &mut board,
                &mut lang,
                0,
                BackgroundStyle::Desk,
                Some(view),
                None,
            );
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
            let response = show(
                ui,
                &mut board.borrow_mut(),
                &mut lang,
                0,
                BackgroundStyle::Desk,
                None,
                None,
            );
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
