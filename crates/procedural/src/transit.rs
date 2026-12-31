//! Metro, train and bus lines (`TransitLine`) and their stops
//! (`TransitStop`, the line's children in the order it calls at them).
//!
//! A rail line's route is found along the railways (TerrainPaths with a
//! Track surface) that join one stop to the next ([`route`]); each stop is
//! the station it names, or the one nearest where it was put. A bus line's
//! comes along roads (stage L4). In a game a line's own trains run its
//! route from the clock every device shares, so nobody places them.
//!
//! Every name, colour and badge is the developer's own; the defaults are
//! made up.

pub mod announce;
pub(crate) mod buses;
pub mod road_route;
pub mod route;
pub(crate) mod service;
pub(crate) mod signs;
pub(crate) mod stops;
pub mod timetable;

use std::collections::HashMap;

use axcenity_core::{ClassName, Color3, EnumItem, InstanceId, Value, World};
use glam::{DVec3, Vec3};

use crate::paths::{PathSettings, Surface, road_line};
use road_route::RoadPiece;
use route::{Gap, RailPiece, Route, StopOn};

/// How far from a railway's track a stop may be put and still be at its
/// station, units (about 25 m).
pub const STOP_REACH: f64 = 25.0 / 0.35;

/// Units in `metres`.
const fn u(metres: f64) -> f64 {
    metres / 0.35
}

/// How far past the road's edge a bus stop stands, on the pavement.
const KERB_OUT: f64 = u(1.0);

/// How much further along the road a stop's other side is put, so the
/// two buses don't stand side by side.
const ACROSS_ALONG: f64 = u(20.0);

/// What runs a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Metro,
    Train,
    Bus,
}

impl Mode {
    pub const NAMES: [&'static str; 3] = ["Metro", "Train", "Bus"];

    pub fn from_name(name: &str) -> Mode {
        match name {
            "Train" => Mode::Train,
            "Bus" => Mode::Bus,
            _ => Mode::Metro,
        }
    }

    pub fn name(self) -> &'static str {
        Mode::NAMES[self as usize]
    }

    /// Whether it runs on railways.
    pub fn on_rails(self) -> bool {
        self != Mode::Bus
    }
}

/// A line's settings, read from its TransitLine.
#[derive(Clone, Debug, PartialEq)]
pub struct LineSettings {
    pub name: String,
    pub color: Color3,
    pub mode: Mode,
    pub badge: String,
    /// Minutes between one train or bus and the next.
    pub every: f64,
    pub looped: bool,
    pub cars: usize,
    pub speed_kmh: f64,
    pub stop_secs: f64,
}

