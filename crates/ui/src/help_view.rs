use egui::{Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke, Vec2};
use pungkas_core::Quadrant;

use crate::i18n::{Lang, Strings};
use crate::theme;
use crate::widgets::close_chip;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HelpTab {
    #[default]
    Help,
    Philosophy,
    Credits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HelpAction {
    #[default]
    None,
    Close,
}

/// Three-tab Help / Philosophy / Credits overlay.
///
/// The overlay lives inside the app window. It never opens a second window and
/// it never reaches the network; the repository link is a normal hyperlink that
/// only opens when the user clicks it.
pub fn show(ui: &mut egui::Ui, lang: Lang, tab: &mut HelpTab) -> HelpAction {
    let strings = lang.strings();
    let dark = ui.visuals().dark_mode;
    let mut action = HelpAction::None;
    let accent = theme::quadrant_accent(Quadrant::Q2, dark);

    let frame = egui::Frame::new()
        .fill(theme::background(dark))
        .stroke(Stroke::new(1.5, theme::edge(dark)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12));

    let response = egui::Modal::new(egui::Id::unique("pungkas-help"))
        .frame(frame)
        .backdrop_color(Color32::from_black_alpha(160))
        .show(ui.ctx(), |ui| {
            ui.set_width(340.0);
            ui.set_max_height(500.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(strings.app_name)
                        .size(18.0)
                        .strong()
                        .color(theme::ink(dark)),
                );
                ui.label(
                    RichText::new(strings.tagline)
                        .size(11.5)
                        .color(theme::muted(dark)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if close_chip(ui, dark, strings.close).clicked() {
                        action = HelpAction::Close;
                    }
                });
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                // Three touching buttons form one segmented control: the outer
                // corners stay rounded, the inner corners are square.
                ui.spacing_mut().item_spacing.x = 0.0;
                let tabs = [
                    (HelpTab::Help, strings.help),
                    (HelpTab::Philosophy, strings.philosophy),
                    (HelpTab::Credits, strings.credits),
                ];
                let last = tabs.len() - 1;
                for (index, (value, label)) in tabs.into_iter().enumerate() {
                    let selected = *tab == value;
                    let text = RichText::new(label).size(12.5).color(if selected {
                        theme::background(dark)
                    } else {
                        theme::ink(dark)
                    });
                    let radius = match index {
                        0 => CornerRadius {
                            nw: 5,
                            sw: 5,
                            ne: 0,
                            se: 0,
                        },
                        index if index == last => CornerRadius {
                            nw: 0,
                            sw: 0,
                            ne: 5,
                            se: 5,
                        },
                        _ => CornerRadius::same(0),
                    };
                    let mut button = egui::Button::new(text)
                        .selected(selected)
                        .corner_radius(radius)
                        .min_size(Vec2::new(0.0, 26.0));
                    if selected {
                        button = button
                            .fill(theme::ink(dark))
                            .stroke(Stroke::new(1.5, theme::ink(dark)));
                    }
                    if ui.add(button).clicked() {
                        *tab = value;
                    }
                }
            });
            ui.separator();
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .max_height(390.0)
                .auto_shrink([false, false])
                .show(ui, |ui| match tab {
                    HelpTab::Help => help_tab(ui, strings, dark, accent),
                    HelpTab::Philosophy => philosophy_tab(ui, strings, dark),
                    HelpTab::Credits => credits_tab(ui, strings, dark, accent),
                });
        });

    if response.should_close() {
        action = HelpAction::Close;
    }
    action
}

