//! A **Station** on a railway: its platforms (the railway's own kind,
//! [`super::platforms`]) beside the tracks of the railway nearest its
//! `Position`, or of its `Railway`, their middle level with where it was
//! put. A railway can have as many as fit along it, so a train stops at
//! each in turn ([`super::train`]) and a line's stop can be any of them.
//!
//! A station's platforms must fit on its railway clear of its ends and of
//! the other stations on it ([`station_footprint`] says where they would
//! go, or why they can't). A railway's own `Platforms` (its one station,
//! from before Stations) still stands as it did and counts as one.

use axcenity_assets::{Assets, Model, Primitive};
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use glam::{DVec3, Vec3};

use super::platforms::{self, Canopy, DEPTH, EDGE, HEIGHT, Platforms};
use super::{Cant, u};
use crate::paths::{PathSettings, Surface, road_line_held};
use crate::roads::{self, Piece};
use crate::sketch::material_look;
use crate::{NEXT_MODEL, Outcome, add_result, vector3};

/// How long a station's platforms are unless set, units (140 m): six
/// metro cars (about 23 m each) with room to spare ([`platform_for`]).
pub const STATION_LENGTH: f64 = 140.0 / 0.35;
/// Room left at a platform's ends past its train, metres in all.
const PLATFORM_SPARE: f64 = 140.0 - 6.0 * super::stock::metro::LENGTH;

/// How long platforms for a train of `cars` metro cars are, units: the
/// train and a little room (140 m for six, 50 m for two), at least
/// [`platforms::SHORTEST_PLATFORM`].
pub fn platform_for(cars: usize) -> f64 {
    u(cars as f64 * super::stock::metro::LENGTH + PLATFORM_SPARE).max(platforms::SHORTEST_PLATFORM)
}

/// How much track (metres) a line of two stations with platforms `long`
/// units long needs, straight: both platforms, [`STATION_GAP`] between
/// them and [`END_CLEAR`] past each end, as [`station_footprint`] asks.
pub fn two_stations_need(long: f64) -> f64 {
    2.0 * long * 0.35 + STATION_GAP + 2.0 * END_CLEAR
}
/// How near a station's platforms may come to an end of its railway, and
/// to another station's platforms on it, metres.
pub const END_CLEAR: f64 = 10.0;
pub const STATION_GAP: f64 = 30.0;

/// A Station's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct StationSettings {
    pub name: String,
    pub platforms: Platforms,
    /// Its platforms' length, units.
    pub length: f64,
    pub canopy: Canopy,
    pub railway: Option<InstanceId>,
    pub position: DVec3,
    pub can_collide: bool,
}

impl StationSettings {
    pub fn of(instance: &axcenity_core::Instance) -> Option<StationSettings> {
        if instance.class() != ClassName::Station {
            return None;
        }
        let item = |name: &str| match instance.property(name) {
            Some(Value::EnumItem(EnumItem { item, .. })) => item.as_str(),
            _ => "",
        };
        let platforms = match Platforms::from_name(item("Platforms")) {
            Platforms::None => Platforms::Both,
            sides => sides,
        };
        let long = instance
            .property("PlatformLength")
            .and_then(Value::as_number)
            .unwrap_or(STATION_LENGTH);
        Some(StationSettings {
            name: match instance.property("StationName") {
                Some(Value::String(name)) => name.clone(),
                _ => String::new(),
            },
            platforms,
            length: long.max(platforms::SHORTEST_PLATFORM),
            canopy: Canopy::from_name(item("PlatformCanopy")),
            railway: match instance.property("Railway") {
                Some(Value::Instance(railway)) => *railway,
                _ => None,
            },
            position: instance
                .property("Position")
                .and_then(Value::as_vector3)
                .map_or(DVec3::ZERO, |v| {
                    DVec3::new(f64::from(v.x), f64::from(v.y), f64::from(v.z))
                }),
            can_collide: !matches!(instance.property("CanCollide"), Some(Value::Bool(false))),
        })
    }
}

/// A railway's line as its track is laid: its points (units, a ring's
/// first point again at its end), each one's distance along it seen from
/// above, and its settings.
pub(crate) struct RailLine {
    pub line: Vec<DVec3>,
    pub alongs: Vec<f64>,
    pub path: PathSettings,
}

