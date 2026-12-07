//! The side and bottom panels a workspace docks around its view, the same
//! everywhere (the Animation tab's Rig, Animate, Logic and Sequencer, the
//! Model Studio): each can be resized by its edge, collapsed by its button
//! in the toolbar, by dragging its edge past its smallest size or by
//! double-clicking that edge, and opened again the same ways (a collapsed
//! panel leaves a thin grab handle at its edge). Sizes are kept per panel
//! id while the editor runs.

use eframe::egui;

use crate::theme::icons;
use crate::widgets;

/// Which edge of the view a panel docks to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    /// What's in the view: an outline, bones or objects.
    Left,
    /// Settings for what's open or selected (an inspector).
    Right,
    /// A timeline or dope sheet.
    Bottom,
}

impl Edge {
    /// Its toolbar button's icon.
    pub fn icon(self) -> &'static str {
        match self {
            Edge::Left => icons::SIDEBAR_SIMPLE,
            Edge::Right => icons::SLIDERS,
            Edge::Bottom => icons::SQUARE_HALF_BOTTOM,
        }
    }

    /// The size it starts at, the smallest it can be dragged to before it
    /// collapses, and the room it always leaves the view in the middle (so
    /// it can grow until the view is that small).
    fn sizes(self) -> (f32, f32, f32) {
        match self {
            Edge::Left => (200.0, 110.0, 320.0),
            Edge::Right => (280.0, 170.0, 320.0),
            Edge::Bottom => (260.0, 70.0, 120.0),
        }
    }
}

/// Which of a workspace's panels are open. One set is shared by all of a
/// tab's views, so hiding the settings in one hides them in the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Panels {
    pub left: bool,
    pub right: bool,
    pub bottom: bool,
}

impl Default for Panels {
    fn default() -> Self {
        Self {
            left: true,
            right: true,
            bottom: true,
        }
    }
}

impl Panels {
    /// Whether the panel at `edge` is open.
    pub fn open(&mut self, edge: Edge) -> &mut bool {
        match edge {
            Edge::Left => &mut self.left,
            Edge::Right => &mut self.right,
            Edge::Bottom => &mut self.bottom,
        }
    }

    /// The toolbar buttons that open and collapse the panels `edges` (each
    /// with what it holds, "the bones"), always in the order left, bottom,
    /// right, so every view puts them in the same place.
    pub fn toggles(&mut self, ui: &mut egui::Ui, edges: &[(Edge, &str)]) {
        for edge in [Edge::Left, Edge::Bottom, Edge::Right] {
            let Some((_, what)) = edges.iter().find(|(e, _)| *e == edge) else {
                continue;
            };
            let open = self.open(edge);
            let tip = if *open {
                format!("Collapse {what} (or drag its edge closed)")
            } else {
                format!("Show {what}")
            };
            if widgets::icon_button(ui, edge.icon(), &tip, *open).clicked() {
                *open = !*open;
            }
        }
    }
}

/// The panel `id` at `edge` of `ui`, resizable and collapsible, showing
/// `add_contents` while `open`. Returns what `add_contents` returned, or
/// `None` while it's collapsed.
pub fn panel<R>(
    ui: &mut egui::Ui,
    edge: Edge,
    id: impl Into<egui::Id>,
    open: &mut bool,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let (default, min, keep) = edge.sizes();
    let room = match edge {
        Edge::Left | Edge::Right => ui.available_width(),
        Edge::Bottom => ui.available_height(),
    };
    let max = (room - keep).max(min);
    // In a small view it starts at half the room at most.
    let start = default.min((room * 0.5).max(min)).min(max);
    let panel = match edge {
        Edge::Left => egui::Panel::left(id),
        Edge::Right => egui::Panel::right(id),
        Edge::Bottom => egui::Panel::bottom(id),
    };
    let shown = panel
        .resizable(true)
        .default_size(start)
        .min_size(min)
        .max_size(max)
        .show_collapsible(ui, open, |ui| {
            // Filled whatever is in it, so the panel is as big as its edge
            // was dragged (a panel sizes itself to what it holds).
            let inner = add_contents(ui);
            match edge {
                Edge::Left | Edge::Right => ui.take_available_width(),
                Edge::Bottom => ui.take_available_height(),
            }
            inner
        })
        .map(|shown| shown.inner);
    if shown.is_none() {
        grip(ui, edge);
    }
    shown
}

