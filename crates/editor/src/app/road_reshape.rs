//! Reshaping a road by dragging one of its points keeps to what can be
//! built (Paul, 2026-12-25: "The road tools should have strict adherence
//! and not make crazy or invalid shapes"). While the point is dragged the
//! road's strip shows as it will be built, blue, or red with the reason
//! (`viewport/road.rs` `Reshaping`), by the shape check every road tool
//! shares (`procedural::road_shape`), and the climb of the legs either
//! side of the point, as the Draw Road tool limits each leg's. Let go while
//! red, the point stops at the farthest place on its way the road still
//! fits (`road_ground.rs` `end_road_drag`).
//!
//! A bend too tight spreads along the road first ([`ReshapeCheck::spread`],
//! the coordinator's 2026-12-29 brief: pulled sideways, the road follows the
//! mouse and the bend spreads out to stay wide enough): the curve rounds out
//! farther either side of the point and its neighbours (their `Smoothing`),
//! and a neighbour at the start of a straight stretch slides along it, so
//! the bend has room. Points at the road's ends or where another road meets
//! it stay where they are. Only when no spread fits does the point stop.

use axcenity_core::spline::{ControlPoint, SplineCurve};
use axcenity_procedural::paths::PathSettings;
use axcenity_procedural::road_shape::{self, OtherRoad, ShapeLimits};
use axcenity_render::glam::Vec3;

use super::*;
use crate::viewport::road::{self, Blocked, Reshaping};

/// Units apart the line is read at while dragging.
const SPACING: f32 = 1.0;
/// How a bend too tight spreads, tried in turn until one fits: the
/// dragged point's `Smoothing`, then its neighbours'. Each is at least
/// what the point had.
const SPREADS: &[(f32, f32)] = &[
    (1.0, 1.0),
    (1.25, 1.25),
    (1.5, 1.25),
    (1.5, 1.5),
    (1.25, 2.0),
    (1.5, 2.0),
    (1.5, 2.5),
];
/// Units a neighbour slides along its straight at a time, while spreading.
const SLIDE_STEP: f32 = 1.0;
/// Units over a road's least bend a spread keeps to, so the road's own
/// check (on its line read along the ground) agrees with it.
const SPREAD_MARGIN: f32 = 0.25;

/// The tightest bend (radius, units) of the curve through `controls`,
/// flat, read as the shared shape check reads a road's line: across a few
/// units of it.
fn tightest(controls: &[ControlPoint], closed: bool) -> f32 {
    let Some(curve) = SplineCurve::new(controls, closed) else {
        return f32::INFINITY;
    };
    let line: Vec<Vec3> = curve
        .polyline(SPACING)
        .into_iter()
        .map(|p| Vec3::new(p.x, p.y, p.z))
        .collect();
    road_shape::tightest_bend(&line)
}

/// What a road being reshaped must keep to, read once as its point is
/// pressed: its own limits and the other roads' lines, which the drag
/// doesn't change.
pub(super) struct ReshapeCheck {
    path: InstanceId,
    limits: ShapeLimits,
    others: Vec<(Vec<Vec3>, f32)>,
}

impl ReshapeCheck {
    /// The check for the road `path`, among the other roads in `world`.
    pub(super) fn of(world: &World, path: InstanceId) -> Option<Self> {
        let instance = world.get(path)?;
        let settings = PathSettings::of(instance)?;
        let steepest = axcenity_procedural::PathPreset::of(instance)
            .map_or(f32::INFINITY, super::road_panel::steepest);
        let others = world
            .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
            .into_iter()
            .filter(|&other| other != path)
            .filter_map(|other| {
                let half = PathSettings::of(world.get(other)?)?.span();
                let line = axcenity_procedural::paths::road_line(world, other, SPACING * 2.0)?;
                Some((line, half))
            })
            .collect();
        Some(Self {
            path,
            limits: ShapeLimits {
                steepest,
                half: settings.span(),
            },
            others,
        })
    }

    /// Why the road as `world` has it now can't be built, by the shared
    /// shape check, if it can't (its climb is left to its legs' checks).
    pub(super) fn problem(&self, world: &World) -> Option<Blocked> {
        let line = axcenity_procedural::paths::road_line(world, self.path, SPACING)?;
        let others: Vec<OtherRoad> = self
            .others
            .iter()
            .map(|(line, half)| OtherRoad { line, half: *half })
            .collect();
        road_shape::check(&line, &self.limits, &others)
            .into_iter()
            .find(|problem| !matches!(problem.reason, road_shape::ShapeReason::Steep { .. }))
            .map(|problem| Blocked::of_shape(problem.reason))
    }

