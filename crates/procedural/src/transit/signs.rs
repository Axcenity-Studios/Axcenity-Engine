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

use std::collections::HashMap;
use std::sync::Arc;

use super::announce::{self, Chime, PLATFORM_BEFORE};
use super::route::{alongs_of, point_at};
use super::timetable::{LineTimetable, when_words};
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
                for name in ["StopName", "Position", "Station", "Across", "Shelter"] {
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
    /// Its railway's settings with its own platforms: a Station's where
    /// it is one (its signs stand along those), else the railway's.
    path: PathSettings,
}

/// A railway as [`railways`] gives it.
type Railway = (InstanceId, super::route::RailPiece, PathSettings);

/// One line as its signs read it.
pub(super) struct Line {
    pub id: InstanceId,
    pub settings: LineSettings,
    pub route: LineRoute,
}

impl Line {
    pub(super) fn badge(&self) -> Badge {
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
) -> Vec<Row> {
    let (line, alongs, middles) = rail;
    let (at, _, right) = frame(line, alongs, station.along);
    let edge = edge(middles, side);
    let mut rows: Vec<Row> = Vec::new();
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
            rows.push(Row {
                row: BoardRow {
                    badge: l.badge(),
                    destination: "Not in service".into(),
                    when: String::new(),
                },
                timing: None,
            });
            continue;
        };
        for (leg_k, leg) in route.legs.iter().enumerate() {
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
                if !rows.iter().any(|r| r.row == row) {
                    rows.push(Row {
                        row,
                        timing: Some((k, leg_k, i)),
                    });
                }
            }
        }
    }
    for row in ending {
        if !rows
            .iter()
            .any(|r| r.row.badge == row.badge || r.row == row)
        {
            rows.push(Row { row, timing: None });
        }
    }
    rows
}

/// Each platform's side of `station` and its board's rows. A platform no
/// line's trains leave from (where a turn-back line comes in and goes
/// out again across the way) shows the trains of the other, saying so,
/// rather than standing blank.
fn platform_rows(
    station: &Station,
    lines: &[Line],
    rail: (&[DVec3], &[f64], &[f64]),
) -> Vec<(f64, Vec<Row>)> {
    let mut all: Vec<(f64, Vec<Row>)> = sides(station.path.platforms)
        .iter()
        .map(|&side| (side, board_rows(station, lines, rail, side)))
        .collect();
    let leaving = |rows: &[Row]| rows.iter().any(|r| r.timing.is_some());
    let others: Vec<Vec<Row>> = (0..all.len())
        .map(|k| {
            all.iter()
                .enumerate()
                .filter(|&(j, (_, rows))| j != k && leaving(rows))
                .flat_map(|(_, (_, rows))| rows.iter().filter(|r| r.timing.is_some()))
                .map(|r| Row {
                    row: BoardRow {
                        destination: format!("{}, other platform", r.row.destination),
                        ..r.row.clone()
                    },
                    timing: r.timing,
                })
                .collect()
        })
        .collect();
    for ((_, rows), other) in all.iter_mut().zip(others) {
        if !leaving(rows) && !other.is_empty() {
            *rows = other;
        }
    }
    all
}

/// One row of a board, and when its trains come from: the line (its
/// place among the lines), the leg and the stop of the leg, read from
/// the line's timetable in a game.
#[derive(Clone, Debug)]
struct Row {
    row: BoardRow,
    timing: Option<(usize, usize, usize)>,
}

/// Every rail line, the railways, and the stations the lines call at.
/// Every line in `world`, in tree order, with its route.
pub(super) fn all_lines(world: &World) -> Vec<Line> {
    lines(world)
        .into_iter()
        .filter_map(|line| {
            Some(Line {
                id: line,
                settings: LineSettings::of(world, line)?,
                route: line_route(world, line),
            })
        })
        .collect()
}

/// Every rail line in `world`, in tree order, with its route.
pub(super) fn rail_lines(world: &World) -> Vec<Line> {
    let mut lines = all_lines(world);
    lines.retain(|l| l.settings.mode.on_rails());
    lines
}

fn gather(world: &World) -> (Vec<Line>, Vec<Railway>, Vec<Station>) {
    let all = rail_lines(world);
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
                None => {
                    let Some((id, piece, path)) = rails.get(on.railway) else {
                        continue;
                    };
                    let path = station_path(world, *id, piece, path, on.along);
                    stations.push(Station {
                        railway: on.railway,
                        along: on.along,
                        name: path.station_name.trim().to_owned(),
                        lines: vec![k],
                        path,
                    });
                }
            }
        }
    }
    (all, rails, stations)
}

