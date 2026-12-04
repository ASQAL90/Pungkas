use egui::{pos2, Color32, CornerRadius, CursorIcon, Painter, Rect, Stroke, Style};
use pungkas_core::{BackgroundStyle, Quadrant};

pub const LIGHT_BG: Color32 = Color32::from_rgb(0xf8, 0xf1, 0xe4);
pub const LIGHT_INK: Color32 = Color32::from_rgb(0x2b, 0x26, 0x20);
pub const LIGHT_MUTED: Color32 = Color32::from_rgb(0x6b, 0x62, 0x54);

pub const DARK_BG: Color32 = Color32::from_rgb(0x1b, 0x18, 0x15);
pub const DARK_INK: Color32 = Color32::from_rgb(0xf3, 0xea, 0xd9);
pub const DARK_MUTED: Color32 = Color32::from_rgb(0xb3, 0xa8, 0x93);

/// Base colour behind the board. The two background styles share the same
/// readable base; the artwork on top is what changes.
pub fn background(dark: bool) -> Color32 {
    if dark {
        DARK_BG
    } else {
        LIGHT_BG
    }
}

/// Base colour for the painted canvas. The arc style uses a cooler paper so
/// the blue bend has something to sit on; the desk style keeps the warm paper.
pub fn canvas(dark: bool, style: BackgroundStyle) -> Color32 {
    match (style, dark) {
        (BackgroundStyle::Arc, false) => Color32::from_rgb(0xf7, 0xf3, 0xea),
        (BackgroundStyle::Arc, true) => Color32::from_rgb(0x12, 0x14, 0x1c),
        (BackgroundStyle::Desk, false) => LIGHT_BG,
        (BackgroundStyle::Desk, true) => DARK_BG,
    }
}

pub fn ink(dark: bool) -> Color32 {
    if dark {
        DARK_INK
    } else {
        LIGHT_INK
    }
}

pub fn muted(dark: bool) -> Color32 {
    if dark {
        DARK_MUTED
    } else {
        LIGHT_MUTED
    }
}

pub fn edge(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgba_unmultiplied(243, 234, 217, 64)
    } else {
        Color32::from_rgba_unmultiplied(43, 38, 32, 56)
    }
}

/// Outline for a normal button. A little stronger than [`edge`] so a button
/// still reads as a button on the paper background, not as a text label.
pub fn button_edge(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgba_unmultiplied(243, 234, 217, 96)
    } else {
        Color32::from_rgba_unmultiplied(43, 38, 32, 88)
    }
}

fn button_hover(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgba_unmultiplied(243, 234, 217, 28)
    } else {
        Color32::from_rgba_unmultiplied(43, 38, 32, 18)
    }
}

fn button_active(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgba_unmultiplied(243, 234, 217, 48)
    } else {
        Color32::from_rgba_unmultiplied(43, 38, 32, 34)
    }
}

/// Source row while its copy is held under the pointer.
pub fn row_dragging(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 8)
    } else {
        Color32::from_rgba_unmultiplied(43, 38, 32, 10)
    }
}

/// Lifted sticky-note fill for the floating drag copy.
pub fn drag_ghost(quadrant_kind: Quadrant, dark: bool) -> Color32 {
    let base = quadrant(quadrant_kind, dark);
    let lift = if dark {
        Color32::from_rgb(0x2e, 0x31, 0x3c)
    } else {
        Color32::WHITE
    };
    mix(base, lift, if dark { 0.18 } else { 0.42 })
}

fn mix(left: Color32, right: Color32, amount: f32) -> Color32 {
    let t = amount.clamp(0.0, 1.0);
    let channel = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgb(
        channel(left.r(), right.r()),
        channel(left.g(), right.g()),
        channel(left.b(), right.b()),
    )
}

