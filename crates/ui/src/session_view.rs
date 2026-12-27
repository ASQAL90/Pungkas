//! Popups and inline banner for the finish review and breaks.

use egui::{
    pos2, Align, Color32, CornerRadius, FontId, Layout, Margin, Response, RichText, Sense, Stroke,
    Vec2,
};
use pungkas_core::{
    BreakOffer, Quadrant, ReviewDialog, ReviewStage, LONG_BREAK_CHOICES, SHORT_BREAK_MINUTES,
};

use crate::i18n::{Lang, Strings};
use crate::theme;

/// What the DND banner asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DndAction {
    #[default]
    None,
    OpenSettings,
    /// The user switched automatic DND on or off.
    ToggleAutomatic,
}

/// Which message the DND banner carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DndBanner {
    /// Manual mode: ask the user to turn DND on.
    #[default]
    Reminder,
    /// Automatic mode, quiet hours are on.
    Active,
    /// Automatic mode, the quiet-hours call failed.
    Failed,
}

/// State the DND banner needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DndView {
    pub automatic: bool,
    pub banner: DndBanner,
}

/// What the focus-switch warning asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SwitchAction {
    #[default]
    None,
    /// The user accepts the interruption. The app starts the pending slot.
    Confirm,
    /// Keep the current timer running.
    Cancel,
}

/// What the finish confirmation asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FinishAction {
    #[default]
    None,
    Confirm,
    Cancel,
}

/// What the break banner asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BreakAction {
    #[default]
    None,
    Skip,
    Resume,
    Dismiss,
}

/// Data the banner needs. The timer itself stays in the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakView {
    pub remaining_secs: u32,
    pub finished: bool,
}

/// What the review popup asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReviewAction {
    #[default]
    None,
    /// Primary button. The app arms it on the first press and completes on the
    /// second.
    Confirm,
    /// "Belum selesai": switch the popup to the break offer.
    NotYet,
    /// Start a break of this many minutes.
    Break(u16),
    /// "Nanti" or "Lewati": close the popup, leave the task as it is.
    Later,
}

/// Compact reminder shown while a focus timer runs.
///
/// Manual mode offers the official Settings page. Automatic mode also offers
/// the opt-in toggle, which uses the undocumented quiet-hours API.
pub fn dnd_banner(ui: &mut egui::Ui, strings: &Strings, dark: bool, view: DndView) -> DndAction {
    let mut action = DndAction::None;

    let message = match view.banner {
        DndBanner::Reminder => strings.dnd_reminder,
        DndBanner::Active => strings.dnd_auto_on,
        DndBanner::Failed => strings.dnd_auto_failed,
    };

    // One compact line so the banner can replace the subtitle above the board
    // instead of adding height. The full message stays available as a tooltip
    // when a long translation has to be truncated.
    let frame = egui::Frame::new()
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let controls_width = 190.0;
                let message_width = (ui.available_width() - controls_width).max(80.0);
                ui.add_sized(
                    Vec2::new(message_width, 18.0),
                    egui::Label::new(RichText::new(message).size(12.0).color(theme::ink(dark)))
                        .truncate(),
                )
                .on_hover_text(message);

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.scope(|ui| {
                        let mut style = (**ui.style()).clone();
                        style.spacing.icon_width = 14.0;
                        style.spacing.icon_width_inner = 8.0;
                        style.spacing.icon_spacing = 5.0;
                        style.spacing.item_spacing.x = 6.0;
                        ui.set_style(style);

                        if banner_button(ui, dark, strings.open_settings, false)
                            .on_hover_text(strings.dnd_shortcut_hint)
                            .clicked()
                        {
                            action = DndAction::OpenSettings;
                        }
                        let mut automatic = view.automatic;
                        let response = ui
                            .checkbox(&mut automatic, strings.dnd_auto)
                            .on_hover_text(strings.dnd_auto_hint);
                        crate::cursor::pointing(&response);
                        if response.changed() {
                            action = DndAction::ToggleAutomatic;
                        }
                    });
                });
            });
        });

    // The mock outlines the reminder with a dashed ink rule.
    dashed_border(ui, frame.response.rect, dark);
    action
}

