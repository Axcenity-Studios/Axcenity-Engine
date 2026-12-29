//! Quantity takeoff: how much of everything a world's buildings are made
//! of, for estimates and bills of materials.
//!
//! A FloorPlan gives its walls (length, face area less the holes in them,
//! and the volume they fill), its rooms (floor and ceiling area less the
//! stairwells, the length round them and their paint), a door and window
//! schedule, its stairs (risers, treads, landings) and the length of its
//! trims and handrails. Everything is read from the plan and measured on
//! what its generators build ([`crate::floor_plan`]), so the figures match
//! the parts in the world. Ordinary parts outside floor plans are counted
//! by class and material, with the volume their shape fills.
//!
//! Every figure is in world units (lengths), square units (areas) and
//! cubic units (volumes); [`export`] writes them in a real-world unit.

use std::collections::BTreeMap;

use axcenity_core::renovation::{Phase, phase_of};
use axcenity_core::{ClassName, InstanceId, Material, PartType, Value, World};
use glam::{Vec2, Vec3};

use crate::building::{Block, Look, area};
use crate::floor_plan::{
    Layout, OpeningKind, PRESETS, Plan, Stair, StairShape, finish_blocks, inside, railing_blocks,
    stair_blocks, wall_faces,
};

pub mod export;

/// One wall's takeoff.
#[derive(Clone, Debug, PartialEq)]
pub struct WallTakeoff {
    pub id: InstanceId,
    pub name: String,
    /// What it's built of: the plan's wall material, or its material file.
    pub material: String,
    /// Along its middle line, end to end.
    pub length: f64,
    /// From the floor to its top.
    pub height: f64,
    pub thickness: f64,
    /// One face, `length` by `height`, before the holes.
    pub gross_area: f64,
    /// The holes its doors, windows and openings cut, on one face.
    pub openings_area: f64,
    /// `gross_area` less `openings_area`: what one face needs covering.
    pub net_area: f64,
    /// What it fills: its mitred pieces from under the floor to its top,
    /// and the corners it fills where three or more walls meet, less its
    /// holes.
    pub volume: f64,
    /// Its renovation phase (`axcenity_core::renovation`).
    pub phase: Phase,
}

/// One room's takeoff.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomTakeoff {
    pub id: InstanceId,
    pub name: String,
    /// Inside the walls' faces, less the stairwells through it: 0 when it
    /// has no floor (or the walls close round nothing there).
    pub floor_area: f64,
    /// The same for its ceiling: 0 when it has none.
    pub ceiling_area: f64,
    /// Round it, along the walls' faces.
    pub perimeter: f64,
    /// Wall face painted round it, less the holes: 0 when unpainted.
    pub paint_area: f64,
    pub baseboard: f64,
    pub crown: f64,
    pub floor_material: String,
    /// Its renovation phase (`axcenity_core::renovation`).
    pub phase: Phase,
}

/// One door, window or opening.
#[derive(Clone, Debug, PartialEq)]
pub struct OpeningTakeoff {
    pub id: InstanceId,
    /// Its name: the mark on a schedule.
    pub name: String,
    pub kind: OpeningKind,
    /// The preset it's built like, or `Custom`.
    pub preset: String,
    pub wall: String,
    /// The hole it cuts, kept inside its wall.
    pub width: f64,
    pub height: f64,
    pub sill: f64,
    pub leaves: u8,
    /// Hinged, Sliding, RollUp or Sectional; empty for windows and plain
    /// openings.
    pub operation: String,
    /// Its renovation phase (`axcenity_core::renovation`).
    pub phase: Phase,
}

/// Openings built alike, counted: one line of a door or window schedule.
#[derive(Clone, Debug, PartialEq)]
pub struct ScheduleRow {
    pub kind: OpeningKind,
    pub preset: String,
    pub width: f64,
    pub height: f64,
    pub sill: f64,
    pub leaves: u8,
    pub operation: String,
    pub count: usize,
    /// The names of the openings counted, in plan order.
    pub marks: Vec<String>,
}

/// One stair's takeoff.
#[derive(Clone, Debug, PartialEq)]
pub struct StairTakeoff {
    pub id: InstanceId,
    pub name: String,
    pub shape: StairShape,
    pub risers: u32,
    /// How tall each riser is.
    pub riser: f64,
    /// Steps it builds (one fewer than its risers on a straight flight:
    /// the last riser reaches the floor or landing above).
    pub treads: usize,
    pub landings: usize,
    pub width: f64,
    /// Units it climbs.
    pub rise: f64,
    /// Handrail along it, every side added up.
    pub handrail: f64,
    /// Its renovation phase (`axcenity_core::renovation`).
    pub phase: Phase,
}

