//! A bus line's buses: City Buses (`vehicles::bus`) the TransitLine makes,
//! one for each its timetable runs ("Bus 1", "Bus 2", …), never saved,
//! driven along the road route by the line's timetable on the clock every
//! device shares, every part anchored and posed each frame, with the
//! Model's `PosedBy` set to the line while it does.
//!
//! At each stop it pulls in at the kerb, kneels (`Kneel`) and opens its
//! doors (`DoorsOpen` "Both") a second later, says outside where it goes,
//! and before it pulls away closes its doors ([`DOORS_CLOSE_BEFORE`]) and
//! stands up ([`KNEEL_UP_BEFORE`]); the vehicles thread's bus moves its
//! doors and kneels from those two attributes. Inside it says the line's
//! announcements (`announce::round` with [`Wording::bus`]): where it goes,
//! the next stop, each stop's name, doors closing. Its headsigns show the
//! line's badge and where this run goes.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use axcenity_assets::{Assets, Model, ModelMaterial};
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::{DMat3, DQuat, DVec3, Quat, Vec2, Vec3};

use super::announce::{self, Announcement, Announcer, Chime, Stops, Wording};
use super::route::{Route, point_at};
use super::signs::{Line, all_lines};
use super::timetable::{LineTimetable, Place};
use crate::rail::train::CARRIES_RIDERS;
use crate::signs::faces::{self, Face};
use crate::signs::{INCH, Mesh};
use crate::vehicles::{self, Vehicle};
use crate::{NEXT_MODEL, orientation_from_rotation, rotation_from_orientation, vector3};

/// Units in `metres`.
const fn u(metres: f64) -> f64 {
    metres / 0.35
}

/// Units either side of where a bus turns round on the spot over which
/// it fades out and in again.
const FADE: f64 = u(15.0);

/// Seconds after a bus stops that its doors open (it kneels as it stops).
pub const DOORS_OPEN_AFTER: f64 = 1.0;
/// Seconds before it pulls away that its doors close, and that it stands
/// up from kneeling (its doors take 1.8 s, its kneel 2 s).
pub const DOORS_CLOSE_BEFORE: f64 = 4.5;
pub const KNEEL_UP_BEFORE: f64 = 2.5;

/// How a bus brakes for a person in the road ahead of it: it stops this
/// far short of them (units), slowing at no more than [`BRAKING`] (units
/// per second, per second); and how far either side of its middle line,
/// and above the road, a person is in its way (units: its half width and
/// a character's half, so someone waiting on the kerb as it pulls in
/// isn't).
const STOPS_SHORT: f64 = u(2.0);
const BRAKING: f64 = u(3.0);
const IN_ITS_WAY: f64 = u(1.29 + 0.3);
const HIGH: f64 = u(3.2);

/// Metres inside a bus its speakers carry, and outside from its front door.
const INSIDE_HEARD: f64 = 9.0;
const OUTSIDE_HEARD: f64 = 15.0;

/// The folder a project keeps the City Bus's files in when one was
/// inserted, and where a line's buses find them made when not.
const PROJECT_FOLDER: &str = "assets/vehicles/City Bus";
const MADE_FOLDER: &str = ":runtime/transit-bus";

/// The City Bus, made once.
fn city_bus() -> &'static Vehicle {
    static BUS: OnceLock<Vehicle> = OnceLock::new();
    BUS.get_or_init(vehicles::bus::city_bus)
}

/// Where the bus's model files are: the project's own, when it has them
/// (inserted from Insert ▸ Vehicle, with their cabin maps), else made
/// into `assets` here.
fn bus_folder(assets: &Assets) -> &'static str {
    let body = format!("{PROJECT_FOLDER}/{}", vehicles::place::BODY_FILE);
    if assets.read_file(&body).is_ok() {
        return PROJECT_FOLDER;
    }
    // In memory there's no folder for the cabin's maps beside the models.
    for (name, bytes) in vehicles::place::plain_files(city_bus()) {
        let path = format!("{MADE_FOLDER}/{name}");
        if assets.insert_model_file(&path, bytes.clone()).is_err() {
            // Its script, beside the models.
            assets.insert_file(&path, bytes);
        }
    }
    vehicles::place::put_line_maps(assets, MADE_FOLDER);
    MADE_FOLDER
}

