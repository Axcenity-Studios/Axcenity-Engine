//! Streets that a train stopped at a station would stand across.
//!
//! A train stopped at a platform with a level crossing under it, or just
//! past its end, closes the road for its whole stop. Some real places are
//! like that, so nothing forbids it, but the station tool and the Draw
//! Road tool both say so before the click, with the nearest place that
//! would leave the street clear (the coordinator, 2026-12-31, after the
//! walk found a 69 m train standing over a street 27 m from its station's
//! middle for its whole 40 s stop, and the editor saying nothing).

use axcenity_core::{ClassName, InstanceId, World};
use glam::{DVec2, DVec3, Vec3};

use super::{ROAD_SHALLOWEST, alongs, crosses, height_along, plan_of, road_top};
use crate::paths::{PathSettings, Surface, road_line};
use crate::rail::station::{RailLine, stations_on};
use crate::rail::{self, stock::CAR_SPACING};

/// Units past a stopped train's ends a road must be to be clear of it:
/// the room a level crossing keeps either side of its road for a train
/// on it.
pub const CLEAR_PAST: f64 = 3.0;

/// The streets trains stopped at a station would stand across, and where
/// along the railway the station's middle could go to leave them clear,
/// as [`stopped_trains_block`] finds them.
#[derive(Clone, Debug, PartialEq)]
pub struct Blocked {
    /// Each street's name, once each, in order along the railway.
    pub streets: Vec<String>,
    /// Units along the railway (as its platforms' `from` and `to`) for
    /// the station's middle nearest where it is that blocks none; none if
    /// nowhere on the railway does.
    pub clear_along: Option<f64>,
}

/// A road crossing a railway at the same level: which, where its middle
/// is along the railway, and how far either side of that along the
/// railway its surface reaches (units).
#[derive(Clone, Debug)]
struct RoadOver {
    name: String,
    along: f64,
    reach: f64,
}

/// Every road (anything but a track) in `world` crossing a railway (laid
/// as `rail`) at a level crossing.
fn roads_over(world: &World, rail: &RailLine) -> Vec<RoadOver> {
    let mut out = Vec::new();
    for id in world.all_below(world.workspace(), |class| class == ClassName::TerrainPath) {
        let Some(settings) = world.get(id).and_then(PathSettings::of) else {
            continue;
        };
        if matches!(settings.surface, Surface::Track | Surface::None) {
            continue;
        }
        let Some(line) = road_line(world, id, crate::roads::SPACING) else {
            continue;
        };
        out.extend(crossing(rail, street_name(world, id), &line, &settings));
    }
    out.sort_by(|a, b| a.along.total_cmp(&b.along));
    out
}

/// Where a road `name` laid along `line` (`settings`) crosses a railway
/// (laid as `rail`) at a level crossing: across it no shallower than
/// [`ROAD_SHALLOWEST`], within [`MEET_HEIGHT`](crate::elevation::MEET_HEIGHT)
/// of its rails' tops (where it comes to them).
fn crossing(
    rail: &RailLine,
    name: String,
    line: &[Vec3],
    settings: &PathSettings,
) -> Vec<RoadOver> {
    let theirs: Vec<Vec3> = rail.line.iter().map(|p| p.as_vec3()).collect();
    let top = rail::rail_top(&rail.path) as f32;
    let mut out = Vec::new();
    if line.len() < 2 {
        return out;
    }
    {
        let (plan, their_plan) = (plan_of(line), plan_of(&theirs));
        let (along, their_along) = (alongs(&plan), alongs(&their_plan));
        for cross in crosses(&plan, &their_plan) {
            let mine = height_along(line, &along, cross.along[0]) + road_top();
            let there = height_along(&theirs, &their_along, cross.along[1]) + top;
            let sin = cross.sin();
            if sin < ROAD_SHALLOWEST || (mine - there).abs() > crate::elevation::MEET_HEIGHT {
                continue;
            }
            let at = DVec3::new(cross.at.x, 0.0, cross.at.y);
            out.push(RoadOver {
                name: name.clone(),
                along: rail.nearest(at).0,
                reach: f64::from(settings.span()) / 2.0 / sin,
            });
        }
    }
    out
}

