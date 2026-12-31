//! A **Train** runs on a railway (a TerrainPath with a Track surface).
//! Its cars (the regional unit of [`super::stock`]) stand on the track
//! nearest its `Position`, the first car's cab toward the railway's last
//! point and the last car's toward its first. In a game it sets off
//! `Direction`, speeds up and slows down at a regional train's rate to
//! no more than its `Speed` (and the railway's `LineSpeed`), stops with
//! its middle at each station's platforms for `StopTime` seconds, and at
//! each end of the line waits as long and turns back, for good.
//!
//! Where it is is worked out afresh each frame from the seconds since it
//! set off (`Departed`, on the clock every device shares, set as the game
//! starts), so every device shows it in the same place and its settings
//! for how it runs never make it again. While editing it stands where it
//! was put.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Color3, EnumItem, InstanceId, Value, World};
use glam::{DMat3, DQuat, DVec3, Quat, Vec3};

use super::stock::{self, Layer, SeatWhich, Stock};
use crate::transit::route::Route;
use crate::transit::timetable::LineTimetable;
use crate::{NEXT_MODEL, Outcome, add_instance, add_result, orientation_from_rotation, vector3};

/// The properties that only say how it runs, so they're left out of
/// what it's made from.
pub(crate) const RUNNING: [&str; 4] = ["Speed", "StopTime", "StartDelay", "Departed"];

/// How fast it speeds up and slows down, m/s².
const ACCELERATION: f64 = 0.6;
/// How far short of each end of the line its end stops, metres (clear of
/// the buffer stops).
const END_MARGIN: f64 = 6.0;
/// The most cars a train takes.
const MOST_CARS: usize = 8;
/// The attribute every car's body carries, so a character standing in it
/// goes with it however far it ran in one frame: the character crate's
/// `CARRIES_RIDERS` (this crate doesn't depend on that one).
const CARRIES_RIDERS: &str = "CarriesRiders";
/// Metres out from a station's stop a train is pulling in from, while
/// the station's edge lights flash.
const ARRIVING: f64 = 150.0;

fn u(metres: f64) -> f64 {
    metres / 0.35
}

/// The railway it stands on: its line (units), each point's distance
/// along it on the flat, how far right of it its track is, and how its
/// track tilts at each point on a curve (`rail::line_tilts`; none on a
/// level track), so its cars ride the rails as they're laid.
#[derive(Clone)]
struct Track {
    line: Vec<DVec3>,
    alongs: Vec<f64>,
    right: f64,
    rail_top: f64,
    tilts: Vec<f64>,
}

impl Track {
    fn length(&self) -> f64 {
        self.alongs.last().copied().unwrap_or(0.0)
    }

    /// The rails' top over the middle of its track `along` units along,
    /// and the way along there.
    fn at(&self, along: f64) -> (DVec3, DVec3) {
        let along = along.clamp(0.0, self.length());
        let k = self
            .alongs
            .partition_point(|&a| a < along)
            .clamp(1, self.line.len() - 1);
        let (a, b) = (self.line[k - 1], self.line[k]);
        let span = (self.alongs[k] - self.alongs[k - 1]).max(1e-9);
        let t = ((along - self.alongs[k - 1]) / span).clamp(0.0, 1.0);
        let way = (b - a).normalize_or_zero();
        let right = DVec3::new(-way.z, 0.0, way.x).normalize_or_zero();
        // A canted track turns about its inner rail, so its middle rises.
        let lift = super::tilt_lift(self.tilt(along));
        (
            a.lerp(b, t) + right * self.right + DVec3::Y * (self.rail_top + lift),
            way,
        )
    }

    /// How its track tilts `along` units along (+ raises its right side).
    fn tilt(&self, along: f64) -> f64 {
        if self.tilts.len() != self.line.len() {
            return 0.0;
        }
        let along = along.clamp(0.0, self.length());
        let k = self
            .alongs
            .partition_point(|&a| a < along)
            .clamp(1, self.line.len() - 1);
        let span = (self.alongs[k] - self.alongs[k - 1]).max(1e-9);
        let t = ((along - self.alongs[k - 1]) / span).clamp(0.0, 1.0);
        self.tilts[k - 1] + (self.tilts[k] - self.tilts[k - 1]) * t
    }

    /// How far along its line the point nearest `p` is, and how far right
    /// of the line `p` is there.
    fn nearest(line: &[DVec3], alongs: &[f64], p: DVec3) -> (f64, f64) {
        let mut best = (f64::MAX, 0.0, 0.0);
        for (k, pair) in line.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let d = DVec3::new(b.x - a.x, 0.0, b.z - a.z);
            let t = (DVec3::new(p.x - a.x, 0.0, p.z - a.z).dot(d) / d.length_squared().max(1e-9))
                .clamp(0.0, 1.0);
            let on = a + (b - a) * t;
            let off = DVec3::new(p.x - on.x, 0.0, p.z - on.z);
            if off.length_squared() < best.0 {
                let right = DVec3::new(-d.z, 0.0, d.x).normalize_or_zero();
                best = (
                    off.length_squared(),
                    alongs[k] + (alongs[k + 1] - alongs[k]) * t,
                    off.dot(right),
                );
            }
        }
        (best.1, best.2)
    }
}

/// One run between stops, or a wait at one, in a round trip of the line.
#[derive(Clone, Copy, Debug)]
enum Leg {
    Wait { at: f64, seconds: f64 },
    Run { from: f64, to: f64, seconds: f64 },
}

/// How a train runs: its top speed and rate (units), and its round trip
/// from the first end to the last and back, starting with its wait at
/// the first.
#[derive(Clone, Debug)]
struct Timetable {
    speed: f64,
    rate: f64,
    legs: Vec<Leg>,
    period: f64,
}

impl Timetable {
    /// Seconds to run `distance` units from a stand to a stand.
    fn run_seconds(&self, distance: f64) -> f64 {
        let (v, a) = (self.speed, self.rate);
        if distance >= v * v / a {
            distance / v + v / a
        } else {
            2.0 * (distance / a).sqrt()
        }
    }

    /// How far it's gone `t` seconds into a run of `seconds` and
    /// `distance` units.
    fn run_distance(&self, distance: f64, seconds: f64, t: f64) -> f64 {
        let (v, a) = (self.speed, self.rate);
        let t = t.clamp(0.0, seconds);
        let speeding = (v / a).min(seconds / 2.0);
        let top = a * speeding;
        if t < speeding {
            a * t * t / 2.0
        } else if t > seconds - speeding {
            distance - a * (seconds - t).powi(2) / 2.0
        } else {
            top * speeding / 2.0 + top * (t - speeding)
        }
    }

    fn new(stops: &[f64], wait: f64, speed: f64, rate: f64) -> Timetable {
        let mut table = Timetable {
            speed,
            rate,
            legs: Vec::new(),
            period: 0.0,
        };
        let mut way: Vec<f64> = stops.to_vec();
        way.extend(stops.iter().rev().skip(1).copied());
        for pair in way.windows(2) {
            table.legs.push(Leg::Wait {
                at: pair[0],
                seconds: wait,
            });
            let seconds = table.run_seconds((pair[1] - pair[0]).abs());
            table.legs.push(Leg::Run {
                from: pair[0],
                to: pair[1],
                seconds,
            });
        }
        table.period = table
            .legs
            .iter()
            .map(|leg| match *leg {
                Leg::Wait { seconds, .. } | Leg::Run { seconds, .. } => seconds,
            })
            .sum();
        table
    }

    /// The same, waiting longer at a stop just before a level crossing
    /// (`crossings`: along, and how far either way a train is on the
    /// road) until its gates are down ([`crate::crossing_gates::hold_before`]),
    /// for a train `half` its length either way of its middle.
    fn holding_for(mut self, crossings: &[(f64, f64)], half: f64) -> Timetable {
        if crossings.is_empty() {
            return self;
        }
        let (speed, rate) = (self.speed, self.rate);
        let runs: Vec<(f64, f64)> = self
            .legs
            .iter()
            .filter_map(|leg| match *leg {
                Leg::Run { from, to, .. } => Some((from, to)),
                Leg::Wait { .. } => None,
            })
            .collect();
        let mut runs = runs.into_iter();
        for leg in &mut self.legs {
            if let Leg::Wait { seconds, .. } = leg
                && let Some(run) = runs.next()
            {
                let hold = crate::crossing_gates::hold_before(crossings, run, half, (speed, rate));
                *seconds = seconds.max(hold);
            }
        }
        self.period = self
            .legs
            .iter()
            .map(|leg| match *leg {
                Leg::Wait { seconds, .. } | Leg::Run { seconds, .. } => seconds,
            })
            .sum();
        self
    }