/// One part of a bus as it's posed: where it is in the bus's own frame
/// (units, the origin on the ground under the middle, front toward -Z).
struct Posed {
    part: InstanceId,
    at: DVec3,
    turn: DQuat,
    /// Whether it tips with the body as the bus kneels (not a wheel).
    kneels: bool,
    /// A door leaf its Mechanism moves: put on the bus only as the bus is
    /// made, so the Mechanism's hinge starts where the bus is; from then
    /// on the Mechanism swings it and carries it along with the body.
    moves_itself: bool,
}

/// What one stop's call looks like to a bus: which leg and stop, and
/// seconds into its round it arrives and leaves.
type Call = (usize, usize, f64, f64);

/// One bus of a line.
struct Bus {
    model: InstanceId,
    parts: Vec<Posed>,
    train: usize,
    inside: Announcer,
    outside: Announcer,
    /// The headsigns, and each leg's model for each.
    signs: Vec<(InstanceId, Vec<String>)>,
    /// What it shows and its attributes, as last set.
    leg: Option<usize>,
    doors: bool,
    kneel: bool,
    /// How far down it was (0 up, 1 knelt) when `kneel` last changed, and
    /// when.
    kneel_from: (f64, f64),
    /// Its door leaves' Mechanisms.
    doors_of: Vec<InstanceId>,
    /// Every part of it and how see-through it is of itself, and how much
    /// of it shows now (1 all, 0 none: it's turning round out of sight).
    looks: Vec<(InstanceId, f64)>,
    shown: f64,
    /// Seconds it's been held up behind the timetable (braking for people
    /// in the road): it runs the timetable this much late.
    held: f64,
}

/// A line's buses and what they share.
struct BusLine {
    id: InstanceId,
    table: Arc<LineTimetable>,
    route: Arc<Route>,
    said: Arc<Vec<Announcement>>,
    calls: Vec<Call>,
    /// Where each leg goes, as the outside speaker says it.
    going: Vec<String>,
    buses: Vec<Bus>,
}

/// Every bus line's buses.
#[derive(Default)]
pub(crate) struct Buses {
    lines: Vec<BusLine>,
    assets: Option<Assets>,
    last: Option<f64>,
}

impl Buses {
    pub(crate) fn use_assets(&mut self, assets: &Assets) {
        self.assets = Some(assets.clone());
    }

    pub(crate) fn forget(&mut self, line: InstanceId) {
        self.lines.retain(|l| l.id != line);
    }

    /// What each bus last said inside and out.
    #[cfg(test)]
    pub(crate) fn said(&self) -> Vec<String> {
        let buses = self.lines.iter().flat_map(|l| &l.buses);
        buses
            .flat_map(|b| [b.inside.said.clone(), b.outside.said.clone()])
            .flatten()
            .collect()
    }

