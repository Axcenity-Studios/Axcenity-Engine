//! Tunnel mouths: a clean opening cut into a hillside, for any tunnel (a
//! road's, a railway's, a mine's, a culvert's), with the slope above it
//! trimmed back to an upright portal face.
//!
//! A [`Mouth`] is where the opening's floor meets the face (its bottom
//! middle, world), the way it faces (out of the hill, along the ground,
//! seen from above), its width and height, and how far out from the face
//! the cutting in front of it runs (`trim_back`). [`cut`] (or [`plan`] then
//! [`write`]):
//!
//! - in front of the face, lowers the ground over a cutting as wide as
//!   the opening plus `clear` on each side and `trim_back` long down to
//!   the floor, its sides and far end sloping back up to the land at 1 in
//!   [`SIDE_RUN`] (2, as a road's Apply cuts its sides);
//! - behind the face it brings the hill down to `headwall` over the
//!   opening's top, over the opening and as far each side as the
//!   cutting's sides reach that high, [`HEAD_BACK`] into the hill, rising
//!   back up to it at 1 in [`BACK_RUN`] beyond (and at 1 in [`SIDE_RUN`]
//!   to the sides, as the cutting's sides do), so the ground meets the top of
//!   the headwall standing on the face rather than rising over it (with
//!   `headwall` 0 it leaves the hill alone, the ground standing up from
//!   the cutting's floor at the face); either way the ground stands up
//!   from the cutting at the face, and a portal or headwall model covers
//!   it;
//! - with `rounding`, the cutting's edges (and the hill's behind the
//!   face) are rounded off by that many units of height, not left as
//!   sharp creases;
//! - holes the cells where the face crosses the opening (its width plus
//!   `clear`, up to its height plus `clear`), so the opening can be seen
//!   into and walked or driven through.
//!
//! It only ever lowers the ground or holes it, never raises it (a road's
//! Apply may already have raised its fill there), so with no `rounding` a
//! second cut changes nothing. Rounded edges can't be quite so: rounding
//! a crease again lowers it a little more (a few hundredths of a unit),
//! so something that cuts the same mouth over and over (a road's Apply)
//! keeps them sharp. Tests: `mouth_tests.rs`.

use axcenity_core::{ClassName, InstanceId, SampleRect, TerrainData, Value, World};
use glam::{DVec2, DVec3, Vec2};

use crate::Placement;
use crate::grade::{self, Earthwork, GradePlan, Sides};

/// Units across for each unit up the cutting's sides slope back to the
/// land: a road's Apply's (`elevation::SKIRT_RUN`).
pub const SIDE_RUN: f32 = 2.0;
/// How far past the opening on each side it's holed and cut, by default:
/// a road portal's `OPENING_CLEAR`.
pub const OPENING_CLEAR: f64 = 0.5;
/// How much ground a mouth wants over its opening at the face, in units,
/// for the hill to hold a tunnel at all.
pub const LEAST_COVER: f32 = 2.0;
/// How far into the hill behind the face the ground is brought down to
/// the headwall's top before it slopes back up, in units.
pub const HEAD_BACK: f32 = 4.0;
/// Units into the hill for each unit up the ground rises back from there
/// to the hill: steeper than the cutting's sides, as a hill a tunnel goes
/// into is steep, so it meets the hill again soon.
pub const BACK_RUN: f32 = 0.5;

/// A tunnel mouth to cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mouth {
    /// The bottom middle of the opening, on the face (world).
    pub at: DVec3,
    /// The way it faces, out of the hill (world X, Z; any length but 0).
    pub facing: DVec2,
    /// The opening's width and height, in units.
    pub width: f64,
    pub height: f64,
    /// How far out from the face the cutting in front of it runs, in units.
    pub trim_back: f64,
    /// How far over the opening's top (its height plus `clear`) the ground
    /// behind the face is brought down to, for a headwall's top to meet,
    /// in units; 0 leaves the hill behind the face alone.
    pub headwall: f64,
    /// Units of height the cutting's edges are rounded off by (0 sharp;
    /// [`grade::ROUNDING`] a person's tool's).
    pub rounding: f32,
}

/// What cutting a mouth does, or would do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MouthCut {
    /// The ground lowered in front of the face.
    pub ground: GradePlan,
    /// The cells holed (cell x, cell z), where the face crosses the opening.
    pub holed: Vec<(usize, usize)>,
    /// The portal face: a point on it and the way it faces (out of the
    /// hill, level), world.
    pub face_plane: (DVec3, DVec3),
    /// The samples it changes (ground and holes together), for undo.
    pub opening_rect: SampleRect,
    /// The least ground over the opening at the face, units (negative if
    /// the hill there is lower than the opening's top).
    pub cover: f32,
}

impl MouthCut {
    /// Whether it changes anything.
    pub fn any(&self) -> bool {
        self.ground.any() || !self.holed.is_empty()
    }
}