/// Inline banner shown while a break runs, and after it ends.
pub fn break_banner(
    ui: &mut egui::Ui,
    strings: &Strings,
    dark: bool,
    view: BreakView,
) -> BreakAction {
    let mut action = BreakAction::None;

    let quadrant = if view.finished {
        Quadrant::Q3
    } else {
        Quadrant::Q2
    };
    egui::Frame::new()
        .fill(theme::quadrant(quadrant, dark))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if view.finished {
                    ui.label(
                        RichText::new(strings.break_done)
                            .size(13.0)
                            .strong()
                            .color(theme::ink(dark)),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if banner_button(ui, dark, strings.resume_task, true).clicked() {
                            action = BreakAction::Resume;
                        }
                        if banner_button(ui, dark, strings.close, false).clicked() {
                            action = BreakAction::Dismiss;
                        }
                    });
                } else {
                    ui.label(
                        RichText::new(format!(
                            "{} {}",
                            strings.break_label,
                            format_time(view.remaining_secs)
                        ))
                        .monospace()
                        .size(13.0)
                        .strong()
                        .color(theme::ink(dark)),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if banner_button(ui, dark, strings.skip_break, false).clicked() {
                            action = BreakAction::Skip;
                        }
                    });
                }
            });
        });

    action
}

/// A compact outlined banner button. The solid variant is the primary action.
fn banner_button(ui: &mut egui::Ui, dark: bool, label: &str, solid: bool) -> Response {
    let font = FontId::proportional(12.0);
    // Layout with a placeholder colour: the galley is measured before the
    // pointer state is known, and the real colour is applied at paint time.
    // Baking ink into the galley made hovered and solid buttons paint ink on
    // ink, which hid the label.
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let size = Vec2::new(galley.size().x + 16.0, galley.size().y + 4.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let hovered = response.hovered();

    let (fill, fg, stroke) = banner_palette(dark, solid, hovered);

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(4), fill);
    if stroke != Stroke::NONE {
        painter.rect_stroke(
            rect,
            CornerRadius::same(4),
            stroke,
            egui::StrokeKind::Inside,
        );
    }
    painter.galley(rect.center() - galley.size() / 2.0, galley, fg);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    crate::cursor::pointing(&response);
    response
}

/// Colours for an inline banner button. Solid and hover states invert the
/// chip, so the text must always use the canvas colour, never the ink colour
/// baked into the galley.
fn banner_palette(dark: bool, solid: bool, hovered: bool) -> (Color32, Color32, Stroke) {
    if solid {
        (theme::ink(dark), theme::background(dark), Stroke::NONE)
    } else if hovered {
        (
            theme::ink(dark),
            theme::background(dark),
            Stroke::new(1.5, theme::ink(dark)),
        )
    } else {
        (
            Color32::TRANSPARENT,
            theme::ink(dark),
            Stroke::new(1.5, theme::edge(dark)),
        )
    }
}

/// Dashed rounded outline used by the DND reminder.
fn dashed_border(ui: &mut egui::Ui, rect: egui::Rect, dark: bool) {
    let rect = rect.shrink(0.75);
    let cut = 4.0;
    let path = vec![
        pos2(rect.left() + cut, rect.top()),
        pos2(rect.right() - cut, rect.top()),
        pos2(rect.right(), rect.top() + cut),
        pos2(rect.right(), rect.bottom() - cut),
        pos2(rect.right() - cut, rect.bottom()),
        pos2(rect.left() + cut, rect.bottom()),
        pos2(rect.left(), rect.bottom() - cut),
        pos2(rect.left(), rect.top() + cut),
        pos2(rect.left() + cut, rect.top()),
    ];
    let stroke = Stroke::new(1.5, theme::ink(dark));
    ui.painter()
        .extend(egui::Shape::dashed_line(&path, stroke, 4.0, 3.0));
}

/// Modal warning that starting another timer interrupts the current focus.
///
/// Switching is not forbidden, but it is a visible choice. The old timer keeps
/// running until the user confirms.
pub fn switch_dialog(
    ui: &mut egui::Ui,
    lang: Lang,
    from_title: &str,
    to_title: &str,
) -> SwitchAction {
    let strings = lang.strings();
    let dark = ui.visuals().dark_mode;
    let mut action = SwitchAction::None;

    let from = if from_title.is_empty() {
        strings.untitled_task
    } else {
        from_title
    };
    let to = if to_title.is_empty() {
        strings.untitled_task
    } else {
        to_title
    };
    let body = strings
        .switch_body
        .replacen("{}", from, 1)
        .replacen("{}", to, 1);

    egui::Modal::new(egui::Id::unique("pungkas-switch"))
        .backdrop_color(Color32::from_black_alpha(150))
        .show(ui.ctx(), |ui| {
            ui.set_width(300.0);
            ui.label(
                RichText::new(strings.switch_title)
                    .size(17.0)
                    .strong()
                    .color(theme::ink(dark)),
            );
            ui.add_space(6.0);
            ui.label(RichText::new(body).size(13.0).color(theme::ink(dark)));
            ui.add_space(10.0);

            let ink = theme::ink(dark);
            let bg = theme::background(dark);
            if wide_button(ui, strings.switch_cancel, Some(ink), bg).clicked() {
                action = SwitchAction::Cancel;
            }
            ui.add_space(5.0);
            if wide_button(ui, strings.switch_confirm, None, ink).clicked() {
                action = SwitchAction::Confirm;
            }
        });

    action
}

