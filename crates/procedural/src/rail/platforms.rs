//! A station on a railway (trains stage R7): platforms beside its
//! tracks, on the side or sides `Platforms` says, `PlatformLength` long,
//! their middle `PlatformAt` of the way along the line. Each is laid along
//! the line as the track is, so it follows a gentle curve and rises with
//! the near rail where the track is canted.
//!
//! Real sizes, in metres, checked against station photos: the edge 1.65
//! m from its track's middle and 0.76 m over the rails' tops (a common
//! European height for longer trains), 4 m deep from its edge to its back.
//! Its front a brick wall, grimy near the ballast, under a 150 mm thick
//! coping that overhangs it by 60 mm, laid in 0.9 m slabs with their
//! joints, its edge painted white; behind it a 0.4 m strip of buff blister
//! paving, then dark asphalt with a painted yellow line 1 m back. At each
//! end a ramp down to the ground at 1 in 8. Along its back a bow-top fence
//! of hooped bars, with a gap near the line's start where steps come up
//! from the street behind ([`steps`]). Over the middle 40% of a platform 40 m or longer, the
//! canopy `PlatformCanopy` names ([`canopies`]); what stands on it, from
//! lamps and benches to a waiting shelter, a clock and its name boards, is
//! [`furniture`]'s. The platform collides as one solid block for each
//! step along it; most of its fittings don't.

mod canopies;
mod furniture;
mod looks;
mod metro;
mod metro_furniture;
mod steps;
mod vault;

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::{Cant, Piece, frame_at, put, u};
use crate::paths::PathSettings;
use crate::street_kit::shapes::{self, Place};

pub use canopies::Canopy;
pub use steps::WayIn;

/// What kind of station: on the surface (a main-line station's brick
/// platforms, ramps and canopy), or a metro's, underground under a
/// coffered vault or up on a viaduct, its platforms level with a metro
/// car's floor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StationStyle {
    #[default]
    Surface,
    Underground,
    Elevated,
}

impl StationStyle {
    pub const NAMES: [&'static str; 3] = ["Surface", "Underground", "Elevated"];

    pub fn from_name(name: &str) -> StationStyle {
        match name {
            "Underground" => StationStyle::Underground,
            "Elevated" => StationStyle::Elevated,
            _ => StationStyle::Surface,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            StationStyle::Surface => "Surface",
            StationStyle::Underground => "Underground",
            StationStyle::Elevated => "Elevated",
        }
    }

    /// Whether it's a metro's: platforms level with a metro car's floor.
    pub fn metro(self) -> bool {
        self != StationStyle::Surface
    }
}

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
/// The coping along its edge: how far back it reaches, how thick it is,
/// how long each slab is and the joint between them.
const COPING: f64 = 0.45;
const COPING_THICK: f64 = 0.15;
const COPING_SLAB: f64 = 0.9;
const JOINT: f64 = 0.012;
/// The white line painted along its very edge.
const EDGE_LINE: f64 = 0.08;
/// The blister paving behind the coping, in 0.4 m tiles.
const TACTILE: f64 = 0.4;
/// The yellow line on the paving: how far back from its edge, how wide.
const WARNING_AT: f64 = 1.0;
const WARNING: f64 = 0.1;
/// How thick the paving is.
const SLAB: f64 = 0.08;
/// How far its front wall stands back under the coping.
const SET_BACK: f64 = 0.06;
/// How far under the line its wall goes into the ground.
const BURY: f64 = 0.8 * 0.35;
/// A ramp at each end falls 1 in this.
const RAMP: f64 = 8.0;
/// Metres between steps along it.
const STEP: f64 = 1.0;
/// The bow-top fence along its back: its height, the hoops' width and
/// pitch, and the posts between its panels.
const FENCE_HEIGHT: f64 = 1.2;
const HOOP: f64 = 0.16;
const HOOP_PITCH: f64 = 0.19;
const FENCE_POSTS: f64 = 2.5;

const BRICK: Color3 = Color3::new(0.47, 0.31, 0.24);
/// The brick's foot, darkened by brake dust and splashed ballast: the
/// lowest band darkest.
const STAIN: Color3 = Color3::new(0.36, 0.26, 0.21);
const GRIME: Color3 = Color3::new(0.22, 0.18, 0.15);
const COPE: Color3 = Color3::new(0.74, 0.72, 0.68);
const BUFF: Color3 = Color3::new(0.72, 0.63, 0.47);
const WARNING_YELLOW: Color3 = Color3::new(0.86, 0.68, 0.1);
const EDGE_WHITE: Color3 = Color3::new(0.92, 0.92, 0.9);
const PAVING: Color3 = Color3::new(0.33, 0.33, 0.32);
const FENCE_WHITE: Color3 = Color3::new(0.86, 0.87, 0.86);
/// An underground station's lights.
pub(super) const STATION_LIGHT: Color3 = Color3::new(1.0, 0.88, 0.7);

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

/// One platform: the line it's laid along, where along it, which side and
/// how high, so what's built on it can find its way about.
struct Side<'a> {
    line: &'a [DVec3],
    cant: &'a Cant,
    /// From and to along the line (units), and how long each ramp is
    /// (none for a metro's).
    from: f64,
    to: f64,
    ramp: f64,
    /// 1 on the right, -1 on the left.
    side: f64,
    /// Units right of the line of its track's middle and its edge.
    middle: f64,
    edge: f64,
    /// Units its top stands over the line.
    full: f64,
    /// The first platform of the station (where its ticket machine is).
    first: bool,
}

