use egui::{
    pos2, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, RichText, Stroke, Vec2,
};
use pungkas_core::{BackgroundStyle, Board, Quadrant, DURATIONS, MAX_TITLE_CHARS, SLOT_COUNT};

use crate::cursor;
use crate::i18n::{Lang, Strings};
use crate::session_view::{self, BreakAction, BreakView, DndAction, DndView};
use crate::theme;
use crate::widgets::{chip_shell, close_chip, CHIP};

/// What the board asks the app to do after this frame.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoardResponse {
    /// The user pressed ✓ on a slot whose timer already finished. The app
    /// should open the finish review instead of clearing the slot.
    pub review_request: Option<usize>,
    /// The user pressed ✓ on a slot that was still running or idle. The app
    /// should ask for confirmation before recording it.
    pub finish_request: Option<usize>,
    /// The user pressed ▶ on another slot while a timer runs.
    pub switch_request: Option<usize>,
    pub theme_toggle: bool,
    pub background_toggle: bool,
    pub help_request: bool,
    pub history_request: bool,
    pub settings_request: bool,
    pub hide_request: bool,
    pub dnd_action: DndAction,
    pub break_action: BreakAction,
}

/// Fixed widths for the slot columns, shared by the header and every row.
#[derive(Debug, Clone, Copy)]
struct RowMetrics {
    grip: f32,
    title: f32,
    timer: f32,
    prio: f32,
    done: f32,
}

impl RowMetrics {
    const GAP: f32 = 5.0;
    const GRIP: f32 = 11.0;
    const TIMER: f32 = 68.0;
    const PRIO: f32 = 24.0;
    const DONE: f32 = 30.0;

    fn for_width(content_width: f32) -> Self {
        let fixed = Self::GRIP + Self::TIMER + Self::PRIO + Self::DONE + Self::GAP * 4.0;
        Self {
            grip: Self::GRIP,
            title: (content_width - fixed).max(58.0),
            timer: Self::TIMER,
            prio: Self::PRIO,
            done: Self::DONE,
        }
    }

    fn total(&self) -> f32 {
        self.grip + self.title + self.timer + self.prio + self.done + Self::GAP * 4.0
    }
}

/// Payload carried by a row's grip while the user drags it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DragRow(usize);

/// The mock keeps the whole widget inset from the window edge.
const PAD_X: f32 = 10.0;
const PAD_BOTTOM: f32 = 10.0;
/// Title bar height, matching the mock.
const TITLE_HEIGHT: f32 = 40.0;
/// Width of the language chip; the other chips share [`CHIP`].
const LANG_CHIP: f32 = 30.0;
const CHIP_GAP: f32 = 3.0;
/// Gap between quadrants.
const QUADRANT_GAP: f32 = 7.0;
/// Gap between the two rows inside a quadrant.
const ROW_GAP: f32 = 4.0;
/// Fixed height of a category label; the board maths below depends on it.
const CATEGORY_HEIGHT: f32 = 16.0;
/// Tightest a row may become before the board starts to scroll.
const MIN_ROW_HEIGHT: f32 = 38.0;
/// Height of everything in the four quadrants except the eight rows:
/// four sets of frame padding, category label, widget spacing and two row
/// gaps, plus the quadrant gaps and the column header. Measured against the
/// 420x640 window so all eight rows fit without scrolling.
const BOARD_CHROME: f32 = 184.0;
/// Distance from the board edge to a slot row's content: the quadrant frame's
/// margin plus the slot frame's own margin.
const LABEL_INDENT: f32 = 8.0;
/// Width reserved for both slot frame margins, with a little slack so the
/// finish button never clips.
const ROW_INSET: f32 = 18.0;

/// Draw the whole board inside the provided root `Ui`.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    board: &mut Board,
    lang: &mut Lang,
    now_unix_ms: i64,
    background: BackgroundStyle,
    dnd_view: Option<DndView>,
    break_view: Option<BreakView>,
    header_icon: Option<&egui::TextureHandle>,
    settings_badge: bool,
) -> BoardResponse {
    let dark = ui.visuals().dark_mode;
    theme::paint_background(ui.painter(), ui.max_rect(), dark, background);

    // The mock has a 10 px side padding and 10 px at the bottom. eframe hands
    // us a Ui without any margin, so inset the content explicitly while the
    // artwork stays full-bleed behind it.
    let inner = egui::Rect::from_min_max(
        ui.max_rect().min + Vec2::new(PAD_X, 0.0),
        ui.max_rect().max - Vec2::new(PAD_X, PAD_BOTTOM),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            show_content(
                ui,
                board,
                lang,
                now_unix_ms,
                background,
                dnd_view,
                break_view,
                header_icon,
                settings_badge,
            )
        },
    )
    .inner
}

#[allow(clippy::too_many_arguments)]
fn show_content(
    ui: &mut egui::Ui,
    board: &mut Board,
    lang: &mut Lang,
    now_unix_ms: i64,
    background: BackgroundStyle,
    dnd_view: Option<DndView>,
    break_view: Option<BreakView>,
    header_icon: Option<&egui::TextureHandle>,
    settings_badge: bool,
) -> BoardResponse {
    let dark = ui.visuals().dark_mode;
    let strings = lang.strings();
    let mut response = BoardResponse::default();

    titlebar(
        ui,
        strings,
        lang,
        dark,
        background,
        header_icon,
        settings_badge,
        &mut response,
    );

    // A focus or break banner takes the subtitle's place. Stacking both would
    // push row 8 out of the fixed window, so the board keeps its eight rows and
    // the strip stays one line.
    let has_banner = dnd_view.is_some() || break_view.is_some();
    if !has_banner {
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(strings.board_sub)
                        .size(13.0)
                        .color(theme::muted(dark)),
                )
                .truncate(),
            );
        });
        ui.add_space(7.0);
    }

    if let Some(view) = break_view {
        response.break_action = session_view::break_banner(ui, strings, dark, view);
    } else if let Some(view) = dnd_view {
        response.dnd_action = session_view::dnd_banner(ui, strings, dark, view);
    }

    if has_banner {
        ui.add_space(2.0);
    }

    // On the 420×640 window the eight rows share the leftover height. When the
    // window is shorter, rows fall back to their compact floor and the board
    // scrolls instead of clipping the lower categories.
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let content_width = ui.available_width();
            let metrics = RowMetrics::for_width(content_width - ROW_INSET);
            column_header(ui, &metrics, strings, dark);
            ui.add_space(4.0);

            // Let the eight rows share whatever height is left, like the mock's
            // `1fr` board. On a short window the floor keeps them usable and
            // the scroll area takes over.
            let row_outer = ((ui.available_height() - BOARD_CHROME) / 8.0).max(MIN_ROW_HEIGHT);

            for quadrant_index in 0..4 {
                let quadrant = Quadrant::from_slot(quadrant_index * 2);
                let color = theme::quadrant(quadrant, dark);
                let accent = theme::quadrant_accent(quadrant, dark);
                let border =
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 70);
                egui::Frame::new()
                    .fill(color)
                    .stroke(Stroke::new(1.0, border))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::same(5))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = ROW_GAP;
                        category_header(ui, strings.categories[quadrant_index], quadrant, dark)
                            .on_hover_text(strings.category_details[quadrant_index]);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = ROW_GAP;
                            for row_index in 0..2 {
                                slot_row(
                                    ui,
                                    board,
                                    quadrant_index * 2 + row_index,
                                    now_unix_ms,
                                    strings,
                                    dark,
                                    quadrant,
                                    &metrics,
                                    row_outer,
                                    &mut response,
                                );
                            }
                        });
                    });
                if quadrant_index < 3 {
                    ui.add_space(QUADRANT_GAP);
                }
            }
        });

    response
}