fn help_tab(ui: &mut egui::Ui, strings: &Strings, dark: bool, accent: Color32) {
    muted(ui, strings.help_intro, dark);
    ui.add_space(6.0);

    for index in 0..4 {
        let quadrant = Quadrant::from_slot(index * 2);
        let accent = theme::quadrant_accent(quadrant, dark);
        egui::Frame::new()
            .fill(theme::row_veil(dark))
            .stroke(Stroke::new(1.0, theme::edge(dark)))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(Margin::symmetric(7, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("•").size(10.0).color(accent));
                    ui.label(
                        RichText::new(strings.categories[index])
                            .size(13.0)
                            .strong()
                            .color(theme::ink(dark)),
                    );
                });
                ui.add(
                    egui::Label::new(
                        RichText::new(strings.help_category_bodies[index])
                            .size(11.5)
                            .color(theme::muted(dark)),
                    )
                    .wrap(),
                );
            });
        ui.add_space(4.0);
    }

    ui.add_space(2.0);
    ui.label(
        RichText::new(strings.help_title)
            .size(13.0)
            .strong()
            .color(accent),
    );
    for line in strings.help_lines {
        ui.add(
            egui::Label::new(
                RichText::new(format!("• {line}"))
                    .size(11.5)
                    .color(theme::ink(dark)),
            )
            .wrap(),
        );
    }
}

/// Soft quadrant fill keeps the mnemonic badge readable in both themes.
fn philosophy_letter_colors(quadrant: Quadrant, dark: bool) -> (Color32, Color32) {
    (theme::quadrant(quadrant, dark), theme::ink(dark))
}

fn philosophy_tab(ui: &mut egui::Ui, strings: &Strings, dark: bool) {
    muted(ui, strings.philosophy_intro, dark);
    ui.add_space(6.0);

    for (index, (letter, title)) in strings.philosophy_rows.iter().enumerate() {
        let quadrant = Quadrant::from_slot((index % 4) * 2);
        let (fill, ink) = philosophy_letter_colors(quadrant, dark);
        egui::Frame::new()
            .fill(theme::row_veil(dark))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(Margin::symmetric(7, 5))
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    egui::Frame::new()
                        .fill(fill)
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(RichText::new(*letter).size(14.0).strong().color(ink));
                        });
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(*title)
                                .size(12.5)
                                .strong()
                                .color(theme::ink(dark)),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(strings.philosophy_details[index])
                                    .size(11.5)
                                    .color(theme::muted(dark)),
                            )
                            .wrap(),
                        );
                    });
                });
            });
        ui.add_space(3.0);
    }

    ui.add_space(4.0);
    ui.add(
        egui::Label::new(
            RichText::new(strings.philosophy_note)
                .size(11.5)
                .italics()
                .color(theme::muted(dark)),
        )
        .wrap(),
    );
}

fn credits_tab(ui: &mut egui::Ui, strings: &Strings, dark: bool, accent: Color32) {
    // The name origin comes first: it is the question the overlay exists to
    // answer, and it is the one piece of copy that is not obvious from the UI.
    egui::Frame::new()
        .fill(theme::row_veil(dark))
        .stroke(Stroke::new(1.0, accent))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 7))
        .show(ui, |ui| {
            ui.label(
                RichText::new(strings.name_origin_title)
                    .size(14.0)
                    .strong()
                    .color(accent),
            );
            for paragraph in strings.name_origin_body {
                ui.add(
                    egui::Label::new(RichText::new(*paragraph).size(11.5).color(theme::ink(dark)))
                        .wrap(),
                );
            }
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(
                    RichText::new(strings.name_origin_source)
                        .size(10.5)
                        .italics()
                        .color(theme::muted(dark)),
                )
                .wrap(),
            );
        });

    ui.add_space(8.0);
    muted(ui, strings.credit_created_by, dark);
    ui.label(
        RichText::new(strings.credit_name)
            .size(14.0)
            .strong()
            .color(theme::ink(dark)),
    );
    ui.add_space(4.0);
    muted(ui, strings.credit_tech, dark);
    muted(ui, strings.credit_data, dark);
    muted(ui, strings.credit_thanks, dark);
    ui.add_space(2.0);
    ui.hyperlink_to(
        RichText::new(strings.credit_link).size(11.5),
        "https://github.com/ASQAL90/Pungkas",
    );
    muted(ui, strings.credit_license, dark);

    ui.add_space(8.0);
    muted(ui, strings.credit_contact, dark);
    ui.hyperlink_to(
        RichText::new(strings.credit_email).size(11.5),
        format!("mailto:{}", strings.credit_email),
    );
    ui.hyperlink_to(
        RichText::new(strings.credit_linkedin).size(11.5),
        "https://www.linkedin.com/in/madinalani",
    );
    ui.add_space(2.0);
    muted(
        ui,
        &strings
            .update_version
            .replace("{}", env!("CARGO_PKG_VERSION")),
        dark,
    );

    ui.add_space(6.0);
    egui::CollapsingHeader::new(
        RichText::new(strings.licenses)
            .size(12.0)
            .strong()
            .color(theme::ink(dark)),
    )
    .show(ui, |ui| {
        muted(ui, strings.licenses_intro, dark);
        for (name, license) in strings.license_items {
            ui.add(
                egui::Label::new(
                    RichText::new(format!("{name} — {license}"))
                        .size(11.0)
                        .color(theme::muted(dark)),
                )
                .wrap(),
            );
        }
    });
}