    /// Drives each bus to where the timetable has it `now`, in a game
    /// (`playing`): posed, its doors and kneel set at its stops, and what's
    /// due said.
    pub(crate) fn run(&mut self, world: &mut World, now: f64, playing: bool) {
        let step = self
            .last
            .filter(|&last| playing && now > last && now - last < 10.0);
        self.last = playing.then_some(now);
        let (Some(last), Some(assets)) = (step, self.assets.clone()) else {
            return;
        };
        let people = people(world);
        for line in &mut self.lines {
            for bus in &mut line.buses {
                // Where the timetable has it, as late as it's been held up,
                // unless that runs it into a person in the road.
                let was = line.table.phase(bus.train, last - bus.held);
                let wanted = line.table.phase(bus.train, now - bus.held);
                let phase = braked(&line.table, &line.route, was, wanted, now - last, &people);
                let late = bus.held;
                bus.held += wanted - phase;
                pose(world, bus, &line.table, &line.route, phase, now, false);
                fade(world, bus, &line.route, line.table.place(phase));
                show_leg(world, bus, line.table.place(phase).leg);
                // At a stop: kneel as it stops, doors a second later; doors
                // shut, then up again, before it pulls away.
                let call = line
                    .calls
                    .iter()
                    .find(|&&(_, _, arrive, leave)| phase >= arrive && phase < leave);
                let (kneel, doors) = call.map_or((false, false), |&(_, _, arrive, leave)| {
                    (
                        phase < leave - KNEEL_UP_BEFORE,
                        phase >= arrive + DOORS_OPEN_AFTER && phase < leave - DOORS_CLOSE_BEFORE,
                    )
                });
                if kneel != bus.kneel {
                    bus.kneel_from = (bus.down(now), now);
                    bus.kneel = kneel;
                    let _ = world.set_attribute(bus.model, "Kneel", Some(Value::Bool(kneel)));
                }
                if doors != bus.doors {
                    bus.doors = doors;
                    let open = if doors { "Both" } else { "None" };
                    let _ = world.set_attribute(
                        bus.model,
                        "DoorsOpen",
                        Some(Value::String(open.to_owned())),
                    );
                    // Its BusControls script does the same from DoorsOpen
                    // where scripts run; a made bus's may not.
                    for &mechanism in &bus.doors_of {
                        let _ = world.set_property(mechanism, "IsOpen", Value::Bool(doors));
                    }
                    // Outside, as the doors open: which line, where to.
                    if let Some(&(leg, _, _, _)) = call.filter(|_| doors)
                        && let Some(going) = line.going.get(leg)
                    {
                        bus.outside
                            .say(world, &assets, Chime::Attention, going, now);
                    }
                }
                bus.inside.follow(world, now);
                bus.outside.follow(world, now);
                let due = announce::due(
                    &line.said,
                    &line.table,
                    bus.train,
                    last - late,
                    now - bus.held,
                )
                .last();
                if let Some(said) = due {
                    let (chime, text) = (said.chime, said.text.clone());
                    bus.inside.say(world, &assets, chime, &text, now);
                }
            }
        }
    }
}

impl Bus {
    /// How far down it is `now`: 0 standing up, 1 knelt, easing between
    /// over the kneel's time.
    fn down(&self, now: f64) -> f64 {
        let (from, at) = self.kneel_from;
        let to = if self.kneel { 1.0 } else { 0.0 };
        let left = (from - to).abs();
        if left <= 0.0 {
            return to;
        }
        // The whole way takes KNEEL_TIME; part of it, that part.
        let t = ((now - at) / (vehicles::bus::KNEEL_TIME * left)).clamp(0.0, 1.0);
        let eased = t * t * (3.0 - 2.0 * t);
        from + (to - from) * eased
    }
}

/// Where every character is: each part straight under a Model with a
/// character controller or a Humanoid.
fn people(world: &World) -> Vec<DVec3> {
    let mut holders: Vec<InstanceId> = world
        .all_where(|class| class.is_character_controller() || class == ClassName::Humanoid)
        .filter_map(|id| world.get(id)?.parent())
        .collect();
    holders.sort_unstable();
    holders.dedup();
    holders
        .into_iter()
        .flat_map(|holder| {
            world
                .get(holder)
                .map(|h| h.children().to_vec())
                .unwrap_or_default()
        })
        .filter_map(|part| {
            let at = world.get(part)?.property("Position")?.as_vector3()?;
            Some(DVec3::new(at.x.into(), at.y.into(), at.z.into()))
        })
        .collect()
}

