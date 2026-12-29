//! A bus line's stops as they stand by the road: a pole with the stop's
//! flag (its name and every line calling there) just ahead of where a
//! bus's front door stops, and, unless the stop's Shelter is off, the street kit's glass
//! shelter with a bench (`street_kit::transit`) beside it, facing the
//! road: at the back of the pavement when that leaves room to walk past,
//! else just behind it on the kit's concrete pad.
//!
//! Stops of bus lines on the same side of the same road within
//! [`SHARED`] of each other are one stop: the first line in the tree
//! calling there makes its sign and shelter, so two lines sharing a stop
//! share one set. Every line's settings and stops are among each line's
//! inputs (`signs::inputs`), so the sharing line makes them again when
//! another changes.

use axcenity_assets::{Assets, Model, Primitive};
use axcenity_core::{InstanceId, Value, World};
use glam::{DVec3, Vec3};

use super::route::{alongs_of, point_at};
use super::signs::{Line, Sign, all_lines, both_faces, face_look, hull, place, steel};
use super::{Mode, roads};
use crate::Outcome;
use crate::paths::{CURB_WIDTH, PathSettings};
use crate::signs::faces::{self, Badge};
use crate::signs::{INCH, Mesh};

/// Units in `metres`.
const fn u(metres: f64) -> f64 {
    metres / 0.35
}

/// How near two lines' stops are to be one stop.
pub(crate) const SHARED: f64 = u(6.0);
/// How far ahead of where a bus's middle stops the stop's sign stands:
/// just ahead of its front door (5.07 m ahead, 1.2 m wide), so whoever
/// waits by it is at the door but the pole is clear of the door's swing,
/// its ramp and anyone boarding in a wheelchair.
pub(crate) const SIGN_AHEAD: f64 = u(6.3);
/// The sign's pole: how far back from the kerb, how tall, how thick.
const POLE_BACK: f64 = u(0.6);
const POLE_TOP: f32 = u(3.0) as f32;
const POLE_RADIUS: f32 = u(0.03) as f32;
/// The flag's top over the pavement, and how far it stands off the pole.
const FLAG_TOP: f32 = u(2.9) as f32;
const FLAG_OFF: f32 = u(0.04) as f32;
/// The shelter's depth (the street kit's, 4.7 m long), how much pavement
/// it leaves to walk past in front of it, and how far along from where a
/// bus's middle stops its middle is (between the doors, behind the sign).
pub(crate) const SHELTER_DEPTH: f64 = u(1.78);
const WALK_KEPT: f64 = u(1.5);
const SHELTER_AHEAD: f64 = u(1.0);

/// Galvanized steel, the pole and its clamps.
const GALVANIZED: [f32; 3] = [0.6, 0.62, 0.62];

/// One stop as it stands: where on which road and side, the lines
/// calling there (indices into the lines), its name and whether it has a
/// shelter (the first line's stop's).
struct BusStop {
    road: usize,
    along: f64,
    right: bool,
    lines: Vec<usize>,
    name: String,
    shelter: bool,
}

/// Every bus stop of every bus line, those within [`SHARED`] of each
/// other on the same side of the same road as one.
fn bus_stops(world: &World, all: &[Line]) -> Vec<BusStop> {
    let mut stops: Vec<BusStop> = Vec::new();
    for (k, line) in all.iter().enumerate() {
        if line.settings.mode != Mode::Bus {
            continue;
        }
        for stop in &line.route.stops {
            let Some(on) = stop.on.filter(|on| on.left || on.right) else {
                continue;
            };
            let same = stops.iter_mut().find(|s| {
                s.road == on.railway && s.right == on.right && (s.along - on.along).abs() < SHARED
            });
            match same {
                Some(shared) if !shared.lines.contains(&k) => shared.lines.push(k),
                Some(_) => {}
                None => stops.push(BusStop {
                    road: on.railway,
                    along: on.along,
                    right: on.right,
                    lines: vec![k],
                    name: stop.name.clone(),
                    shelter: world
                        .get(stop.id)
                        .and_then(|i| i.property("Shelter"))
                        .is_none_or(|v| *v != Value::Bool(false)),
                }),
            }
        }
    }
    stops
}

/// Makes the sign and shelter of each bus stop whose first line is `id`.
pub(crate) fn make_bus_stops(world: &mut World, assets: &Assets, id: InstanceId) -> Outcome {
    let all = all_lines(world);
    let Some(mine) = all.iter().position(|l| l.id == id) else {
        return (Vec::new(), Vec::new(), None);
    };
    if all[mine].settings.mode != Mode::Bus {
        return (Vec::new(), Vec::new(), None);
    }
    let roads = roads(world);
    let mut made = Vec::new();
    let mut models = Vec::new();
    for stop in bus_stops(world, &all)
        .into_iter()
        .filter(|s| s.lines.first() == Some(&mine))
    {
        let Some((road_id, piece)) = roads.get(stop.road) else {
            continue;
        };
        let Some(path) = world.get(*road_id).and_then(PathSettings::of) else {
            continue;
        };
        let spot = Spot::of(&piece.line, piece.half_width, &path, &stop);
        let badges: Vec<Badge> = stop.lines.iter().map(|&k| all[k].badge()).collect();
        let mut signs = Vec::new();
        signs.extend(sign(&spot, &stop.name, &badges));
        if stop.shelter {
            signs.extend(shelter(&spot));
        }
        for sign in signs {
            if let Some((part, model)) = place(world, assets, id, sign) {
                made.push(part);
                models.push(model);
            }
        }
    }
    (made, models, None)
}