impl Side<'_> {
    /// Units right of the line, `metres` back from its edge.
    fn x(&self, metres: f64) -> f64 {
        self.edge + self.side * u(metres)
    }

    /// Its top over the line, `along` it: full height but for the ramps
    /// at its ends, risen with the near rail.
    fn top(&self, along: f64) -> f64 {
        let ends = (along - self.from).min(self.to - along).max(0.0);
        let share = if self.ramp > 0.0 {
            (ends / self.ramp).min(1.0)
        } else {
            1.0
        };
        self.full * share + self.cant.lift(along, self.middle, self.edge)
    }

    /// Where its level top runs, between its ramps.
    fn flat(&self) -> (f64, f64) {
        (self.from + self.ramp, self.to - self.ramp)
    }

    /// The line's point, its way along and its right, `along` it.
    fn frame(&self, along: f64) -> Option<(DVec3, DVec3, DVec3)> {
        let (p, way, right, _) = frame_at(self.line, &self.cant.alongs, along)?;
        Some((p, way, right))
    }

    /// A point `x` metres back from its edge and `h` metres over its top,
    /// `along` the line.
    fn point(&self, along: f64, x: f64, h: f64) -> Option<DVec3> {
        let (p, _, right) = self.frame(along)?;
        Some(p + right * self.x(x) + DVec3::Y * (self.top(along) + u(h)))
    }

    /// Facing the track from `x` metres back from its edge, `along` the
    /// line: a street kit piece's space there (its street, -Z, the track).
    fn place(&self, along: f64, x: f64) -> Option<Place> {
        let (_, way, _) = self.frame(along)?;
        Some(Place::upright(self.point(along, x, 0.0)?, way * self.side))
    }

    /// The way along the line and the way out from the track, level,
    /// `along` it.
    fn axes(&self, along: f64) -> Option<(DVec3, DVec3)> {
        let (_, way, right) = self.frame(along)?;
        Some((way, right * self.side))
    }

    /// Steps from `a` to `b` along the line, about a metre apart.
    fn rows(&self, a: f64, b: f64) -> Vec<Row> {
        rows(self.line, &self.cant.alongs, a, b)
    }
}

