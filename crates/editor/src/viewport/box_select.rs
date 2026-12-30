//! Box selection in the Scene View, as Unreal's marquee. Ctrl+Alt+left-drag
//! (Cmd+Option on macOS) draws a box anywhere; with the Select tool, so
//! does a plain drag that starts on empty space (sky, ground or something
//! locked), or any drag while the Scene View bar's Box Select is on.
//! What the box will pick lights up while it's dragged, and letting go
//! selects everything it reaches: parts (a road's or a floor plan's piece
//! standing for the road or plan, as with a click), the icons of free
//! lights, emitters, Cameras and pins, and joints, gears and movers by the
//! middle of what they join. With View > Overlays on, Attachments
//! (Constraints) and spatial Sounds (Emitters) are picked by their markers
//! too. The box replaces the selection; with Shift it adds to it, and on a
//! plain drag Ctrl takes away from it (the shared rules: Shift or Ctrl with
//! a click adds or takes away). The filter (`box_filter.rs`) chooses which
//! kinds it picks up, and whether it needs them wholly inside.

use super::box_filter::{BoxKind, kind_of};
use super::*;

/// Points the mouse must move before a box selects anything, so a
/// Ctrl+Alt click on its own leaves the selection alone.
const MIN_BOX_POINTS: f32 = 4.0;

/// A selection box being dragged: where the left button went down, and
/// whether it's a plain drag (no Ctrl+Alt), on which Ctrl takes away.
#[derive(Clone, Copy, Debug)]
pub(super) struct BoxDrag {
    from: egui::Pos2,
    plain: bool,
}

/// What letting go of a box does to the selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoxMode {
    /// Selects what it picked instead.
    #[default]
    Replace,
    /// Adds what it picked (Shift).
    Add,
    /// Takes what it picked out of the selection (Ctrl on a plain drag).
    Remove,
}

impl BoxMode {
    /// The mode `modifiers` give a box: Shift adds, and Ctrl takes away
    /// unless it's held to start the box (Ctrl+Alt).
    pub fn of(modifiers: egui::Modifiers, plain: bool) -> Self {
        if modifiers.shift {
            BoxMode::Add
        } else if plain && modifiers.command {
            BoxMode::Remove
        } else {
            BoxMode::Replace
        }
    }
}

/// What a box selection picked when it was let go, for the app to select.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoxSelected {
    /// What it picked, each once.
    pub ids: Vec<InstanceId>,
    /// The plants on terrains it reached, while the filter keeps Plants
    /// (`axcenity_scene::plants_in_screen_box`; worked out only as it's
    /// let go, as a forest can hold hundreds of thousands).
    pub plants: Vec<axcenity_scene::PlantRef>,
    /// The ground it reached on each terrain, while `Viewport::box_grass`
    /// asks for it (the Terrain Studio's Remove an area with Grass on).
    pub grass: Vec<(InstanceId, Vec<u32>)>,
    /// The single trees, bushes and rocks of tree lines and scatters it
    /// reached (SplineScatters' pieces), while the filter keeps Plants:
    /// the line itself isn't picked.
    pub pieces: Vec<InstanceId>,
    pub mode: BoxMode,
}

/// The area seen from above, in square units, from which a flat part
/// (one at most a quarter as tall as it's narrow) counts as ground.
const GROUND_AREA: f32 = 256.0;

