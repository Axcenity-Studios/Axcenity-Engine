//! Railway track a TerrainPath lays when its `Surface` is Track (trains
//! stage R1): standard gauge steel rails on ties, in a bed of crushed
//! stone ballast, one track or more side by side `TrackSpacing` apart.
//! Like a road's surface ([`roads`](crate::roads)), the ballast bed is a
//! profile swept along the path's line, so Apply, bridges, tunnels and
//! embankments treat a railway as they treat a road; the ties are laid
//! across the line one by one, each square to it, and the rails swept
//! along it on their pads or tie plates.
//!
//! Real sizes, in metres (a unit is 0.35 m): rails 1.435 m apart between
//! their inner faces, each 172 mm tall with a 72 mm head and a 150 mm
//! foot; concrete ties 2.6 m long, 0.22 m deep at the rail seats and
//! thinner in the middle, 0.6 m apart, the rails held by steel clips on
//! rubber pads; wood ties 2.59 m by 229 by 178 mm, about 0.5 m apart,
//! each a little askew, the rails on steel tie plates spiked down. The
//! ballast lies 0.3 m deep under the ties, fills between them to just
//! under their tops, reaches 0.4 m past their ends and falls to the
//! ground at 1 in 1.5.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3};

use crate::paths::PathSettings;
use crate::roads::{Piece, cut, flat, kept};

mod buffers;
pub mod cant;
pub mod crossovers;
pub mod platforms;
mod rust_stain;
pub mod station;
pub mod stock;
pub(crate) mod train;

pub use cant::{LINE_SPEED, fastest_for, tightest_bend, tightest_radius};
pub use platforms::{Canopy, PLATFORM_LENGTH, Platforms, SHORTEST_PLATFORM, StationStyle};

/// A length in metres, in units.
const fn u(metres: f64) -> f64 {
    metres / 0.35
}

/// Standard gauge: between the rails' inner faces.
pub const GAUGE: f64 = 1.435;
/// Units between the middles of two tracks side by side (4.1 m, a main
/// line's), and the closest two may be (3.6 m, an old yard's).
pub const TRACK_SPACING: f64 = 4.1 / 0.35;
pub const TIGHTEST_SPACING: f64 = 3.6 / 0.35;
/// A rail's height, its head's width and its foot's.
const RAIL_TALL: f64 = 0.172;
const HEAD: f64 = 0.072;
/// The ballast's depth under the ties, how far its top lies under theirs
/// (so they show), how far its shoulder reaches past their ends, and its
/// sides' fall (across per up).
const UNDER_TIES: f64 = 0.3;
const CRIB_DROP: f64 = 0.04;
const SHOULDER: f64 = 0.4;
const SIDE_SLOPE: f64 = 1.5;
/// Units the bed reaches below the line, as a road's pieces do, so ground
/// Apply hasn't shaped yet shows no gap under it.
const BURY: f64 = 0.8;
/// Units one copy of a texture covers on the ties and rails.
const TILE: f64 = 4.0;

/// The photographed ballast (`assets/rail/textures`) the bed is drawn
/// with: the editor writes it into a project when a railway uses it;
/// without it, it's the built-in Granite.
pub const BALLAST_MATERIAL: &str = "assets/materials/TrackBallast.material.json";

/// Weathered granite ballast, and a little-used siding's, browner with
/// dust, rust and soil washed in.
const BALLAST: Color3 = Color3::new(0.6, 0.59, 0.56);
const OLD_BALLAST: Color3 = Color3::new(0.5, 0.46, 0.4);
/// Rail steel: its sides brown with the rust off the wheels and brakes,
/// a long unused rail's redder; the running face polished by wheels, and
/// rusted over when no train has passed in a long time.
const RAIL_SIDE: Color3 = Color3::new(0.29, 0.23, 0.19);
const RUSTY_SIDE: Color3 = Color3::new(0.36, 0.22, 0.14);
const RAIL_HEAD: Color3 = Color3::new(0.8, 0.8, 0.79);
const RUSTY_HEAD: Color3 = Color3::new(0.44, 0.3, 0.21);
/// Precast concrete ties: pale when new, standing out from the stones,
/// greyer and dirtier on an old line.
const CONCRETE_TIE: Color3 = Color3::new(0.76, 0.75, 0.72);
const OLD_CONCRETE_TIE: Color3 = Color3::new(0.6, 0.58, 0.54);
/// Creosoted wood ties: dark brown, some newer and darker, some old and
/// faded to grey-brown.
const WOOD_TIE: Color3 = Color3::new(0.3, 0.23, 0.17);
const WOOD_TIE_DARK: Color3 = Color3::new(0.2, 0.15, 0.11);
const WOOD_TIE_OLD: Color3 = Color3::new(0.42, 0.37, 0.32);
/// The rubber pads under the rails, the clips holding them, and the
/// steel tie plates and spikes on wood ties.
const PAD: Color3 = Color3::new(0.05, 0.05, 0.05);
const CLIP: Color3 = Color3::new(0.5, 0.49, 0.47);
/// The cast iron shoulders cast into a concrete tie that hold the clips.
const SHOULDER_IRON: Color3 = Color3::new(0.24, 0.23, 0.22);
const PLATE: Color3 = Color3::new(0.3, 0.25, 0.2);
/// Loose ballast stones, as the photographed bed reads overall; browner
/// on an old line.
const LOOSE_STONE: Color3 = Color3::new(0.55, 0.54, 0.51);
const OLD_LOOSE_STONE: Color3 = Color3::new(0.55, 0.5, 0.44);

/// What a railway's ties are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ties {
    /// Precast concrete, the rails held by steel clips on rubber pads: a
    /// main line's.
    #[default]
    Concrete,
    /// Creosoted wood, the rails on steel tie plates held by spikes: a
    /// branch line's, a siding's, an older line's.
    Wood,
}

