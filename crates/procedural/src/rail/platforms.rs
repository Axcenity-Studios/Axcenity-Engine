//! A station on a railway (trains stage R7): platforms beside its
//! tracks, on the side or sides `Platforms` says, `PlatformLength` long,
//! their middle `PlatformAt` of the way along the line. Each is laid along
//! the line as the track is, so it follows a gentle curve and rises with
//! the near rail where the track is canted.
//!
//! Real sizes, in metres: the platform's edge 1.65 m from its track's
//! middle and 0.76 m over the rails' tops (a common European height for
//! longer trains), 4 m deep from its edge to its back. Along the edge a
//! 0.45 m light concrete coping, its edge painted white, then dark paving with a painted yellow
//! line 1 m back (as on the station photos it was checked against); its
//! front wall set back 60 mm under the coping. At each end a
//! ramp down to the ground at 1 in 8. A fence along its back, lamps every
//! 15 m and benches every 20 m between them. Over the middle 40% (when
//! the platform is 40 m or longer) a canopy on columns every 6 m, its
//! roof falling to the back, a painted fascia along its front. With a
//! `StationName`, a name board 2 m up at a quarter and three quarters of
//! the way along, facing the track. The platform collides as one solid
//! block for each step along it; its fittings don't.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::{Cant, Piece, brick, frame_at, put, u};
use crate::paths::PathSettings;
use crate::street_kit::shapes;

/// Which sides of the tracks a station's platforms stand on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Platforms {
    /// No station.
    #[default]
    None,
    Right,
    Left,
    Both,
}

impl Platforms {
    pub const NAMES: [&'static str; 4] = ["None", "Right", "Left", "Both"];

    pub fn from_name(name: &str) -> Platforms {
        match name {
            "Right" => Platforms::Right,
            "Left" => Platforms::Left,
            "Both" => Platforms::Both,
            _ => Platforms::None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Platforms::None => "None",
            Platforms::Right => "Right",
            Platforms::Left => "Left",
            Platforms::Both => "Both",
        }
    }

    /// Each side it stands on: 1 for the right, -1 for the left.
    fn sides(self) -> &'static [f64] {
        match self {
            Platforms::None => &[],
            Platforms::Right => &[1.0],
            Platforms::Left => &[-1.0],
            Platforms::Both => &[1.0, -1.0],
        }
    }
}

/// How long a station's platforms are unless set, in units (100 m), and
/// the shortest they may be (20 m).
pub const PLATFORM_LENGTH: f64 = 100.0 / 0.35;
pub const SHORTEST_PLATFORM: f64 = 20.0 / 0.35;

/// Metres from a track's middle to the platform's edge.
pub const EDGE: f64 = 1.65;
/// Metres the platform's top stands over the rails' tops.
pub const HEIGHT: f64 = 0.76;
/// Metres from its edge to its back.
pub const DEPTH: f64 = 4.0;
const COPING: f64 = 0.45;
/// The white line painted along its very edge.
const EDGE_LINE: f64 = 0.08;
/// The yellow line along it: how far back from its edge, how wide.
const WARNING_AT: f64 = 1.0;
const WARNING: f64 = 0.1;
/// How thick its coping, warning strip and paving are.
const SLAB: f64 = 0.08;
/// How far its front wall stands back under the coping.
const SET_BACK: f64 = 0.06;
/// A ramp at each end falls 1 in this.
const RAMP: f64 = 8.0;
/// Metres between steps along it.
const STEP: f64 = 1.0;
const LAMP_SPACING: f64 = 15.0;
const BENCH_SPACING: f64 = 20.0;
const COLUMN_SPACING: f64 = 6.0;
/// The canopy's front and back over the platform's top, metres.
const CANOPY_FRONT: f64 = 3.5;
const CANOPY_BACK: f64 = 3.15;

