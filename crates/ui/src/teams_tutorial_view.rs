//! Interactive one-time guide for enabling Teams' own DND toggle.
//!
//! New Teams does not expose this toggle through any Windows API or registry;
//! the guide walks the user through the Teams settings UI with small pictures.

use egui::{
    Align, Color32, CornerRadius, Layout, Margin, RichText, ScrollArea, Stroke, TextureHandle, Vec2,
};

use crate::i18n::{Lang, Strings};
use crate::theme;
use crate::widgets::close_chip;

pub const STEP_COUNT: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TeamsTutorialAction {
    #[default]
    None,
    /// Dismiss for this session; show the guide again next launch.
    Close,
    /// Open Microsoft Teams with the registered AppUserModelID.
    OpenTeams,
    /// The user reached the end; remember it in settings.
    Finish,
    /// Try Teams' own Settings UI through UI Automation.
    AutoEnable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TeamsWarningAction {
    #[default]
    None,
    Continue,
    Delay,
}

fn guide_texture(ui: &egui::Ui, index: usize) -> TextureHandle {
    let id = egui::Id::unique(("pungkas-teams-guide-image", index));
    if let Some(texture) = ui.ctx().data(|data| data.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let bytes: &[u8] = match index {
        0 => include_bytes!("../assets/teams_tutorial/step-menu.png"),
        1 => include_bytes!("../assets/teams_tutorial/step-notifications.png"),
        _ => include_bytes!("../assets/teams_tutorial/step-toggle.png"),
    };
    let decoded = image::load_from_memory(bytes)
        .expect("bundled Teams tutorial image must decode")
        .to_rgba8();
    let size = [decoded.width() as usize, decoded.height() as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
    let texture = ui.ctx().load_texture(
        format!("pungkas-teams-guide-{index}"),
        image,
        egui::TextureOptions::LINEAR,
    );
    ui.ctx()
        .data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

fn guide_image(ui: &mut egui::Ui, step: usize) {
    if step == 0 {
        return;
    }
    let texture = guide_texture(ui, step - 1);
    let original = texture.size_vec2();
    let width = ui.available_width();
    let size = Vec2::new(width, width * original.y / original.x);
    ui.add(
        egui::Image::from_texture(egui::load::SizedTexture::new(texture.id(), size))
            .corner_radius(CornerRadius::same(5)),
    );
}

fn primary_button(ui: &mut egui::Ui, label: &str, accent: Color32, dark: bool) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(12.5)
                .strong()
                .color(theme::background(dark)),
        )
        .fill(accent)
        .stroke(Stroke::new(1.0, accent))
        .corner_radius(CornerRadius::same(5))
        .min_size(Vec2::new(72.0, 28.0)),
    )
}

fn secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(12.5))
            .corner_radius(CornerRadius::same(5))
            .min_size(Vec2::new(0.0, 28.0)),
    )
}

