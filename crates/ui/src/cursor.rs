//! Shared cursor rules for the custom-drawn widgets.
//!
//! egui only sets a pointer cursor for some built-in widgets. These helpers
//! keep the custom chips, timer keys, priority arrows, finish buttons, drag
//! handles, and disabled actions consistent.

use egui::{CursorIcon, Response};

/// A clickable action.
pub fn pointing(response: &Response) {
    if response.hovered() {
        response.ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
}

/// A clickable action that can be disabled.
pub fn enabled(response: &Response, enabled: bool) {
    if response.hovered() {
        response.ctx.set_cursor_icon(if enabled {
            CursorIcon::PointingHand
        } else {
            CursorIcon::NotAllowed
        });
    }
}

/// A text field or selectable label.
pub fn text(response: &Response) {
    if response.hovered() {
        response.ctx.set_cursor_icon(CursorIcon::Text);
    }
}

/// A drag handle: open hand on hover, closed hand while dragging.
pub fn drag(response: &Response) {
    if response.dragged() {
        response.ctx.set_cursor_icon(CursorIcon::Grabbing);
    } else if response.hovered() {
        response.ctx.set_cursor_icon(CursorIcon::Grab);
    }
}

/// A valid drop target while a row is being dragged.
pub fn drop_target(response: &Response, valid: bool) {
    if response.contains_pointer() {
        response.ctx.set_cursor_icon(if valid {
            CursorIcon::Grabbing
        } else {
            CursorIcon::NoDrop
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    #[test]
    fn checkbox_hover_sets_the_hand() {
        let mut harness = Harness::new_ui(|ui| {
            let mut checked = false;
            let response = ui.checkbox(&mut checked, "Test");
            pointing(&response);
        });
        harness.run();
        harness.get_by_label("Test").hover();
        harness.run();
        assert_eq!(
            harness.output().platform_output.cursor_icon,
            CursorIcon::PointingHand
        );
    }
}
