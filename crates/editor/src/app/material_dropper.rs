//! The Material tool's dropper: pick a material in its panel (the shared
//! picker, `material_picker.rs`), then click surfaces in the Scene view to
//! give them it. How much a click covers is its reach (`material_reach.rs`):
//! **Whole object** gives the clicked part (or every selected part, when
//! it's one of them) the material; on a floor plan the plan keeps it, as a
//! drop from the Assets panel does (a room's floor, the plan's walls, a
//! stair or roof of its own). **This face**, **This wall** and **This
//! room** cover sides, as layers of Surface Paint, so they stay put when
//! the part moves or a floor plan makes its walls again. **Joined parts**
//! and **Everywhere** spread through parts in the same material. The Scene
//! view lights up what a click will cover before it's made. Alt+click (or
//! Pick up, then a click) takes the material under the mouse into the
//! dropper. Each click is one undo step.

use axcenity_core::surface_paint::Face;
use axcenity_core::{ClassName, Color3, InstanceId, Value, World, spline};
use axcenity_locale::{tr, tr_args};
use axcenity_procedural::paint_frame::{self, PaintFrame};
use axcenity_render::glam::Vec3;
use axcenity_scene::pick_surface;
use eframe::egui;

use super::EditorApp;
use super::material_files::{plan_material, take_material};
use super::material_picker::PickedMaterial;
pub(crate) use super::material_reach::Reach;
use super::material_reach::{Cover, ReachCache, Reached, reached};
use super::texture_set::property_changes;
use crate::history;
use crate::surface_brush::{self, Look};
use crate::theme;

/// The dropper's settings and what it's over, kept while the editor runs.
#[derive(Default)]
pub(crate) struct Dropper {
    /// What a click gives.
    pub loaded: Option<PickedMaterial>,
    pub reach: Reach,
    /// The next click picks up the material under the mouse.
    pub picking_up: bool,
    /// The surface under the mouse this frame.
    pub hover: Option<DropSpot>,
    /// Alt is held this frame: a click picks up (in the Scene view), so the
    /// click handler mustn't drop as well.
    pub alt: bool,
    /// What the slower reaches found, while the world doesn't change.
    pub cache: ReachCache,
}

/// A surface under the mouse: the part as it's drawn (a piece a floor plan
/// made, for one), the point and the way it faces there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DropSpot {
    pub part: InstanceId,
    pub point: Vec3,
    pub normal: Vec3,
}

/// What `world` can paint one side of for the part `part` (as drawn): a
/// floor plan wall for a piece it made, else a part that isn't a model.
/// A model's surfaces aren't only on its box, so it has no sides to cover.
pub(crate) fn face_owner(world: &World, part: InstanceId) -> Option<InstanceId> {
    if let Some(item) = spline::generator_of(world, part) {
        return (world.get(item)?.class() == ClassName::PlanWall).then_some(item);
    }
    let instance = world.get(part)?;
    (paint_frame::paints(instance.class()) && !instance.class().has_model()).then_some(part)
}

/// The paint layer look of `pick`.
pub(crate) fn look_of(pick: &PickedMaterial, color: Option<&Value>) -> Look {
    let mut look = match pick {
        PickedMaterial::BuiltIn(material) => Look::built_in(*material),
        PickedMaterial::File(path) => {
            let mut look = Look::built_in(axcenity_core::Material::Plastic);
            for (name, value) in &mut look.properties {
                if *name == "MaterialVariant" {
                    *value = Value::String(path.clone());
                }
            }
            look.name = pick.name();
            look
        }
    };
    // A material never changes a part's colour, on one face as on all.
    if let Some(color) = color {
        for (name, value) in &mut look.properties {
            if *name == "Color" {
                *value = color.clone();
            }
        }
    }
    look
}

/// The Material tool panel's Area (`edits.rs`).
pub(in crate::app) const TOOL_PANEL: &str = "building tool panel";