/// Show the Teams setup wizard. `step` is zero-based and updated in place.
/// `auto_busy` disables the automatic button while the background worker runs;
/// `auto_message` shows a localized failure reason under the buttons.
pub fn show(
    ui: &mut egui::Ui,
    lang: Lang,
    step: &mut usize,
    auto_busy: bool,
    auto_message: Option<&str>,
) -> TeamsTutorialAction {
    let strings: &Strings = lang.strings();
    let dark = ui.visuals().dark_mode;
    let accent = theme::quadrant_accent(pungkas_core::Quadrant::Q2, dark);
    *step = (*step).min(STEP_COUNT - 1);
    let mut action = TeamsTutorialAction::None;

    let frame = egui::Frame::new()
        .fill(theme::background(dark))
        .stroke(Stroke::new(1.5, theme::edge(dark)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12));

    let response = egui::Modal::new(egui::Id::unique("pungkas-teams-tutorial"))
        .frame(frame)
        .backdrop_color(Color32::from_black_alpha(160))
        .show(ui.ctx(), |ui| {
            ui.set_width(380.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(strings.teams_tutorial_title)
                        .size(18.0)
                        .strong()
                        .color(theme::ink(dark)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if close_chip(ui, dark, strings.close).clicked() {
                        action = TeamsTutorialAction::Close;
                    }
                });
            });

            ui.add_space(2.0);
            ui.label(
                RichText::new(
                    strings
                        .teams_tutorial_progress
                        .replacen("{}", &(*step + 1).to_string(), 1)
                        .replacen("{}", &STEP_COUNT.to_string(), 1),
                )
                .size(11.5)
                .color(accent),
            );
            ui.add_space(6.0);

            ScrollArea::vertical()
                .max_height(390.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(strings.teams_tutorial_titles[*step])
                            .size(15.0)
                            .strong()
                            .color(theme::ink(dark)),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(strings.teams_tutorial_bodies[*step])
                            .size(13.0)
                            .color(theme::muted(dark)),
                    );
                    if *step > 0 {
                        ui.add_space(9.0);
                        guide_image(ui, *step);
                    }
                });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                let auto_label = if auto_busy {
                    strings.teams_tutorial_auto_busy
                } else {
                    strings.teams_tutorial_auto
                };
                let auto_button = ui.add_enabled(
                    !auto_busy,
                    egui::Button::new(RichText::new(auto_label).size(12.5).strong())
                        .corner_radius(CornerRadius::same(5))
                        .min_size(Vec2::new(0.0, 28.0)),
                );
                if auto_button.clicked() {
                    action = TeamsTutorialAction::AutoEnable;
                }
                if *step > 0 && secondary_button(ui, strings.teams_tutorial_open).clicked() {
                    action = TeamsTutorialAction::OpenTeams;
                }
            });

            if let Some(message) = auto_message {
                ui.add_space(4.0);
                let error_color = if dark {
                    Color32::from_rgb(0xf4, 0x8a, 0x80)
                } else {
                    Color32::from_rgb(0xb3, 0x26, 0x1e)
                };
                ui.label(RichText::new(message).size(11.5).color(error_color));
            }

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let primary = if *step + 1 == STEP_COUNT {
                        strings.teams_tutorial_finish
                    } else {
                        strings.teams_tutorial_next
                    };
                    if primary_button(ui, primary, accent, dark).clicked() {
                        if *step + 1 == STEP_COUNT {
                            action = TeamsTutorialAction::Finish;
                        } else {
                            *step += 1;
                        }
                    }
                    if *step > 0 && secondary_button(ui, strings.teams_tutorial_back).clicked() {
                        *step -= 1;
                    }
                });
            });
            ui.add_space(3.0);
            ui.label(
                RichText::new(strings.teams_tutorial_note)
                    .size(10.5)
                    .color(theme::muted(dark)),
            );
        });

    if response.should_close() && action == TeamsTutorialAction::None {
        action = TeamsTutorialAction::Close;
    }
    action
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