/// Confirm a direct ✓ on a task whose timer has not finished yet.
///
/// The app pauses a running timer while this is open and resumes it on cancel,
/// so the confirmation cannot eat focus time.
pub fn finish_dialog(ui: &mut egui::Ui, lang: Lang, title: &str) -> FinishAction {
    let strings = lang.strings();
    let dark = ui.visuals().dark_mode;
    let mut action = FinishAction::None;
    let title = if title.trim().is_empty() {
        strings.untitled_task
    } else {
        title
    };
    let body = strings.finish_confirm_body.replacen("{}", title, 1);

    egui::Modal::new(egui::Id::unique("pungkas-finish"))
        .backdrop_color(Color32::from_black_alpha(150))
        .show(ui.ctx(), |ui| {
            ui.set_width(300.0);
            ui.label(
                RichText::new(strings.finish_confirm_title)
                    .size(17.0)
                    .strong()
                    .color(theme::ink(dark)),
            );
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(body).size(13.0).color(theme::ink(dark))).wrap());
            ui.add_space(10.0);

            let ink = theme::ink(dark);
            let bg = theme::background(dark);
            if wide_button(ui, strings.finish_confirm_yes, Some(ink), bg).clicked() {
                action = FinishAction::Confirm;
            }
            ui.add_space(5.0);
            if wide_button(ui, strings.finish_confirm_cancel, None, ink).clicked() {
                action = FinishAction::Cancel;
            }
        });

    action
}

/// Modal asking whether the task finished, then offering a break.
pub fn review_dialog(ui: &mut egui::Ui, lang: Lang, dialog: &ReviewDialog) -> ReviewAction {
    let strings = lang.strings();
    let dark = ui.visuals().dark_mode;
    let mut action = ReviewAction::None;

    egui::Modal::new(egui::Id::unique("pungkas-review"))
        .backdrop_color(Color32::from_black_alpha(150))
        .show(ui.ctx(), |ui| {
            ui.set_width(300.0);
            ui.label(
                RichText::new(strings.timer_up)
                    .size(17.0)
                    .strong()
                    .color(theme::ink(dark)),
            );
            ui.add_space(6.0);

            let title = if dialog.title.is_empty() {
                strings.untitled_task
            } else {
                dialog.title.as_str()
            };

            match dialog.stage {
                ReviewStage::Ask => ask_step(ui, strings, dark, dialog, title, &mut action),
                ReviewStage::OfferBreak => {
                    offer_step(ui, strings, dark, dialog.offer, &mut action);
                }
            }
        });

    action
}

fn ask_step(
    ui: &mut egui::Ui,
    strings: &Strings,
    dark: bool,
    dialog: &ReviewDialog,
    title: &str,
    action: &mut ReviewAction,
) {
    ui.label(
        RichText::new(strings.finish_question.replace("{}", title))
            .size(13.0)
            .color(theme::ink(dark)),
    );
    ui.add_space(9.0);

    let (label, fill, fg) = if dialog.confirm {
        (
            strings.confirm_again,
            theme::finished(dark),
            if dark {
                Color32::from_rgb(0x1f, 0x1c, 0x18)
            } else {
                Color32::WHITE
            },
        )
    } else {
        (
            strings.yes_finished,
            theme::ink(dark),
            theme::background(dark),
        )
    };

    if wide_button(ui, label, Some(fill), fg).clicked() {
        *action = ReviewAction::Confirm;
    }
    if dialog.confirm {
        ui.label(
            RichText::new(strings.confirm_hint)
                .size(11.0)
                .color(theme::muted(dark)),
        );
    }

    ui.add_space(5.0);
    if wide_button(ui, strings.not_yet, None, theme::ink(dark)).clicked() {
        *action = ReviewAction::NotYet;
    }
    ui.add_space(2.0);
    if ui
        .add(
            egui::Button::new(
                RichText::new(strings.later)
                    .size(12.0)
                    .color(theme::ink(dark)),
            )
            .min_size(Vec2::new(0.0, 24.0)),
        )
        .clicked()
    {
        *action = ReviewAction::Later;
    }
}