impl Ties {
    pub const NAMES: [&'static str; 2] = ["Concrete", "Wood"];

    pub fn from_name(name: &str) -> Ties {
        match name {
            "Wood" => Ties::Wood,
            _ => Ties::Concrete,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Ties::Concrete => "Concrete",
            Ties::Wood => "Wood",
        }
    }

    /// A tie's length across the track, depth, width along it, and the
    /// distance from one tie's middle to the next (metres).
    fn size(self) -> (f64, f64, f64, f64) {
        match self {
            Ties::Concrete => (2.6, 0.22, 0.26, 0.6),
            Ties::Wood => (2.59, 0.178, 0.229, 0.495),
        }
    }

    /// The height of the rails' seat over a tie's top: a 10 mm rubber
    /// pad, or a 16 mm steel tie plate.
    fn seat(self) -> f64 {
        match self {
            Ties::Concrete => 0.01,
            Ties::Wood => 0.016,
        }
    }
}

/// Each track's middle, units right of the line: `tracks` of them,
/// `spacing` apart, centred on it.
pub fn track_middles(path: &PathSettings) -> Vec<f64> {
    let n = path.tracks.max(1);
    let spacing = f64::from(path.track_spacing);
    (0..n)
        .map(|k| (f64::from(k) - f64::from(n - 1) / 2.0) * spacing)
        .collect()
}

/// How each point of `line` (a railway's, laid as `path`) tilts on a
/// curve: its tracks' rise across per unit, right of the line as
/// `rail::lay` lays it (+ raises the right side).
pub(crate) fn line_tilts(path: &PathSettings, line: &[DVec3]) -> Vec<f64> {
    cant::tilts(path, line)
}

/// How far (units) a track's middle rises where it tilts `tilt`: each
/// track turns about its inner rail.
pub(crate) fn tilt_lift(tilt: f64) -> f64 {
    cant::lift(tilt, 0.0, 0.0)
}

/// Each track's rails' middles, units right of the line: its left rail's
/// then its right's, as [`track_middles`] orders the tracks and [`lay`]
/// lays them.
pub(crate) fn rail_offsets(path: &PathSettings) -> Vec<[f64; 2]> {
    track_middles(path)
        .into_iter()
        .map(|middle| {
            [
                middle - u(GAUGE / 2.0 + HEAD / 2.0),
                middle + u(GAUGE / 2.0 + HEAD / 2.0),
            ]
        })
        .collect()
}

/// Units from a track's middle to its ties' ends.
pub(crate) fn tie_half(path: &PathSettings) -> f64 {
    u(path.ties.size().0 / 2.0)
}

/// A long timber's width under a diamond (metres).
const TIMBER_WIDE: f64 = 0.25;
/// A rail head's width, and the bed's shoulder past the ties' ends, in
/// units.
pub(crate) const HEAD_UNITS: f64 = HEAD / 0.35;
pub(crate) const SHOULDER_UNITS: f64 = SHOULDER / 0.35;

/// The height of the ties' tops above the line (metres).
fn tie_top(path: &PathSettings) -> f64 {
    UNDER_TIES + path.ties.size().1
}

/// Units the rails' running surface stands above the path's line: where
/// a train's wheels run.
pub fn rail_top(path: &PathSettings) -> f64 {
    u(tie_top(path) + path.ties.seat() + RAIL_TALL)
}

/// The ballast bed's cross-section (units, X right of the line, Y up
/// from it), closed: its flat top between the tracks and past the ties'
/// ends, its edges rounded over, its sides falling at 1 in 1.5 to the
/// ground where the path's `Width` ends (or further, when the path is
/// too narrow for the bed), and on under the ground.
pub fn bed(path: &PathSettings) -> Vec<DVec2> {
    let top = u(tie_top(path) - CRIB_DROP);
    let crest = bed_crest(path);
    let toe = bed_toe(path);
    let slope = (toe - crest) / top;
    // The right half from under the ground up its side, over the rounded
    // edge onto the top: two points on the curve between them.
    let round = u(0.12);
    let right = [
        DVec2::new(toe + slope * BURY, -BURY),
        DVec2::new(toe, 0.0),
        DVec2::new(crest + round, top - round * 0.45),
        DVec2::new(crest + round * 0.5, top - round * 0.12),
        DVec2::new(crest - round * 0.3, top),
    ];
    // Across the top, a point under each end of each track's ties: on a
    // curve each track tilts about its own inner rail (`cant::bed_lift`),
    // so a double track's top is a sawtooth, which a top of only its two
    // edges would draw as one plane, burying a track's low side.
    let tie_half = u(path.ties.size().0 / 2.0);
    let flat = right[right.len() - 1].x;
    let mut across: Vec<f64> = track_middles(path)
        .iter()
        .flat_map(|m| [m - tie_half, m + tie_half])
        .filter(|x| x.abs() < flat - 1e-6)
        .collect();
    across.sort_by(|a, b| b.total_cmp(a));
    across.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    // Anticlockwise from the bottom left: across the bottom, up the
    // right side, across the top and down the left side.
    let mut outline = vec![DVec2::new(-right[0].x, right[0].y)];
    outline.extend(right);
    outline.extend(across.into_iter().map(|x| DVec2::new(x, top)));
    outline.extend(right.iter().rev().map(|p| DVec2::new(-p.x, p.y)));
    // The last is the left bottom corner again.
    outline.pop();
    outline
}

/// Units from the line to the edge of the bed's flat top, each side.
pub(crate) fn bed_crest(path: &PathSettings) -> f64 {
    let middles = track_middles(path);
    let outmost = middles.iter().fold(0.0_f64, |a, m| a.max(m.abs()));
    outmost + u(path.ties.size().0 / 2.0 + SHOULDER)
}

/// Units from the line to the foot of the bed's side, each side: where
/// the path's `Width` ends, or further when it's too narrow for the bed.
fn bed_toe(path: &PathSettings) -> f64 {
    let top = u(tie_top(path) - CRIB_DROP);
    (f64::from(path.width) / 2.0).max(bed_crest(path) + top * SIDE_SLOPE)
}

/// The bed's look: photographed ballast, browner on an old siding.
pub(crate) fn bed_look(path: &PathSettings) -> (Material, Color3, String) {
    let t = path.rail_rust;
    let color = mix(BALLAST, OLD_BALLAST, t);
    let variant = if path.surface_variant.is_empty() {
        String::new()
    } else {
        path.surface_variant.clone()
    };
    (Material::Granite, color, variant)
}

fn bed_look_pair(path: &PathSettings) -> (Material, Color3) {
    let (material, color, _) = bed_look(path);
    (material, color)
}

fn mix(a: Color3, b: Color3, t: f32) -> Color3 {
    Color3::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
    )
}