/// Title bar: drag dots, app icon, brand, tagline, then the action chips.
#[allow(clippy::too_many_arguments)]
fn titlebar(
    ui: &mut egui::Ui,
    strings: &Strings,
    lang: &mut Lang,
    dark: bool,
    background: BackgroundStyle,
    header_icon: Option<&egui::TextureHandle>,
    settings_badge: bool,
    response: &mut BoardResponse,
) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        Vec2::new(width, TITLE_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;

            if drag_dots(ui, dark).drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }

            if let Some(texture) = header_icon {
                // The mono ribbon is white, so a tint makes it match the ink of
                // the current theme instead of glowing on the paper background.
                ui.add(egui::Image::new((texture.id(), Vec2::splat(22.0))).tint(theme::ink(dark)));
            }

            let brand = ui.add(
                egui::Label::new(
                    RichText::new(strings.app_name)
                        .size(18.0)
                        .strong()
                        .color(theme::ink(dark)),
                )
                .sense(egui::Sense::drag()),
            );
            cursor::drag(&brand);
            if brand.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }

            // Keep room for the chips, then let the tagline take what is left
            // and ellipsize instead of pushing the buttons off the window.
            let chips = CHIP * 6.0 + LANG_CHIP + CHIP_GAP * 6.0;
            let tagline_width = (ui.available_width() - chips - 4.0).max(0.0);
            if tagline_width > 28.0 {
                let tagline = ui.add_sized(
                    Vec2::new(tagline_width, 18.0),
                    egui::Label::new(
                        RichText::new(strings.tagline)
                            .size(13.0)
                            .color(theme::muted(dark)),
                    )
                    .truncate()
                    .sense(egui::Sense::drag()),
                );
                cursor::drag(&tagline);
                if tagline.drag_started() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = CHIP_GAP;

                if close_chip(ui, dark, strings.close).clicked() {
                    response.hide_request = true;
                }
                if settings_chip(ui, dark, strings.settings, settings_badge).clicked() {
                    response.settings_request = true;
                }
                if help_chip(ui, dark, strings.help).clicked() {
                    response.help_request = true;
                }
                if history_chip(ui, dark, strings.history).clicked() {
                    response.history_request = true;
                }
                if text_chip(
                    ui,
                    dark,
                    lang.button_label(),
                    strings.language,
                    LANG_CHIP,
                    11.0,
                )
                .clicked()
                {
                    *lang = lang.toggle();
                }

                // The chip previews the background it will switch to.
                let (target, bg_hint) = match background {
                    BackgroundStyle::Desk => (BackgroundStyle::Arc, strings.bg_arc),
                    BackgroundStyle::Arc => (BackgroundStyle::Desk, strings.bg_desk),
                };
                if background_chip(ui, dark, target, bg_hint).clicked() {
                    response.background_toggle = true;
                }

                let theme_hint = if dark {
                    strings.theme_light
                } else {
                    strings.theme_dark
                };
                if theme_chip(ui, dark, theme_hint).clicked() {
                    response.theme_toggle = true;
                }
            });
        },
    );
}

/// Column labels above the board. They line up with the slot rows and name the
/// task field, the timer dropdown and start key, the priority arrows, and the
/// finish button.
fn column_header(ui: &mut egui::Ui, metrics: &RowMetrics, strings: &Strings, dark: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = RowMetrics::GAP;
        ui.add_space(LABEL_INDENT);
        header_cell(ui, metrics.grip, "", dark);
        header_cell(ui, metrics.title, strings.task, dark);
        header_cell(ui, metrics.timer, strings.timer, dark);
        header_cell(ui, metrics.prio, strings.priority, dark);
        header_cell(ui, metrics.done, strings.status, dark);
    });
}

fn header_cell(ui: &mut egui::Ui, width: f32, text: &str, dark: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 14.0), egui::Sense::hover());
    if rect.is_positive() && !text.is_empty() {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            text.to_uppercase(),
            FontId::proportional(10.5),
            theme::muted(dark),
        );
        // Announce the original case; only the painted label is upper case.
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    }
    response
}

/// Horizontal category title above a quadrant. Reading it does not require
/// tilting the head; a short accent bar carries the quadrant colour.
fn category_header(
    ui: &mut egui::Ui,
    text: &str,
    quadrant: Quadrant,
    dark: bool,
) -> egui::Response {
    let accent = theme::quadrant_accent(quadrant, dark);
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), CATEGORY_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let (bar, _) = ui.allocate_exact_size(Vec2::new(3.0, 11.0), egui::Sense::hover());
            ui.painter().rect_filled(bar, CornerRadius::same(2), accent);
            ui.add(
                egui::Label::new(
                    RichText::new(text)
                        .size(11.0)
                        .strong()
                        .color(theme::ink(dark)),
                )
                .sense(egui::Sense::hover()),
            )
        },
    )
    .inner
}

/// Three drag dots, like the mock title bar.
fn drag_dots(ui: &mut egui::Ui, dark: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(21.0, 22.0), egui::Sense::drag());
    let centre = rect.center();
    for offset in [-8.0_f32, 0.0, 8.0] {
        ui.painter()
            .circle_filled(centre + Vec2::new(offset, 0.0), 2.5, theme::edge(dark));
    }
    cursor::drag(&response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Drag window"));
    response
}