/// What covering a face came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fill {
    Covered,
    /// It was that material already.
    AlreadyThere,
    /// The part has as many paint layers as it can.
    NoRoom,
}

/// Covers `face` of `owner` with `pick`, as a layer of its Surface Paint
/// (made if it has none), in the owner's own colour. On a floor plan wall
/// it covers only the side of the room `point` is in, in that room's wall
/// colour, so one room's wall changes and the next room's doesn't.
#[cfg(test)]
pub(crate) fn fill_face(
    world: &mut World,
    owner: InstanceId,
    face: Face,
    point: Vec3,
    pick: &PickedMaterial,
) -> Fill {
    let Some(frame) = paint_frame::frame_of(world, owner) else {
        return Fill::AlreadyThere;
    };
    let (side, _) = super::material_reach::face_rect(
        world,
        &mut ReachCache::default(),
        &frame,
        owner,
        face,
        point,
    );
    cover(world, &side, pick)
}

/// Covers the `min`..`max` stretch of `face` of `owner` with `pick`, as a
/// layer of its Surface Paint in `color`.
fn fill_side(
    world: &mut World,
    owner: InstanceId,
    face: Face,
    (min, max): ([f32; 2], [f32; 2]),
    color: Option<&Value>,
    pick: &PickedMaterial,
) -> Fill {
    let Some((paint, layer)) = surface_brush::layer_for(world, owner, &look_of(pick, color)) else {
        return Fill::NoRoom;
    };
    let mut mask = paint_frame::mask_of(world, paint);
    if !mask.fill(face, min, max, layer, 1.0, false) {
        return Fill::AlreadyThere;
    }
    let _ = world.set_property(paint, "Data", Value::String(mask.encode()));
    Fill::Covered
}

/// Gives the PaintLayer `layer` the look of `pick`, in its own colour.
fn give_layer(world: &mut World, layer: InstanceId, pick: &PickedMaterial) -> Fill {
    let Some(instance) = world.get(layer) else {
        return Fill::AlreadyThere;
    };
    if of_properties(instance, "Material", "MaterialVariant").as_ref() == Some(pick) {
        return Fill::AlreadyThere;
    }
    let look = look_of(pick, instance.property("Color"));
    let _ = world.set_name(layer, look.name.clone());
    for (name, value) in look.properties {
        let _ = world.set_property(layer, name, value);
    }
    Fill::Covered
}

/// Covers what `cover` names with `pick`. A whole thing that can't take a
/// material is `AlreadyThere`.
pub(crate) fn cover(world: &mut World, cover: &Cover, pick: &PickedMaterial) -> Fill {
    match cover {
        Cover::Whole(id) => match give_whole(world, *id, pick) {
            Some(_) => Fill::Covered,
            None => Fill::AlreadyThere,
        },
        Cover::Side {
            owner,
            face,
            min,
            max,
            color,
        } => fill_side(world, *owner, *face, (*min, *max), color.as_ref(), pick),
        Cover::Layer(layer) => give_layer(world, *layer, pick),
    }
}

/// The four corners of the `min`..`max` part of `face`, round it in order.
fn rect_corners(frame: &PaintFrame, face: Face, min: [f32; 2], max: [f32; 2]) -> Vec<Vec3> {
    let axis = face.axis();
    let level = frame.half[axis] * face.direction()[axis].signum();
    let at = |u: f32, v: f32| {
        let mut p = Vec3::ZERO;
        let (a, b) = match axis {
            0 => (2, 1),
            1 => (0, 2),
            _ => (0, 1),
        };
        p[axis] = level;
        p[a] = u;
        p[b] = v;
        frame.to_world(p)
    };
    vec![
        at(min[0], min[1]),
        at(max[0], min[1]),
        at(max[0], max[1]),
        at(min[0], max[1]),
    ]
}