/// A rail's cross-section (metres, X across from its middle, Y up from
/// its foot), anticlockwise: the foot, thin at its edges, the web, and
/// the head with its top rounded over at the corners.
fn rail_outline() -> Vec<DVec2> {
    // The right half, from the foot's edge up to the top's middle.
    let right = [
        (0.075, 0.0),
        (0.075, 0.011),
        (0.022, 0.027),
        (0.0085, 0.04),
        (0.0085, 0.114),
        (0.026, 0.127),
        (HEAD / 2.0, 0.136),
        (HEAD / 2.0, 0.161),
        (0.031, 0.169),
        (0.018, RAIL_TALL),
    ];
    // Anticlockwise from the foot's bottom left: across the bottom, up
    // the right side, across the top and down the left side.
    let mut outline: Vec<DVec2> = right.iter().map(|&(x, y)| DVec2::new(x, y)).collect();
    outline.extend(right.iter().rev().map(|&(x, y)| DVec2::new(-x, y)));
    outline
}

/// One frame along `line` (open, its points `alongs` along it): the
/// point `along` units along it (seen from above), the way it runs there
/// (unit, climbing with it), its right (level) and the up square to both.
fn frame_at(line: &[DVec3], alongs: &[f64], along: f64) -> Option<(DVec3, DVec3, DVec3, DVec3)> {
    let total = *alongs.last()?;
    if line.len() < 2 || along < -1e-6 || along > total + 1e-6 {
        return None;
    }
    let mut i = alongs
        .partition_point(|&a| a < along)
        .clamp(1, line.len() - 1);
    // Past any point that stands on the one before it.
    while i + 1 < line.len() && alongs[i] - alongs[i - 1] <= 1e-9 {
        i += 1;
    }
    while i > 1 && alongs[i] - alongs[i - 1] <= 1e-9 {
        i -= 1;
    }
    let (a, b) = (line[i - 1], line[i]);
    let length = alongs[i] - alongs[i - 1];
    if length <= 1e-9 {
        return None;
    }
    let t = ((along - alongs[i - 1]) / length).clamp(0.0, 1.0);
    let at = a.lerp(b, t);
    let way = (b - a).normalize();
    let right = way.cross(DVec3::Y).try_normalize()?;
    let up = right.cross(way).normalize();
    Some((at, way, right, up))
}

/// How the track tilts along its line ([`cant`]): each point's distance
/// along it and its tilt there.
pub(crate) struct Cant {
    alongs: Vec<f64>,
    tilts: Vec<f64>,
}

impl Cant {
    fn new(path: &PathSettings, line: &[DVec3]) -> Self {
        Self {
            alongs: cant::alongs(line),
            tilts: cant::tilts(path, line),
        }
    }

    fn tilt(&self, along: f64) -> f64 {
        cant::tilt_at(&self.alongs, &self.tilts, along)
    }

    /// How far the point `x` units right of the line rises, `along`
    /// units along it, on the track whose middle is `middle`.
    fn lift(&self, along: f64, middle: f64, x: f64) -> f64 {
        cant::lift(self.tilt(along), middle, x)
    }
}

/// The frame of the track `middle` units right of `line`, `along` units
/// along it, as [`frame_at`] gives the line's, tilted by its cant: the
/// track's middle (risen with it), the way it runs, and its right and up
/// turned with the tilt.
fn tilted_frame(
    line: &[DVec3],
    cant: &Cant,
    along: f64,
    middle: f64,
) -> Option<(DVec3, DVec3, DVec3, DVec3)> {
    let (at, way, right, up) = frame_at(line, &cant.alongs, along)?;
    let tilt = cant.tilt(along);
    let (sin, cos) = tilt.atan().sin_cos();
    Some((
        at + right * middle + up * cant.lift(along, middle, middle),
        way,
        right * cos + up * sin,
        up * cos - right * sin,
    ))
}

/// The line `x` units right of `run` (whose first point is `start` units
/// along the path; a ring when `closed`), risen as the track whose middle
/// is `middle` tilts there: what a rail is swept along.
fn rail_line(
    run: &[DVec3],
    start: f64,
    closed: bool,
    cant: &Cant,
    middle: f64,
    x: f64,
) -> Vec<DVec3> {
    let n = run.len();
    let mut along = start;
    (0..n)
        .map(|i| {
            if i > 0 {
                along += flat(run[i - 1], run[i]);
            }
            let (a, b) = if closed {
                (run[(i + n - 1) % n], run[(i + 1) % n])
            } else {
                (run[i.saturating_sub(1)], run[(i + 1).min(n - 1)])
            };
            let way = DVec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or_zero();
            let right = way.cross(DVec3::Y).normalize_or_zero();
            run[i] + right * x + DVec3::Y * cant.lift(along, middle, x)
        })
        .collect()
}

