//! Sound through doorways and windows (Paul's building acoustics ask,
//! 2026-12-23). Before, a sound was only ever heard along the straight line
//! to the listener, through whatever walls stood on it, so the radio in the
//! next room was as muffled with its door wide open as shut.
//!
//! A portal is an opening sound can come through: every floor plan door,
//! window and opening (its hole in its wall, `floor_plan::aperture` saying
//! how open it stands, the door's live swing from the script runtime's
//! `Generators`), and any part with a `SoundPortal` attribute (its box is
//! the opening and the attribute, 0 to 1, how open it is: a hand-built
//! door's script sets it). [`Portals::refresh`] keeps the list; occlusion
//! and one-shots ask [`through_portals`] for a better way than straight
//! through the walls: to an opening, then on to the sound, paying for the
//! walls on each leg, the door's leaf when it's shut, the bend round the
//! opening's edge and a small opening's narrowness. The sound is then heard
//! from the opening's side, as far off as the way round is long.

use std::collections::HashMap;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_procedural::floor_plan::{self, Opening, Plan};
use glam::{Vec2, Vec3};

use crate::occlusion::{wall_of, walls_on_the_way};

/// The attribute that makes a part a portal: how open it is, 0 to 1.
pub const SOUND_PORTAL: &str = "SoundPortal";

/// The most portals one sound tries, the nearest to the way between it
/// and the listener first.
pub const PORTALS_PER_SOUND: usize = 4;

/// Plain walls the sharpest bend (straight back) round an opening's edge
/// costs; a corner (a quarter turn) costs half of it. Sound bends round
/// an edge but loses its highs doing it.
const BEND: f32 = 1.2;

/// Square units an opening needs to let sound through whole (a door is
/// about 3 by 7); a smaller one costs a little more for each halving.
const FULL_AREA: f32 = 20.0;
/// Plain walls each halving of an opening below [`FULL_AREA`] costs.
const NARROW: f32 = 0.3;

/// A way through is only looked for when the straight one counts more
/// than this many plain walls.
const CLEAR: f32 = 0.05;

/// Calls between rebuilding the portals' shapes when nothing was added or
/// taken away (a door's place can move without that).
const REBUILD_EVERY: u32 = 120;

/// The names of a floor plan door's or window's parts that close it: the
/// parts its shut weight comes from.
const CLOSERS: [&str; 6] = ["Leaf", "Panel", "Pane", "Drum", "Sash", "Glass"];

/// One opening sound can come through.
#[derive(Clone, Debug, PartialEq)]
pub struct Portal {
    /// The PlanOpening, or the part with `SoundPortal`.
    pub id: InstanceId,
    /// The middle of the opening.
    pub centre: Vector3,
    /// Its size across, in square units.
    pub area: f32,
    /// How open it stands, 0 (shut) to 1.
    pub aperture: f32,
    /// What its door or glass counts as, shut, in plain walls.
    pub shut: f32,
    /// Its own parts (a door's frame, leaves and glass, or the part with
    /// the attribute), passed by on the way through it.
    pub parts: Vec<InstanceId>,
    /// A floor plan opening's description, for its aperture each frame.
    opening: Option<Opening>,
}

/// Every portal in the world, kept between frames.
#[derive(Debug, Default)]
pub struct Portals {
    list: Vec<Portal>,
    /// The world's structure when the list was built.
    built: Option<u64>,
    calls: u32,
}

impl Portals {
    /// Brings the portals up to date: their shapes when something was
    /// added or taken away (and every so often anyway), how open each
    /// stands every call. `openness` gives a floor plan door's live swing
    /// (`ScriptRuntime::door_openness`), `None` when it isn't moving.
    pub fn refresh(
        &mut self,
        world: &World,
        assets: &Assets,
        openness: impl Fn(InstanceId) -> Option<f32>,
    ) {
        self.calls += 1;
        let structure = world.structure_version();
        if self.built != Some(structure) || self.calls >= REBUILD_EVERY {
            self.list = build(world, assets);
            self.built = Some(structure);
            self.calls = 0;
        }
        for portal in &mut self.list {
            portal.aperture = match &portal.opening {
                Some(opening) => {
                    let mut now = opening.clone();
                    let target = world
                        .get(portal.id)
                        .is_some_and(|door| door.property("IsOpen") == Some(&Value::Bool(true)));
                    now.opened = openness(portal.id).unwrap_or(if target { 1.0 } else { 0.0 });
                    floor_plan::aperture(&now)
                }
                None => attribute_aperture(world, portal.id).unwrap_or(0.0),
            };
        }
    }

    /// The portals as last refreshed.
    pub fn list(&self) -> &[Portal] {
        &self.list
    }
}

/// How open a part's `SoundPortal` attribute says it is, if it has one.
fn attribute_aperture(world: &World, part: InstanceId) -> Option<f32> {
    let value = world.get(part)?.attribute(SOUND_PORTAL)?;
    let open = match value {
        Value::Number(open) if open.is_finite() => *open as f32,
        Value::Bool(open) => f32::from(u8::from(*open)),
        _ => return None,
    };
    Some(open.clamp(0.0, 1.0))
}