    /// Where it is `t` seconds into its round trip.
    fn at(&self, t: f64) -> f64 {
        let mut t = if self.period > 0.0 {
            t.rem_euclid(self.period)
        } else {
            0.0
        };
        for leg in &self.legs {
            match *leg {
                Leg::Wait { at, seconds } => {
                    if t < seconds {
                        return at;
                    }
                    t -= seconds;
                }
                Leg::Run { from, to, seconds } => {
                    if t < seconds {
                        let gone = self.run_distance((to - from).abs(), seconds, t);
                        return from + (to - from).signum() * gone;
                    }
                    t -= seconds;
                }
            }
        }
        self.legs.first().map_or(0.0, |leg| match *leg {
            Leg::Wait { at, .. } => at,
            Leg::Run { from, .. } => from,
        })
    }

    /// Where it is `t` seconds into its round trip, which way it's facing
    /// (toward the line's end), and, while it waits, where, how long it
    /// has waited and how long it waits there. Waiting, it faces the way
    /// it came for the first half of its wait and the way it'll go for
    /// the second, as a driver changes ends.
    fn state(&self, t: f64) -> State {
        let mut t = if self.period > 0.0 {
            t.rem_euclid(self.period)
        } else {
            0.0
        };
        let heading = |k: usize| match self.legs.get(k % self.legs.len().max(1)) {
            Some(&Leg::Run { from, to, .. }) => to > from,
            _ => true,
        };
        let n = self.legs.len();
        for (k, leg) in self.legs.iter().enumerate() {
            match *leg {
                Leg::Wait { at, seconds } => {
                    if t < seconds {
                        let forward = if t < seconds / 2.0 {
                            heading(k + n - 1)
                        } else {
                            heading(k + 1)
                        };
                        return State {
                            middle: at,
                            forward,
                            wait: Some((at, t, seconds)),
                        };
                    }
                    t -= seconds;
                }
                Leg::Run { from, to, seconds } => {
                    if t < seconds {
                        let gone = self.run_distance((to - from).abs(), seconds, t);
                        return State {
                            middle: from + (to - from).signum() * gone,
                            forward: to > from,
                            wait: None,
                        };
                    }
                    t -= seconds;
                }
            }
        }
        State {
            middle: self.at(0.0),
            forward: true,
            wait: None,
        }
    }

    /// Seconds into its round trip it gets to `stop` going `forward`.
    fn arrival(&self, stop: f64, forward: bool) -> f64 {
        let mut t = 0.0;
        for leg in &self.legs {
            match *leg {
                Leg::Wait { seconds, .. } => t += seconds,
                Leg::Run { from, to, seconds } => {
                    t += seconds;
                    if (to - stop).abs() < 1e-6 && (to > from) == forward {
                        return t;
                    }
                }
            }
        }
        // The first end, got to going back: the start of the trip.
        0.0
    }
}

/// What there's a model of, of a stock: a car (with a cab or not), a
/// door's leaf, a cab's lamps lit for leading or trailing (with its
/// unit's number), a seat
/// (which of its pair, and whether on the car's +Z side), or a bogie
/// (with lifeguards or not).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Kind {
    Car(Stock, bool, Layer),
    Leaf(Stock),
    Lamps(Stock, bool, u8, u16),
    Seat(Stock, SeatWhich, bool),
    Bogie(Stock, bool),
}

/// A model made: its id, middle and size.
#[derive(Clone)]
struct Made {
    id: String,
    center: Vec3,
    size: Vec3,
}

/// A car a Train made: its MeshPart (its body) and its model's middle,
/// the MeshParts of its other layers and their middles (see [`Layer`]),
/// whether it's turned (its cab toward the line's start), its seats, its
/// bogies (its front's then its back's: their MeshParts and models'
/// middles), its doors' leaves and, with a cab, its lamps.
struct Car {
    part: InstanceId,
    center: Vec3,
    layers: Vec<(InstanceId, Vec3)>,
    seats: Vec<Seat>,
    bogies: Vec<(InstanceId, Vec3)>,
    turned: bool,
    leaves: Vec<Leaf>,
    lamps: Option<Lamps>,
}

/// One of a car's seats: its MeshPart, its model's middle, and where it
/// stands in the car (metres) and how it's turned there, as
/// `train.rs`'s `put` takes them.
struct Seat {
    part: InstanceId,
    center: Vec3,
    offset: DVec3,
    turn: Quat,
}

/// A cab's lamps: their MeshPart, its model's middle, the headlights'
/// beam (a SpotLight in it) and the unit's number painted with them.
struct Lamps {
    part: InstanceId,
    center: Vec3,
    beam: Option<InstanceId>,
    unit: u8,
    /// What its destination display says, leading: on each leg of a line,
    /// or (a train's own) running on along its railway and back.
    signs: Vec<u16>,
}

/// One leaf of a car's doors: its MeshPart, which doorway (its middle
/// along the car, metres), which way it slides (+1 toward the car's
/// front) and on which side (+1 is the car's +Z).
struct Leaf {
    part: InstanceId,
    center: Vec3,
    doorway: f64,
    way: f64,
    side: f64,
}

/// What a Train, or a line's train, made, and how it runs.
struct Rig {
    /// What its cars are.
    stock: Stock,
    cars: Vec<Car>,
    /// Units between car middles.
    spacing: f64,
    drive: Drive,
    /// What's shown now: its middle, which way it faces, how far open
    /// its doors are, and on which leg of a line.
    shown: Option<(f64, bool, f64, usize)>,
    /// Its railway's platform edge lights (a metro station's), which
    /// flash as it pulls in, and whether they're shown now.
    edge_lights: Vec<InstanceId>,
    lights_on: bool,
}

/// What runs a train.
enum Drive {
    /// A Train's own settings, on one railway.
    Own(Own),
    /// A transit line's timetable: train `train` of `table`, on the
    /// line's legs.
    Line {
        table: Arc<LineTimetable>,
        train: usize,
        legs: Vec<LineLeg>,
    },
}

/// A Train run by its own settings.
struct Own {
    /// The sides of the line each stop's platforms stand on (seen from
    /// its start): left, right. None at the ends of the line.
    sides: Vec<(bool, bool)>,
    track: Track,
    /// Where its middle was put, which way it set off, where it stops.
    start: f64,
    forward: bool,
    stops: Vec<f64>,
    /// Its railway's LineSpeed, km/h (no limit when it has none).
    line_speed: f64,
    /// Where roads cross its railway at level crossings (along, and how
    /// far either way a train is on the road), and half its length.
    crossings: Vec<(f64, f64)>,
    half: f64,
}

/// One leg of a line's route as its trains run it, its track turned so
/// every leg runs the first leg's way (so the cars keep their order and
/// turn back between legs, the other cab leading): whether it's turned,
/// its length, and at each of its stops which sides' doors open (seen
/// from its track's start) and when the train comes and goes (seconds
/// into its round).
struct LineLeg {
    /// The leg's line run on by `reach` units at each end, so a train
    /// whose middle stands at an end stop still has track under it: along
    /// the railway it's on as far as that goes, then straight.
    track: Track,
    reach: f64,
    /// Where (along `track`) its middle may go, so every car stays on
    /// real track short of the buffer stops.
    middles: (f64, f64),
    reversed: bool,
    length: f64,
    doors: Vec<(bool, bool)>,
    times: Vec<(f64, f64)>,
}

/// Where a train's cars go in a frame: its track, middle, which way it
/// faces, how far open its doors are and on which sides (seen from the
/// track's start), whether they're closing, whether it's pulling in to
/// a station, and the leg it's on.
struct Frame<'a> {
    track: &'a Track,
    state: State,
    open: f64,
    platforms: (bool, bool),
    closing: bool,
    arriving: bool,
    leg: usize,
}

/// Seconds ahead [`Trains::ahead`] looks, and how often: as far as a
/// level crossing looks for a train coming, and a while longer to keep
/// its gates down for one close behind another.
pub(crate) const AHEAD: f64 = crate::crossing_gates::WARNING + crate::crossing_gates::KEEP_DOWN;
pub(crate) const AHEAD_STEP: f64 = 0.5;

/// Every Train's cars, and the car models they share.
#[derive(Default)]
pub(crate) struct Trains {
    rigs: HashMap<InstanceId, Rig>,
    assets: Option<Assets>,
    /// The models its cars, doors and lamps share.
    models: HashMap<Kind, Made>,
    /// What cabs' destination displays say, by the number a lamps'
    /// model is made for (`Kind::Lamps`); 0 says nothing.
    signs: Vec<String>,
}

impl Trains {
    pub(crate) fn use_assets(&mut self, assets: &Assets) {
        if !self.assets.as_ref().is_some_and(|old| old.same_as(assets)) {
            self.models.clear();
            self.assets = Some(assets.clone());
        }
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.rigs.remove(&id);
    }

    pub(crate) fn models(&self) -> impl Iterator<Item = &String> {
        self.models.values().map(|made| &made.id)
    }

    /// The number of the destination display that says `text`.
    fn sign(&mut self, text: &str) -> u16 {
        if self.signs.is_empty() {
            self.signs.push(String::new());
        }
        let text = text.trim();
        if let Some(k) = self.signs.iter().position(|s| s == text) {
            return k as u16;
        }
        self.signs.push(text.to_owned());
        (self.signs.len() - 1) as u16
    }

