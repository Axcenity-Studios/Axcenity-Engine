//! The signs a TransitLine puts up at the stations it calls at: a pylon
//! at the end of each station's platforms naming it and showing a disc
//! for every line calling there, and an arrival board on a post over
//! each platform listing where those lines' trains go from it.
//!
//! A station's signs are made by the first line (in the tree) calling
//! there, so two lines sharing a station share one set; every line's
//! settings and stops are among each line's inputs, so the sharing line
//! makes them again when another changes. The faces are drawn by
//! `signs::faces` (`station_pylon`, `arrival_board`), kept by what they
//! show.

use std::hash::{Hash, Hasher};

use axcenity_assets::{Assets, Model, ModelMaterial, Primitive};
use axcenity_core::{ClassName, InstanceId, Material, Value, World};
use glam::{DMat3, DQuat, DVec3, Quat, Vec3};

use super::route::{alongs_of, point_at};
use super::{LineRoute, LineSettings, line_route, railways, stops_of};
use crate::paths::PathSettings;
use crate::rail::Platforms;
use crate::rail::platforms::{DEPTH, EDGE, HEIGHT, stretch};
use crate::signs::faces::{self, Badge, BoardRow, Face};
use crate::signs::{INCH, Mesh};
use crate::{NEXT_MODEL, Outcome, add_result, orientation_from_rotation, vector3};

/// Units in `metres`.
const fn u(metres: f64) -> f64 {
    metres / 0.35
}

/// How far up a board's lowest edge is, metres: clear of anyone walking
/// under it.
const BOARD_CLEAR: f64 = 2.3;
/// How far along the platform its board stands (from its start), clear
/// of the name boards at a quarter and three quarters, the clock and the
/// benches.
const BOARD_AT: f64 = 0.44;
/// How far beyond the platforms' end the pylon stands, metres.
const PYLON_BEYOND: f64 = 1.5;

/// Every line's settings and stops, which each line's signs are made
/// from (a station's signs show all the lines calling there).
pub(crate) fn inputs(world: &World, hasher: &mut impl Hasher) {
    for line in lines(world) {
        line.hash(hasher);
        if let Some(settings) = LineSettings::of(world, line) {
            format!("{settings:?}").hash(hasher);
        }
        for stop in stops_of(world, line) {
            if let Some(instance) = world.get(stop) {
                for name in ["StopName", "Position", "Station"] {
                    format!("{:?}", instance.property(name)).hash(hasher);
                }
            }
        }
    }
}

/// Every TransitLine in the world, in tree order.
fn lines(world: &World) -> Vec<InstanceId> {
    world.all_below(world.workspace(), |class| class == ClassName::TransitLine)
}

/// One station some line calls at: which railway (its place in
/// [`railways`]), its platforms' middle along it, and the lines calling
/// there, the first of which puts its signs up.
struct Station {
    railway: usize,
    along: f64,
    name: String,
    lines: Vec<usize>,
}

/// A railway as [`railways`] gives it.
type Railway = (InstanceId, super::route::RailPiece, PathSettings);

/// One line as its signs read it.
struct Line {
    id: InstanceId,
    settings: LineSettings,
    route: LineRoute,
}

impl Line {
    fn badge(&self) -> Badge {
        let letters = if self.settings.badge.trim().is_empty() {
            self.settings.name.chars().take(1).collect()
        } else {
            self.settings.badge.trim().to_owned()
        };
        let c = self.settings.color;
        Badge {
            letters,
            color: [c.r, c.g, c.b],
            name: self.settings.name.trim().to_owned(),
        }
    }
}

/// Where `along` is on a railway's `line`: the point, the way it runs
/// (level) and its right.
fn frame(line: &[DVec3], alongs: &[f64], along: f64) -> (DVec3, DVec3, DVec3) {
    let end = alongs.last().copied().unwrap_or(0.0);
    let at = point_at(line, alongs, along);
    let ahead = point_at(line, alongs, (along + 1.0).min(end));
    let behind = point_at(line, alongs, (along - 1.0).max(0.0));
    let way = DVec3::new(ahead.x - behind.x, 0.0, ahead.z - behind.z).normalize_or(DVec3::X);
    (at, way, DVec3::new(-way.z, 0.0, way.x))
}

