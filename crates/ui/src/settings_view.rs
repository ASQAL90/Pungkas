//! Small settings overlay.
//!
//! It holds the window behaviours that need a home: whether the X button hides
//! the window to the tray or exits, and whether Pungkas starts with Windows.
//! The overlay is drawn in the same window, like the help and history panels.

use egui::{Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke, Vec2};

use crate::i18n::Lang;
use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsAction {
    #[default]
    None,
    Close,
    SetCloseToTray(bool),
    SetStartWithWindows(bool),
    UpdateCheck,
    UpdateDownload,
    UpdateRestart,
}

/// Everything the overlay needs to render the update section. The app maps
/// its background thread state into this small, dependency-free view.
#[derive(Debug, Clone, Default)]
pub struct UpdateView {
    pub checking: bool,
    pub current: Option<String>,
    pub available: Option<String>,
    pub downloading: Option<String>,
    pub ready: Option<String>,
    pub failed: bool,
}

pub fn show(
    ui: &mut egui::Ui,
    lang: Lang,
    close_to_tray: bool,
    start_with_windows: bool,
    startup_failed: bool,
    update: &UpdateView,
) -> SettingsAction {
    let strings = lang.strings();
    let dark = ui.visuals().dark_mode;
    let accent = theme::quadrant_accent(pungkas_core::Quadrant::Q2, dark);
    let mut value = close_to_tray;
    let mut startup = start_with_windows;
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

            ui.add_space(10.0);
            if ui
                .checkbox(
                    &mut startup,
                    RichText::new(strings.start_with_windows).size(13.0),
                )
                .changed()
            {
                action = SettingsAction::SetStartWithWindows(startup);
            }
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(
                    RichText::new(strings.start_with_windows_hint)
                        .size(11.5)
                        .color(theme::muted(dark)),
                )
                .wrap(),
            );
            if startup_failed {
                ui.add_space(3.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(strings.start_with_windows_failed)
                            .size(11.5)
                            .color(accent),
                    )
                    .wrap(),
                );
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);
            update_section(ui, strings, dark, accent, update, &mut action);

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

/// Release status and the one action that applies to it. Kept inside the
/// settings modal so an update never interrupts a focus session.
fn update_section(
    ui: &mut egui::Ui,
    strings: &crate::i18n::Strings,
    dark: bool,
    accent: Color32,
    update: &UpdateView,
    action: &mut SettingsAction,
) {
    ui.label(
        RichText::new(strings.update_title)
            .size(13.0)
            .strong()
            .color(theme::ink(dark)),
    );
    ui.add_space(2.0);

    let muted = |ui: &mut egui::Ui, text: String| {
        ui.add(egui::Label::new(RichText::new(text).size(11.5).color(theme::muted(dark))).wrap());
    };

    if update.checking {
        muted(ui, strings.update_checking.to_owned());
    } else if let Some(version) = &update.available {
        muted(ui, strings.update_available.replace("{}", version));
        if ui
            .add(
                egui::Button::new(RichText::new(strings.update_download).size(12.0))
                    .min_size(Vec2::new(0.0, 26.0)),
            )
            .clicked()
        {
            *action = SettingsAction::UpdateDownload;
        }
    } else if let Some(version) = &update.downloading {
        muted(ui, strings.update_downloading.replace("{}", version));
    } else if update.ready.is_some() {
        muted(ui, strings.update_ready.to_owned());
        if ui
            .add(
                egui::Button::new(RichText::new(strings.update_restart).size(12.0))
                    .min_size(Vec2::new(0.0, 26.0)),
            )
            .clicked()
        {
            *action = SettingsAction::UpdateRestart;
        }
    } else if let Some(version) = &update.current {
        muted(ui, strings.update_current.replace("{}", version));
        check_again(ui, strings, dark, action);
    } else {
        if update.failed {
            ui.add(
                egui::Label::new(
                    RichText::new(strings.update_failed)
                        .size(11.5)
                        .color(accent),
                )
                .wrap(),
            );
        }
        check_again(ui, strings, dark, action);
    }

    ui.add_space(3.0);
    ui.add(
        egui::Label::new(
            RichText::new(strings.update_note)
                .size(10.5)
                .color(theme::muted(dark)),
        )
        .wrap(),
    );
}