/// How far into its round (seconds) a bus that was at `was` goes this
/// step of `dt` seconds, when the timetable has it at `wanted`: there,
/// unless a person stands in its way ahead (of `people`), when it goes
/// no faster than lets it stop [`STOPS_SHORT`] of them.
fn braked(
    table: &LineTimetable,
    route: &Route,
    was: f64,
    wanted: f64,
    dt: f64,
    people: &[DVec3],
) -> f64 {
    // Standing at a stop, or round to the start of its round again.
    if wanted <= was || people.is_empty() {
        return wanted;
    }
    let (Some((at, turn)), Some((to, _))) = (frame(table, route, was), frame(table, route, wanted))
    else {
        return wanted;
    };
    let step = (to - at).length();
    let front = u(-vehicles::bus::FRONT);
    let back = turn.inverse();
    let Some(gap) = people
        .iter()
        .filter_map(|&p| {
            let p = back * (p - at);
            let ahead = -p.z - front;
            (p.x.abs() < IN_ITS_WAY && p.y > -u(1.0) && p.y < HIGH && ahead > -u(0.3))
                .then_some(ahead)
        })
        .reduce(f64::min)
    else {
        return wanted;
    };
    let room = (gap - STOPS_SHORT).max(0.0);
    let may = ((2.0 * BRAKING * room).sqrt() * dt).min(room);
    if step <= may {
        return wanted;
    }
    was + (wanted - was) * may / step
}

/// Fades `bus` out as it comes to where its route turns round on the
/// spot and in again after (`Leg::turns`), so nobody sees it spin.
fn fade(world: &mut World, bus: &mut Bus, route: &Route, place: Place) {
    let shown = route.legs.get(place.leg).map_or(1.0, |leg| {
        leg.turns
            .iter()
            .map(|&at| ((place.along - at).abs() / FADE).clamp(0.0, 1.0))
            .fold(1.0, f64::min)
    });
    if (shown - bus.shown).abs() < 0.02 && (shown < 1.0 || bus.shown == 1.0) {
        return;
    }
    bus.shown = shown;
    for &(part, own) in &bus.looks {
        let see_through = own + (1.0 - own) * (1.0 - shown);
        let _ = world.set_property(part, "Transparency", Value::Number(see_through));
    }
}

/// The level bus's frame at `phase`: where its middle is on the ground
/// and which way it faces.
fn frame(table: &LineTimetable, route: &Route, phase: f64) -> Option<(DVec3, DQuat)> {
    let place = table.place(phase);
    let leg = route.legs.get(place.leg)?;
    let end = leg.alongs.last().copied().unwrap_or(0.0);
    let at = point_at(&leg.line, &leg.alongs, place.along);
    let ahead = point_at(&leg.line, &leg.alongs, (place.along + u(3.0)).min(end));
    let behind = point_at(&leg.line, &leg.alongs, (place.along - u(3.0)).max(0.0));
    let forward =
        DVec3::new(ahead.x - behind.x, 0.0, ahead.z - behind.z).normalize_or(DVec3::NEG_Z);
    // Its front is -Z: +Z goes back, +X to its right (the kerb).
    let back = -forward;
    let right = DVec3::Y.cross(back).normalize_or(DVec3::X);
    let turn = DQuat::from_mat3(&DMat3::from_cols(right, DVec3::Y, back));
    Some((at, turn))
}

/// Puts each of `bus`'s parts where its frame has it `now`, the body
/// tipped toward the kerb as far as it's knelt; its door leaves too only
/// as it's made (`made`).
fn pose(
    world: &mut World,
    bus: &Bus,
    table: &LineTimetable,
    route: &Route,
    phase: f64,
    now: f64,
    made: bool,
) {
    let Some((at, turn)) = frame(table, route, phase) else {
        return;
    };
    let (shift, tip) = vehicles::bus::kneel_pose(bus.down(now));
    let shift = shift * u(1.0);
    for part in bus.parts.iter().filter(|part| made || !part.moves_itself) {
        let (local, local_turn) = if part.kneels {
            (tip * part.at + shift, tip * part.turn)
        } else {
            (part.at, part.turn)
        };
        let place = at + turn * local;
        let facing = (turn * local_turn).as_quat();
        let _ = world.set_property(
            part.part,
            "Position",
            Value::Vector3(vector3(place.as_vec3())),
        );
        let _ = world.set_property(
            part.part,
            "Orientation",
            Value::Vector3(orientation_from_rotation(facing)),
        );
    }
}