/// Each side a station's platforms stand on: 1 right, -1 left.
fn sides(platforms: Platforms) -> &'static [f64] {
    match platforms {
        Platforms::None => &[],
        Platforms::Right => &[1.0],
        Platforms::Left => &[-1.0],
        Platforms::Both => &[1.0, -1.0],
    }
}

/// Units right of the railway's line of the platform's edge on `side`:
/// beside the outermost track that side.
fn edge(middles: &[f64], side: f64) -> f64 {
    let outer = middles.iter().fold(f64::MIN, |m, &x| m.max(x * side)) * side;
    outer + side * u(EDGE)
}

/// The rows of the board on the platform on `side` of `station`: each
/// line calling there whose trains stop at that platform, where they go
/// and how often.
fn board_rows(
    station: &Station,
    lines: &[Line],
    rail: (&[DVec3], &[f64], &[f64]),
    side: f64,
) -> Vec<BoardRow> {
    let (line, alongs, middles) = rail;
    let (at, _, right) = frame(line, alongs, station.along);
    let edge = edge(middles, side);
    let mut rows: Vec<BoardRow> = Vec::new();
    // Trains that end here, shown only for a line with none leaving
    // from this platform.
    let mut ending: Vec<BoardRow> = Vec::new();
    for &k in &station.lines {
        let l = &lines[k];
        let here = |stop: usize| {
            l.route
                .stops
                .get(stop)
                .and_then(|s| s.on)
                .is_some_and(|on| {
                    on.railway == station.railway && (on.along - station.along).abs() < 1.0
                })
        };
        let Some(route) = &l.route.route else {
            rows.push(BoardRow {
                badge: l.badge(),
                destination: "Not in service".into(),
                when: String::new(),
            });
            continue;
        };
        for leg in &route.legs {
            let count = leg.stops.len();
            for (i, stop) in leg.stops.iter().enumerate() {
                if !here(stop.stop) {
                    continue;
                }
                let p = point_at(&leg.line, &leg.alongs, stop.along);
                let x = (p - at).dot(right);
                if (x - edge).abs() > u(EDGE + 0.6) {
                    continue;
                }
                // A turn-back leg's last stop is where its trains end.
                if !route.looped && i + 1 == count {
                    ending.push(BoardRow {
                        badge: l.badge(),
                        destination: "Terminates here".into(),
                        when: String::new(),
                    });
                    continue;
                }
                let name = |s: usize| {
                    l.route
                        .stops
                        .get(s)
                        .map_or_else(String::new, |s| s.name.clone())
                };
                let destination = if route.looped {
                    format!("Loop via {}", name(leg.stops[(i + 1) % count].stop))
                } else {
                    name(leg.stops[count - 1].stop)
                };
                let row = BoardRow {
                    badge: l.badge(),
                    destination,
                    when: format!("every {} min", l.settings.every.round()),
                };
                if !rows.contains(&row) {
                    rows.push(row);
                }
            }
        }
    }
    for row in ending {
        if !rows.iter().any(|r| r.badge == row.badge) && !rows.contains(&row) {
            rows.push(row);
        }
    }
    rows
}