fn check_again(
    ui: &mut egui::Ui,
    strings: &crate::i18n::Strings,
    dark: bool,
    action: &mut SettingsAction,
) {
    if ui
        .add(
            egui::Button::new(
                RichText::new(strings.update_check)
                    .size(11.0)
                    .color(theme::muted(dark)),
            )
            .frame(false),
        )
        .clicked()
    {
        *action = SettingsAction::UpdateCheck;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::{NodeT, Queryable};
    use egui_kittest::Harness;

    #[test]
    fn checkbox_reports_the_new_value() {
        let action = std::cell::Cell::new(SettingsAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, true, true, false, &UpdateView::default());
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
    fn startup_checkbox_reports_the_new_value() {
        let action = std::cell::Cell::new(SettingsAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, true, true, false, &UpdateView::default());
            if next != SettingsAction::None {
                action.set(next);
            }
        });
        harness.run();

        harness
            .get_by_label("Jalankan saat Windows menyala")
            .click();
        harness.run();
        assert_eq!(action.get(), SettingsAction::SetStartWithWindows(false));
    }

    #[test]
    fn startup_failure_shows_a_short_note() {
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, Lang::Id, true, true, true, &UpdateView::default());
        });
        harness.run();

        let _ = harness.get_by_label("Tidak bisa mengubah startup Windows. Coba lagi.");
    }

    #[test]
    fn close_button_closes() {
        let action = std::cell::Cell::new(SettingsAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, true, true, false, &UpdateView::default());
            if next != SettingsAction::None {
                action.set(next);
            }
        });
        harness.run();

        harness.get_by_label("Tutup").click();
        harness.run();
        assert_eq!(action.get(), SettingsAction::Close);
    }
    #[test]
    fn available_update_offers_the_download() {
        let action = std::cell::Cell::new(SettingsAction::None);
        let view = UpdateView {
            available: Some("0.2.0".to_owned()),
            ..UpdateView::default()
        };
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, true, true, false, &view);
            if next != SettingsAction::None {
                action.set(next);
            }
        });
        harness.run();

        let _ = harness.get_by_label("Versi 0.2.0 tersedia.");
        harness.get_by_label("Unduh dan pasang").click();
        harness.run();
        assert_eq!(action.get(), SettingsAction::UpdateDownload);
    }

    #[test]
    fn ready_update_offers_a_restart() {
        let action = std::cell::Cell::new(SettingsAction::None);
        let view = UpdateView {
            ready: Some("0.2.0".to_owned()),
            ..UpdateView::default()
        };
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, true, true, false, &view);
            if next != SettingsAction::None {
                action.set(next);
            }
        });
        harness.run();

        harness.get_by_label("Mulai ulang").click();
        harness.run();
        assert_eq!(action.get(), SettingsAction::UpdateRestart);
    }

    #[test]
    fn update_check_can_be_retried_after_a_failure() {
        let action = std::cell::Cell::new(SettingsAction::None);
        let view = UpdateView {
            failed: true,
            ..UpdateView::default()
        };
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, true, true, false, &view);
            if next != SettingsAction::None {
                action.set(next);
            }
        });
        harness.run();

        let _ = harness.get_by_label("Tidak bisa memeriksa pembaruan. Coba lagi.");
        harness.get_by_label("Periksa lagi").click();
        harness.run();
        assert_eq!(action.get(), SettingsAction::UpdateCheck);
    }
    #[test]
    fn settings_fit_the_default_window() {
        let mut harness = Harness::builder()
            .with_size(Vec2::new(420.0, 640.0))
            .build_ui(|ui| {
                let _ = show(ui, Lang::Id, true, true, false, &UpdateView::default());
            });
        harness.run();

        let note = harness
            .get_by_label("Diperiksa dari GitHub. Tanpa telemetri, tanpa data pribadi.")
            .accesskit_node()
            .bounding_box()
            .expect("update note has a layout box");
        assert!(note.y1 < 640.0, "settings end at {}", note.y1);
    }
}