/// Shows on `bus`'s headsigns where leg `leg` goes.
fn show_leg(world: &mut World, bus: &mut Bus, leg: usize) {
    if bus.leg == Some(leg) {
        return;
    }
    bus.leg = Some(leg);
    for (part, models) in &bus.signs {
        if let Some(model) = models.get(leg).or(models.first()) {
            let _ = world.set_property(*part, "MeshId", Value::String(model.clone()));
        }
    }
}

/// A headsign's model showing `face`: a black plate `size` metres and a
/// centimetre thick, the lit face on its -Z side (its outside).
fn headsign_model(face: &Face, size: (f64, f64)) -> Option<Model> {
    let half = Vec3::new(u(size.0) as f32, u(size.1) as f32, u(0.01) as f32) / 2.0;
    let mut plate = Mesh::default();
    plate.cuboid(Vec3::ZERO, [Vec3::X, Vec3::Y, Vec3::Z], half.to_array());
    let mut lit = Mesh::default();
    let n = -Vec3::Z;
    // Seen from outside (looking toward +Z), its right is -X.
    let across = Vec3::Y.cross(n);
    let fit = Vec2::new(
        half.x * 2.0 / (face.size.x * INCH),
        half.y * 2.0 / (face.size.y * INCH),
    );
    let points: Vec<Vec3> = face
        .outline
        .iter()
        .map(|q| {
            n * (half.z + u(0.001) as f32) + (across * q.x * fit.x + Vec3::Y * q.y * fit.y) * INCH
        })
        .collect();
    let uvs: Vec<[f32; 2]> = face.outline.iter().map(|&q| face.uv.at(q)).collect();
    lit.polygon(&points, n, &uvs);
    let black = ModelMaterial {
        name: "HeadsignPlate".to_owned(),
        base_color: [0.02, 0.02, 0.02, 1.0],
        roughness: 0.3,
        ..ModelMaterial::default()
    };
    let screen = ModelMaterial {
        name: "Headsign".to_owned(),
        base_color: [1.0; 4],
        roughness: 0.25,
        base_color_texture: Some(face.image.clone()),
        emissive: [1.6; 3],
        emissive_texture: Some(face.image.clone()),
        ..ModelMaterial::default()
    };
    let primitives = [plate.primitive(black), lit.primitive(screen)]
        .into_iter()
        .flatten()
        .collect();
    Model::from_primitives_with_copies(primitives, Vec::new()).ok()
}

/// Where each leg of `line`'s route goes, as its headsigns show it and
/// its outside speaker says it.
fn destinations(line: &Line, route: &Route) -> Vec<String> {
    let name = |stop: usize| {
        line.route
            .stops
            .get(stop)
            .map_or_else(String::new, |s| s.name.clone())
    };
    route
        .legs
        .iter()
        .map(|leg| {
            if route.looped {
                leg.stops
                    .get(1)
                    .map_or_else(String::new, |s| format!("Loop via {}", name(s.stop)))
            } else {
                leg.stops.last().map_or_else(String::new, |s| name(s.stop))
            }
        })
        .collect()
}

/// A bus line's timetable and what its buses say once round.
pub(super) fn bus_round(lines: &[Line], k: usize) -> Option<(LineTimetable, Vec<Announcement>)> {
    let line = lines.get(k)?;
    let route = line.route.route.as_ref()?;
    let table = LineTimetable::new(route, &line.settings)?;
    let names: Vec<String> = line.route.stops.iter().map(|s| s.name.clone()).collect();
    let changes: Vec<Vec<String>> = names
        .iter()
        .map(|name| {
            lines
                .iter()
                .filter(|other| other.id != line.id)
                .filter(|other| other.route.stops.iter().any(|s| &s.name == name))
                .map(|other| other.settings.name.trim().to_owned())
                .collect()
        })
        .collect();
    let stops = Stops {
        names: &names,
        changes: &changes,
    };
    let said = announce::round(
        route,
        &table,
        line.settings.name.trim(),
        &stops,
        &Wording::bus(),
    );
    Some((table, said))
}