impl RailLine {
    pub fn of(world: &World, railway: InstanceId) -> Option<RailLine> {
        let path = world.get(railway).and_then(PathSettings::of)?;
        if path.surface != Surface::Track {
            return None;
        }
        let closed = crate::paths::spline_of(world, railway)
            .and_then(|spline| world.get(spline))
            .is_some_and(|spline| spline.property("Closed") == Some(&Value::Bool(true)));
        let (line, _) = road_line_held(world, railway, roads::SPACING)?;
        let mut line: Vec<DVec3> = line.into_iter().map(Vec3::as_dvec3).collect();
        if closed && let Some(&first) = line.first() {
            line.push(first);
        }
        if line.len() < 2 {
            return None;
        }
        let alongs = super::cant::alongs(&line);
        Some(RailLine { line, alongs, path })
    }

    pub fn length(&self) -> f64 {
        self.alongs.last().copied().unwrap_or(0.0)
    }

    /// How far along it the point nearest `p` is, seen from above, and
    /// how far from the line `p` is.
    pub fn nearest(&self, p: DVec3) -> (f64, f64) {
        let mut best = (f64::MAX, 0.0);
        for (k, pair) in self.line.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let d = DVec3::new(b.x - a.x, 0.0, b.z - a.z);
            let t = (DVec3::new(p.x - a.x, 0.0, p.z - a.z).dot(d) / d.length_squared().max(1e-9))
                .clamp(0.0, 1.0);
            let on = a + (b - a) * t;
            let away = DVec3::new(p.x - on.x, 0.0, p.z - on.z).length();
            if away < best.0 {
                best = (
                    away,
                    self.alongs[k] + (self.alongs[k + 1] - self.alongs[k]) * t,
                );
            }
        }
        (best.1, best.0)
    }
}

/// The railways in `world`: each TerrainPath with a Track surface.
pub(crate) fn railways(world: &World) -> Vec<InstanceId> {
    world
        .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
        .into_iter()
        .filter(|&id| {
            world
                .get(id)
                .and_then(PathSettings::of)
                .is_some_and(|path| path.surface == Surface::Track)
        })
        .collect()
}

/// The railway the Train `train` runs on: its `Railway`, else the one
/// nearest where it was put, as it's made.
pub fn train_railway(world: &World, train: InstanceId) -> Option<InstanceId> {
    let instance = world.get(train)?;
    let chosen = match instance.property("Railway") {
        Some(Value::Instance(railway)) => *railway,
        _ => None,
    };
    let position = instance.property("Position").and_then(Value::as_vector3)?;
    let p = DVec3::new(
        f64::from(position.x),
        f64::from(position.y),
        f64::from(position.z),
    );
    railway_near(world, chosen, p).map(|(railway, ..)| railway)
}

/// The railway `chosen`, or else the one whose line passes nearest `p`,
/// with its line and how far along it `p` is.
pub(crate) fn railway_near(
    world: &World,
    chosen: Option<InstanceId>,
    p: DVec3,
) -> Option<(InstanceId, RailLine, f64)> {
    let candidates = chosen.map_or_else(|| railways(world), |railway| vec![railway]);
    let mut best: Option<(f64, InstanceId, RailLine, f64)> = None;
    for railway in candidates {
        let Some(line) = RailLine::of(world, railway) else {
            continue;
        };
        let (along, away) = line.nearest(p);
        if best.as_ref().is_none_or(|b| away < b.0) {
            best = Some((away, railway, line, along));
        }
    }
    best.map(|(_, railway, line, along)| (railway, line, along))
}

/// Where a station stands on its railway.
#[derive(Clone, Debug, PartialEq)]
pub struct StationOn {
    /// The Station, or the railway itself for a railway's own platforms.
    pub id: InstanceId,
    pub railway: InstanceId,
    /// From and to along the railway (units, seen from above).
    pub from: f64,
    pub to: f64,
    pub platforms: Platforms,
    pub name: String,
}

impl StationOn {
    pub fn middle(&self) -> f64 {
        (self.from + self.to) / 2.0
    }

    /// Whether it has a platform on the left and on the right of the
    /// line, seen from the railway's first point.
    pub fn sides(&self) -> (bool, bool) {
        match self.platforms {
            Platforms::None => (false, false),
            Platforms::Left => (true, false),
            Platforms::Right => (false, true),
            Platforms::Both => (true, true),
        }
    }
}