/// One PlanRailing's takeoff.
#[derive(Clone, Debug, PartialEq)]
pub struct RailingTakeoff {
    pub id: InstanceId,
    pub name: String,
    pub handrail: f64,
    pub posts: usize,
    pub balusters: usize,
    /// Its renovation phase (`axcenity_core::renovation`).
    pub phase: Phase,
}

/// Everything one FloorPlan (one level) is made of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanQuantities {
    pub id: Option<InstanceId>,
    /// Its name, after the plans it's inside: `House / Level 2`.
    pub name: String,
    pub walls: Vec<WallTakeoff>,
    pub rooms: Vec<RoomTakeoff>,
    pub openings: Vec<OpeningTakeoff>,
    pub stairs: Vec<StairTakeoff>,
    pub railings: Vec<RailingTakeoff>,
}

/// Ordinary parts of one class and material, counted.
#[derive(Clone, Debug, PartialEq)]
pub struct PartCount {
    pub class: String,
    pub material: String,
    pub count: usize,
    /// What their shapes fill. Mesh parts count only by their size's box,
    /// in `boxed_volume`.
    pub volume: f64,
    /// The volume of the boxes round those whose shape isn't known
    /// (mesh parts, unions).
    pub boxed_volume: f64,
    /// Its renovation phase (`axcenity_core::renovation`).
    pub phase: Phase,
}

/// Walls of one material, added up across plans.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialTotal {
    pub material: String,
    pub walls: usize,
    pub length: f64,
    pub gross_area: f64,
    pub openings_area: f64,
    pub net_area: f64,
    pub volume: f64,
}

/// What one renovation phase adds up to, across plans and parts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhaseTotal {
    pub phase: Phase,
    pub walls: usize,
    pub wall_length: f64,
    /// Wall face, less the holes in it.
    pub wall_area: f64,
    pub wall_volume: f64,
    pub doors: usize,
    pub windows: usize,
    /// Plain openings (neither doors nor windows).
    pub openings: usize,
    pub floor_area: f64,
    pub stairs: usize,
    pub parts: usize,
    /// What the parts fill, their boxes for mesh parts and unions.
    pub part_volume: f64,
}

impl PhaseTotal {
    fn is_empty(&self) -> bool {
        self.walls == 0
            && self.doors + self.windows + self.openings == 0
            && self.floor_area == 0.0
            && self.stairs == 0
            && self.parts == 0
    }
}

/// A whole takeoff: every floor plan, then the ordinary parts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quantities {
    pub plans: Vec<PlanQuantities>,
    pub parts: Vec<PartCount>,
}

