//! Plants in the Scene View (Paul 2026-12-29: "I also am not able to
//! specifically click items in terrain like bushes grass trees etc remove or
//! edit them in the scene view tab"): the trees, bushes, rocks and props a
//! terrain holds, painted or placed by its scatter rules. They aren't
//! Instances, so a click on one gives a [`PlantRef`]
//! (`axcenity_scene::pick_plant`), a selected one gets the blue box, and a
//! drag that starts on a selected one moves the selected plants along the
//! ground. A drag that starts on a plant not selected draws a selection
//! box as one from empty ground does, so a forest seen from above can
//! still be boxed.

use super::box_filter::BoxKind;
use super::*;

/// At most this many selected plants get a box drawn each frame; a box
/// selection over a forest can hold thousands.
pub(super) const MAX_PLANT_BOXES: usize = 400;

/// The selected plants being dragged by one of them along the ground.
#[derive(Clone, Debug, PartialEq)]
pub struct PlantDrag {
    /// The plant the drag started on, as it was then.
    pub grabbed: PlantRef,
    /// Where on its terrain's ground the mouse is now (world units).
    pub to: Vec3,
    /// True on the frame the button is let go, which ends the undo step.
    pub done: bool,
}

impl Viewport {
    /// The nearest plant under the screen point `at`, if it's nearer than
    /// any part a click could pick there.
    pub(super) fn plant_at(
        &self,
        world: &World,
        assets: &Assets,
        screen: &Screen,
        at: egui::Pos2,
    ) -> Option<axcenity_scene::PlantHit> {
        if !self.box_filter.allows(BoxKind::Plants) && self.box_filter.clicks {
            return None;
        }
        let ray = screen.ray(at);
        let hit = axcenity_scene::pick_plant(world, assets, ray, |id| self.unpickable(world, id))?;
        let part = self
            .pick_unlocked(world, ray)
            .filter(|part| world.get(part.part).map(Instance::class) != Some(ClassName::Terrain));
        part.is_none_or(|part| hit.distance < part.distance)
            .then_some(hit)
    }

    /// Whether the left button went down this frame, or the drag starting
    /// now began, on one of the `selected` plants: that drag moves them.
    pub(super) fn press_on_selected_plant(
        &self,
        ui: &egui::Ui,
        world: &World,
        assets: &Assets,
        screen: &Screen,
        selected: &[PlantRef],
    ) -> Option<PlantRef> {
        if selected.is_empty() {
            return None;
        }
        let at = ui.input(|input| input.pointer.press_origin())?;
        let hit = self.plant_at(world, assets, screen, at)?;
        selected
            .iter()
            .any(|plant| same_plant(plant, &hit.plant))
            .then_some(hit.plant)
    }

    /// Starts, continues and ends dragging the selected plants. `grab` is
    /// the selected plant a drag starting this frame began on. Returns
    /// whether a plant drag has the left button, and where it's dragged.
    pub(super) fn plant_drag_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        grab: Option<PlantRef>,
    ) -> (bool, Option<PlantDrag>) {
        if self.plant_grab.is_none()
            && response.drag_started_by(egui::PointerButton::Primary)
            && !ui.input(|input| input.modifiers.alt)
            && let Some(plant) = grab
        {
            self.plant_grab = Some(plant);
        }
        let Some(grabbed) = self.plant_grab.clone() else {
            return (false, None);
        };
        let (down, escape) = ui.input(|input| {
            (
                input.pointer.primary_down(),
                input.key_pressed(egui::Key::Escape),
            )
        });
        let pointer = ui.input(|input| input.pointer.latest_pos());
        let to = pointer
            .and_then(|pointer| ground_point(world, grabbed.terrain, screen.ray(pointer)))
            .or_else(|| self.plant_last.take());
        if let Some(to) = to {
            self.plant_last = Some(to);
        }
        let done = !down || escape;
        if done {
            self.plant_grab = None;
            self.plant_last = None;
        }
        ui.ctx().request_repaint();
        (true, to.map(|to| PlantDrag { grabbed, to, done }))
    }
}

/// The blue boxes round the selected plants (up to
/// [`MAX_PLANT_BOXES`] of them).
pub(super) fn paint_plant_boxes(
    ui: &egui::Ui,
    rect: egui::Rect,
    screen: &Screen,
    world: &World,
    assets: &Assets,
    plants: &[PlantRef],
) {
    if plants.is_empty() {
        return;
    }
    let painter = ui.painter_at(rect);
    let glow = egui::Stroke::new(SELECTION_WIDTH + 3.0, SELECTION_COLOR.gamma_multiply(0.25));
    let stroke = egui::Stroke::new(SELECTION_WIDTH, SELECTION_COLOR);
    for plant in plants.iter().take(MAX_PLANT_BOXES) {
        let Some(transform) = axcenity_scene::plant_box(world, assets, plant) else {
            continue;
        };
        let lines: Vec<_> = axcenity_scene::box_edges(transform)
            .into_iter()
            .filter_map(|(a, b)| screen.line(a, b))
            .collect();
        for line in &lines {
            painter.line_segment(*line, glow);
        }
        for line in &lines {
            painter.line_segment(*line, stroke);
        }
    }
}

/// Whether `a` and `b` are the same plant: on the same terrain, of the
/// same source, on the same sample, both painted or both generated.
pub fn same_plant(a: &PlantRef, b: &PlantRef) -> bool {
    a.terrain == b.terrain
        && a.painted == b.painted
        && a.instance.source == b.instance.source
        && a.instance.x.to_bits() == b.instance.x.to_bits()
        && a.instance.z.to_bits() == b.instance.z.to_bits()
}