/// From and to along a railway `length` units long of platforms `long`
/// units with their middle `along` it, kept on the railway.
fn span(along: f64, long: f64, length: f64) -> (f64, f64) {
    let long = long.min(length);
    let middle = along.clamp(long / 2.0, length - long / 2.0);
    (middle - long / 2.0, middle + long / 2.0)
}

/// Where the Station `id` stands: its railway and its platforms' span.
pub fn station_on(world: &World, id: InstanceId) -> Option<StationOn> {
    let settings = world.get(id).and_then(StationSettings::of)?;
    let (railway, line, along) = railway_near(world, settings.railway, settings.position)?;
    let (from, to) = span(along, settings.length, line.length());
    Some(StationOn {
        id,
        railway,
        from,
        to,
        platforms: settings.platforms,
        name: settings.name,
    })
}

/// Every station on the railway `railway`, in order along it: its own
/// platforms (if it has them) and each Station whose railway it is.
pub fn stations_on(world: &World, railway: InstanceId) -> Vec<StationOn> {
    let mut out = Vec::new();
    if let Some(line) = RailLine::of(world, railway)
        && let Some((from, to)) = platforms::stretch(&line.path, line.length())
    {
        out.push(StationOn {
            id: railway,
            railway,
            from,
            to,
            platforms: line.path.platforms,
            name: line.path.station_name.clone(),
        });
    }
    let stations = world.all_below(world.workspace(), |class| class == ClassName::Station);
    out.extend(
        stations
            .into_iter()
            .filter_map(|id| station_on(world, id))
            .filter(|on| on.railway == railway),
    );
    out.sort_by(|a, b| a.from.total_cmp(&b.from));
    out
}

/// Where a station's platforms would go on a railway: from and to along
/// it (units), how wide its platform is on the left and on the right of
/// the line (units, 0 where there's none, seen from its first point), and
/// the platforms' tops as quads a metre or two long, in the world (units),
/// to draw a ghost of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Footprint {
    pub from: f64,
    pub to: f64,
    pub left: f64,
    pub right: f64,
    pub outline: Vec<[DVec3; 4]>,
}

/// Why a station can't go where it was asked: too near an end of its
/// railway, or too near another station on it (`metres` from it).
#[derive(Clone, Debug, PartialEq)]
pub enum TooClose {
    NearEnd {
        metres: f64,
    },
    NearStation {
        name: String,
        metres: f64,
    },
    /// No railway there to stand on.
    NoRailway,
    /// The whole track is too short for these platforms: it's `metres`
    /// long, and takes platforms for trains of `cars` cars at most (0:
    /// none at all).
    TooShort {
        metres: f64,
        cars: usize,
    },
}

/// The most cars (up to [`MOST_CARS`]) a train may have for a station
/// of their platforms, [`END_CLEAR`] past each end, to fit a track
/// `length` units long; 0 if not even one.
pub fn most_cars(length: f64) -> usize {
    (1..=MOST_CARS)
        .rev()
        .find(|&cars| platform_for(cars) + 2.0 * u(END_CLEAR) <= length)
        .unwrap_or(0)
}

/// The longest metro train a line runs.
pub const MOST_CARS: usize = 8;

/// The nearest place to `along` the railway `railway` that a station of
/// platforms `long` units long keeps [`END_CLEAR`] from both its ends,
/// or why there's none: the track is too short.
pub fn clear_of_the_ends(
    world: &World,
    railway: InstanceId,
    along: f64,
    long: f64,
) -> Result<f64, TooClose> {
    let line = RailLine::of(world, railway).ok_or(TooClose::NoRailway)?;
    let length = line.length();
    let half = long / 2.0 + u(END_CLEAR);
    if length < 2.0 * half + 1e-5 {
        return Err(TooClose::TooShort {
            metres: length * 0.35,
            cars: most_cars(length),
        });
    }
    // A hair inside, so the ends' own check doesn't refuse it by rounding.
    let hair = 1e-6;
    Ok(along.clamp(half + hair, length - half - hair))
}

/// Where `along` the railway `railway` is, in the world (units).
pub fn point_along(world: &World, railway: InstanceId, along: f64) -> Option<DVec3> {
    let line = RailLine::of(world, railway)?;
    let k = line
        .alongs
        .windows(2)
        .position(|w| along <= w[1])
        .unwrap_or(line.alongs.len().saturating_sub(2));
    let (a0, a1) = (line.alongs[k], line.alongs[k + 1]);
    let t = ((along - a0) / (a1 - a0).max(1e-9)).clamp(0.0, 1.0);
    Some(line.line[k].lerp(line.line[k + 1], t))
}

