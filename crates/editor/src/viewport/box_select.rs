//! Box selection in the Scene View, as Unreal's marquee: Ctrl+Alt+left-drag
//! (Cmd+Option on macOS) draws a box, and letting go selects every part and
//! light icon it reaches. With Shift held too, they're added to the
//! selection instead.

use super::*;

/// Points the mouse must move before a box selects anything, so a
/// Ctrl+Alt click on its own leaves the selection alone.
const MIN_BOX_POINTS: f32 = 4.0;

/// A selection box being dragged: where the left button went down.
#[derive(Clone, Copy, Debug)]
pub(super) struct BoxDrag {
    from: egui::Pos2,
}

/// What a box selection picked when it was let go, for the app to select.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoxSelected {
    /// What to select, each once.
    pub ids: Vec<InstanceId>,
    /// Shift was held: add to the selection rather than replace it.
    pub add: bool,
}

/// True when `modifiers` start a box selection: Ctrl (Cmd) and Alt
/// (Option) together, with or without Shift.
pub(super) fn starts_box(modifiers: egui::Modifiers) -> bool {
    modifiers.command && modifiers.alt
}

impl Viewport {
    /// Starts, draws or ends a selection box. Returns whether the box has
    /// the left button this frame (so nothing else takes the press), and
    /// what it picked on the frame it's let go.
    pub(super) fn box_select_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        overlays: OverlayToggles,
    ) -> (bool, Option<BoxSelected>) {
        let (pressed, down, pointer, origin, modifiers, escape) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.pointer.press_origin(),
                input.modifiers,
                input.key_pressed(egui::Key::Escape),
            )
        });
        if self.box_drag.is_none()
            && pressed
            && starts_box(modifiers)
            && response.contains_pointer()
            && let Some(from) = origin.or(pointer)
        {
            self.box_drag = Some(BoxDrag { from });
        }
        let Some(drag) = self.box_drag else {
            return (false, None);
        };
        // Escape lets go without selecting anything.
        if escape {
            self.box_drag = None;
            return (true, None);
        }
        let Some(to) = pointer else {
            return (true, None);
        };
        if down {
            ui.ctx().request_repaint();
            return (true, None);
        }
        self.box_drag = None;
        let area = egui::Rect::from_two_pos(drag.from, to);
        if area.width() < MIN_BOX_POINTS && area.height() < MIN_BOX_POINTS {
            return (true, None);
        }
        let ids = self.boxed(world, screen, area, overlays);
        (
            true,
            Some(BoxSelected {
                ids,
                add: modifiers.shift,
            }),
        )
    }

    /// The box being dragged, on screen, to draw.
    pub(super) fn box_being_dragged(&self, ui: &egui::Ui) -> Option<egui::Rect> {
        let drag = self.box_drag?;
        let to = ui.input(|input| input.pointer.latest_pos())?;
        Some(egui::Rect::from_two_pos(drag.from, to))
    }

    /// What a box over the Scene View's `rect` from `from` to `to` (both
    /// in points) selects, with `overlays` shown, as letting go of a drag
    /// would.
    #[cfg(test)]
    pub fn box_pick(
        &self,
        world: &World,
        rect: egui::Rect,
        from: egui::Pos2,
        to: egui::Pos2,
        overlays: OverlayToggles,
    ) -> Vec<InstanceId> {
        let screen = self.editing_screen(rect);
        self.boxed(world, &screen, egui::Rect::from_two_pos(from, to), overlays)
    }

    /// Everything a click could pick that the screen box `area` reaches:
    /// parts partly inside it (by their drawn box), and what has no body of
    /// its own whose marker is inside it ([`Self::markers`]). As with a
    /// click, a road's piece or a scattered tree stands for what made it and
    /// a character's part for the character, and what's locked or in a
    /// hidden layer is left out.
    pub(super) fn boxed(
        &self,
        world: &World,
        screen: &Screen,
        area: egui::Rect,
        overlays: OverlayToggles,
    ) -> Vec<InstanceId> {
        let corners = [
            area.left_top(),
            area.right_top(),
            area.right_bottom(),
            area.left_bottom(),
        ]
        .map(|corner| screen.ray(corner));
        let parts =
            axcenity_scene::parts_in_screen_box(world, corners, |id| self.unpickable(world, id));
        let markers = self
            .markers(world, overlays)
            .into_iter()
            .filter(|&(_, at)| screen.point(at).is_some_and(|at| area.contains(at)))
            .map(|(id, _)| id)
            .filter(|&id| !self.unpickable(world, id));
        let mut picked: Vec<InstanceId> = Vec::new();
        for id in parts.into_iter().chain(markers) {
            let id = axcenity_core::spline::generator_of(world, id).unwrap_or(id);
            let id = input::character_model_of(world, id).unwrap_or(id);
            if !picked.contains(&id) {
                picked.push(id);
            }
        }
        // A road or a spline's mesh stands for the Spline it's laid along,
        // as a click on the road selects the road, not its Spline.
        let stands_in = |spline: InstanceId| {
            picked
                .iter()
                .any(|&other| other != spline && world.is_descendant_of(other, spline))
        };
        let lone_splines: Vec<bool> = picked
            .iter()
            .map(|&id| {
                world.get(id).map(Instance::class) != Some(ClassName::Spline) || !stands_in(id)
            })
            .collect();
        let mut keep = lone_splines.into_iter();
        picked.retain(|_| keep.next().unwrap_or(true));
        picked
    }

    /// Where each thing in the Workspace without a body of its own stands,
    /// for a box to pick it by: the icons of free lights, emitters, Cameras
    /// (but the one looked through) and pins; joints, gears and movers (see
    /// [`crate::constraints::marker_point`]); and while their overlay shows
    /// them, Attachments and spatial Sounds.
    fn markers(&self, world: &World, overlays: OverlayToggles) -> Vec<(InstanceId, Vec3)> {
        let mut markers: Vec<(InstanceId, Vec3)> = axcenity_scene::light_markers(world)
            .into_iter()
            .filter(|marker| marker.part.is_none() && Some(marker.id) != self.looking_through())
            .map(|marker| (marker.id, marker.position))
            .collect();
        for id in world.descendants_iter(world.workspace()) {
            if axcenity_core::csg::out_of_world(world, id) {
                continue;
            }
            let Some(class) = world.get(id).map(Instance::class) else {
                continue;
            };
            let at = match class {
                ClassName::Attachment => overlays
                    .constraints
                    .then(|| crate::constraints::world_pose(world, id).map(|(at, _)| at))
                    .flatten(),
                ClassName::Sound => (overlays.emitters && is_spatial(world, id)).then(|| {
                    let at = axcenity_audio::source_position(world, id);
                    Vec3::new(at.x, at.y, at.z)
                }),
                // Each is drawn as its curve: anywhere along it counts.
                ClassName::Spline => {
                    if let Some(curve) = axcenity_core::spline::SplineCurve::of(world, id) {
                        markers.extend(
                            curve
                                .polyline(SPLINE_SPACING)
                                .into_iter()
                                .map(|at| (id, Vec3::new(at.x, at.y, at.z))),
                        );
                    }
                    None
                }
                _ => {
                    crate::constraints::marker_point(world, id).or_else(|| free_position(world, id))
                }
            };
            if let Some(at) = at {
                markers.push((id, at));
            }
        }
        markers
    }
}