fn offer_step(
    ui: &mut egui::Ui,
    strings: &Strings,
    dark: bool,
    offer: BreakOffer,
    action: &mut ReviewAction,
) {
    ui.label(
        RichText::new(if offer.is_long() {
            strings.long_break_body
        } else {
            strings.short_break_body
        })
        .size(13.0)
        .color(theme::ink(dark)),
    );
    ui.add_space(9.0);

    let ink = theme::ink(dark);
    let bg = theme::background(dark);

    if offer.is_long() {
        ui.columns(2, |columns| {
            for (column, minutes) in columns.iter_mut().zip(LONG_BREAK_CHOICES) {
                let label = format!("{minutes} {}", strings.minutes);
                if wide_button(column, &label, Some(ink), bg).clicked() {
                    *action = ReviewAction::Break(minutes);
                }
            }
        });
    } else {
        let label = format!(
            "{} ({} {})",
            strings.start_break, SHORT_BREAK_MINUTES, strings.minutes
        );
        if wide_button(ui, &label, Some(ink), bg).clicked() {
            *action = ReviewAction::Break(SHORT_BREAK_MINUTES);
        }
    }

    ui.add_space(5.0);
    if wide_button(ui, strings.skip_break, None, ink).clicked() {
        *action = ReviewAction::Later;
    }
}

fn wide_button(
    ui: &mut egui::Ui,
    text: &str,
    fill: Option<Color32>,
    fg: Color32,
) -> egui::Response {
    let button = egui::Button::new(RichText::new(text).size(13.0).color(fg))
        .min_size(Vec2::new(ui.available_width(), 30.0));
    let button = match fill {
        Some(fill) => button.fill(fill),
        None => button,
    };
    ui.add(button)
}

