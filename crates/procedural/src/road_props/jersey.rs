//! Concrete safety barriers built as precast New Jersey segments: the
//! profile to its real sizes (810 mm tall, 610 mm across the foot, 150 mm
//! across the top: a 75 mm upright toe, a 55° slope to 330 mm and an 84°
//! face above it), cast in straight 3.81 m segments, so on a curve each
//! turns a little at its joint as real ones do. A segment has two
//! forklift slots and a scupper through its foot, two lifting holes in
//! each face and an orange barrier-top reflector at its middle; the
//! segments are pinned together through steel loops at each joint. An
//! edge barrier's runs flare away from the road over their last two
//! segments, at about 10:1. The taller F-shape and constant-slope
//! barriers are laid the same way from their own [`Shape`]. Sizes in
//! millimetres; a unit is 0.35 m.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::steel::{self, MM, WEATHERED_MATERIAL};
use super::{BURY, add, piece, point_at, put, reflective, right_of};
use crate::roads::Piece;

/// A barrier's shape across and how it's cast (or moulded).
pub(super) struct Shape {
    /// Millimetres it reaches across, from its road-side toe.
    pub across: f64,
    /// Its outline across, (out from its road-side toe, up from the
    /// ground), one side then the other, its top edges chamfered. The
    /// foot reaches under the ground (see [`BURY`]).
    pub outline: [(f64, f64); 8],
    /// One segment's length, and the joint between two.
    pub segment: f64,
    pub joint: f64,
    /// Precast: lifting holes and pins at the joints. Else cast in
    /// place, in lengths between sawn joints.
    pub precast: bool,
    /// The slots through its foot: (middle, as a share of a segment's
    /// length; length; height).
    pub slots: &'static [(f64, f64, f64)],
}

/// The New Jersey shape: 810 mm tall, a 75 mm upright toe, a 55° slope
/// to 330 mm and an 84° face; precast in 3.81 m (12.5 ft) segments.
pub(super) const JERSEY: Shape = Shape {
    across: 610.0,
    outline: [
        (0.0, 76.0),
        (178.0, 330.0),
        (226.0, 795.0),
        (244.0, 813.0),
        (366.0, 813.0),
        (384.0, 795.0),
        (432.0, 330.0),
        (610.0, 76.0),
    ],
    segment: 3810.0,
    joint: 25.0,
    precast: true,
    slots: &SLOTS,
};

/// The F-shape at its tall size (1070 mm, 42 in, for trucks): the same
/// 75 mm toe and 55° slope, but breaking to the 84° face at 255 mm, so
/// less of a wheel climbs it; precast in 6.1 m (20 ft) segments.
pub(super) const F_SHAPE: Shape = Shape {
    across: 686.0,
    outline: [
        (0.0, 76.0),
        (125.0, 255.0),
        (209.0, 1052.0),
        (227.0, 1070.0),
        (459.0, 1070.0),
        (477.0, 1052.0),
        (561.0, 255.0),
        (686.0, 76.0),
    ],
    segment: 6100.0,
    joint: 25.0,
    precast: true,
    slots: &SLOTS,
};

/// The constant (single) slope: 1070 mm tall, each face one plane 10.8°
/// off upright from the ground to its top, about 200 mm across, so a resurfaced road
/// doesn't change it; slip-formed in place, a sawn joint every 6.1 m.
pub(super) const CONSTANT_SLOPE: Shape = Shape {
    across: 610.0,
    outline: [
        (0.0, 0.0),
        (100.0, 526.0),
        (200.0, 1052.0),
        (218.0, 1070.0),
        (392.0, 1070.0),
        (410.0, 1052.0),
        (510.0, 526.0),
        (610.0, 0.0),
    ],
    segment: 6100.0,
    joint: 12.0,
    precast: false,
    slots: &[],
};
/// The slots through a segment's foot: (middle, as a share of its
/// length; length; height): two for a forklift's tines and a scupper
/// between them that lets water through.
const SLOTS: [(f64, f64, f64); 3] = [
    (0.22, 380.0, 100.0),
    (0.5, 250.0, 150.0),
    (0.78, 380.0, 100.0),
];
/// Lifting holes: where along (shares of the length), how high, how wide.
const HOLES: [f64; 2] = [0.32, 0.68];
const HOLE_UP: f64 = 600.0;
const HOLE: f64 = 45.0;
/// The steel pin dropped through the loops at a joint, and its head.
const PIN: f64 = 25.0;
const PIN_HEAD: f64 = 48.0;
const PIN_FROM: f64 = 140.0;
/// A barrier-top reflector: its clip's foot on the top, the plate it
/// holds up, and the round reflector on it facing the road.
const CLIP: [f64; 3] = [110.0, 14.0, 120.0];
const PLATE: [f64; 3] = [90.0, 130.0, 10.0];
const LENS: f64 = 38.0;
/// How far a run's ends flare away from the road, over how many
/// segments from each end.
const FLARE_SEGMENTS: f64 = 2.0;
const FLARE_RATE: f64 = 10.0;

