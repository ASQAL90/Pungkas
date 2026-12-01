//! Small settings overlay.
//!
//! It currently holds one behaviour that needs a home: whether the X button
//! hides the window to the tray or exits. The overlay is drawn in the same
//! window, like the help and history panels.

use egui::{Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke, Vec2};

use crate::i18n::Lang;
use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsAction {
    #[default]
    None,
    Close,
    SetCloseToTray(bool),
}

pub fn show(ui: &mut egui::Ui, lang: Lang, close_to_tray: bool) -> SettingsAction {
    let strings = lang.strings();
    let dark = ui.visuals().dark_mode;
    let accent = theme::quadrant_accent(pungkas_core::Quadrant::Q2, dark);
    let mut value = close_to_tray;
    let mut action = SettingsAction::None;

    let frame = egui::Frame::new()
        .fill(theme::background(dark))
        .stroke(Stroke::new(1.5, theme::edge(dark)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12));

    let response = egui::Modal::new(egui::Id::unique("pungkas-settings"))
        .frame(frame)
        .backdrop_color(Color32::from_black_alpha(160))
        .show(ui.ctx(), |ui| {
            ui.set_width(320.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(strings.settings)
                        .size(18.0)
                        .strong()
                        .color(theme::ink(dark)),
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
                        action = SettingsAction::Close;
                    }
                });
            });

            ui.add_space(3.0);
            ui.label(
                RichText::new(strings.settings_intro)
                    .size(11.5)
                    .color(theme::muted(dark)),
            );
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(8.0);

            if ui
                .checkbox(&mut value, RichText::new(strings.close_to_tray).size(13.0))
                .changed()
            {
                action = SettingsAction::SetCloseToTray(value);
            }
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(
                    RichText::new(strings.close_to_tray_hint)
                        .size(11.5)
                        .color(theme::muted(dark)),
                )
                .wrap(),
            );

            ui.add_space(8.0);
            egui::Frame::new()
                .fill(theme::row_veil(dark))
                .stroke(Stroke::new(1.0, accent))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(strings.tray_note)
                                .size(11.5)
                                .color(theme::ink(dark)),
                        )
                        .wrap(),
                    );
                });

            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new(strings.close).size(12.0))
                            .min_size(Vec2::new(78.0, 26.0)),
                    )
                    .clicked()
                {
                    action = SettingsAction::Close;
                }
            });
        });

    if action == SettingsAction::None && response.should_close() {
        action = SettingsAction::Close;
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    #[test]
    fn checkbox_reports_the_new_value() {
        let action = std::cell::Cell::new(SettingsAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, true);
            if next != SettingsAction::None {
                action.set(next);
            }
        });
        harness.run();

        harness.get_by_label("Tutup jendela ke tray").click();
        harness.run();
        assert_eq!(action.get(), SettingsAction::SetCloseToTray(false));
    }

    #[test]
    fn close_button_closes() {
        let action = std::cell::Cell::new(SettingsAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, true);
            if next != SettingsAction::None {
                action.set(next);
            }
        });
        harness.run();

        harness.get_by_label("Tutup").click();
        harness.run();
        assert_eq!(action.get(), SettingsAction::Close);
    }
}