impl LineSettings {
    pub fn of(world: &World, line: InstanceId) -> Option<LineSettings> {
        let instance = world.get(line)?;
        if instance.class() != ClassName::TransitLine {
            return None;
        }
        let text = |name| match instance.property(name) {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        let number = |name, default: f64| {
            instance
                .property(name)
                .and_then(Value::as_number)
                .filter(|n| n.is_finite())
                .unwrap_or(default)
        };
        let item = |name| match instance.property(name) {
            Some(Value::EnumItem(EnumItem { item, .. })) => item.clone(),
            _ => String::new(),
        };
        Some(LineSettings {
            name: text("LineName"),
            color: match instance.property("LineColor") {
                Some(Value::Color3(c)) => *c,
                _ => Color3::new(0.78, 0.45, 0.2),
            },
            mode: Mode::from_name(&item("Mode")),
            badge: text("Badge"),
            every: number("Every", 6.0).clamp(1.0, 120.0),
            looped: item("Ends") == "Loop",
            cars: number("Cars", 6.0).round().clamp(1.0, 8.0) as usize,
            speed_kmh: number("Speed", 90.0).clamp(5.0, 300.0),
            stop_secs: number("StopTime", 20.0).clamp(0.0, 600.0),
        })
    }
}

/// A line's stops (its TransitStop children) in order.
pub fn stops_of(world: &World, line: InstanceId) -> Vec<InstanceId> {
    world.get(line).map_or_else(Vec::new, |instance| {
        instance
            .children()
            .iter()
            .copied()
            .filter(|&c| {
                world
                    .get(c)
                    .is_some_and(|i| i.class() == ClassName::TransitStop)
            })
            .collect()
    })
}

/// The railways in `world` (TerrainPaths with a Track surface), with the
/// pieces a route is found over.
pub fn railways(world: &World) -> Vec<(InstanceId, RailPiece, PathSettings)> {
    world
        .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
        .into_iter()
        .filter_map(|id| {
            let path = world.get(id).and_then(PathSettings::of)?;
            if path.surface != Surface::Track {
                return None;
            }
            let line: Vec<DVec3> = road_line(world, id, crate::roads::SPACING)?
                .into_iter()
                .map(Vec3::as_dvec3)
                .collect();
            if line.len() < 2 {
                return None;
            }
            let piece = RailPiece {
                tilts: crate::rail::line_tilts(&path, &line),
                line,
                middles: crate::rail::track_middles(&path),
                rail_top: crate::rail::rail_top(&path),
            };
            Some((id, piece, path))
        })
        .collect()
}

/// Where every line's trains cross over between a railway's tracks, by
/// railway (its TerrainPath), each once however many lines use it: the
/// railways lay those crossovers' rails ([`crate::rail::crossovers`]).
pub fn crossovers(world: &World) -> HashMap<InstanceId, Vec<crate::rail::crossovers::Crossover>> {
    let mut out: HashMap<InstanceId, Vec<crate::rail::crossovers::Crossover>> = HashMap::new();
    let lines = world.all_below(world.workspace(), |class| class == ClassName::TransitLine);
    if lines.is_empty() {
        return out;
    }
    let mut ids: Option<Vec<InstanceId>> = None;
    for line in lines {
        if !LineSettings::of(world, line).is_some_and(|s| s.mode.on_rails()) {
            continue;
        }
        let Some(route) = line_route(world, line).route else {
            continue;
        };
        let ids =
            ids.get_or_insert_with(|| railways(world).into_iter().map(|(id, ..)| id).collect());
        for (railway, crossover) in route.legs.iter().flat_map(|leg| &leg.rail_crossovers) {
            let Some(&id) = ids.get(*railway) else {
                continue;
            };
            let on = out.entry(id).or_default();
            let same = |c: &crate::rail::crossovers::Crossover| {
                (c.start - crossover.start).abs() < 1e-3
                    && (c.end - crossover.end).abs() < 1e-3
                    && (c.from - crossover.from).abs() < 1e-3
                    && (c.to - crossover.to).abs() < 1e-3
            };
            if !on.iter().any(same) {
                on.push(*crossover);
            }
        }
    }
    out
}

/// One stop as a line's route and signs read it.
#[derive(Clone, Debug, PartialEq)]
pub struct StopInfo {
    pub id: InstanceId,
    /// The name its signs show and its announcements read.
    pub name: String,
    /// Where it is on the railways (at a station) or, on a bus line, the roads.
    pub on: Option<StopOn>,
    /// On a bus line, the name of the street it's on (its StreetName),
    /// if it has one.
    pub street: String,
}

/// Something that keeps a line from running, said so its maker can fix
/// it, and the stop it's about.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub stop: Option<InstanceId>,
    pub text: String,
}

/// A line's route and stops, and what's wrong with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineRoute {
    pub stops: Vec<StopInfo>,
    pub route: Option<Route>,
    pub problems: Vec<Problem>,
    /// What's said about it that doesn't keep it from running (a bus stop
    /// standing on a crossing).
    pub notes: Vec<Problem>,
}

fn position(world: &World, id: InstanceId) -> DVec3 {
    world
        .get(id)
        .and_then(|i| i.property("Position"))
        .and_then(Value::as_vector3)
        .map_or(DVec3::ZERO, |v| {
            DVec3::new(f64::from(v.x), f64::from(v.y), f64::from(v.z))
        })
}

/// The flat distance along `line` of the point on it nearest `p`, and how
/// far from it `p` is.
fn nearest_along(line: &[DVec3], alongs: &[f64], p: DVec3) -> (f64, f64) {
    let mut best = (f64::MAX, 0.0);
    for (k, pair) in line.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let d = DVec3::new(b.x - a.x, 0.0, b.z - a.z);
        let t = (DVec3::new(p.x - a.x, 0.0, p.z - a.z).dot(d) / d.length_squared().max(1e-9))
            .clamp(0.0, 1.0);
        let on = a + (b - a) * t;
        let away = DVec3::new(p.x - on.x, 0.0, p.z - on.z).length();
        if away < best.0 {
            best = (away, alongs[k] + (alongs[k + 1] - alongs[k]) * t);
        }
    }
    (best.1, best.0)
}