const HOLE_DARK: Color3 = Color3::new(0.12, 0.12, 0.12);
const JOINT_DARK: Color3 = Color3::new(0.07, 0.07, 0.07);
/// How far a joint's dark band stands off the faces, and how far it
/// reaches onto the segments each side (mm).
const JOINT_BAND_OUT: f64 = 1.5;
const JOINT_BAND_OVER: f64 = 8.0;
const CLIP_ORANGE: Color3 = Color3::new(0.95, 0.42, 0.06);
pub(super) const LENS_WHITE: Color3 = Color3::new(0.92, 0.92, 0.9);
pub(super) const LENS_YELLOW: Color3 = Color3::new(0.98, 0.76, 0.1);

/// The precast concrete's look, shared with other precast kits.
pub const PRECAST_CONCRETE_MATERIAL: &str =
    "assets/materials/roadside/Precast concrete.material.json";

impl Shape {
    /// Units the barrier takes across.
    pub(super) fn depth(&self) -> f64 {
        self.across * MM
    }

    /// Millimetres from the ground to its top.
    pub(super) fn top(&self) -> f64 {
        self.outline[3].1
    }
}

/// Where one run of barrier stands and what it's called.
pub(super) struct Run<'a> {
    pub shape: &'static Shape,
    pub open: &'a [DVec3],
    /// From and to along the line (units), and whether it's a whole ring.
    pub from: f64,
    pub to: f64,
    pub closed: bool,
    /// Units out (along `sign`'s right) to its road-side toe, and its
    /// ground there, over the line, at an offset of so many units.
    pub face: f64,
    pub foot: &'a dyn Fn(f64) -> f64,
    pub sign: f64,
    /// Whether its ends (at `from`, at `to`) flare away from the road (an
    /// edge barrier's do, but where a crash cushion stands).
    pub flare_from: bool,
    pub flare_to: bool,
    /// The reflectors' colour, and whether they face both ways (a median
    /// barrier's, seen by both carriageways).
    pub lens: Color3,
    pub both_ways: bool,
    /// The concrete's piece.
    pub name: &'static str,
}