/// The platforms of `path` along `line` (`length` units, its cant
/// `cant`): where along it they run, and each one.
fn sides<'a>(
    path: &PathSettings,
    line: &'a [DVec3],
    length: f64,
    cant: &'a Cant,
) -> Option<((f64, f64), Vec<Side<'a>>)> {
    let (from, to) = stretch(path, length)?;
    let middles = super::track_middles(path);
    let metro = path.station_style.metro();
    let full = super::rail_top(path) + u(if metro { metro::HEIGHT } else { HEIGHT });
    let sides = path
        .platforms
        .sides()
        .iter()
        .enumerate()
        .map(|(k, &side)| {
            // Beside the outermost track on that side.
            let middle = middles
                .iter()
                .copied()
                .fold(f64::MIN, |m, x| m.max(x * side))
                * side;
            Side {
                line,
                cant,
                from,
                to,
                ramp: if metro { 0.0 } else { full * RAMP },
                side,
                middle,
                edge: middle + side * u(EDGE),
                full,
                first: k == 0,
            }
        })
        .collect();
    Some(((from, to), sides))
}

/// The platforms of `path` along `line` (open, `length` units, its cant
/// `cant`), and their fittings: a main-line station's, or a metro's with,
/// underground, its vault.
pub(super) fn lay(
    path: &PathSettings,
    line: &[DVec3],
    length: f64,
    cant: &Cant,
    pieces: &mut Vec<Piece>,
) {
    let Some((stretch, sides)) = sides(path, line, length, cant) else {
        return;
    };
    // Where the escalators stand, kept clear of furniture.
    let clear = if path.station_style == StationStyle::Underground {
        vault::escalator_clear(stretch)
    } else {
        Vec::new()
    };
    for platform in &sides {
        if path.station_style.metro() {
            metro::deck(platform, pieces);
            metro::pylons(platform, path, &clear, pieces);
            metro_furniture::lay(platform, &clear, pieces);
        } else {
            deck(platform, pieces);
            let gap = steps::gap(platform);
            fence(platform, gap, pieces);
            if let Some(gap) = gap {
                steps::lay(platform, gap, pieces);
            }
            let canopy = canopies::lay(platform, path.platform_canopy, pieces);
            furniture::lay(platform, path, canopy, gap, pieces);
        }
    }
    if path.station_style == StationStyle::Underground {
        vault::lay(path, line, &cant.alongs, stretch, &sides, pieces);
    }
    for name in [
        "PlatformWalls",
        "PlatformSteps",
        "CanopyColumns",
        "CanopySteel",
    ] {
        if let Some(piece) = pieces.iter_mut().find(|p| p.name == name) {
            piece.collides = true;
        }
    }
}

/// Where a sign of the lines' own goes on a platform: which platform (in
/// the order the path's `Platforms` gives them), what it's for
/// (`ArrivalBoard`, `StationPylon`), the middle of its face or its foot
/// (units, in the world), which way it looks, and its size (metres,
/// across and up).
pub struct SignSpot {
    pub platform: usize,
    pub name: &'static str,
    pub at: DVec3,
    pub facing: DVec3,
    pub size: glam::DVec2,
}