/// Whether `id` is ground or a line on it that a box picks only when it
/// holds all of it, never because it crosses it (the layout thread's walk,
/// 2026-12-29: a box round a few trees took the base plate, the road and
/// the whole tree line, and Delete removed all three): a road or a
/// spline's mesh, a spline something is made along, and a big flat part
/// such as a base plate.
/// Of the `plants` a box reached, those of a kind at least half as tall
/// as the tallest kind there, each measured at its own size 1 so a young
/// tree still counts as a tree: a box round trees takes the trees, not
/// the moss, ferns and leaf litter under them, which in a forest are
/// everywhere (the forest walk, 2026-12-29: a box round four trees in a
/// Deciduous Forest took 68 plants); a box round bushes takes the bushes
/// and plants near their height, and one over the floor alone takes the
/// floor's plants.
pub(super) fn tallest_kind(
    world: &World,
    assets: &Assets,
    plants: Vec<axcenity_scene::PlantRef>,
) -> Vec<axcenity_scene::PlantRef> {
    let tall = |plant: &axcenity_scene::PlantRef| {
        axcenity_scene::plant_box(world, assets, plant).map_or(0.0, |b| {
            b.y_axis.truncate().length() / plant.instance.scale.max(0.01)
        })
    };
    let heights: Vec<f32> = plants.iter().map(tall).collect();
    let tallest = heights.iter().copied().fold(0.0, f32::max);
    plants
        .into_iter()
        .zip(heights)
        .filter(|(_, height)| *height >= tallest * 0.5)
        .map(|(plant, _)| plant)
        .collect()
}

/// Whether the part `id` is wholly under a terrain's ground where it
/// stands: the top of its box below the ground there.
fn buried(world: &World, id: InstanceId) -> bool {
    let Some(instance) = world.get(id) else {
        return false;
    };
    if instance.class() == ClassName::Terrain {
        return false;
    }
    let Some(edges) = axcenity_scene::part_box_edges(world, id) else {
        return false;
    };
    let corners = edges.iter().flat_map(|(a, b)| [*a, *b]);
    let top = corners.clone().map(|c| c.y).fold(f32::MIN, f32::max);
    let (count, sum) = corners.fold((0.0, Vec3::ZERO), |(n, s), c| (n + 1.0, s + c));
    let middle = sum / count;
    let from = Vec3::new(middle.x, top + 1000.0, middle.z);
    axcenity_scene::terrain_hit(world, from, Vec3::NEG_Y, &[])
        .is_some_and(|(_, distance, _)| from.y - distance > top)
}

pub(super) fn ground_like(world: &World, id: InstanceId) -> bool {
    let Some(instance) = world.get(id) else {
        return false;
    };
    match instance.class() {
        ClassName::Terrain | ClassName::TerrainPath | ClassName::SplineMesh => true,
        ClassName::Spline => instance.children().iter().any(|&child| {
            world.get(child).is_some_and(|child| {
                matches!(
                    child.class(),
                    ClassName::SplineMesh | ClassName::SplineScatter | ClassName::TerrainPath
                )
            })
        }),
        class if class.is_base_part() => instance
            .property("Size")
            .and_then(Value::as_vector3)
            .is_some_and(|size| {
                let narrow = size.x.min(size.z);
                size.x * size.z >= GROUND_AREA && size.y <= narrow / 4.0
            }),
        _ => false,
    }
}

/// True when `modifiers` start a box selection: Ctrl (Cmd) and Alt
/// (Option) together, with or without Shift.
pub(super) fn starts_box(modifiers: egui::Modifiers) -> bool {
    modifiers.command && modifiers.alt
}

/// What lights up while a box is dragged: each thing it would pick, with
/// the marker point it was picked by when it has no body.
#[derive(Clone, Debug, Default)]
pub(super) struct BoxPreview {
    pub picked: Vec<(InstanceId, Option<Vec3>)>,
    pub mode: BoxMode,
}

