//! Small settings overlay.
//!
//! It holds the window behaviours that need a home, the release status, and
//! local data management. The overlay is drawn in the same window, like the
//! help and history panels.

use egui::{Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke, Vec2};

use crate::i18n::Lang;
use crate::theme;
use crate::widgets::close_chip;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsAction {
    #[default]
    None,
    Close,
    SetCloseToTray(bool),
    SetStartWithWindows(bool),
    SetAutoCheck(bool),
    UpdateCheck,
    UpdateDownload,
    UpdateRestart,
    /// First press of "Delete history": ask for one more press.
    ArmClearHistory,
    /// Second press: remove every completed session.
    ClearHistory,
    /// Remove logs and temporary update downloads.
    ClearCache,
}

/// State for the Data section. History count comes from the session; the
/// message is set by the app after a clear attempt so it reflects the disk.
#[derive(Debug, Clone, Default)]
pub struct DataView {
    pub history_count: usize,
    pub clear_history_armed: bool,
    /// True while a downloaded update is waiting, so staging must be kept.
    pub cache_blocked: bool,
    pub message: Option<String>,
    pub message_is_error: bool,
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
    /// True when the failure happened while installing, not while checking.
    pub apply_failed: bool,
    /// Short reason from the updater, shown under the failure line.
    pub failure: Option<String>,
    /// The running version, always shown under the section title.
    pub version: String,
    pub auto_check: bool,
    /// Version the user asked to skip, when it matches the offered release.
    pub ignored_version: Option<String>,
}

/// What the release popup asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdateDialogAction {
    #[default]
    None,
    Download,
    Later,
    Ignore,
    AllNotes,
}

/// Data for the release popup.
#[derive(Debug, Clone, Default)]
pub struct UpdateDialogView {
    pub current: String,
    pub available: String,
    pub notes: String,
    pub ignored: bool,
}

/// Modal shown after a manual check, or when Settings is opened while an
/// update is waiting. It carries the release summary and the three choices.
pub fn update_dialog(ui: &mut egui::Ui, lang: Lang, view: &UpdateDialogView) -> UpdateDialogAction {
    let strings = lang.strings();
    let dark = ui.visuals().dark_mode;
    let mut action = UpdateDialogAction::None;
    let accent = theme::quadrant_accent(pungkas_core::Quadrant::Q2, dark);

    let frame = egui::Frame::new()
        .fill(theme::background(dark))
        .stroke(Stroke::new(1.5, theme::edge(dark)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12));

    egui::Modal::new(egui::Id::unique("pungkas-update"))
        .frame(frame)
        .backdrop_color(Color32::from_black_alpha(160))
        .show(ui.ctx(), |ui| {
            ui.set_width(330.0);
            ui.label(
                RichText::new(strings.update_dialog_title)
                    .size(18.0)
                    .strong()
                    .color(theme::ink(dark)),
            );
            ui.label(
                RichText::new(
                    strings
                        .update_dialog_versions
                        .replacen("{}", &view.current, 1)
                        .replacen("{}", &view.available, 1),
                )
                .size(12.0)
                .color(accent),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(strings.update_notes)
                    .size(12.5)
                    .strong()
                    .color(theme::ink(dark)),
            );
            ui.add_space(2.0);
            let notes = if view.notes.trim().is_empty() {
                strings.update_notes_empty
            } else {
                view.notes.trim()
            };
            egui::ScrollArea::vertical()
                .max_height(170.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(notes).size(11.5).color(theme::muted(dark)))
                            .wrap(),
                    );
                });

            if view.ignored {
                ui.add_space(3.0);
                ui.label(
                    RichText::new(strings.update_ignored.replace("{}", &view.available))
                        .size(11.0)
                        .color(theme::muted(dark)),
                );
            }

            ui.add_space(8.0);
            if primary_button(ui, dark, strings.update_now, 30.0).clicked() {
                action = UpdateDialogAction::Download;
            }
            ui.add_space(4.0);
            if ui
                .add(
                    egui::Button::new(RichText::new(strings.update_later).size(12.0))
                        .min_size(Vec2::new(ui.available_width(), 26.0)),
                )
                .clicked()
            {
                action = UpdateDialogAction::Later;
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(strings.update_ignore)
                                .size(11.0)
                                .color(theme::muted(dark)),
                        )
                        .min_size(Vec2::new(0.0, 24.0)),
                    )
                    .clicked()
                {
                    action = UpdateDialogAction::Ignore;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(strings.update_all_notes)
                                    .size(11.0)
                                    .color(accent),
                            )
                            .min_size(Vec2::new(0.0, 24.0)),
                        )
                        .clicked()
                    {
                        action = UpdateDialogAction::AllNotes;
                    }
                });
            });
        });

    action
}