/// Where a stop at `p` (or at the railway `chosen`) is on the railways:
/// the station nearest, its middle when the stop is within its platforms,
/// else the nearest place on the line.
fn stop_on(
    world: &World,
    rails: &[(InstanceId, RailPiece, PathSettings)],
    chosen: Option<InstanceId>,
    p: DVec3,
) -> Option<(StopOn, String)> {
    use crate::rail::station::{station_on, stations_on};
    // A stop's Station may be a Station (its railway, and that station)
    // or a railway (the station on it nearest the stop).
    let (chosen_rail, chosen_station) =
        match chosen.and_then(|c| world.get(c).map(|i| (c, i.class()))) {
            Some((c, ClassName::Station)) => (station_on(world, c).map(|s| s.railway), Some(c)),
            Some((c, _)) => (Some(c), None),
            None => (None, None),
        };
    let mut best: Option<(f64, StopOn, String)> = None;
    for (k, (id, piece, _)) in rails.iter().enumerate() {
        if chosen_rail.is_some_and(|c| c != *id) {
            continue;
        }
        let alongs = route::alongs_of(&piece.line);
        let (mut along, away) = nearest_along(&piece.line, &alongs, p);
        let half_width = piece.middles.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        let away = (away - half_width).max(0.0);
        if chosen_rail.is_none() && away > STOP_REACH {
            continue;
        }
        let stations = stations_on(world, *id);
        let gap = |s: &crate::rail::station::StationOn| (s.middle() - along).abs();
        let station = match chosen_station {
            Some(c) => stations.iter().find(|s| s.id == c),
            None => stations
                .iter()
                .filter(|s| {
                    chosen_rail.is_some()
                        || (along >= s.from - STOP_REACH && along <= s.to + STOP_REACH)
                })
                .min_by(|a, b| gap(a).total_cmp(&gap(b))),
        };
        let (mut left, mut right, mut name, mut half) = (false, false, String::new(), 0.0);
        if let Some(station) = station {
            along = station.middle();
            (left, right) = station.sides();
            name = station.name.clone();
            half = (station.to - station.from).abs() / 2.0;
        }
        let on = StopOn {
            railway: k,
            along,
            left,
            right,
            island: false,
            half,
        };
        if best.as_ref().is_none_or(|(b, ..)| away < *b) {
            best = Some((away, on, name));
        }
    }
    best.map(|(_, on, name)| (on, name))
}

/// What a click at a spot on the railways does for a line's stations
/// (the Transit panel's step 2).
#[derive(Clone, Debug, PartialEq)]
pub enum StationClick {
    /// It's on a station's platforms: the line calls there.
    At(crate::rail::station::StationOn),
    /// A new Station fits there, `along` the railway `railway` (units).
    New {
        railway: InstanceId,
        along: f64,
        /// Where its middle goes, in the world (units): where it was
        /// clicked, or the nearest place clear of the track's ends.
        at: DVec3,
        footprint: crate::rail::station::Footprint,
    },
    /// No station fits there, why, and where its platforms would have
    /// gone (for a ghost of it).
    Blocked {
        why: crate::rail::station::TooClose,
        outline: Vec<[DVec3; 4]>,
    },
}

/// What a click at `p` (units) does: the station there, else a new one
/// with platforms `long` units long ([`rail::station::platform_for`] the
/// line's cars) on the railway nearest within [`STOP_REACH`], or why none
/// fits. None when no railway is that near.
pub fn station_click(world: &World, p: DVec3, long: f64) -> Option<StationClick> {
    use crate::rail::station::{
        clear_of_the_ends, point_along, railway_near, station_footprint, stations_on,
    };
    let (railway, line, along) = railway_near(world, None, p)?;
    if line.nearest(p).1 > STOP_REACH {
        return None;
    }
    if let Some(station) = stations_on(world, railway)
        .into_iter()
        .find(|s| along >= s.from && along <= s.to)
    {
        return Some(StationClick::At(station));
    }
    // Too near an end, it goes as near the click as it fits, if the
    // track is long enough at all.
    let blocked = |why| StationClick::Blocked {
        why,
        outline: crate::rail::station::refused_outline(world, railway, along, long),
    };
    let along = match clear_of_the_ends(world, railway, along, long) {
        Ok(along) => along,
        Err(why) => return Some(blocked(why)),
    };
    Some(match station_footprint(world, railway, along, long) {
        Ok(footprint) => StationClick::New {
            railway,
            along,
            at: point_along(world, railway, along).unwrap_or(p),
            footprint,
        },
        Err(why) => blocked(why),
    })
}

