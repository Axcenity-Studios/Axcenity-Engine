//! Placing a piece armed in the Place panel (`app/place_browser.rs`): its
//! ghost follows the mouse over the Scene view (the app makes it, as
//! `viewport/ghost.rs` says), and a click asks for one there. The tool
//! stays armed, so a row of pieces is a click each; Esc puts it down.

use eframe::egui;

use super::Viewport;

impl Viewport {
    /// With the piece shown as `_name` armed (its ghost's label names it):
    /// the crosshair over the view, and whether a left click (not Alt's orbit) asked for one where the
    /// mouse is.
    pub(super) fn piece_place_input(
        &self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: egui::Rect,
        _name: &str,
    ) -> bool {
        let (pointer, alt) = ui.input(|input| (input.pointer.latest_pos(), input.modifiers.alt));
        let Some(pointer) = pointer.filter(|_| response.contains_pointer()) else {
            return false;
        };
        if pointer.y > rect.min.y {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        response.clicked_by(egui::PointerButton::Primary) && !alt
    }
}