pub fn show(
    ui: &mut egui::Ui,
    lang: Lang,
    close_to_tray: bool,
    start_with_windows: bool,
    startup_failed: bool,
    update: &UpdateView,
    data: &DataView,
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
                    if close_chip(ui, dark, strings.close).clicked() {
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

            let response = ui.checkbox(&mut value, RichText::new(strings.close_to_tray).size(13.0));
            crate::cursor::pointing(&response);
            if response.changed() {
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
            let response = ui.checkbox(
                &mut startup,
                RichText::new(strings.start_with_windows).size(13.0),
            );
            crate::cursor::pointing(&response);
            if response.changed() {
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

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);
            data_section(ui, strings, dark, data, &mut action);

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

    // The running version is always visible, even before the first check.
    let version = if update.version.is_empty() {
        update.current.as_deref().unwrap_or("—")
    } else {
        update.version.as_str()
    };
    let target = update
        .available
        .as_ref()
        .or(update.downloading.as_ref())
        .or(update.ready.as_ref());
    let version_text = match target {
        Some(new) => strings
            .update_version
            .replace("{}", &format!("{version} » {new}")),
        None => strings.update_version.replace("{}", version),
    };
    ui.label(
        RichText::new(version_text)
            .size(11.5)
            .color(theme::muted(dark)),
    );

    let muted = |ui: &mut egui::Ui, text: String| {
        ui.add(egui::Label::new(RichText::new(text).size(11.5).color(theme::muted(dark))).wrap());
    };

    if update.checking {
        muted(ui, strings.update_checking.to_owned());
    } else if let Some(new) = &update.available {
        let ignored = update.ignored_version.as_deref() == Some(new.as_str());
        if ignored {
            muted(ui, strings.update_ignored.replace("{}", new));
        } else {
            muted(ui, strings.update_available.replace("{}", new));
        }
        if primary_button(ui, dark, strings.update_download, 26.0).clicked() {
            *action = SettingsAction::UpdateDownload;
        }
    } else if let Some(new) = &update.downloading {
        muted(ui, strings.update_downloading.replace("{}", new));
    } else if update.ready.is_some() {
        muted(ui, strings.update_ready.to_owned());
        if primary_button(ui, dark, strings.update_restart, 26.0).clicked() {
            *action = SettingsAction::UpdateRestart;
        }
    } else if update.failed {
        let heading = if update.apply_failed {
            strings.update_apply_failed
        } else {
            strings.update_failed
        };
        ui.add(egui::Label::new(RichText::new(heading).size(11.5).color(accent)).wrap());
        if let Some(detail) = &update.failure {
            let full = detail.trim();
            let short: String = full.chars().take(240).collect();
            if !short.is_empty() {
                ui.add_space(2.0);
                ui.add(
                    egui::Label::new(RichText::new(short).size(10.5).color(theme::muted(dark)))
                        .truncate(),
                )
                .on_hover_text(full);
            }
        }
    } else if update.current.is_some() {
        muted(ui, strings.update_current.replace("{}", version));
    }

    ui.add_space(6.0);
    let mut auto = update.auto_check;
    let response = ui.checkbox(&mut auto, RichText::new(strings.update_auto).size(12.0));
    crate::cursor::pointing(&response);
    if response.changed() {
        *action = SettingsAction::SetAutoCheck(auto);
    }
    ui.add_space(1.0);
    ui.add(
        egui::Label::new(
            RichText::new(strings.update_auto_hint)
                .size(10.5)
                .color(theme::muted(dark)),
        )
        .wrap(),
    );

    ui.add_space(6.0);
    // A real button, not a text link, so the action is easy to find. It is
    // hidden while a check or download is already running, and while a staged
    // build waits for a restart.
    let can_check = !(update.checking || update.downloading.is_some() || update.ready.is_some());
    if can_check
        && ui
            .add(
                egui::Button::new(
                    RichText::new(strings.update_check)
                        .size(11.5)
                        .color(theme::ink(dark)),
                )
                .min_size(Vec2::new(0.0, 26.0)),
            )
            .clicked()
    {
        *action = SettingsAction::UpdateCheck;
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

/// Data management: completed history and disposable cache. Both actions are
/// local, and the destructive one needs a second press before it runs.
fn data_section(
    ui: &mut egui::Ui,
    strings: &crate::i18n::Strings,
    dark: bool,
    data: &DataView,
    action: &mut SettingsAction,
) {
    let accent = theme::finished(dark);
    ui.label(
        RichText::new(strings.data_title)
            .size(13.0)
            .strong()
            .color(theme::ink(dark)),
    );
    ui.add_space(2.0);
    ui.label(
        RichText::new(
            strings
                .data_history_count
                .replace("{}", &data.history_count.to_string()),
        )
        .size(11.5)
        .color(theme::muted(dark)),
    );

    ui.add_space(5.0);
    ui.horizontal(|ui| {
        let armed = data.clear_history_armed;
        let label = if armed {
            strings.data_clear_history_confirm
        } else {
            strings.data_clear_history
        };
        let color = if armed {
            theme::background(dark)
        } else {
            theme::ink(dark)
        };
        let clicked = if armed {
            // A custom `fill` would suppress egui's hover veil, so the armed
            // state paints its hover colour through the widget visuals
            // instead. The button still answers with a visible shade change.
            ui.scope(|ui| {
                let widgets = &mut ui.style_mut().visuals.widgets;
                widgets.inactive.weak_bg_fill = accent;
                widgets.inactive.bg_fill = accent;
                widgets.inactive.bg_stroke = Stroke::new(1.5, accent);
                widgets.hovered.weak_bg_fill = theme::confirm_hover(dark);
                widgets.hovered.bg_fill = theme::confirm_hover(dark);
                widgets.hovered.bg_stroke = Stroke::new(1.5, theme::ink(dark));
                widgets.active.weak_bg_fill = theme::confirm_hover(dark);
                widgets.active.bg_fill = theme::confirm_hover(dark);
                widgets.active.bg_stroke = Stroke::new(1.5, theme::ink(dark));
                ui.add(
                    egui::Button::new(RichText::new(label).size(11.5).color(color))
                        .min_size(Vec2::new(0.0, 26.0))
                        .corner_radius(CornerRadius::same(5)),
                )
                .clicked()
            })
            .inner
        } else {
            ui.add(
                egui::Button::new(RichText::new(label).size(11.5).color(color))
                    .min_size(Vec2::new(0.0, 26.0)),
            )
            .clicked()
        };
        if clicked {
            *action = if armed {
                SettingsAction::ClearHistory
            } else {
                SettingsAction::ArmClearHistory
            };
        }

        let cache = egui::Button::new(
            RichText::new(strings.data_clear_cache)
                .size(11.5)
                .color(theme::ink(dark)),
        )
        .min_size(Vec2::new(0.0, 26.0));
        if ui.add_enabled(!data.cache_blocked, cache).clicked() {
            *action = SettingsAction::ClearCache;
        }
    });

    ui.add_space(2.0);
    let hint = if data.cache_blocked {
        strings.data_cache_blocked
    } else {
        strings.data_cache_hint
    };
    ui.add(egui::Label::new(RichText::new(hint).size(10.5).color(theme::muted(dark))).wrap());

    if let Some(message) = &data.message {
        ui.add_space(2.0);
        ui.add(
            egui::Label::new(
                RichText::new(message)
                    .size(11.0)
                    .color(if data.message_is_error {
                        accent
                    } else {
                        theme::muted(dark)
                    }),
            )
            .wrap(),
        );
    }
}

/// Filled action button: the one primary choice in a dialog or section.
fn primary_button(ui: &mut egui::Ui, dark: bool, label: &str, height: f32) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(12.5)
                .color(theme::background(dark)),
        )
        .fill(theme::ink(dark))
        .stroke(Stroke::new(1.5, theme::ink(dark)))
        .min_size(Vec2::new(ui.available_width(), height)),
    )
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
            let next = show(
                ui,
                Lang::Id,
                true,
                true,
                false,
                &UpdateView::default(),
                &DataView::default(),
            );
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
            let next = show(
                ui,
                Lang::Id,
                true,
                true,
                false,
                &UpdateView::default(),
                &DataView::default(),
            );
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
            let _ = show(
                ui,
                Lang::Id,
                true,
                true,
                true,
                &UpdateView::default(),
                &DataView::default(),
            );
        });
        harness.run();

        let _ = harness.get_by_label("Nggak bisa mengubah startup Windows. Coba lagi.");
    }

    #[test]
    fn close_button_closes() {
        let action = std::cell::Cell::new(SettingsAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = show(
                ui,
                Lang::Id,
                true,
                true,
                false,
                &UpdateView::default(),
                &DataView::default(),
            );
            if next != SettingsAction::None {
                action.set(next);
            }
        });
        harness.run();

        // The modal has two Close labels: the header chip and the bottom
        // button. Either must close; the chip is the first in tree order.
        harness
            .get_all_by_label("Tutup")
            .next()
            .expect("close chip")
            .click();
        harness.run();
        assert_eq!(action.get(), SettingsAction::Close);
    }

    #[test]
    fn data_and_update_buttons_keep_their_rect_on_hover() {
        // Hover must only change colour, never the button's rect: a wider
        // hover stroke would nudge the neighbour button and read as shaking.
        for label in [
            "Periksa pembaruan",
            "Hapus riwayat",
            "Bersihkan cache",
            "Yakin hapus?",
        ] {
            let mut harness = Harness::new_ui(|ui| {
                // Mirror the app: main.rs applies style_widgets to every style.
                ui.ctx()
                    .all_styles_mut(|style| crate::theme::style_widgets(style, true));
                let update = UpdateView {
                    version: "0.1.1".to_owned(),
                    ..UpdateView::default()
                };
                let data = DataView {
                    clear_history_armed: label == "Yakin hapus?",
                    ..DataView::default()
                };
                let _ = show(ui, Lang::Id, true, true, false, &update, &data);
            });
            harness.run();

            // Measure the button itself, not the label node: the label's
            // accesskit rect can shrink while hover-selected even though the
            // painted button never moves.
            let node = harness.get_by_role_and_label(egui::Role::Button, label);
            let before = node.rect();
            node.hover();
            harness.run();
            let after = harness
                .get_by_role_and_label(egui::Role::Button, label)
                .rect();

            assert!(
                (before.min - after.min).length() < 0.01,
                "{label}: {before:?} -> {after:?}"
            );
            assert!(
                (before.size() - after.size()).length() < 0.01,
                "{label}: {before:?} -> {after:?}"
            );
        }
    }
    #[test]
    fn available_update_offers_the_download() {
        let action = std::cell::Cell::new(SettingsAction::None);
        let view = UpdateView {
            available: Some("0.2.0".to_owned()),
            ..UpdateView::default()
        };
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, true, true, false, &view, &DataView::default());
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
            let next = show(ui, Lang::Id, true, true, false, &view, &DataView::default());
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
            let next = show(ui, Lang::Id, true, true, false, &view, &DataView::default());
            if next != SettingsAction::None {
                action.set(next);
            }
        });
        harness.run();

        let _ = harness.get_by_label("Nggak bisa memeriksa pembaruan. Coba lagi.");
        harness.get_by_label("Periksa pembaruan").click();
        harness.run();
        assert_eq!(action.get(), SettingsAction::UpdateCheck);
    }

    #[test]
    fn update_failure_shows_the_short_reason() {
        let view = UpdateView {
            failed: true,
            failure: Some("staged executable is missing".to_owned()),
            ..UpdateView::default()
        };
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, Lang::Id, true, true, false, &view, &DataView::default());
        });
        harness.run();

        let _ = harness.get_by_label("Nggak bisa memeriksa pembaruan. Coba lagi.");
        let _ = harness.get_by_label("staged executable is missing");
    }

    #[test]
    fn install_failure_uses_the_install_heading() {
        let view = UpdateView {
            failed: true,
            apply_failed: true,
            failure: Some("could not move old executable".to_owned()),
            ..UpdateView::default()
        };
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, Lang::Id, true, true, false, &view, &DataView::default());
        });
        harness.run();

        let _ = harness.get_by_label("Nggak bisa memasang pembaruan.");
        let _ = harness.get_by_label("could not move old executable");
        assert!(harness
            .query_by_label("Nggak bisa memeriksa pembaruan. Coba lagi.")
            .is_none());
    }

    #[test]
    fn version_and_auto_check_are_visible() {
        let action = std::cell::Cell::new(SettingsAction::None);
        let view = UpdateView {
            version: "0.1.1".to_owned(),
            auto_check: true,
            ..UpdateView::default()
        };
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, true, true, false, &view, &DataView::default());
            if next != SettingsAction::None {
                action.set(next);
            }
        });
        harness.run();

        let _ = harness.get_by_label("Versi saat ini 0.1.1");
        harness.get_by_label("Periksa pembaruan otomatis").click();
        harness.run();
        assert_eq!(action.get(), SettingsAction::SetAutoCheck(false));
    }

    #[test]
    fn available_version_shows_the_transition() {
        let view = UpdateView {
            version: "0.1.1".to_owned(),
            available: Some("0.2.0".to_owned()),
            ..UpdateView::default()
        };
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, Lang::Id, true, true, false, &view, &DataView::default());
        });
        harness.run();

        let _ = harness.get_by_label("Versi saat ini 0.1.1 » 0.2.0");
        let _ = harness.get_by_label("Versi 0.2.0 tersedia.");
    }

    #[test]
    fn ignored_version_is_labelled() {
        let view = UpdateView {
            version: "0.1.1".to_owned(),
            available: Some("0.2.0".to_owned()),
            ignored_version: Some("0.2.0".to_owned()),
            ..UpdateView::default()
        };
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, Lang::Id, true, true, false, &view, &DataView::default());
        });
        harness.run();

        let _ = harness.get_by_label("Versi 0.2.0 diabaikan.");
    }
    #[test]
    fn data_section_arms_then_clears_history() {
        use std::cell::{Cell, RefCell};

        let data = RefCell::new(DataView {
            history_count: 3,
            ..DataView::default()
        });
        let action = Cell::new(SettingsAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = show(
                ui,
                Lang::Id,
                true,
                true,
                false,
                &UpdateView::default(),
                &data.borrow(),
            );
            if next != SettingsAction::None {
                action.set(next);
                if next == SettingsAction::ArmClearHistory {
                    data.borrow_mut().clear_history_armed = true;
                }
            }
        });
        harness.run();

        let _ = harness.get_by_label("3 sesi tersimpan.");
        harness.get_by_label("Hapus riwayat").click();
        harness.run();
        assert_eq!(action.get(), SettingsAction::ArmClearHistory);

        harness.get_by_label("Yakin hapus?").click();
        harness.run();
        assert_eq!(action.get(), SettingsAction::ClearHistory);
    }

    #[test]
    fn blocked_cache_explains_why_it_is_kept() {
        let data = DataView {
            history_count: 1,
            cache_blocked: true,
            ..DataView::default()
        };
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(
                ui,
                Lang::Id,
                true,
                true,
                false,
                &UpdateView::default(),
                &data,
            );
        });
        harness.run();

        let _ = harness.get_by_label("Cache dipakai pembaruan yang belum selesai.");
        assert!(
            harness
                .get_by_label("Bersihkan cache")
                .accesskit_node()
                .is_disabled(),
            "cache must not be cleared while staging is held"
        );
    }

    #[test]
    fn settings_fit_with_the_data_section_full() {
        let data = DataView {
            history_count: 5000,
            cache_blocked: true,
            message: Some("Nggak bisa menyimpan riwayat. Dicoba lagi.".to_owned()),
            message_is_error: true,
            ..DataView::default()
        };
        let mut harness = Harness::builder()
            .with_size(Vec2::new(420.0, 640.0))
            .build_ui(|ui| {
                let _ = show(
                    ui,
                    Lang::Id,
                    true,
                    true,
                    false,
                    &UpdateView::default(),
                    &data,
                );
            });
        harness.run();

        let hint = harness
            .get_by_label("Cache dipakai pembaruan yang belum selesai.")
            .accesskit_node()
            .bounding_box()
            .expect("data hint has a layout box");
        assert!(hint.y1 < 640.0, "settings data ends at {}", hint.y1);
        let message = harness
            .get_by_label("Nggak bisa menyimpan riwayat. Dicoba lagi.")
            .accesskit_node()
            .bounding_box()
            .expect("data message has a layout box");
        assert!(
            message.y1 < 640.0,
            "settings message ends at {}",
            message.y1
        );
        let bottom = harness
            .get_all_by_label("Tutup")
            .nth(1)
            .expect("bottom close button")
            .accesskit_node()
            .bounding_box()
            .expect("bottom close button has a layout box");
        assert!(bottom.y1 < 640.0, "settings end at {}", bottom.y1);
    }

    #[test]
    fn settings_fit_with_a_long_update_failure() {
        let view = UpdateView {
            failed: true,
            failure: Some("x".repeat(240)),
            ..UpdateView::default()
        };
        let mut harness = Harness::builder()
            .with_size(Vec2::new(420.0, 640.0))
            .build_ui(|ui| {
                let _ = show(ui, Lang::Id, true, true, false, &view, &DataView::default());
            });
        harness.run();

        let hint = harness
            .get_by_label("Log dan unduhan sementara.")
            .accesskit_node()
            .bounding_box()
            .expect("data hint has a layout box");
        assert!(hint.y1 < 640.0, "settings data ends at {}", hint.y1);
        let bottom = harness
            .get_all_by_label("Tutup")
            .nth(1)
            .expect("bottom close button")
            .accesskit_node()
            .bounding_box()
            .expect("bottom close button has a layout box");
        assert!(bottom.y1 < 640.0, "settings end at {}", bottom.y1);
    }

    #[test]
    fn armed_delete_button_paints_a_different_fill_on_hover() {
        let data = DataView {
            history_count: 1,
            clear_history_armed: true,
            ..DataView::default()
        };
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(
                ui,
                Lang::Id,
                true,
                true,
                false,
                &UpdateView::default(),
                &data,
            );
        });
        harness.run();

        fn has_fill(shapes: &[egui::epaint::ClippedShape], color: Color32) -> bool {
            shapes.iter().any(
                |clipped| matches!(&clipped.shape, egui::Shape::Rect(rect) if rect.fill == color),
            )
        }

        let (base, hover) = if has_fill(&harness.output().shapes, theme::finished(false)) {
            (theme::finished(false), theme::confirm_hover(false))
        } else if has_fill(&harness.output().shapes, theme::finished(true)) {
            (theme::finished(true), theme::confirm_hover(true))
        } else {
            panic!("the armed button should start with the destructive fill");
        };

        harness.get_by_label("Yakin hapus?").hover();
        harness.run();

        assert!(
            has_fill(&harness.output().shapes, hover),
            "hovering the armed button should replace {base:?} with the confirm hover fill"
        );
    }

    #[test]
    fn checkbox_hover_uses_the_pointing_hand() {
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(
                ui,
                Lang::Id,
                true,
                true,
                false,
                &UpdateView::default(),
                &DataView::default(),
            );
        });
        harness.run();

        harness
            .get_by_label(Lang::Id.strings().close_to_tray)
            .hover();
        harness.run();

        assert_eq!(
            harness.output().platform_output.cursor_icon,
            egui::CursorIcon::PointingHand
        );
    }
}