fn format_time(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    fn dialog(stage: ReviewStage, confirm: bool, offer: BreakOffer) -> ReviewDialog {
        ReviewDialog {
            slot: 0,
            title: "Tulis proposal".to_owned(),
            confirm,
            stage,
            offer,
        }
    }

    fn manual_dnd() -> DndView {
        DndView {
            automatic: false,
            banner: DndBanner::Reminder,
        }
    }

    #[test]
    fn dnd_reminder_shows_the_settings_button() {
        let mut harness = Harness::new_ui(|ui| {
            let _ = dnd_banner(ui, Lang::Id.strings(), false, manual_dnd());
        });
        harness.run();

        let _ = harness.get_by_label("Fokus jalan. Nyalakan DND.");
        let _ = harness.get_by_label("Buka pengaturan");
    }

    #[test]
    fn dnd_settings_button_reports_the_action() {
        let action = std::cell::Cell::new(DndAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = dnd_banner(ui, Lang::Id.strings(), false, manual_dnd());
            if next != DndAction::None {
                action.set(next);
            }
        });
        harness.run();

        harness.get_by_label("Buka pengaturan").click();
        harness.run();

        assert_eq!(action.get(), DndAction::OpenSettings);
    }

    #[test]
    fn automatic_failure_shows_a_short_settings_note() {
        let mut harness = Harness::new_ui(|ui| {
            let view = DndView {
                automatic: true,
                banner: DndBanner::Failed,
            };
            let _ = dnd_banner(ui, Lang::Id.strings(), false, view);
        });
        harness.run();

        let _ = harness.get_by_label("DND atau pengaturan notifikasi belum aktif.");
        let _ = harness.get_by_label("Buka pengaturan");
    }

    #[test]
    fn automatic_banner_shows_the_status_and_the_toggle() {
        let mut harness = Harness::new_ui(|ui| {
            let view = DndView {
                automatic: true,
                banner: DndBanner::Active,
            };
            let _ = dnd_banner(ui, Lang::Id.strings(), false, view);
        });
        harness.run();

        let _ = harness.get_by_label("DND dan notifikasi sudah diatur selama fokus.");
        let _ = harness.get_by_label("Otomatis");
    }

    #[test]
    fn toggling_the_checkbox_reports_the_action() {
        let action = std::cell::Cell::new(DndAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = dnd_banner(ui, Lang::Id.strings(), false, manual_dnd());
            if next != DndAction::None {
                action.set(next);
            }
        });
        harness.run();

        harness.get_by_label("Otomatis").click();
        harness.run();

        assert_eq!(action.get(), DndAction::ToggleAutomatic);
    }

    #[test]
    fn ask_step_renders_both_choices() {
        let dialog = dialog(ReviewStage::Ask, false, BreakOffer::Short);
        let mut harness = Harness::new_ui(|ui| {
            let _ = review_dialog(ui, Lang::Id, &dialog);
        });
        harness.run();

        let _ = harness.get_by_label("Timer habis");
        let _ = harness.get_by_label("Sudah selesai");
        let _ = harness.get_by_label("Belum selesai");
    }

    #[test]
    fn armed_button_asks_for_a_second_press() {
        let dialog = dialog(ReviewStage::Ask, true, BreakOffer::Short);
        let mut harness = Harness::new_ui(|ui| {
            let _ = review_dialog(ui, Lang::Id, &dialog);
        });
        harness.run();

        let _ = harness.get_by_label("Tekan lagi untuk konfirmasi");
    }

    #[test]
    fn short_break_offer_renders_ten_minutes() {
        let dialog = dialog(ReviewStage::OfferBreak, false, BreakOffer::Short);
        let mut harness = Harness::new_ui(|ui| {
            let _ = review_dialog(ui, Lang::Id, &dialog);
        });
        harness.run();

        let _ = harness.get_by_label("Mulai istirahat (10 mnt)");
        let _ = harness.get_by_label("Lewati");
    }

    #[test]
    fn long_break_offer_renders_both_choices() {
        let dialog = dialog(ReviewStage::OfferBreak, false, BreakOffer::Long);
        let mut harness = Harness::new_ui(|ui| {
            let _ = review_dialog(ui, Lang::Id, &dialog);
        });
        harness.run();

        let _ = harness.get_by_label("20 mnt");
        let _ = harness.get_by_label("30 mnt");
    }

    #[test]
    fn switch_warning_names_both_tasks() {
        let mut harness = Harness::new_ui(|ui| {
            let _ = switch_dialog(ui, Lang::Id, "Tulis proposal", "Balas email");
        });
        harness.run();

        let _ = harness.get_by_label("Pindah timer?");
        let _ = harness.get_by_label(
            "Timer \"Tulis proposal\" masih jalan. Kalau pindah ke \"Balas email\", fokus tugas pertama terputus.",
        );
        let _ = harness.get_by_label("Tetap di sini");
        let _ = harness.get_by_label("Pindah");
    }

    #[test]
    fn switch_warning_uses_a_placeholder_for_untitled_tasks() {
        let mut harness = Harness::new_ui(|ui| {
            let _ = switch_dialog(ui, Lang::Id, "", "");
        });
        harness.run();

        let _ = harness.get_by_label(
            "Timer \"(tanpa judul)\" masih jalan. Kalau pindah ke \"(tanpa judul)\", fokus tugas pertama terputus.",
        );
    }

    #[test]
    fn finish_confirmation_names_the_task_and_reports_the_choice() {
        let action = std::cell::Cell::new(FinishAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = finish_dialog(ui, Lang::Id, "Tulis proposal");
            if next != FinishAction::None {
                action.set(next);
            }
        });
        harness.run();

        let _ = harness.get_by_label("Selesaikan tugas?");
        let _ = harness.get_by_label_contains("Tulis proposal");
        harness.get_by_label("Batal").click();
        harness.run();
        assert_eq!(action.get(), FinishAction::Cancel);

        let action = std::cell::Cell::new(FinishAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = finish_dialog(ui, Lang::Id, "Tulis proposal");
            if next != FinishAction::None {
                action.set(next);
            }
        });
        harness.run();
        harness.get_by_label("Ya, selesaikan").click();
        harness.run();
        assert_eq!(action.get(), FinishAction::Confirm);
    }

    #[test]
    fn banner_button_text_contrasts_in_every_state() {
        fn distance(left: Color32, right: Color32) -> u16 {
            let channel = |a: u8, b: u8| u16::from(a.abs_diff(b));
            channel(left.r(), right.r())
                + channel(left.g(), right.g())
                + channel(left.b(), right.b())
        }

        for dark in [false, true] {
            for solid in [false, true] {
                for hovered in [false, true] {
                    let (fill, fg, _) = banner_palette(dark, solid, hovered);
                    let behind = if fill == Color32::TRANSPARENT {
                        theme::background(dark)
                    } else {
                        fill
                    };
                    assert!(
                        distance(fg, behind) >= 150,
                        "dark={dark} solid={solid} hovered={hovered} fg={fg:?} behind={behind:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn switch_buttons_report_confirm_and_cancel() {
        let action = std::cell::Cell::new(SwitchAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = switch_dialog(ui, Lang::Id, "Satu", "Dua");
            if next != SwitchAction::None {
                action.set(next);
            }
        });
        harness.run();

        harness.get_by_label("Pindah").click();
        harness.run();
        assert_eq!(action.get(), SwitchAction::Confirm);

        harness.get_by_label("Tetap di sini").click();
        harness.run();
        assert_eq!(action.get(), SwitchAction::Cancel);
    }
}