impl Quantities {
    /// Every FloorPlan under `root` (levels inside levels too), and the
    /// ordinary parts under it that no floor plan made.
    pub fn of(world: &World, root: InstanceId) -> Quantities {
        let mut plans: Vec<PlanQuantities> = std::iter::once(root)
            .chain(world.descendants_iter(root))
            .filter(|&id| {
                world
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::FloorPlan)
            })
            .filter_map(|id| PlanQuantities::of(world, id))
            .collect();
        plans.retain(|plan| !plan.is_empty());
        Quantities {
            plans,
            parts: part_counts(world, root),
        }
    }

    /// The FloorPlan `plan` alone (without the levels inside it) and no
    /// parts.
    pub fn of_plan(world: &World, plan: InstanceId) -> Quantities {
        Quantities {
            plans: PlanQuantities::of(world, plan).into_iter().collect(),
            parts: Vec::new(),
        }
    }

    /// Walls added up by material, in name order.
    pub fn wall_totals(&self) -> Vec<MaterialTotal> {
        let mut totals: BTreeMap<&str, MaterialTotal> = BTreeMap::new();
        for wall in self.plans.iter().flat_map(|plan| &plan.walls) {
            let total = totals
                .entry(wall.material.as_str())
                .or_insert_with(|| MaterialTotal {
                    material: wall.material.clone(),
                    walls: 0,
                    length: 0.0,
                    gross_area: 0.0,
                    openings_area: 0.0,
                    net_area: 0.0,
                    volume: 0.0,
                });
            total.walls += 1;
            total.length += wall.length;
            total.gross_area += wall.gross_area;
            total.openings_area += wall.openings_area;
            total.net_area += wall.net_area;
            total.volume += wall.volume;
        }
        totals.into_values().collect()
    }

    /// Every plan's doors, windows and openings, alike ones counted
    /// together: doors first, then windows, then plain openings, each by
    /// preset and size.
    pub fn schedule(&self) -> Vec<ScheduleRow> {
        let mut rows: Vec<ScheduleRow> = Vec::new();
        for opening in self.plans.iter().flat_map(|plan| &plan.openings) {
            let same = |row: &&mut ScheduleRow| {
                row.kind == opening.kind
                    && row.preset == opening.preset
                    && close(row.width, opening.width)
                    && close(row.height, opening.height)
                    && close(row.sill, opening.sill)
                    && row.leaves == opening.leaves
                    && row.operation == opening.operation
            };
            match rows.iter_mut().find(same) {
                Some(row) => {
                    row.count += 1;
                    row.marks.push(opening.name.clone());
                }
                None => rows.push(ScheduleRow {
                    kind: opening.kind,
                    preset: opening.preset.clone(),
                    width: opening.width,
                    height: opening.height,
                    sill: opening.sill,
                    leaves: opening.leaves,
                    operation: opening.operation.clone(),
                    count: 1,
                    marks: vec![opening.name.clone()],
                }),
            }
        }
        let rank = |kind: OpeningKind| match kind {
            OpeningKind::Door => 0,
            OpeningKind::Window => 1,
            OpeningKind::Opening => 2,
        };
        rows.sort_by(|a, b| {
            rank(a.kind)
                .cmp(&rank(b.kind))
                .then_with(|| a.preset.cmp(&b.preset))
                .then_with(|| a.width.total_cmp(&b.width))
                .then_with(|| a.height.total_cmp(&b.height))
        });
        rows
    }

    /// True when anything counted is marked Demolish or New.
    pub fn has_phases(&self) -> bool {
        let marked = |phase: Phase| phase != Phase::Existing;
        self.plans.iter().any(|plan| {
            plan.walls.iter().any(|w| marked(w.phase))
                || plan.rooms.iter().any(|r| marked(r.phase))
                || plan.openings.iter().any(|o| marked(o.phase))
                || plan.stairs.iter().any(|s| marked(s.phase))
                || plan.railings.iter().any(|r| marked(r.phase))
        }) || self.parts.iter().any(|p| marked(p.phase))
    }

    /// Walls, openings, floors, stairs and parts added up by renovation
    /// phase: Existing, Demolish, New, leaving out phases with nothing.
    pub fn phase_totals(&self) -> Vec<PhaseTotal> {
        let mut totals = Phase::ALL.map(|phase| PhaseTotal {
            phase,
            ..PhaseTotal::default()
        });
        let at = |phase: Phase| Phase::ALL.iter().position(|&p| p == phase).unwrap_or(0);
        for plan in &self.plans {
            for wall in &plan.walls {
                let total = &mut totals[at(wall.phase)];
                total.walls += 1;
                total.wall_length += wall.length;
                total.wall_area += wall.net_area;
                total.wall_volume += wall.volume;
            }
            for opening in &plan.openings {
                let total = &mut totals[at(opening.phase)];
                match opening.kind {
                    OpeningKind::Door => total.doors += 1,
                    OpeningKind::Window => total.windows += 1,
                    OpeningKind::Opening => total.openings += 1,
                }
            }
            for room in &plan.rooms {
                totals[at(room.phase)].floor_area += room.floor_area;
            }
            for stair in &plan.stairs {
                totals[at(stair.phase)].stairs += 1;
            }
        }
        for part in &self.parts {
            let total = &mut totals[at(part.phase)];
            total.parts += part.count;
            total.part_volume += part.volume + part.boxed_volume;
        }
        totals.into_iter().filter(|t| !t.is_empty()).collect()
    }

    /// Floor area of every room in every plan.
    pub fn floor_area(&self) -> f64 {
        self.plans
            .iter()
            .flat_map(|plan| &plan.rooms)
            .map(|room| room.floor_area)
            .sum()
    }

    /// True when it found nothing to count.
    pub fn is_empty(&self) -> bool {
        self.plans.is_empty() && self.parts.is_empty()
    }
}