/// Lays `run`'s segments into `out`: its concrete (named `run.name`),
/// ConcreteBarrierHoles, ConcreteBarrierPins, BarrierReflectorClips and
/// BarrierReflectors.
pub(super) fn lay(run: &Run, out: &mut Vec<Piece>) {
    let shape = run.shape;
    let segment = shape.segment * MM;
    let joint = shape.joint * MM;
    let length = run.to - run.from;
    if length < 1.0 {
        return;
    }
    // Whole segments, evened out so the run ends on a joint (a short
    // run keeps one shorter segment).
    let count = (length / segment).round().max(1.0);
    let each = length / count;
    let flare_reach = FLARE_SEGMENTS * each;
    let flare = |along: f64| {
        let (from_end, flares) = if along - run.from < run.to - along {
            (along - run.from, run.flare_from)
        } else {
            (run.to - along, run.flare_to)
        };
        if !flares || run.closed {
            return 0.0;
        }
        let t = (1.0 - from_end / flare_reach).max(0.0);
        flare_reach / FLARE_RATE * t * t
    };
    let mut concrete = Body::default();
    let mut holes = Body::default();
    let mut pins = Body::default();
    let mut joints = Body::default();
    let mut clips = Body::default();
    let mut lenses = Body::default();
    for k in 0..count as usize {
        let a = run.from + each * k as f64;
        let b = a + each - joint;
        // The segment is straight from its one end to its other.
        let end = |along: f64| {
            let (p, way) = point_at(run.open, along);
            let right = right_of(way) * run.sign;
            let x = run.face + flare(along);
            p + right * x + DVec3::Y * (run.foot)(x)
        };
        let (start, finish) = (end(a), end(b));
        let along = finish - start;
        let flat = DVec3::new(along.x, 0.0, along.z);
        if flat.length() < 0.2 {
            continue;
        }
        let way = flat.normalize();
        let right = DVec3::new(-way.z, 0.0, way.x) * run.sign;
        let frame = Frame {
            shape,
            start,
            along,
            right,
            u_from: a,
        };
        add(&mut concrete, segment_body(&frame));
        let size = along.length();
        for share in if shape.precast { &HOLES[..] } else { &[] } {
            for (x, normal) in faces_at(shape, HOLE_UP) {
                let at = frame.at(*share, x, HOLE_UP) + frame.out(normal) * (2.0 * MM);
                add(&mut holes, disc(at, frame.out(normal), HOLE / 2.0 * MM, 8));
            }
        }
        // The joint at its far end, unless it's the run's end: a dark band
        // of sealant (or the shadow down a gap) round it, so it reads as a
        // line.
        let last = k + 1 == count as usize;
        if !last || run.closed {
            add(&mut joints, joint_band(&frame, joint));
        }
        // The pin at this segment's far joint, unless it's the run's end.
        if shape.precast && (!last || run.closed) {
            let middle = frame.at(1.0, shape.across / 2.0, 0.0) + frame.forward() * (joint / 2.0);
            let bottom = middle + DVec3::Y * (PIN_FROM * MM);
            let top = middle + DVec3::Y * ((shape.top() + 30.0) * MM);
            add(
                &mut pins,
                steel::bar(
                    bottom,
                    top,
                    right,
                    [PIN / 2.0 * MM; 2],
                    [PIN / 2.0 * MM; 2],
                    3.0 * MM,
                    0.0,
                ),
            );
            add(
                &mut pins,
                steel::bar(
                    top - DVec3::Y * (14.0 * MM),
                    top + DVec3::Y * (2.0 * MM),
                    right,
                    [PIN_HEAD / 2.0 * MM; 2],
                    [PIN_HEAD / 2.0 * MM; 2],
                    4.0 * MM,
                    0.0,
                ),
            );
        }
        // A reflector on top at the middle, facing the road.
        if size > 1.5 {
            let (clip, lens) = reflector(&frame, run.both_ways);
            add(&mut clips, clip);
            add(&mut lenses, lens);
        }
    }
    let mut concrete = piece(
        run.name,
        concrete,
        Material::Concrete,
        super::BARRIER_CONCRETE,
        true,
    );
    concrete.variant = PRECAST_CONCRETE_MATERIAL.to_owned();
    put(out, concrete);
    put(
        out,
        piece(
            "ConcreteBarrierHoles",
            holes,
            Material::Concrete,
            HOLE_DARK,
            false,
        ),
    );
    put(
        out,
        piece(
            "ConcreteBarrierJoints",
            joints,
            Material::Concrete,
            JOINT_DARK,
            false,
        ),
    );
    let mut pins = piece(
        "ConcreteBarrierPins",
        pins,
        Material::Metal,
        Color3::new(0.6, 0.6, 0.6),
        false,
    );
    pins.variant = WEATHERED_MATERIAL.to_owned();
    put(out, pins);
    put(
        out,
        piece(
            "BarrierReflectorClips",
            clips,
            Material::Plastic,
            CLIP_ORANGE,
            false,
        ),
    );
    put(
        out,
        reflective(piece(
            "BarrierReflectors",
            lenses,
            Material::Plastic,
            run.lens,
            false,
        )),
    );
}

/// A straight segment's frame: its road-side toe's foot at `start`, the
/// segment running `along` to its other end, `right` away from the road.
pub(super) struct Frame {
    pub shape: &'static Shape,
    pub start: DVec3,
    pub along: DVec3,
    pub right: DVec3,
    /// Units along the road where it starts (for its texture).
    pub u_from: f64,
}

impl Frame {
    /// The point `share` of the way along, `x` mm out from the toe and
    /// `y` mm up from the ground (which climbs with the segment).
    pub(super) fn at(&self, share: f64, x: f64, y: f64) -> DVec3 {
        self.start + self.along * share + self.right * (x * MM) + DVec3::Y * (y * MM)
    }

    pub(super) fn forward(&self) -> DVec3 {
        DVec3::new(self.along.x, 0.0, self.along.z).normalize_or_zero()
    }