/// The path of a spring clip's rod (metres: along the rail, out from its
/// middle, up from the rail seat), as a Pandrol-style clip lies: its
/// straight leg driven into the shoulder along the rail, a loop round
/// outside the shoulder, and its toe back over the shoulder's end, down
/// onto the rail's foot.
const CLIP_ROD: [(f64, f64, f64); 13] = [
    (-0.035, 0.105, 0.030),
    (0.030, 0.105, 0.030),
    (0.050, 0.115, 0.034),
    (0.058, 0.132, 0.040),
    (0.050, 0.150, 0.046),
    (0.030, 0.157, 0.050),
    (-0.020, 0.157, 0.052),
    (-0.045, 0.150, 0.052),
    (-0.058, 0.132, 0.050),
    (-0.058, 0.110, 0.045),
    (-0.055, 0.090, 0.034),
    (-0.050, 0.075, 0.022),
    (-0.045, 0.066, 0.019),
];
/// The clip's rod: 19 mm round, drawn with five sides.
const CLIP_RADIUS: f64 = 0.0095;

/// One clip on `side` of the rail whose foot's middle is `rail`, in the
/// tie's `axes` (along, up, right), the seat `seat` m over the line. The
/// clips either side of a rail are turned half round from each other.
fn clip(
    body: &mut Body,
    rail: DVec3,
    axes: [DVec3; 3],
    side: f64,
    seat: f64,
) -> Result<(), String> {
    let [way, up, right] = axes;
    let rod: Vec<DVec3> = CLIP_ROD
        .iter()
        .map(|&(a, c, h)| rail + way * u(side * a) + right * u(side * c) + up * u(seat + h))
        .collect();
    let ring: Vec<DVec2> = (0..5)
        .map(|k| {
            let t = k as f64 / 5.0 * std::f64::consts::TAU;
            DVec2::new(t.cos(), t.sin()) * u(CLIP_RADIUS)
        })
        .collect();
    let how = Sweep {
        tile: TILE,
        ..Sweep::default()
    };
    let mut part = profile::sweep(&ring, &rod, &how)?;
    part.pieces.clear();
    crate::street_kit::shapes::add(body, part);
    Ok(())
}

/// Ballast spilled past the bed's foot, so it doesn't end in a ruled line
/// on the ground: a thin sheet out from under its side, its outer edge
/// wandering 0.15 to 0.75 m out along it, and loose stones scattered
/// further, fewer the further out. Along `open` (its points `alongs`
/// along it) where `stretches` keep the bed: the sheet, drawn in the
/// bed's look, and the stones; neither collides.
fn spill(
    path: &PathSettings,
    open: &[DVec3],
    alongs: &[f64],
    stretches: &[(f64, f64)],
) -> (Body, Body) {
    let toe = bed_toe(path);
    let mut body = Body::default();
    let mut stones_body = Body::default();
    let step = u(0.5);
    // A smooth wander along the line from two waves with their own
    // phases each side.
    let wander = |along: f64, side: usize| {
        let phase = |salt| noise(side, 0, salt) * std::f64::consts::TAU;
        let m = along * 0.35;
        0.5 + 0.3 * (m / 1.7 + phase(11)).sin() + 0.2 * (m / 0.6 + phase(12)).sin()
    };
    let uv = |p: DVec3| [(p.x / 8.0) as f32, (p.z / 8.0) as f32];
    let push = |body: &mut Body, p: DVec3, normal: DVec3| {
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push(uv(p));
    };
    let mut stone = 0;
    for &(a, b) in stretches {
        let count = ((b - a) / step).ceil().max(1.0) as usize;
        for (side, sign) in [(0usize, 1.0f64), (1, -1.0)] {
            // The sheet: three corners across at each step, under the
            // side's foot, at its middle and at its wandering edge.
            let mut rows = Vec::new();
            for i in 0..=count {
                let along = (a + (b - a) * i as f64 / count as f64).min(b);
                let Some((at, _, right, _)) = frame_at(open, alongs, along) else {
                    continue;
                };
                // Ragged from one step to the next, too.
                let jag = 0.14 * (noise(side + 4, i, 13) - 0.5);
                let reach = u(0.15 + 0.6 * wander(along, side) + jag);
                let out = right * sign;
                rows.push([
                    at + out * (toe - u(0.15)) + DVec3::Y * u(0.02),
                    at + out * (toe + reach * 0.5) + DVec3::Y * u(0.012),
                    at + out * (toe + reach) - DVec3::Y * u(0.01),
                ]);
            }
            for pair in rows.windows(2) {
                for k in 0..2 {
                    let quad = [pair[0][k], pair[0][k + 1], pair[1][k + 1], pair[1][k]];
                    let start = body.positions.len() as u32;
                    for &p in &quad {
                        push(&mut body, p, DVec3::Y);
                    }
                    // Facing up, whichever way round the corners run.
                    let n = (quad[1] - quad[0]).cross(quad[2] - quad[0]);
                    if n.y >= 0.0 {
                        body.indices.extend([
                            start,
                            start + 1,
                            start + 2,
                            start,
                            start + 2,
                            start + 3,
                        ]);
                    } else {
                        body.indices.extend([
                            start,
                            start + 2,
                            start + 1,
                            start,
                            start + 3,
                            start + 2,
                        ]);
                    }
                }
            }
            // Loose stones round the sheet's edge: about twenty a metre
            // each side, most right at it, a few further out.
            let stones = ((b - a) * 0.35 * 20.0) as usize;
            for _ in 0..stones {
                stone += 1;
                let r = |salt| noise(side + 2, stone, salt);
                let along = a + (b - a) * r(1);
                let Some((at, way, right, _)) = frame_at(open, alongs, along) else {
                    continue;
                };
                let reach = u(0.15 + 0.6 * wander(along, side));
                let out = toe + reach - u(0.12) + u(0.8) * r(2) * r(2) * r(2);
                let size = u(0.03 + 0.035 * r(3));
                let middle = at + right * (sign * out) + DVec3::Y * (size * 0.25);
                let turn = r(4) * std::f64::consts::TAU;
                let (x, z) = (
                    way * turn.cos() + right * turn.sin(),
                    right * turn.cos() - way * turn.sin(),
                );
                // A crushed stone: a rough six-sided waist, three
                // corners round a flattish top and one under it, each
                // pulled in or out a little.
                let ring = |angle: f64, radius: f64, height: f64, salt: u64| {
                    let (sin, cos) = angle.sin_cos();
                    middle
                        + (x * cos + z * sin) * (size * radius * (0.8 + 0.4 * r(salt)))
                        + DVec3::Y * (size * height)
                };
                let mut tips: Vec<DVec3> = (0..6)
                    .map(|k| {
                        let angle =
                            f64::from(k) * std::f64::consts::FRAC_PI_3 + 0.3 * r(20 + k as u64);
                        ring(angle, 1.0, 0.15 * (r(30 + k as u64) - 0.5), 40 + k as u64)
                    })
                    .collect();
                for k in 0..3 {
                    let angle = (30.0 + 120.0 * f64::from(k)).to_radians();
                    tips.push(ring(
                        angle,
                        0.55,
                        0.42 + 0.1 * r(50 + k as u64),
                        60 + k as u64,
                    ));
                }
                tips.push(middle - DVec3::Y * (size * 0.35));
                for (i, j, k) in [
                    (6, 7, 8),
                    (0, 1, 6),
                    (1, 2, 7),
                    (1, 7, 6),
                    (2, 3, 7),
                    (3, 4, 8),
                    (3, 8, 7),
                    (4, 5, 8),
                    (5, 0, 6),
                    (5, 6, 8),
                    (0, 1, 9),
                    (1, 2, 9),
                    (2, 3, 9),
                    (3, 4, 9),
                    (4, 5, 9),
                    (5, 0, 9),
                ] {
                    let (p, q, w) = (tips[i], tips[j], tips[k]);
                    let mut n = (q - p).cross(w - p);
                    let outwards = (p + q + w) / 3.0 - middle;
                    let start = stones_body.positions.len() as u32;
                    if n.dot(outwards) < 0.0 {
                        n = -n;
                        for c in [p, w, q] {
                            push(&mut stones_body, c, n.normalize_or_zero());
                        }
                    } else {
                        for c in [p, q, w] {
                            push(&mut stones_body, c, n.normalize_or_zero());
                        }
                    }
                    stones_body.indices.extend([start, start + 1, start + 2]);
                }
            }
        }
    }
    (body, stones_body)
}