/// Where a new Station placed with a click at `p` (units) goes (Insert ▸
/// Station; Paul, 2026-12-30: a new station "overlaps a pre-existing
/// station"): on the railway `chosen` (the one selected) or else the one
/// nearest within [`STOP_REACH`], as near the click as platforms `long`
/// units long fit clear of its ends and of every other station on it,
/// just past the one in the way either side (never further than one and a
/// half platforms from the click), so never on top of one; or why none
/// fits there,
/// with where its platforms would have gone. None when no railway is
/// chosen or that near.
pub fn station_place(
    world: &World,
    p: DVec3,
    long: f64,
    chosen: Option<InstanceId>,
) -> Option<StationClick> {
    use crate::rail::station::{
        STATION_GAP, clear_of_the_ends, point_along, railway_near, station_footprint, stations_on,
    };
    let (railway, line, along) = railway_near(world, chosen, p)?;
    if chosen.is_none() && line.nearest(p).1 > STOP_REACH {
        return None;
    }
    let blocked = |why| StationClick::Blocked {
        why,
        outline: crate::rail::station::refused_outline(world, railway, along, long),
    };
    let along = match clear_of_the_ends(world, railway, along, long) {
        Ok(along) => along,
        Err(why) => return Some(blocked(why)),
    };
    let first = match station_footprint(world, railway, along, long) {
        Ok(footprint) => Ok((along, footprint)),
        Err(why) => Err(why),
    };
    let found = first.or_else(|why| {
        // Just past each station there, either side: the nearest that
        // fits. A hair more than the gap, so it isn't refused for it.
        // Only beside where it was clicked: a jump to a gap further along
        // the line isn't the place picked (the 2026-12-30 walk's click on
        // Station 1 put it 560 m away), so that says there's no room.
        let gap = STATION_GAP / 0.35 + 0.01;
        let reach = long * 1.5 + gap;
        stations_on(world, railway)
            .iter()
            .flat_map(|s| [s.to + gap + long / 2.0, s.from - gap - long / 2.0])
            .filter(|at| (at - along).abs() <= reach)
            .filter_map(|at| Some((at, station_footprint(world, railway, at, long).ok()?)))
            .min_by(|a, b| (a.0 - along).abs().total_cmp(&(b.0 - along).abs()))
            .ok_or(why)
    });
    Some(match found {
        Ok((along, footprint)) => StationClick::New {
            railway,
            along,
            at: point_along(world, railway, along).unwrap_or(p),
            footprint,
        },
        Err(why) => blocked(why),
    })
}

/// The railway whose line passes nearest `p` (units, seen from above),
/// if one passes within `reach` units.
pub fn railway_within(world: &World, p: DVec3, reach: f64) -> Option<InstanceId> {
    let (railway, line, _) = crate::rail::station::railway_near(world, None, p)?;
    (line.nearest(p).1 <= reach).then_some(railway)
}

/// Where a Station moved to a click at `p` (units) goes: along the railway
/// nearest within [`STOP_REACH`], as near the click as its platforms fit
/// clear of the railway's ends, kept clear of every other station; or why
/// it can't, with where its platforms would have gone. None when no
/// railway is that near.
pub fn station_move(world: &World, station: InstanceId, p: DVec3) -> Option<StationMove> {
    use crate::rail::station::{
        StationSettings, clear_of_the_ends, moved_footprint, point_along, railway_near,
    };
    let long = world.get(station).and_then(StationSettings::of)?.length;
    let (railway, line, along) = railway_near(world, None, p)?;
    if line.nearest(p).1 > STOP_REACH {
        return None;
    }
    let blocked = |why| StationMove::Blocked {
        why,
        outline: crate::rail::station::refused_outline(world, railway, along, long),
    };
    let along = match clear_of_the_ends(world, railway, along, long) {
        Ok(along) => along,
        Err(why) => return Some(blocked(why)),
    };
    Some(match moved_footprint(world, station, railway, along) {
        Ok(footprint) => StationMove::To {
            railway,
            at: point_along(world, railway, along).unwrap_or(p),
            footprint,
        },
        Err(why) => blocked(why),
    })
}

/// What [`station_move`] found.
#[derive(Clone, Debug, PartialEq)]
pub enum StationMove {
    /// It fits there: on `railway`, its middle at `at` (units).
    To {
        railway: InstanceId,
        at: DVec3,
        footprint: crate::rail::station::Footprint,
    },
    /// It doesn't, why, and where its platforms would have gone.
    Blocked {
        why: crate::rail::station::TooClose,
        outline: Vec<[DVec3; 4]>,
    },
}

/// The railway nearest `p` (within [`STOP_REACH`]) and how long it is,
/// metres seen from above: what a line's first station there fits.
pub fn railway_metres_at(world: &World, p: DVec3) -> Option<(InstanceId, f64)> {
    let (railway, line, _) = crate::rail::station::railway_near(world, None, p)?;
    if line.nearest(p).1 > STOP_REACH {
        return None;
    }
    let length = crate::rail::station::RailLine::of(world, railway)?.length();
    Some((railway, length * 0.35))
}

/// The most cars, fewer than `cars`, whose new station fits at `p` when
/// the stations `shortened` (the line's own) are shortened to the same
/// platforms round their middles: what a click refused for being too near
/// another station offers. None when no shorter train makes it fit.
pub fn fewer_cars_fit(
    world: &World,
    p: DVec3,
    cars: usize,
    shortened: &[InstanceId],
) -> Option<usize> {
    use crate::rail::station::{STATION_GAP, clear_of_the_ends, platform_for, railway_near};
    let (railway, line, along) = railway_near(world, None, p)?;
    if line.nearest(p).1 > STOP_REACH {
        return None;
    }
    let others = crate::rail::station::stations_on(world, railway);
    (1..cars).rev().find(|&c| {
        let long = platform_for(c);
        let Ok(along) = clear_of_the_ends(world, railway, along, long) else {
            return false;
        };
        let (from, to) = (along - long / 2.0, along + long / 2.0);
        others.iter().all(|other| {
            let (a, b) = if shortened.contains(&other.id) {
                let middle = other.middle();
                (middle - long / 2.0, middle + long / 2.0)
            } else {
                (other.from, other.to)
            };
            (a - to).max(from - b) >= STATION_GAP / 0.35
        })
    })
}