const WALL: Color3 = Color3::new(0.55, 0.54, 0.51);
const COPE: Color3 = Color3::new(0.8, 0.79, 0.76);
const WARNING_YELLOW: Color3 = Color3::new(0.86, 0.68, 0.1);
const EDGE_WHITE: Color3 = Color3::new(0.92, 0.92, 0.9);
const PAVING: Color3 = Color3::new(0.33, 0.33, 0.32);
const STEEL: Color3 = Color3::new(0.2, 0.22, 0.23);
const ROOF: Color3 = Color3::new(0.42, 0.43, 0.44);
const FASCIA: Color3 = Color3::new(0.86, 0.85, 0.8);
const SEAT_WOOD: Color3 = Color3::new(0.36, 0.24, 0.15);
const LAMP_GLASS: Color3 = Color3::new(0.93, 0.92, 0.86);

/// Where along `length` units of line the platforms of `path` run: from
/// and to (units), or `None` with no station.
pub fn stretch(path: &PathSettings, length: f64) -> Option<(f64, f64)> {
    if path.platforms == Platforms::None || length <= 0.0 {
        return None;
    }
    let long = f64::from(path.platform_length).min(length);
    let middle = (f64::from(path.platform_at) * length).clamp(long / 2.0, length - long / 2.0);
    Some((middle - long / 2.0, middle + long / 2.0))
}

/// The platforms of `path` along `line` (open, `length` units, its cant
/// `cant`), and their fittings.
pub(super) fn lay(
    path: &PathSettings,
    line: &[DVec3],
    length: f64,
    cant: &Cant,
    pieces: &mut Vec<Piece>,
) {
    let Some((from, to)) = stretch(path, length) else {
        return;
    };
    let middles = super::track_middles(path);
    let rail_top = super::rail_top(path);
    let full = rail_top + u(HEIGHT);
    let ramp = full * RAMP;
    let mut parts = Parts::default();
    for &side in path.platforms.sides() {
        // Beside the outermost track on that side.
        let middle = middles
            .iter()
            .copied()
            .fold(f64::MIN, |m, x| m.max(x * side))
            * side;
        let edge = middle + side * u(EDGE);
        let at = |x: f64| edge + side * u(x);
        // How high its top is over the line, `along` it: full height but
        // for the ramps at its ends, risen with the near rail.
        let top = |along: f64| {
            let ends = (along - from).min(to - along).max(0.0);
            full * (ends / ramp).min(1.0) + cant.lift(along, middle, edge)
        };
        let rows = rows(line, &cant.alongs, from, to);
        // The block under it, set back under the coping, and what
        // collides: the whole of it, step by step.
        strip(
            &mut parts.walls,
            &rows,
            (at(SET_BACK), at(DEPTH)),
            |s| top(s) - u(SLAB),
            -u(0.8),
        );
        for pair in rows.windows(2) {
            let mut hull = Vec::new();
            for r in pair {
                for x in [at(0.0), at(DEPTH)] {
                    for y in [-u(0.8), top(r.along)] {
                        let p = r.at + r.right * x + DVec3::Y * y;
                        hull.push([p.x as f32, p.y as f32, p.z as f32]);
                    }
                }
            }
            parts.walls.pieces.push(hull);
        }
        let slab = |body: &mut Body, a: f64, b: f64, rise: f64| {
            strip(
                body,
                &rows,
                (at(a), at(b)),
                |s| top(s) + u(rise),
                |s| top(s) - u(SLAB),
            )
        };
        slab(&mut parts.edge_line, 0.0, EDGE_LINE, 0.0);
        slab(&mut parts.coping, EDGE_LINE, COPING, 0.0);
        slab(&mut parts.paving, COPING, WARNING_AT, 0.0);
        slab(&mut parts.warning, WARNING_AT, WARNING_AT + WARNING, 0.0);
        slab(&mut parts.paving, WARNING_AT + WARNING, DEPTH, 0.0);
        fittings(
            &mut parts,
            line,
            cant,
            (from, to),
            side,
            &at,
            &top,
            ramp,
            path,
        )
    }
    parts.put(pieces);
}

/// One step along the platform: how far along the line, the point on it
/// and its right (level).
#[derive(Clone, Copy)]
struct Row {
    along: f64,
    at: DVec3,
    right: DVec3,
}