/// The material property that goes with the material file property `key`
/// of a floor plan item (`FloorMaterialVariant` → `FloorMaterial`).
pub(crate) fn material_key(variant_key: &'static str) -> &'static str {
    match variant_key {
        "FloorMaterialVariant" => "FloorMaterial",
        "WallMaterialVariant" => "WallMaterial",
        _ => "Material",
    }
}

/// Gives `id` (a part, or what a floor plan keeps it in) `pick` over its
/// whole surface. A material file draws a Part white, since the file
/// carries its colour; a built-in material keeps the part's colour. False,
/// with nothing changed, for something that can't take a material (or a
/// piece a floor plan would only make again as it was).
pub(crate) fn give_whole(
    world: &mut World,
    id: InstanceId,
    pick: &PickedMaterial,
) -> Option<InstanceId> {
    let (target, variant_key, color_key) = match plan_material(world, id) {
        Some(plan) => plan,
        None if spline::is_generated(world, id) => return None,
        None => (id, "MaterialVariant", "Color"),
    };
    let has =
        |world: &World, key: &str| world.get(target).is_some_and(|i| i.property(key).is_some());
    match pick {
        PickedMaterial::File(path) if variant_key == "MaterialVariant" && target == id => {
            take_material(world, id, path).then_some(id)
        }
        PickedMaterial::File(path) => {
            let _ = world.set_property(target, variant_key, Value::String(path.clone()));
            let _ =
                world.set_property(target, color_key, Value::Color3(Color3::new(1.0, 1.0, 1.0)));
            Some(target)
        }
        PickedMaterial::BuiltIn(material) => {
            let key = material_key(variant_key);
            if !has(world, key) {
                return None;
            }
            let _ = world.set_property(target, key, Value::Material(*material));
            if has(world, variant_key) {
                let _ = world.set_property(target, variant_key, Value::String(String::new()));
            }
            Some(target)
        }
    }
}

/// The material on `spot` as it's drawn: the paint layer that covers most
/// of the point if any does, else the part's (a floor plan piece's from
/// what keeps it) material file or built-in material.
pub(crate) fn material_at(world: &World, spot: &DropSpot) -> Option<PickedMaterial> {
    let owner = paint_frame::paint_owner(world, spot.part);
    if let Some(owner) = owner
        && let (Some(paint), Some(frame)) = (
            paint_frame::surface_paint_in(world, owner),
            paint_frame::frame_of(world, owner),
        )
    {
        let mask = paint_frame::mask_of(world, paint);
        let shares = mask.shares_at(
            frame.to_local(spot.point).to_array(),
            frame.direction_to_local(spot.normal).to_array(),
        );
        let (best, share) = shares
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(index, share)| (index, *share))
            .unwrap_or((0, 1.0));
        if best > 0 && share > 0.5 {
            let layer = world
                .get(paint)?
                .children()
                .iter()
                .copied()
                .filter(|&child| {
                    world
                        .get(child)
                        .is_some_and(|c| c.class() == ClassName::PaintLayer)
                })
                .nth(best - 1);
            if let Some(layer) = layer.and_then(|layer| world.get(layer)) {
                return of_properties(layer, "Material", "MaterialVariant");
            }
        }
    }
    let (item, variant_key, _) =
        plan_material(world, spot.part).unwrap_or((spot.part, "MaterialVariant", "Color"));
    of_properties(world.get(item)?, material_key(variant_key), variant_key)
}

/// The material an Instance's `material` and `variant` properties name.
pub(crate) fn of_properties(
    instance: &axcenity_core::Instance,
    material: &str,
    variant: &str,
) -> Option<PickedMaterial> {
    if let Some(path) = instance
        .property(variant)
        .and_then(Value::as_str)
        .filter(|path| !path.is_empty())
    {
        return Some(PickedMaterial::File(path.to_owned()));
    }
    instance
        .property(material)
        .and_then(Value::as_material)
        .map(PickedMaterial::BuiltIn)
}