    /// A direction across, (out, up) in the outline's terms, in the world.
    fn out(&self, normal: DVec2) -> DVec3 {
        (self.right * normal.x + DVec3::Y * normal.y).normalize_or_zero()
    }
}

/// The outline across at a slot `height` mm high (0 for none): the same,
/// its foot raised to the slot's top. Bottom corners first and last.
fn outline(shape: &Shape, height: f64) -> Vec<DVec2> {
    let bury = -BURY / MM;
    if height <= 0.0 {
        let mut points = vec![DVec2::new(0.0, bury)];
        points.extend(shape.outline.iter().map(|&(x, y)| DVec2::new(x, y)));
        points.push(DVec2::new(shape.across, bury));
        return points;
    }
    let (left, right) = (face_x(shape, height, false), face_x(shape, height, true));
    let mut points = vec![DVec2::new(left, height)];
    for &(x, y) in &shape.outline {
        points.push(if y < height {
            DVec2::new(if x < shape.across / 2.0 { left } else { right }, height)
        } else {
            DVec2::new(x, y)
        });
    }
    points.push(DVec2::new(right, height));
    points
}

/// Where the outline's road side (or far side) is `y` mm up.
fn face_x(shape: &Shape, y: f64, far: bool) -> f64 {
    let half = &shape.outline[..4];
    let x = half
        .windows(2)
        .find(|pair| y >= pair[0].1 && y <= pair[1].1)
        .map(|pair| {
            let t = (y - pair[0].1) / (pair[1].1 - pair[0].1);
            pair[0].0 + (pair[1].0 - pair[0].0) * t
        })
        .unwrap_or(0.0);
    if far { shape.across - x } else { x }
}

/// Each face's point `y` mm up, and its normal there (out, up): the road
/// side, then the far side.
fn faces_at(shape: &Shape, y: f64) -> [(f64, DVec2); 2] {
    let pair = shape.outline[..4]
        .windows(2)
        .find(|pair| y >= pair[0].1 && y <= pair[1].1)
        .map(|pair| (pair[0], pair[1]))
        .unwrap_or((shape.outline[1], shape.outline[2]));
    let rise = DVec2::new(pair.1.0 - pair.0.0, pair.1.1 - pair.0.1);
    let near = DVec2::new(-rise.y, rise.x).normalize();
    let x = face_x(shape, y, false);
    [(x, near), (shape.across - x, DVec2::new(-near.x, near.y))]
}

/// One segment's concrete: its outline carried along it, raised where
/// the slots go through its foot, closed at both ends, and a convex piece
/// to collide each stretch between.
pub(super) fn segment_body(frame: &Frame) -> Body {
    let shape = frame.shape;
    let size = frame.along.length() / MM;
    // Where the outline changes along it: (share, slot height before,
    // slot height after).
    let mut breaks: Vec<(f64, f64, f64)> = Vec::new();
    for &(middle, long, high) in shape.slots {
        let half = long / 2.0 / size;
        if middle - half > 0.02 && middle + half < 0.98 {
            breaks.push((middle - half, 0.0, high));
            breaks.push((middle + half, high, 0.0));
        }
    }
    // Rings along it: (share, outline).
    let mut rings: Vec<(f64, Vec<DVec2>)> = vec![(0.0, outline(shape, 0.0))];
    for &(share, before, after) in &breaks {
        rings.push((share, outline(shape, before)));
        rings.push((share, outline(shape, after)));
    }
    rings.push((1.0, outline(shape, 0.0)));
    let place = |share: f64, q: DVec2| frame.at(share, q.x, q.y);
    let uv = |share: f64, q: DVec2| [frame.u_from + share * frame.along.length(), q.y * MM];
    let mut body = Body::default();
    let middle = DVec2::new(shape.across / 2.0, shape.top() / 2.0);
    let forward = frame.forward();
    for pair in rings.windows(2) {
        let ((s0, r0), (s1, r1)) = (&pair[0], &pair[1]);
        let wall = (s1 - s0).abs() < 1e-9;
        for j in 0..r0.len() {
            let n = (j + 1) % r0.len();
            let quad = [
                place(*s0, r0[j]),
                place(*s0, r0[n]),
                place(*s1, r1[n]),
                place(*s1, r1[j]),
            ];
            let uvs = [
                uv(*s0, r0[j]),
                uv(*s0, r0[n]),
                uv(*s1, r1[n]),
                uv(*s1, r1[j]),
            ];
            let normal = if wall {
                // Into the slot that opens after it, or out of the one
                // that closes.
                let opening = r1[0].y > r0[0].y;
                if opening { forward } else { -forward }
            } else {
                let edge = r0[n] - r0[j];
                let across = DVec2::new(-edge.y, edge.x).normalize_or_zero();
                let across = if across.dot((r0[j] + r0[n]) / 2.0 - middle) < 0.0 {
                    -across
                } else {
                    across
                };
                frame.out(across)
            };
            polygon(&mut body, &quad, &uvs, normal);
        }
        if !wall {
            let hull = r0
                .iter()
                .map(|&q| place(*s0, q))
                .chain(r1.iter().map(|&q| place(*s1, q)));
            body.pieces
                .push(hull.map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect());
        }
    }
    for (share, normal) in [(0.0, -forward), (1.0, forward)] {
        let ring = outline(shape, 0.0);
        let points: Vec<DVec3> = ring.iter().map(|&q| place(share, q)).collect();
        let uvs: Vec<[f64; 2]> = ring.iter().map(|q| [q.x * MM, q.y * MM]).collect();
        steel::face(&mut body, &points, normal, &uvs);
    }
    body
}