/// The route of the TransitLine `line`, its stops' names and places, and
/// what's wrong with it, in words its maker reads.
pub fn line_route(world: &World, line: InstanceId) -> LineRoute {
    let mut out = LineRoute::default();
    let Some(settings) = LineSettings::of(world, line) else {
        return out;
    };
    let ids = stops_of(world, line);
    if !settings.mode.on_rails() {
        return bus_route(world, &ids, &settings);
    }
    let rails = railways(world);
    for (k, &id) in ids.iter().enumerate() {
        let chosen = match world.get(id).and_then(|i| i.property("Station")) {
            Some(Value::Instance(Some(s))) => Some(*s),
            _ => None,
        };
        let found = stop_on(world, &rails, chosen, position(world, id));
        let station = found.as_ref().map_or("", |(_, n)| n.as_str());
        let name = stop_name(world, id, station, k);
        if found.is_none() {
            out.problems.push(Problem {
                stop: Some(id),
                text: format!(
                    "{name} isn't at a railway: put it on a station's platform, within {:.0} m of the track.",
                    STOP_REACH * 0.35
                ),
            });
        }
        out.stops.push(StopInfo {
            id,
            name,
            on: found.map(|(on, _)| on),
            street: String::new(),
        });
    }
    if ids.len() < 2 {
        out.problems.push(Problem {
            stop: None,
            text: "A line needs at least two stops: click stations in the order it calls at them."
                .to_owned(),
        });
        return out;
    }
    if out.stops.iter().any(|s| s.on.is_none()) {
        return out;
    }
    let pieces: Vec<RailPiece> = rails.iter().map(|(_, piece, _)| piece.clone()).collect();
    let on: Vec<StopOn> = out.stops.iter().filter_map(|s| s.on).collect();
    match route::build(&pieces, &on, settings.looped) {
        Ok(route) => out.route = Some(route),
        Err(Gap::TooFewStops) => {}
        Err(Gap::NotJoined { from, to }) => out.problems.push(Problem {
            stop: Some(out.stops[to].id),
            text: format!(
                "No railway joins {} to {}: draw one between them, its ends meeting the other railways' ends.",
                out.stops[from].name, out.stops[to].name
            ),
        }),
    }
    out
}

/// Each of a bus line's stops `ids` that has its other side on the line:
/// the index of that other side (the stop its `Across` names, or that
/// names it).
fn across_of(world: &World, ids: &[InstanceId]) -> Vec<Option<usize>> {
    let named = |k: usize| match world.get(ids[k]).and_then(|i| i.property("Across")) {
        Some(Value::Instance(Some(other))) => ids.iter().position(|id| id == other),
        _ => None,
    };
    (0..ids.len())
        .map(|k| {
            named(k)
                .filter(|&j| j != k)
                .or_else(|| (0..ids.len()).find(|&j| j != k && named(j) == Some(k)))
        })
        .collect()
}

/// A bus line's calls: each stop, or a stop with its other side across
/// the road (in the order the first of the two comes).
pub fn bus_calls(world: &World, ids: &[InstanceId]) -> Vec<Vec<usize>> {
    let across = across_of(world, ids);
    let mut taken = vec![false; ids.len()];
    let mut calls = Vec::new();
    for k in 0..ids.len() {
        if taken[k] {
            continue;
        }
        taken[k] = true;
        let mut call = vec![k];
        if let Some(j) = across[k].filter(|&j| !taken[j]) {
            taken[j] = true;
            call.push(j);
        }
        calls.push(call);
    }
    calls
}