fn text_chip(
    ui: &mut egui::Ui,
    dark: bool,
    label: &str,
    hint: &str,
    width: f32,
    size: f32,
) -> egui::Response {
    let (rect, response, hovered) = chip_shell(ui, dark, Vec2::new(width, CHIP));
    let fg = if hovered {
        theme::background(dark)
    } else {
        theme::ink(dark)
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(size),
        fg,
    );
    cursor::pointing(&response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response.on_hover_text(hint)
}

/// Help chip: an outlined circle with a small question mark.
fn help_chip(ui: &mut egui::Ui, dark: bool, hint: &str) -> egui::Response {
    let (rect, response, hovered) = chip_shell(ui, dark, Vec2::splat(CHIP));
    let fg = if hovered {
        theme::background(dark)
    } else {
        theme::ink(dark)
    };
    let centre = rect.center();
    let painter = ui.painter();
    painter.circle_stroke(centre, 5.6, Stroke::new(1.3, fg));
    painter.text(
        centre + Vec2::new(0.0, 0.4),
        Align2::CENTER_CENTER,
        "?",
        FontId::proportional(8.0),
        fg,
    );
    cursor::pointing(&response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    response.on_hover_text(hint)
}

/// Background chip: previews the style the button will switch to. A dot grid
/// stands for the paper desk, an arc for the focus bend.
fn background_chip(
    ui: &mut egui::Ui,
    dark: bool,
    target: BackgroundStyle,
    hint: &str,
) -> egui::Response {
    let (rect, response, hovered) = chip_shell(ui, dark, Vec2::splat(CHIP));
    let fg = if hovered {
        theme::background(dark)
    } else {
        theme::ink(dark)
    };
    let centre = rect.center();
    let painter = ui.painter();
    match target {
        BackgroundStyle::Desk => {
            // Paper desk: a corner glow, a horizontal seam, then the dot grid.
            let arc: Vec<egui::Pos2> = (0..=9)
                .map(|step| {
                    let t = step as f32 / 9.0;
                    let angle = std::f32::consts::PI * (0.5 + 0.5 * t);
                    centre + Vec2::new(angle.cos() * 5.4, angle.sin() * 5.4)
                })
                .collect();
            painter.add(egui::Shape::line(arc, Stroke::new(1.2, fg)));
            painter.line_segment(
                [
                    pos2(centre.x - 6.0, centre.y - 1.4),
                    pos2(centre.x + 6.0, centre.y - 1.4),
                ],
                Stroke::new(1.1, fg),
            );
            for row in 0..2 {
                for column in 0..3 {
                    painter.circle_filled(
                        pos2(
                            centre.x - 4.0 + column as f32 * 4.0,
                            centre.y + 2.2 + row as f32 * 3.2,
                        ),
                        0.8,
                        fg,
                    );
                }
            }
        }
        BackgroundStyle::Arc => {
            // Two concentric arcs, no centre dot.
            for (radius, width) in [(6.3_f32, 1.3_f32), (4.1, 1.0)] {
                let points: Vec<egui::Pos2> = (0..=16)
                    .map(|step| {
                        let t = step as f32 / 16.0;
                        let angle = std::f32::consts::PI * (0.15 + 1.25 * t);
                        centre + Vec2::new(angle.cos() * radius, angle.sin() * radius)
                    })
                    .collect();
                painter.add(egui::Shape::line(points, Stroke::new(width, fg)));
            }
        }
    }
    cursor::pointing(&response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    response.on_hover_text(hint)
}

/// Theme chip: a moon in light mode, a sun in dark mode.
fn theme_chip(ui: &mut egui::Ui, dark: bool, hint: &str) -> egui::Response {
    let (rect, response, hovered) = chip_shell(ui, dark, Vec2::splat(CHIP));
    let fg = if hovered {
        theme::background(dark)
    } else {
        theme::ink(dark)
    };
    let bite = if hovered {
        theme::ink(dark)
    } else {
        theme::background(dark)
    };
    let centre = rect.center();
    let painter = ui.painter();
    if dark {
        // Sun: circle and eight rays, the target when the UI is dark.
        painter.circle_stroke(centre, 3.6, Stroke::new(1.3, fg));
        for step in 0..8 {
            let angle = step as f32 * std::f32::consts::TAU / 8.0;
            let dir = Vec2::new(angle.cos(), angle.sin());
            painter.line_segment(
                [centre + dir * 5.2, centre + dir * 7.0],
                Stroke::new(1.3, fg),
            );
        }
    } else {
        // Moon: an ink disc with a bite taken out of it.
        painter.circle_filled(centre, 5.0, fg);
        painter.circle_filled(centre + Vec2::new(2.4, -1.7), 4.4, bite);
    }
    cursor::pointing(&response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    response.on_hover_text(hint)
}

/// History chip: a small clock face.
fn history_chip(ui: &mut egui::Ui, dark: bool, hint: &str) -> egui::Response {
    let (rect, response, hovered) = chip_shell(ui, dark, Vec2::splat(CHIP));
    let fg = if hovered {
        theme::background(dark)
    } else {
        theme::ink(dark)
    };
    let centre = rect.center();
    let painter = ui.painter();
    painter.circle_stroke(centre, 5.2, Stroke::new(1.3, fg));
    painter.line_segment(
        [centre, centre + Vec2::new(0.0, -3.0)],
        Stroke::new(1.3, fg),
    );
    painter.line_segment([centre, centre + Vec2::new(2.6, 1.3)], Stroke::new(1.3, fg));
    cursor::pointing(&response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    response.on_hover_text(hint)
}

/// Settings chip: three sliders.
fn settings_chip(ui: &mut egui::Ui, dark: bool, hint: &str, badge: bool) -> egui::Response {
    let (rect, response, hovered) = chip_shell(ui, dark, Vec2::splat(CHIP));
    let fg = if hovered {
        theme::background(dark)
    } else {
        theme::ink(dark)
    };
    let centre = rect.center();
    let painter = ui.painter();
    for (dy, knob) in [(-4.0_f32, 1.8_f32), (0.0, -1.8), (4.0, 0.9)] {
        let y = centre.y + dy;
        painter.line_segment(
            [pos2(centre.x - 5.0, y), pos2(centre.x + 5.0, y)],
            Stroke::new(1.2, fg),
        );
        painter.circle_filled(pos2(centre.x + knob, y), 1.8, fg);
        painter.circle_filled(
            pos2(centre.x + knob, y),
            0.6,
            if hovered { fg } else { theme::background(dark) },
        );
    }
    if badge {
        // A small dot marks an update the automatic check has already found.
        let dot = pos2(rect.right() - 4.0, rect.top() + 4.0);
        painter.circle_filled(dot, 3.2, theme::background(dark));
        painter.circle_filled(dot, 2.1, theme::quadrant_accent(Quadrant::Q2, dark));
    }
    cursor::pointing(&response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    response.on_hover_text(hint)
}

#[allow(clippy::too_many_arguments)]
fn slot_row(
    ui: &mut egui::Ui,
    board: &mut Board,
    index: usize,
    now_unix_ms: i64,
    strings: &Strings,
    dark: bool,
    quadrant: Quadrant,
    metrics: &RowMetrics,
    row_outer: f32,
    response: &mut BoardResponse,
) {
    let running = board.slots[index].timer.is_running();
    let finished = board.slots[index].timer.is_finished();
    let remaining = board.slots[index].timer.remaining_secs(now_unix_ms);
    let accent = theme::quadrant_accent(quadrant, dark);
    let mut dragging_this = false;

    let stroke = if running {
        Stroke::new(1.5, accent)
    } else {
        Stroke::NONE
    };

    // Reserve the row background so it can still change to the hover veil
    // once the pointer state is known.
    let background = ui.painter().add(egui::Shape::Noop);
    let frame = egui::Frame::new()
        .stroke(stroke)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(3, 1))
        .show(ui, |ui| {
            ui.set_width(metrics.total());
            let inner_height = (row_outer - 2.0).max(36.0);
            ui.allocate_ui_with_layout(
                Vec2::new(metrics.total(), inner_height),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = RowMetrics::GAP;

                    // Priority grip: the only place a row can be dragged from, so
                    // selecting text or pressing a button never moves the task.
                    // An empty row has no task to move, so its grip is inert.
                    let can_drag = board.has_title(index);
                    let grip_sense = if can_drag {
                        egui::Sense::drag()
                    } else {
                        egui::Sense::hover()
                    };
                    let (grip_rect, grip) =
                        ui.allocate_exact_size(Vec2::new(metrics.grip, inner_height), grip_sense);
                    let centre = grip_rect.center();
                    for row in [-2.4_f32, 2.4] {
                        for column in [-2.4_f32, 2.4] {
                            ui.painter().circle_filled(
                                centre + Vec2::new(column, row),
                                0.9,
                                theme::muted(dark),
                            );
                        }
                    }
                    if can_drag {
                        cursor::drag(&grip);
                        dragging_this = grip.dragged();
                        grip.dnd_set_drag_payload(DragRow(index));
                    }
                    grip.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, can_drag, strings.drag_hint)
                    });
                    if can_drag {
                        let _ = grip.on_hover_text(strings.drag_hint);
                    }

                    // Task field: transparent with a single underline, like the mock.
                    let task = ui.add_sized(
                        Vec2::new(metrics.title, 24.0),
                        egui::TextEdit::singleline(&mut board.slots[index].title)
                            .frame(egui::Frame::NONE)
                            .margin(Margin::symmetric(2, 3))
                            .font(FontId::proportional(14.5))
                            .hint_text(format!("{} {}", strings.task, index + 1))
                            .char_limit(MAX_TITLE_CHARS),
                    );
                    cursor::text(&task);
                    let line = if task.has_focus() {
                        accent
                    } else {
                        theme::edge(dark)
                    };
                    ui.painter().line_segment(
                        [
                            pos2(task.rect.left(), task.rect.bottom()),
                            pos2(task.rect.right(), task.rect.bottom()),
                        ],
                        Stroke::new(1.5, line),
                    );

                    // Timer column: duration dropdown above the clock and start key.
                    ui.allocate_ui_with_layout(
                        Vec2::new(metrics.timer, inner_height),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;

                            let current_minutes = board.slots[index].focus_minutes;
                            let mut selected_minutes = current_minutes;
                            let combo = ui
                                .scope(|ui| {
                                    let mut style = (**ui.style()).clone();
                                    let widgets = &mut style.visuals.widgets;
                                    widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                                    widgets.inactive.bg_stroke =
                                        Stroke::new(1.5, theme::edge(dark));
                                    widgets.inactive.corner_radius = CornerRadius::same(3);
                                    widgets.inactive.fg_stroke = Stroke::new(1.0, theme::ink(dark));
                                    widgets.hovered.weak_bg_fill = Color32::TRANSPARENT;
                                    widgets.hovered.bg_stroke = Stroke::new(1.5, accent);
                                    widgets.hovered.corner_radius = CornerRadius::same(3);
                                    widgets.hovered.fg_stroke = Stroke::new(1.0, theme::ink(dark));
                                    widgets.active.weak_bg_fill = Color32::TRANSPARENT;
                                    widgets.active.bg_stroke = Stroke::new(1.5, accent);
                                    widgets.active.corner_radius = CornerRadius::same(3);
                                    widgets.active.fg_stroke = Stroke::new(1.0, theme::ink(dark));
                                    style.spacing.button_padding = Vec2::new(2.0, 0.0);
                                    style.text_styles.insert(
                                        egui::TextStyle::Button,
                                        FontId::proportional(11.0),
                                    );
                                    ui.set_style(style);
                                    egui::ComboBox::from_id_salt(("minutes", index))
                                        .selected_text(
                                            RichText::new(format!(
                                                "{} {}",
                                                current_minutes, strings.minutes
                                            ))
                                            .size(11.5),
                                        )
                                        .width(metrics.timer)
                                        .show_ui(ui, |ui| {
                                            for duration in DURATIONS {
                                                ui.selectable_value(
                                                    &mut selected_minutes,
                                                    duration,
                                                    format!("{duration} {}", strings.minutes),
                                                );
                                            }
                                        })
                                })
                                .inner;
                            // ComboBox only sets its current value, not a name. Give screen readers
                            // and the UI test something to announce ("mnt 1").
                            cursor::pointing(&combo.response);
                            combo.response.widget_info(|| {
                                let mut info = egui::WidgetInfo::new(egui::Role::ComboBox);
                                info.label = Some(format!("{} {}", strings.minutes, index + 1));
                                info.current_text_value = Some(current_minutes.to_string());
                                info
                            });
                            if selected_minutes != current_minutes {
                                board.set_minutes(index, selected_minutes);
                            }

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;

                                let time_text = if finished {
                                    strings.finished.to_owned()
                                } else {
                                    format_time(remaining)
                                };
                                let time_size = if finished { 10.5 } else { 13.0 };
                                let time_color = if finished {
                                    theme::finished(dark)
                                } else {
                                    theme::ink(dark)
                                };
                                ui.add_sized(
                                    Vec2::new(metrics.timer - 27.0, 19.0),
                                    egui::Label::new(
                                        RichText::new(time_text)
                                            .font(FontId::monospace(time_size))
                                            .strong()
                                            .color(time_color),
                                    ),
                                );

                                let play_hint = if running {
                                    strings.pause
                                } else {
                                    strings.start
                                };
                                // A blank slot can be paused but never started.
                                let can_start = board.has_title(index);
                                if go_button(
                                    ui,
                                    dark,
                                    running,
                                    running || can_start,
                                    accent,
                                    play_hint,
                                )
                                .clicked()
                                {
                                    if board.would_switch(index) {
                                        // Do not pause the running timer until the user confirms.
                                        response.switch_request = Some(index);
                                    } else {
                                        board.toggle(index, now_unix_ms);
                                    }
                                }
                            });
                        },
                    );

                    // Priority column: the two arrows swap this slot with a neighbour.
                    ui.allocate_ui_with_layout(
                        Vec2::new(metrics.prio, 41.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            // An empty slot has no task to promote or demote.
                            let can_move = board.has_title(index);
                            let can_up = can_move && index > 0;
                            if prio_button(ui, dark, true, can_up, strings.up).clicked() && can_up {
                                board.swap(index, index - 1);
                            }
                            let can_down = can_move && index + 1 < SLOT_COUNT;
                            if prio_button(ui, dark, false, can_down, strings.down).clicked()
                                && can_down
                            {
                                board.swap(index, index + 1);
                            }
                        },
                    );

                    let can_complete = board.has_title(index);
                    if done_button(ui, dark, quadrant, can_complete, strings.done).clicked()
                        && can_complete
                    {
                        if finished {
                            // A finished timer must go through the two-step review.
                            response.review_request = Some(index);
                        } else {
                            // Ask first; the app pauses the timer while the dialog
                            // is open and resumes it if the user cancels.
                            response.finish_request = Some(index);
                        }
                    }
                },
            );
        });

    // Hold a copy of the row under the pointer, so the drag reads as moving
    // the task rather than drawing a laser line somewhere on the board.
    if dragging_this {
        if let (Some(origin), Some(pointer)) = (
            ui.input(|input| input.pointer.press_origin()),
            ui.ctx().pointer_latest_pos(),
        ) {
            let offset = origin - frame.response.rect.min;
            let title = if board.slots[index].title.trim().is_empty() {
                strings.untitled_task
            } else {
                board.slots[index].title.as_str()
            };
            let time = if finished {
                strings.finished.to_owned()
            } else {
                format_time(remaining)
            };
            paint_drag_ghost(
                ui.ctx(),
                pointer - offset,
                frame.response.rect.size(),
                title,
                &time,
                board.slots[index].focus_minutes.into(),
                strings.minutes,
                running,
                finished,
                board.has_title(index),
                quadrant,
                dark,
            );
        }
    }

    if let Some(source) = frame.response.dnd_hover_payload::<DragRow>() {
        let source = source.0;
        if source != index {
            cursor::drop_target(&frame.response, true);
            let y = if source < index {
                frame.response.rect.top()
            } else {
                frame.response.rect.bottom()
            };
            ui.painter().line_segment(
                [
                    pos2(frame.response.rect.left(), y),
                    pos2(frame.response.rect.right(), y),
                ],
                Stroke::new(2.5, accent),
            );
        }
    }
    if let Some(source) = frame.response.dnd_release_payload::<DragRow>() {
        if source.0 != index {
            board.move_to(source.0, index);
        }
    }

    let fill = if dragging_this {
        theme::row_dragging(dark)
    } else if running {
        theme::row_active(dark)
    } else if frame.response.hovered() {
        theme::row_hover(dark)
    } else {
        theme::row_veil(dark)
    };
    ui.painter().set(
        background,
        egui::Shape::rect_filled(frame.response.rect, CornerRadius::same(4), fill),
    );
    if dragging_this {
        ui.painter().rect_stroke(
            frame.response.rect,
            CornerRadius::same(4),
            Stroke::new(1.0, accent),
            egui::StrokeKind::Inside,
        );
    }
}

