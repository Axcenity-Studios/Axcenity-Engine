//! A room's finish (world building stage 5): baseboards along its walls'
//! feet and crown mouldings along their tops, in the plan's TrimColor,
//! each run along the room's outline brought in to the walls' faces and
//! cut round the doors and windows in those faces; and where its paint
//! goes on the walls' faces round it ([`room_paint`]), so each side of a
//! wall can be its own colour. The paint isn't a part: it's drawn as the
//! lowest of the wall's surface paint layers (`paint_frame`), so it lies on
//! the wall itself and what's brushed on shows over it.

use super::*;

/// A baseboard's height and depth.
pub const BASEBOARD: (f32, f32) = (0.6, 0.15);
/// A crown moulding's height and depth.
pub const CROWN: (f32, f32) = (0.4, 0.25);

/// A stretch of a room's wall face: from `a` to `b` on the plan, the room
/// on its left (anticlockwise), with the holes in it as distances along it
/// and their sills and tops.
struct Face {
    a: Vec2,
    b: Vec2,
    holes: Vec<(f32, f32, f32, f32)>,
    /// Whether the room's corner at `a` (and at `b`) turns away from the
    /// room (reflex), where pieces run on past the corner to close it.
    reflex: (bool, bool),
}

/// The faces of `inner` (the room's outline at the walls' faces) with the
/// holes of `plan`'s openings in them.
fn faces(plan: &Plan, inner: &[Vec2]) -> Vec<Face> {
    let n = inner.len();
    let corner_reflex = |k: usize| {
        let (prev, here, next) = (inner[(k + n - 1) % n], inner[k], inner[(k + 1) % n]);
        (here - prev).perp_dot(next - here) < -1e-6
    };
    (0..n)
        .filter_map(|i| {
            let (a, b) = (inner[i], inner[(i + 1) % n]);
            let length = a.distance(b);
            if length < 0.05 {
                return None;
            }
            let d = (b - a) / length;
            let normal = d.perp();
            let mut holes = Vec::new();
            for (index, wall) in plan.walls.iter().enumerate() {
                let wd = wall.direction();
                // Along this face, with its middle half a wall behind it.
                if wd.perp_dot(d).abs() > 1e-3
                    || ((wall.start - a).dot(normal) + wall.thickness / 2.0).abs() > 0.05
                {
                    continue;
                }
                for hole in plan.holes(index) {
                    let along = |s: f32| (wall.start + wd * s - a).dot(d);
                    let (from, to) = (along(hole.from), along(hole.to));
                    let (from, to) = (from.min(to).max(0.0), from.max(to).min(length));
                    if to - from > 0.01 {
                        holes.push((from, to, hole.sill, hole.top));
                    }
                }
            }
            holes.sort_by(|x, y| x.0.total_cmp(&y.0));
            Some(Face {
                a,
                b,
                holes,
                reflex: (corner_reflex(i), corner_reflex((i + 1) % n)),
            })
        })
        .collect()
}

/// A strip `depth` deep off `face`, from `bottom` to `top` up, cut where
/// the holes in it reach into that height.
fn strip(
    face: &Face,
    name: &'static str,
    (bottom, top): (f32, f32),
    depth: f32,
    look: &Look,
) -> Vec<Block> {
    let length = face.a.distance(face.b);
    let d = (face.b - face.a) / length;
    let normal = d.perp();
    // Run on past a reflex corner to close it.
    let start = if face.reflex.0 { -depth } else { 0.0 };
    let end = length + if face.reflex.1 { depth } else { 0.0 };
    let mut out = Vec::new();
    let mut piece = |from: f32, to: f32, low: f32, high: f32| {
        if to - from < 0.01 || high - low < 0.01 {
            return;
        }
        let middle = face.a + d * ((from + to) / 2.0) + normal * (depth / 2.0);
        out.push(Block {
            name,
            center: Vec3::new(middle.x, (low + high) / 2.0, middle.y),
            rotation: turn(d),
            size: Vec3::new(to - from, high - low, depth),
            look: look.clone(),
        });
    };
    let mut at = start;
    for &(from, to, sill, head) in &face.holes {
        let cuts = sill < top && head > bottom;
        if !cuts {
            continue;
        }
        piece(at, from, bottom, top);
        piece(from, to, bottom, sill.max(bottom));
        piece(from, to, head.min(top), top);
        at = to;
    }
    piece(at, end, bottom, top);
    out
}

/// How high a room's finish reaches: up to its ceiling, or the walls'
/// tops.
fn finish_top(plan: &Plan, room: &Room) -> f32 {
    let s = &plan.settings;
    s.wall_height
        - if room.ceiling {
            s.floor_thickness.max(0.0)
        } else {
            0.0
        }
}

/// A stretch of wall face a room's paint covers: from `a` to `b` on the
/// plan (the room on its left), from the floor up to `top`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintedFace {
    pub a: Vec2,
    pub b: Vec2,
    pub top: f32,
    pub color: Color3,
}

/// Where the paint of `plan`'s rooms (those with PaintWalls on) goes: the
/// walls' faces round each, in its WallPaint.
pub fn room_paint(plan: &Plan, layout: &Layout) -> Vec<PaintedFace> {
    let mut out = Vec::new();
    for room in &plan.rooms {
        let Some(color) = room.paint else {
            continue;
        };
        let Some(outline) = layout.room(plan, room.point) else {
            continue;
        };
        let inner = shrink(&outline, plan.settings.wall_thickness / 2.0);
        let top = finish_top(plan, room);
        out.extend(faces(plan, &inner).into_iter().map(|face| PaintedFace {
            a: face.a,
            b: face.b,
            top,
            color,
        }));
    }
    out
}

/// The baseboards and crown mouldings `room` (whose outline at the walls'
/// faces is `inner`) has.
pub fn finish_blocks(plan: &Plan, inner: &[Vec2], room: &Room) -> Vec<Block> {
    if !room.baseboard && !room.crown {
        return Vec::new();
    }
    let s = &plan.settings;
    let top = finish_top(plan, room);
    let trim = part(Material::SmoothPlastic, s.trim_color, 0.0);
    let mut out = Vec::new();
    for face in faces(plan, inner) {
        if room.baseboard {
            let (tall, deep) = BASEBOARD;
            out.extend(strip(&face, "Baseboard", (0.0, tall.min(top)), deep, &trim));
        }
        if room.crown {
            let (tall, deep) = CROWN;
            out.extend(strip(
                &face,
                "Crown",
                ((top - tall).max(0.0), top),
                deep,
                &trim,
            ));
        }
    }
    out
}