impl PlanQuantities {
    /// The FloorPlan `id`'s takeoff, or `None` if it isn't one.
    pub fn of(world: &World, id: InstanceId) -> Option<PlanQuantities> {
        let plan = Plan::of(world, id)?;
        let layout = Layout::of(&plan);
        let name_of = |id: InstanceId| world.get(id).map_or(String::new(), |i| i.name().to_owned());
        let material = plan.settings.wall_variant.as_deref().map_or_else(
            || plan.settings.wall_material.as_str().to_owned(),
            file_name,
        );
        let walls = plan
            .walls
            .iter()
            .enumerate()
            .map(|(index, wall)| {
                let length = f64::from(wall.length());
                let height = f64::from(wall.height);
                let thickness = f64::from(wall.thickness);
                let openings_area: f64 = plan
                    .holes(index)
                    .iter()
                    .map(|hole| f64::from((hole.to - hole.from) * (hole.top - hole.sill)))
                    .sum();
                let gross_area = length * height;
                // Built from under the floor: walls run down through it.
                let built = height + f64::from(plan.settings.floor_thickness);
                let pieces: f64 = layout
                    .segments
                    .iter()
                    .filter(|segment| segment.wall == index)
                    .map(|s| f64::from((s.end_a - s.start_a) + (s.end_b - s.start_b)) / 2.0)
                    .sum();
                let hubs: f64 = layout
                    .hubs
                    .iter()
                    .filter(|hub| hub.wall == index)
                    .map(|hub| f64::from(area(&hub.corners).abs() / 2.0) * f64::from(hub.height))
                    .sum();
                WallTakeoff {
                    id: wall.id,
                    name: name_of(wall.id),
                    material: material.clone(),
                    length,
                    height,
                    thickness,
                    gross_area,
                    openings_area,
                    net_area: (gross_area - openings_area).max(0.0),
                    volume: (pieces * built * thickness + hubs - openings_area * thickness)
                        .max(0.0),
                    phase: phase_of(world, wall.id),
                }
            })
            .collect();
        let rooms = plan
            .rooms
            .iter()
            .map(|room| {
                room_takeoff(
                    &plan,
                    &layout,
                    room,
                    name_of(room.id),
                    phase_of(world, room.id),
                )
            })
            .collect();
        let openings = plan
            .openings
            .iter()
            .filter_map(|opening| {
                let hole = plan.hole(opening)?;
                let preset = PRESETS
                    .iter()
                    .find(|preset| preset.matches(opening))
                    .map_or("Custom", |preset| preset.name);
                Some(OpeningTakeoff {
                    id: opening.id,
                    name: name_of(opening.id),
                    kind: opening.kind,
                    preset: preset.to_owned(),
                    wall: opening.wall.map_or(String::new(), name_of),
                    width: f64::from(hole.to - hole.from),
                    height: f64::from(hole.top - hole.sill),
                    sill: f64::from(hole.sill),
                    leaves: if opening.kind == OpeningKind::Door {
                        opening.leaves
                    } else {
                        0
                    },
                    operation: if opening.kind == OpeningKind::Door && opening.leaves > 0 {
                        opening.operation.name().to_owned()
                    } else {
                        String::new()
                    },
                    phase: phase_of(world, opening.id),
                })
            })
            .collect();
        let stairs = plan
            .stairs
            .iter()
            .map(|stair| stair_takeoff(stair, name_of(stair.id), phase_of(world, stair.id)))
            .collect();
        let railings = plan
            .railings
            .iter()
            .map(|railing| {
                let blocks = railing_blocks(&plan, railing);
                RailingTakeoff {
                    id: railing.id,
                    name: name_of(railing.id),
                    handrail: lengths(&blocks, "Handrail"),
                    posts: count(&blocks, "Post"),
                    balusters: count(&blocks, "Baluster"),
                    phase: phase_of(world, railing.id),
                }
            })
            .collect();
        Some(PlanQuantities {
            id: Some(id),
            name: path_name(world, id),
            walls,
            rooms,
            openings,
            stairs,
            railings,
        })
    }

    /// True when the plan has nothing in it.
    pub fn is_empty(&self) -> bool {
        self.walls.is_empty()
            && self.rooms.is_empty()
            && self.openings.is_empty()
            && self.stairs.is_empty()
            && self.railings.is_empty()
    }