/// A box in `frame`'s axes (along, up, right), its middle `at`, half its
/// size along each (units): 24 corners, 12 triangles, textured across
/// each face.
pub(crate) fn brick(body: &mut Body, at: DVec3, axes: [DVec3; 3], half: [f64; 3]) {
    let corner = |s: [f64; 3]| {
        at + axes[0] * (half[0] * s[0]) + axes[1] * (half[1] * s[1]) + axes[2] * (half[2] * s[2])
    };
    // Each face: its normal's axis and sign, and two axes across it.
    let faces: [(usize, f64); 6] = [
        (0, 1.0),
        (0, -1.0),
        (1, 1.0),
        (1, -1.0),
        (2, 1.0),
        (2, -1.0),
    ];
    for (axis, sign) in faces {
        let (p, q) = ((axis + 1) % 3, (axis + 2) % 3);
        let normal = axes[axis] * sign;
        let start = body.positions.len() as u32;
        for (sp, sq) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let mut s = [0.0; 3];
            s[axis] = sign;
            s[p] = sp;
            s[q] = sq;
            let c = corner(s);
            body.positions.push([c.x as f32, c.y as f32, c.z as f32]);
            body.normals
                .push([normal.x as f32, normal.y as f32, normal.z as f32]);
            body.uvs.push([
                ((sp * half[p]) / TILE) as f32,
                ((sq * half[q]) / TILE) as f32,
            ]);
        }
        // p × q = axis, so (p, q) corners run anticlockwise seen along
        // +axis; on a -axis face they're wound the other way.
        if sign > 0.0 {
            body.indices
                .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
        } else {
            body.indices
                .extend([start, start + 2, start + 1, start, start + 3, start + 2]);
        }
    }
}

/// A stable number from 0 to 1 for the `k`th tie of track `track`.
fn noise(track: usize, k: usize, salt: u64) -> f64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64 ^ salt;
    for byte in (track as u64)
        .to_le_bytes()
        .into_iter()
        .chain((k as u64).to_le_bytes())
    {
        h ^= u64::from(byte);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    (h >> 11) as f64 / (1_u64 << 53) as f64
}

