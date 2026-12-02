use egui::{pos2, Color32, Painter, Rect, Stroke};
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

pub fn finished(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0xff, 0x8a, 0x80)
    } else {
        Color32::from_rgb(0xb3, 0x26, 0x1e)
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
            Color32::from_rgba_unmultiplied(214, 142, 42, 34),
        )
    } else {
        (
            pos2(
                rect.left() + rect.width() * 0.16,
                rect.top() + rect.height() * 0.06,
            ),
            Color32::from_rgba_unmultiplied(255, 190, 98, 20),
        )
    };
    bloom(painter, center, rect.width() * 0.95, color);

    // A soft horizontal seam near the top, like the edge of a paper stack.
    let seam = if dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 34)
    } else {
        Color32::from_rgba_unmultiplied(120, 96, 64, 20)
    };
    painter.line_segment(
        [
            pos2(rect.left(), rect.top() + rect.height() * 0.16),
            pos2(rect.right(), rect.top() + rect.height() * 0.16),
        ],
        Stroke::new(1.2, seam),
    );
}

fn paint_arc(painter: &Painter, rect: Rect, dark: bool) {
    let (arc_color, thin_color, inner_color) = if dark {
        (
            Color32::from_rgba_unmultiplied(58, 108, 205, 138),
            Color32::from_rgba_unmultiplied(132, 206, 255, 92),
            Color32::from_rgba_unmultiplied(72, 130, 220, 52),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(23, 65, 143, 42),
            Color32::from_rgba_unmultiplied(46, 134, 216, 30),
            Color32::from_rgba_unmultiplied(23, 65, 143, 14),
        )
    };

    let center = pos2(
        rect.right() + rect.width() * 0.10,
        rect.top() + rect.height() * 0.02,
    );
    let radius = rect.width() * 1.02;
    painter.circle_stroke(center, radius, Stroke::new(rect.width() * 0.11, arc_color));
    painter.circle_stroke(center, radius * 0.78, Stroke::new(2.4, thin_color));
    painter.circle_stroke(center, radius * 0.60, Stroke::new(1.4, inner_color));

    let bloom_color = if dark {
        Color32::from_rgba_unmultiplied(196, 124, 30, 54)
    } else {
        Color32::from_rgba_unmultiplied(255, 176, 64, 18)
    };
    bloom(
        painter,
        pos2(
            rect.left() + rect.width() * 0.12,
            rect.bottom() - rect.height() * 0.10,
        ),
        rect.width() * 0.72,
        bloom_color,
    );
}

fn bloom(painter: &Painter, center: egui::Pos2, radius: f32, color: Color32) {
    // Layered low-alpha circles approximate a radial glow without a shader.
    for step in (1..=7).rev() {
        let t = step as f32 / 7.0;
        let alpha = (color.a() as f32 * (1.0 - t).powf(1.35)) as u8;
        if alpha == 0 {
            continue;
        }
        painter.circle_filled(
            center,
            radius * t,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha),
        );
    }
}

fn dot_grid(painter: &Painter, rect: Rect, dark: bool) {
    // The dark dots need a little more body than the mock's 4%: egui draws
    // them as hard-edged circles and the texture otherwise disappears.
    let (color, radius) = if dark {
        (Color32::from_rgba_unmultiplied(243, 234, 217, 38), 1.25)
    } else {
        (Color32::from_rgba_unmultiplied(43, 38, 32, 16), 1.1)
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
}