/// A floating copy of the dragged row. It is painted on the tooltip layer, so
/// the board's scroll clip and the rows below it cannot cover it.
///
/// The ghost is a full snapshot of the row: the same grip dots, the same
/// left-aligned task title, the same timer column on the right (duration above
/// the clock), and the same priority and finish columns — nothing is centred
/// or rearranged, so the grabbed copy looks exactly like the row underneath.
#[allow(clippy::too_many_arguments)]
fn paint_drag_ghost(
    ctx: &egui::Context,
    pos: egui::Pos2,
    size: Vec2,
    title: &str,
    time: &str,
    minutes: u32,
    minutes_label: &str,
    running: bool,
    finished: bool,
    can_start: bool,
    quadrant: Quadrant,
    dark: bool,
) {
    let accent = theme::quadrant_accent(quadrant, dark);
    let width = (size.x - 6.0).max(60.0);
    let height = (size.y - 2.0).max(34.0);
    let shadow = egui::epaint::Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 130 } else { 60 }),
    };
    let metrics = RowMetrics::for_width(width);

    egui::Area::new(egui::Id::unique("pungkas-drag-ghost"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(theme::drag_ghost(quadrant, dark))
                .stroke(Stroke::new(1.5, accent))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(3, 1))
                .shadow(shadow)
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.allocate_ui_with_layout(
                        Vec2::new(metrics.total(), height),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            // Reserve the whole row before painting. The
                            // painted columns below do not allocate their own
                            // width, so without this a short title would pull
                            // the timer and the buttons towards the middle.
                            ui.set_min_size(Vec2::new(metrics.total(), height));
                            ui.spacing_mut().item_spacing.x = RowMetrics::GAP;

                            // Grip dots, same position and colour as the live row.
                            let (grip, _) = ui.allocate_exact_size(
                                Vec2::new(metrics.grip, height - 8.0),
                                egui::Sense::hover(),
                            );
                            let centre = grip.center();
                            for row in [-2.4_f32, 2.4] {
                                for column in [-2.4_f32, 2.4] {
                                    ui.painter().circle_filled(
                                        centre + Vec2::new(column, row),
                                        0.9,
                                        theme::muted(dark),
                                    );
                                }
                            }

                            // Task title: flush left with an underline, exactly
                            // like the field in the live row.
                            let title_slot = ui.allocate_ui_with_layout(
                                Vec2::new(metrics.title, 24.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    // Claim the full title column even when
                                    // the text is short, so the timer column
                                    // always starts at the same x position.
                                    ui.set_min_width(metrics.title);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(title).size(14.5).color(theme::ink(dark)),
                                        )
                                        .truncate(),
                                    );
                                },
                            );
                            ui.painter().line_segment(
                                [
                                    pos2(
                                        title_slot.response.rect.left(),
                                        title_slot.response.rect.bottom(),
                                    ),
                                    pos2(
                                        title_slot.response.rect.right(),
                                        title_slot.response.rect.bottom(),
                                    ),
                                ],
                                Stroke::new(1.5, theme::edge(dark)),
                            );

                            // Timer column on the right: duration above the row
                            // that holds the clock and the play/pause key,
                            // matching the live row's timer column.
                            ui.allocate_ui_with_layout(
                                Vec2::new(metrics.timer, height),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_min_size(Vec2::new(metrics.timer, height));
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    // Duration chip, drawn like the combo box.
                                    let (duration_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(metrics.timer, 17.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_stroke(
                                        duration_rect,
                                        CornerRadius::same(3),
                                        Stroke::new(1.5, theme::edge(dark)),
                                        egui::StrokeKind::Inside,
                                    );
                                    ui.painter().text(
                                        duration_rect.left_center() + Vec2::new(3.0, 0.0),
                                        Align2::LEFT_CENTER,
                                        format!("{minutes} {minutes_label}"),
                                        FontId::proportional(11.0),
                                        theme::muted(dark),
                                    );
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        let time_color = if finished {
                                            theme::finished(dark)
                                        } else {
                                            theme::ink(dark)
                                        };
                                        let time_size = if finished { 10.5 } else { 13.0 };
                                        ui.add_sized(
                                            Vec2::new(metrics.timer - 27.0, 19.0),
                                            egui::Label::new(
                                                RichText::new(time)
                                                    .font(FontId::monospace(time_size))
                                                    .strong()
                                                    .color(time_color),
                                            ),
                                        );
                                        // The play/pause key, drawn like go_button.
                                        let plate = if running {
                                            theme::edge(dark)
                                        } else if can_start {
                                            theme::ink(dark)
                                        } else {
                                            theme::edge(dark)
                                        };
                                        let (rect, _) = ui.allocate_exact_size(
                                            Vec2::new(24.0, 19.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::same(3),
                                            plate,
                                        );
                                        let centre = rect.center();
                                        let fg = if can_start && !running {
                                            theme::background(dark)
                                        } else {
                                            theme::muted(dark)
                                        };
                                        if running {
                                            for dx in [-3.5_f32, 1.5] {
                                                ui.painter().rect_filled(
                                                    egui::Rect::from_min_size(
                                                        pos2(centre.x + dx, centre.y - 4.0),
                                                        Vec2::new(2.0, 8.0),
                                                    ),
                                                    CornerRadius::same(0),
                                                    fg,
                                                );
                                            }
                                        } else {
                                            ui.painter().add(egui::Shape::convex_polygon(
                                                vec![
                                                    pos2(centre.x - 3.0, centre.y - 4.5),
                                                    pos2(centre.x - 3.0, centre.y + 4.5),
                                                    pos2(centre.x + 4.5, centre.y),
                                                ],
                                                fg,
                                                Stroke::NONE,
                                            ));
                                        }
                                    });
                                },
                            );

                            // Priority arrows column.
                            ui.allocate_ui_with_layout(
                                Vec2::new(metrics.prio, 41.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_min_width(metrics.prio);
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    for up in [true, false] {
                                        let rect = egui::Rect::from_min_size(
                                            ui.cursor().min,
                                            Vec2::new(24.0, 15.0),
                                        );
                                        let fg = theme::muted(dark);
                                        ui.painter().rect_stroke(
                                            rect,
                                            CornerRadius::same(3),
                                            Stroke::new(1.5, theme::edge(dark)),
                                            egui::StrokeKind::Inside,
                                        );
                                        let centre = rect.center();
                                        let points = if up {
                                            vec![
                                                pos2(centre.x, centre.y - 3.2),
                                                pos2(centre.x - 4.0, centre.y + 2.6),
                                                pos2(centre.x + 4.0, centre.y + 2.6),
                                            ]
                                        } else {
                                            vec![
                                                pos2(centre.x, centre.y + 3.2),
                                                pos2(centre.x - 4.0, centre.y - 2.6),
                                                pos2(centre.x + 4.0, centre.y - 2.6),
                                            ]
                                        };
                                        ui.painter().add(egui::Shape::convex_polygon(
                                            points,
                                            fg,
                                            Stroke::NONE,
                                        ));
                                        ui.allocate_space(Vec2::new(0.0, 15.0));
                                    }
                                },
                            );

                            // Finish button: round ring with a check mark.
                            ui.allocate_ui_with_layout(
                                Vec2::new(metrics.done, 30.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_min_width(metrics.done);
                                    let rect = egui::Rect::from_center_size(
                                        ui.cursor().min + Vec2::new(15.0, 15.0),
                                        Vec2::splat(metrics.done),
                                    );
                                    let centre = rect.center();
                                    ui.painter()
                                        .circle_filled(centre, 14.0, Color32::TRANSPARENT);
                                    ui.painter().circle_stroke(
                                        centre,
                                        14.0,
                                        Stroke::new(2.0, accent),
                                    );
                                    let ink = accent;
                                    ui.painter().line_segment(
                                        [
                                            pos2(centre.x - 4.6, centre.y + 0.2),
                                            pos2(centre.x - 1.4, centre.y + 3.4),
                                        ],
                                        Stroke::new(2.0, ink),
                                    );
                                    ui.painter().line_segment(
                                        [
                                            pos2(centre.x - 1.4, centre.y + 3.4),
                                            pos2(centre.x + 5.0, centre.y - 3.8),
                                        ],
                                        Stroke::new(2.0, ink),
                                    );
                                },
                            );
                        },
                    );
                });
        });
}

