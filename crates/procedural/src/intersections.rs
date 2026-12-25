//! An Intersection: what one junction does differently from what its
//! roads ask (`ClassName::Intersection`). It sits inside one of the
//! TerrainPaths that meet there, at the junction's middle, and changes
//! only the crossing of that road nearest it, within a few road widths
//! ([`Intersection::reach`]), so it stays with its junction when its
//! roads are moved about.
//! Each setting left Automatic is `None` here: the crossing is laid as
//! its roads make it.
//!
//! [`crossings`](crate::crossings) reads its corner radius and main road,
//! [`junctions`](crate::junctions)' `lay_crossing` its crosswalks, stop
//! lines and control, and [`junction_control`](crate::junction_control)
//! its control, for the signs and signals it puts up.

use axcenity_core::{ClassName, InstanceId, Value, World};
use glam::DVec2;

use crate::junction_control::Control;

/// How far from a crossing's middle an Intersection still changes it, in
/// its widest road's widths (and a few units more): so it stays with its
/// junction when its roads are moved about. Where its road has several
/// crossings in reach, it changes the nearest.
const REACH_WIDTHS: f64 = 4.0;
const REACH_MORE: f64 = 6.0;

/// One Intersection's settings; `None` for each left Automatic.
#[derive(Clone, Debug, PartialEq)]
pub struct Intersection {
    pub id: InstanceId,
    /// The TerrainPath it's in.
    pub road: InstanceId,
    /// Where it is, seen from above (its `Position`'s X and Z).
    pub at: DVec2,
    pub crosswalks: Option<bool>,
    pub stop_lines: Option<bool>,
    pub turn_arrows: Option<bool>,
    pub control: Option<Control>,
    pub corner_radius: Option<f64>,
    pub main_road: Option<InstanceId>,
}

impl Intersection {
    /// The Intersection `id`, if it is one inside a TerrainPath.
    pub fn of(world: &World, id: InstanceId) -> Option<Intersection> {
        let instance = world.get(id)?;
        if instance.class() != ClassName::Intersection {
            return None;
        }
        let road = instance.parent()?;
        if world.get(road)?.class() != ClassName::TerrainPath {
            return None;
        }
        let at = match instance.property("Position") {
            Some(Value::Vector3(p)) => DVec2::new(f64::from(p.x), f64::from(p.z)),
            _ => DVec2::ZERO,
        };
        let item = |name: &str| match instance.property(name) {
            Some(Value::EnumItem(item)) => item.item.clone(),
            _ => String::new(),
        };
        let choice = |name: &str| match item(name).as_str() {
            "On" => Some(true),
            "Off" => Some(false),
            _ => None,
        };
        let control = match item("Control").as_str() {
            "None" => Some(Control::None),
            "Yield" => Some(Control::Yield),
            "Stop" => Some(Control::Stop),
            "AllWayStop" => Some(Control::AllWayStop),
            "Signals" => Some(Control::Signals),
            _ => None,
        };
        let corner_radius = match instance.property("CornerRadius") {
            Some(Value::Number(r)) if *r > 0.0 => Some(*r),
            _ => None,
        };
        let main_road = match instance.property("MainRoad") {
            Some(Value::Instance(Some(main))) => Some(*main),
            _ => None,
        };
        Some(Intersection {
            id,
            road,
            at,
            crosswalks: choice("Crosswalks"),
            stop_lines: choice("StopLines"),
            turn_arrows: choice("TurnArrows"),
            control,
            corner_radius,
            main_road,
        })
    }

    /// The Intersections inside the TerrainPath `road`.
    pub fn in_road(world: &World, road: InstanceId) -> Vec<Intersection> {
        world.get(road).map_or_else(Vec::new, |instance| {
            instance
                .children()
                .iter()
                .filter_map(|&child| Intersection::of(world, child))
                .collect()
        })
    }

    /// How far from the middle of a crossing whose widest road is
    /// `widest` wide an Intersection still changes it.
    pub fn reach(widest: f64) -> f64 {
        REACH_WIDTHS * widest + REACH_MORE
    }
}