/// What the outside speaker says for each leg: "Copper Line to Harbor
/// Point."
fn outside_words(line: &Line, going: &[String]) -> Vec<String> {
    going
        .iter()
        .map(|to| format!("{} to {to}.", line.settings.name.trim()))
        .collect()
}

/// Every announcement the bus lines in `world` make, inside and out.
pub(crate) fn all_words(world: &World) -> Vec<String> {
    let lines = all_lines(world);
    let mut words = Vec::new();
    for (k, line) in lines.iter().enumerate() {
        if line.settings.mode.on_rails() {
            continue;
        }
        let Some(route) = &line.route.route else {
            continue;
        };
        words.extend(outside_words(line, &destinations(line, route)));
        if let Some((_, said)) = bus_round(&lines, k) {
            words.extend(said.into_iter().map(|s| s.text));
        }
    }
    words
}

/// Makes bus line `id`'s buses, posed where the timetable has them `now`,
/// and its headsigns' models (which it returns, for `Assets` to forget).
pub(crate) fn make_line_buses(
    world: &mut World,
    assets: &Assets,
    id: InstanceId,
    buses: &mut Buses,
    now: f64,
) -> (Vec<InstanceId>, Vec<String>) {
    buses.forget(id);
    let lines = all_lines(world);
    let Some(k) = lines
        .iter()
        .position(|l| l.id == id && !l.settings.mode.on_rails())
    else {
        return (Vec::new(), Vec::new());
    };
    let line = &lines[k];
    let (Some(route), Some((table, said))) = (line.route.route.clone(), bus_round(&lines, k))
    else {
        return (Vec::new(), Vec::new());
    };
    let going = destinations(line, &route);
    let badge = line.badge();
    let vehicle = city_bus();
    let folder = bus_folder(assets);
    // Each headsign's model for each leg, made once for every bus.
    let mut models: Vec<String> = Vec::new();
    let mut sign_models: HashMap<&'static str, Vec<String>> = HashMap::new();
    for spot in &vehicle.signs {
        let size = Vec2::new((spot.size.0 / 0.0254) as f32, (spot.size.1 / 0.0254) as f32);
        let mut per_leg = Vec::new();
        for to in &going {
            let words = if spot.name == "HeadsignRear" {
                ""
            } else {
                to.as_str()
            };
            let face = faces::headsign(&badge, words, size);
            let Some(model) = headsign_model(&face, spot.size) else {
                continue;
            };
            let model_id = format!(
                ":runtime/transitheadsign{}.glb",
                NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            );
            assets.insert(&model_id, model);
            models.push(model_id.clone());
            per_leg.push(model_id);
        }
        sign_models.insert(spot.name, per_leg);
    }
    let (route, table, said) = (Arc::new(route), Arc::new(table), Arc::new(said));
    let calls: Vec<Call> = table.stop_times().collect();
    let mut made = Vec::new();
    let mut running = Vec::new();
    for train in 0..table.trains {
        let model = vehicles::place::build(world, vehicle, folder, Vector3::new(0.0, 0.0, 0.0));
        let _ = world.set_name(model, format!("Bus {}", train + 1));
        if world.set_parent(model, Some(id)).is_err() {
            let _ = world.destroy(model);
            continue;
        }
        made.push(model);
        let _ = world.set_attribute(
            model,
            "PosedBy",
            Some(Value::String(line.settings.name.trim().to_owned())),
        );
        let parts = posed_parts(world, model);
        let body = world.find_first_child(model, "Body");
        // It runs by the clock, so after a slow frame it's further on than
        // a character is carried by what's under it: whoever stands on its
        // floor goes with it however far (`axcenity_character::CARRIES_RIDERS`).
        if let Some(body) = body {
            let _ = world.set_attribute(body, CARRIES_RIDERS, Some(Value::Bool(true)));
        }
        let side = world.find_first_child(model, "HeadsignSide");
        let inside = Announcer::new(
            world,
            body.unwrap_or(model),
            ("BusSpeaker", "BusVoice"),
            INSIDE_HEARD,
        );
        let outside = Announcer::new(
            world,
            side.or(body).unwrap_or(model),
            ("BusOutsideSpeaker", "BusOutsideVoice"),
            OUTSIDE_HEARD,
        );
        let signs = vehicle
            .signs
            .iter()
            .filter_map(|spot| {
                let part = world.find_first_child(model, spot.name)?;
                Some((
                    part,
                    sign_models.get(spot.name).cloned().unwrap_or_default(),
                ))
            })
            .collect();
        let mut bus = Bus {
            model,
            parts,
            train,
            inside,
            outside,
            signs,
            leg: None,
            doors: false,
            kneel: false,
            kneel_from: (0.0, now),
            doors_of: world.all_below(model, |class| class == ClassName::Mechanism),
            looks: world
                .all_below(model, |_| true)
                .into_iter()
                .filter_map(|part| {
                    let own = world.get(part)?.property("Transparency")?.as_number()?;
                    Some((part, own))
                })
                .collect(),
            shown: 1.0,
            held: 0.0,
        };
        let phase = table.phase(train, now);
        pose(world, &bus, &table, &route, phase, now, true);
        show_leg(world, &mut bus, table.place(phase).leg);
        running.push(bus);
    }
    buses.lines.push(BusLine {
        id,
        going: outside_words(line, &going),
        table,
        route,
        said,
        calls,
        buses: running,
    });
    (made, models)
}

