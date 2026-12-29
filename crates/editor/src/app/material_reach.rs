//! How much one click of the Material tool's dropper covers: its reach,
//! picked with a picture in its panel (`ribbon_pictures::PanelPicture`), as The Sims'
//! and SketchUp's paint tools have them. **Whole object** covers the part
//! (or the floor plan item that keeps its look); **This face** one side of
//! it; **This wall** both sides of one floor plan wall; **This room** a
//! room's floor, or its side of every wall round it; **Joined parts** the
//! part and every part touching it in the same material, and theirs, and
//! so on; **Everywhere** every surface in that material. [`reached`] lists
//! what a click covers, so the Scene view lights up exactly what the
//! click will change before it's made.

use std::collections::HashMap;
use std::rc::Rc;

use axcenity_core::surface_paint::Face;
use axcenity_core::{ClassName, InstanceId, Value, World, spline};
use axcenity_locale::tr;
use axcenity_procedural::paint_frame::{self, PaintFrame, WallSides};
use axcenity_render::glam::Vec3;

use super::material_dropper::{DropSpot, face_owner, material_at, material_key, of_properties};
use super::material_files::plan_material;
use super::material_picker::PickedMaterial;

/// How much of what's clicked the dropper covers. The panel keeps the last
/// one picked while the editor runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Reach {
    /// The whole part (or the floor plan item it's part of).
    #[default]
    WholeObject,
    /// The side of it that was clicked.
    OneFace,
    /// Both sides of one floor plan wall.
    Wall,
    /// A floor plan room: its floor, or its side of every wall round it.
    Room,
    /// The part and the parts touching it in the same material, on and on.
    Joined,
    /// Every surface in the clicked surface's material.
    Everywhere,
}

impl Reach {
    /// In the panel's order.
    pub(crate) const ALL: [Reach; 6] = [
        Reach::WholeObject,
        Reach::OneFace,
        Reach::Wall,
        Reach::Room,
        Reach::Joined,
        Reach::Everywhere,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Reach::WholeObject => tr("Whole object"),
            Reach::OneFace => tr("This face"),
            Reach::Wall => tr("This wall"),
            Reach::Room => tr("This room"),
            Reach::Joined => tr("Joined parts"),
            Reach::Everywhere => tr("Everywhere"),
        }
    }

    /// Its picture in the panel.
    pub(crate) fn picture(self) -> super::ribbon_pictures::PanelPicture {
        use super::ribbon_pictures::PanelPicture as P;
        match self {
            Reach::WholeObject => P::WholeObject,
            Reach::OneFace => P::OneFace,
            Reach::Wall => P::Wall,
            Reach::Room => P::Room,
            Reach::Joined => P::Joined,
            Reach::Everywhere => P::Everywhere,
        }
    }

    pub(crate) fn tip(self) -> &'static str {
        match self {
            Reach::WholeObject => {
                tr("A click covers the whole part, or every selected part when it's one of them.")
            }
            Reach::OneFace => tr("A click covers only the side you click, as Surface Paint."),
            Reach::Wall => tr("A click covers both sides of one floor plan wall."),
            Reach::Room => tr(
                "A click on a room's floor covers the floor; on a wall, the room's side of every wall round it.",
            ),
            Reach::Joined => tr(
                "A click covers the part and every part touching it in the same material, and the parts touching those.",
            ),
            Reach::Everywhere => {
                tr("A click covers every surface in the world that has the material you click.")
            }
        }
    }
}

/// One thing a click covers.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Cover {
    /// All of a part, or of what a floor plan keeps its look in
    /// (`material_dropper::give_whole`).
    Whole(InstanceId),
    /// The `min`..`max` stretch of one side of a paint owner (a part or a
    /// floor plan wall), as a Surface Paint layer in `color`.
    Side {
        owner: InstanceId,
        face: Face,
        min: [f32; 2],
        max: [f32; 2],
        color: Option<Value>,
    },
    /// A PaintLayer, whose look becomes the material (Everywhere).
    Layer(InstanceId),
}