    /// The model of `kind`, made the first time.
    fn model(&mut self, kind: Kind) -> Option<Made> {
        if let Some(made) = self.models.get(&kind) {
            return Some(made.clone());
        }
        let assets = self.assets.as_ref()?;
        let fixture = match kind {
            Kind::Car(stock, cab, layer) => stock.car_layer(cab, layer),
            Kind::Leaf(stock) => stock.door_leaf(),
            Kind::Lamps(stock, leads, unit, sign) => {
                let shows = self.signs.get(usize::from(sign)).map_or("", String::as_str);
                stock.cab_front(leads, unit, shows)
            }
            Kind::Bogie(stock, guarded) => stock.bogie(guarded),
            Kind::Seat(..) => Default::default(),
        };
        let model = match kind {
            // A seat's simpler copies are made with it.
            Kind::Seat(stock, which, right) => {
                stock.seat_model(which, if right { 1.0 } else { -1.0 })?
            }
            _ => {
                let mut model = fixture.model()?;
                stock::thin_far(&fixture, &mut model);
                if let Kind::Car(_, _, layer) = kind {
                    model.drawn_within = layer.drawn_within();
                }
                model
            }
        };
        let id = format!(
            ":runtime/train{}.glb",
            NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let made = Made {
            id: id.clone(),
            center: Vec3::from(model.center),
            size: Vec3::from(model.size),
        };
        assets.insert(&id, model);
        self.models.insert(kind, made.clone());
        Some(made)
    }

    /// The car MeshParts of the train made in `holder`, front to back
    /// as first made: for what rides along with each car.
    // Only the tests read it yet; a speaker for each car will.
    #[allow(dead_code)]
    pub(crate) fn cars_of(&self, holder: InstanceId) -> Vec<InstanceId> {
        self.rigs
            .get(&holder)
            .map(|rig| rig.cars.iter().map(|car| car.part).collect())
            .unwrap_or_default()
    }

    /// How far along each of its route's legs the middle of the train
    /// made in `holder` goes (flat units, as the leg's own alongs run):
    /// short of the ends of its track, so no car passes the buffers.
    pub(crate) fn leg_reaches(&self, holder: InstanceId) -> Vec<(f64, f64)> {
        let Some(Drive::Line { legs, .. }) = self.rigs.get(&holder).map(|rig| &rig.drive) else {
            return Vec::new();
        };
        legs.iter()
            .map(|leg| {
                let (lo, hi) = (leg.middles.0 - leg.reach, leg.middles.1 - leg.reach);
                if leg.reversed {
                    (leg.length - hi, leg.length - lo)
                } else {
                    (lo, hi)
                }
            })
            .collect()
    }

    /// Where each car's bogies are in `world` (units), front then back, of
    /// the train made in `holder`: the rails' top under each one's middle,
    /// the way across it (its right), and where its wheels meet the rails
    /// (each wheelset's two treads): for tests measuring them against the
    /// rails.
    #[cfg(test)]
    pub(crate) fn bogies_of(
        &self,
        world: &World,
        holder: InstanceId,
    ) -> Vec<Vec<(DVec3, DVec3, [DVec3; 4])>> {
        let Some(rig) = self.rigs.get(&holder) else {
            return Vec::new();
        };
        let sizes = rig.stock.sizes();
        let (axle, tread) = (u(sizes.wheelsets), u(stock::TREAD));
        rig.cars
            .iter()
            .map(|car| {
                car.bogies
                    .iter()
                    .filter_map(|&(part, center)| {
                        let part = world.get(part)?;
                        let at = part.property("Position").and_then(Value::as_vector3)?;
                        let o = part.property("Orientation").and_then(Value::as_vector3)?;
                        let turn =
                            crate::rotation_from_orientation(Vec3::new(o.x, o.y, o.z)).as_dquat();
                        let origin = DVec3::new(f64::from(at.x), f64::from(at.y), f64::from(at.z))
                            - turn * center.as_dvec3();
                        let wheel =
                            |x: f64, z: f64| origin + turn * DVec3::new(x * axle, 0.0, z * tread);
                        let wheels = [
                            wheel(1.0, 1.0),
                            wheel(1.0, -1.0),
                            wheel(-1.0, 1.0),
                            wheel(-1.0, -1.0),
                        ];
                        Some((origin, turn * DVec3::Z, wheels))
                    })
                    .collect()
            })
            .collect()
    }

    /// Where each train shown is, for what it passes (a level crossing's
    /// signals): its cars' middles in order along it, and how far each
    /// car reaches either side of its middle (units).
    pub(crate) fn whereabouts(&self, world: &World) -> Vec<(InstanceId, Vec<DVec3>, f64)> {
        self.rigs
            .iter()
            .filter(|(_, rig)| rig.shown.is_some())
            .map(|(&id, rig)| {
                let middles = rig
                    .cars
                    .iter()
                    .filter_map(|car| {
                        let part = world.get(car.part)?;
                        let at = part.property("Position").and_then(Value::as_vector3)?;
                        let o = part.property("Orientation").and_then(Value::as_vector3)?;
                        let turn =
                            crate::rotation_from_orientation(Vec3::new(o.x, o.y, o.z)).as_dquat();
                        Some(
                            DVec3::new(f64::from(at.x), f64::from(at.y), f64::from(at.z))
                                - turn * car.center.as_dvec3(),
                        )
                    })
                    .collect();
                (id, middles, rig.spacing / 2.0)
            })
            .collect()
    }

    /// Where each train shown will be over the next [`AHEAD`] seconds from
    /// `now`, every [`AHEAD_STEP`]: its cars' middles in order along it at
    /// each step (the first now), and how far each car reaches either
    /// side of its middle (units). Every train runs by the shared clock
    /// (its own settings or its line's timetable), so a level crossing
    /// knows when each comes, even one standing at a station that will
    /// set off. While editing, a line's train stands where it's shown.
    pub(crate) fn ahead(
        &self,
        world: &World,
        now: f64,
        playing: bool,
    ) -> Vec<(InstanceId, Vec<Vec<DVec3>>, f64)> {
        let shown = self.whereabouts(world);
        shown
            .into_iter()
            .filter_map(|(id, here, reach)| {
                let rig = self.rigs.get(&id)?;
                let instance = world.get(id)?;
                let bogie = u(rig.stock.sizes().bogie_centres);
                let n = rig.cars.len();
                let steps = (AHEAD / AHEAD_STEP).round() as usize;
                let samples = (0..=steps)
                    .map(|k| {
                        let then = now + k as f64 * AHEAD_STEP;
                        match frame_of(&rig.drive, true, instance, then, playing) {
                            Some(frame) => rig
                                .cars
                                .iter()
                                .enumerate()
                                .map(|(c, car)| {
                                    let along = frame.state.middle
                                        + ((n as f64 - 1.0) / 2.0 - c as f64) * rig.spacing;
                                    car_at(frame.track, along, car.turned, bogie).0
                                })
                                .collect(),
                            _ => here.clone(),
                        }
                    })
                    .collect();
                Some((id, samples, reach))
            })
            .collect()
    }

    /// Puts each Train's cars where they are `now` (seconds of the shared
    /// clock): with `playing` each runs from when it set off, and with
    /// `leads` (the device running the game) one not yet set off sets off
    /// now; a device following waits for the time it set off. A line's
    /// train is wherever its line's timetable has it.
    pub(crate) fn run(&mut self, world: &mut World, now: f64, playing: bool, leads: bool) {
        self.rigs.retain(|&id, _| world.get(id).is_some());
        for (&id, rig) in &mut self.rigs {
            let Some(instance) = world.get(id) else {
                continue;
            };
            let can_collide = !matches!(instance.property("CanCollide"), Some(Value::Bool(false)));
            // A train run by its own settings sets off as the game starts.
            if let Drive::Own(_) = rig.drive
                && playing
                && leads
                && instance
                    .property("Departed")
                    .and_then(Value::as_number)
                    .unwrap_or(0.0)
                    <= 0.0
            {
                let _ = world.set_property(id, "Departed", Value::Number(now));
            }
            let Some(instance) = world.get(id) else {
                continue;
            };
            let Some(frame) = frame_of(&rig.drive, rig.shown.is_some(), instance, now, playing)
            else {
                continue;
            };
            // A metro station's edge lights flash as it pulls in, twice a
            // second.
            if !rig.edge_lights.is_empty() {
                let on = !frame.arriving || (now * 2.0).fract() < 0.5;
                if on != rig.lights_on {
                    rig.lights_on = on;
                    let hidden = Value::Number(if on { 0.0 } else { 1.0 });
                    for &part in &rig.edge_lights {
                        let _ = world.set_property(part, "Transparency", hidden.clone());
                    }
                }
            }
            let Frame {
                track,
                state,
                open,
                platforms: (left, right),
                closing,
                leg,
                ..
            } = frame;
            let shown = (state.middle, state.forward, open, leg);
            if let Some((middle, forward, doors, was_leg)) = rig.shown
                && (middle - shown.0).abs() < 1e-4
                && forward == shown.1
                && (doors - shown.2).abs() < 1e-4
                && was_leg == leg
            {
                continue;
            }
            let lamps_changed = rig
                .shown
                .is_none_or(|(_, forward, _, was_leg)| forward != shown.1 || was_leg != leg);
            let moving = |open: f64| open > 1e-4 && open < 0.999;
            let leaves_changed = rig
                .shown
                .is_none_or(|(_, _, was, _)| moving(was) != moving(open));
            // Closing: anyone in a doorway is put clear of the leaves.
            let riders = if closing && open > 0.0 {
                characters(world)
            } else {
                Vec::new()
            };
            rig.shown = Some(shown);
            // Which of its lamps' displays its leading cab shows: a line's
            // train's, its leg's; a train's own, which way it runs.
            let shows = match rig.drive {
                Drive::Line { .. } => leg,
                Drive::Own(_) => usize::from(!state.forward),
            };
            let n = rig.cars.len();
            let sizes = rig.stock.sizes();
            for (k, car) in rig.cars.iter().enumerate() {
                let along = state.middle + ((n as f64 - 1.0) / 2.0 - k as f64) * rig.spacing;
                let (place, turn) = car_at(track, along, car.turned, u(sizes.bogie_centres));
                let put = |world: &mut World,
                           part: InstanceId,
                           offset: DVec3,
                           turn: Quat,
                           center: Vec3| {
                    let origin = place.as_vec3() + turn * (offset / 0.35).as_vec3();
                    let _ = world.set_property(
                        part,
                        "Position",
                        Value::Vector3(vector3(origin + turn * center)),
                    );
                    let _ = world.set_property(
                        part,
                        "Orientation",
                        Value::Vector3(orientation_from_rotation(turn)),
                    );
                };
                put(world, car.part, DVec3::ZERO, turn, car.center);
                for &(part, center) in &car.layers {
                    put(world, part, DVec3::ZERO, turn, center);
                }
                for seat in &car.seats {
                    put(world, seat.part, seat.offset, turn * seat.turn, seat.center);
                }
                // Each bogie pivots under the car: turned to the track
                // between its own two wheelsets, so on a curve its wheels
                // stay on the rails where the car's body cuts across.
                for (&(part, center), s) in car.bogies.iter().zip([1.0, -1.0]) {
                    let (at, bogie_turn) = bogie_at(track, along, car.turned, s, &sizes);
                    let _ = world.set_property(
                        part,
                        "Position",
                        Value::Vector3(vector3(at.as_vec3() + bogie_turn * center)),
                    );
                    let _ = world.set_property(
                        part,
                        "Orientation",
                        Value::Vector3(orientation_from_rotation(bogie_turn)),
                    );
                }
                // The doors on a platform's side: the car's +Z is the
                // line's right, or its left when the car is turned.
                for leaf in &car.leaves {
                    let on_right = (leaf.side > 0.0) != car.turned;
                    let opens = if on_right { right } else { left };
                    let offset = leaf_offset(
                        &sizes,
                        leaf.doorway,
                        leaf.way,
                        leaf.side,
                        if opens { open } else { 0.0 },
                    );
                    // A leaf on the -Z side is the +Z one turned round, so
                    // its offset (in the car's space) is turned back first.
                    let (offset, leaf_turn) = if leaf.side > 0.0 {
                        (offset, turn)
                    } else {
                        (
                            DVec3::new(-offset.x, offset.y, -offset.z),
                            turn * Quat::from_rotation_y(std::f32::consts::PI),
                        )
                    };
                    put(world, leaf.part, offset, leaf_turn, leaf.center);
                    // A leaf on its way collides with nothing, so it
                    // never shoves or snags anyone; open or shut it does.
                    if leaves_changed {
                        let collides = can_collide && !(opens && moving(open));
                        let _ = world.set_property(leaf.part, "CanCollide", Value::Bool(collides));
                    }
                }
                for (parts, at) in &riders {
                    for &doorway in sizes.doorways {
                        for side in [-1.0, 1.0] {
                            let on_right = (side > 0.0) != car.turned;
                            if !(if on_right { right } else { left }) {
                                continue;
                            }
                            if let Some(by) =
                                clear_of_doorway(&sizes, place, turn, *at, doorway, side)
                            {
                                shift(world, parts, by);
                            }
                        }
                    }
                }
                if let Some(lamps) = &car.lamps {
                    put(world, lamps.part, DVec3::ZERO, turn, lamps.center);
                    if lamps_changed {
                        let leads = state.forward != car.turned;
                        let sign = if leads {
                            lamps.signs.get(shows).copied().unwrap_or(0)
                        } else {
                            0
                        };
                        if let Some(made) = self
                            .models
                            .get(&Kind::Lamps(rig.stock, leads, lamps.unit, sign))
                        {
                            let _ = world.set_property(
                                lamps.part,
                                "MeshId",
                                Value::String(made.id.clone()),
                            );
                        }
                        if let Some(beam) = lamps.beam {
                            let _ = world.set_property(beam, "Enabled", Value::Bool(leads));
                        }
                    }
                }
            }
        }
    }
}

/// What a train shows `now` (seconds of the shared clock), as `drive`
/// runs it, `instance` being its Train (for its own settings); `None`
/// while editing a line's train already `shown`, which stays put.
fn frame_of<'a>(
    drive: &'a Drive,
    shown: bool,
    instance: &axcenity_core::Instance,
    now: f64,
    playing: bool,
) -> Option<Frame<'a>> {
    Some(match drive {
        Drive::Own(own) => {
            let number = |name: &str, or: f64| {
                instance
                    .property(name)
                    .and_then(Value::as_number)
                    .unwrap_or(or)
            };
            let (departed, speed, wait, delay) = (
                number("Departed", 0.0),
                number("Speed", 100.0),
                number("StopTime", 30.0),
                number("StartDelay", 0.0),
            );
            own_frame(own, (departed, speed, wait, delay), now, playing)
        }
        Drive::Line { table, train, legs } => {
            // While editing it stays where it was first shown, as
            // its line's speakers do.
            if !playing && shown {
                return None;
            }
            let phase = table.phase(*train, now);
            let place = table.place(phase);
            let leg = legs.get(place.leg)?;
            // Never past the real track's end or into its buffers.
            let middle = (leg.reach
                + if leg.reversed {
                    leg.length - place.along
                } else {
                    place.along
                })
            .clamp(leg.middles.0, leg.middles.1);
            let (open, closing, platforms) = match place.standing {
                Some(k) => {
                    let (arrive, leave) = leg.times.get(k).copied().unwrap_or((phase, phase));
                    let (into, seconds) = (phase - arrive, leave - arrive);
                    let open = doors_open(into, seconds);
                    let closing = into > seconds / 2.0 && open < 0.75;
                    (
                        open,
                        closing,
                        leg.doors.get(k).copied().unwrap_or((false, false)),
                    )
                }
                None => (0.0, false, (false, false)),
            };
            Frame {
                track: &leg.track,
                state: State {
                    middle,
                    forward: !leg.reversed,
                    wait: None,
                },
                open,
                platforms,
                closing,
                arriving: false,
                leg: place.leg,
            }
        }
    })
}

