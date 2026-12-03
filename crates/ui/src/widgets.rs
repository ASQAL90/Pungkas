//! Shared painted controls.
//!
//! The header and the overlay dialogs use the same close chip so the chrome
//! does not change character when a modal opens. The chip has a fixed size and
//! paints hover itself, so moving the pointer over it cannot resize the dialog
//! or nudge its centred position.

use egui::{pos2, Color32, CornerRadius, Response, Stroke, Vec2};

use crate::cursor;
use crate::theme;

/// Square size of the header chips, including the close chip.
pub const CHIP: f32 = 24.0;

/// Paints the chip shell and reports whether the pointer is over it.
pub(crate) fn chip_shell(
    ui: &mut egui::Ui,
    dark: bool,
    size: Vec2,
) -> (egui::Rect, Response, bool) {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = response.hovered();
    let fill = if hovered {
        theme::ink(dark)
    } else {
        Color32::TRANSPARENT
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(5), fill);
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.5, theme::edge(dark)),
        egui::StrokeKind::Inside,
    );
    (rect, response, hovered)
}

/// Close chip: two thin strokes, drawn so the mark stays crisp at 24 px.
///
/// Used by the main header and by every modal header. Keeping one widget means
/// the colours, hover fill, cursor, and hit box are identical everywhere.
pub fn close_chip(ui: &mut egui::Ui, dark: bool, hint: &str) -> Response {
    let (rect, response, hovered) = chip_shell(ui, dark, Vec2::splat(CHIP));
    let fg = if hovered {
        theme::background(dark)
    } else {
        theme::ink(dark)
    };
    let centre = rect.center();
    let reach = 4.2;
    let stroke = Stroke::new(1.4, fg);
    let painter = ui.painter();
    painter.line_segment(
        [
            pos2(centre.x - reach, centre.y - reach),
            pos2(centre.x + reach, centre.y + reach),
        ],
        stroke,
    );
    painter.line_segment(
        [
            pos2(centre.x - reach, centre.y + reach),
            pos2(centre.x + reach, centre.y - reach),
        ],
        stroke,
    );
    cursor::pointing(&response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    response.on_hover_text(hint)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    #[test]
    fn close_chip_keeps_its_size_on_hover() {
        let mut harness = Harness::new_ui(|ui| {
            let _ = close_chip(ui, true, "Tutup");
        });
        harness.run();

        let before = harness
            .get_by_role_and_label(egui::Role::Button, "Tutup")
            .rect();
        harness
            .get_by_role_and_label(egui::Role::Button, "Tutup")
            .hover();
        harness.run();
        // The tooltip is a separate Label with the same text, so keep the
        // query on the button to measure the chip itself.
        let after = harness
            .get_by_role_and_label(egui::Role::Button, "Tutup")
            .rect();

        assert!(
            (before.size() - Vec2::splat(CHIP)).length() < 0.01,
            "{before:?}"
        );
        assert!(
            (before.min - after.min).length() < 0.01,
            "{before:?} -> {after:?}"
        );
        assert!(
            (before.size() - after.size()).length() < 0.01,
            "{before:?} -> {after:?}"
        );
    }
}