/// Whether one more station with platforms `long` units long fits
/// anywhere on `railway`: [`END_CLEAR`] from its ends and [`STATION_GAP`]
/// from every station on it. The Transit panel says to draw more track
/// when none does, rather than "click the track again".
pub fn room_for_one_more(world: &World, railway: InstanceId, long: f64) -> bool {
    let Some(line) = RailLine::of(world, railway) else {
        return false;
    };
    let (clear, gap) = (u(END_CLEAR), u(STATION_GAP));
    // The free stretches between the ends and the stations, in order.
    let mut start = clear;
    for other in stations_on(world, railway) {
        if other.from - gap - start >= long {
            return true;
        }
        start = start.max(other.to + gap);
    }
    line.length() - clear - start >= long
}

/// Where the Stations `stations` go with platforms `long` units long:
/// each where it stands (its middle kept) where that fits, else slid along
/// its railway just enough to stay [`END_CLEAR`] from the ends and
/// [`STATION_GAP`] from the stations either side, in the same order. None
/// when they don't fit even so. Each comes with its new middle in the
/// world (units). When the track under a line's fitted short trains gets
/// longer, the Transit panel offers their longer length back with this.
pub fn longer_platforms(
    world: &World,
    stations: &[InstanceId],
    long: f64,
) -> Option<Vec<(InstanceId, DVec3)>> {
    let ons: Vec<StationOn> = stations
        .iter()
        .map(|&id| station_on(world, id))
        .collect::<Option<_>>()?;
    let mut railways: Vec<InstanceId> = ons.iter().map(|on| on.railway).collect();
    railways.sort();
    railways.dedup();
    let (half, clear, gap) = (long / 2.0, u(END_CLEAR), u(STATION_GAP));
    let hair = 1e-6;
    let mut out = Vec::new();
    for railway in railways {
        let length = RailLine::of(world, railway)?.length();
        let mut mine: Vec<&StationOn> = ons.iter().filter(|on| on.railway == railway).collect();
        mine.sort_by(|a, b| a.middle().total_cmp(&b.middle()));
        let others: Vec<StationOn> = stations_on(world, railway)
            .into_iter()
            .filter(|on| !stations.contains(&on.id))
            .collect();
        // Pushed clear of the start end and the one before, then of the
        // far end and the one after: the least sliding there is.
        let mut at: Vec<f64> = mine.iter().map(|on| on.middle()).collect();
        let mut lo = clear + half;
        for a in at.iter_mut() {
            *a = a.max(lo);
            lo = *a + long + gap;
        }
        let mut hi = length - clear - half;
        for a in at.iter_mut().rev() {
            *a = a.min(hi);
            hi = *a - long - gap;
        }
        let in_order = at.windows(2).all(|w| w[1] - w[0] >= long + gap - hair);
        let on_track = at.first().is_some_and(|&a| a >= clear + half - hair)
            && at
                .last()
                .is_some_and(|&a| a <= length - clear - half + hair);
        let clear_of_others = at.iter().all(|&a| {
            others
                .iter()
                .all(|other| (other.from - (a + half)).max((a - half) - other.to) >= gap - hair)
        });
        if !(in_order && on_track && clear_of_others) {
            return None;
        }
        for (on, a) in mine.into_iter().zip(at) {
            out.push((on.id, point_along(world, railway, a)?));
        }
    }
    Some(out)
}

/// Where a Station with platforms `long` units long both sides would
/// go `along` the railway `railway` (units from its first point), or why
/// it can't.
pub fn station_footprint(
    world: &World,
    railway: InstanceId,
    along: f64,
    long: f64,
) -> Result<Footprint, TooClose> {
    footprint(world, railway, along, long, Platforms::Both, None)
}

/// Where the Station `station`'s platforms would go moved to `along`
/// `railway`: kept clear of the railway's ends and of every other station
/// on it (not of itself, where it stands now).
pub fn moved_footprint(
    world: &World,
    station: InstanceId,
    railway: InstanceId,
    along: f64,
) -> Result<Footprint, TooClose> {
    let settings = world
        .get(station)
        .and_then(StationSettings::of)
        .ok_or(TooClose::NoRailway)?;
    footprint(
        world,
        railway,
        along,
        settings.length,
        settings.platforms,
        Some(station),
    )
}