/// A collapsed panel's mark: a short bar in the middle of its edge, where
/// its grab handle is, so it can be seen and dragged open again.
fn grip(ui: &egui::Ui, edge: Edge) {
    let rect = ui.available_rect_before_wrap();
    let (center, size) = match edge {
        Edge::Left => (
            rect.left_center() + egui::vec2(2.0, 0.0),
            egui::vec2(3.0, 28.0),
        ),
        Edge::Right => (
            rect.right_center() - egui::vec2(2.0, 0.0),
            egui::vec2(3.0, 28.0),
        ),
        Edge::Bottom => (
            rect.center_bottom() - egui::vec2(0.0, 2.0),
            egui::vec2(28.0, 3.0),
        ),
    };
    let color = ui
        .visuals()
        .widgets
        .inactive
        .fg_stroke
        .color
        .gamma_multiply(0.9);
    ui.painter().rect_filled(
        egui::Rect::from_center_size(center, size),
        crate::theme::radius::NONE,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_flip_only_their_own_panel_and_a_closed_panel_draws_nothing() {
        let mut panels = Panels::default();
        *panels.open(Edge::Right) = false;
        assert_eq!(
            panels,
            Panels {
                left: true,
                right: false,
                bottom: true
            }
        );
        let ctx = crate::theme::test_context();
        let mut drawn = (false, false);
        let _ = crate::theme::run(&ctx, egui::RawInput::default(), |ui| {
            let mut left = true;
            let mut right = false;
            drawn.0 = panel(ui, Edge::Left, "left", &mut left, |_| true).unwrap_or(false);
            drawn.1 = panel(ui, Edge::Right, "right", &mut right, |_| true).unwrap_or(false);
        });
        assert_eq!(drawn, (true, false));
    }

    /// Draws a left panel holding only a short label, beside a view that
    /// takes drags, in an 1000x600 window, with `events`; returns the
    /// panel's width.
    fn left_width(ctx: &egui::Context, toolbar: bool, events: Vec<egui::Event>) -> (f32, f32) {
        let mut width = 0.0;
        let mut edge = 0.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        let _ = crate::theme::run(ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                if toolbar {
                    ui.horizontal(|ui| ui.label("A toolbar row first"));
                }
                let mut open = true;
                width = panel(ui, Edge::Left, "drawer", &mut open, |ui| {
                    ui.label("Hips");
                    ui.max_rect().width()
                })
                .unwrap_or(0.0);
                // The view beside it takes drags, as a timeline does.
                let rest = ui.available_rect_before_wrap();
                edge = rest.min.x;
                ui.allocate_rect(rest, egui::Sense::drag());
            });
        });
        (width, edge)
    }

    #[test]
    fn a_panel_with_little_in_it_still_grows_as_far_as_its_edge_is_dragged() {
        for toolbar in [false, true] {
            let ctx = crate::theme::test_context();
            let _ = left_width(&ctx, toolbar, Vec::new());
            let (start, x) = left_width(&ctx, toolbar, Vec::new());
            // The edge: where the panel ends.
            let edge = egui::pos2(x - 1.0, 300.0);
            let mut at = edge;
            let press = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            left_width(&ctx, toolbar, vec![egui::Event::PointerMoved(at)]);
            left_width(&ctx, toolbar, vec![press(at, true)]);
            for _ in 0..10 {
                at.x += 20.0;
                left_width(&ctx, toolbar, vec![egui::Event::PointerMoved(at)]);
            }
            left_width(&ctx, toolbar, vec![press(at, false)]);
            let (end, _) = left_width(&ctx, toolbar, Vec::new());
            assert!(
                end > start + 150.0,
                "dragged 200 points out, it went from {start} to {end} (toolbar first: {toolbar})"
            );
        }
    }
}