/// A dark band round the outline over the joint after `frame`'s
/// segment, `joint` units wide, standing just off the faces and reaching
/// a little onto both segments.
pub(super) fn joint_band(frame: &Frame, joint: f64) -> Body {
    let shape = frame.shape;
    let ring = outline(shape, 0.0);
    let middle = DVec2::new(shape.across / 2.0, shape.top() / 2.0);
    // Each edge's outward normal (out, up), then each corner's.
    let edge_normal = |j: usize| {
        let edge = ring[(j + 1) % ring.len()] - ring[j];
        let across = DVec2::new(-edge.y, edge.x).normalize_or_zero();
        let centre = (ring[j] + ring[(j + 1) % ring.len()]) / 2.0;
        if across.dot(centre - middle) < 0.0 {
            -across
        } else {
            across
        }
    };
    let corner = |j: usize| {
        let before = edge_normal((j + ring.len() - 1) % ring.len());
        (before + edge_normal(j)).normalize_or_zero()
    };
    let forward = frame.forward();
    let at = |j: usize, ahead: f64| {
        let q = ring[j] + corner(j) * JOINT_BAND_OUT;
        frame.at(1.0, q.x, q.y) + forward * ahead
    };
    let reach = JOINT_BAND_OVER * MM;
    let mut body = Body::default();
    for j in 0..ring.len() {
        let n = (j + 1) % ring.len();
        let quad = [
            at(j, -reach),
            at(n, -reach),
            at(n, joint + reach),
            at(j, joint + reach),
        ];
        let uv = [[0.0, 0.0]; 4];
        polygon(&mut body, &quad, &uv, frame.out(edge_normal(j)));
    }
    body
}

/// A flat polygon, its repeated corners dropped (a slot's end wall has
/// some), left out if fewer than three are left.
fn polygon(body: &mut Body, points: &[DVec3], uvs: &[[f64; 2]], normal: DVec3) {
    let mut kept: Vec<(DVec3, [f64; 2])> = Vec::new();
    for (p, t) in points.iter().zip(uvs) {
        if kept.iter().all(|(q, _)| q.distance(*p) > 1e-6) {
            kept.push((*p, *t));
        }
    }
    if kept.len() < 3 {
        return;
    }
    let (points, uvs): (Vec<DVec3>, Vec<[f64; 2]>) = kept.into_iter().unzip();
    steel::face(body, &points, normal, &uvs);
}

/// A flat round disc of `sides` corners at `at`, facing `out`.
fn disc(at: DVec3, out: DVec3, radius: f64, sides: usize) -> Body {
    let side = if out.y.abs() < 0.9 {
        DVec3::Y
    } else {
        DVec3::X
    };
    let u = out.cross(side).normalize();
    let v = out.cross(u);
    let points: Vec<DVec3> = (0..sides)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / sides as f64;
            at + (u * a.cos() + v * a.sin()) * radius
        })
        .collect();
    let mut body = Body::default();
    steel::face(&mut body, &points, out, &vec![[0.0, 0.0]; sides]);
    body
}