/// Where platforms `long` units long on `sides` would go `along`
/// `railway`, kept clear of every station on it but `skip`.
fn footprint(
    world: &World,
    railway: InstanceId,
    along: f64,
    long: f64,
    sides: Platforms,
    skip: Option<InstanceId>,
) -> Result<Footprint, TooClose> {
    let line = RailLine::of(world, railway).ok_or(TooClose::NoRailway)?;
    let length = line.length();
    let (from, to) = (along - long / 2.0, along + long / 2.0);
    let clear = u(END_CLEAR);
    if from < clear || to > length - clear {
        let metres = from.min(length - to).max(0.0) * 0.35;
        return Err(TooClose::NearEnd { metres });
    }
    for other in stations_on(world, railway) {
        if Some(other.id) == skip {
            continue;
        }
        let gap = (other.from - to).max(from - other.to);
        if gap < u(STATION_GAP) {
            return Err(TooClose::NearStation {
                name: other.name,
                metres: gap.max(0.0) * 0.35,
            });
        }
    }
    let (left, right, outline) = platform_tops(&line, from, to, sides);
    Ok(Footprint {
        from,
        to,
        left,
        right,
        outline,
    })
}

/// How wide platforms on `sides` from `from` to `to` along `line` are on
/// the left and right (units, 0 where there's none), and their tops as
/// quads a metre or two long.
fn platform_tops(
    line: &RailLine,
    from: f64,
    to: f64,
    sides: Platforms,
) -> (f64, f64, Vec<[DVec3; 4]>) {
    let middles = super::track_middles(&line.path);
    let top = super::rail_top(&line.path) + u(HEIGHT);
    let edge_of = |side: f64| {
        middles
            .iter()
            .copied()
            .fold(f64::MIN, |m, x| m.max(x * side))
            * side
            + side * u(EDGE)
    };
    let mut outline = Vec::new();
    let (mut left, mut right) = (0.0, 0.0);
    let steps = ((to - from) / u(2.0)).ceil().max(1.0) as usize;
    for &side in sides_of(sides) {
        if side > 0.0 {
            right = u(DEPTH);
        } else {
            left = u(DEPTH);
        }
        let (edge, back) = (edge_of(side), edge_of(side) + side * u(DEPTH));
        let at = |along: f64, x: f64| {
            let (p, _, r, _) = super::frame_at(&line.line, &line.alongs, along)?;
            Some(p + r * x + DVec3::Y * top)
        };
        for k in 0..steps {
            let (a, b) = (
                from + (to - from) * k as f64 / steps as f64,
                from + (to - from) * (k + 1) as f64 / steps as f64,
            );
            if let (Some(p0), Some(p1), Some(p2), Some(p3)) =
                (at(a, edge), at(b, edge), at(b, back), at(a, back))
            {
                outline.push([p0, p1, p2, p3]);
            }
        }
    }
    (left, right, outline)
}

/// Where a Station's platforms `long` units long would be `along` the railway
/// `railway` if they were allowed there (kept on the railway), as
/// [`Footprint::outline`]'s quads: for a ghost of one that doesn't fit.
pub fn refused_outline(
    world: &World,
    railway: InstanceId,
    along: f64,
    long: f64,
) -> Vec<[DVec3; 4]> {
    let Some(line) = RailLine::of(world, railway) else {
        return Vec::new();
    };
    let (from, to) = span(along, long, line.length());
    platform_tops(&line, from, to, Platforms::Both).2
}

fn sides_of(platforms: Platforms) -> &'static [f64] {
    match platforms {
        Platforms::None => &[],
        Platforms::Right => &[1.0],
        Platforms::Left => &[-1.0],
        Platforms::Both => &[1.0, -1.0],
    }
}

/// A new Station named `name` on the railway `railway`, its middle
/// `along` it (units from its first point), in the Workspace, of the
/// default size with platforms on both sides. It's made at the next
/// update.
pub fn station_at(world: &mut World, railway: InstanceId, along: f64, name: &str) -> InstanceId {
    let at = RailLine::of(world, railway)
        .and_then(|line| super::frame_at(&line.line, &line.alongs, along))
        .map_or(DVec3::ZERO, |(p, ..)| p);
    let id = world
        .create(ClassName::Station)
        .expect("a Station can always be made");
    let _ = world.set_name(id, if name.is_empty() { "Station" } else { name });
    let _ = world.set_property(id, "StationName", Value::String(name.to_owned()));
    let _ = world.set_property(id, "Railway", Value::Instance(Some(railway)));
    let _ = world.set_property(id, "Position", Value::Vector3(vector3(at.as_vec3())));
    let workspace = world.workspace();
    let _ = world.set_parent(id, Some(workspace));
    id
}