/// The sign spots of `path`'s station along `line` (`length` units, its
/// cant `cant`). A metro's arrival board is the face of the board on its
/// frame (two faces, along the platform) and its pylon stands on the
/// platform, clear of the escalators, near the station's start; a main
/// line station's board stands just in front of the fence, 44% along,
/// and its pylon 1.5 m before the platform, both facing the track.
pub(super) fn sign_spots(
    path: &PathSettings,
    line: &[DVec3],
    length: f64,
    cant: &Cant,
) -> Vec<SignSpot> {
    let Some((stretch, sides)) = sides(path, line, length, cant) else {
        return Vec::new();
    };
    let clear = if path.station_style == StationStyle::Underground {
        vault::escalator_clear(stretch)
    } else {
        Vec::new()
    };
    let mut spots = Vec::new();
    for (k, p) in sides.iter().enumerate() {
        let mut spot = |name, at, facing, size| {
            spots.push(SignSpot {
                platform: k,
                name,
                at,
                facing,
                size,
            })
        };
        if path.station_style.metro() {
            for (at, facing, size) in metro_furniture::board_faces(p) {
                spot("ArrivalBoard", at, facing, size);
            }
            // Past the escalators at the start, or 1.5 m in from it.
            let along = clear
                .iter()
                .filter(|(a, _)| *a <= p.from + u(1.0))
                .map(|&(_, b)| b + u(1.5))
                .fold(p.from + u(1.5), f64::max);
            if let (Some(at), Some((_, out))) = (p.point(along, 2.0, 0.0), p.axes(along)) {
                spot("StationPylon", at, -out, glam::DVec2::new(0.6, 3.0));
            }
        } else {
            let along = p.from + (p.to - p.from) * 0.44;
            if let (Some(at), Some((_, out))) = (p.point(along, DEPTH - 0.12, 4.05), p.axes(along))
            {
                spot("ArrivalBoard", at, -out, glam::DVec2::new(1.6, 0.5));
            }
            let along = p.from - u(1.5);
            if let (Some(at), Some((_, out))) = (p.point(along, 3.5, 0.0), p.axes(along)) {
                spot("StationPylon", at, -out, glam::DVec2::new(0.6, 3.0));
            }
        }
    }
    spots
}

/// The flights of steps up from the street onto `path`'s platforms along
/// `line` (`length` units, its cant `cant`): one through the back fence of
/// each main-line platform, near the line's start. A metro's platforms
/// have none (their stations have their own ways in).
pub(super) fn ways_in(path: &PathSettings, line: &[DVec3], length: f64, cant: &Cant) -> Vec<WayIn> {
    if path.station_style.metro() {
        return Vec::new();
    }
    let Some((_, sides)) = sides(path, line, length, cant) else {
        return Vec::new();
    };
    sides
        .iter()
        .enumerate()
        .filter_map(|(k, p)| steps::way_in(p, k, steps::gap(p)?))
        .collect()
}

/// One of an underground station's lights: where it stands and which way
/// it shines (units, in the world), its cone (degrees), its reach (units)
/// and how strong it is.
pub(crate) struct StationLamp {
    pub at: DVec3,
    pub toward: DVec3,
    pub angle: f64,
    pub range: f64,
    pub brightness: f64,
}

/// Where the lights of `path`'s station stand along `line` (`length`
/// units), units in the world, and which way each shines: an
/// underground station's; none for any other (their lamps glow, lighting
/// nothing).
pub(super) fn lights(
    path: &PathSettings,
    line: &[DVec3],
    length: f64,
    cant: &Cant,
) -> Vec<StationLamp> {
    if path.station_style != StationStyle::Underground {
        return Vec::new();
    }
    sides(path, line, length, cant).map_or_else(Vec::new, |(stretch, sides)| {
        vault::lights(path, line, &cant.alongs, stretch, &sides)
    })
}