/// A junction as the editor shows it: where it is, its roads, its
/// outline, and the Intersection that changes it, if one does.
#[derive(Clone, Debug, PartialEq)]
pub struct Junction {
    pub middle: DVec2,
    /// The height of the biggest road's line there.
    pub height: f32,
    pub roads: Vec<InstanceId>,
    /// The road that lays its middle (the biggest) and the one with the
    /// way (an Intersection's main road, else the biggest).
    pub biggest: InstanceId,
    pub priority: InstanceId,
    /// Round from +X towards +Z, seen from above.
    pub outline: Vec<DVec2>,
    pub intersection: Option<InstanceId>,
    /// Why it can't be laid as it should.
    pub problems: Vec<String>,
    /// Its rounded corners, one between each two neighbouring arms.
    pub corners: Vec<JunctionCorner>,
}

/// One of a junction's rounded corners, seen from above.
#[derive(Clone, Debug, PartialEq)]
pub struct JunctionCorner {
    /// Where the two roads' edges would meet without it.
    pub point: DVec2,
    /// The middle of its arc, nearest that point.
    pub arc_middle: DVec2,
    /// Its arc's centre and radius.
    pub center: DVec2,
    pub radius: f64,
}

impl JunctionCorner {
    /// The radius that puts the middle of its arc `reach` units in from
    /// its `point` (towards its centre), its edges staying where they are:
    /// a corner's centre stands `radius × k` from its point, so its arc's
    /// middle `radius × (k - 1)`.
    pub fn radius_for(&self, reach: f64) -> Option<f64> {
        let k = self.point.distance(self.center) / self.radius;
        (self.radius > 0.0 && k > 1.0 + 1e-6).then(|| reach.max(0.0) / (k - 1.0))
    }
}

/// Every junction of paved roads in the Workspace.
pub fn junctions(world: &World) -> Vec<Junction> {
    let all = crate::junctions::Paved::all(world, crate::roads::SPACING);
    let mut lines = std::collections::HashMap::new();
    let mut height = |road: &crate::junctions::Paved, along: f64| {
        let line = lines.entry(road.id).or_insert_with(|| {
            crate::paths::road_line(world, road.id, crate::roads::SPACING).unwrap_or_default()
        });
        crate::junctions::height_at(road, line, along)
    };
    let found = crate::crossings::crossings(&all, None, |minor, major, at| {
        if !minor.lifted && !major.lifted {
            return true;
        }
        let (Some(a), Some(b)) = (minor.near(at), major.near(at)) else {
            return false;
        };
        crate::elevation::meeting(height(minor, a.along), height(major, b.along)) > 0.5
    });
    found
        .into_iter()
        .map(|crossing| {
            let biggest = all.iter().find(|road| road.id == crossing.biggest);
            let y = biggest
                .and_then(|road| Some((road, road.near(crossing.middle)?)))
                .map_or(0.0, |(road, near)| height(road, near.along));
            Junction {
                middle: crossing.middle,
                height: y,
                roads: crossing.roads,
                biggest: crossing.biggest,
                priority: crossing.priority,
                outline: crossing.outline,
                intersection: crossing.intersection.map(|i| i.id),
                problems: crossing.problems.iter().map(ToString::to_string).collect(),
                corners: crossing
                    .corners
                    .iter()
                    .map(|c| {
                        let corner = &c.corner;
                        let toward = (corner.point - corner.center).normalize_or_zero();
                        JunctionCorner {
                            point: corner.point,
                            arc_middle: corner.center + toward * corner.radius,
                            center: corner.center,
                            radius: corner.radius,
                        }
                    })
                    .collect(),
            }
        })
        .collect()
}

/// The junction whose outline holds `at` (seen from above), if any.
pub fn junction_at(world: &World, at: DVec2) -> Option<Junction> {
    junctions(world)
        .into_iter()
        .find(|junction| inside(&junction.outline, at))
}

/// Whether `at` is inside the closed `outline` (even-odd).
fn inside(outline: &[DVec2], at: DVec2) -> bool {
    let n = outline.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        if (a.y > at.y) != (b.y > at.y) && at.x < a.x + (at.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}