/// Where a Train run by its own settings is: `departed` (seconds of the
/// shared clock it set off, 0 before), at `speed` km/h, waiting `wait`
/// seconds at each stop, after `delay`.
fn own_frame(
    own: &Own,
    (departed, speed, wait, delay): (f64, f64, f64, f64),
    now: f64,
    playing: bool,
) -> Frame<'_> {
    let state = if playing && departed > 0.0 {
        let kmh = speed.clamp(5.0, 300.0).min(own.line_speed);
        let table = Timetable::new(
            &own.stops,
            wait.clamp(0.0, 3600.0),
            u(kmh / 3.6),
            u(ACCELERATION),
        )
        .holding_for(&own.crossings, own.half);
        state_at(
            &table,
            &own.stops,
            own.start,
            own.forward,
            now - departed - delay.max(0.0),
        )
    } else {
        State {
            middle: own.start,
            forward: own.forward,
            wait: None,
        }
    };
    // Its doors open at a station, never at the ends of the line.
    let station = |stop: f64| {
        own.stops.len() > 2
            && own.stops[1..own.stops.len() - 1]
                .iter()
                .any(|&s| (s - stop).abs() < 1e-6)
    };
    let open = match state.wait {
        Some((stop, into, seconds)) if station(stop) => doors_open(into, seconds),
        _ => 0.0,
    };
    let closing = match state.wait {
        Some((stop, into, seconds)) if station(stop) => into > seconds / 2.0 && open < 0.75,
        _ => false,
    };
    // Pulling in: from ARRIVING metres out until it stops.
    let arriving = state.wait.is_none()
        && own.stops.len() > 2
        && own.stops[1..own.stops.len() - 1].iter().any(|&stop| {
            let ahead = (stop - state.middle) * if state.forward { 1.0 } else { -1.0 };
            ahead > 0.0 && ahead < u(ARRIVING)
        });
    let platforms = match state.wait {
        Some((stop, ..)) => own
            .stops
            .iter()
            .position(|&s| (s - stop).abs() < 1e-6)
            .and_then(|k| own.sides.get(k).copied())
            .unwrap_or((false, false)),
        None => (false, false),
    };
    Frame {
        track: &own.track,
        state,
        open,
        platforms,
        closing,
        arriving,
        leg: 0,
    }
}