/// How the track's steel catches the light (`roads.rs` calls it for
/// every piece): rust is matte and not metallic, so a rail's sides, its
/// tie plates and spikes are; the band wheels run on is polished bright
/// steel, rusting over as `rust` (0 to 1) grows.
pub(crate) fn dress(name: &str, path: &PathSettings, look: &mut axcenity_assets::ModelMaterial) {
    if platforms::dress(name, path, look) {
        return;
    }
    let rust = path.rail_rust;
    match name {
        "Rails" | "TiePlates" => {
            look.metalness = 0.15;
            look.roughness = 0.85;
        }
        "RailHeads" => {
            // Partly diffuse: worn steel's fine scratches scatter the
            // sky, so the band reads bright from any side, as it does.
            look.metalness = 0.55 * (1.0 - rust);
            look.roughness = 0.35 + 0.5 * rust;
        }
        "RailClips" => {
            look.metalness = 0.5;
            look.roughness = 0.6;
        }
        "RailShoulders" => {
            look.metalness = 0.2;
            look.roughness = 0.8;
        }
        "RailRust" => rust_stain::dress(rust, look),
        // Dusty stone: no sheen to catch the sky.
        "BallastStones" => {
            look.metalness = 0.0;
            look.roughness = 0.95;
        }
        "BufferFrames" => {
            look.metalness = 0.15;
            look.roughness = 0.85;
        }
        "Buffers" => {
            look.metalness = 0.45;
            look.roughness = 0.5;
        }
        "BufferBeams" => {
            look.roughness = 0.7;
        }
        _ => {}
    }
}

/// Sweeps one rail of `shape` along `line` (on its seats, `seat` metres
/// over the line) into the pieces "Rails" and, `head`, the bright band
/// wheels run on into "RailHeads".
fn sweep_rail(
    pieces: &mut Vec<Piece>,
    shape: &[DVec2],
    line: &[DVec3],
    seat: f64,
    rust: f32,
    how: &Sweep,
    head: bool,
) -> Result<(), String> {
    let outline: Vec<DVec2> = shape
        .iter()
        .map(|p| DVec2::new(u(p.x), u(seat + p.y)))
        .collect();
    let mut steel = profile::sweep(&outline, line, how)?;
    steel.pieces.clear();
    put(
        pieces,
        "Rails",
        steel,
        (Material::Metal, mix(RAIL_SIDE, RUSTY_SIDE, rust)),
    );
    if !head {
        return Ok(());
    }
    // The bright band wheels run on, a hair over the head.
    let band = [
        DVec2::new(-u(0.019), u(seat + RAIL_TALL - 0.004)),
        DVec2::new(u(0.019), u(seat + RAIL_TALL - 0.004)),
        DVec2::new(u(0.017), u(seat + RAIL_TALL + 0.0012)),
        DVec2::new(-u(0.017), u(seat + RAIL_TALL + 0.0012)),
    ];
    let mut band = profile::sweep(&band, line, how)?;
    band.pieces.clear();
    put(
        pieces,
        "RailHeads",
        band,
        (
            Material::Metal,
            mix(RAIL_HEAD, RUSTY_HEAD, (rust * 1.2).min(1.0)),
        ),
    );
    Ok(())
}

/// Adds `part` to the piece `name`, made with `look` the first time.
fn put(pieces: &mut Vec<Piece>, name: &'static str, part: Body, look: (Material, Color3)) {
    if part.indices.is_empty() {
        return;
    }
    if let Some(piece) = pieces.iter_mut().find(|p| p.name == name) {
        crate::street_kit::shapes::add(&mut piece.body, part);
    } else {
        pieces.push(Piece {
            name,
            body: part,
            material: look.0,
            color: look.1,
            variant: String::new(),
            collides: false,
            // A stain casts no shadow of its own.
            shadow: name != "RailRust",
            retroreflection: 0.0,
        });
    }
}