/// Every rail line, the railways, and the stations the lines call at.
fn gather(world: &World) -> (Vec<Line>, Vec<Railway>, Vec<Station>) {
    let all: Vec<Line> = lines(world)
        .into_iter()
        .filter_map(|line| {
            Some(Line {
                id: line,
                settings: LineSettings::of(world, line)?,
                route: line_route(world, line),
            })
        })
        .filter(|l| l.settings.mode.on_rails())
        .collect();
    let rails = railways(world);
    let mut stations: Vec<Station> = Vec::new();
    for (k, line) in all.iter().enumerate() {
        for stop in &line.route.stops {
            let Some(on) = stop.on.filter(|on| on.left || on.right) else {
                continue;
            };
            match stations
                .iter_mut()
                .find(|s| s.railway == on.railway && (s.along - on.along).abs() < 1.0)
            {
                Some(station) if !station.lines.contains(&k) => station.lines.push(k),
                Some(_) => {}
                None => stations.push(Station {
                    railway: on.railway,
                    along: on.along,
                    name: rails
                        .get(on.railway)
                        .map_or_else(String::new, |(_, _, path)| {
                            path.station_name.trim().to_owned()
                        }),
                    lines: vec![k],
                }),
            }
        }
    }
    (all, rails, stations)
}

/// Makes the signs of each station whose first line is `id`.
pub(crate) fn make_line_signs(world: &mut World, assets: &Assets, id: InstanceId) -> Outcome {
    let (all, rails, stations) = gather(world);
    let Some(mine) = all.iter().position(|l| l.id == id) else {
        return (Vec::new(), Vec::new(), None);
    };
    let mut results = Vec::new();
    let mut models = Vec::new();
    for station in stations.iter().filter(|s| s.lines.first() == Some(&mine)) {
        let Some((_, piece, path)) = rails.get(station.railway) else {
            continue;
        };
        let alongs = alongs_of(&piece.line);
        let rail = (
            piece.line.as_slice(),
            alongs.as_slice(),
            piece.middles.as_slice(),
        );
        let badges: Vec<Badge> = station.lines.iter().map(|&k| all[k].badge()).collect();
        let mut signs = Vec::new();
        if let Some(sign) = pylon(station, path, rail, &badges) {
            signs.push(sign);
        }
        for &side in sides(path.platforms) {
            let rows = board_rows(station, &all, rail, side);
            if let Some(sign) = board(path, piece.rail_top, rail, side, &rows) {
                signs.push(sign);
            }
        }
        for sign in signs {
            if let Some((part, model)) = place(world, assets, id, sign) {
                results.push(part);
                models.push(model);
            }
        }
    }
    (results, models, None)
}

/// A sign as made: its name, its model (its foot at its origin, facing
/// +Z, X across), where its foot stands and which way it faces, and
/// whether it collides.
struct Sign {
    name: &'static str,
    model: Model,
    foot: DVec3,
    facing: DVec3,
    collides: bool,
}

/// `sign` made a MeshPart in `generator`, its model kept in `assets`.
fn place(
    world: &mut World,
    assets: &Assets,
    generator: InstanceId,
    sign: Sign,
) -> Option<(InstanceId, String)> {
    let facing = sign.facing.normalize_or(DVec3::Z);
    let across = DVec3::Y.cross(facing).normalize_or(DVec3::X);
    let turn = DQuat::from_mat3(&DMat3::from_cols(across, DVec3::Y, facing));
    let turn = Quat::from_xyzw(turn.x as f32, turn.y as f32, turn.z as f32, turn.w as f32);
    let center = sign.foot.as_vec3() + turn * Vec3::from(sign.model.center);
    let size = Vec3::from(sign.model.size);
    let model_id = format!(
        ":runtime/transitsign{}.glb",
        NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    assets.insert(&model_id, sign.model);
    let part = add_result(
        world,
        generator,
        sign.name,
        vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(model_id.clone())),
            ("Position", Value::Vector3(vector3(center))),
            (
                "Orientation",
                Value::Vector3(orientation_from_rotation(turn)),
            ),
            ("Size", Value::Vector3(vector3(size))),
            ("Material", Value::Material(Material::Metal)),
            ("CanCollide", Value::Bool(sign.collides)),
        ],
    )?;
    Some((part, model_id))
}