/// The platform itself: its wall, coping, blister paving and paving, and
/// the solid block that collides.
fn deck(p: &Side, pieces: &mut Vec<Piece>) {
    let rows = p.rows(p.from, p.to);
    let top = |s: f64| p.top(s);
    // The brick wall and the block behind it, under the coping.
    let mut walls = Body::default();
    strip(
        &mut walls,
        &rows,
        (p.x(SET_BACK), p.x(DEPTH)),
        |s| top(s) - u(COPING_THICK.min(SLAB)),
        -BURY,
        u(2.0),
    );
    for pair in rows.windows(2) {
        let mut hull = Vec::new();
        for r in pair {
            for x in [p.x(0.0), p.x(DEPTH)] {
                for y in [-BURY, top(r.along)] {
                    let q = r.at + r.right * x + DVec3::Y * y;
                    hull.push([q.x as f32, q.y as f32, q.z as f32]);
                }
            }
        }
        walls.pieces.push(hull);
    }
    put(pieces, "PlatformWalls", walls, (Material::Brick, BRICK));
    // Its foot's grime, a skin over the brick's face: darkest at the
    // ballast, fading up to half a metre.
    let face = p.x(SET_BACK) - p.side * u(0.003);
    let wall_top = |s: f64| top(s) - u(COPING_THICK);
    for (name, low, high, color) in [
        ("PlatformWallGrime", -0.1, 0.32, GRIME),
        ("PlatformWallStain", 0.32, 0.55, STAIN),
    ] {
        let mut body = Body::default();
        let rail = p.full - u(HEIGHT);
        skin(
            &mut body,
            &rows,
            face,
            -p.side,
            |s| (rail + u(high)).min(wall_top(s)),
            |s| (rail + u(low)).min(wall_top(s)),
            u(2.0),
        );
        put(pieces, name, body, (Material::Brick, color));
    }
    // The coping in slabs, its edge painted white, the joints between.
    let (mut coping, mut edge_line) = (Body::default(), Body::default());
    each_slab(p.from, p.to, u(COPING_SLAB), |a, b| {
        let rows = p.rows(a, b);
        let under = |s: f64| top(s) - u(COPING_THICK);
        strip(
            &mut edge_line,
            &rows,
            (p.x(0.0), p.x(EDGE_LINE)),
            top,
            under,
            u(2.0),
        );
        strip(
            &mut coping,
            &rows,
            (p.x(EDGE_LINE), p.x(COPING)),
            top,
            under,
            u(2.0),
        );
    });
    put(
        pieces,
        "PlatformEdgeLine",
        edge_line,
        (Material::SmoothPlastic, EDGE_WHITE),
    );
    put(pieces, "PlatformCoping", coping, (Material::Concrete, COPE));
    // Blister paving, one tile each, its domes in the tile's own picture.
    let mut tactile = Body::default();
    each_slab(p.from, p.to, u(TACTILE), |a, b| {
        let rows = p.rows(a, b);
        strip(
            &mut tactile,
            &rows,
            (p.x(COPING + JOINT), p.x(COPING + TACTILE)),
            top,
            |s| top(s) - u(SLAB),
            u(TACTILE),
        );
    });
    put(
        pieces,
        "PlatformTactile",
        tactile,
        (Material::Concrete, BUFF),
    );
    // Asphalt to its back, the yellow line on it.
    let (mut paving, mut line) = (Body::default(), Body::default());
    let slab = |body: &mut Body, a: f64, b: f64| {
        strip(
            body,
            &rows,
            (p.x(a), p.x(b)),
            top,
            |s| top(s) - u(SLAB),
            u(2.0),
        )
    };
    slab(&mut paving, COPING + TACTILE, WARNING_AT);
    slab(&mut line, WARNING_AT, WARNING_AT + WARNING);
    slab(&mut paving, WARNING_AT + WARNING, DEPTH);
    put(
        pieces,
        "PlatformPaving",
        paving,
        (Material::Granite, PAVING),
    );
    put(
        pieces,
        "PlatformWarningStrip",
        line,
        (Material::SmoothPlastic, WARNING_YELLOW),
    );
}

/// Calls `slab` with the from and to of each slab `long` units from `from`
/// to `to`, a joint short of the next.
fn each_slab(from: f64, to: f64, long: f64, mut slab: impl FnMut(f64, f64)) {
    let count = ((to - from) / long).ceil().max(1.0) as usize;
    let long = (to - from) / count as f64;
    for k in 0..count {
        let a = from + long * k as f64;
        slab(a, (a + long - u(JOINT)).max(a + long * 0.5));
    }
}

/// The bow-top fence along its back, down its ramps too, but for the gap
/// `gap` (from and to along the line) where its steps from the street
/// come up: hoops of round bar between a top and bottom rail, a post at
/// each panel's end.
fn fence(p: &Side, gap: Option<(f64, f64)>, pieces: &mut Vec<Piece>) {
    let mut body = Body::default();
    let runs = match gap {
        Some((a, b)) => vec![(p.from, a), (b, p.to)],
        None => vec![(p.from, p.to)],
    };
    for (from, to) in runs {
        fence_run(p, from, to, &mut body);
    }
    put(
        pieces,
        "PlatformFence",
        body,
        (Material::SmoothPlastic, FENCE_WHITE),
    );
}