/// Lays the track of `path` along `open` (its line, `length` units seen
/// from above, `closed` for a ring) where its bed is (`keep`: the
/// stretches not taken away, as a road's surface is): each track's ties,
/// their pads and clips or tie plates and spikes, and its two rails, each
/// making way where other tracks cross it as `crossed` says
/// ([`rail_crossings`](crate::rail_crossings)).
pub(crate) fn lay(
    path: &PathSettings,
    open: &[DVec3],
    length: f64,
    closed: bool,
    keep: &[(f64, f64)],
    crossed: &crate::rail_crossings::Crossed,
    pieces: &mut Vec<Piece>,
) -> Result<(), String> {
    let (tie_long, tie_deep, tie_wide, pitch) = path.ties.size();
    let top = tie_top(path);
    let seat = top + path.ties.seat();
    let rust = path.rail_rust;
    let stretches: Vec<(f64, f64)> = if closed {
        vec![(0.0, length)]
    } else {
        kept(length, &[keep])
    };
    // On a curve the bed's top tilts with the track on it.
    let cant = Cant::new(path, open);
    if let Some(bed) = pieces.iter_mut().find(|p| p.name == "Surface") {
        let shape = cant::BedShape {
            middles: track_middles(path),
            tie_half: u(tie_long / 2.0),
            top: u(tie_top(path) - CRIB_DROP),
            edge: bed_crest(path),
            side_slope: SIDE_SLOPE,
            tile: crate::roads::TILE,
        };
        cant::bank(&mut bed.body, open, &cant.tilts, &shape);
    }
    // What spilled past its foot: a sheet in the bed's look, and loose
    // stones of the bed's colour.
    // Not onto a crossing track's bed.
    let spilled = if closed {
        stretches.clone()
    } else {
        kept(length, &[keep, &crossed.bed])
    };
    let (sheet, stones) = spill(path, open, &cant.alongs, &spilled);
    put(pieces, "Surface", sheet, bed_look_pair(path));
    put(
        pieces,
        "BallastStones",
        stones,
        (Material::Granite, mix(LOOSE_STONE, OLD_LOOSE_STONE, rust)),
    );
    let rail_shape = rail_outline();
    for (track, middle) in track_middles(path).into_iter().enumerate() {
        let rails = [
            middle - u(GAUGE / 2.0 + HEAD / 2.0),
            middle + u(GAUGE / 2.0 + HEAD / 2.0),
        ];
        // The rails, swept along each stretch on their seats, each with a
        // gap where another track's rail crosses it.
        let runs = crate::rail_crossings::rail_runs(&stretches, crossed.gaps.get(track));
        for &(a, b, laid) in &runs {
            let run = if closed {
                open[..open.len().saturating_sub(1)].to_vec()
            } else {
                cut(open, a, b)
            };
            if run.len() < 2 {
                continue;
            }
            let start = if closed { 0.0 } else { a };
            let how = Sweep {
                closed,
                tile: TILE,
                ..Sweep::default()
            };
            for (side, x) in rails.into_iter().enumerate() {
                if !laid[side] {
                    continue;
                }
                // Each rail along its own line, risen where it's canted.
                let line = rail_line(&run, start, closed, &cant, middle, x);
                sweep_rail(pieces, &rail_shape, &line, seat, rust, &how, true)?;
                // The rust the wheels and brakes shed onto the stones
                // under it, on the bed's top.
                let half = u(rust_stain::WIDE / 2.0);
                let over = DVec3::Y * u(top - CRIB_DROP + rust_stain::OVER_BED);
                let edges = [x - half, x, x + half]
                    .map(|at| rail_line(&run, start, closed, &cant, middle, at));
                let rows: Vec<[DVec3; 3]> = (0..run.len())
                    .map(|i| edges.each_ref().map(|edge| edge[i] + over))
                    .collect();
                let mut alongs = vec![start];
                for pair in run.windows(2) {
                    alongs.push(alongs[alongs.len() - 1] + flat(pair[0], pair[1]));
                }
                put(
                    pieces,
                    "RailRust",
                    rust_stain::strip(&rows, &alongs),
                    (Material::Granite, BALLAST),
                );
            }
        }
        // The ties, one every `pitch` from a tie's width in from each
        // stretch's ends, each square to the line.
        let mut concrete = Body::default();
        let mut wood = [Body::default(), Body::default(), Body::default()];
        let mut pads = Body::default();
        let mut clips = Body::default();
        let mut shoulders = Body::default();
        let mut plates = Body::default();
        let mut k = 0;
        for &(a, b) in &stretches {
            let from = a + u(tie_wide);
            let to = b - u(tie_wide);
            if to <= from {
                continue;
            }
            let count = ((to - from) / u(pitch)).floor() as usize + 1;
            let step = if count > 1 {
                (to - from) / (count - 1) as f64
            } else {
                0.0
            };
            for i in 0..count {
                k += 1;
                let mut along = from + step * i as f64;
                if path.ties == Ties::Wood {
                    // Hand-laid: a few centimetres off their spacing.
                    along += u(0.03) * (noise(track, k, 1) * 2.0 - 1.0);
                }
                // None where another track crosses: its long timbers, or
                // the through track's, carry the rails there.
                if crossed.ties.iter().any(|&(f, t)| (f..=t).contains(&along)) {
                    continue;
                }
                // Square to the line, tilted with its cant.
                let Some((base, way, right, up)) = tilted_frame(open, &cant, along, middle) else {
                    continue;
                };
                let timber = crossed.timber_at(along);
                if let Some(reach) = timber
                    && track == 0
                    && let Some((line, way, right, up)) = tilted_frame(open, &cant, along, 0.0)
                {
                    // Under a diamond, one long timber across the whole
                    // bed for every tie, laid by the first track.
                    let tone = (noise(track, k, 5) * 3.0) as usize % 3;
                    brick(
                        &mut wood[tone],
                        line + up * u(top - tie_deep / 2.0),
                        [way, up, right],
                        [u(TIMBER_WIDE / 2.0), u(tie_deep / 2.0), reach],
                    );
                }
                match path.ties {
                    _ if timber.is_some() => {}
                    Ties::Concrete => {
                        // Deep under each rail seat, thinner and a little
                        // narrower between them.
                        let seat_long = 0.95;
                        for side in [-1.0, 1.0] {
                            let c = base
                                + right * (side * u(tie_long / 2.0 - seat_long / 2.0))
                                + up * u(top - tie_deep / 2.0);
                            brick(
                                &mut concrete,
                                c,
                                [way, up, right],
                                [u(tie_wide / 2.0), u(tie_deep / 2.0), u(seat_long / 2.0)],
                            );
                        }
                        let waist = tie_long - 2.0 * seat_long;
                        let waist_deep = 0.17;
                        brick(
                            &mut concrete,
                            base + up * u(top - 0.03 - waist_deep / 2.0),
                            [way, up, right],
                            [
                                u(tie_wide / 2.0 - 0.02),
                                u(waist_deep / 2.0),
                                u(waist / 2.0 + 0.01),
                            ],
                        );
                    }
                    Ties::Wood => {
                        // Each a little askew and its own length.
                        let turn = (noise(track, k, 2) * 2.0 - 1.0) * 0.02;
                        let w = (way + right * turn).normalize();
                        let r = w.cross(up).normalize();
                        let long = tie_long + (noise(track, k, 3) * 2.0 - 1.0) * 0.04;
                        let shift = (noise(track, k, 4) * 2.0 - 1.0) * 0.03;
                        let tone = (noise(track, k, 5) * 3.0) as usize % 3;
                        brick(
                            &mut wood[tone],
                            base + right * u(shift) + up * u(top - tie_deep / 2.0),
                            [w, up, r],
                            [u(tie_wide / 2.0), u(tie_deep / 2.0), u(long / 2.0)],
                        );
                    }
                }
                // What holds each rail down on it.
                for x in [-1.0, 1.0] {
                    let rail = base + right * (x * u(GAUGE / 2.0 + HEAD / 2.0));
                    match path.ties {
                        Ties::Concrete => {
                            brick(
                                &mut pads,
                                rail + up * u(top + 0.005),
                                [way, up, right],
                                [u(0.09), u(0.005), u(0.08)],
                            );
                            // A cast shoulder each side of the foot, and
                            // the spring steel clip driven into it.
                            for side in [-1.0, 1.0] {
                                let low = top - 0.03;
                                let high = seat + 0.024;
                                brick(
                                    &mut shoulders,
                                    rail + right * (side * u(0.105)) + up * u((low + high) / 2.0),
                                    [way, up, right],
                                    [u(0.036), u((high - low) / 2.0), u(0.02)],
                                );
                                clip(&mut clips, rail, [way, up, right], side, seat)?;
                            }
                        }
                        Ties::Wood => {
                            brick(
                                &mut plates,
                                rail + up * u(top + 0.008),
                                [way, up, right],
                                [u(0.09), u(0.008), u(0.18)],
                            );
                            // A spike each side of the foot, its head over
                            // the foot's edge.
                            for side in [-1.0, 1.0] {
                                let off = if side > 0.0 { 0.035 } else { -0.035 };
                                brick(
                                    &mut plates,
                                    rail + way * u(off)
                                        + right * (side * u(0.088))
                                        + up * u(seat + 0.008),
                                    [way, up, right],
                                    [u(0.012), u(0.008), u(0.016)],
                                );
                            }
                        }
                    }
                }
            }
        }
        put(
            pieces,
            "Ties",
            concrete,
            (
                Material::Concrete,
                mix(CONCRETE_TIE, OLD_CONCRETE_TIE, rust),
            ),
        );
        let [plain, dark, old] = wood;
        put(pieces, "WoodTies", plain, (Material::Wood, WOOD_TIE));
        put(
            pieces,
            "WoodTiesDark",
            dark,
            (Material::Wood, WOOD_TIE_DARK),
        );
        put(pieces, "WoodTiesOld", old, (Material::Wood, WOOD_TIE_OLD));
        put(pieces, "RailPads", pads, (Material::Rubber, PAD));
        put(pieces, "RailClips", clips, (Material::Metal, CLIP));
        put(
            pieces,
            "RailShoulders",
            shoulders,
            (Material::Metal, SHOULDER_IRON),
        );
        put(
            pieces,
            "TiePlates",
            plates,
            (Material::Metal, mix(PLATE, RUSTY_SIDE, rust)),
        );
    }
    if !closed {
        crossovers::lay(path, open, &cant, crossed, pieces)?;
    }
    if path.buffer_stops && !closed {
        buffers::lay(path, open, length, &stretches, crossed.joined, &cant, pieces)?;
    }
    platforms::lay(path, open, length, &cant, pieces);
    Ok(())
}