/// Steps from `from` to `to` along `line` (its points `alongs` along it),
/// about a metre apart and at each end.
fn rows(line: &[DVec3], alongs: &[f64], from: f64, to: f64) -> Vec<Row> {
    let count = ((to - from) / u(STEP)).ceil().max(1.0) as usize;
    (0..=count)
        .filter_map(|i| {
            let along = from + (to - from) * i as f64 / count as f64;
            let (at, _, right, _) = frame_at(line, alongs, along)?;
            Some(Row { along, at, right })
        })
        .collect()
}

/// Something either a height or the same height all along.
trait Height {
    fn at(&self, along: f64) -> f64;
}

impl<F: Fn(f64) -> f64> Height for F {
    fn at(&self, along: f64) -> f64 {
        self(along)
    }
}

impl Height for f64 {
    fn at(&self, _: f64) -> f64 {
        *self
    }
}

/// A solid along `rows` between `x` (units right of the line, either way
/// round) from `bottom` up to `top` (each over the line, along it): its
/// top, its two sides and its two ends, textured a copy every 2 m.
fn strip(body: &mut Body, rows: &[Row], x: (f64, f64), top: impl Height, bottom: impl Height) {
    if rows.len() < 2 {
        return;
    }
    let tile = u(2.0);
    let corner = |r: &Row, x: f64, y: f64| r.at + r.right * x + DVec3::Y * y;
    let quad = |body: &mut Body, c: [DVec3; 4], uv: [[f64; 2]; 4], outwards: DVec3| {
        face(body, c, uv, outwards, tile)
    };
    let (x0, x1) = x;
    let outside = (x1 - x0).signum();
    for pair in rows.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let (ta, tb) = (top.at(a.along), top.at(b.along));
        let (ba, bb) = (bottom.at(a.along), bottom.at(b.along));
        quad(
            body,
            [
                corner(a, x0, ta),
                corner(a, x1, ta),
                corner(b, x1, tb),
                corner(b, x0, tb),
            ],
            [[a.along, x0], [a.along, x1], [b.along, x1], [b.along, x0]],
            DVec3::Y,
        );
        for (x, out) in [(x0, -outside), (x1, outside)] {
            quad(
                body,
                [
                    corner(a, x, ba),
                    corner(b, x, bb),
                    corner(b, x, tb),
                    corner(a, x, ta),
                ],
                [[a.along, ba], [b.along, bb], [b.along, tb], [a.along, ta]],
                a.right * out,
            );
        }
    }
    for (r, out) in [
        (&rows[0], -(rows[1].at - rows[0].at)),
        (
            &rows[rows.len() - 1],
            rows[rows.len() - 1].at - rows[rows.len() - 2].at,
        ),
    ] {
        let (t, b) = (top.at(r.along), bottom.at(r.along));
        if t <= b {
            continue;
        }
        quad(
            body,
            [
                corner(r, x0, b),
                corner(r, x1, b),
                corner(r, x1, t),
                corner(r, x0, t),
            ],
            [[x0, b], [x1, b], [x1, t], [x0, t]],
            out,
        );
    }
}

/// What a station is made of, one body for each look.
#[derive(Default)]
struct Parts {
    walls: Body,
    coping: Body,
    edge_line: Body,
    warning: Body,
    paving: Body,
    steel: Body,
    roof: Body,
    fascia: Body,
    seats: Body,
    glass: Body,
    boards: Body,
}