/// Give every standard button a visible outline, a soft hover veil, and a
/// pressed state. The board's custom chips paint themselves, but the history,
/// help, settings, and dialog overlays all use standard egui widgets.
pub fn style_widgets(style: &mut Style, dark: bool) {
    style.spacing.button_padding = egui::vec2(9.0, 4.0);
    // Every clickable widget gets the pointing hand. Custom-painted widgets
    // still call `cursor::pointing` themselves; this covers the standard
    // buttons in Settings, History, Help, and the dialogs.
    style.visuals.interact_cursor = Some(CursorIcon::PointingHand);

    let text_stroke = Stroke::new(1.0, ink(dark));
    let widgets = &mut style.visuals.widgets;

    widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    widgets.inactive.bg_fill = Color32::TRANSPARENT;
    widgets.inactive.bg_stroke = Stroke::new(1.2, button_edge(dark));
    widgets.inactive.fg_stroke = text_stroke;
    widgets.inactive.corner_radius = CornerRadius::same(5);

    // Hover and active keep the same 1.2 px stroke width as inactive. Only the
    // colour changes, so the widget's rect (and the text inside it) never
    // shifts when the pointer enters or leaves — a wider hover stroke would
    // nudge the content and read as the buttons "shaking" under the cursor.
    widgets.hovered.weak_bg_fill = button_hover(dark);
    widgets.hovered.bg_fill = button_hover(dark);
    widgets.hovered.bg_stroke = Stroke::new(1.2, ink(dark));
    widgets.hovered.fg_stroke = text_stroke;
    widgets.hovered.corner_radius = CornerRadius::same(5);

    widgets.active.weak_bg_fill = button_active(dark);
    widgets.active.bg_fill = button_active(dark);
    widgets.active.bg_stroke = Stroke::new(1.2, ink(dark));
    widgets.active.fg_stroke = text_stroke;
    widgets.active.corner_radius = CornerRadius::same(5);
}

pub fn finished(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0xff, 0x8a, 0x80)
    } else {
        Color32::from_rgb(0xb3, 0x26, 0x1e)
    }
}

/// Hover shade for an armed destructive button. A custom `fill` on an egui
/// button hides the normal hover veil, so the armed "Yakin hapus?" state gets
/// its own hover colour and stays visibly different under the pointer.
pub fn confirm_hover(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0xff, 0xb4, 0xab)
    } else {
        Color32::from_rgb(0x8c, 0x1d, 0x18)
    }
}

/// Sticky-note base for a quadrant. These are deliberately saturated: the
/// board should read as four coloured priorities, not four grey panels.
pub fn quadrant(quadrant: Quadrant, dark: bool) -> Color32 {
    match (quadrant, dark) {
        (Quadrant::Q1, false) => Color32::from_rgb(0xff, 0xc2, 0xb8),
        (Quadrant::Q1, true) => Color32::from_rgb(0x7a, 0x2f, 0x38),
        (Quadrant::Q2, false) => Color32::from_rgb(0xff, 0xe0, 0x8a),
        (Quadrant::Q2, true) => Color32::from_rgb(0x7a, 0x5a, 0x12),
        (Quadrant::Q3, false) => Color32::from_rgb(0xb9, 0xe2, 0xff),
        (Quadrant::Q3, true) => Color32::from_rgb(0x1e, 0x4e, 0x6b),
        (Quadrant::Q4, false) => Color32::from_rgb(0xd8, 0xd5, 0xea),
        (Quadrant::Q4, true) => Color32::from_rgb(0x40, 0x3a, 0x5c),
    }
}

/// Stronger version of the quadrant colour, for borders and active rows.
pub fn quadrant_accent(quadrant: Quadrant, dark: bool) -> Color32 {
    match (quadrant, dark) {
        (Quadrant::Q1, false) => Color32::from_rgb(0xe0, 0x53, 0x3c),
        (Quadrant::Q1, true) => Color32::from_rgb(0xff, 0x8a, 0x73),
        (Quadrant::Q2, false) => Color32::from_rgb(0xc9, 0x8a, 0x00),
        (Quadrant::Q2, true) => Color32::from_rgb(0xff, 0xd1, 0x66),
        (Quadrant::Q3, false) => Color32::from_rgb(0x2e, 0x86, 0xd8),
        (Quadrant::Q3, true) => Color32::from_rgb(0x7c, 0xc7, 0xff),
        (Quadrant::Q4, false) => Color32::from_rgb(0x7a, 0x6b, 0xc4),
        (Quadrant::Q4, true) => Color32::from_rgb(0xbd, 0xb6, 0xe8),
    }
}

/// Translucent accent for the vertical category ribbon.
pub fn quadrant_soft(quadrant: Quadrant, dark: bool) -> Color32 {
    let accent = quadrant_accent(quadrant, dark);
    Color32::from_rgba_unmultiplied(
        accent.r(),
        accent.g(),
        accent.b(),
        if dark { 58 } else { 44 },
    )
}

/// A light veil that lifts each row off the quadrant colour.
pub fn row_veil(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 18)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 92)
    }
}

/// Veil a row picks up while the pointer is over it.
pub fn row_hover(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 28)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 143)
    }
}

/// Stronger veil for the row whose timer is running.
pub fn row_active(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 36)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 150)
    }
}

