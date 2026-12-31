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
pub(super) fn route_part(line: &[Vec3], from: Vec3, to: Vec3) -> Vec<Vec3> {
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

/// The ground shaped to fit a road of `settings` along `part` (its line
/// seen from above, at any spacing), climbing at most `steepest`: from
/// `ends_y.0` at its start, and to `ends_y.1` at its end when that's
/// kept too (a route between two roads; a leg being drawn lets its far
/// end go down into a cut or up onto a bank). `points` are the road's
/// points along it, each given the shaped height nearest it. See the
/// module.
pub(super) fn shaping_for(
    world: &World,
    part: &[Vec3],
    ends_y: (f32, Option<f32>),
    points: &[Vec3],
    settings: &PathSettings,
    steepest: f32,
) -> Result<RouteShaping, ShapeWhy> {
    let flat = |v: Vec3| Vec2::new(v.x, v.z);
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
        fixed: std::iter::once((0.0, ends_y.0))
            .chain(ends_y.1.map(|end| (length, end)))
            .collect(),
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
        .map(|at| {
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
    write_shaping_in(world, shaping, Some);
}

/// [`write_shaping`] into a copy of the world, each terrain the one
/// `copy_of` names for it.
pub(super) fn write_shaping_in(
    world: &mut World,
    shaping: &RouteShaping,
    copy_of: impl Fn(InstanceId) -> Option<InstanceId>,
) {
    for (terrain, plan) in &shaping.plans {
        let Some(terrain) = copy_of(*terrain) else {
            continue;
        };
        let Some(before) = world.terrain(terrain).cloned() else {
            continue;
        };
        let mut data = (*before).clone();
        grade::write(&mut data, plan);
        axcenity_procedural::ground_back::keep_what_was(&before, &mut data);
        world.set_terrain(terrain, std::sync::Arc::new(data));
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
            &[(
                "metres",
                &((f64::from(units) / UNITS_PER_METRE * 10.0).round() / 10.0),
            )],
        ),
        _ => super::terrain::grading::length_label(units),
    }
}

/// Ground shaped so a leg too steep to draw on the ground as it is fits
/// (Paul, 2026-12-30: drawing roads and tracks "should allow for adjusting
/// the terrain in the process"). While the leg to the mouse is too steep,
/// the editor works out the ground shaped for it, its far end free to go
/// down into a cut or up onto a bank: the card says how deep and how high,
/// and a click places the point at its height there
/// (`viewport::road::LegShape`). Laid, the shaped ground goes in with the
/// road, the same undo step.
#[derive(Default)]
pub(super) struct LegShaping {
    /// For the leg to the mouse now.
    offered: Option<(LegShape, RouteShaping)>,
    /// For legs clicked but not laid yet (drawing not laid as it goes).
    placed: Vec<(LegShape, RouteShaping)>,
}

use crate::viewport::road::{Blocked, LegShape};

impl EditorApp {
    /// Each frame while drawing a road or track: the ground shaped for
    /// the leg to the mouse, when it's too steep and on the ground.
    pub(super) fn update_leg_shaping(&mut self) {
        let tool = &self.viewport.road_tool;
        // A point clicked with the ground shaped for it: kept till it's laid.
        if let Some((shape, _)) = &self.leg_shaping.offered
            && tool.points.len() >= 2
            && shape.is_for(
                tool.points[tool.points.len() - 2],
                tool.points[tool.points.len() - 1],
            )
            && let Some(offered) = self.leg_shaping.offered.take()
        {
            self.leg_shaping.placed.push(offered);
        }
        if tool.points.is_empty() {
            self.leg_shaping.placed.clear();
        }
        let on_ground = self.road_draw.elevation == axcenity_core::spline::Elevation::Automatic
            && self.road_draw.raise == 0.0;
        let leg = match (self.road_tool, tool.points.last(), tool.hover, tool.blocked) {
            (Some(preset), Some(&last), Some(hover), Some(Blocked::Steep { .. }))
                if on_ground && self.hedge_tool.is_none() && tool.bend.is_none() =>
            {
                Some((preset, last, hover))
            }
            _ => None,
        };
        let Some((preset, last, hover)) = leg else {
            self.leg_shaping.offered = None;
            return;
        };
        if self
            .leg_shaping
            .offered
            .as_ref()
            .is_some_and(|(shape, _)| shape.is_for(last, hover))
        {
            return;
        }
        self.leg_shaping.offered = self.shape_leg(preset, last, hover);
    }

    /// The ground shaped for a `preset` road's leg from `last` to `hover`.
    fn shape_leg(
        &self,
        preset: axcenity_procedural::PathPreset,
        last: Vec3,
        hover: Vec3,
    ) -> Option<(LegShape, RouteShaping)> {
        let mut scratch = World::new();
        let path = scratch.create(ClassName::TerrainPath).ok()?;
        for (name, value) in self.new_road_properties(preset) {
            let _ = scratch.set_property(path, name, value);
        }
        let settings = PathSettings::of(scratch.get(path)?)?;
        let steepest = self.road_options.limits().steepest;
        let shaping = shaping_for(
            &self.world,
            &[last, hover],
            (last.y, None),
            &[last, hover],
            &settings,
            steepest,
        )
        .ok()?;
        let end_y = *shaping.heights.last()?;
        let words = axcenity_locale::tr_args(
            "Click to shape the ground to fit: it cuts up to {cut} deep and banks up to {bank} high.",
            &[
                ("cut", &length_text(shaping.deepest_cut)),
                ("bank", &length_text(shaping.highest_fill)),
            ],
        );
        let shape = LegShape {
            from: last,
            to: hover,
            end_y,
            words,
        };
        Some((shape, shaping))
    }

    /// The ground shaped for legs of `points` (a road being laid as it's
    /// drawn), written into the world: called inside that road's undo
    /// step. Each is let go once written.
    pub(super) fn write_leg_shaping(&mut self, points: &[Vec3]) {
        let placed = std::mem::take(&mut self.leg_shaping.placed);
        let offered = self.leg_shaping.offered.take();
        for (shape, shaping) in placed.iter().chain(&offered) {
            if points.windows(2).any(|leg| shape.is_for(leg[0], leg[1])) {
                write_shaping(&mut self.world, shaping);
            }
        }
    }

    /// The shaped ground for the legs being drawn, in the ghost's copy of
    /// the world, so the road ghost lies on it.
    pub(super) fn shape_leg_ghost(&self, scratch: &mut crate::viewport::ghost::Scratch) {
        let offered = self
            .leg_shaping
            .offered
            .iter()
            .filter(|_| self.viewport.road_tool.shapes.is_some());
        for (_, shaping) in self.leg_shaping.placed.iter().chain(offered) {
            let copies: Vec<(InstanceId, Option<InstanceId>)> = shaping
                .plans
                .iter()
                .map(|(terrain, _)| (*terrain, scratch.copy_of(*terrain)))
                .collect();
            write_shaping_in(&mut scratch.world, shaping, |terrain| {
                copies
                    .iter()
                    .find(|(real, _)| *real == terrain)
                    .and_then(|(_, copy)| *copy)
            });
        }
    }
}

impl LegShaping {
    /// The shaped ground the Draw Road tool's card offers, for the
    /// viewport.
    pub(super) fn offered(&self) -> Option<&LegShape> {
        self.offered.as_ref().map(|(shape, _)| shape)
    }

    /// The earthwork of the leg to the mouse, as a ground ghost.
    pub(super) fn ghost(&self) -> Option<&TerrainGhost> {
        self.offered.as_ref().map(|(_, shaping)| &shaping.ghost)
    }
}