/// A headlight's beam: how wide (degrees, edge to edge) and how bright.
/// Lights fall off with the square of their distance in units, so a beam
/// that reaches 20 to 40 m down the track, striking it at a slant, needs
/// many times a lamp's brightness overhead (a streetlight's is 2 from
/// 8 m up) to light it as well as a street is lit between its lamps: at
/// 6 the track ahead stayed as dark as the night.
pub(super) const HEADLIGHT_ANGLE: f64 = 28.0;
pub(super) const HEADLIGHT_BRIGHTNESS: f64 = 60.0;

/// A saloon light that shines down and out only: everything under the
/// ceiling, not the ceiling.
fn saloon_down() -> [(&'static str, Value); 3] {
    [
        ("Direction", Value::Vector3(vector3(Vec3::NEG_Y))),
        ("Angle", Value::Number(150.0)),
        ("ConeSoftness", Value::Number(0.6)),
    ]
}

/// A light's settings in a part of a car whose model's middle is
/// `center`: at `at` (metres in the car's space), kept there as the part
/// moves; a headlight's beam `toward` a way, a saloon light (`None`) all
/// round. Neither casts shadows, so a train costs little to light.
fn light_properties(at: DVec3, center: Vec3, toward: Option<DVec3>) -> Vec<(&'static str, Value)> {
    let offset = (at / 0.35).as_vec3() - center;
    let mut properties = vec![
        ("SitsOnPart", Value::Bool(false)),
        ("Position", Value::Vector3(vector3(offset))),
        ("Shadows", Value::Bool(false)),
    ];
    match toward {
        Some(toward) => properties.extend([
            ("Direction", Value::Vector3(vector3(toward.as_vec3()))),
            ("Angle", Value::Number(HEADLIGHT_ANGLE)),
            ("ConeSoftness", Value::Number(0.5)),
            ("Range", Value::Number(u(70.0))),
            ("Brightness", Value::Number(HEADLIGHT_BRIGHTNESS)),
            ("Lumens", Value::Number(60_000.0)),
            ("Color", Value::Color3(Color3::new(1.0, 0.97, 0.9))),
        ]),
        None => properties.extend([
            ("Range", Value::Number(u(stock::SALOON_LIGHT_REACH))),
            ("Brightness", Value::Number(1.5)),
            ("Lumens", Value::Number(2_500.0)),
            ("Color", Value::Color3(Color3::new(1.0, 0.95, 0.86))),
        ]),
    }
    properties
}

/// Every character in the world: the parts its controller moves, and
/// their middle.
fn characters(world: &World) -> Vec<(Vec<InstanceId>, Vec3)> {
    let mut found = Vec::new();
    for controller in world.all_below(world.workspace(), ClassName::is_character_controller) {
        let Some(model) = world.get(controller).and_then(|c| c.parent()) else {
            continue;
        };
        let parts: Vec<(InstanceId, Vec3)> = world
            .descendants_iter(model)
            .filter_map(|id| {
                let instance = world.get(id)?;
                if !instance.class().is_base_part() {
                    return None;
                }
                let p = instance.property("Position")?.as_vector3()?;
                Some((id, Vec3::new(p.x, p.y, p.z)))
            })
            .collect();
        if parts.is_empty() {
            continue;
        }
        let middle = parts.iter().map(|&(_, p)| p).sum::<Vec3>() / parts.len() as f32;
        found.push((parts.into_iter().map(|(id, _)| id).collect(), middle));
    }
    found
}

/// How far to move a character whose middle is `at` so it's clear of a
/// car's closing doorway (its middle `doorway` metres along the car, on
/// `side`): standing in it, it's put inside the car if it's more in than
/// out, or out on the platform past the step if not. `None` when it's
/// not in the doorway.
fn clear_of_doorway(
    sizes: &stock::Sizes,
    place: DVec3,
    turn: Quat,
    at: Vec3,
    doorway: f64,
    side: f64,
) -> Option<Vec3> {
    let local = (turn.inverse() * (at - place.as_vec3())).as_dvec3() * 0.35;
    let out = side * local.z;
    let inside = (local.x - doorway).abs() < sizes.door_half + 0.25
        && out > 0.95
        && out < sizes.step_out + 0.3
        && local.y > 0.4
        && local.y < sizes.door_top + 0.5;
    if !inside {
        return None;
    }
    let to = if out < sizes.half_width - 0.05 {
        0.85
    } else {
        sizes.step_out + 0.55
    };
    let by = DVec3::new(0.0, 0.0, side * (to - out)) / 0.35;
    Some(turn * by.as_vec3())
}

/// Moves each of `parts` by `by`.
fn shift(world: &mut World, parts: &[InstanceId], by: Vec3) {
    for &part in parts {
        if let Some(p) = world
            .get(part)
            .and_then(|i| i.property("Position"))
            .and_then(Value::as_vector3)
        {
            let moved = Vec3::new(p.x, p.y, p.z) + by;
            let _ = world.set_property(part, "Position", Value::Vector3(vector3(moved)));
        }
    }
}

/// Where the bogie at a car's front (`end` +1) or back (-1) stands and how
/// it's turned, of a car whose middle is `along` its track: on the track
/// its bogie centres ahead or behind, turned (as [`car_at`] turns a car)
/// to the line between its wheelsets, its outer end out from the car's
/// middle (see `Stock::bogie`).
fn bogie_at(
    track: &Track,
    along: f64,
    turned: bool,
    end: f64,
    sizes: &stock::Sizes,
) -> (DVec3, Quat) {
    // The car's front is toward the line's end unless it's turned.
    let way = if turned { -end } else { end };
    let at = along + way * u(sizes.bogie_centres);
    let (mut place, turn) = car_at(track, at, way < 0.0, u(sizes.wheelsets));
    // Its middle on the rails' top under it, not halfway between its
    // wheelsets' heights: where a track was laid with a step in it (an
    // older drawn-on curve starting as low as a buffer stop's top) it
    // tips over the step, its middle still on the rails.
    place.y = track.at(at).0.y;
    (place, turn)
}

/// Where a car whose middle is `along` its track stands (the rails' top
/// under its middle) and how it's turned: its front (+X) toward the line's
/// end, or its start when `turned`, level across, pitched with the line
/// between its bogies, `bogie` units either side of its middle.
fn car_at(track: &Track, along: f64, turned: bool, bogie: f64) -> (DVec3, Quat) {
    let (front, _) = track.at(along + bogie);
    let (back, way) = track.at(along - bogie);
    // A car's body rides on its two bogies: its middle halfway between
    // them, not on the track under its middle, which over a hump or a dip
    // is higher or lower than they are.
    let place = (front + back) / 2.0;
    let mut x = (front - back).normalize_or_zero();
    if x == DVec3::ZERO {
        x = way;
    }
    // Rolled with the track's cant: up leans toward its low side.
    let tilt = track.tilt(along);
    let (sin, cos) = tilt.atan().sin_cos();
    let flat = DVec3::new(x.x, 0.0, x.z).normalize_or_zero();
    let right = DVec3::new(-flat.z, 0.0, flat.x);
    let up = DVec3::Y * cos - right * sin;
    if turned {
        x = -x;
    }
    let z = x.cross(up).normalize_or_zero();
    let y = z.cross(x);
    let turn = DQuat::from_mat3(&DMat3::from_cols(x, y, z)).as_quat();
    (place, turn)
}

/// Where a train is at a moment, and what it's doing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct State {
    /// Where its middle is along its track.
    middle: f64,
    /// Whether it faces (and runs, or last ran) toward the line's end.
    forward: bool,
    /// While it waits at a stop: the stop, how long it's waited there,
    /// and how long it waits.
    wait: Option<(f64, f64, f64)>,
}

/// Where its middle is `t` seconds after it set off from `start`, going
/// `forward` (toward the line's end) first, between `stops` (the ends of
/// the line and the stations, in order along it).
#[cfg(test)]
fn where_at(table: &Timetable, stops: &[f64], start: f64, forward: bool, t: f64) -> f64 {
    state_at(table, stops, start, forward, t).middle
}