/// A road's name as people know it: its own name, or its Spline's when
/// it's only called after its class.
fn street_name(world: &World, id: InstanceId) -> String {
    let own = world
        .get(id)
        .map(|i| i.name().to_owned())
        .unwrap_or_default();
    if own != "TerrainPath" && !own.is_empty() {
        return own;
    }
    world
        .get(id)
        .and_then(|i| i.parent())
        .and_then(|spline| world.get(spline))
        .map(|s| s.name().to_owned())
        .filter(|n| n != "Spline")
        .unwrap_or(own)
}

/// Whether a train standing from `from` to `to` along a railway blocks
/// `road`: its surface within [`CLEAR_PAST`] of the train.
fn blocks(road: &RoadOver, (from, to): (f64, f64)) -> bool {
    road.along + road.reach + CLEAR_PAST > from && road.along - road.reach - CLEAR_PAST < to
}

/// Where trains stand at a station from `from` to `to` along a railway:
/// along its platforms, and for a train longer than them, `cars` long
/// about their middle.
fn standing((from, to): (f64, f64), cars: usize) -> (f64, f64) {
    let middle = (from + to) / 2.0;
    let half = ((to - from) / 2.0).max(cars as f64 * CAR_SPACING / 0.35 / 2.0);
    (middle - half, middle + half)
}

/// The streets that `cars`-car trains stopped at a station from `from` to
/// `to` along the railway `railway` (units, as its platforms' span) would
/// stand across, and the nearest middle for it that blocks none; `None`
/// when they'd block none. For the station tool, before the click: its
/// span is where the station would go.
pub fn stopped_trains_block(
    world: &World,
    railway: InstanceId,
    from: f64,
    to: f64,
    cars: usize,
) -> Option<Blocked> {
    let rail = RailLine::of(world, railway)?;
    let roads = roads_over(world, &rail);
    let span = standing((from.min(to), from.max(to)), cars);
    let mut streets: Vec<String> = Vec::new();
    for road in roads.iter().filter(|r| blocks(r, span)) {
        if !streets.contains(&road.name) {
            streets.push(road.name.clone());
        }
    }
    if streets.is_empty() {
        return None;
    }
    let half = (span.1 - span.0) / 2.0;
    let middle = (span.0 + span.1) / 2.0;
    let length = rail.length();
    let clear_along = roads
        .iter()
        .flat_map(|r| {
            let past = r.reach + CLEAR_PAST + half + 0.01;
            [r.along - past, r.along + past]
        })
        .filter(|&m| m >= half && m <= length - half)
        .filter(|&m| !roads.iter().any(|r| blocks(r, (m - half, m + half))))
        .min_by(|a, b| (a - middle).abs().total_cmp(&(b - middle).abs()));
    Some(Blocked {
        streets,
        clear_along,
    })
}

/// Where a road being drawn would cross a railway under trains stopped
/// at a station, as [`trains_stop_across`] finds it.
#[derive(Clone, Debug, PartialEq)]
pub struct StopsAcross {
    /// The station's name.
    pub station: String,
    /// Where the drawn line crosses the railway (units, seen from above).
    pub at: Vec3,
    /// How far to move the crossing, seen from above along the railway,
    /// to the nearest place clear of every station's stopped trains; none
    /// if there's no such place on the railway.
    pub clear_by: Option<Vec3>,
}