/// What a click covers, and why that isn't what its reach says when it
/// can't be (`note`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Reached {
    pub covers: Vec<Cover>,
    pub note: Option<&'static str>,
    /// The material Everywhere swaps out, or Joined spreads through.
    pub material: Option<PickedMaterial>,
    /// Joined or Everywhere stopped at [`MOST`] things.
    pub capped: bool,
    /// The PlanRoom whose walls This room covers.
    pub room: Option<InstanceId>,
}

/// The most things Joined parts or Everywhere covers in one click.
pub(crate) const MOST: usize = 5000;

/// How close two parts are to count as touching, in units.
const TOUCHING: f32 = 0.02;

/// What the slower reaches found, while the world doesn't change: a floor
/// plan's walls and their rooms' sides, and Joined's and Everywhere's
/// scans.
#[derive(Default)]
pub(crate) struct ReachCache {
    revision: (u64, u64),
    plans: HashMap<InstanceId, Rc<Vec<WallSides>>>,
    scans: HashMap<(Reach, Option<InstanceId>, Option<PickedMaterial>), Reached>,
}

impl ReachCache {
    fn fresh(&mut self, world: &World) {
        let revision = (world.structure_version(), world.revision_version());
        if self.revision != revision {
            self.revision = revision;
            self.plans.clear();
            self.scans.clear();
        }
    }

    /// The walls of the FloorPlan `plan`, with their frames and rooms'
    /// sides.
    pub(crate) fn plan_walls(&mut self, world: &World, plan: InstanceId) -> Rc<Vec<WallSides>> {
        self.fresh(world);
        self.plans
            .entry(plan)
            .or_insert_with(|| Rc::new(paint_frame::plan_walls(world, plan)))
            .clone()
    }
}

/// The FloorPlan a PlanWall `wall` is in.
fn plan_of_wall(world: &World, wall: InstanceId) -> Option<InstanceId> {
    world.get(wall)?.parent()
}

/// The colour a side of `owner` is painted in when no room says: its own
/// Color, or a floor plan wall's plan's WallColor.
pub(crate) fn own_color(world: &World, owner: InstanceId) -> Option<Value> {
    let instance = world.get(owner)?;
    if instance.class() == ClassName::PlanWall {
        return world
            .get(instance.parent()?)?
            .property("WallColor")
            .cloned();
    }
    instance.property("Color").cloned()
}

/// The part of `face` of `owner` a one-face drop at `point` covers, and in
/// what colour: the whole side in the owner's colour, or on a floor plan
/// wall only the side of the room `point` is in, in that room's colour
/// (and which room that is).
pub(crate) fn face_rect(
    world: &World,
    cache: &mut ReachCache,
    frame: &PaintFrame,
    owner: InstanceId,
    face: Face,
    point: Vec3,
) -> (Cover, Option<InstanceId>) {
    let (min, max) = frame.bounds().rect(face);
    let whole = Cover::Side {
        owner,
        face,
        min,
        max,
        color: own_color(world, owner),
    };
    let Some(plan) = world
        .get(owner)
        .filter(|i| i.class() == ClassName::PlanWall)
        .and_then(|_| plan_of_wall(world, owner))
    else {
        return (whole, None);
    };
    let [u, v] = face.coords(frame.to_local(point).to_array());
    let near = 0.05;
    let walls = cache.plan_walls(world, plan);
    walls
        .iter()
        .find(|sides| sides.wall == owner)
        .and_then(|sides| {
            sides.sides.iter().find(|side| {
                side.face == face
                    && (side.min[0] - near..=side.max[0] + near).contains(&u)
                    && (side.min[1] - near..=side.max[1] + near).contains(&v)
            })
        })
        .map_or((whole, None), |side| {
            (
                Cover::Side {
                    owner,
                    face,
                    min: side.min,
                    max: side.max,
                    color: Some(Value::Color3(side.color)),
                },
                Some(side.room),
            )
        })
}