/// [`where_at`], with which way it faces and whether it waits.
fn state_at(table: &Timetable, stops: &[f64], start: f64, forward: bool, t: f64) -> State {
    let standing = State {
        middle: start,
        forward,
        wait: None,
    };
    if stops.len() < 2 || t <= 0.0 {
        return standing;
    }
    // First on to the next stop the way it's going.
    let ahead = |forward: bool| {
        if forward {
            stops.iter().copied().find(|&s| s > start + 1e-6)
        } else {
            stops.iter().rev().copied().find(|&s| s < start - 1e-6)
        }
    };
    let (first, forward) = match ahead(forward) {
        Some(stop) => (stop, forward),
        None => match ahead(!forward) {
            Some(stop) => (stop, !forward),
            None => return standing,
        },
    };
    let seconds = table.run_seconds((first - start).abs());
    if t < seconds {
        let gone = table.run_distance((first - start).abs(), seconds, t);
        return State {
            middle: start + (first - start).signum() * gone,
            forward,
            wait: None,
        };
    }
    table.state(table.arrival(first, forward) + t - seconds)
}

/// How far open a station's doors are, 0 to 1, `into` seconds into a
/// wait of `seconds`: opening over 2.5 s from a second after it stops,
/// shut 1 s before it leaves.
fn doors_open(into: f64, seconds: f64) -> f64 {
    let opening = ((into - 1.0) / 2.5).clamp(0.0, 1.0);
    let closing = ((seconds - 1.0 - into) / 2.5).clamp(0.0, 1.0);
    opening.min(closing)
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where a door leaf is, `open` (0 to 1) of the way open, in its car's
/// space (metres): first out from the side (or in, for a door that
/// slides into the wall), then along it away from the doorway's middle.
fn leaf_offset(sizes: &stock::Sizes, doorway: f64, way: f64, side: f64, open: f64) -> DVec3 {
    let out = sizes.leaf_out * smoothstep(0.0, 0.3, open);
    let slide = (2.0 * sizes.leaf_half + 0.02) * smoothstep(0.25, 1.0, open);
    DVec3::new(doorway + way * (sizes.leaf_half + slide), 0.0, side * out)
}

/// Feeds what `train` is made from into `hasher`: its own settings but
/// those for how it runs.
pub(crate) fn inputs(world: &World, train: InstanceId, hasher: &mut impl Hasher) {
    let Some(instance) = world.get(train) else {
        return;
    };
    for (name, value) in instance.properties() {
        if !RUNNING.contains(&name) {
            name.hash(hasher);
            format!("{value:?}").hash(hasher);
        }
    }
}

/// A train's `cars` of `stock`, as MeshParts named Car1, Car2, … in
/// `parent`: a cab at each end, the first facing its track's end and lit
/// to lead when it runs `forward`; each with its doors' leaves, its saloon
/// lights, and each cab its lamps. With the parts made.
fn add_cars(
    world: &mut World,
    id: InstanceId,
    (stock, cars, unit, signs): (Stock, usize, u8, Vec<u16>),
    forward: bool,
    can_collide: &Value,
    trains: &mut Trains,
) -> Option<(Vec<Car>, Vec<InstanceId>)> {
    let sizes = stock.sizes();
    // The cars: a cab at each end, the first facing the line's end; each
    // with its doors' leaves, and each cab its lamps.
    let (Some(leaf), Some(_)) = (
        trains.model(Kind::Leaf(stock)),
        trains.model(Kind::Lamps(stock, false, unit, 0)),
    ) else {
        return None;
    };
    // Its leading cab's lamps saying where each leg goes.
    let signs = if signs.is_empty() { vec![0] } else { signs };
    for &sign in &signs {
        trains.model(Kind::Lamps(stock, true, unit, sign))?;
    }
    let mut made = Vec::new();
    let mut results = Vec::new();
    for k in 0..cars {
        let cab = k == 0 || k == cars - 1;
        let model = trains.model(Kind::Car(stock, cab, Layer::Body))?;
        let turned = k == cars - 1 && cars > 1;
        let part = |world: &mut World, name: String, made: &Made| {
            add_result(
                world,
                id,
                &name,
                vec![
                    ("Anchored", Value::Bool(true)),
                    ("MeshId", Value::String(made.id.clone())),
                    ("Size", Value::Vector3(vector3(made.size))),
                    ("CanCollide", can_collide.clone()),
                ],
            )
        };
        let Some(car) = part(world, format!("Car{}", k + 1), &model) else {
            continue;
        };
        // It runs by the clock, so after a slow frame it's further on than
        // a part that was put somewhere: its riders still go with it
        // (`axcenity_character::CARRIES_RIDERS`).
        let _ = world.set_attribute(car, CARRIES_RIDERS, Some(Value::Bool(true)));
        results.push(car);
        // Its other layers, which ride with it and collide with nothing
        // (the body holds its collision).
        let mut layers = Vec::new();
        for layer in &Layer::ALL[1..] {
            let Some(made) = trains.model(Kind::Car(stock, cab, *layer)) else {
                continue;
            };
            let name = format!("Car{}{layer:?}", k + 1);
            if let Some(piece) = add_result(
                world,
                id,
                &name,
                vec![
                    ("Anchored", Value::Bool(true)),
                    ("MeshId", Value::String(made.id.clone())),
                    ("Size", Value::Vector3(vector3(made.size))),
                    ("CanCollide", Value::Bool(false)),
                ],
            ) {
                results.push(piece);
                layers.push((piece, made.center));
            }
        }
        // Its seats, each its own MeshPart of one of a few seat models, so
        // the renderer draws them together and each near one finely. A
        // seat facing the car's back is the other side's turned round.
        // Its bogies, front then back: one model (the back's the front's
        // turned round), a cab's front one with lifeguards.
        let mut bogies = Vec::new();
        for (end, guarded) in [(1, cab), (2, false)] {
            let Some(made) = trains.model(Kind::Bogie(stock, guarded)) else {
                continue;
            };
            let Some(piece) = add_result(
                world,
                id,
                &format!("Car{}Bogie{end}", k + 1),
                vec![
                    ("Anchored", Value::Bool(true)),
                    ("MeshId", Value::String(made.id.clone())),
                    ("Size", Value::Vector3(vector3(made.size))),
                    ("CanCollide", Value::Bool(false)),
                ],
            ) else {
                continue;
            };
            results.push(piece);
            bogies.push((piece, made.center));
        }
        let mut seats = Vec::new();
        for (n, place) in stock.seat_places().into_iter().enumerate() {
            let ahead = place.facing > 0.0;
            let right = (place.side > 0.0) == ahead;
            let Some(made) = trains.model(Kind::Seat(stock, place.which, right)) else {
                continue;
            };
            let name = format!("Car{}Seat{}", k + 1, n + 1);
            let Some(piece) = add_result(
                world,
                id,
                &name,
                vec![
                    ("Anchored", Value::Bool(true)),
                    ("MeshId", Value::String(made.id.clone())),
                    ("Size", Value::Vector3(vector3(made.size))),
                    ("CanCollide", Value::Bool(false)),
                ],
            ) else {
                continue;
            };
            results.push(piece);
            let (offset, turn) = if ahead {
                (DVec3::new(place.back, 0.0, 0.0), Quat::IDENTITY)
            } else {
                (
                    DVec3::new(-place.back, 0.0, 0.0),
                    Quat::from_rotation_y(std::f32::consts::PI),
                )
            };
            seats.push(Seat {
                part: piece,
                center: made.center,
                offset,
                turn,
            });
        }
        // The lights that light its saloon, carried along with it.
        for at in stock.saloon_lights(cab) {
            let mut properties = light_properties(at, model.center, None);
            let reach = stock.saloon_light_reach(cab, at);
            for (name, value) in &mut properties {
                if *name == "Range" {
                    *value = Value::Number(u(reach));
                }
            }
            let class = if stock.saloon_lights_down() {
                properties.extend(saloon_down());
                ClassName::SpotLight
            } else {
                ClassName::PointLight
            };
            add_instance(world, car, class, "SaloonLight", properties);
        }
        let mut leaves = Vec::new();
        for &doorway in sizes.doorways {
            for side in [-1.0, 1.0] {
                for way in [-1.0, 1.0] {
                    if let Some(part) = part(world, format!("Car{}Door", k + 1), &leaf) {
                        results.push(part);
                        leaves.push(Leaf {
                            part,
                            center: leaf.center,
                            doorway,
                            way,
                            side,
                        });
                    }
                }
            }
        }
        let lamps = if cab {
            let leads = forward != turned;
            let sign = if leads { signs[0] } else { 0 };
            trains
                .model(Kind::Lamps(stock, leads, unit, sign))
                .and_then(|lit| {
                    let lamps = part(world, format!("Car{}Lamps", k + 1), &lit)?;
                    results.push(lamps);
                    // Its headlights' beam down the track, on when it leads.
                    let (at, toward) = stock.headlight();
                    let mut properties = light_properties(at, lit.center, Some(toward));
                    properties.push(("Enabled", Value::Bool(leads)));
                    let beam =
                        add_instance(world, lamps, ClassName::SpotLight, "Headlight", properties);
                    Some(Lamps {
                        part: lamps,
                        center: lit.center,
                        beam,
                        unit,
                        signs: signs.clone(),
                    })
                })
        } else {
            None
        };
        made.push(Car {
            part: car,
            center: model.center,
            layers,
            seats,
            bogies,
            turned,
            leaves,
            lamps,
        });
    }
    Some((made, results))
}

/// A Train's cars, as MeshParts named Car1, Car2, … in it.
pub(crate) fn make_train(
    world: &mut World,
    _assets: &Assets,
    id: InstanceId,
    trains: &mut Trains,
) -> Outcome {
    trains.forget(id);
    let nothing = |problem: Option<String>| (Vec::new(), Vec::new(), problem);
    let Some(instance) = world.get(id) else {
        return nothing(None);
    };
    let name = instance.name().to_owned();
    let position = instance
        .property("Position")
        .and_then(Value::as_vector3)
        .map_or(DVec3::ZERO, |v| {
            DVec3::new(f64::from(v.x), f64::from(v.y), f64::from(v.z))
        });
    let cars = instance
        .property("Cars")
        .and_then(Value::as_number)
        .map_or(2, |n| n.round().clamp(1.0, MOST_CARS as f64) as usize);
    let stock = match instance.property("Stock") {
        Some(Value::EnumItem(EnumItem { item, .. })) => Stock::named(item),
        _ => Stock::Regional,
    };
    let sizes = stock.sizes();
    let forward = !matches!(
        instance.property("Direction"),
        Some(Value::EnumItem(EnumItem { item, .. })) if item == "Backward"
    );
    let can_collide = instance
        .property("CanCollide")
        .cloned()
        .unwrap_or(Value::Bool(true));
    let chosen = match instance.property("Railway") {
        Some(Value::Instance(Some(railway))) => Some(*railway),
        _ => None,
    };
    // Its railway's line, and the track on it nearest where it was put.
    let Some((railway, rail_line, along)) = super::station::railway_near(world, chosen, position)
    else {
        return nothing(Some(format!(
            "The Train `{name}` has no railway to run on: draw a Terrain Path with a Track surface (Insert ▸ Terrain Path, preset Railway) and put the train on it."
        )));
    };
    let super::station::RailLine {
        line, alongs, path, ..
    } = rail_line;
    // Where roads cross it: it waits at a station just before one until
    // the crossing's gates are down.
    let crossings = crate::rail_crossings::level_crossings_along(world, &line);
    let (_, right) = Track::nearest(&line, &alongs, position);
    let middles = super::track_middles(&path);
    let right = middles
        .iter()
        .copied()
        .min_by(|a, b| (a - right).abs().total_cmp(&(b - right).abs()))
        .unwrap_or(0.0);
    let tilts = super::line_tilts(&path, &line);
    let track = Track {
        line,
        alongs,
        right,
        rail_top: super::rail_top(&path),
        tilts,
    };
    let length = track.length();
    let spacing = u(sizes.spacing);
    let half = ((cars as f64 - 1.0) * spacing + u(sizes.length)) / 2.0;
    let (low, high) = (half + u(END_MARGIN), length - half - u(END_MARGIN));
    if high <= low {
        return nothing(Some(format!(
            "The Train `{name}` doesn't fit on its railway: make the railway longer than {:.0} m, or give the train fewer Cars.",
            (2.0 * half) * 0.35 + 2.0 * END_MARGIN
        )));
    }
    let start = along.clamp(low, high);
    // Where it stops: each end of the line, and each station's middle on
    // the way, with the sides its platforms stand on.
    let stations = super::station::stations_on(world, railway);
    let mut stops = vec![low];
    let mut sides = vec![(false, false)];
    for station in &stations {
        let middle = station.middle().clamp(low, high);
        if middle - stops.last().copied().unwrap_or(low) > 1.0 && high - middle > 1.0 {
            stops.push(middle);
            sides.push(station.sides());
        }
    }
    stops.push(high);
    sides.push((false, false));
    // Its own unit number, the same each time it's made.
    let unit = stock::unit_for(&name, 0);
    // Its leading cab's display: the last named station each way it
    // runs (on along its railway first, then back).
    let named = || stations.iter().filter(|s| !s.name.trim().is_empty());
    let ends = [
        named().max_by(|a, b| a.middle().total_cmp(&b.middle())),
        named().min_by(|a, b| a.middle().total_cmp(&b.middle())),
    ];
    let signs = ends
        .map(|end| trains.sign(end.map_or("", |s| s.name.as_str())))
        .to_vec();
    let Some((made, results)) = add_cars(
        world,
        id,
        (stock, cars, unit, signs),
        forward,
        &can_collide,
        trains,
    ) else {
        return nothing(None);
    };
    trains.rigs.insert(
        id,
        Rig {
            stock,
            cars: made,
            spacing,
            drive: Drive::Own(Own {
                sides,
                track,
                start,
                forward,
                stops,
                crossings,
                half,
                line_speed: if path.line_speed > 0.0 {
                    f64::from(path.line_speed)
                } else {
                    f64::INFINITY
                },
            }),
            shown: None,
            // The railway's own station's, and each Station's on it.
            edge_lights: std::iter::once(railway)
                .chain(
                    stations
                        .iter()
                        .map(|station| station.id)
                        .filter(|&holder| holder != railway),
                )
                .filter_map(|holder| world.get(holder))
                .flat_map(|holder| holder.children().to_vec())
                .filter(|&c| {
                    world
                        .get(c)
                        .is_some_and(|c| c.name() == "PlatformEdgeLights")
                })
                .collect(),
            lights_on: true,
        },
    );
    (results, Vec::new(), None)
}

/// How a line's train runs its route: train `train` (from 0) of the
/// line's `table`, `cars` cars of `stock`.
pub(crate) struct RouteRun {
    pub table: Arc<LineTimetable>,
    pub train: usize,
    pub stock: Stock,
    pub cars: usize,
}

/// A line's train's cars, as MeshParts named Car1, Car2, … in `holder`
/// (the line's Model for that train), run by `run` along `route`: each
/// frame they stand where the line's timetable has the train, its doors
/// open at each stop on that stop's platform sides, and between legs it
/// turns back, the other cab leading. Its middle is the timetable's place.
pub(crate) fn make_on_route(
    world: &mut World,
    holder: InstanceId,
    route: &Route,
    run: RouteRun,
    trains: &mut Trains,
) -> Outcome {
    trains.forget(holder);
    let nothing = |problem: Option<String>| (Vec::new(), Vec::new(), problem);
    if route.legs.is_empty() || run.table.trains == 0 {
        return nothing(None);
    }
    let cars = run.cars.clamp(1, MOST_CARS);
    let sizes = run.stock.sizes();
    let reach = cars as f64 * u(sizes.spacing);
    let half = ((cars as f64 - 1.0) * u(sizes.spacing) + u(sizes.length)) / 2.0;
    let rails = Rails::of(world);
    let mut short = None;
    let times: Vec<(usize, usize, f64, f64)> = run.table.stop_times().collect();
    let legs: Vec<LineLeg> = route
        .legs
        .iter()
        .enumerate()
        .map(|(k, leg)| {
            // Every other leg of a line that turns back runs the other way.
            let reversed = !route.looped && k % 2 == 1;
            let length = leg.alongs.last().copied().unwrap_or(0.0);
            let (line, alongs) = if reversed {
                (
                    leg.line.iter().rev().copied().collect(),
                    leg.alongs.iter().rev().map(|a| length - a).collect(),
                )
            } else {
                (leg.line.clone(), leg.alongs.clone())
            };
            let (line, alongs, (before, after)) = rails.run_on(line, alongs, reach);
            // Every car on real track, its ends clear of the buffer stops.
            let margin = half + u(END_MARGIN);
            let (lo, hi) = (reach - before + margin, reach + length + after - margin);
            let middles = if lo <= hi {
                // How far short of an end stop's middle it has to stop: past
                // half a car its end car stands off the platform.
                let stops = leg.stops.iter().map(|stop| {
                    let at = if reversed {
                        length - stop.along
                    } else {
                        stop.along
                    };
                    (reach + at, stop.stop)
                });
                let ends = stops.fold(None, |ends, stop| match ends {
                    None => Some((stop, stop)),
                    Some((a, b)) => Some((
                        if stop.0 < a.0 { stop } else { a },
                        if stop.0 > b.0 { stop } else { b },
                    )),
                });
                if let Some((first, last)) = ends {
                    let (shift, stop) = if lo - first.0 > last.0 - hi {
                        (lo - first.0, first.1)
                    } else {
                        (last.0 - hi, last.1)
                    };
                    if shift > u(sizes.length) / 2.0 {
                        short.get_or_insert((shift * 0.35, Some(stop)));
                    }
                }
                (lo, hi)
            } else {
                short.get_or_insert(((lo - hi + half) * 0.35, None));
                let middle = (lo + hi) / 2.0;
                (middle, middle)
            };
            let tilts = rails.tilts_under(&line);
            let doors = leg
                .stops
                .iter()
                .map(|stop| {
                    if reversed {
                        (stop.right_doors, stop.left_doors)
                    } else {
                        (stop.left_doors, stop.right_doors)
                    }
                })
                .collect();
            let times = (0..leg.stops.len())
                .map(|stop| {
                    times
                        .iter()
                        .find(|t| t.0 == k && t.1 == stop)
                        .map_or((0.0, 0.0), |t| (t.2, t.3))
                })
                .collect();
            LineLeg {
                track: Track {
                    line,
                    alongs,
                    right: 0.0,
                    rail_top: 0.0,
                    tilts,
                },
                reach,
                middles,
                reversed,
                length,
                doors,
                times,
            }
        })
        .collect();
    if legs.iter().any(|leg| leg.track.line.len() < 2) {
        return nothing(None);
    }
    // Each of a line's trains its own unit number: counted on from the
    // line's first.
    let line = world
        .get(holder)
        .and_then(|holder| holder.parent())
        .and_then(|parent| world.get(parent))
        .map_or_else(String::new, |line| line.name().to_owned());
    let unit = stock::unit_for(&line, run.train);
    // What its leading cab's display says on each leg: the stop it runs
    // to, by its name as the line's signs show it.
    let stops = world
        .get(holder)
        .and_then(|holder| holder.parent())
        .map(|line| crate::transit::line_route(world, line).stops)
        .unwrap_or_default();
    let signs = route
        .legs
        .iter()
        .enumerate()
        .map(|(k, leg)| {
            let reversed = !route.looped && k % 2 == 1;
            let to = if reversed {
                leg.stops.iter().min_by(|a, b| a.along.total_cmp(&b.along))
            } else {
                leg.stops.iter().max_by(|a, b| a.along.total_cmp(&b.along))
            };
            let name = to
                .and_then(|to| stops.get(to.stop))
                .map_or("", |stop| stop.name.as_str());
            trains.sign(name)
        })
        .collect();
    let Some((made, results)) = add_cars(
        world,
        holder,
        (run.stock, cars, unit, signs),
        true,
        &Value::Bool(true),
        trains,
    ) else {
        return nothing(None);
    };
    trains.rigs.insert(
        holder,
        Rig {
            stock: run.stock,
            cars: made,
            spacing: u(run.stock.sizes().spacing),
            drive: Drive::Line {
                table: run.table,
                train: run.train,
                legs,
            },
            shown: None,
            edge_lights: Vec::new(),
            lights_on: true,
        },
    );
    // A line whose track ends too soon past an end stop for its trains.
    let problem = short.map(|(metres, stop)| {
        // The station by its name, as the line's signs show it.
        let line = world.get(holder).and_then(|i| i.parent());
        let name = stop
            .zip(line)
            .and_then(|(k, line)| crate::transit::line_route(world, line).stops.get(k).cloned())
            .map(|stop| stop.name)
            .filter(|name| !name.is_empty());
        let at = name.map_or("its line's end stop".to_owned(), |name| name);
        format!(
            "A train of {cars} cars doesn't fit on the track at {at}: lengthen the track {metres:.0} m past the station, or give the line fewer Cars."
        )
    });
    (results, Vec::new(), problem)
}

/// The railways a line's trains ride, to run its legs on along them past
/// their end stops and to tilt its cars as their tracks are canted: each
/// railway's line (units, the rails' top under its line's middle left
/// out) and how it tilts at each point.
struct Rails {
    railways: Vec<(Vec<DVec3>, Vec<f64>)>,
}

/// How near (units, seen from above) a leg's point must be to a railway's
/// line to be on it: half the widest double track and more.
const ON_RAILWAY: f64 = 30.0;

impl Rails {
    fn of(world: &World) -> Self {
        let railways = crate::transit::railways(world)
            .into_iter()
            .map(|(_, piece, path)| {
                let tilts = super::line_tilts(&path, &piece.line);
                (piece.line, tilts)
            })
            .collect();
        Self { railways }
    }

    /// The railway point nearest `p` seen from above, within
    /// [`ON_RAILWAY`]: which railway, which point.
    fn nearest(&self, p: DVec3) -> Option<(usize, usize)> {
        let mut best: Option<(f64, usize, usize)> = None;
        for (r, (line, _)) in self.railways.iter().enumerate() {
            for (k, q) in line.iter().enumerate() {
                let d = (p.x - q.x).powi(2) + (p.z - q.z).powi(2);
                if d < ON_RAILWAY * ON_RAILWAY && best.is_none_or(|b| d < b.0) {
                    best = Some((d, r, k));
                }
            }
        }
        best.map(|(_, r, k)| (r, k))
    }

    /// A railway's way (flat) at its point `k`.
    fn way(&self, r: usize, k: usize) -> DVec3 {
        let line = &self.railways[r].0;
        let (a, b) = (line[k.saturating_sub(1)], line[(k + 1).min(line.len() - 1)]);
        DVec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or_zero()
    }

    /// How each of `line`'s points tilts (+ raising its right side, seen
    /// along `line`): as the railway under it does, the other way when
    /// `line` runs against it.
    fn tilts_under(&self, line: &[DVec3]) -> Vec<f64> {
        (0..line.len())
            .map(|i| {
                let Some((r, k)) = self.nearest(line[i]) else {
                    return 0.0;
                };
                let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
                let way = DVec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or_zero();
                let tilt = self.railways[r].1.get(k).copied().unwrap_or(0.0);
                if way.dot(self.way(r, k)) < 0.0 {
                    -tilt
                } else {
                    tilt
                }
            })
            .collect()
    }

    /// The track `end` lies on, from `end` on the way `ahead` (flat) for
    /// `reach` units or until its railway ends: points as far right of
    /// the railway's line as `end` is, as high over it.
    fn ahead(&self, end: DVec3, ahead: DVec3, reach: f64) -> Vec<DVec3> {
        let Some((r, k)) = self.nearest(end) else {
            return Vec::new();
        };
        let line = &self.railways[r].0;
        let way = self.way(r, k);
        let right = DVec3::new(-way.z, 0.0, way.x);
        let (off, over) = ((end - line[k]).dot(right), end.y - line[k].y);
        let step: isize = if ahead.dot(way) >= 0.0 { 1 } else { -1 };
        let mut points = Vec::new();
        let (mut last, mut gone) = (end, 0.0);
        let mut j = k as isize;
        while gone < reach {
            j += step;
            if j < 0 || j as usize >= line.len() {
                break;
            }
            let j = j as usize;
            let w = self.way(r, j);
            let p = line[j] + DVec3::new(-w.z, 0.0, w.x) * off + DVec3::Y * over;
            // Only points past the end, the way it runs on.
            if (p - end).dot(ahead) <= 0.0 {
                continue;
            }
            gone += flat(last, p);
            points.push(p);
            last = p;
        }
        points
    }

    /// `line` (with its `alongs`) run on `reach` units past each end:
    /// along the railway it ends on as far as that goes, then straight
    /// and level. Its alongs counted from the new start, and how far
    /// real track reaches past each end.
    fn run_on(
        &self,
        line: Vec<DVec3>,
        alongs: Vec<f64>,
        reach: f64,
    ) -> (Vec<DVec3>, Vec<f64>, (f64, f64)) {
        let (Some(&first), Some(&second)) = (line.first(), line.get(1)) else {
            return (line, alongs, (0.0, 0.0));
        };
        let (last, before) = (line[line.len() - 1], line[line.len() - 2]);
        let way = |v: DVec3| DVec3::new(v.x, 0.0, v.z).normalize_or_zero();
        // Each end's real track, then straight on from its last point.
        let ends = [(first, way(first - second)), (last, way(last - before))].map(|(end, out)| {
            let mut points = self.ahead(end, out, reach);
            let mut real = 0.0;
            let mut at = end;
            for &p in &points {
                real += flat(at, p);
                at = p;
            }
            let real = real.min(reach);
            if real < reach {
                let on = points
                    .len()
                    .checked_sub(2)
                    .map_or(out, |k| way(points[k + 1] - points[k]));
                points.push(at + on * (reach - real));
            }
            (points, real)
        });
        let [(mut back, behind), (on, past)] = ends;
        back.reverse();
        let on_len = on.len();
        let mut joined = back;
        joined.extend(line);
        joined.extend(on);
        let alongs_of = crate::transit::route::alongs_of(&joined);
        // The leg's own alongs keep their places: its first point `reach`
        // along, whatever the run on before it measured.
        let first_at = joined.len() - alongs.len() - on_len;
        let shift = reach - alongs_of[first_at];
        let alongs: Vec<f64> = alongs_of.iter().map(|a| a + shift).collect();
        (joined, alongs, (behind, past))
    }
}

/// How far apart two points are seen from above.
fn flat(a: DVec3, b: DVec3) -> f64 {
    (b.x - a.x).hypot(b.z - a.z)
}

#[cfg(test)]
#[path = "train_tests.rs"]
mod tests;
