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
pub mod timetable;

use axcenity_core::{ClassName, Color3, EnumItem, InstanceId, Value, World};
use glam::{DVec3, Vec3};

use crate::paths::{PathSettings, Surface, road_line};
use road_route::RoadPiece;
use route::{Gap, RailPiece, Route, StopOn};

/// How far from a railway's track a stop may be put and still be at its
/// station, units (about 25 m).
pub const STOP_REACH: f64 = 25.0 / 0.35;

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
                line,
                middles: crate::rail::track_middles(&path),
                rail_top: crate::rail::rail_top(&path),
            };
            Some((id, piece, path))
        })
        .collect()
}

/// One stop as a line's route and signs read it.
#[derive(Clone, Debug, PartialEq)]
pub struct StopInfo {
    pub id: InstanceId,
    /// The name its signs show and its announcements read.
    pub name: String,
    /// Where it is on the railways (at a station) or, on a bus line, the roads.
    pub on: Option<StopOn>,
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
    rails: &[(InstanceId, RailPiece, PathSettings)],
    chosen: Option<InstanceId>,
    p: DVec3,
) -> Option<(StopOn, String)> {
    let mut best: Option<(f64, StopOn, String)> = None;
    for (k, (id, piece, path)) in rails.iter().enumerate() {
        if chosen.is_some_and(|c| c != *id) {
            continue;
        }
        let alongs = route::alongs_of(&piece.line);
        let length = alongs.last().copied().unwrap_or(0.0);
        let (mut along, away) = nearest_along(&piece.line, &alongs, p);
        let half_width = piece.middles.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        let away = (away - half_width).max(0.0);
        if chosen.is_none() && away > STOP_REACH {
            continue;
        }
        let station = crate::rail::platforms::stretch(path, length);
        let (left, right) = match path.platforms {
            crate::rail::Platforms::None => (false, false),
            crate::rail::Platforms::Left => (true, false),
            crate::rail::Platforms::Right => (false, true),
            crate::rail::Platforms::Both => (true, true),
        };
        let mut at_station = false;
        if let Some((from, to)) = station
            && (chosen.is_some() || (along >= from - STOP_REACH && along <= to + STOP_REACH))
        {
            along = (from + to) / 2.0;
            at_station = true;
        }
        let on = StopOn {
            railway: k,
            along,
            left: at_station && left,
            right: at_station && right,
            island: false,
        };
        let name = if at_station {
            path.station_name.clone()
        } else {
            String::new()
        };
        if best.as_ref().is_none_or(|(b, ..)| away < *b) {
            best = Some((away, on, name));
        }
    }
    best.map(|(_, on, name)| (on, name))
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
        let found = stop_on(&rails, chosen, position(world, id));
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

/// A bus line's route over the paved roads, with its stops at the kerb.
fn bus_route(world: &World, ids: &[InstanceId], settings: &LineSettings) -> LineRoute {
    let mut out = LineRoute::default();
    let roads = roads(world);
    for (k, &id) in ids.iter().enumerate() {
        let name = stop_name(world, id, "", k);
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
        out.stops.push(StopInfo {
            id,
            name,
            on: found,
        });
    }
    if ids.len() < 2 {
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
    match road_route::build(&pieces, &on, settings.looped) {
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
/// [`STOP_REACH`] of a road's edge.
fn stop_on_road(roads: &[(InstanceId, RoadPiece)], p: DVec3) -> Option<StopOn> {
    let mut best: Option<(f64, StopOn)> = None;
    for (k, (_, piece)) in roads.iter().enumerate() {
        let alongs = route::alongs_of(&piece.line);
        let Some((along, away, _)) = road_route::nearest(&piece.line, &alongs, p) else {
            continue;
        };
        let away = (away - piece.half_width).max(0.0);
        if away > STOP_REACH || best.as_ref().is_some_and(|(b, _)| away >= *b) {
            continue;
        }
        let on = StopOn {
            railway: k,
            along,
            left: false,
            right: false,
            island: false,
        };
        best = Some((away, on));
    }
    best.map(|(_, on)| on)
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