/// A Station's platforms, as MeshParts in it.
pub(crate) fn make_station(world: &mut World, assets: &Assets, id: InstanceId) -> Outcome {
    let nothing = |problem: Option<String>| (Vec::new(), Vec::new(), problem);
    let Some(instance) = world.get(id) else {
        return nothing(None);
    };
    let name = instance.name().to_owned();
    let Some(settings) = StationSettings::of(instance) else {
        return nothing(None);
    };
    let Some((railway, line, along)) = railway_near(world, settings.railway, settings.position)
    else {
        return nothing(Some(format!(
            "The Station `{name}` has no railway to stand beside: draw a Terrain Path with a Track surface (Insert ▸ Terrain Path, preset Railway) and put the station on it."
        )));
    };
    let length = line.length();
    let (from, to) = span(along, settings.length, length);
    // Laid as the railway's own platforms are, along its line and cant.
    let mut path = line.path.clone();
    path.platforms = settings.platforms;
    path.platform_length = (to - from) as f32;
    path.platform_at = ((from + to) / 2.0 / length.max(1e-9)) as f32;
    path.station_name = settings.name.clone();
    path.platform_canopy = settings.canopy;
    let cant = Cant::new(&path, &line.line);
    let mut pieces = Vec::new();
    platforms::lay(&path, &line.line, length, &cant, &mut pieces);
    let problem = footprint(world, railway, (from + to) / 2.0, to - from, settings.platforms, Some(id))
        .err()
        .and_then(|why| match why {
            TooClose::NearStation { name: other, metres } => Some(format!(
                "The Station `{name}` is {metres:.0} m from `{other}` on the same railway: move one, so their platforms are at least {STATION_GAP:.0} m apart."
            )),
            TooClose::NearEnd { .. } | TooClose::NoRailway | TooClose::TooShort { .. } => None,
        });
    let (results, models) = add_pieces(
        world,
        assets,
        id,
        &path,
        &line.line,
        pieces,
        settings.can_collide,
    );
    (results, models, problem)
}

/// Each piece as a MeshPart in `id`, cut into stretches along `line` as
/// a road's are.
fn add_pieces(
    world: &mut World,
    assets: &Assets,
    id: InstanceId,
    path: &PathSettings,
    line: &[DVec3],
    pieces: Vec<Piece>,
    can_collide: bool,
) -> (Vec<InstanceId>, Vec<String>) {
    let (mut results, mut models) = (Vec::new(), Vec::new());
    for piece in pieces
        .into_iter()
        .flat_map(|piece| roads::chunks(piece, line))
    {
        let mut look = material_look(piece.material, piece.color);
        look.retroreflection = piece.retroreflection;
        look.wire_radius = crate::street_kit::wires::radius_of(piece.name);
        super::dress(piece.name, path, &mut look);
        let primitive = Primitive::new(
            piece.body.positions,
            piece.body.normals,
            piece.body.uvs,
            piece.body.indices,
            look,
        );
        let Ok(model) = Model::from_primitives_with_copies(vec![primitive], piece.body.pieces)
        else {
            continue;
        };
        let model_id = format!(
            ":runtime/station{}.glb",
            NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let (center, size) = (
            Vec3::from(model.center),
            roads::drawn_size(Vec3::from(model.size)),
        );
        assets.insert(&model_id, model);
        let mut properties = vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(model_id.clone())),
            ("Position", Value::Vector3(vector3(center))),
            ("Size", Value::Vector3(vector3(size))),
            ("Material", Value::Material(piece.material)),
            ("Color", Value::Color3(piece.color)),
            ("CanCollide", Value::Bool(piece.collides && can_collide)),
            ("CastShadow", Value::Bool(piece.shadow)),
        ];
        if !piece.variant.is_empty() {
            properties.push(("MaterialVariant", Value::String(piece.variant)));
        }
        results.extend(add_result(world, id, piece.name, properties));
        models.push(model_id);
    }
    (results, models)
}

#[cfg(test)]
#[path = "station_tests.rs"]
mod tests;