/// What a click on `spot` covers with `reach`. `selection` is what's
/// selected and `parts` its parts: Whole object on one of them covers
/// them all.
pub(crate) fn reached(
    world: &World,
    cache: &mut ReachCache,
    spot: &DropSpot,
    reach: Reach,
    selection: &[InstanceId],
    parts: &[InstanceId],
) -> Reached {
    let whole = |note: Option<&'static str>| Reached {
        covers: whole_object(world, spot.part, selection, parts),
        note,
        ..Reached::default()
    };
    let generated = spline::is_generated(world, spot.part);
    match reach {
        Reach::WholeObject => whole(None),
        Reach::OneFace => {
            let Some(owner) = face_owner(world, spot.part) else {
                return whole(Some(if generated {
                    tr(
                        "Only a floor plan's walls have faces of their own: this covers what the plan made it from.",
                    )
                } else {
                    tr("A model has no separate faces: this covers the whole model.")
                }));
            };
            let Some(frame) = paint_frame::frame_of(world, owner) else {
                return whole(None);
            };
            let face = Face::facing(frame.direction_to_local(spot.normal).to_array());
            Reached {
                covers: vec![face_rect(world, cache, &frame, owner, face, spot.point).0],
                ..Reached::default()
            }
        }
        Reach::Wall => {
            let Some(wall) = plan_wall(world, spot.part) else {
                return whole(Some(tr(
                    "This wall works on a floor plan's walls: this covers the whole object.",
                )));
            };
            Reached {
                covers: both_sides(world, cache, wall),
                ..Reached::default()
            }
        }
        Reach::Room => room(world, cache, spot).unwrap_or_else(|| {
            whole(Some(tr(
                "This room works on a floor plan's rooms: this covers the whole object.",
            )))
        }),
        Reach::Joined if generated => whole(Some(tr(
            "Joined parts works on parts, not what a floor plan makes: this covers what the plan made it from.",
        ))),
        Reach::Joined => {
            let material = of_part(world, spot.part);
            let key = (reach, Some(spot.part), material.clone());
            cache.fresh(world);
            if let Some(found) = cache.scans.get(&key) {
                return found.clone();
            }
            let found = joined(world, spot.part, material);
            cache.scans.insert(key, found.clone());
            found
        }
        Reach::Everywhere => {
            let Some(material) = material_at(world, spot) else {
                return Reached::default();
            };
            let key = (reach, None, Some(material.clone()));
            cache.fresh(world);
            if let Some(found) = cache.scans.get(&key) {
                return found.clone();
            }
            let found = everywhere(world, &material);
            cache.scans.insert(key, found.clone());
            found
        }
    }
}

/// What Whole object covers: the part, or with it every selected part
/// when it's one of them (or of what made it).
fn whole_object(
    world: &World,
    part: InstanceId,
    selection: &[InstanceId],
    parts: &[InstanceId],
) -> Vec<Cover> {
    let item = spline::generator_of(world, part).unwrap_or(part);
    if !(selection.contains(&part) || selection.contains(&item)) {
        return vec![Cover::Whole(part)];
    }
    let mut out: Vec<Cover> = parts.iter().copied().map(Cover::Whole).collect();
    if !parts.contains(&part) {
        out.push(Cover::Whole(part));
    }
    out
}

/// The floor plan wall `part` is (or a piece of), if it's one.
fn plan_wall(world: &World, part: InstanceId) -> Option<InstanceId> {
    face_owner(world, part).filter(|&owner| {
        world
            .get(owner)
            .is_some_and(|i| i.class() == ClassName::PlanWall)
    })
}

/// Both long sides of the floor plan wall `wall`: each room's side of it
/// in its colour, and a side no room is on whole, in the plan's.
fn both_sides(world: &World, cache: &mut ReachCache, wall: InstanceId) -> Vec<Cover> {
    let Some(plan) = plan_of_wall(world, wall) else {
        return Vec::new();
    };
    let walls = cache.plan_walls(world, plan);
    let Some(sides) = walls.iter().find(|sides| sides.wall == wall) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for face in [Face::PosZ, Face::NegZ] {
        let rooms: Vec<Cover> = sides
            .sides
            .iter()
            .filter(|side| side.face == face)
            .map(|side| Cover::Side {
                owner: wall,
                face,
                min: side.min,
                max: side.max,
                color: Some(Value::Color3(side.color)),
            })
            .collect();
        if rooms.is_empty() {
            let (min, max) = sides.frame.bounds().rect(face);
            out.push(Cover::Side {
                owner: wall,
                face,
                min,
                max,
                color: own_color(world, wall),
            });
        } else {
            out.extend(rooms);
        }
    }
    out
}