/// The painted steel of a sign's case and post.
fn steel(color: [f32; 3]) -> ModelMaterial {
    ModelMaterial {
        name: "TransitSignSteel".to_owned(),
        base_color: [color[0], color[1], color[2], 1.0],
        metalness: 0.3,
        roughness: 0.55,
        ..ModelMaterial::default()
    }
}

/// A face's material: printed (a pylon) or a lit screen (a board).
fn face_look(face: &Face, lit: bool) -> ModelMaterial {
    ModelMaterial {
        name: if lit {
            "TransitBoardScreen"
        } else {
            "TransitSignFace"
        }
        .to_owned(),
        base_color: [1.0; 4],
        metalness: 0.0,
        roughness: if lit { 0.25 } else { 0.5 },
        base_color_texture: Some(face.image.clone()),
        emissive: if lit { [1.6; 3] } else { [0.0; 3] },
        emissive_texture: lit.then(|| face.image.clone()),
        ..ModelMaterial::default()
    }
}

/// `face` laid on `mesh` both ways round: its middle at `middle`, facing
/// +Z and -Z from `depth` either side, each side reading left to right.
fn both_faces(mesh: &mut Mesh, face: &Face, middle: Vec3, depth: f32) {
    for n in [Vec3::Z, -Vec3::Z] {
        let across = Vec3::Y.cross(n);
        let points: Vec<Vec3> = face
            .outline
            .iter()
            .map(|q| middle + n * depth + (across * q.x + Vec3::Y * q.y) * INCH)
            .collect();
        let uvs: Vec<[f32; 2]> = face.outline.iter().map(|&q| face.uv.at(q)).collect();
        mesh.polygon(&points, n, &uvs);
    }
}

/// The eight corners of the box from `min` to `max`, a piece it collides
/// as.
fn hull(min: Vec3, max: Vec3) -> Vec<[f32; 3]> {
    let mut corners = Vec::with_capacity(8);
    for x in [min.x, max.x] {
        for y in [min.y, max.y] {
            for z in [min.z, max.z] {
                corners.push([x, y, z]);
            }
        }
    }
    corners
}

/// The station's pylon: just beyond its platforms' start (or end, when
/// they start at the railway's), behind the first platform, its faces
/// turned along the line to whoever walks up.
fn pylon(
    station: &Station,
    path: &PathSettings,
    (line, alongs, middles): (&[DVec3], &[f64], &[f64]),
    badges: &[Badge],
) -> Option<Sign> {
    let length = alongs.last().copied()?;
    let (from, to) = stretch(path, length)?;
    let side = *sides(path.platforms).first()?;
    let along = if from - u(PYLON_BEYOND) >= 0.0 {
        from - u(PYLON_BEYOND)
    } else if to + u(PYLON_BEYOND) <= length {
        to + u(PYLON_BEYOND)
    } else {
        from
    };
    let (at, way, right) = frame(line, alongs, along);
    let x = edge(middles, side) + side * u(DEPTH - 0.5);
    // A little into the ground, which may not lie quite at the line.
    let foot = at + right * x - DVec3::Y * u(0.2);
    let face = faces::station_pylon(&station.name, badges);
    let size = face.size * INCH;
    let (plinth, depth) = (u(0.3) as f32, u(0.2) as f32);
    let mut case = Mesh::default();
    case.cuboid(
        Vec3::new(0.0, plinth / 2.0, 0.0),
        [Vec3::X, Vec3::Y, Vec3::Z],
        [
            size.x / 2.0 + u(0.08) as f32,
            plinth / 2.0,
            depth / 2.0 + u(0.06) as f32,
        ],
    );
    let middle = Vec3::new(0.0, plinth + size.y / 2.0 + u(0.03) as f32, 0.0);
    case.cuboid(
        middle,
        [Vec3::X, Vec3::Y, Vec3::Z],
        [
            size.x / 2.0 + u(0.02) as f32,
            size.y / 2.0 + u(0.03) as f32,
            depth / 2.0,
        ],
    );
    let mut front = Mesh::default();
    both_faces(&mut front, &face, middle, depth / 2.0 + u(0.002) as f32);
    let primitives: Vec<Primitive> = [
        case.primitive(steel([0.08, 0.085, 0.095])),
        front.primitive(face_look(&face, false)),
    ]
    .into_iter()
    .flatten()
    .collect();
    let top = plinth + size.y + u(0.06) as f32;
    let half = size.x / 2.0 + u(0.08) as f32;
    let model = Model::from_primitives_with_copies(
        primitives,
        vec![hull(
            Vec3::new(-half, 0.0, -depth / 2.0),
            Vec3::new(half, top, depth / 2.0),
        )],
    )
    .ok()?;
    Some(Sign {
        name: "StationPylon",
        model,
        foot,
        facing: -way,
        collides: true,
    })
}