/// A bus line's route over the paved roads, with its stops at the kerb.
fn bus_route(world: &World, ids: &[InstanceId], settings: &LineSettings) -> LineRoute {
    let mut out = LineRoute::default();
    let roads = roads(world);
    let calls = bus_calls(world, ids);
    // Each stop's name: its own, else (the other side of a stop) its
    // pair's, else "Stop N" by its call.
    let mut names = vec![String::new(); ids.len()];
    for (c, call) in calls.iter().enumerate() {
        let first = stop_name(world, ids[call[0]], "", c);
        for &k in call {
            names[k] = if k == call[0] {
                first.clone()
            } else {
                stop_name(world, ids[k], &first, c)
            };
        }
    }
    for (k, &id) in ids.iter().enumerate() {
        let name = names[k].clone();
        let found = stop_on_road(&roads, position(world, id));
        if found.is_none() {
            out.problems.push(Problem {
                stop: Some(id),
                text: format!(
                    "{name} isn't by a road: put it at the kerb of a paved road, within {:.0} m of it.",
                    STOP_REACH * 0.35
                ),
            });
        }
        if let Some(on) = &found
            && stop_in_the_way(&roads, on, position(world, id))
        {
            out.notes.push(Problem {
                stop: Some(id),
                text: format!(
                    "{name} is in the road or on a crossing: drag it along the pavement, clear of the other street."
                ),
            });
        }
        let street = found
            .and_then(|on| roads.get(on.railway))
            .and_then(|(road, _)| world.get(*road)?.property("StreetName").cloned())
            .and_then(|v| match v {
                Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
                _ => None,
            })
            .unwrap_or_default();
        out.stops.push(StopInfo {
            id,
            name,
            on: found,
            street,
        });
    }
    if calls.len() < 2 {
        out.problems.push(Problem {
            stop: None,
            text: "A line needs at least two stops: click by roads in the order it calls at them."
                .to_owned(),
        });
        return out;
    }
    if out.stops.iter().any(|s| s.on.is_none()) {
        return out;
    }
    let pieces: Vec<RoadPiece> = roads.iter().map(|(_, piece)| piece.clone()).collect();
    let on: Vec<StopOn> = out.stops.iter().filter_map(|s| s.on).collect();
    match road_route::build(&pieces, &on, &calls, settings.looped) {
        Ok(route) => out.route = Some(route),
        Err(Gap::TooFewStops) => {}
        Err(Gap::NotJoined { from, to }) => out.problems.push(Problem {
            stop: Some(out.stops[to].id),
            text: format!(
                "No road joins {} to {}: draw one between them, its end meeting the other road.",
                out.stops[from].name, out.stops[to].name
            ),
        }),
    }
    out
}

/// The paved roads in `world` a bus can run on (TerrainPaths of asphalt,
/// concrete or setts), as a route reads them.
pub fn roads(world: &World) -> Vec<(InstanceId, RoadPiece)> {
    world
        .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
        .into_iter()
        .filter_map(|id| {
            let path = world.get(id).and_then(PathSettings::of)?;
            if !matches!(
                path.surface,
                Surface::Asphalt | Surface::Concrete | Surface::Cobblestone
            ) {
                return None;
            }
            let line: Vec<DVec3> = road_line(world, id, crate::roads::SPACING)?
                .into_iter()
                .map(Vec3::as_dvec3)
                .collect();
            if line.len() < 2 {
                return None;
            }
            let half_width = f64::from(path.width) / 2.0;
            let lanes = f64::from(path.lanes_each_way.max(1));
            // The kerb lane's middle: the outermost lane the way it goes.
            let lane = half_width - half_width / lanes / 2.0;
            Some((
                id,
                RoadPiece {
                    line,
                    half_width,
                    lane,
                },
            ))
        })
        .collect()
}

/// Where a bus stop at `p` is on the roads: the nearest within
/// [`STOP_REACH`] of a road's edge, and which side of it (`right` or
/// `left`, seen going forward along the road; neither on its middle).
fn stop_on_road(roads: &[(InstanceId, RoadPiece)], p: DVec3) -> Option<StopOn> {
    let mut best: Option<(f64, StopOn)> = None;
    for (k, (_, piece)) in roads.iter().enumerate() {
        let alongs = route::alongs_of(&piece.line);
        let Some((along, from_middle, on_road)) = road_route::nearest(&piece.line, &alongs, p)
        else {
            continue;
        };
        let away = (from_middle - piece.half_width).max(0.0);
        if away > STOP_REACH || best.as_ref().is_some_and(|(b, _)| away >= *b) {
            continue;
        }
        // Which side of the road it's on, seen going forward along it: a
        // bus keeping right calls at the right side going forward.
        let end = alongs.last().copied().unwrap_or(0.0);
        let ahead = route::point_at(&piece.line, &alongs, (along + 1.0).min(end));
        let behind = route::point_at(&piece.line, &alongs, (along - 1.0).max(0.0));
        let way = DVec3::new(ahead.x - behind.x, 0.0, ahead.z - behind.z);
        let right = DVec3::new(-way.z, 0.0, way.x);
        let side = DVec3::new(p.x - on_road.x, 0.0, p.z - on_road.z).dot(right);
        let beside = from_middle > u(0.5);
        let on = StopOn {
            railway: k,
            along,
            left: beside && side < 0.0,
            right: beside && side > 0.0,
            island: false,
            half: 0.0,
        };
        best = Some((away, on));
    }
    best.map(|(_, on)| on)
}