/// The mouth's frame seen from above: its floor's middle on the face, the
/// way out of the hill and the way to its left.
struct Frame {
    at: Vec2,
    out: Vec2,
    left: Vec2,
    floor: f32,
    half: f32,
    top: f32,
    long: f32,
    /// The ground's height behind the face, if it's brought down there.
    head: Option<f32>,
}

impl Frame {
    fn of(face: &Mouth, clear: f64) -> Option<Frame> {
        let out = face.facing.as_vec2().normalize_or_zero();
        let usable = face.at.is_finite()
            && out != Vec2::ZERO
            && face.width > 0.0
            && face.height > 0.0
            && face.trim_back.is_finite();
        usable.then(|| Frame {
            at: Vec2::new(face.at.x as f32, face.at.z as f32),
            out,
            left: out.perp(),
            floor: face.at.y as f32,
            half: (face.width / 2.0 + clear.max(0.0)) as f32,
            top: (face.at.y + face.height + clear.max(0.0)) as f32,
            long: face.trim_back.max(0.0) as f32,
            head: (face.headwall > 0.0 && face.headwall.is_finite())
                .then(|| (face.at.y + face.height + clear.max(0.0) + face.headwall) as f32),
        })
    }

    /// How far `at` is out from the face (negative inside the hill) and to
    /// the left of the opening's middle.
    fn local(&self, at: Vec2) -> (f32, f32) {
        let from = at - self.at;
        (from.dot(self.out), from.dot(self.left))
    }
}

/// What cutting `face` into `data` (placed by `placement`) would do,
/// `clear` units past the opening on each side, without changing anything.
/// Empty for a mouth with no width, height or facing.
pub fn plan(data: &TerrainData, placement: &Placement, face: &Mouth, clear: f64) -> MouthCut {
    let mut out = MouthCut::default();
    let Some(frame) = Frame::of(face, clear) else {
        return out;
    };
    out.face_plane = (
        face.at,
        DVec3::new(f64::from(frame.out.x), 0.0, f64::from(frame.out.y)),
    );
    let sides = Sides {
        side_slope: SIDE_RUN,
        earthwork: Earthwork::CutOnly,
        rounding: face.rounding.max(0.0),
    };
    // Behind the face, brought down to the headwall's top as far each
    // side as the cutting's sides reach that high, so beside the headwall
    // the ground behind the face is the cutting's own side slope.
    let head = frame
        .head
        .map(|head| (head, frame.half + SIDE_RUN * (head - frame.floor)));
    // The cutting: level at the floor across the opening and out to
    // `trim_back`, its sides rising at 1 in 2.
    let mut corners = vec![
        frame.at + frame.left * frame.half,
        frame.at - frame.left * frame.half,
        frame.at + frame.left * frame.half + frame.out * frame.long,
        frame.at - frame.left * frame.half + frame.out * frame.long,
    ];
    if let Some((_, half)) = head {
        corners.extend([
            frame.at + frame.left * half - frame.out * HEAD_BACK,
            frame.at - frame.left * half - frame.out * HEAD_BACK,
        ]);
    }
    let (min, max) = corners.iter().fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(min, max), &c| (min.min(c), max.max(c)),
    );
    let reach = sides.reach(placement);
    out.ground = grade::plan_with(data, placement, reach, (min, max), |at| {
        let (ahead, aside) = frame.local(at);
        if ahead < 0.0 {
            let (level, half) = head?;
            let away = Vec2::new(
                (aside.abs() - half).max(0.0),
                (-ahead - HEAD_BACK).max(0.0) * SIDE_RUN / BACK_RUN,
            )
            .length();
            return Some((away, level, sides));
        }
        let away = Vec2::new(
            (aside.abs() - frame.half).max(0.0),
            (ahead - frame.long).max(0.0),
        )
        .length();
        Some((away, frame.floor, sides))
    });
    // The cells the face crosses across the opening, below its top.
    let (size_x, size_z) = data.size();
    let low = placement
        .to_grid(data, min.x - 2.0, min.y - 2.0)
        .floor()
        .max(Vec2::ZERO);
    let high = placement.to_grid(data, max.x + 2.0, max.y + 2.0).ceil();
    let cells = |v: f32, cap: usize| (v.max(0.0) as usize).min(cap.saturating_sub(1));
    let (x0, z0) = (cells(low.x, size_x), cells(low.y, size_z));
    let (x1, z1) = (cells(high.x, size_x), cells(high.y, size_z));
    let mut cover = f32::INFINITY;
    for z in z0..z1 {
        for x in x0..x1 {
            let corners = [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)].map(|(sx, sz)| {
                frame.local(placement.to_world_xz(data, Vec2::new(sx as f32, sz as f32)))
            });
            let inside = corners.iter().any(|&(ahead, _)| ahead < 0.0);
            let outside = corners.iter().any(|&(ahead, _)| ahead >= 0.0);
            let middle =
                frame.local(placement.to_world_xz(data, Vec2::new(x as f32 + 0.5, z as f32 + 0.5)));
            if !(inside && outside) || middle.1.abs() > frame.half {
                continue;
            }
            let highest = [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)]
                .map(|(sx, sz)| placement.world_y(data.heights()[sz * size_x + sx]))
                .into_iter()
                .fold(f32::NEG_INFINITY, f32::max);
            cover = cover.min(highest - frame.top);
            if highest > frame.floor {
                out.holed.push((x, z));
            }
        }
    }
    out.cover = if cover.is_finite() {
        cover
    } else {
        f32::NEG_INFINITY
    };
    // Already holed cells change nothing.
    out.holed.retain(|&(x, z)| !data.is_hole(x, z));
    let mut rect = out.ground.rect;
    for &(x, z) in &out.holed {
        rect = rect.union(SampleRect::new(x, z, x + 2, z + 2));
    }
    out.opening_rect = rect;
    out
}