/// Where the lines' own signs go at `path`'s station along `line`: see
/// [`platforms::sign_spots`]. None but on an open railway with platforms.
pub fn station_sign_spots(
    path: &PathSettings,
    line: &[DVec3],
    closed: bool,
) -> Vec<platforms::SignSpot> {
    if path.surface != crate::paths::Surface::Track || closed || line.len() < 2 {
        return Vec::new();
    }
    let length: f64 = line.windows(2).map(|p| flat(p[0], p[1])).sum();
    let cant = Cant::new(path, line);
    platforms::sign_spots(path, line, length, &cant)
}

/// The steps up from the street onto `path`'s platforms along `line`:
/// see [`platforms::ways_in`]. None but on an open railway with platforms.
pub fn station_ways_in(path: &PathSettings, line: &[DVec3], closed: bool) -> Vec<platforms::WayIn> {
    if path.surface != crate::paths::Surface::Track || closed || line.len() < 2 {
        return Vec::new();
    }
    let length: f64 = line.windows(2).map(|p| flat(p[0], p[1])).sum();
    let cant = Cant::new(path, line);
    platforms::ways_in(path, line, length, &cant)
}

/// The lights of `path`'s station along `line` (its points, `closed` for
/// a ring), as SpotLights named StationLight in the TerrainPath `id`: an
/// underground station's, hidden at the vault's foot and between the
/// tracks and turned up to wash it, warm, wide, soft-edged and casting no
/// shadows. Returns them.
pub(crate) fn add_station_lights(
    world: &mut axcenity_core::World,
    id: axcenity_core::InstanceId,
    path: &PathSettings,
    line: &[DVec3],
    closed: bool,
) -> Vec<axcenity_core::InstanceId> {
    use axcenity_core::{ClassName, Value, Vector3};
    if path.surface != crate::paths::Surface::Track || closed || line.len() < 2 {
        return Vec::new();
    }
    let length: f64 = line.windows(2).map(|p| flat(p[0], p[1])).sum();
    let cant = Cant::new(path, line);
    platforms::lights(path, line, length, &cant)
        .into_iter()
        .filter_map(|lamp| {
            let (at, toward) = (lamp.at, lamp.toward);
            crate::add_instance(
                world,
                id,
                ClassName::SpotLight,
                "StationLight",
                vec![
                    (
                        "Position",
                        Value::Vector3(Vector3::new(at.x as f32, at.y as f32, at.z as f32)),
                    ),
                    (
                        "Direction",
                        Value::Vector3(Vector3::new(
                            toward.x as f32,
                            toward.y as f32,
                            toward.z as f32,
                        )),
                    ),
                    ("Angle", Value::Number(lamp.angle)),
                    ("ConeSoftness", Value::Number(1.0)),
                    ("Range", Value::Number(lamp.range)),
                    ("Brightness", Value::Number(lamp.brightness)),
                    ("Lumens", Value::Number(lamp.brightness / 6.0 * 3_000.0)),
                    ("Color", Value::Color3(platforms::STATION_LIGHT)),
                    ("Shadows", Value::Bool(false)),
                ],
            )
        })
        .collect()
}