/// Where a bus stop clicked at `p` goes, beside the road nearest it
/// (within [`STOP_REACH`] of its edge): on the pavement on the side
/// clicked, and its other side's spot across the road, a little further
/// along the way buses calling at the first go (the roads' own ends
/// permitting). Neither stands in another street or on its crossing: a
/// click there slides along to the nearest clear pavement, and the other
/// side is left out (`None`) where there's none clear across the road.
pub fn kerb_spots(world: &World, p: DVec3) -> Option<(DVec3, Option<DVec3>)> {
    kerb_spots_on(&roads(world), p)
}

/// [`kerb_spots`] on `roads` (as [`roads`] gives them).
fn kerb_spots_on(roads: &[(InstanceId, RoadPiece)], p: DVec3) -> Option<(DVec3, Option<DVec3>)> {
    let on = stop_on_road(roads, p)?;
    let k = on.railway;
    let piece = &roads[k].1;
    let alongs = route::alongs_of(&piece.line);
    let end = alongs.last().copied().unwrap_or(0.0);
    let spot = |along: f64, right: bool| {
        let (at, way) = along_way(&piece.line, &alongs, along);
        let side = DVec3::new(-way.z, 0.0, way.x) * if right { 1.0 } else { -1.0 };
        at + side * (piece.half_width + KERB_OUT)
    };
    let clear = |along: f64, right: bool| in_the_way(roads, k, along, right).is_none();
    // Clicked on the road's middle: the right side going forward.
    let right = on.right || !on.left;
    // Where it was clicked, else the nearest clear pavement on that side
    // (else where it was clicked after all: the line says it's in the way).
    let along = nearest_clear(on.along, end, |a| clear(a, right)).unwrap_or(on.along);
    let here = spot(along, right);
    // A bus at the right side goes forward; its other side is further
    // forward, on the left.
    let ahead = if right { ACROSS_ALONG } else { -ACROSS_ALONG };
    let mut want = along + ahead;
    if !(0.0..=end).contains(&want) {
        want = along - ahead;
    }
    let there = nearest_clear(want.clamp(0.0, end), end, |a| {
        (a - along).abs() >= ACROSS_APART && clear(a, !right)
    })
    .map(|a| spot(a, !right));
    Some((here, there))
}

/// How far past another street's edge a bus stop, and the bus calling
/// there, keep, units: clear of its crosswalk and its corners' curbs (8 m).
const CROSSING_CLEAR: f64 = u(8.0);

/// How far a bus calling at a stop stands along the road either way of
/// it, units (half a bus: its sign is within that ahead).
const STOP_SPAN: f64 = u(6.0);

/// How far along its road a stop slides at most to be clear of crossings,
/// units.
const CLEAR_SEARCH: f64 = u(60.0);

/// How much further along a stop's other side is at least, units, so the
/// two buses don't stand side by side.
const ACROSS_APART: f64 = u(12.0);

/// The point `along` a line and the flat way it goes there.
fn along_way(line: &[DVec3], alongs: &[f64], along: f64) -> (DVec3, DVec3) {
    let end = alongs.last().copied().unwrap_or(0.0);
    let at = route::point_at(line, alongs, along);
    let ahead = route::point_at(line, alongs, (along + 1.0).min(end));
    let behind = route::point_at(line, alongs, (along - 1.0).max(0.0));
    let way = DVec3::new(ahead.x - behind.x, 0.0, ahead.z - behind.z).normalize_or_zero();
    (at, way)
}

/// The nearest place to `from` along a road (0 to `end`), within
/// [`CLEAR_SEARCH`] of it, where `fits`: every metre, nearest first.
fn nearest_clear(from: f64, end: f64, fits: impl Fn(f64) -> bool) -> Option<f64> {
    let steps = (CLEAR_SEARCH / u(1.0)).round() as i32;
    (0..=steps)
        .flat_map(|n| [n, -n])
        .map(|n| from + u(1.0) * f64::from(n))
        .filter(|a| (0.0..=end).contains(a))
        .find(|&a| fits(a))
}