/// Warning shown when the Teams guide closes while a timer is already running
/// and Teams' own DND toggle is not confirmed on.
pub fn warning(ui: &mut egui::Ui, lang: Lang) -> TeamsWarningAction {
    let strings: &Strings = lang.strings();
    let dark = ui.visuals().dark_mode;
    let mut action = TeamsWarningAction::None;
    let frame = egui::Frame::new()
        .fill(theme::background(dark))
        .stroke(Stroke::new(1.5, theme::edge(dark)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12));

    egui::Modal::new(egui::Id::unique("pungkas-teams-warning"))
        .frame(frame)
        .backdrop_color(Color32::from_black_alpha(160))
        .show(ui.ctx(), |ui| {
            ui.set_width(320.0);
            ui.label(
                RichText::new(strings.teams_warn_title)
                    .size(17.0)
                    .strong()
                    .color(theme::ink(dark)),
            );
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    RichText::new(strings.teams_warn_body)
                        .size(13.0)
                        .color(theme::ink(dark)),
                )
                .wrap(),
            );
            ui.add_space(10.0);
            let ink = theme::ink(dark);
            let bg = theme::background(dark);
            if wide_button(ui, strings.teams_warn_delay, None, ink).clicked() {
                action = TeamsWarningAction::Delay;
            }
            ui.add_space(5.0);
            if wide_button(ui, strings.teams_warn_continue, Some(ink), bg).clicked() {
                action = TeamsWarningAction::Continue;
            }
        });

    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    #[test]
    fn guide_walks_through_four_steps_with_images_and_finishes() {
        use std::cell::{Cell, RefCell};

        let step = RefCell::new(0usize);
        let action = Cell::new(TeamsTutorialAction::None);
        let mut harness = Harness::builder()
            .with_size(Vec2::new(420.0, 640.0))
            .build_ui(|ui| {
                let next = show(ui, Lang::Id, &mut step.borrow_mut(), false, None);
                if next != TeamsTutorialAction::None {
                    action.set(next);
                }
            });
        harness.run();

        let _ = harness.get_by_label("Atur Teams sekali saja");
        let _ = harness.get_by_label("Kenapa perlu diatur di Teams?");

        harness.get_by_label("Lanjut").click();
        harness.run();
        let _ = harness.get_by_label("Buka Settings di Teams");
        let _ = harness.get_by_label("Buka Teams");

        harness.get_by_label("Lanjut").click();
        harness.run();
        let _ = harness.get_by_label("Pilih Notifications and activity");

        harness.get_by_label("Lanjut").click();
        harness.run();
        let _ = harness.get_by_label("Aktifkan toggle DND Teams");

        harness.get_by_label("Kembali").click();
        harness.run();
        assert_eq!(*step.borrow(), 2);

        harness.get_by_label("Lanjut").click();
        harness.run();
        harness.get_by_label("Selesai").click();
        harness.run();
        assert_eq!(action.get(), TeamsTutorialAction::Finish);
    }

    #[test]
    fn close_marks_only_for_this_session() {
        use std::cell::{Cell, RefCell};

        let step = RefCell::new(0usize);
        let action = Cell::new(TeamsTutorialAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, &mut step.borrow_mut(), false, None);
            if next != TeamsTutorialAction::None {
                action.set(next);
            }
        });
        harness.run();
        harness.get_by_label("Tutup").click();
        harness.run();
        assert_eq!(action.get(), TeamsTutorialAction::Close);
    }

    #[test]
    fn auto_button_requests_automation_and_shows_busy_and_failure_states() {
        use std::cell::{Cell, RefCell};

        let step = RefCell::new(0usize);
        let action = Cell::new(TeamsTutorialAction::None);
        let busy = Cell::new(false);
        let message = RefCell::new(None::<String>);
        let mut harness = Harness::builder()
            .with_size(Vec2::new(420.0, 640.0))
            .build_ui(|ui| {
                let next = show(
                    ui,
                    Lang::Id,
                    &mut step.borrow_mut(),
                    busy.get(),
                    message.borrow().as_deref(),
                );
                if next != TeamsTutorialAction::None {
                    action.set(next);
                }
            });
        harness.run();
        harness.get_by_label("Aktifkan otomatis").click();
        harness.run();
        assert_eq!(action.get(), TeamsTutorialAction::AutoEnable);

        action.set(TeamsTutorialAction::None);
        busy.set(true);
        message
            .borrow_mut()
            .replace("Gagal mengaktifkan.".to_owned());
        harness.run();
        let _ = harness.get_by_label("Mengaktifkan…");
        let _ = harness.get_by_label("Gagal mengaktifkan.");
        harness.get_by_label("Mengaktifkan…").click();
        harness.run();
        assert_eq!(action.get(), TeamsTutorialAction::None);
    }

    #[test]
    fn warning_dialog_offers_continue_or_postpone() {
        use std::cell::Cell;

        let action = Cell::new(TeamsWarningAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = warning(ui, Lang::Id);
            if next != TeamsWarningAction::None {
                action.set(next);
            }
        });
        harness.run();

        let _ = harness.get_by_label("Teams mungkin masih berbunyi");
        let _ = harness.get_by_label_contains("Pengaturan Jangan Ganggu di Teams");

        harness.get_by_label("Tunda dulu").click();
        harness.run();
        assert_eq!(action.get(), TeamsWarningAction::Delay);

        action.set(TeamsWarningAction::None);
        harness.get_by_label("Lanjut mulai timer").click();
        harness.run();
        assert_eq!(action.get(), TeamsWarningAction::Continue);
    }
}