/// Paint the chosen background artwork. The painter is already clipped to the
/// panel, so large arcs and blooms can safely run off the edges.
pub fn paint_background(painter: &Painter, rect: Rect, dark: bool, style: BackgroundStyle) {
    painter.rect_filled(rect, 0.0, canvas(dark, style));
    match style {
        BackgroundStyle::Desk => paint_desk(painter, rect, dark),
        BackgroundStyle::Arc => paint_arc(painter, rect, dark),
    }
    dot_grid(painter, rect, dark);
}

fn paint_desk(painter: &Painter, rect: Rect, dark: bool) {
    let (center, color) = if dark {
        (
            pos2(
                rect.right() - rect.width() * 0.18,
                rect.top() + rect.height() * 0.12,
            ),
            Color32::from_rgba_unmultiplied(214, 142, 42, 84),
        )
    } else {
        (
            pos2(
                rect.left() + rect.width() * 0.16,
                rect.top() + rect.height() * 0.06,
            ),
            Color32::from_rgba_unmultiplied(255, 190, 98, 26),
        )
    };
    bloom(
        painter,
        center,
        egui::vec2(rect.width() * 0.95, rect.height() * 0.62),
        color,
    );

    // A soft horizontal seam near the top, like the edge of a paper stack.
    // Dark mode needs a stronger rule: the base canvas is very dim, so a
    // barely-visible seam reads as noise rather than a paper stack edge.
    let seam = if dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 92)
    } else {
        Color32::from_rgba_unmultiplied(120, 96, 64, 22)
    };
    painter.line_segment(
        [
            pos2(rect.left(), rect.top() + rect.height() * 0.16),
            pos2(rect.right(), rect.top() + rect.height() * 0.16),
        ],
        Stroke::new(if dark { 1.8 } else { 1.2 }, seam),
    );
}

/// Main and thin arc colours. Kept separate so a test can check that the dark
/// band really differs from its canvas.
fn arc_colors(dark: bool) -> (Color32, Color32, Color32) {
    if dark {
        // A dark canvas swallows the blue much faster than paper does. These
        // are deliberately brighter than the mock's dark values so the wide
        // band, the hairline, and the warm bloom all survive on a dim screen.
        (
            Color32::from_rgba_unmultiplied(76, 134, 232, 140),
            Color32::from_rgba_unmultiplied(170, 224, 255, 120),
            Color32::from_rgba_unmultiplied(230, 150, 52, 96),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(23, 65, 143, 38),
            Color32::from_rgba_unmultiplied(46, 134, 216, 30),
            Color32::from_rgba_unmultiplied(255, 176, 64, 36),
        )
    }
}

fn paint_arc(painter: &Painter, rect: Rect, dark: bool) {
    let (arc_color, thin_color, bloom_color) = arc_colors(dark);

    // The mock's arc is a circle centred outside the top-right corner. Its
    // radius reaches the farthest corner, so the main band crosses the title
    // bar and the left edge instead of hiding behind the board.
    let center = pos2(
        rect.right() + rect.width() * 0.16,
        rect.top() - rect.height() * 0.16,
    );
    let radius = [
        rect.left_top(),
        rect.right_top(),
        rect.left_bottom(),
        rect.right_bottom(),
    ]
    .into_iter()
    .map(|corner| corner.distance(center))
    .fold(0.0_f32, f32::max);

    // CSS stops: 53.5%–63% for the wide band, 70%–70.7% for the hairline.
    painter.circle_stroke(
        center,
        radius * 0.5825,
        Stroke::new(radius * 0.095, arc_color),
    );
    painter.circle_stroke(
        center,
        radius * 0.7035,
        Stroke::new((radius * 0.007).max(1.5), thin_color),
    );

    bloom(
        painter,
        pos2(
            rect.left() + rect.width() * 0.04,
            rect.bottom() + rect.height() * 0.08,
        ),
        egui::vec2(rect.width() * 0.80, rect.height() * 0.70),
        bloom_color,
    );
}

fn bloom(painter: &Painter, center: egui::Pos2, radius: egui::Vec2, color: Color32) {
    // Layered low-alpha ellipses approximate a radial glow without a shader.
    for step in (1..=7).rev() {
        let t = step as f32 / 7.0;
        let alpha = (color.a() as f32 * (1.0 - t).powf(1.35)) as u8;
        if alpha == 0 {
            continue;
        }
        painter.add(egui::Shape::ellipse_filled(
            center,
            radius * t,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha),
        ));
    }
}