fn muted(ui: &mut egui::Ui, text: &str, dark: bool) {
    ui.add(egui::Label::new(RichText::new(text).size(11.5).color(theme::muted(dark))).wrap());
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    #[test]
    fn philosophy_mnemonic_cells_have_readable_contrast() {
        let luminance = |color: Color32| {
            let convert = |channel: u8| {
                let value = f32::from(channel) / 255.0;
                if value <= 0.03928 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * convert(color.r()) + 0.7152 * convert(color.g()) + 0.0722 * convert(color.b())
        };
        let contrast = |a: Color32, b: Color32| {
            let first = luminance(a);
            let second = luminance(b);
            (first.max(second) + 0.05) / (first.min(second) + 0.05)
        };

        for dark in [false, true] {
            for quadrant in [Quadrant::Q1, Quadrant::Q2, Quadrant::Q3, Quadrant::Q4] {
                let (fill, ink) = philosophy_letter_colors(quadrant, dark);
                let ratio = contrast(fill, ink);
                assert!(ratio >= 4.5, "dark={dark} {quadrant:?} contrast {ratio:.2}");
            }
        }
    }

    #[test]
    fn opens_on_help_and_switches_to_philosophy() {
        let mut tab = HelpTab::Help;
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, Lang::Id, &mut tab);
        });
        harness.run();

        let _ = harness.get_by_label("Bantuan");
        let _ = harness.get_by_label("Cara pakai");

        harness.get_by_label("Filosofi").click();
        harness.run();
        let _ = harness.get_by_label("Pilih satu");
    }

    #[test]
    fn credits_tab_explains_the_name_origin() {
        let mut tab = HelpTab::Credits;
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(ui, Lang::Id, &mut tab);
        });
        harness.run();

        let _ = harness.get_by_label("Asal nama");
        let _ = harness.get_by_label("Muhammad Nashiruddin Al-Asqalani");
        let _ = harness.get_by_label("madinalani@gmail.com");
        let _ = harness.get_by_label("linkedin.com/in/madinalani");
    }

    #[test]
    fn close_button_reports_the_action() {
        let mut tab = HelpTab::Help;
        let action = std::cell::Cell::new(HelpAction::None);
        let mut harness = Harness::new_ui(|ui| {
            let next = show(ui, Lang::Id, &mut tab);
            if next != HelpAction::None {
                action.set(next);
            }
        });
        harness.run();

        harness.get_by_label("Tutup").click();
        harness.run();
        assert_eq!(action.get(), HelpAction::Close);
    }

    #[test]
    fn tabs_keep_their_rect_on_hover() {
        // The segmented tabs must not shift when the pointer moves over one:
        // only the stroke colour changes, the rect stays put. Measure the
        // button node, not the label node (the label's accesskit rect can
        // shrink under hover-selection without the button moving).
        for label in ["Bantuan", "Filosofi", "Kredit"] {
            let mut tab = HelpTab::Help;
            let mut harness = Harness::new_ui(|ui| {
                ui.ctx()
                    .all_styles_mut(|style| crate::theme::style_widgets(style, true));
                let _ = show(ui, Lang::Id, &mut tab);
            });
            harness.run();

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
}