/// A barrier-top reflector at a segment's middle: an orange clip over its
/// top holding a plate up square to the road, and on it a round lens
/// facing the traffic coming on in the lane beside it (traffic keeps right,
/// so on the line's right that's back along the line), and the other way
/// too for `both_ways`: a lens shines back at the headlights it faces,
/// and one facing across the road was edge-on to them. Gives the clip and
/// the lens.
fn reflector(frame: &Frame, both_ways: bool) -> (Body, Body) {
    let top = frame.shape.top();
    let middle = frame.shape.across / 2.0;
    let forward = frame.forward();
    let right = frame.right;
    let base = frame.at(0.5, middle, top);
    let mut clip = steel::bar(
        base,
        base + DVec3::Y * (CLIP[1] * MM),
        forward,
        [CLIP[0] / 2.0 * MM, CLIP[2] / 2.0 * MM],
        [CLIP[0] / 2.0 * MM, CLIP[2] / 2.0 * MM],
        2.0 * MM,
        0.0,
    );
    let plate_foot = base + DVec3::Y * (CLIP[1] * MM);
    add(
        &mut clip,
        steel::bar(
            plate_foot,
            plate_foot + DVec3::Y * (PLATE[1] * MM),
            right,
            [PLATE[0] / 2.0 * MM, PLATE[2] / 2.0 * MM],
            [PLATE[0] / 2.0 * MM, PLATE[2] / 2.0 * MM],
            2.0 * MM,
            0.0,
        ),
    );
    let mut lens = Body::default();
    let centre = plate_foot + DVec3::Y * (PLATE[1] * 0.55 * MM);
    // Which side of the line it stands on: the traffic beside it comes on
    // back along `forward` on the right, along it on the left.
    let side = right.dot(DVec3::new(-forward.z, 0.0, forward.x)).signum();
    let ways: &[f64] = if both_ways { &[-1.0, 1.0] } else { &[-1.0] };
    for &way in ways {
        let out = forward * (way * side);
        add(
            &mut lens,
            disc(
                centre + out * ((PLATE[2] / 2.0 + 1.5) * MM),
                out,
                LENS * MM,
                12,
            ),
        );
    }
    (clip, lens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_new_jersey_outline_is_to_its_real_sizes() {
        assert!((JERSEY.depth() * 0.35 - 0.61).abs() < 1e-9);
        let angle = |shape: &Shape, k: usize| {
            let (a, b) = (shape.outline[k], shape.outline[k + 1]);
            (b.1 - a.1).atan2(b.0 - a.0).to_degrees()
        };
        // The slope's break at 330 mm, 178 mm in: 55° up from the toe.
        assert!((angle(&JERSEY, 0) - 55.0).abs() < 0.5);
        assert!((angle(&JERSEY, 1) - 84.0).abs() < 0.5);
        // The F-shape's break is lower, at 255 mm, and it stands 1070 mm.
        assert_eq!(F_SHAPE.outline[1].1, 255.0);
        assert!((angle(&F_SHAPE, 0) - 55.0).abs() < 0.5);
        assert!((angle(&F_SHAPE, 1) - 84.0).abs() < 0.5);
        assert_eq!(F_SHAPE.top(), 1070.0);
        // The constant slope is one plane 10.8° off upright, up to its top
        // 200 mm across.
        for k in 0..2 {
            assert!((90.0 - angle(&CONSTANT_SLOPE, k) - 10.8).abs() < 0.2);
        }
        let top = CONSTANT_SLOPE.outline[4].0 - CONSTANT_SLOPE.outline[3].0;
        assert!((top + 36.0 - 210.0).abs() < 1.0);
        for shape in [&JERSEY, &F_SHAPE, &CONSTANT_SLOPE] {
            // Symmetric about its middle.
            for k in 0..4 {
                let (a, b) = (shape.outline[k], shape.outline[7 - k]);
                assert!((a.0 + b.0 - shape.across).abs() < 1e-9 && a.1 == b.1);
            }
        }
        // A slot raises the foot to its top on both faces, symmetrically.
        let slot = outline(&JERSEY, 100.0);
        assert_eq!(slot.len(), outline(&JERSEY, 0.0).len());
        assert!((slot[0].x - (JERSEY.across - slot[slot.len() - 1].x)).abs() < 1e-9);
        assert!(slot.iter().all(|q| q.y >= 100.0 - 1e-9));
    }
}