/// Writes `planned`'s ground and holes into `data`.
pub fn write(data: &mut TerrainData, planned: &MouthCut) {
    grade::write(data, &planned.ground);
    if planned.holed.is_empty() {
        return;
    }
    let (size_x, _) = data.size();
    let holes = data.holes_mut_in(planned.opening_rect);
    for &(x, z) in &planned.holed {
        holes[z * size_x + x] = true;
    }
}

/// Cuts `face` into `data`, `clear` units past the opening on each side,
/// and returns what it did. Only lowers or holes; a second call with the
/// same mouth changes nothing.
pub fn cut(data: &mut TerrainData, placement: &Placement, face: Mouth, clear: f64) -> MouthCut {
    let planned = plan(data, placement, &face, clear);
    write(data, &planned);
    planned
}

/// The name of the Model the editor's Tunnel Mouth tool lines a mouth's
/// bore with, and of the floor slab in it ([`mouths_on`] reads it).
pub const MOUTH_MODEL: &str = "Tunnel Mouth";
pub const MOUTH_FLOOR: &str = "TunnelFloor";
/// The dark far end of its bore, which stands its whole height.
pub const MOUTH_END: &str = "TunnelEnd";

/// The "Tunnel Mouth" Models in `world`'s Workspace whose bore `line`
/// (world points, in order) runs through: within `half_width` of the
/// bore's sides and no more than its height over its floor. A road or
/// railway tunnel laid through one replaces it with its own lining and
/// portal, so there are never two at a mouth.
pub fn mouths_on(world: &World, line: &[DVec3], half_width: f64) -> Vec<InstanceId> {
    let mut found = Vec::new();
    for model in world.descendants_iter(world.workspace()) {
        let Some(instance) = world.get(model) else {
            continue;
        };
        if instance.class() != ClassName::Model || instance.name() != MOUTH_MODEL {
            continue;
        }
        let piece = |wanted: &str| {
            instance
                .children()
                .iter()
                .filter_map(|&id| world.get(id))
                .find(|part| part.name() == wanted)
        };
        let vector = |part: Option<&axcenity_core::Instance>, name| {
            part?
                .property(name)
                .and_then(Value::as_vector3)
                .map(|v| DVec3::new(f64::from(v.x), f64::from(v.y), f64::from(v.z)))
        };
        let (floor, end) = (piece(MOUTH_FLOOR), piece(MOUTH_END));
        let (Some(middle), Some(size)) = (vector(floor, "Position"), vector(floor, "Size")) else {
            continue;
        };
        let turn = vector(floor, "Orientation")
            .map_or(0.0, |o| o.y)
            .to_radians();
        let along = DVec2::new(turn.sin(), turn.cos());
        let across = along.perp();
        // From under the floor to the roof: the far end's height.
        let (low, high) = match (vector(end, "Position"), vector(end, "Size")) {
            (Some(at), Some(tall)) => (at.y - tall.y / 2.0, at.y + tall.y / 2.0),
            _ => (middle.y - size.y, middle.y + 10.0),
        };
        let inside = |p: DVec3| {
            let from = DVec2::new(p.x - middle.x, p.z - middle.z);
            from.dot(along).abs() <= size.z / 2.0
                && from.dot(across).abs() <= size.x / 2.0 + half_width
                && p.y >= low - 1.0
                && p.y <= high
        };
        let through = line.windows(2).any(|pair| {
            let steps = (pair[0].distance(pair[1]) / 0.5).ceil().max(1.0) as usize;
            (0..=steps).any(|i| inside(pair[0].lerp(pair[1], i as f64 / steps as f64)))
        }) || (line.len() == 1 && inside(line[0]));
        if through {
            found.push(model);
        }
    }
    found
}

#[cfg(test)]
#[path = "mouth_tests.rs"]
mod tests;