/// The arrival board over the platform on `side`: a post at its back
/// with the board held out over the platform from it, two-faced and
/// turned along the platform, its lowest edge [`BOARD_CLEAR`] up.
fn board(
    path: &PathSettings,
    rail_top: f64,
    (line, alongs, middles): (&[DVec3], &[f64], &[f64]),
    side: f64,
    rows: &[BoardRow],
) -> Option<Sign> {
    let length = alongs.last().copied()?;
    let (from, to) = stretch(path, length)?;
    let along = from + (to - from) * BOARD_AT;
    let (at, way, right) = frame(line, alongs, along);
    let x = edge(middles, side) + side * u(DEPTH - 0.12);
    let foot = at + right * x + DVec3::Y * (rail_top + u(HEIGHT));
    let face = faces::arrival_board(rows);
    let size = face.size * INCH;
    let clear = u(BOARD_CLEAR) as f32;
    let depth = u(0.12) as f32;
    let post = u(0.05) as f32;
    // Seen facing +Z, the board reaches from the post toward the track:
    // to its left (-X) on a platform on the line's right facing back
    // along it, and so on; `toward` is which way that is.
    let toward = {
        let facing = -way;
        let across = DVec3::Y.cross(facing);
        if across.dot(-right * side) >= 0.0 {
            1.0
        } else {
            -1.0
        }
    } as f32;
    let middle = Vec3::new(
        toward * (post + size.x / 2.0 + u(0.03) as f32),
        clear + size.y / 2.0,
        0.0,
    );
    let mut case = Mesh::default();
    let top = clear + size.y + u(0.1) as f32;
    case.cuboid(
        Vec3::new(0.0, top / 2.0, 0.0),
        [Vec3::X, Vec3::Y, Vec3::Z],
        [post, top / 2.0, post],
    );
    case.cuboid(
        middle,
        [Vec3::X, Vec3::Y, Vec3::Z],
        [
            size.x / 2.0 + u(0.03) as f32,
            size.y / 2.0 + u(0.03) as f32,
            depth / 2.0,
        ],
    );
    // The arm it hangs from.
    case.cuboid(
        Vec3::new(middle.x / 2.0, top - u(0.05) as f32, 0.0),
        [Vec3::X, Vec3::Y, Vec3::Z],
        [middle.x.abs() / 2.0 + post, u(0.05) as f32, post * 0.8],
    );
    let mut screen = Mesh::default();
    both_faces(&mut screen, &face, middle, depth / 2.0 + u(0.002) as f32);
    let primitives: Vec<Primitive> = [
        case.primitive(steel([0.16, 0.16, 0.17])),
        screen.primitive(face_look(&face, true)),
    ]
    .into_iter()
    .flatten()
    .collect();
    let model = Model::from_primitives_with_copies(
        primitives,
        vec![hull(
            Vec3::new(-post, 0.0, -post),
            Vec3::new(post, top, post),
        )],
    )
    .ok()?;
    Some(Sign {
        name: "ArrivalBoard",
        model,
        foot,
        facing: -way,
        collides: true,
    })
}

#[cfg(test)]
#[path = "signs_tests.rs"]
mod tests;