/// The name of the Instance `id`, or nothing.
fn name_of(world: &World, id: InstanceId) -> String {
    world
        .get(id)
        .map(|i| i.name().to_owned())
        .unwrap_or_default()
}

/// What a click giving `name` to the whole of `id` does.
fn whole_words(world: &World, name: &str, id: InstanceId) -> String {
    match plan_material(world, id) {
        Some((item, "WallMaterialVariant", _)) => tr_args(
            "{name} on every wall of {plan}",
            &[("name", &name), ("plan", &name_of(world, item))],
        ),
        Some((item, "FloorMaterialVariant", _)) => tr_args(
            "{name} on the floor of {room}",
            &[("name", &name), ("room", &name_of(world, item))],
        ),
        Some((item, ..)) => tr_args(
            "{name} on {what}",
            &[("name", &name), ("what", &name_of(world, item))],
        ),
        None if spline::is_generated(world, id) => {
            tr("This piece takes its look from what made it").to_owned()
        }
        None => tr_args(
            "{name} on all of {what}",
            &[("name", &name), ("what", &name_of(world, id))],
        ),
    }
}

/// What a click would do, said by the mouse: pick up what's under it, or
/// give `loaded` to what `found` covers with `reach`.
fn words(
    world: &World,
    spot: &DropSpot,
    picking_up: bool,
    loaded: Option<&PickedMaterial>,
    reach: Reach,
    found: &Reached,
) -> String {
    if picking_up {
        return match material_at(world, spot) {
            Some(pick) => tr_args("Click to pick up {name}", &[("name", &pick.name())]),
            None => tr("Nothing to pick up here").to_owned(),
        };
    }
    let Some(pick) = loaded else {
        return tr("Pick a material in the Material panel first").to_owned();
    };
    let name = pick.name();
    let count = found.covers.len();
    let said = match (reach, found.covers.as_slice()) {
        (_, []) => tr("Nothing here takes a material").to_owned(),
        (Reach::Everywhere, _) => tr_args(
            "{name} everywhere {old} is used ({count})",
            &[
                ("name", &name),
                (
                    "old",
                    &found
                        .material
                        .as_ref()
                        .map(PickedMaterial::name)
                        .unwrap_or_default(),
                ),
                ("count", &count),
            ],
        ),
        (_, [Cover::Whole(id)]) => whole_words(world, &name, *id),
        (Reach::Joined, _) => tr_args(
            "{name} on {count} joined parts",
            &[("name", &name), ("count", &count)],
        ),
        (Reach::Wall, _) => tr_args("{name} on both sides of this wall", &[("name", &name)]),
        (Reach::Room, _) if found.room.is_some() => tr_args(
            "{name} on the walls of {room}",
            &[
                ("name", &name),
                (
                    "room",
                    &found
                        .room
                        .map(|room| name_of(world, room))
                        .unwrap_or_default(),
                ),
            ],
        ),
        (_, [Cover::Side { .. }]) | (Reach::OneFace, _) | (Reach::Room, _) => {
            tr_args("{name} on this face", &[("name", &name)])
        }
        (_, _) => tr_args(
            "{name} on {count} selected parts",
            &[("name", &name), ("count", &count)],
        ),
    };
    let mut lines = vec![said];
    lines.extend(found.note.map(str::to_owned));
    if found.capped {
        lines.push(tr_args(
            "That's the most one click covers: {count}.",
            &[("count", &super::material_reach::MOST)],
        ));
    }
    lines.join("\n")
}

/// The frame of the paint owner `owner`: a floor plan wall's from what
/// `cache` has read of its plan.
fn frame_for(world: &World, cache: &mut ReachCache, owner: InstanceId) -> Option<PaintFrame> {
    let instance = world.get(owner)?;
    if instance.class() == ClassName::PlanWall {
        let walls = cache.plan_walls(world, instance.parent()?);
        return walls
            .iter()
            .find(|sides| sides.wall == owner)
            .map(|sides| sides.frame);
    }
    paint_frame::frame_of(world, owner)
}