/// The settings the signs of the station `along` the railway `id` stand
/// by: the railway's own, or for a Station (which lays its platforms as
/// though they were the railway's), the railway's with that Station's
/// platforms, their place and its name.
fn station_path(
    world: &World,
    id: InstanceId,
    piece: &super::route::RailPiece,
    path: &PathSettings,
    along: f64,
) -> PathSettings {
    let mut path = path.clone();
    let length = alongs_of(&piece.line).last().copied().unwrap_or(0.0);
    let found = crate::rail::station::stations_on(world, id)
        .into_iter()
        .find(|s| s.id != id && along >= s.from - 1.0 && along <= s.to + 1.0);
    if let Some(station) = found
        && length > 0.0
    {
        path.platforms = station.platforms;
        path.platform_length = (station.to - station.from) as f32;
        path.platform_at = (station.middle() / length) as f32;
        path.station_name = station.name;
    }
    path
}

/// Makes the signs of each station whose first line is `id`.
pub(crate) fn make_line_signs(
    world: &mut World,
    assets: &Assets,
    id: InstanceId,
    boards: &mut Boards,
) -> Outcome {
    boards.forget(id);
    let (all, rails, stations) = gather(world);
    // Each line's timetable, which its boards count down by in a game.
    let tables: Vec<Option<Arc<LineTimetable>>> = all
        .iter()
        .map(|l| {
            let route = l.route.route.as_ref()?;
            LineTimetable::new(route, &l.settings).map(Arc::new)
        })
        .collect();
    let Some(mine) = all.iter().position(|l| l.id == id) else {
        return (Vec::new(), Vec::new(), None);
    };
    let mut results = Vec::new();
    let mut models = Vec::new();
    for station in stations.iter().filter(|s| s.lines.first() == Some(&mine)) {
        let Some((_, piece, _)) = rails.get(station.railway) else {
            continue;
        };
        let path = &station.path;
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
        for sign in signs {
            if let Some((part, model)) = place(world, assets, id, sign) {
                results.push(part);
                models.push(model);
            }
        }
        for (side, rows) in platform_rows(station, &all, rail) {
            let shown: Vec<BoardRow> = rows.iter().map(|r| r.row.clone()).collect();
            let Some((case, screen, spot)) = board(path, piece.rail_top, rail, side, &shown) else {
                continue;
            };
            for sign in [case, screen] {
                let Some((part, model)) = place(world, assets, id, sign) else {
                    continue;
                };
                results.push(part);
                if world
                    .get(part)
                    .is_some_and(|i| i.name() == "ArrivalBoardScreen")
                {
                    let announcer = announce::Announcer::new(
                        world,
                        part,
                        ("PlatformSpeaker", "PlatformVoice"),
                        PLATFORM_HEARD,
                    );
                    boards.add(
                        id,
                        Board {
                            part,
                            announcer,
                            spot,
                            rows: rows
                                .iter()
                                .map(|r| {
                                    let timing = r.timing.and_then(|(k, leg, stop)| {
                                        Some((tables.get(k)?.clone()?, leg, stop))
                                    });
                                    (r.row.clone(), timing)
                                })
                                .collect(),
                            editing: model.clone(),
                            shown: edit_key(&shown),
                        },
                    );
                }
                models.push(model);
            }
        }
    }
    (results, models, None)
}

/// Every announcement the lines in `world` make, each once, sorted: what
/// each platform's speaker says of the trains calling there, and what
/// each line's trains say on the way round.
pub(crate) fn all_words(world: &World) -> Vec<String> {
    let (lines, rails, stations) = gather(world);
    let mut words = std::collections::BTreeSet::new();
    for station in &stations {
        let Some((_, piece, _)) = rails.get(station.railway) else {
            continue;
        };
        let alongs = alongs_of(&piece.line);
        let rail = (
            piece.line.as_slice(),
            alongs.as_slice(),
            piece.middles.as_slice(),
        );
        for (_, rows) in platform_rows(station, &lines, rail) {
            for row in rows {
                if row.timing.is_some() {
                    let b = &row.row;
                    words.insert(announce::platform_words(&b.badge.name, &b.destination));
                }
            }
        }
    }
    for (k, _) in lines.iter().enumerate() {
        if let Some((_, said)) = line_round(&lines, k) {
            words.extend(said.into_iter().map(|said| said.text));
        }
    }
    words.into_iter().collect()
}