impl Parts {
    fn put(self, pieces: &mut Vec<Piece>) {
        put(
            pieces,
            "PlatformWalls",
            self.walls,
            (Material::Concrete, WALL),
        );
        if let Some(piece) = pieces.iter_mut().find(|p| p.name == "PlatformWalls") {
            piece.collides = true;
        }
        put(
            pieces,
            "PlatformCoping",
            self.coping,
            (Material::Concrete, COPE),
        );
        put(
            pieces,
            "PlatformEdgeLine",
            self.edge_line,
            (Material::SmoothPlastic, EDGE_WHITE),
        );
        put(
            pieces,
            "PlatformWarningStrip",
            self.warning,
            (Material::SmoothPlastic, WARNING_YELLOW),
        );
        put(
            pieces,
            "PlatformPaving",
            self.paving,
            (Material::Granite, PAVING),
        );
        put(
            pieces,
            "PlatformSteel",
            self.steel,
            (Material::Metal, STEEL),
        );
        put(
            pieces,
            "PlatformCanopyRoof",
            self.roof,
            (Material::Metal, ROOF),
        );
        put(
            pieces,
            "PlatformFascia",
            self.fascia,
            (Material::Plastic, FASCIA),
        );
        put(
            pieces,
            "PlatformBenchSeats",
            self.seats,
            (Material::Wood, SEAT_WOOD),
        );
        put(
            pieces,
            "PlatformLampGlass",
            self.glass,
            (Material::SmoothPlastic, LAMP_GLASS),
        );
        put(
            pieces,
            "StationNameBoards",
            self.boards,
            (Material::Plastic, Color3::new(1.0, 1.0, 1.0)),
        );
    }
}

