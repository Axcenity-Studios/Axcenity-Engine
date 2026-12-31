//! Shaping the ground to fit a route that's too steep (Paul, 2026-12-30:
//! the road and track tools "should allow for adjusting the terrain in the
//! process"). When a route worked out between two road ends
//! (`road_route.rs`) climbs steeper than its kind allows, its card offers
//! **Shape the ground to fit**, saying how deep the cut and how high the
//! bank would get. The heights come from the terrain's road profile
//! (`axcenity_terrain::profile`): as near the ground as the road may lie,
//! never steeper than its kind's climb, the earth cut from the high ground
//! and filled into the low, its crests and sags rounded. Its earthwork, a
//! strip as wide as the road with sloped sides back to the land, is shown
//! first (the route's strip on the new heights and a ground ghost); built,
//! it's written with the road, one undo step, and kept as ground the road
//! laid, so deleting the road gives it back.

use axcenity_procedural::paths::PathSettings;
use axcenity_render::glam::{Vec2, Vec3};
use axcenity_terrain::Placement;
use axcenity_terrain::grade::{self, GradePlan, Sides};
use axcenity_terrain::profile::{ProfileAsk, earthwork, profile};

use axcenity_locale::tr;

use super::*;
use crate::viewport::TerrainGhost;

/// A share under the kind's steepest the profile is asked for, so the road
/// laid on the shaped ground (its line read a little differently) still
/// comes in under it.
const STEEPEST_SHARE: f32 = 0.92;
/// Units past where the road reads the ground beside it (its level span,
/// falloff and `paths::GROUND_READ`) the strip is levelled, so the road
/// laid on the shaped ground reads the shaped heights.
const STRIP_MARGIN: f32 = 1.0;

/// The ground shaped for a route: what each terrain's grading changes,
/// the height each route point is laid at on it, the deepest cut and
/// highest bank (units), and its ghost.
#[derive(Clone, Debug)]
pub(super) struct RouteShaping {
    pub(super) plans: Vec<(InstanceId, GradePlan)>,
    pub(super) heights: Vec<f32>,
    pub(super) deepest_cut: f32,
    pub(super) highest_fill: f32,
    pub(super) ghost: TerrainGhost,
}

/// Why the ground can't be shaped to fit a route.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ShapeWhy {
    /// Its two ends lie too far apart in height for its length at the
    /// kind's climb: no ground between can help.
    EndsTooSteep,
    /// It runs off the terrain, or over more than one.
    NotOnOneTerrain,
    /// The cut or bank would go past the terrain's lowest or highest.
    PastTheTerrain,
}

impl ShapeWhy {
    pub(super) fn text(self) -> String {
        match self {
            ShapeWhy::EndsTooSteep => tr(
                "Shaping the ground can't fix this: its ends are too far apart in height for this kind of road.",
            ),
            ShapeWhy::NotOnOneTerrain => {
                tr("Shaping the ground can't fix this: the route leaves the terrain.")
            }
            ShapeWhy::PastTheTerrain => tr(
                "Shaping the ground can't fix this: it would dig or build past the terrain's lowest or highest.",
            ),
        }
        .to_owned()
    }
}

/// The part of `line` (the whole road's, as laid with the route) between
/// the route's two ends.
fn route_part(line: &[Vec3], from: Vec3, to: Vec3) -> Vec<Vec3> {
    let flat = |v: Vec3| Vec2::new(v.x, v.z);
    let nearest = |at: Vec3| {
        line.iter()
            .enumerate()
            .min_by(|a, b| {
                flat(*a.1)
                    .distance(flat(at))
                    .total_cmp(&flat(*b.1).distance(flat(at)))
            })
            .map(|(i, _)| i)
    };
    let (Some(a), Some(b)) = (nearest(from), nearest(to)) else {
        return Vec::new();
    };
    let mut part = line[a.min(b)..=a.max(b)].to_vec();
    if a > b {
        part.reverse();
    }
    part
}