    /// Its trims' lengths: baseboard, crown, and handrail on its stairs
    /// and railings.
    pub fn trims(&self) -> (f64, f64, f64) {
        let baseboard = self.rooms.iter().map(|room| room.baseboard).sum();
        let crown = self.rooms.iter().map(|room| room.crown).sum();
        let handrail = self.stairs.iter().map(|stair| stair.handrail).sum::<f64>()
            + self.railings.iter().map(|r| r.handrail).sum::<f64>();
        (baseboard, crown, handrail)
    }
}

fn room_takeoff(
    plan: &Plan,
    layout: &Layout,
    room: &crate::floor_plan::Room,
    name: String,
    phase: Phase,
) -> RoomTakeoff {
    let floor_material = room
        .floor_variant
        .as_deref()
        .map_or_else(|| room.floor_material.as_str().to_owned(), file_name);
    let Some(outline) = layout.room(plan, room.point) else {
        return RoomTakeoff {
            id: room.id,
            name,
            floor_area: 0.0,
            ceiling_area: 0.0,
            perimeter: 0.0,
            paint_area: 0.0,
            baseboard: 0.0,
            crown: 0.0,
            floor_material,
            phase,
        };
    };
    // In to the walls' faces, as the floor is laid.
    let inner = wall_faces(plan, &outline, false);
    let open = f64::from(area(&inner).abs() / 2.0);
    let less_wells = |wells: &[Vec<Vec2>]| {
        let cut: f64 = wells
            .iter()
            .filter(|well| !well.is_empty() && inside(&inner, centre(well)))
            .map(|well| f64::from(area(well).abs() / 2.0))
            .sum();
        (open - cut).max(0.0)
    };
    let wells_here: Vec<Vec<Vec2>> = plan.stairs.iter().flat_map(Stair::wells).collect();
    let finish = finish_blocks(plan, &inner, room);
    let thick = plan.settings.floor_thickness >= 0.01;
    RoomTakeoff {
        id: room.id,
        name,
        floor_area: if room.floor && thick {
            less_wells(&plan.wells_below)
        } else {
            0.0
        },
        ceiling_area: if room.ceiling && thick {
            less_wells(&wells_here)
        } else {
            0.0
        },
        perimeter: f64::from(perimeter(&inner)),
        // Paint is a layer drawn on the walls (`paint_frame::room_fills`),
        // not blocks of its own: measured on the faces it covers.
        paint_area: crate::floor_plan::paint_area(plan, &inner, room),
        baseboard: lengths(&finish, "Baseboard"),
        crown: lengths(&finish, "Crown"),
        floor_material,
        phase,
    }
}

fn stair_takeoff(stair: &Stair, name: String, phase: Phase) -> StairTakeoff {
    let blocks = stair_blocks(stair);
    let (risers, riser) = if stair.shape == StairShape::Straight {
        (stair.flight.risers, stair.flight.riser)
    } else {
        let risers = stair.risers();
        (risers, stair.rise / risers as f32)
    };
    StairTakeoff {
        id: stair.id,
        name,
        shape: stair.shape,
        risers,
        riser: f64::from(riser),
        treads: count(&blocks, "Step"),
        landings: count(&blocks, "Landing"),
        width: f64::from(stair.width),
        rise: f64::from(stair.rise),
        handrail: lengths(&blocks, "Handrail"),
        phase,
    }
}

/// Ordinary parts under `root` by class, material and phase, in that
/// order: every part but those a floor plan made, and the zones and
/// volumes, which aren't built of anything.
fn part_counts(world: &World, root: InstanceId) -> Vec<PartCount> {
    let mut counts: BTreeMap<(String, String, Phase), PartCount> = BTreeMap::new();
    for id in world.descendants_iter(root) {
        let Some(instance) = world.get(id) else {
            continue;
        };
        let class = instance.class();
        if !class.is_base_part() || is_zone(class) || made_by_plan(world, id) {
            continue;
        }
        let size = instance
            .property("Size")
            .and_then(Value::as_vector3)
            .map_or(Vec3::ZERO, |s| Vec3::new(s.x, s.y, s.z).abs());
        let material = match instance.property("MaterialVariant") {
            Some(Value::String(path)) if !path.trim().is_empty() => file_name(path.trim()),
            _ => match instance.property("Material") {
                Some(Value::Material(m)) => m.as_str().to_owned(),
                _ => Material::Plastic.as_str().to_owned(),
            },
        };
        let shape = match instance.property("Shape") {
            Some(Value::PartType(shape)) if class.is_part() => Some(*shape),
            _ if class.is_part() => Some(PartType::Block),
            _ => None,
        };
        let phase = phase_of(world, id);
        let entry = counts
            .entry((class.as_str().to_owned(), material.clone(), phase))
            .or_insert_with(|| PartCount {
                class: class.as_str().to_owned(),
                material,
                count: 0,
                volume: 0.0,
                boxed_volume: 0.0,
                phase,
            });
        entry.count += 1;
        match shape {
            Some(shape) => entry.volume += shape_volume(shape, size),
            None => entry.boxed_volume += f64::from(size.x * size.y * size.z),
        }
    }
    counts.into_values().collect()
}