/// The boxes a whole-thing cover of `id` lights up: the part, or the
/// pieces of a floor plan item drawn in the look it keeps (every wall of
/// a plan, a room's floor, a stair's steps).
fn boxes_of(world: &World, cache: &mut ReachCache, id: InstanceId) -> Vec<PaintFrame> {
    match plan_material(world, id) {
        Some((plan, "WallMaterialVariant", _)) => cache
            .plan_walls(world, plan)
            .iter()
            .map(|sides| sides.frame)
            .collect(),
        Some((item, key, _)) => spline::made_children(world, item)
            .into_iter()
            .filter(|&piece| {
                plan_material(world, piece).is_some_and(|(i, k, _)| i == item && k == key)
            })
            .filter_map(|piece| paint_frame::frame_of(world, piece))
            .collect(),
        None => paint_frame::frame_of(world, id).into_iter().collect(),
    }
}

/// The most boxes and sides the Scene view lights up at once.
const MOST_SHOWN: usize = 400;

/// The corners of `frame`'s box in the world.
fn corners(frame: &PaintFrame) -> Vec<Vec3> {
    let h = frame.half;
    [
        Vec3::new(-h.x, -h.y, -h.z),
        Vec3::new(h.x, -h.y, -h.z),
        Vec3::new(h.x, h.y, -h.z),
        Vec3::new(-h.x, h.y, -h.z),
        Vec3::new(-h.x, -h.y, h.z),
        Vec3::new(h.x, -h.y, h.z),
        Vec3::new(h.x, h.y, h.z),
        Vec3::new(-h.x, h.y, h.z),
    ]
    .iter()
    .map(|&p| frame.to_world(p))
    .collect()
}

/// The box's twelve edges, by corner (as `corners` gives them).
const EDGES: [(usize, usize); 12] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 0),
    (4, 5),
    (5, 6),
    (6, 7),
    (7, 4),
    (0, 4),
    (1, 5),
    (2, 6),
    (3, 7),
];

impl EditorApp {
    /// Whether the dropper is the tool in use.
    fn dropper_on(&self) -> bool {
        self.tool == crate::gizmo::Tool::Material && !self.playing() && !self.edit_pivot
    }