/// Filled play triangle, or pause bars while the timer runs.
fn go_button(
    ui: &mut egui::Ui,
    dark: bool,
    running: bool,
    enabled: bool,
    accent: Color32,
    hint: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(24.0, 19.0), egui::Sense::click());
    let painter = ui.painter();
    let plate = if enabled {
        theme::ink(dark)
    } else {
        theme::edge(dark)
    };
    painter.rect_filled(rect, CornerRadius::same(3), plate);
    if running {
        painter.rect_stroke(
            rect.expand(1.0),
            CornerRadius::same(4),
            Stroke::new(2.0, accent),
            egui::StrokeKind::Outside,
        );
    }
    let fg = if enabled {
        theme::background(dark)
    } else {
        theme::muted(dark)
    };
    let centre = rect.center();
    if running {
        for dx in [-3.5_f32, 1.5] {
            painter.rect_filled(
                egui::Rect::from_min_size(pos2(centre.x + dx, centre.y - 4.0), Vec2::new(2.0, 8.0)),
                CornerRadius::same(0),
                fg,
            );
        }
    } else {
        painter.add(egui::Shape::convex_polygon(
            vec![
                pos2(centre.x - 3.0, centre.y - 4.5),
                pos2(centre.x - 3.0, centre.y + 4.5),
                pos2(centre.x + 4.5, centre.y),
            ],
            fg,
            Stroke::NONE,
        ));
    }
    cursor::pointing(&response);
    cursor::enabled(&response, enabled);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    response.on_hover_text(hint)
}