/// Where a stop's pieces go: the kerb by where a bus's middle stops (at
/// the pavement's height), the way out from the road and the way buses
/// go there, and the pavement's width behind the kerb.
struct Spot {
    kerb: DVec3,
    out: DVec3,
    travel: DVec3,
    walk: f64,
}

impl Spot {
    fn of(line: &[DVec3], half_width: f64, path: &PathSettings, stop: &BusStop) -> Self {
        let alongs = alongs_of(line);
        let end = alongs.last().copied().unwrap_or(0.0);
        let at = point_at(line, &alongs, stop.along);
        let ahead = point_at(line, &alongs, (stop.along + 1.0).min(end));
        let behind = point_at(line, &alongs, (stop.along - 1.0).max(0.0));
        let way = DVec3::new(ahead.x - behind.x, 0.0, ahead.z - behind.z).normalize_or(DVec3::X);
        // As `kerb_spots` has it: right of the way the road runs.
        let right = DVec3::new(-way.z, 0.0, way.x);
        let (out, travel) = if stop.right {
            (right, way)
        } else {
            (-right, -way)
        };
        let (curb, up) = if path.curbs {
            (f64::from(CURB_WIDTH), f64::from(path.curb_height))
        } else {
            (0.0, 0.0)
        };
        Spot {
            kerb: at + out * (half_width + curb) + DVec3::Y * up,
            out,
            travel,
            walk: f64::from(path.sidewalk),
        }
    }
}

/// The stop's sign: a galvanized pole [`POLE_BACK`] back from the kerb
/// just ahead of where a bus's front door stops ([`SIGN_AHEAD`]), its
/// two-faced flag ([`faces::bus_stop_flag`]) near the top, held out from
/// the pole away from the road and turned to face along it.
fn sign(spot: &Spot, name: &str, badges: &[Badge]) -> Option<Sign> {
    let foot = spot.kerb + spot.out * POLE_BACK + spot.travel * SIGN_AHEAD;
    // Facing along the road, the model's +X is across it: the flag goes
    // on whichever side of the pole is away from the road.
    let across = DVec3::Y.cross(spot.travel);
    let away = if across.dot(spot.out) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let face = faces::bus_stop_flag(name, badges);
    let size = face.size * INCH;
    let depth = u(0.004) as f32;
    let mut pole = Mesh::default();
    pole.bar(Vec3::ZERO, Vec3::Y * POLE_TOP, POLE_RADIUS, 12);
    let middle = Vec3::new(
        away * (POLE_RADIUS + FLAG_OFF + size.x / 2.0),
        FLAG_TOP - size.y / 2.0,
        0.0,
    );
    // Two clamps from the pole to the flag's edge.
    for y in [FLAG_TOP - size.y * 0.15, FLAG_TOP - size.y * 0.85] {
        pole.cuboid(
            Vec3::new(away * (POLE_RADIUS + FLAG_OFF) / 2.0, y, 0.0),
            [Vec3::X, Vec3::Y, Vec3::Z],
            [
                (POLE_RADIUS + FLAG_OFF) / 2.0 + u(0.01) as f32,
                u(0.02) as f32,
                u(0.008) as f32,
            ],
        );
    }
    let mut plate = Mesh::default();
    plate.cuboid(
        middle,
        [Vec3::X, Vec3::Y, Vec3::Z],
        [size.x / 2.0, size.y / 2.0, depth / 2.0],
    );
    let mut front = Mesh::default();
    both_faces(&mut front, &face, middle, depth / 2.0 + u(0.001) as f32);
    let primitives: Vec<Primitive> = [
        pole.primitive(steel(GALVANIZED)),
        plate.primitive(steel([0.85, 0.86, 0.86])),
        front.primitive(face_look(&face, false)),
    ]
    .into_iter()
    .flatten()
    .collect();
    let model = Model::from_primitives_with_copies(
        primitives,
        vec![hull(
            Vec3::new(-POLE_RADIUS, 0.0, -POLE_RADIUS),
            Vec3::new(POLE_RADIUS, POLE_TOP, POLE_RADIUS),
        )],
    )
    .ok()?;
    Some(Sign {
        name: "BusStopSign",
        model,
        foot,
        facing: spot.travel,
        collides: true,
    })
}

/// The street kit's piece `name` as a model.
fn kit_model(name: &str) -> Option<Model> {
    crate::street_kit::make(name)?.model()
}

/// The stop's shelter, open to the road, between where a bus's doors
/// stop: at the back of the pavement when it's wide enough to leave
/// [`WALK_KEPT`] in front, else just behind it, on a concrete pad.
fn shelter(spot: &Spot) -> Vec<Sign> {
    let along = spot.travel * SHELTER_AHEAD;
    let back = spot.kerb + spot.out * spot.walk + along;
    let on_walk = spot.walk >= SHELTER_DEPTH + WALK_KEPT;
    let middle = if on_walk {
        back - spot.out * (SHELTER_DEPTH / 2.0)
    } else {
        back + spot.out * (SHELTER_DEPTH / 2.0 + u(0.15))
    };
    let mut signs = Vec::new();
    if !on_walk && let Some(model) = kit_model("BusStopPad") {
        signs.push(Sign {
            name: "BusStopPad",
            model,
            foot: middle,
            facing: spot.out,
            collides: true,
        });
    }
    if let Some(model) = kit_model("BusShelter") {
        signs.push(Sign {
            name: "BusShelter",
            model,
            foot: middle,
            facing: spot.out,
            collides: true,
        });
    }
    signs
}

#[cfg(test)]
#[path = "stops_tests.rs"]
mod tests;