/// Line `k`'s timetable and everything its trains say once round, where
/// it has a route: changes at a stop are the other lines calling at a
/// stop of the same name.
pub(super) fn line_round(
    lines: &[Line],
    k: usize,
) -> Option<(LineTimetable, Vec<announce::Announcement>)> {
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
    let stops = announce::Stops {
        names: &names,
        changes: &changes,
    };
    let wording = announce::Wording::default();
    let said = announce::round(route, &table, line.settings.name.trim(), &stops, &wording);
    Some((table, said))
}

/// A sign as made: its name, its model (its foot at its origin, facing
/// +Z, X across), where its foot stands and which way it faces, and
/// whether it collides.
pub(super) struct Sign {
    pub name: &'static str,
    pub model: Model,
    pub foot: DVec3,
    pub facing: DVec3,
    pub collides: bool,
}

/// `sign` made a MeshPart in `generator`, its model kept in `assets`.
pub(super) fn place(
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
pub(super) fn steel(color: [f32; 3]) -> ModelMaterial {
    ModelMaterial {
        name: "TransitSignSteel".to_owned(),
        base_color: [color[0], color[1], color[2], 1.0],
        metalness: 0.3,
        roughness: 0.55,
        ..ModelMaterial::default()
    }
}

/// A face's material: printed (a pylon) or a lit screen (a board).
pub(super) fn face_look(face: &Face, lit: bool) -> ModelMaterial {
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
pub(super) fn both_faces(mesh: &mut Mesh, face: &Face, middle: Vec3, depth: f32) {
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
pub(super) fn hull(min: Vec3, max: Vec3) -> Vec<[f32; 3]> {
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
) -> Option<(Sign, Sign, Screen)> {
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
    let model = Model::from_primitives_with_copies(
        case.primitive(steel([0.16, 0.16, 0.17]))
            .into_iter()
            .collect(),
        vec![hull(
            Vec3::new(-post, 0.0, -post),
            Vec3::new(post, top, post),
        )],
    )
    .ok()?;
    let spot = Screen {
        middle,
        depth: depth / 2.0 + u(0.002) as f32,
    };
    let screen = spot.model(&face)?;
    Some((
        Sign {
            name: "ArrivalBoard",
            model,
            foot,
            facing: -way,
            collides: true,
        },
        Sign {
            name: "ArrivalBoardScreen",
            model: screen,
            foot,
            facing: -way,
            collides: false,
        },
        spot,
    ))
}

/// Where a board's screen is in its model: its middle, and how far out
/// from it each face is.
#[derive(Clone, Copy, Debug)]
struct Screen {
    middle: Vec3,
    depth: f32,
}

impl Screen {
    /// The screen showing `face`: lit, both ways round. Every screen of
    /// one board has the same box, so one part shows any of them.
    fn model(&self, face: &Face) -> Option<Model> {
        let mut mesh = Mesh::default();
        both_faces(&mut mesh, face, self.middle, self.depth);
        // Its box is the face's outline both ways round, the same
        // whatever it shows; it never collides (the board's case does).
        let primitive = mesh.primitive(face_look(face, true))?;
        Model::from_primitives_with_copies(vec![primitive], Vec::new()).ok()
    }
}

/// What a board shows as words, to tell when it changes.
fn edit_key(rows: &[BoardRow]) -> String {
    rows.iter()
        .map(|r| format!("{}>{}>{}", r.badge.letters, r.destination, r.when))
        .collect::<Vec<_>>()
        .join(";")
}

/// A row's line timetable, and the leg and stop of the leg it reads.
type Timing = (Arc<LineTimetable>, usize, usize);

/// Metres along a platform its speaker carries.
const PLATFORM_HEARD: f64 = 45.0;

/// One arrival board's screen: its part, where the screen is in its
/// model, its rows with each one's line timetable, leg and stop, the
/// model it shows while editing, and what it shows now.
struct Board {
    part: InstanceId,
    /// Its platform's speakers.
    announcer: announce::Announcer,
    spot: Screen,
    rows: Vec<(BoardRow, Option<Timing>)>,
    editing: String,
    shown: String,
}

impl Board {
    /// Says on the platform's speaker each train that comes within
    /// [`PLATFORM_BEFORE`] seconds between `last` and `now`.
    fn announce(&mut self, world: &mut World, assets: &Assets, last: f64, now: f64) {
        self.announcer.follow(world, now);
        for (row, timing) in &self.rows {
            let Some((table, leg, stop)) = timing else {
                continue;
            };
            let coming = |at: f64| table.next_at(*leg, *stop, at);
            let (Some(before), Some(after)) = (coming(last), coming(now)) else {
                continue;
            };
            if before > PLATFORM_BEFORE && after <= PLATFORM_BEFORE {
                let words = announce::platform_words(&row.badge.name, &row.destination);
                self.announcer
                    .say(world, assets, Chime::Attention, &words, now);
            }
        }
    }
}

/// Every line's arrival boards, counting down to the next train in a
/// game, and the screens they've shown (kept by what they say).
#[derive(Default)]
pub(crate) struct Boards {
    /// By the line that made them, in the order made.
    lines: Vec<(InstanceId, Vec<Board>)>,
    screens: HashMap<String, String>,
    assets: Option<Assets>,
    /// The clock when the boards were last run in a game.
    last: Option<f64>,
}

/// The most screens kept before starting again.
const MOST_SCREENS: usize = 512;

impl Boards {
    pub(crate) fn use_assets(&mut self, assets: &Assets) {
        if !self.assets.as_ref().is_some_and(|old| old.same_as(assets)) {
            self.screens.clear();
            announce::keep_chimes(assets);
            self.assets = Some(assets.clone());
        }
    }

    pub(crate) fn forget(&mut self, line: InstanceId) {
        self.lines.retain(|(id, _)| *id != line);
    }

    /// What each board's speaker last said.
    #[cfg(test)]
    pub(crate) fn said(&self) -> Vec<String> {
        let boards = self.lines.iter().flat_map(|(_, boards)| boards);
        boards.filter_map(|b| b.announcer.said.clone()).collect()
    }

    fn add(&mut self, line: InstanceId, board: Board) {
        match self.lines.iter_mut().find(|(id, _)| *id == line) {
            Some((_, boards)) => boards.push(board),
            None => self.lines.push((line, vec![board])),
        }
    }

    /// Shows on each board, `now` (seconds of the clock every device
    /// shares), when the next train of each row comes: in a game
    /// (`playing`) from its line's timetable, else how often they come.
    pub(crate) fn run(&mut self, world: &mut World, now: f64, playing: bool) {
        let Some(assets) = self.assets.clone() else {
            return;
        };
        if self.screens.len() > MOST_SCREENS {
            for model in self.screens.values() {
                assets.forget(model);
            }
            self.screens.clear();
            for (_, boards) in &mut self.lines {
                for board in boards {
                    board.shown.clear();
                }
            }
        }
        // The step since the boards last ran, if it's a game's next
        // frame (not a jump of the clock or a game just started).
        let step = self
            .last
            .filter(|&last| playing && now > last && now - last < 10.0);
        self.last = playing.then_some(now);
        for (_, boards) in &mut self.lines {
            for board in boards {
                if let Some(last) = step {
                    board.announce(world, &assets, last, now);
                }
                let rows: Vec<BoardRow> = board
                    .rows
                    .iter()
                    .map(|(row, timing)| match timing {
                        Some((table, leg, stop)) if playing => BoardRow {
                            when: table
                                .next_at(*leg, *stop, now)
                                .map_or_else(String::new, when_words),
                            ..row.clone()
                        },
                        _ => row.clone(),
                    })
                    .collect();
                let key = edit_key(&rows);
                if key == board.shown {
                    continue;
                }
                let model = if playing {
                    match self.screens.get(&key) {
                        Some(model) => model.clone(),
                        None => {
                            let Some(made) = board.spot.model(&faces::arrival_board(&rows)) else {
                                continue;
                            };
                            let id = format!(
                                ":runtime/transitscreen{}.glb",
                                NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                            );
                            assets.insert(&id, made);
                            self.screens.insert(key.clone(), id.clone());
                            id
                        }
                    }
                } else {
                    board.editing.clone()
                };
                let _ = world.set_property(board.part, "MeshId", Value::String(model));
                board.shown = key;
            }
        }
    }
}

#[cfg(test)]
#[path = "signs_tests.rs"]
mod tests;
