use egui::Color32;
use pungkas_core::Quadrant;

pub const LIGHT_BG: Color32 = Color32::from_rgb(0xd9, 0xd2, 0xc3);
pub const LIGHT_INK: Color32 = Color32::from_rgb(0x2b, 0x26, 0x20);
pub const LIGHT_MUTED: Color32 = Color32::from_rgb(0x6b, 0x62, 0x54);

pub const DARK_BG: Color32 = Color32::from_rgb(0x1f, 0x1c, 0x18);
pub const DARK_INK: Color32 = Color32::from_rgb(0xf3, 0xea, 0xd9);
pub const DARK_MUTED: Color32 = Color32::from_rgb(0xb3, 0xa8, 0x93);

pub fn background(dark: bool) -> Color32 {
    if dark {
        DARK_BG
    } else {
        LIGHT_BG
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

/// Sticky-note color for a quadrant.
pub fn quadrant(quadrant: Quadrant, dark: bool) -> Color32 {
    match (quadrant, dark) {
        (Quadrant::Q1, false) => Color32::from_rgb(0xff, 0xd9, 0xd2),
        (Quadrant::Q1, true) => Color32::from_rgb(0x5a, 0x2f, 0x2a),
        (Quadrant::Q2, false) => Color32::from_rgb(0xff, 0xf0, 0xa8),
        (Quadrant::Q2, true) => Color32::from_rgb(0x5a, 0x4e, 0x1c),
        (Quadrant::Q3, false) => Color32::from_rgb(0xcf, 0xe8, 0xff),
        (Quadrant::Q3, true) => Color32::from_rgb(0x26, 0x43, 0x5c),
        (Quadrant::Q4, false) => Color32::from_rgb(0xdc, 0xdc, 0xd6),
        (Quadrant::Q4, true) => Color32::from_rgb(0x3a, 0x39, 0x35),
    }
}