/// Every portal's shape: the floor plans' openings, then the parts with
/// `SoundPortal`.
fn build(world: &World, assets: &Assets) -> Vec<Portal> {
    let mut list = Vec::new();
    let mut plans: HashMap<InstanceId, Option<Plan>> = HashMap::new();
    for id in world.all_of(ClassName::PlanOpening) {
        if !world.is_descendant_of(id, world.workspace()) {
            continue;
        }
        let Some(plan_id) = floor_plan::plan_of(world, id) else {
            continue;
        };
        let plan = plans
            .entry(plan_id)
            .or_insert_with(|| Plan::of(world, plan_id));
        let Some(plan) = plan.as_ref() else {
            continue;
        };
        if let Some(portal) = opening_portal(world, assets, plan, id) {
            list.push(portal);
        }
    }
    for id in world.descendants(world.workspace()) {
        let Some(instance) = world.get(id) else {
            continue;
        };
        if instance.attribute(SOUND_PORTAL).is_none() {
            continue;
        }
        let (Some(Value::Vector3(at)), Some(Value::Vector3(size))) =
            (instance.property("Position"), instance.property("Size"))
        else {
            continue;
        };
        let mut sides = [size.x.abs(), size.y.abs(), size.z.abs()];
        sides.sort_by(f32::total_cmp);
        list.push(Portal {
            id,
            centre: *at,
            area: sides[1] * sides[2],
            aperture: attribute_aperture(world, id).unwrap_or(0.0),
            shut: wall_of(world, assets, id).weight,
            parts: vec![id],
            opening: None,
        });
    }
    list
}

/// The PlanOpening `id` in `plan` as a portal: its hole in its wall.
fn opening_portal(world: &World, assets: &Assets, plan: &Plan, id: InstanceId) -> Option<Portal> {
    let opening = plan.openings.iter().find(|opening| opening.id == id)?;
    let wall = &plan.walls[plan.wall_index(opening.wall?)?];
    let hole = plan.hole(opening)?;
    let middle: Vec2 = wall.start + wall.direction() * ((hole.from + hole.to) / 2.0);
    let centre: Vec3 = plan.to_world(middle, (hole.sill + hole.top) / 2.0);
    let parts: Vec<InstanceId> = world
        .get(id)
        .map(|instance| instance.children().to_vec())
        .unwrap_or_default();
    let shut = parts
        .iter()
        .filter(|&&part| {
            world
                .get(part)
                .is_some_and(|part| CLOSERS.contains(&part.name()))
        })
        .map(|&part| wall_of(world, assets, part).weight)
        .fold(0.0, f32::max);
    Some(Portal {
        id,
        centre: Vector3::new(centre.x, centre.y, centre.z),
        area: (hole.to - hole.from) * (hole.top - hole.sill),
        aperture: floor_plan::aperture(opening),
        shut,
        parts,
        opening: Some(opening.clone()),
    })
}

/// How a sound is heard: the plain walls it comes through, and where it
/// seems to come from when that's round a corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub walls: f32,
    pub from: Option<Vector3>,
}

/// The walls between the listener and each portal, found once a frame and
/// shared by every sound.
#[derive(Debug, Default)]
pub(crate) struct Legs {
    to: HashMap<InstanceId, f32>,
}

/// The best way a sound at `at` reaches `listener` whose straight way
/// counts `direct` plain walls: that, or through one of `portals` when
/// that costs less, and the rays it cast. `skip` and `struck` are as for
/// [`walls_on_the_way`]; `reach` is how far the sound is heard at all.
#[allow(clippy::too_many_arguments)]
pub(crate) fn through_portals(
    world: &World,
    assets: &Assets,
    portals: &[Portal],
    legs: &mut Legs,
    (listener, at): (Vector3, Vector3),
    (skip, struck): (&[InstanceId], Option<InstanceId>),
    direct: f32,
    reach: f32,
) -> (Heard, usize) {
    let mut best = Heard {
        walls: direct,
        from: None,
    };
    if direct <= CLEAR || portals.is_empty() {
        return (best, 0);
    }
    let (from, to) = (v3(listener), v3(at));
    let mut near: Vec<(f32, &Portal)> = portals
        .iter()
        .map(|portal| {
            let centre = v3(portal.centre);
            (from.distance(centre) + centre.distance(to), portal)
        })
        .filter(|(way, _)| way.is_finite() && *way < reach)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut rays = 0;
    for (way, portal) in near.into_iter().take(PORTALS_PER_SOUND) {
        let centre = v3(portal.centre);
        // What doesn't depend on the walls: the door, the bend, the size.
        let shut = (1.0 - portal.aperture) * portal.shut;
        let first = (centre - from).normalize_or_zero();
        let second = (to - centre).normalize_or_zero();
        let bend = BEND * first.dot(second).clamp(-1.0, 1.0).acos() / std::f32::consts::PI;
        let narrow = if portal.area > 1e-3 {
            ((FULL_AREA / portal.area).log2() * NARROW).clamp(0.0, 1.5)
        } else {
            1.5
        };
        let fixed = shut + bend + narrow;
        if fixed >= best.walls {
            continue;
        }
        let first_leg = match legs.to.get(&portal.id) {
            Some(walls) => *walls,
            None => {
                let (walls, cast) =
                    walls_on_the_way(world, assets, listener, portal.centre, &portal.parts, None);
                rays += cast;
                legs.to.insert(portal.id, walls);
                walls
            }
        };
        if fixed + first_leg >= best.walls {
            continue;
        }
        let mut passed: Vec<InstanceId> = skip.to_vec();
        passed.extend_from_slice(&portal.parts);
        let (second_leg, cast) =
            walls_on_the_way(world, assets, portal.centre, at, &passed, struck);
        rays += cast;
        let walls = fixed + first_leg + second_leg;
        if walls < best.walls {
            let heard_at = from + first * way;
            best = Heard {
                walls,
                from: Some(Vector3::new(heard_at.x, heard_at.y, heard_at.z)),
            };
        }
    }
    (best, rays)
}

impl Legs {
    /// Starts a new frame: the listener may have moved.
    pub(crate) fn clear(&mut self) {
        self.to.clear();
    }
}

fn v3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}