/// What This room covers on `spot`: a room's floor, or the room's side of
/// every wall round it. `None` off a floor plan's rooms.
fn room(world: &World, cache: &mut ReachCache, spot: &DropSpot) -> Option<Reached> {
    if let Some((_, "FloorMaterialVariant", _)) = plan_material(world, spot.part) {
        return Some(Reached {
            covers: vec![Cover::Whole(spot.part)],
            ..Reached::default()
        });
    }
    let wall = plan_wall(world, spot.part)?;
    let frame = paint_frame::frame_of(world, wall)?;
    let face = Face::facing(frame.direction_to_local(spot.normal).to_array());
    let (side, room) = face_rect(world, cache, &frame, wall, face, spot.point);
    let Some(room) = room else {
        return Some(Reached {
            covers: vec![side],
            note: Some(tr(
                "This side of the wall is on no room: this covers only this face.",
            )),
            ..Reached::default()
        });
    };
    let walls = cache.plan_walls(world, plan_of_wall(world, wall)?);
    let covers = walls
        .iter()
        .flat_map(|sides| {
            sides
                .sides
                .iter()
                .filter(|side| side.room == room)
                .map(|side| Cover::Side {
                    owner: sides.wall,
                    face: side.face,
                    min: side.min,
                    max: side.max,
                    color: Some(Value::Color3(side.color)),
                })
        })
        .collect();
    Some(Reached {
        covers,
        room: Some(room),
        ..Reached::default()
    })
}

/// The material a part (not a floor plan's piece) is drawn in, over all.
fn of_part(world: &World, part: InstanceId) -> Option<PickedMaterial> {
    of_properties(world.get(part)?, "Material", "MaterialVariant")
}

/// Whether the boxes `a` and `b` touch or overlap, `gap` apart at most
/// (the separating axis test: they're apart only if some axis, a box's
/// own or a cross of two, has a gap between their shadows on it).
pub(crate) fn touching(a: &PaintFrame, b: &PaintFrame, gap: f32) -> bool {
    let axes_a = [
        a.rotation * Vec3::X,
        a.rotation * Vec3::Y,
        a.rotation * Vec3::Z,
    ];
    let axes_b = [
        b.rotation * Vec3::X,
        b.rotation * Vec3::Y,
        b.rotation * Vec3::Z,
    ];
    let between = b.position - a.position;
    let reach = |axes: &[Vec3; 3], half: Vec3, on: Vec3| {
        (0..3)
            .map(|i| (axes[i].dot(on) * half[i]).abs())
            .sum::<f32>()
    };
    let mut axes: Vec<Vec3> = axes_a.iter().chain(axes_b.iter()).copied().collect();
    for x in &axes_a {
        for y in &axes_b {
            let cross = x.cross(*y);
            if cross.length_squared() > 1e-6 {
                axes.push(cross.normalize());
            }
        }
    }
    axes.iter().all(|&on| {
        between.dot(on).abs() <= reach(&axes_a, a.half, on) + reach(&axes_b, b.half, on) + gap
    })
}