/// The ground shaped to fit the route `points` (laid in `line`, the whole
/// road's) from `ends`, for a road of `settings` climbing at most
/// `steepest`: see the module.
pub(super) fn shaping_for(
    world: &World,
    ends: &super::road_route::RouteEnds,
    points: &[(Vec3, bool, f32)],
    line: &[Vec3],
    settings: &PathSettings,
    steepest: f32,
) -> Result<RouteShaping, ShapeWhy> {
    let flat = |v: Vec3| Vec2::new(v.x, v.z);
    let part = route_part(line, ends.at, ends.theirs);
    if part.len() < 2 {
        return Err(ShapeWhy::NotOnOneTerrain);
    }
    // The one terrain under the whole route.
    let terrains = world.all_below(world.workspace(), |class| class == ClassName::Terrain);
    let under = |id: InstanceId, p: Vec3| -> bool {
        let (Some(data), Some(placement)) =
            (world.terrain(id), world.get(id).and_then(Placement::of))
        else {
            return false;
        };
        placement.ground_y(data, p.x, p.z).is_some()
    };
    let terrain = terrains
        .into_iter()
        .find(|&id| part.iter().all(|&p| under(id, p)))
        .ok_or(ShapeWhy::NotOnOneTerrain)?;
    let data = world.terrain(terrain).ok_or(ShapeWhy::NotOnOneTerrain)?;
    let placement = world
        .get(terrain)
        .and_then(Placement::of)
        .ok_or(ShapeWhy::NotOnOneTerrain)?;
    let length: f32 = part
        .windows(2)
        .map(|w| flat(w[0]).distance(flat(w[1])))
        .sum();
    let ask = ProfileAsk {
        line: part.iter().map(|&p| flat(p)).collect(),
        steepest: steepest * STEEPEST_SHARE,
        fixed: vec![(0.0, ends.at.y), (length, ends.theirs.y)],
        smoothest: 0.0,
    };
    let shaped = profile(data, &placement, &ask);
    if shaped.heights.is_empty() {
        return Err(ShapeWhy::NotOnOneTerrain);
    }
    if !shaped.within(steepest) {
        return Err(ShapeWhy::EndsTooSteep);
    }
    let width = 2.0
        * (settings.level_span()
            + settings.falloff
            + axcenity_procedural::paths::GROUND_READ
            + STRIP_MARGIN);
    let sides = Sides::default();
    let plan = earthwork(data, &placement, &shaped, width, sides);
    if plan.out_of_range > 0 {
        return Err(ShapeWhy::PastTheTerrain);
    }
    // Each route point's height: the profile's at the station nearest it.
    let stations = shaped.stations();
    let heights = points
        .iter()
        .map(|(at, ..)| {
            stations
                .iter()
                .min_by(|a, b| {
                    flat(**a)
                        .distance(flat(*at))
                        .total_cmp(&flat(**b).distance(flat(*at)))
                })
                .map_or(at.y, |s| s.y)
        })
        .collect();
    // The ghost: the levelled strip's outline at its heights, and where
    // its sides meet the land, dashed.
    let half = width / 2.0;
    let side = |sign: f32| -> Vec<Vec3> {
        stations
            .windows(2)
            .map(|w| {
                let along = (flat(w[1]) - flat(w[0])).normalize_or_zero();
                let across = Vec3::new(-along.y, 0.0, along.x) * half * sign;
                w[0] + across + Vec3::Y * 0.08
            })
            .collect()
    };
    let mut outline = side(1.0);
    let mut back = side(-1.0);
    back.reverse();
    outline.extend(back);
    if let Some(&first) = outline.first() {
        outline.push(first);
    }
    let reach = super::terrain::grading::reach_line(
        &outline,
        &plan,
        sides.reach(&placement),
        data,
        &placement,
    );
    let ghost = TerrainGhost {
        outline,
        reach,
        points: Vec::new(),
        label: String::new(),
        fits: true,
        earth: Some((plan.cut, plan.fill)),
        convex: false,
    };
    Ok(RouteShaping {
        deepest_cut: plan.deepest_cut,
        highest_fill: plan.highest_fill,
        plans: vec![(terrain, plan)],
        heights,
        ghost,
    })
}

/// Writes `shaping`'s grading into `world`'s terrains, kept as ground a
/// road laid (`ground_back::keep_what_was`), so it's given back with the
/// road.
pub(super) fn write_shaping(world: &mut World, shaping: &RouteShaping) {
    for (terrain, plan) in &shaping.plans {
        let Some(before) = world.terrain(*terrain).cloned() else {
            continue;
        };
        let mut data = (*before).clone();
        grade::write(&mut data, plan);
        axcenity_procedural::ground_back::keep_what_was(&before, &mut data);
        world.set_terrain(*terrain, std::sync::Arc::new(data));
    }
}

/// A cut's depth or a bank's height (`units`) on the route's card: in
/// the unit chosen in Settings > Units, and in metres to a tenth while
/// that is world units, as a drawn road's length is said in metres.
pub(super) fn length_text(units: f32) -> String {
    use axcenity_core::units::{LengthUnit, UNITS_PER_METRE};
    match axcenity_editor_kit::lengths::shown() {
        LengthUnit::Units => axcenity_locale::tr_args(
            "{metres} m",
            &[("metres", &((f64::from(units) / UNITS_PER_METRE * 10.0).round() / 10.0))],
        ),
        _ => super::terrain::grading::length_label(units),
    }
}