impl Viewport {
    /// Starts, draws or ends a selection box. `plain` says whether a plain
    /// drag may start one (the Select tool, and no other tool or edit has
    /// the left button), and `empty` that the drag starting this frame
    /// began on empty space. Returns whether the box has
    /// the left button this frame (so nothing else takes the press), and
    /// what it picked on the frame it's let go.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn box_select_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        assets: &Assets,
        overlays: OverlayToggles,
        plain: bool,
        empty: bool,
    ) -> (bool, Option<BoxSelected>) {
        let (pressed, down, other, pointer, origin, modifiers, escape, focused) =
            ui.input(|input| {
                let pointer = &input.pointer;
                (
                    pointer.primary_pressed(),
                    pointer.primary_down(),
                    // The right or middle button, to look or pan.
                    pointer.secondary_down()
                        || pointer.middle_down()
                        || pointer.button_pressed(egui::PointerButton::Secondary)
                        || pointer.button_pressed(egui::PointerButton::Middle),
                    pointer.latest_pos(),
                    pointer.press_origin(),
                    input.modifiers,
                    input.key_pressed(egui::Key::Escape),
                    input.focused,
                )
            });
        // Paul (2026-12-29): the first right-drag after a project loaded drew
        // a box. egui still thought the left button was down (its let-go was
        // lost while another window had the focus), and to egui a drag that
        // starts while it's down is the left button's. So a box follows only
        // a left press the view saw, as grabbing does (`track_left_press`).
        if pressed && !other {
            self.box_left_press = true;
        }
        if !down || !focused || other {
            self.box_left_press = false;
        }
        if self.box_drag.is_none()
            && pressed
            && !other
            && starts_box(modifiers)
            && response.contains_pointer()
            && let Some(from) = origin.or(pointer)
        {
            self.box_drag = Some(BoxDrag { from, plain: false });
        }
        // A plain drag starts a box once it's a drag, not a click, from
        // where the button went down: on empty space, or anywhere with
        // Box Select on. Alt alone turns the camera.
        if self.box_drag.is_none()
            && plain
            && !modifiers.alt
            && !self.box_press_taken
            && self.box_left_press
            && response.drag_started_by(egui::PointerButton::Primary)
            && let Some(from) = origin
            && (self.box_mode || empty)
        {
            self.box_drag = Some(BoxDrag { from, plain: true });
        }
        let Some(drag) = self.box_drag else {
            self.box_preview = None;
            return (false, None);
        };
        // Escape lets go without selecting anything, and so does the right
        // or middle button going down or the window losing the focus (where
        // the left button's let-go could be lost).
        if escape || other || !focused {
            self.box_drag = None;
            self.box_preview = None;
            return (true, None);
        }
        let Some(to) = pointer else {
            return (true, None);
        };
        let area = egui::Rect::from_two_pos(drag.from, to);
        let big_enough = area.width() >= MIN_BOX_POINTS || area.height() >= MIN_BOX_POINTS;
        let mode = BoxMode::of(modifiers, drag.plain);
        if down {
            // What it would pick lights up as it's dragged.
            self.box_preview = big_enough.then(|| {
                let (mut picked, pieces) = self.boxed_all(world, screen, area, overlays);
                picked.extend(pieces.into_iter().map(|piece| (piece, None)));
                BoxPreview { picked, mode }
            });
            ui.ctx().request_repaint();
            return (true, None);
        }
        self.box_drag = None;
        self.box_preview = None;
        if !big_enough {
            return (true, None);
        }
        let (picked, pieces) = self.boxed_all(world, screen, area, overlays);
        let ids = picked.into_iter().map(|(id, _)| id).collect();
        let plants = self.boxed_plants(world, assets, screen, area);
        let grass = if self.box_grass {
            let corners = [
                area.left_top(),
                area.right_top(),
                area.right_bottom(),
                area.left_bottom(),
            ]
            .map(|corner| screen.ray(corner));
            axcenity_scene::ground_in_screen_box(world, corners, |id| self.unpickable(world, id))
        } else {
            Vec::new()
        };
        (
            true,
            Some(BoxSelected {
                ids,
                plants,
                grass,
                pieces,
                mode,
            }),
        )
    }

    /// The box being dragged, on screen, to draw.
    pub(super) fn box_being_dragged(&self, ui: &egui::Ui) -> Option<egui::Rect> {
        let drag = self.box_drag?;
        let to = ui.input(|input| input.pointer.latest_pos())?;
        Some(egui::Rect::from_two_pos(drag.from, to))
    }

    /// Whether a selection box is being drawn (or lit up).
    #[cfg(test)]
    pub fn boxing(&self) -> bool {
        self.box_drag.is_some() || self.box_preview.is_some()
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

    /// [`Self::box_pick`], and the single pieces of tree lines it picks.
    #[cfg(test)]
    pub fn box_pick_pieces(
        &self,
        world: &World,
        rect: egui::Rect,
        from: egui::Pos2,
        to: egui::Pos2,
    ) -> (Vec<InstanceId>, Vec<InstanceId>) {
        let screen = self.editing_screen(rect);
        let (picked, pieces) = self.boxed_all(
            world,
            &screen,
            egui::Rect::from_two_pos(from, to),
            OverlayToggles::default(),
        );
        (picked.into_iter().map(|(id, _)| id).collect(), pieces)
    }

    /// What the screen box `area` picks ([`Self::boxed_all`]), each once.
    #[cfg(test)]
    fn boxed(
        &self,
        world: &World,
        screen: &Screen,
        area: egui::Rect,
        overlays: OverlayToggles,
    ) -> Vec<InstanceId> {
        self.boxed_all(world, screen, area, overlays)
            .0
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }

    /// Everything a click could pick that the screen box `area` reaches,
    /// of the kinds the filter keeps, each with the marker's point it was
    /// picked by, if any; and the single trees, bushes and rocks of tree
    /// lines and scatters it reached, which stand for themselves rather
    /// than for their line. Picked are parts partly inside the box (by
    /// their drawn box), and what has no body of its own whose marker is
    /// inside it ([`Self::markers`]). As with a click, a road's piece
    /// stands for what made it and a character's part for the character,
    /// and what's locked or in a hidden layer is left out. With the
    /// filter's Wholly inside, a thing counts only when all of it is in
    /// the box: each of its parts, and all of a spline's curve. Ground and
    /// roads ([`ground_like`]) count only so whatever the filter.
    pub(super) fn boxed_all(
        &self,
        world: &World,
        screen: &Screen,
        area: egui::Rect,
        overlays: OverlayToggles,
    ) -> (Vec<(InstanceId, Option<Vec3>)>, Vec<InstanceId>) {
        let filter = &self.box_filter;
        let corners = [
            area.left_top(),
            area.right_top(),
            area.right_bottom(),
            area.left_bottom(),
        ]
        .map(|corner| screen.ray(corner));
        let skip = |id| self.unpickable(world, id);
        let touched = axcenity_scene::parts_in_screen_box(world, corners, skip);
        // Wholly inside is also what ground and roads need (`ground_like`).
        let inside: std::collections::HashSet<InstanceId> =
            axcenity_scene::parts_wholly_in_screen_box(world, corners, skip)
                .into_iter()
                .collect();
        let mut pieces = Vec::new();
        let stands_for = |id| {
            let id = axcenity_core::spline::generator_of(world, id).unwrap_or(id);
            input::character_model_of(world, id).unwrap_or(id)
        };
        let mut picked: Vec<(InstanceId, Option<Vec3>)> = Vec::new();
        let mut add = |id: InstanceId, at: Option<Vec3>| {
            if filter.allows(kind_of(world, id)) && !picked.iter().any(|(other, _)| *other == id) {
                picked.push((id, at));
            }
        };
        let markers = self.markers(world, overlays);
        let in_area = |at: Vec3| screen.point(at).is_some_and(|at| area.contains(at));
        // Whether all of `spline`'s curve is in the box.
        let curve_inside = |spline: InstanceId| {
            markers
                .iter()
                .all(|&(other, there)| other != spline || in_area(there))
        };
        for part in touched {
            // Something buried in a terrain's ground (a SpawnPoint sunk
            // into it) can't be seen, so a box over the ground leaves it
            // (the forest walk, 2026-12-29: a box round four trees took
            // the SpawnPoint and Delete removed it).
            if buried(world, part) {
                continue;
            }
            // One tree of a line stands for itself.
            if super::scatter_of(world, part).is_some() {
                if filter.allows(BoxKind::Plants)
                    && (!filter.whole || inside.contains(&part))
                    && !pieces.contains(&part)
                {
                    pieces.push(part);
                }
                continue;
            }
            let id = stands_for(part);
            // Wholly inside: every part of what it stands for is.
            // A road is held when all of its line is (its kit's pieces
            // can reach far past it, bridges and all, even unbuilt).
            let road = matches!(
                world.get(id).map(Instance::class),
                Some(ClassName::TerrainPath | ClassName::SplineMesh)
            );
            let held = if road {
                world
                    .get(id)
                    .and_then(Instance::parent)
                    .is_some_and(curve_inside)
            } else {
                self.all_parts_of(world, id).all(|p| inside.contains(&p))
            };
            if (filter.whole || ground_like(world, id)) && !held {
                continue;
            }
            add(id, None);
        }
        for &(id, at) in &markers {
            if self.unpickable(world, id) || !in_area(at) {
                continue;
            }
            // Wholly inside: all of a spline's curve is. A spline a road
            // or a tree line is made along counts only so.
            if (filter.whole || ground_like(world, id)) && !curve_inside(id) {
                continue;
            }
            add(stands_for(id), Some(at));
        }
        // A road or a spline's mesh stands for the Spline it's laid along,
        // as a click on the road selects the road, not its Spline.
        let ids: Vec<InstanceId> = picked.iter().map(|(id, _)| *id).collect();
        picked.retain(|&(id, _)| {
            world.get(id).map(Instance::class) != Some(ClassName::Spline)
                || !ids
                    .iter()
                    .any(|&other| other != id && world.is_descendant_of(other, id))
        });
        (picked, pieces)
    }

    /// The plants on terrains the screen box `area` reaches (or holds
    /// wholly, with the filter's Wholly inside), while the filter keeps
    /// Plants.
    pub(super) fn boxed_plants(
        &self,
        world: &World,
        assets: &Assets,
        screen: &Screen,
        area: egui::Rect,
    ) -> Vec<axcenity_scene::PlantRef> {
        if !self.box_filter.allows(BoxKind::Plants) {
            return Vec::new();
        }
        let corners = [
            area.left_top(),
            area.right_top(),
            area.right_bottom(),
            area.left_bottom(),
        ]
        .map(|corner| screen.ray(corner));
        let plants = axcenity_scene::plants_in_screen_box(
            world,
            assets,
            corners,
            self.box_filter.whole,
            |id| self.unpickable(world, id),
        );
        // Remove an area clears all of it; a selection box takes the
        // tallest kind it reaches.
        if self.box_grass {
            plants
        } else {
            tallest_kind(world, assets, plants)
        }
    }

    /// The parts a box must hold for `id` to be wholly inside: itself if
    /// it's a part, else every part in it that a box could pick.
    fn all_parts_of<'w>(
        &'w self,
        world: &'w World,
        id: InstanceId,
    ) -> impl Iterator<Item = InstanceId> + 'w {
        std::iter::once(id)
            .chain(world.descendants_iter(id))
            .filter(move |&part| {
                world
                    .get(part)
                    .is_some_and(|part| part.class().is_base_part())
                    && !axcenity_core::csg::out_of_world(world, part)
                    && !self.unpickable(world, part)
            })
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

/// The colour of what a box would take out of the selection.
const REMOVE_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 96, 96);

/// Lights up what the box being dragged would pick: outlined as the
/// selection is, but softer, or in red for what Ctrl would take out of
/// the selection (only what's selected now). What has no body gets a ring
/// at the point it was picked by.
pub(super) fn paint_preview(
    ui: &egui::Ui,
    rect: egui::Rect,
    screen: &Screen,
    occluders: &axcenity_scene::Occluders,
    eye: Vec3,
    preview: &BoxPreview,
    selection: &[InstanceId],
) {
    let color = match preview.mode {
        BoxMode::Remove => REMOVE_COLOR,
        BoxMode::Replace | BoxMode::Add => SELECTION_COLOR.gamma_multiply(0.7),
    };
    let painter = ui.painter_at(rect);
    for &(id, at) in &preview.picked {
        if preview.mode == BoxMode::Remove && !selection.contains(&id) {
            continue;
        }
        match at {
            Some(at) => {
                if let Some(at) = screen.point(at) {
                    painter.circle_stroke(at, 8.0, egui::Stroke::new(SELECTION_WIDTH, color));
                }
            }
            None => {
                paint_box(ui, rect, screen, occluders, id, eye, color);
            }
        }
    }
}