/// Small transparent triangle button used for the priority arrows.
fn prio_button(
    ui: &mut egui::Ui,
    dark: bool,
    up: bool,
    enabled: bool,
    hint: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(24.0, 15.0), egui::Sense::click());
    let hovered = enabled && response.hovered();
    let fill = if hovered {
        theme::ink(dark)
    } else {
        Color32::TRANSPARENT
    };
    let fg = if !enabled {
        theme::muted(dark)
    } else if hovered {
        theme::background(dark)
    } else {
        theme::ink(dark)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(3), fill);
    painter.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(1.5, theme::edge(dark)),
        egui::StrokeKind::Inside,
    );
    let centre = rect.center();
    let points = if up {
        vec![
            pos2(centre.x, centre.y - 3.2),
            pos2(centre.x - 4.0, centre.y + 2.6),
            pos2(centre.x + 4.0, centre.y + 2.6),
        ]
    } else {
        vec![
            pos2(centre.x, centre.y + 3.2),
            pos2(centre.x - 4.0, centre.y - 2.6),
            pos2(centre.x + 4.0, centre.y - 2.6),
        ]
    };
    painter.add(egui::Shape::convex_polygon(points, fg, Stroke::NONE));
    cursor::enabled(&response, enabled);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    if enabled {
        response.on_hover_text(hint)
    } else {
        response
    }
}

/// Round finish button with a drawn check mark. The mock uses ✓; drawing it
/// keeps the mark crisp even when the bundled font has no check glyph.
fn done_button(
    ui: &mut egui::Ui,
    dark: bool,
    quadrant: Quadrant,
    enabled: bool,
    hint: &str,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::splat(metrics_done()), egui::Sense::click());
    let accent = theme::quadrant_accent(quadrant, dark);
    let hovered = enabled && response.hovered();
    let ring = if enabled { accent } else { theme::edge(dark) };
    let fill = if hovered {
        accent
    } else {
        Color32::TRANSPARENT
    };
    let ink = if hovered {
        theme::background(dark)
    } else if enabled {
        accent
    } else {
        theme::muted(dark)
    };

    let centre = rect.center();
    let painter = ui.painter();
    painter.circle_filled(centre, 14.0, fill);
    painter.circle_stroke(centre, 14.0, Stroke::new(2.0, ring));
    painter.line_segment(
        [
            pos2(centre.x - 4.6, centre.y + 0.2),
            pos2(centre.x - 1.4, centre.y + 3.4),
        ],
        Stroke::new(2.0, ink),
    );
    painter.line_segment(
        [
            pos2(centre.x - 1.4, centre.y + 3.4),
            pos2(centre.x + 5.0, centre.y - 3.8),
        ],
        Stroke::new(2.0, ink),
    );

    cursor::enabled(&response, enabled);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    if enabled {
        response.on_hover_text(hint)
    } else {
        response
    }
}