/// The fence, lamps, benches, canopy and name boards of the platform on
/// `side`, `(from, to)` along `line`: `at` gives the units right of the
/// line `x` metres back from its edge, `top` its top's height along it
/// and its ramps are `ramp` units long.
#[allow(clippy::too_many_arguments)]
fn fittings(
    parts: &mut Parts,
    line: &[DVec3],
    cant: &Cant,
    (from, to): (f64, f64),
    side: f64,
    at: &dyn Fn(f64) -> f64,
    top: &dyn Fn(f64) -> f64,
    ramp: f64,
    path: &PathSettings,
) {
    let frame = |along: f64| {
        let (p, way, right, _) = frame_at(line, &cant.alongs, along)?;
        Some((p, way, right))
    };
    // A point `x` metres back from the edge, `h` metres over the top.
    let point = |along: f64, x: f64, h: f64| {
        let (p, _, right) = frame(along)?;
        Some(p + right * at(x) + DVec3::Y * (top(along) + u(h)))
    };
    let (flat_from, flat_to) = (from + ramp, to - ramp);
    // The fence along the back, a post every 2.5 m, on the ramps too.
    let count = ((to - from) / u(2.5)).ceil().max(1.0) as usize;
    let mut rails: [Vec<DVec3>; 2] = Default::default();
    for i in 0..=count {
        let along = from + (to - from) * i as f64 / count as f64;
        let Some(foot) = point(along, DEPTH - 0.05, 0.0) else {
            continue;
        };
        shapes::add(
            &mut parts.steel,
            shapes::bar(
                foot,
                foot + DVec3::Y * u(1.1),
                u(0.05),
                u(0.05),
                DVec3::X,
                0.0,
            ),
        );
        rails[0].push(foot + DVec3::Y * u(1.05));
        rails[1].push(foot + DVec3::Y * u(0.55));
    }
    for rail in &rails {
        shapes::add(&mut parts.steel, shapes::tube(rail, u(0.025), 6));
    }
    if flat_to <= flat_from {
        return;
    }
    // Lamps along the back, each head reaching out towards the edge.
    let mut along = flat_from + u(LAMP_SPACING / 2.0);
    let mut lamps = Vec::new();
    while along < flat_to {
        lamps.push(along);
        along += u(LAMP_SPACING);
    }
    for &along in &lamps {
        let (Some(foot), Some((_, way, right))) = (point(along, DEPTH - 0.5, 0.0), frame(along))
        else {
            continue;
        };
        let out = -right * side;
        shapes::add(
            &mut parts.steel,
            shapes::lathe(
                foot,
                DVec3::Y,
                &[
                    (0.0, u(0.11)),
                    (u(0.3), u(0.09)),
                    (u(0.32), u(0.06)),
                    (u(4.2), u(0.05)),
                ],
                12,
                false,
            ),
        );
        let head = foot + DVec3::Y * u(4.15) + out * u(0.45);
        brick(
            &mut parts.steel,
            head,
            [way, DVec3::Y, out],
            [u(0.14), u(0.06), u(0.45)],
        );
        brick(
            &mut parts.glass,
            head - DVec3::Y * u(0.065) + out * u(0.15),
            [way, DVec3::Y, out],
            [u(0.11), u(0.01), u(0.25)],
        );
    }
    // Benches halfway between the lamps, facing the track.
    for pair in lamps.windows(2) {
        let along = (pair[0] + pair[1]) / 2.0;
        if (along - (from + to) / 2.0).abs() > (to - from) / 2.0 - ramp - u(BENCH_SPACING / 4.0) {
            continue;
        }
        let (Some(seat), Some((_, way, right))) = (point(along, DEPTH - 1.1, 0.45), frame(along))
        else {
            continue;
        };
        let out = -right * side;
        let axes = [way, DVec3::Y, out];
        brick(&mut parts.seats, seat, axes, [u(0.9), u(0.025), u(0.22)]);
        brick(
            &mut parts.seats,
            seat + DVec3::Y * u(0.3) - out * u(0.24),
            axes,
            [u(0.9), u(0.17), u(0.02)],
        );
        for end in [-0.8, 0.8] {
            let leg = seat + way * u(end);
            shapes::add(
                &mut parts.steel,
                shapes::bar(leg - DVec3::Y * u(0.45), leg, u(0.05), u(0.4), way, 0.0),
            );
        }
    }
    // A canopy over the middle, on columns along the back.
    let long = to - from;
    if long >= u(40.0) {
        let (c_from, c_to) = (
            (from + to) / 2.0 - long * 0.2,
            (from + to) / 2.0 + long * 0.2,
        );
        let count = ((c_to - c_from) / u(COLUMN_SPACING)).round().max(1.0) as usize;
        for i in 0..=count {
            let along = c_from + (c_to - c_from) * i as f64 / count as f64;
            let Some(foot) = point(along, DEPTH - 1.0, 0.0) else {
                continue;
            };
            shapes::add(
                &mut parts.steel,
                shapes::lathe(
                    foot,
                    DVec3::Y,
                    &[(0.0, u(0.1)), (u(CANOPY_BACK + 0.05), u(0.1))],
                    12,
                    false,
                ),
            );
        }
        let rows = rows(line, &cant.alongs, c_from - u(1.0), c_to + u(1.0));
        let (front, back) = (at(0.7), at(DEPTH - 0.2));
        // Its roof falls from the front to the back.
        let full = top((from + to) / 2.0);
        roof(
            &mut parts.roof,
            &rows,
            (front, back),
            (full + u(CANOPY_FRONT), full + u(CANOPY_BACK)),
            u(0.08),
        );
        strip(
            &mut parts.fascia,
            &rows,
            (front - side * u(0.04), front),
            full + u(CANOPY_FRONT + 0.1),
            full + u(CANOPY_FRONT - 0.3),
        );
    }
    // Name boards at a quarter and three quarters of the way along.
    let name = path.station_name.trim();
    if name.is_empty() {
        return;
    }
    let face = super::name_face(name);
    let size = DVec2::new(f64::from(face.size.x), f64::from(face.size.y)) * 0.0254;
    for t in [0.25, 0.75] {
        let along = from + (to - from) * t;
        let (Some(foot), Some((_, way, right))) = (point(along, DEPTH - 1.6, 0.0), frame(along))
        else {
            continue;
        };
        let facing = -right * side;
        // Its words read left to right seen from the track.
        let across = way * -side;
        let middle = foot + DVec3::Y * u(2.0 + size.y / 2.0);
        for post in [-0.5, 0.5] {
            let p = foot + across * u(post * (size.x - 0.2));
            shapes::add(
                &mut parts.steel,
                shapes::bar(
                    p,
                    p + DVec3::Y * u(2.0 + size.y),
                    u(0.07),
                    u(0.07),
                    way,
                    0.0,
                ),
            );
        }
        // The board's back and edges, then its face.
        brick(
            &mut parts.steel,
            middle - facing * u(0.06),
            [across, DVec3::Y, facing],
            [u(size.x / 2.0), u(size.y / 2.0), u(0.025)],
        );
        let start = parts.boards.positions.len() as u32;
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let p = middle + across * u(sx * size.x / 2.0) + DVec3::Y * u(sy * size.y / 2.0)
                - facing * u(0.03);
            parts
                .boards
                .positions
                .push([p.x as f32, p.y as f32, p.z as f32]);
            parts
                .boards
                .normals
                .push([facing.x as f32, facing.y as f32, facing.z as f32]);
            let inches = glam::Vec2::new(
                (sx * size.x / 2.0 / 0.0254) as f32,
                (sy * size.y / 2.0 / 0.0254) as f32,
            );
            parts.boards.uvs.push(face.uv.at(inches));
        }
        // Anticlockwise seen from the track.
        let n = (across).cross(DVec3::Y);
        if n.dot(facing) > 0.0 {
            parts
                .boards
                .indices
                .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
        } else {
            parts
                .boards
                .indices
                .extend([start, start + 2, start + 1, start, start + 3, start + 2]);
        }
    }
}