/// How far apart a Spline's curve is sampled for a box to reach it, in
/// units.
const SPLINE_SPACING: f32 = 2.0;

/// Where something standing free in the Workspace with nothing drawn of
/// its own is, by its own `Position`: a Checkpoint, a ProjectedDecal's
/// box, a Floor Plan with no walls yet. Not what's on a part (its Position
/// is an offset), what holds parts (those are picked), screen UI, or a
/// SplinePoint (its Spline's curve is picked).
fn free_position(world: &World, id: InstanceId) -> Option<Vec3> {
    let instance = world.get(id)?;
    let class = instance.class();
    // Lights, emitters, Cameras and pins have their icons.
    let iconed = matches!(
        class,
        ClassName::PointLight
            | ClassName::SpotLight
            | ClassName::RectLight
            | ClassName::ParticleEmitter
            | ClassName::Camera
            | ClassName::Annotation
    );
    // The ground is never picked, as by a click.
    let ground = class == ClassName::Terrain;
    if iconed
        || ground
        || class.is_base_part()
        || class.is_screen_element()
        || class == ClassName::SplinePoint
        || world.descendants_iter(id).any(|inside| {
            world
                .get(inside)
                .is_some_and(|inside| inside.class().is_base_part())
        })
        || instance
            .parent()
            .and_then(|parent| world.get(parent))
            .is_some_and(|parent| parent.class().is_base_part())
    {
        return None;
    }
    let at = instance.property("Position")?.as_vector3()?;
    Some(Vec3::new(at.x, at.y, at.z))
}

/// True when the Sound `id` plays from where it is (its icon shows with
/// View > Overlays > Emitters).
fn is_spatial(world: &World, id: InstanceId) -> bool {
    world
        .get(id)
        .and_then(|sound| sound.property("Spatial"))
        .and_then(Value::as_bool)
        == Some(true)
}

/// Draws the selection box: a light fill and an outline in the selection
/// color.
pub(super) fn paint(painter: &egui::Painter, area: egui::Rect) {
    painter.rect_filled(area, 0.0, SELECTION_COLOR.gamma_multiply(0.12));
    painter.rect_stroke(
        area,
        0.0,
        egui::Stroke::new(1.0, SELECTION_COLOR),
        egui::StrokeKind::Inside,
    );
}