    /// Why the road as `world` has it now can't be built, its climb
    /// counted too (a route worked out whole, `road_route.rs`).
    pub(super) fn problem_with_climb(&self, world: &World) -> Option<Blocked> {
        let line = axcenity_procedural::paths::road_line(world, self.path, SPACING)?;
        let others: Vec<OtherRoad> = self
            .others
            .iter()
            .map(|(line, half)| OtherRoad { line, half: *half })
            .collect();
        road_shape::check(&line, &self.limits, &others)
            .into_iter()
            .next()
            .map(|problem| Blocked::of_shape(problem.reason))
    }

    /// The road as `world` has it now, with `point` (one of its Spline's
    /// points) where it's been dragged, its bend spread along the road
    /// where it would be too tight: the curve either side of the point and
    /// its neighbours rounds out farther, and a neighbour at the start of a
    /// straight stretch slides along it, as little of both as fits. Each
    /// call starts from the neighbours as `before` (the world the drag was
    /// pressed in) has them, so pulled back, the spread shrinks again.
    /// `world` is left with the spread that fits, or none when nothing
    /// does (then the line is red with why).
    pub(super) fn spread(
        &self,
        before: &World,
        world: &mut World,
        point: InstanceId,
    ) -> Option<Reshaping> {
        let spline = crate::splines::spline_of(world, point)?;
        let points = crate::splines::points(world, spline);
        let index = points.iter().position(|&p| p == point)?;
        let n = points.len();
        let neighbours: Vec<usize> = [index.checked_sub(1), (index + 1 < n).then_some(index + 1)]
            .into_iter()
            .flatten()
            .collect();
        // As pressed: the neighbours where they were, nobody smoothed more.
        let smoothing = |world: &World, id: InstanceId| {
            world
                .get(id)
                .and_then(|p| p.property("Smoothing"))
                .and_then(Value::as_number)
                .unwrap_or(1.0) as f32
        };
        let was: Vec<(InstanceId, f32)> = std::iter::once(index)
            .chain(neighbours.iter().copied())
            .map(|i| (points[i], smoothing(before, points[i])))
            .collect();
        for &(id, k) in &was {
            if (smoothing(world, id) - k).abs() > 1e-4 {
                let _ = world.set_property(id, "Smoothing", Value::Number(f64::from(k)));
            }
        }
        for &i in &neighbours {
            if let Some(at) = before
                .get(points[i])
                .and_then(|p| p.property("Position"))
                .cloned()
            {
                let _ = world.set_property(points[i], "Position", at);
            }
        }
        let plain = self.reshaping(world, point)?;
        if !matches!(plain.blocked, Some(Blocked::Tight { .. })) {
            return Some(plain);
        }
        let closed = world
            .get(spline)
            .is_some_and(|s| s.property("Closed") == Some(&Value::Bool(true)));
        let mut controls: Vec<ControlPoint> = points
            .iter()
            .filter_map(|&id| ControlPoint::of(world, id))
            .collect();
        if controls.len() != n {
            return Some(plain);
        }
        // A neighbour may slide along a straight stretch on its far side,
        // up to half of it, unless it's where another road meets this one.
        let slides: Vec<(usize, Vector3, f32)> = neighbours
            .iter()
            .filter_map(|&j| {
                let beyond = if j > index {
                    (j + 1 < n && controls[j].straight).then(|| j + 1)
                } else {
                    (j >= 1 && controls[j - 1].straight).then(|| j - 1)
                }?;
                let (from, to) = (controls[j].position, controls[beyond].position);
                let way = Vec3::new(to.x - from.x, to.y - from.y, to.z - from.z);
                let long = way.length();
                let at = Vec3::new(from.x, from.y, from.z);
                let met = self.others.iter().any(|(line, half)| {
                    line.iter()
                        .any(|p| p.distance(at) < half + self.limits.half)
                });
                (long > 1.0 && !met).then(|| {
                    let way = way / long;
                    (j, Vector3::new(way.x, way.y, way.z), long / 2.0)
                })
            })
            .collect();
        let least = self.limits.least_radius() + SPREAD_MARGIN;
        let most_slide = slides.iter().map(|s| s.2).fold(0.0_f32, f32::max);
        let base = controls.clone();
        let mut found = None;
        let mut slide = 0.0_f32;
        'search: while slide <= most_slide + 1e-3 {
            for &(own, beside) in SPREADS {
                controls.clone_from(&base);
                let index_k = base[index].smoothing.max(own);
                controls[index].smoothing = index_k;
                for &j in &neighbours {
                    controls[j].smoothing = base[j].smoothing.max(beside);
                }
                for &(j, way, most) in &slides {
                    let by = slide.min(most);
                    let p = base[j].position;
                    controls[j].position =
                        Vector3::new(p.x + way.x * by, p.y + way.y * by, p.z + way.z * by);
                }
                if tightest(&controls, closed) >= least {
                    found = Some(controls.clone());
                    break 'search;
                }
            }
            if slides.is_empty() {
                break;
            }
            slide += SLIDE_STEP;
        }
        let Some(spread) = found else {
            return Some(plain);
        };
        for i in std::iter::once(index).chain(neighbours.iter().copied()) {
            if (spread[i].smoothing - base[i].smoothing).abs() > 1e-4 {
                let k = (spread[i].smoothing * 100.0).round() / 100.0;
                let _ = world.set_property(points[i], "Smoothing", Value::Number(f64::from(k)));
            }
            if i != index && spread[i].position != base[i].position {
                let p = spread[i].position;
                let tidy = |v: f32| (v * 1000.0).round() / 1000.0 + 0.0;
                let _ = world.set_property(
                    points[i],
                    "Position",
                    Value::Vector3(Vector3::new(tidy(p.x), tidy(p.y), tidy(p.z))),
                );
            }
        }
        let spread = self.reshaping(world, point)?;
        if spread.blocked.is_some() {
            // Fits as a curve but not as the road (it runs into another, or
            // climbs too steeply): as pressed, red with why.
            for &(id, k) in &was {
                let _ = world.set_property(id, "Smoothing", Value::Number(f64::from(k)));
            }
            for &i in &neighbours {
                if let Some(at) = before
                    .get(points[i])
                    .and_then(|p| p.property("Position"))
                    .cloned()
                {
                    let _ = world.set_property(points[i], "Position", at);
                }
            }
            return self.reshaping(world, point);
        }
        Some(spread)
    }

    /// The road as `world` has it now, with `point` (one of its Spline's
    /// points) where it's been dragged: its line and why it can't be
    /// built so, if it can't.
    pub(super) fn reshaping(&self, world: &World, point: InstanceId) -> Option<Reshaping> {
        let line = axcenity_procedural::paths::road_line(world, self.path, SPACING)?;
        let at = |id: InstanceId| {
            let p = world.get(id)?.property("Position")?.as_vector3()?;
            Some(Vec3::new(p.x, p.y, p.z))
        };
        let here = at(point)?;
        let others: Vec<OtherRoad> = self
            .others
            .iter()
            .map(|(line, half)| OtherRoad { line, half: *half })
            .collect();
        // The legs either side climb no more than its kind allows, as
        // the Draw Road tool's legs; the rest by the shared check, which
        // reads the line's own climb too finely for ground with bumps.
        let spline = crate::splines::spline_of(world, point)?;
        let points = crate::splines::points(world, spline);
        let index = points.iter().position(|&p| p == point)?;
        let neighbours = [index.checked_sub(1), Some(index + 1)];
        let steep = neighbours
            .into_iter()
            .flatten()
            .filter_map(|i| at(*points.get(i)?))
            .map(|other| road::slope(here, other))
            .find(|slope| slope.abs() > self.limits.steepest + 1e-4)
            .map(|slope| Blocked::Steep {
                slope,
                most: self.limits.steepest,
            });
        let blocked = steep.or_else(|| {
            road_shape::check(&line, &self.limits, &others)
                .into_iter()
                .find(|problem| !matches!(problem.reason, road_shape::ShapeReason::Steep { .. }))
                .map(|problem| Blocked::of_shape(problem.reason))
        });
        Some(Reshaping {
            line,
            half: self.limits.half,
            point: here,
            blocked,
        })
    }
}