/// The other road (its index in `roads`) a bus stop `along` road `k`, on
/// its `right` (else left) side, would stand in or on the crossing with:
/// the bus calling there or the pavement beside it within
/// [`CROSSING_CLEAR`] of that road's edge. Not a road going the same way
/// (one carrying on from this one's end), nor one ending at this road
/// from its other side (the far side of a T).
fn in_the_way(
    roads: &[(InstanceId, RoadPiece)],
    k: usize,
    along: f64,
    right: bool,
) -> Option<usize> {
    let piece = &roads[k].1;
    let alongs = route::alongs_of(&piece.line);
    let end = alongs.last().copied().unwrap_or(0.0);
    // A bus on the right goes forward along the road, on the left back.
    let sign = if right { 1.0 } else { -1.0 };
    let others: Vec<(usize, &RoadPiece, Vec<f64>)> = roads
        .iter()
        .enumerate()
        .filter(|&(j, _)| j != k)
        .map(|(j, (_, other))| (j, other, route::alongs_of(&other.line)))
        .collect();
    for step in -2..=2 {
        let at = (along + sign * STOP_SPAN * f64::from(step) / 2.0).clamp(0.0, end);
        let (middle, way) = along_way(&piece.line, &alongs, at);
        let out = DVec3::new(-way.z, 0.0, way.x) * sign;
        for offset in [piece.lane, piece.half_width + KERB_OUT] {
            let p = middle + out * offset;
            for (j, other, o_alongs) in &others {
                let Some((o_along, from_middle, _)) = road_route::nearest(&other.line, o_alongs, p)
                else {
                    continue;
                };
                if from_middle >= other.half_width + CROSSING_CLEAR {
                    continue;
                }
                let (_, o_way) = along_way(&other.line, o_alongs, o_along);
                if o_way.dot(way).abs() > 30f64.to_radians().cos() {
                    continue;
                }
                if ends_across(piece, &alongs, other, o_alongs, o_along, right) {
                    continue;
                }
                return Some(*j);
            }
        }
    }
    None
}

/// Whether `other`, nearest a stop at its end `o_along`, ends at `piece`
/// (within its edge) coming from the side of it the stop isn't on
/// (`right` of it going forward, else left): the far side of a T.
fn ends_across(
    piece: &RoadPiece,
    alongs: &[f64],
    other: &RoadPiece,
    o_alongs: &[f64],
    o_along: f64,
    right: bool,
) -> bool {
    let o_end = o_alongs.last().copied().unwrap_or(0.0);
    let inward = if o_along <= 1e-6 {
        u(10.0).min(o_end)
    } else if o_along >= o_end - 1e-6 {
        (o_end - u(10.0)).max(0.0)
    } else {
        return false;
    };
    let tip = route::point_at(&other.line, o_alongs, o_along);
    let Some((at, from_middle, _)) = road_route::nearest(&piece.line, alongs, tip) else {
        return false;
    };
    if from_middle > piece.half_width + u(2.0) {
        return false;
    }
    let body = route::point_at(&other.line, o_alongs, inward);
    let (middle, way) = along_way(&piece.line, alongs, at);
    let side =
        DVec3::new(body.x - middle.x, 0.0, body.z - middle.z).dot(DVec3::new(-way.z, 0.0, way.x));
    if right { side < 0.0 } else { side > 0.0 }
}

/// Whether a bus stop at `p` stands in a roadway, or the bus calling
/// there in another street or on its crossing.
fn stop_in_the_way(roads: &[(InstanceId, RoadPiece)], on: &StopOn, p: DVec3) -> bool {
    let in_a_road = roads.iter().any(|(_, piece)| {
        let alongs = route::alongs_of(&piece.line);
        road_route::nearest(&piece.line, &alongs, p)
            .is_some_and(|(_, from_middle, _)| from_middle < piece.half_width)
    });
    in_a_road || in_the_way(roads, on.railway, on.along, on.right || !on.left).is_some()
}

/// A stop's name: its own StopName, else its station's, else "Stop N".
fn stop_name(world: &World, id: InstanceId, station: &str, index: usize) -> String {
    match world.get(id).and_then(|i| i.property("StopName")) {
        Some(Value::String(s)) if !s.trim().is_empty() => s.trim().to_owned(),
        _ if !station.trim().is_empty() => station.trim().to_owned(),
        _ => format!("Stop {}", index + 1),
    }
}

/// How many trains or buses a line needs to come every `every` minutes
/// round a route that takes `round_trip` seconds: at least one, at most
/// [`MOST_VEHICLES`].
pub fn vehicles_needed(round_trip: f64, every_minutes: f64) -> usize {
    let every = (every_minutes * 60.0).max(1.0);
    ((round_trip / every).ceil() as usize).clamp(1, MOST_VEHICLES)
}

/// The most trains or buses one line runs.
pub const MOST_VEHICLES: usize = 24;

/// Seconds a train takes once round `route` at `speed_kmh` at most,
/// waiting `stop_secs` at each stop, as its [`timetable`] runs it: the
/// running time, speeding up and slowing down for each stop, plus the
/// waits.
pub fn round_trip_seconds(route: &Route, speed_kmh: f64, stop_secs: f64) -> f64 {
    let settings = LineSettings {
        name: String::new(),
        color: Color3::new(1.0, 1.0, 1.0),
        mode: Mode::Metro,
        badge: String::new(),
        every: 6.0,
        looped: route.looped,
        cars: 1,
        speed_kmh,
        stop_secs,
    };
    timetable::LineTimetable::new(route, &settings).map_or(0.0, |t| t.period)
}

#[cfg(test)]
#[path = "transit_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "transit_kerb_tests.rs"]
mod kerb_tests;