/// Every part of the bus `model` that's posed, anchored and where it is
/// in the bus's frame (it was built at the origin, facing -Z). Parts
/// that move themselves (a door leaf with its Mechanism) are posed only
/// as the bus is made: left where the bus was built, a leaf's Mechanism
/// took that for its hinge, so in a game an open door stood some 35 m
/// from its bus (2026-12-30).
fn posed_parts(world: &mut World, model: InstanceId) -> Vec<Posed> {
    let ids = world.all_below(model, |_| true);
    // The wheels stay on the road as the body kneels.
    let wheels: Vec<InstanceId> = ids
        .iter()
        .filter_map(|&id| match world.get(id)?.property("WheelPart") {
            Some(Value::Instance(Some(part))) => Some(*part),
            _ => None,
        })
        .collect();
    let mut parts = Vec::new();
    for id in ids {
        let Some(instance) = world.get(id) else {
            continue;
        };
        if instance.property("Anchored").is_none() || instance.property("Size").is_none() {
            continue;
        }
        let moves_itself = instance.children().iter().any(|&c| {
            world
                .get(c)
                .is_some_and(|i| i.class() == ClassName::Mechanism)
        });
        let at = instance
            .property("Position")
            .and_then(Value::as_vector3)
            .map_or(DVec3::ZERO, |p| {
                DVec3::new(p.x.into(), p.y.into(), p.z.into())
            });
        let turn = instance
            .property("Orientation")
            .and_then(Value::as_vector3)
            .map_or(Quat::IDENTITY, |o| {
                rotation_from_orientation(Vec3::new(o.x, o.y, o.z))
            });
        let _ = world.set_property(id, "Anchored", Value::Bool(true));
        parts.push(Posed {
            part: id,
            at,
            turn: turn.as_dquat(),
            kneels: !wheels.contains(&id),
            moves_itself,
        });
    }
    parts
}

#[cfg(test)]
#[path = "buses_tests.rs"]
mod tests;