/// A roof `thick` units deep along `rows`, from `front` to `back` (units
/// right of the line), its top `high.0` over the line at its front and
/// `high.1` at its back, so it falls one way across.
fn roof(body: &mut Body, rows: &[Row], (front, back): (f64, f64), high: (f64, f64), thick: f64) {
    if rows.len() < 2 {
        return;
    }
    let tile = u(2.0);
    let corner = |r: &Row, x: f64, y: f64| r.at + r.right * x + DVec3::Y * y;
    let out = (back - front).signum();
    let tops = [(front, high.0), (back, high.1)];
    for pair in rows.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        for (lift, outwards) in [(0.0, DVec3::Y), (-thick, -DVec3::Y)] {
            face(
                body,
                [
                    corner(a, tops[0].0, tops[0].1 + lift),
                    corner(a, tops[1].0, tops[1].1 + lift),
                    corner(b, tops[1].0, tops[1].1 + lift),
                    corner(b, tops[0].0, tops[0].1 + lift),
                ],
                [
                    [a.along, front],
                    [a.along, back],
                    [b.along, back],
                    [b.along, front],
                ],
                outwards,
                tile,
            );
        }
        for ((x, h), side) in tops.into_iter().zip([-out, out]) {
            face(
                body,
                [
                    corner(a, x, h - thick),
                    corner(b, x, h - thick),
                    corner(b, x, h),
                    corner(a, x, h),
                ],
                [
                    [a.along, 0.0],
                    [b.along, 0.0],
                    [b.along, thick],
                    [a.along, thick],
                ],
                a.right * side,
                tile,
            );
        }
    }
    let last = rows.len() - 1;
    for (r, outwards) in [
        (&rows[0], rows[0].at - rows[1].at),
        (&rows[last], rows[last].at - rows[last - 1].at),
    ] {
        face(
            body,
            [
                corner(r, front, high.0 - thick),
                corner(r, back, high.1 - thick),
                corner(r, back, high.1),
                corner(r, front, high.0),
            ],
            [[front, 0.0], [back, 0.0], [back, thick], [front, thick]],
            outwards,
            tile,
        );
    }
}

/// One four-cornered face of `body`, turned to face `outwards`, its
/// texture a copy every `tile` units.
fn face(body: &mut Body, c: [DVec3; 4], uv: [[f64; 2]; 4], outwards: DVec3, tile: f64) {
    let n = (c[1] - c[0]).cross(c[2] - c[0]);
    let flip = n.dot(outwards) < 0.0;
    let n = if flip { -n } else { n }.normalize_or_zero();
    let start = body.positions.len() as u32;
    for k in 0..4 {
        body.positions
            .push([c[k].x as f32, c[k].y as f32, c[k].z as f32]);
        body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
        body.uvs
            .push([(uv[k][0] / tile) as f32, (uv[k][1] / tile) as f32]);
    }
    if flip {
        body.indices
            .extend([start, start + 2, start + 1, start, start + 3, start + 2]);
    } else {
        body.indices
            .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
    }
}