/// Joined parts from `start`: it and every part touching it in the same
/// `material`, and the parts touching those, on and on.
fn joined(world: &World, start: InstanceId, material: Option<PickedMaterial>) -> Reached {
    let Some(material) = material else {
        return Reached {
            covers: vec![Cover::Whole(start)],
            ..Reached::default()
        };
    };
    let Some(first) = paint_frame::frame_of(world, start) else {
        return Reached {
            covers: vec![Cover::Whole(start)],
            ..Reached::default()
        };
    };
    // Every other part in the material, with its box and the box round it
    // on the world's axes (a quick first test).
    let round = |frame: &PaintFrame| {
        let r = frame.rotation;
        let h = frame.half;
        let extent = Vec3::new(
            (r * Vec3::X * h.x).abs().x + (r * Vec3::Y * h.y).abs().x + (r * Vec3::Z * h.z).abs().x,
            (r * Vec3::X * h.x).abs().y + (r * Vec3::Y * h.y).abs().y + (r * Vec3::Z * h.z).abs().y,
            (r * Vec3::X * h.x).abs().z + (r * Vec3::Y * h.y).abs().z + (r * Vec3::Z * h.z).abs().z,
        );
        (frame.position - extent, frame.position + extent)
    };
    let mut left: Vec<(InstanceId, PaintFrame, (Vec3, Vec3))> = world
        .all_where(|class| class.is_base_part() && class != ClassName::Terrain)
        .filter(|&id| id != start && !spline::is_generated(world, id))
        .filter(|&id| of_part(world, id).as_ref() == Some(&material))
        .filter_map(|id| {
            let frame = paint_frame::frame_of(world, id)?;
            Some((id, frame, round(&frame)))
        })
        .collect();
    let mut found = vec![(start, first, round(&first))];
    let mut next = 0;
    let mut capped = false;
    while next < found.len() {
        let (_, frame, (low, high)) = found[next];
        next += 1;
        let mut index = 0;
        while index < left.len() {
            let (_, other, (other_low, other_high)) = left[index];
            let near =
                low.cmple(other_high + TOUCHING).all() && other_low.cmple(high + TOUCHING).all();
            if near && touching(&frame, &other, TOUCHING) {
                found.push(left.swap_remove(index));
                if found.len() >= MOST {
                    capped = true;
                    break;
                }
            } else {
                index += 1;
            }
        }
        if capped {
            break;
        }
    }
    Reached {
        covers: found.into_iter().map(|(id, ..)| Cover::Whole(id)).collect(),
        material: Some(material),
        capped,
        ..Reached::default()
    }
}

/// Where a material is kept on `instance`, if it keeps one of its own (not
/// a floor plan piece, which takes its look from what made it): its
/// material and material file properties.
fn material_keys(world: &World, id: InstanceId) -> Option<(&'static str, &'static str)> {
    let instance = world.get(id)?;
    match instance.class() {
        ClassName::Terrain => None,
        ClassName::PaintLayer => Some(("Material", "MaterialVariant")),
        _ if spline::is_generated(world, id) => None,
        _ => match plan_material(world, id) {
            Some((item, variant, _)) if item == id => Some((material_key(variant), variant)),
            Some(_) => None,
            None => instance
                .property("Material")
                .is_some()
                .then_some(("Material", "MaterialVariant")),
        },
    }
}

/// Every Instance that keeps a material of its own, with the material.
pub(crate) fn materials_kept(world: &World) -> Vec<(InstanceId, PickedMaterial)> {
    world
        .all_where(|class| {
            (class.is_base_part() && class != ClassName::Terrain)
                || matches!(
                    class,
                    ClassName::FloorPlan
                        | ClassName::PlanRoom
                        | ClassName::PlanStair
                        | ClassName::PlanRoof
                        | ClassName::PlanRailing
                        | ClassName::PlanFence
                        | ClassName::PlanRamp
                        | ClassName::PlanColumn
                        | ClassName::PlanBeam
                        | ClassName::PaintLayer
                )
        })
        .filter_map(|id| {
            let (material, variant) = material_keys(world, id)?;
            Some((id, of_properties(world.get(id)?, material, variant)?))
        })
        .collect()
}

/// Everywhere `material` is: each part and floor plan item drawn in it,
/// and each paint layer of it.
fn everywhere(world: &World, material: &PickedMaterial) -> Reached {
    let mut covers: Vec<Cover> = materials_kept(world)
        .into_iter()
        .filter(|(_, kept)| kept == material)
        .map(|(id, _)| match world.get(id).map(|i| i.class()) {
            Some(ClassName::PaintLayer) => Cover::Layer(id),
            _ => Cover::Whole(id),
        })
        .collect();
    let capped = covers.len() > MOST;
    covers.truncate(MOST);
    Reached {
        covers,
        material: Some(material.clone()),
        capped,
        ..Reached::default()
    }
}

#[cfg(test)]
#[path = "material_reach_tests.rs"]
mod tests;