fn dot_grid(painter: &Painter, rect: Rect, dark: bool) {
    // The dark dots need more body than the mock's 4%: egui draws them as
    // hard-edged circles and the texture otherwise disappears. Slightly bigger
    // and more opaque so the paper still reads as paper in dark mode.
    let (color, radius) = if dark {
        (Color32::from_rgba_unmultiplied(243, 234, 217, 68), 1.5)
    } else {
        (Color32::from_rgba_unmultiplied(43, 38, 32, 18), 1.1)
    };
    let step = 34.0;
    let mut y = rect.top() + 14.0;
    while y < rect.bottom() {
        let mut x = rect.left() + 14.0;
        while x < rect.right() {
            painter.circle_filled(pos2(x, y), radius, color);
            x += step;
        }
        y += step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quadrants_are_distinct_in_both_themes() {
        for dark in [false, true] {
            let colors = [
                quadrant(Quadrant::Q1, dark),
                quadrant(Quadrant::Q2, dark),
                quadrant(Quadrant::Q3, dark),
                quadrant(Quadrant::Q4, dark),
            ];
            for (i, left) in colors.iter().enumerate() {
                for right in colors.iter().skip(i + 1) {
                    assert_ne!(left, right);
                }
            }
        }
    }

    #[test]
    fn both_background_styles_share_a_readable_base() {
        for style in [BackgroundStyle::Desk, BackgroundStyle::Arc] {
            let _ = style;
            assert_ne!(background(false), background(true));
        }
    }

    fn composite(background: Color32, overlay: Color32) -> Color32 {
        let [red, green, blue, alpha] = overlay.to_srgba_unmultiplied();
        let alpha = f32::from(alpha) / 255.0;
        let channel = |back: u8, front: u8| {
            (f32::from(back) * (1.0 - alpha) + f32::from(front) * alpha).round() as u8
        };
        Color32::from_rgb(
            channel(background.r(), red),
            channel(background.g(), green),
            channel(background.b(), blue),
        )
    }

    fn distance(left: Color32, right: Color32) -> u16 {
        let channel = |a: u8, b: u8| u16::from(a.abs_diff(b));
        channel(left.r(), right.r()) + channel(left.g(), right.g()) + channel(left.b(), right.b())
    }

    #[test]
    fn dark_arc_and_thin_band_stand_out_from_the_canvas() {
        let canvas = canvas(true, BackgroundStyle::Arc);
        let (arc, thin, bloom) = arc_colors(true);
        assert!(distance(composite(canvas, arc), canvas) >= 140);
        assert!(distance(composite(canvas, thin), canvas) >= 200);
        assert!(distance(composite(canvas, bloom), canvas) >= 45);
    }

    #[test]
    fn dark_desk_texture_stands_out_from_the_canvas() {
        // The seam and the dot grid are the paper texture on the desk
        // background. In dark mode they must be clearly visible, not a faint
        // noise that the eye skips over.
        let canvas = canvas(true, BackgroundStyle::Desk);
        let seam = Color32::from_rgba_unmultiplied(255, 255, 255, 92);
        let dot = Color32::from_rgba_unmultiplied(243, 234, 217, 68);
        assert!(
            distance(composite(canvas, seam), canvas) >= 90,
            "seam too faint on dark desk"
        );
        assert!(
            distance(composite(canvas, dot), canvas) >= 60,
            "dot grid too faint on dark desk"
        );
    }

    #[test]
    fn buttons_are_outlined_and_hover_keeps_the_text_readable() {
        for dark in [false, true] {
            let mut style = Style::default();
            style_widgets(&mut style, dark);
            let widgets = &style.visuals.widgets;
            assert_eq!(widgets.inactive.weak_bg_fill, Color32::TRANSPARENT);
            assert!(widgets.inactive.bg_stroke.width >= 1.0);
            assert_eq!(widgets.inactive.bg_stroke.color, button_edge(dark));
            assert_ne!(widgets.hovered.weak_bg_fill, widgets.inactive.weak_bg_fill);
            assert_eq!(widgets.hovered.fg_stroke.color, ink(dark));
            assert_eq!(widgets.hovered.bg_stroke.color, ink(dark));
            assert_eq!(
                style.visuals.interact_cursor,
                Some(CursorIcon::PointingHand),
                "standard buttons and checkboxes should use the pointing hand"
            );
        }
    }

    #[test]
    fn armed_delete_hover_is_visibly_different_from_the_base_fill() {
        for dark in [false, true] {
            let base = finished(dark);
            let hover = confirm_hover(dark);
            assert_ne!(hover, base);
            // A shade change alone can be too subtle on a small button, so
            // require a real difference in luminance as well.
            let luminance = |color: Color32| {
                0.2126 * color.r() as f32 + 0.7152 * color.g() as f32 + 0.0722 * color.b() as f32
            };
            assert!(
                (luminance(hover) - luminance(base)).abs() >= 12.0,
                "hover shade should read as a different button in the {dark:?} theme"
            );
        }
    }
}