    /// Runs each frame over the Scene view in `rect`: finds the surface
    /// under the mouse, outlines what a click would cover with what it
    /// does by the mouse, and takes Alt+click as Pick up.
    pub(in crate::app) fn material_dropper_viewport(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        layer: egui::LayerId,
    ) {
        self.dropper.hover = None;
        if !self.dropper_on() {
            self.dropper.picking_up = false;
            return;
        }
        let (over, alt, alt_click) = ctx.input(|input| {
            (
                input.pointer.hover_pos(),
                input.modifiers.alt,
                input.pointer.primary_clicked() && input.modifiers.alt,
            )
        });
        self.dropper.alt = alt;
        // Not over a window or the tool's own panel (an Area in the
        // background, like the Scene view).
        let panel = egui::Id::new(TOOL_PANEL);
        let Some(pointer) = over.filter(|pos| {
            rect.contains(*pos)
                && ctx
                    .layer_id_at(*pos)
                    .is_none_or(|layer| layer.order == egui::Order::Background && layer.id != panel)
        }) else {
            return;
        };
        let (camera, view) = self.viewport.editing_view(rect);
        let ray = axcenity_editor_kit::screen::Screen::with_view(camera, view, rect).ray(pointer);
        let hit = pick_surface(&self.world, &self.assets, ray, |_, instance| {
            instance.property("Material").is_some()
                && instance
                    .property("Transparency")
                    .and_then(Value::as_number)
                    .is_none_or(|t| t < 1.0)
        });
        let Some(hit) = hit.filter(|hit| {
            self.world
                .get(hit.part)
                .is_some_and(|i| i.class() != ClassName::Terrain)
        }) else {
            return;
        };
        let spot = DropSpot {
            part: hit.part,
            point: ray.at(hit.distance),
            normal: hit.normal,
        };
        self.dropper.hover = Some(spot);
        if alt_click {
            self.pick_up_material(spot);
        }
        // What a click would cover, lit up.
        let picking_up = self.dropper.picking_up || alt;
        let parts = self.tool_parts();
        let found = if picking_up || self.dropper.loaded.is_none() {
            Reached::default()
        } else {
            reached(
                &self.world,
                &mut self.dropper.cache,
                &spot,
                self.dropper.reach,
                &self.selection,
                &parts,
            )
        };
        let screen = axcenity_editor_kit::screen::Screen::with_view(camera, view, rect);
        // On the Scene view's own layer, so the tool panel and any window
        // over the view stay on top of the outlines.
        let painter = ctx.layer_painter(layer).with_clip_rect(rect);
        let palette = theme::palette(ctx);
        let stroke = egui::Stroke::new(2.0, palette.accent);
        let wash = palette.accent.gamma_multiply(0.22);
        let mut boxes = Vec::new();
        let mut sides = Vec::new();
        if found.covers.is_empty() {
            boxes.extend(paint_frame::frame_of(&self.world, spot.part));
        }
        for cover in found.covers.iter() {
            if boxes.len() + sides.len() >= MOST_SHOWN {
                break;
            }
            match cover {
                Cover::Whole(id) => {
                    boxes.extend(boxes_of(&self.world, &mut self.dropper.cache, *id));
                }
                Cover::Side {
                    owner,
                    face,
                    min,
                    max,
                    ..
                } => {
                    if let Some(frame) = frame_for(&self.world, &mut self.dropper.cache, *owner) {
                        sides.push(rect_corners(&frame, *face, *min, *max));
                    }
                }
                Cover::Layer(layer) => {
                    let owner = self
                        .world
                        .get(*layer)
                        .and_then(|l| l.parent())
                        .and_then(|paint| self.world.get(paint)?.parent());
                    if let Some(frame) =
                        owner.and_then(|o| frame_for(&self.world, &mut self.dropper.cache, o))
                    {
                        boxes.push(frame);
                    }
                }
            }
        }
        boxes.truncate(MOST_SHOWN);
        for frame in &boxes {
            let points: Vec<Option<egui::Pos2>> = corners(frame)
                .into_iter()
                .map(|p| screen.point(p))
                .collect();
            for (a, b) in EDGES {
                if let (Some(a), Some(b)) = (points[a], points[b]) {
                    painter.line_segment([a, b], stroke);
                }
            }
        }
        for side in &sides {
            let points: Vec<Option<egui::Pos2>> = side.iter().map(|&p| screen.point(p)).collect();
            if let Some(points) = points.iter().copied().collect::<Option<Vec<_>>>() {
                // A side seen whole is a convex quad, so egui fills it.
                painter.add(egui::Shape::convex_polygon(
                    points,
                    wash,
                    egui::Stroke::NONE,
                ));
            }
            for i in 0..points.len() {
                if let (Some(a), Some(b)) = (points[i], points[(i + 1) % points.len()]) {
                    painter.line_segment([a, b], stroke);
                }
            }
        }
        let loaded = if picking_up {
            None
        } else {
            self.dropper.loaded.as_ref()
        };
        let text = words(
            &self.world,
            &spot,
            picking_up,
            loaded,
            self.dropper.reach,
            &found,
        );
        // The words by the mouse are on top, like a tooltip.
        let painter = ctx
            .layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("material dropper"),
            ))
            .with_clip_rect(rect);
        let galley = painter.layout(
            text,
            egui::FontId::proportional(theme::type_scale::SMALL),
            palette.text_strong,
            320.0,
        );
        let at = pointer + egui::vec2(16.0, 16.0);
        let back = egui::Rect::from_min_size(at, galley.size()).expand(4.0);
        painter.rect_filled(back, 2.0, palette.panel.gamma_multiply(0.92));
        painter.galley(at, galley, palette.text_strong);
    }

    /// A click on a part with the Material tool: the dropper's drop, or its
    /// pick up. Returns whether the dropper took the click, so it doesn't
    /// select what was clicked too (a floor plan piece would open the Floor
    /// Plan panel over what was just covered).
    pub(in crate::app) fn material_dropper_clicked(&mut self, clicked: InstanceId) -> bool {
        if !self.dropper_on() {
            return false;
        }
        // Alt+click picks up, in the Scene view's own pass.
        if self.dropper.alt {
            return true;
        }
        let spot = self.dropper.hover.unwrap_or(DropSpot {
            part: clicked,
            point: Vec3::ZERO,
            normal: Vec3::Y,
        });
        if self.dropper.picking_up {
            self.pick_up_material(spot);
            return true;
        }
        let Some(pick) = self.dropper.loaded.clone() else {
            // Nothing loaded: the click selects, for Apply to the selection.
            return false;
        };
        self.drop_material(&spot, &pick);
        true
    }

    /// Takes the material under `spot` into the dropper.
    fn pick_up_material(&mut self, spot: DropSpot) {
        self.dropper.picking_up = false;
        match material_at(&self.world, &spot) {
            Some(pick) => {
                self.toasts
                    .success(tr_args("Picked up {name}", &[("name", &pick.name())]));
                self.material_shelf.used(&pick);
                self.dropper.loaded = Some(pick);
            }
            None => self
                .output
                .info(tr("There's no material to pick up there.")),
        }
    }

    /// Drops `pick` on `spot` as the dropper's reach says, as one undo
    /// step.
    pub(in crate::app) fn drop_material(&mut self, spot: &DropSpot, pick: &PickedMaterial) {
        let name = pick.name();
        let reach = self.dropper.reach;
        let parts = self.tool_parts();
        let found = reached(
            &self.world,
            &mut self.dropper.cache,
            spot,
            reach,
            &self.selection,
            &parts,
        );
        if found.covers.is_empty() {
            self.output.info(tr("Nothing here takes a material"));
            return;
        }
        if found
            .covers
            .iter()
            .all(|cover| matches!(cover, Cover::Whole(_)))
        {
            self.give_whole_covers(&found.covers, pick);
        } else {
            let before = self.world.clone();
            let mut covered = 0;
            let mut no_room = false;
            for each in &found.covers {
                match cover(&mut self.world, each, pick) {
                    Fill::Covered => covered += 1,
                    Fill::AlreadyThere => {}
                    Fill::NoRoom => no_room = true,
                }
            }
            if no_room {
                self.output.warning(tr_args(
                    "Could not cover that face: a part has at most {count} paint layers.",
                    &[("count", &axcenity_core::surface_paint::MAX_PAINT_LAYERS)],
                ));
            }
            if covered == 0 {
                if !no_room {
                    self.output
                        .info(tr_args("That face is {name} already", &[("name", &name)]));
                }
                return;
            }
            let label = match reach {
                Reach::Wall => format!("Material {name} on a wall"),
                Reach::Room => format!("Material {name} on a room"),
                Reach::Everywhere => format!("Material {name} everywhere"),
                _ => format!("Material {name} on a face"),
            };
            self.history.record_world(&mut self.world, label, before);
        }
        self.material_shelf.used(pick);
    }

    /// Gives `pick` to the whole of each of `covers` (each a
    /// [`Cover::Whole`]), as one undo step of property changes.
    fn give_whole_covers(&mut self, covers: &[Cover], pick: &PickedMaterial) {
        let name = pick.name();
        let mut properties = Vec::new();
        let mut done = Vec::new();
        for cover in covers {
            let Cover::Whole(target) = *cover else {
                continue;
            };
            let keeper = plan_material(&self.world, target).map_or(target, |(item, ..)| item);
            if done.contains(&keeper) {
                continue;
            }
            done.push(keeper);
            let before = history::snapshot(&self.world, keeper);
            if give_whole(&mut self.world, target, pick).is_some() {
                properties.extend(property_changes(
                    keeper,
                    before,
                    history::snapshot(&self.world, keeper),
                ));
            }
        }
        if properties.is_empty() {
            self.output.info(tr(
                "That piece is made by its floor plan and takes its look from it. Try This face, or click the plan's walls, floors, stairs or roof.",
            ));
            return;
        }
        self.history.record_tree_and_properties(
            &mut self.world,
            format!("Material {name}"),
            Vec::new(),
            properties,
        );
    }

    /// The Material tool's panel: Whole object or One face, the picker,
    /// Pick up, and the selected parts' surface settings (`build_tools`).
    pub(in crate::app) fn material_tool_panel(
        &mut self,
        ui: &mut egui::Ui,
    ) -> Vec<crate::build_tools::ToolAction> {
        crate::ribbon::picture_heading(ui, tr("Material dropper"), "", |p, r| {
            super::ribbon_pictures::draw_tool_heading(p, r, crate::gizmo::Tool::Material)
        });
        ui.weak(tr(
            "Pick a material, then click a surface to apply it. Alt+click picks one up.",
        ));
        ui.horizontal_wrapped(|ui| {
            use super::ribbon_pictures::draw_panel;
            for reach in Reach::ALL {
                if crate::ribbon::picture_choice(
                    ui,
                    self.dropper.reach == reach,
                    reach.label(),
                    |p, r| draw_panel(p, r, reach.picture()),
                )
                .on_hover_text(reach.tip())
                .clicked()
                {
                    self.dropper.reach = reach;
                }
            }
        });
        ui.horizontal(|ui| {
            let picking = self.dropper.picking_up;
            if crate::ribbon::picture_choice(ui, picking, tr("Pick up"), |p, r| {
                super::ribbon_pictures::draw_panel(
                    p,
                    r,
                    super::ribbon_pictures::PanelPicture::PickUp,
                )
            })
            .on_hover_text(tr(
                "The next click takes the material under the mouse. Alt+click does the same.",
            ))
            .clicked()
            {
                self.dropper.picking_up = !picking;
            }
        });
        let current = self.dropper.loaded.clone();
        if let Some(pick) = self.material_picker(ui, "material tool", current.as_ref(), 300.0) {
            self.dropper.loaded = Some(pick);
            self.dropper.picking_up = false;
        }
        let mut actions = Vec::new();
        let parts = self.tool_parts();
        if self.dropper.loaded.is_some() && !parts.is_empty() {
            ui.separator();
        }
        if let Some(pick) = self.dropper.loaded.clone()
            && !parts.is_empty()
            && ui
                .button(tr_args(
                    "Apply {name} to the selection ({count})",
                    &[("name", &pick.name()), ("count", &parts.len())],
                ))
                .clicked()
        {
            match &pick {
                PickedMaterial::BuiltIn(material) => self.use_built_in_material(&parts, *material),
                PickedMaterial::File(path) => self.use_material(path, &pick.name(), parts.clone()),
            }
            self.material_shelf.used(&pick);
        }
        if !parts.is_empty() {
            ui.separator();
            let scene = crate::build_tools::PanelScene {
                world: &self.world,
                parts: &parts,
                pivot_target: None,
                edit_pivot: false,
            };
            actions = crate::build_tools::material_settings(ui, &scene);
        }
        actions
    }
}

#[cfg(test)]
#[path = "material_dropper_tests.rs"]
mod tests;