/// Whether the road being drawn along `drawn` (`settings`; `skip` the
/// path being redrawn, if any) would cross a railway at a level crossing
/// where trains stopped at a station would stand across it: along a
/// station's platforms, or within a stopped train of their middle for a
/// line whose trains are longer than them, and [`CLEAR_PAST`] either
/// side. The first such crossing along the drawn line, for the Draw Road
/// tool to say before the click.
pub fn trains_stop_across(
    world: &World,
    drawn: &[Vec3],
    settings: &PathSettings,
    skip: Option<InstanceId>,
) -> Option<StopsAcross> {
    if drawn.len() < 2 || matches!(settings.surface, Surface::Track | Surface::None) {
        return None;
    }
    let mut lines: Option<Vec<(InstanceId, f64, usize)>> = None;
    let mut found: Vec<(f64, StopsAcross)> = Vec::new();
    let plan = plan_of(drawn);
    let drawn_along = alongs(&plan);
    for railway in rail::station::railways(world) {
        if Some(railway) == skip {
            continue;
        }
        let Some(rail) = RailLine::of(world, railway) else {
            continue;
        };
        let mine = crossing(&rail, String::new(), drawn, settings);
        if mine.is_empty() {
            continue;
        }
        // Where its stations' stopped trains stand, each with its name.
        let lines = lines.get_or_insert_with(|| line_stops(world));
        let stands: Vec<((f64, f64), String)> = stations_on(world, railway)
            .into_iter()
            .map(|station| {
                let cars = lines
                    .iter()
                    .filter(|(id, along, _)| {
                        *id == railway && *along >= station.from && *along <= station.to
                    })
                    .map(|&(_, _, cars)| cars)
                    .max()
                    .unwrap_or(0);
                (standing((station.from, station.to), cars), station.name)
            })
            .collect();
        if stands.is_empty() {
            continue;
        }
        for road in &mine {
            let Some((_, station)) = stands.iter().find(|(span, _)| blocks(road, *span)) else {
                continue;
            };
            let at = crate::transit::route::point_at(&rail.line, &rail.alongs, road.along);
            let length = rail.length();
            let to = stands
                .iter()
                .flat_map(|((from, to), _)| {
                    let past = road.reach + CLEAR_PAST + 0.01;
                    [from - past, to + past]
                })
                .filter(|&a| a >= 0.0 && a <= length)
                .filter(|&a| {
                    let moved = RoadOver {
                        along: a,
                        ..road.clone()
                    };
                    !stands.iter().any(|(span, _)| blocks(&moved, *span))
                })
                .min_by(|a, b| (a - road.along).abs().total_cmp(&(b - road.along).abs()));
            let clear_by = to.map(|a| {
                let there = crate::transit::route::point_at(&rail.line, &rail.alongs, a);
                DVec3::new(there.x - at.x, 0.0, there.z - at.z).as_vec3()
            });
            let on_drawn = along_drawn(&plan, &drawn_along, DVec2::new(at.x, at.z));
            found.push((
                on_drawn,
                StopsAcross {
                    station: station.clone(),
                    at: Vec3::new(
                        at.x as f32,
                        height_along(drawn, &drawn_along, on_drawn),
                        at.z as f32,
                    ),
                    clear_by,
                },
            ));
        }
    }
    found
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, s)| s)
}

/// How far along the drawn line (`plan`, by its `along`) the point
/// nearest `at` is.
fn along_drawn(plan: &[DVec2], along: &[f64], at: DVec2) -> f64 {
    let mut best = (f64::MAX, 0.0);
    for (k, pair) in plan.windows(2).enumerate() {
        let d = pair[1] - pair[0];
        let t = ((at - pair[0]).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
        let away = (pair[0] + d * t).distance(at);
        if away < best.0 {
            best = (away, along[k] + (along[k + 1] - along[k]) * t);
        }
    }
    best.1
}

/// Each rail line's stops on railways: the railway, where its trains'
/// middle stops along it, and how many cars they have.
fn line_stops(world: &World) -> Vec<(InstanceId, f64, usize)> {
    let railways = crate::transit::railways(world);
    let mut out = Vec::new();
    for line in world.all_below(world.workspace(), |class| class == ClassName::TransitLine) {
        let Some(settings) = crate::transit::LineSettings::of(world, line) else {
            continue;
        };
        if !settings.mode.on_rails() {
            continue;
        }
        for stop in crate::transit::line_route(world, line).stops {
            let Some(on) = stop.on else {
                continue;
            };
            let Some((id, piece, _)) = railways.get(on.railway) else {
                continue;
            };
            let alongs = crate::transit::route::alongs_of(&piece.line);
            let p = crate::transit::route::point_at(&piece.line, &alongs, on.along);
            let Some(rail) = RailLine::of(world, *id) else {
                continue;
            };
            out.push((*id, rail.nearest(p).0, settings.cars));
        }
    }
    out
}

#[cfg(test)]
#[path = "stopped_tests.rs"]
mod tests;