fn metrics_done() -> f32 {
    RowMetrics::DONE
}

fn format_time(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};
    use std::cell::RefCell;

    #[test]
    fn renders_brand_and_all_quadrants() {
        let mut board = Board::default();
        let mut lang = Lang::Id;
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(
                ui,
                &mut board,
                &mut lang,
                0,
                BackgroundStyle::Desk,
                None,
                None,
                None,
                false,
            );
        });
        harness.run();

        let _ = harness.get_by_label("Pungkas");
        for category in [
            "Lakukan sekarang",
            "Jadwalkan",
            "Delegasikan",
            "Hapus / tunda",
        ] {
            let _ = harness.get_by_label(category);
        }
    }

    #[test]
    fn header_buttons_report_theme_background_and_help() {
        use std::cell::Cell;

        let mut board = Board::default();
        let mut lang = Lang::Id;
        let flags = Cell::new((false, false, false));
        let mut harness = Harness::new_ui(|ui| {
            let response = show(
                ui,
                &mut board,
                &mut lang,
                0,
                BackgroundStyle::Desk,
                None,
                None,
                None,
                false,
            );
            flags.set((
                flags.get().0 || response.theme_toggle,
                flags.get().1 || response.background_toggle,
                flags.get().2 || response.help_request,
            ));
        });
        harness.run();

        // The harness may start in either system theme; the drawn toggle names
        // the mode you can switch to.
        let theme_label = if harness.query_by_label("Mode gelap").is_some() {
            "Mode gelap"
        } else {
            "Mode terang"
        };
        harness.get_by_label(theme_label).click();
        harness.run();
        assert!(flags.get().0);

        harness.get_by_label("Latar lengkung fokus").click();
        harness.run();
        assert!(flags.get().1);

        harness.get_by_label("Bantuan").click();
        harness.run();
        assert!(flags.get().2);
    }

    #[test]
    fn manual_dnd_reminder_is_visible_while_focusing() {
        let mut board = Board::default();
        let mut lang = Lang::Id;
        let mut harness = Harness::new_ui(|ui| {
            let view = DndView {
                automatic: false,
                banner: session_view::DndBanner::Reminder,
            };
            let _ = show(
                ui,
                &mut board,
                &mut lang,
                0,
                BackgroundStyle::Desk,
                Some(view),
                None,
                None,
                false,
            );
        });
        harness.run();

        let _ = harness.get_by_label("Fokus jalan. Nyalakan DND.");
        let _ = harness.get_by_label("Buka pengaturan");
    }

    #[test]
    fn pressing_play_on_another_slot_asks_before_switching() {
        use std::cell::{Cell, RefCell};

        let board = RefCell::new(Board::default());
        board.borrow_mut().set_title(0, "Tulis proposal");
        board.borrow_mut().set_title(1, "Balas email");
        board.borrow_mut().start(0, 0);
        let switch = Cell::new(None);
        let mut lang = Lang::Id;
        let mut harness = Harness::new_ui(|ui| {
            let response = show(
                ui,
                &mut board.borrow_mut(),
                &mut lang,
                0,
                BackgroundStyle::Desk,
                None,
                None,
                None,
                false,
            );
            if response.switch_request.is_some() {
                switch.set(response.switch_request);
            }
        });
        harness.run();

        {
            let mut starts = harness.get_all_by_label("Mulai");
            starts.next().expect("a start button").click();
        }
        harness.run();

        assert_eq!(switch.get(), Some(1));
        assert_eq!(board.borrow().active_slot, Some(0));
        assert!(board.borrow().slots[0].timer.is_running());
        assert!(!board.borrow().slots[1].timer.is_running());
    }

    #[test]
    fn header_settings_and_hide_chips_report() {
        use std::cell::Cell;

        let mut board = Board::default();
        let mut lang = Lang::Id;
        let flags = Cell::new((false, false));
        let mut harness = Harness::new_ui(|ui| {
            let response = show(
                ui,
                &mut board,
                &mut lang,
                0,
                BackgroundStyle::Desk,
                None,
                None,
                None,
                false,
            );
            flags.set((
                flags.get().0 || response.settings_request,
                flags.get().1 || response.hide_request,
            ));
        });
        harness.run();

        harness.get_by_label("Pengaturan").click();
        harness.run();
        assert!(flags.get().0);

        harness.get_by_label("Tutup").click();
        harness.run();
        assert!(flags.get().1);
    }

    #[test]
    fn every_slot_and_column_header_is_visible() {
        let mut board = Board::default();
        let mut lang = Lang::Id;
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(
                ui,
                &mut board,
                &mut lang,
                0,
                BackgroundStyle::Desk,
                None,
                None,
                None,
                false,
            );
        });
        harness.run();

        for header in ["Tugas", "Timer", "Prio", "Status"] {
            let _ = harness.get_by_label(header);
        }
        assert_eq!(harness.get_all_by_label("Mulai").count(), 8);
        assert_eq!(harness.get_all_by_label("Selesai").count(), 8);
        assert!(harness.query_by_label("OK").is_none());
    }

    #[test]
    fn blank_task_cannot_start_or_finish() {
        let board = RefCell::new(Board::default());
        let mut lang = Lang::Id;
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(
                ui,
                &mut board.borrow_mut(),
                &mut lang,
                0,
                BackgroundStyle::Desk,
                None,
                None,
                None,
                false,
            );
        });
        harness.run();

        harness
            .get_all_by_label("Mulai")
            .next()
            .expect("a start button")
            .click();
        harness
            .get_all_by_label("Selesai")
            .next()
            .expect("a finish button")
            .click();
        harness.run();

        assert!(board.borrow().active_slot.is_none());
        assert!(board.borrow().slots[0].title.is_empty());
    }

    #[test]
    fn finish_button_asks_for_confirmation() {
        use std::cell::{Cell, RefCell};

        let board = RefCell::new(Board::default());
        board.borrow_mut().slots[0].title = "Tulis catatan".to_owned();
        let requested = Cell::new(None);
        let mut lang = Lang::Id;
        let mut harness = Harness::new_ui(|ui| {
            let response = show(
                ui,
                &mut board.borrow_mut(),
                &mut lang,
                0,
                BackgroundStyle::Desk,
                None,
                None,
                None,
                false,
            );
            if response.finish_request.is_some() {
                requested.set(response.finish_request);
            }
        });
        harness.run();

        harness
            .get_all_by_label("Selesai")
            .next()
            .expect("a finish button")
            .click();
        harness.run();

        assert_eq!(requested.get(), Some(0));
        assert_eq!(board.borrow().slots[0].title, "Tulis catatan");
    }

    #[test]
    fn english_header_uses_finish() {
        let mut board = Board::default();
        let mut lang = Lang::En;
        let mut harness = Harness::new_ui(|ui| {
            let _ = show(
                ui,
                &mut board,
                &mut lang,
                0,
                BackgroundStyle::Desk,
                None,
                None,
                None,
                false,
            );
        });
        harness.run();

        let _ = harness.get_by_label("Task");
        let _ = harness.get_by_label("Timer");
        let _ = harness.get_by_label("Prio");
        let _ = harness.get_by_label("Status");
        assert_eq!(harness.get_all_by_label("Finish").count(), 8);
        assert!(harness.query_by_label("OK").is_none());
    }

    #[test]
    fn eight_rows_fit_with_the_dnd_banner() {
        use egui_kittest::kittest::NodeT;

        let mut board = Board::default();
        let mut lang = Lang::Id;
        let mut harness = Harness::builder()
            .with_size(Vec2::new(420.0, 640.0))
            .build_ui(|ui| {
                let view = DndView {
                    automatic: true,
                    banner: session_view::DndBanner::Active,
                };
                let _ = show(
                    ui,
                    &mut board,
                    &mut lang,
                    0,
                    BackgroundStyle::Desk,
                    Some(view),
                    None,
                    None,
                    false,
                );
            });
        harness.run();

        let rects: Vec<_> = harness
            .get_all_by_label("Selesai")
            .filter_map(|node| node.accesskit_node().bounding_box())
            .collect();
        assert_eq!(rects.len(), 8);
        let bottom = rects.iter().map(|rect| rect.y1).fold(0.0_f64, f64::max);
        assert!(
            bottom <= 620.0,
            "row 8 ends at {bottom}, below the 640 px window"
        );

        let settings = harness
            .get_by_label("Buka pengaturan")
            .accesskit_node()
            .bounding_box()
            .expect("settings button bounds");
        assert!(
            settings.x1 <= 410.0,
            "the DND settings button ends at {}, outside the 420 px window",
            settings.x1
        );
    }

    #[test]
    fn eight_rows_fit_with_the_break_banner() {
        use egui_kittest::kittest::NodeT;

        let mut board = Board::default();
        let mut lang = Lang::Id;
        let mut harness = Harness::builder()
            .with_size(Vec2::new(420.0, 640.0))
            .build_ui(|ui| {
                let _ = show(
                    ui,
                    &mut board,
                    &mut lang,
                    0,
                    BackgroundStyle::Desk,
                    None,
                    Some(BreakView {
                        remaining_secs: 600,
                        finished: false,
                    }),
                    None,
                    false,
                );
            });
        harness.run();

        let rects: Vec<_> = harness
            .get_all_by_label("Selesai")
            .filter_map(|node| node.accesskit_node().bounding_box())
            .collect();
        assert_eq!(rects.len(), 8);
        let bottom = rects.iter().map(|rect| rect.y1).fold(0.0_f64, f64::max);
        assert!(
            bottom <= 620.0,
            "row 8 ends at {bottom}, below the 640 px window"
        );
    }

    #[test]
    fn eight_rows_fit_the_default_window_without_scrolling() {
        use egui_kittest::kittest::NodeT;

        let mut board = Board::default();
        let mut lang = Lang::Id;
        let mut harness = Harness::builder()
            .with_size(Vec2::new(420.0, 640.0))
            .build_ui(|ui| {
                let _ = show(
                    ui,
                    &mut board,
                    &mut lang,
                    0,
                    BackgroundStyle::Desk,
                    None,
                    None,
                    None,
                    false,
                );
            });
        harness.run();

        let rects: Vec<_> = harness
            .get_all_by_label("Selesai")
            .filter_map(|node| node.accesskit_node().bounding_box())
            .collect();
        assert_eq!(rects.len(), 8);
        let bottom = rects.iter().map(|rect| rect.y1).fold(0.0_f64, f64::max);
        assert!(
            bottom <= 620.0,
            "row 8 ends at {bottom}, below the 640 px window"
        );
    }

    #[test]
    fn dragging_a_blank_slot_does_not_move_tasks_or_carry_minutes() {
        use egui_kittest::kittest::NodeT;

        let board = RefCell::new(Board::default());
        board.borrow_mut().set_title(0, "Tulis proposal");
        board.borrow_mut().set_minutes(1, 75);
        let mut lang = Lang::Id;
        let mut harness = Harness::builder()
            .with_size(Vec2::new(420.0, 640.0))
            .build_ui(|ui| {
                let _ = show(
                    ui,
                    &mut board.borrow_mut(),
                    &mut lang,
                    0,
                    BackgroundStyle::Desk,
                    None,
                    None,
                    None,
                    false,
                );
            });
        harness.run();

        let mut grips: Vec<_> = harness
            .get_all_by_label("Seret untuk memindah prioritas")
            .collect();
        grips.sort_by(|a, b| {
            let ay = a.accesskit_node().bounding_box().map_or(0.0, |r| r.y0);
            let by = b.accesskit_node().bounding_box().map_or(0.0, |r| r.y0);
            ay.total_cmp(&by)
        });
        assert_eq!(grips.len(), 8);
        assert!(
            !grips[0].accesskit_node().is_disabled(),
            "a titled row keeps its drag handle"
        );
        assert!(
            grips[1].accesskit_node().is_disabled(),
            "an empty row must not offer a drag handle"
        );
        let centre = |rect: &egui::accesskit::Rect| {
            pos2(
                ((rect.x0 + rect.x1) / 2.0) as f32,
                ((rect.y0 + rect.y1) / 2.0) as f32,
            )
        };
        let empty_row_grip = centre(
            &grips[1]
                .accesskit_node()
                .bounding_box()
                .expect("empty grip bounds"),
        );
        let task_row_grip = centre(
            &grips[0]
                .accesskit_node()
                .bounding_box()
                .expect("task grip bounds"),
        );

        harness.drag_at(empty_row_grip);
        harness.hover_at(empty_row_grip + Vec2::new(0.0, -10.0));
        harness.hover_at(task_row_grip);
        harness.drop_at(task_row_grip);
        harness.run();

        let board = board.borrow();
        assert_eq!(board.slots[0].title, "Tulis proposal");
        assert_eq!(board.slots[1].title, "");
        assert_eq!(board.slots[1].focus_minutes, 75);
    }

    #[test]
    fn drag_ghost_keeps_the_finish_ring_at_the_right_edge_for_a_short_title() {
        let mut harness = Harness::new_ui(|ui| {
            paint_drag_ghost(
                ui.ctx(),
                pos2(10.0, 10.0),
                Vec2::new(360.0, 44.0),
                "A",
                "25:00",
                25,
                "mnt",
                false,
                false,
                true,
                Quadrant::Q1,
                false,
            );
        });
        harness.run();

        let ring_x = harness
            .output()
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Circle(circle) if (circle.radius - 14.0).abs() < 0.01 => {
                    Some(circle.center.x)
                }
                _ => None,
            })
            .expect("the ghost should paint its finish ring");

        // The ghost starts at x = 10 and is 360 wide. Its right margin is
        // 3 px, and the ring is centred in a 30 px column, so the expected
        // centre is 352. A collapsed title column used to pull this towards
        // the middle of the row.
        assert!(
            ring_x > 330.0,
            "finish ring drifted away from the right edge: x = {ring_x}"
        );
    }
}