/// The fence from `from` to `to` along the line.
fn fence_run(p: &Side, from: f64, to: f64, body: &mut Body) {
    if to - from < u(0.2) {
        return;
    }
    let back = DEPTH - 0.05;
    let count = ((to - from) / u(HOOP_PITCH)).floor().max(1.0) as usize;
    let pitch = (to - from) / count as f64;
    for k in 0..count {
        let middle = from + pitch * (k as f64 + 0.5);
        let (Some(foot), Some((way, _))) = (p.point(middle, back, 0.0), p.axes(middle)) else {
            continue;
        };
        // One bar bent into a hoop: up, round and down.
        let r = u(HOOP / 2.0);
        let low = u(0.08);
        let high = u(FENCE_HEIGHT) - r;
        let mut points = vec![foot - way * r + DVec3::Y * low];
        for i in 0..=8 {
            let a = std::f64::consts::PI * (1.0 - i as f64 / 8.0);
            points.push(foot + way * (r * a.cos()) + DVec3::Y * (high + r * a.sin()));
        }
        points.push(foot + way * r + DVec3::Y * low);
        shapes::add(body, shapes::tube(&points, u(0.009), 4));
    }
    // Its rails and posts.
    let posts = ((to - from) / u(FENCE_POSTS)).ceil().max(1.0) as usize;
    let mut rails: [Vec<DVec3>; 2] = Default::default();
    for i in 0..=posts {
        let along = from + (to - from) * i as f64 / posts as f64;
        let Some(foot) = p.point(along, back, 0.0) else {
            continue;
        };
        shapes::add(
            body,
            shapes::bar(
                foot,
                foot + DVec3::Y * u(FENCE_HEIGHT + 0.05),
                u(0.06),
                u(0.06),
                DVec3::X,
                0.0,
            ),
        );
        rails[0].push(foot + DVec3::Y * u(0.08));
        rails[1].push(foot + DVec3::Y * u(FENCE_HEIGHT - HOOP - 0.05));
    }
    for rail in &rails {
        shapes::add(body, shapes::tube(rail, u(0.02), 4));
    }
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

/// Something either a height along the line or the same height all along.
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
/// top, its two sides and its two ends, textured a copy every `tile`
/// units from its start.
fn strip(
    body: &mut Body,
    rows: &[Row],
    x: (f64, f64),
    top: impl Height,
    bottom: impl Height,
    tile: f64,
) {
    if rows.len() < 2 {
        return;
    }
    let start = rows[0].along;
    let corner = |r: &Row, x: f64, y: f64| r.at + r.right * x + DVec3::Y * y;
    let (x0, x1) = x;
    let outside = (x1 - x0).signum();
    for pair in rows.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let (ta, tb) = (top.at(a.along), top.at(b.along));
        let (ba, bb) = (bottom.at(a.along), bottom.at(b.along));
        let (sa, sb) = (a.along - start, b.along - start);
        let (w0, w1) = (0.0, (x1 - x0).abs());
        face(
            body,
            [
                corner(a, x0, ta),
                corner(a, x1, ta),
                corner(b, x1, tb),
                corner(b, x0, tb),
            ],
            [[sa, w0], [sa, w1], [sb, w1], [sb, w0]],
            DVec3::Y,
            tile,
        );
        for (x, out) in [(x0, -outside), (x1, outside)] {
            face(
                body,
                [
                    corner(a, x, ba),
                    corner(b, x, bb),
                    corner(b, x, tb),
                    corner(a, x, ta),
                ],
                [[a.along, ba], [b.along, bb], [b.along, tb], [a.along, ta]],
                a.right * out,
                tile,
            );
        }
    }
    let last = rows.len() - 1;
    for (r, out) in [
        (&rows[0], rows[0].at - rows[1].at),
        (&rows[last], rows[last].at - rows[last - 1].at),
    ] {
        let (t, b) = (top.at(r.along), bottom.at(r.along));
        if t <= b {
            continue;
        }
        face(
            body,
            [
                corner(r, x0, b),
                corner(r, x1, b),
                corner(r, x1, t),
                corner(r, x0, t),
            ],
            [[x0, b], [x1, b], [x1, t], [x0, t]],
            out,
            tile,
        );
    }
}