/// What a part of `shape` and `size` fills.
pub fn shape_volume(shape: PartType, size: Vec3) -> f64 {
    let (x, y, z) = (f64::from(size.x), f64::from(size.y), f64::from(size.z));
    let pi = std::f64::consts::PI;
    match shape {
        PartType::Block => x * y * z,
        PartType::Wedge => x * y * z / 2.0,
        PartType::CornerWedge => x * y * z / 3.0,
        PartType::Ball => {
            let r = x.min(y).min(z) / 2.0;
            4.0 / 3.0 * pi * r * r * r
        }
        PartType::Cylinder => {
            let r = y.min(z) / 2.0;
            pi * r * r * x
        }
        PartType::Capsule => {
            let r = (y.min(z) / 2.0).min(x / 2.0);
            pi * r * r * (x - 2.0 * r) + 4.0 / 3.0 * pi * r * r * r
        }
    }
}

fn is_zone(class: ClassName) -> bool {
    matches!(
        class,
        ClassName::DamageZone
            | ClassName::ReverbZone
            | ClassName::GraphicsVolume
            | ClassName::WeatherVolume
            | ClassName::WaterVolume
    )
}

/// True when a floor plan's wall, opening, room, stair, roof or railing
/// made `id`: the plan's takeoff counts those.
fn made_by_plan(world: &World, id: InstanceId) -> bool {
    axcenity_core::spline::generator_of(world, id)
        .and_then(|generator| world.get(generator))
        .is_some_and(|generator| {
            matches!(
                generator.class(),
                ClassName::PlanWall
                    | ClassName::PlanOpening
                    | ClassName::PlanRoom
                    | ClassName::PlanStair
                    | ClassName::PlanRoof
                    | ClassName::PlanRailing
                    | ClassName::PlanFence
            )
        })
}

/// `id`'s name after the FloorPlans it's inside: `House / Level 2`.
fn path_name(world: &World, id: InstanceId) -> String {
    let mut names = Vec::new();
    let mut at = Some(id);
    while let Some(current) = at {
        let Some(instance) = world.get(current) else {
            break;
        };
        if instance.class() != ClassName::FloorPlan {
            break;
        }
        names.push(instance.name().to_owned());
        at = instance.parent();
    }
    names.reverse();
    names.join(" / ")
}

/// A material file's name without its folders and `.material.json`.
fn file_name(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.strip_suffix(".material.json")
        .or_else(|| name.strip_suffix(".json"))
        .unwrap_or(name)
        .to_owned()
}

/// The long sides of `blocks` named `name`, added up.
/// How long the blocks named `name` run: a swept one (a moulding, a
/// handrail) along its path, round to its start when closed; a box its
/// longest side.
fn lengths(blocks: &[Block], name: &str) -> f64 {
    blocks
        .iter()
        .filter(|block| block.name == name)
        .map(|block| match &block.look {
            Look::Swept(swept) => {
                let path = &swept.path;
                let mut along: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
                if swept.closed && path.len() > 2 {
                    along += path[path.len() - 1].distance(path[0]);
                }
                f64::from(along)
            }
            _ => f64::from(block.size.max_element()),
        })
        .sum()
}

fn count(blocks: &[Block], name: &str) -> usize {
    blocks.iter().filter(|block| block.name == name).count()
}

fn perimeter(outline: &[Vec2]) -> f32 {
    let n = outline.len();
    (0..n)
        .map(|i| outline[i].distance(outline[(i + 1) % n]))
        .sum()
}

fn centre(outline: &[Vec2]) -> Vec2 {
    outline.iter().copied().sum::<Vec2>() / outline.len() as f32
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

#[cfg(test)]
#[path = "quantities_tests.rs"]
mod tests;