/// A face standing along `rows` at `x` units right of the line, from
/// `bottom` up to `top`, facing `out` (1 right, -1 left): a skin on a
/// wall's face.
fn skin(
    body: &mut Body,
    rows: &[Row],
    x: f64,
    out: f64,
    top: impl Height,
    bottom: impl Height,
    tile: f64,
) {
    let corner = |r: &Row, y: f64| r.at + r.right * x + DVec3::Y * y;
    for pair in rows.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let (ta, tb) = (top.at(a.along), top.at(b.along));
        let (ba, bb) = (bottom.at(a.along), bottom.at(b.along));
        if ta <= ba && tb <= bb {
            continue;
        }
        face(
            body,
            [corner(a, ba), corner(b, bb), corner(b, tb), corner(a, ta)],
            [[a.along, ba], [b.along, bb], [b.along, tb], [a.along, ta]],
            a.right * out,
            tile,
        );
    }
}

/// A shape `section` (points of metres back from the edge and up from the
/// top, anticlockwise seen from the line's start on the right, its ends
/// capped where it's convex) swept along `rows` of platform `p`, at
/// heights over the line `base` gives.
fn sweep(body: &mut Body, p: &Side, rows: &[Row], section: &[(f64, f64)], base: impl Height) {
    if rows.len() < 2 || section.len() < 3 {
        return;
    }
    let at = |r: &Row, (x, h): (f64, f64)| {
        r.at + r.right * p.x(x) + DVec3::Y * (base.at(r.along) + u(h))
    };
    let n = section.len();
    // Anticlockwise from the start on the right: seen from the left the
    // other way round, so its outsides are turned with the side.
    let area: f64 = (0..n)
        .map(|i| {
            let (a, b) = (section[i], section[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    let turn = area.signum();
    for pair in rows.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        for i in 0..n {
            let (s, t) = (section[i], section[(i + 1) % n]);
            let (dx, dh) = (t.0 - s.0, t.1 - s.1);
            let outwards = a.right * (p.side * dh * turn) - DVec3::Y * (dx * turn);
            let long = (dx * dx + dh * dh).sqrt();
            face(
                body,
                [at(a, s), at(a, t), at(b, t), at(b, s)],
                [
                    [a.along, 0.0],
                    [a.along, u(long)],
                    [b.along, u(long)],
                    [b.along, 0.0],
                ],
                outwards,
                u(2.0),
            );
        }
    }
    let last = rows.len() - 1;
    for (r, out) in [
        (&rows[0], rows[0].at - rows[1].at),
        (&rows[last], rows[last].at - rows[last - 1].at),
    ] {
        let corners: Vec<DVec3> = section.iter().map(|&s| at(r, s)).collect();
        fan(body, &corners, out);
    }
}

/// A flat convex shape through `corners`, facing `outwards`.
fn fan(body: &mut Body, corners: &[DVec3], outwards: DVec3) {
    if corners.len() < 3 {
        return;
    }
    let n = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
    let flip = n.dot(outwards) < 0.0;
    let normal = outwards.normalize_or_zero();
    let start = body.positions.len() as u32;
    for c in corners {
        body.positions.push([c.x as f32, c.y as f32, c.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push([0.0, 0.0]);
    }
    for k in 1..corners.len() as u32 - 1 {
        if flip {
            body.indices.extend([start, start + k + 1, start + k]);
        } else {
            body.indices.extend([start, start + k, start + k + 1]);
        }
    }
}

/// A flat board of `thick` units cut to `outline` (convex, metres across
/// `across` and up `up` from `at`), its faces towards and away from
/// `facing`: a valance board, a sign's blank.
fn prism(
    body: &mut Body,
    at: DVec3,
    (across, up, facing): (DVec3, DVec3, DVec3),
    outline: &[DVec2],
    thick: f64,
) {
    let corner = |q: DVec2, t: f64| at + across * u(q.x) + up * u(q.y) + facing * t;
    let front: Vec<DVec3> = outline.iter().map(|&q| corner(q, thick / 2.0)).collect();
    let back: Vec<DVec3> = outline.iter().map(|&q| corner(q, -thick / 2.0)).collect();
    fan(body, &front, facing);
    fan(body, &back, -facing);
    let n = outline.len();
    let c = centroid(outline);
    for i in 0..n {
        let j = (i + 1) % n;
        let q = (outline[i] + outline[j]) / 2.0 - c;
        face(
            body,
            [front[i], front[j], back[j], back[i]],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            across * q.x + up * q.y,
            1.0,
        );
    }
}

fn centroid(points: &[DVec2]) -> DVec2 {
    points.iter().copied().sum::<DVec2>() / points.len().max(1) as f64
}

/// A flat picture `face` (inches, as a sign's) `size` metres, its middle at
/// `middle`, read across `across` and up `up`, facing `facing`.
fn picture(
    body: &mut Body,
    middle: DVec3,
    (across, up, facing): (DVec3, DVec3, DVec3),
    face: &crate::signs::faces::Face,
    outline: &[glam::Vec2],
) {
    let start = body.positions.len() as u32;
    for q in outline {
        let p = middle + across * u(f64::from(q.x) * 0.0254) + up * u(f64::from(q.y) * 0.0254);
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals
            .push([facing.x as f32, facing.y as f32, facing.z as f32]);
        body.uvs.push(face.uv.at(*q));
    }
    let flip = across.cross(up).dot(facing) < 0.0;
    for k in 1..outline.len() as u32 - 1 {
        if flip {
            body.indices.extend([start, start + k + 1, start + k]);
        } else {
            body.indices.extend([start, start + k, start + k + 1]);
        }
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

/// How a station's pieces look past their material and colour: the
/// blister paving's domes, the pictures on its boards and its clocks', the
/// sheen of its steel. False for a piece that isn't a station's.
pub(super) fn dress(
    name: &str,
    path: &PathSettings,
    look: &mut axcenity_assets::ModelMaterial,
) -> bool {
    match name {
        "PlatformTactile" => {
            look.normal_texture = Some(looks::blisters());
            look.normal_scale = 1.0;
            look.roughness = 0.9;
        }
        "PlatformHexTiles" => {
            look.base_color = [1.0; 4];
            look.base_color_texture = Some(looks::hex_tiles());
            look.metalness = 0.0;
            look.roughness = 0.45;
        }
        "PlatformGranite" => {
            look.roughness = 0.5;
        }
        "StationPylons" | "EscalatorBalustrades" | "EscalatorTruss" => {
            look.metalness = 0.5;
            look.roughness = 0.4;
        }
        "EscalatorSteps" => {
            look.metalness = 0.4;
            look.roughness = 0.55;
        }
        "PlatformSteel" | "CanopySteel" | "CanopyColumns" | "StationHelpPoints"
        | "TicketMachines" => {
            look.metalness = 0.3;
            look.roughness = 0.6;
        }
        "CanopyRoof" => {
            look.metalness = 0.4;
            look.roughness = 0.55;
        }
        "StationNameBoards" | "StationClockFaces" | "WayOutSignsAhead" | "WayOutSignsBehind" => {
            let face = match name {
                "StationNameBoards" => crate::signs::faces::station_name(path.station_name.trim()),
                "StationClockFaces" => crate::signs::faces::station_clock(),
                "WayOutSignsAhead" => crate::signs::faces::way_out(true),
                _ => crate::signs::faces::way_out(false),
            };
            look.base_color = [1.0; 4];
            look.base_color_texture = Some(face.image.clone());
            look.metalness = 0.0;
            look.roughness = 0.5;
        }
        _ => return false,
    }
    true
}
