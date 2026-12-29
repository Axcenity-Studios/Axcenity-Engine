//! A room's finish (world building stage 5): baseboards along its walls'
//! feet and crown mouldings along their tops, in the plan's TrimColor,
//! each run along the room's outline brought in to the walls' faces and
//! cut round the doors and windows in those faces; and where its paint
//! goes on the walls' faces round it ([`room_paint`]), so each side of a
//! wall can be its own colour. The paint isn't a part: it's drawn as the
//! lowest of the wall's surface paint layers (`paint_frame`), so it lies on
//! the wall itself and what's brushed on shows over it.
//!
//! Baseboards and crowns are their mouldings' profiles swept along the
//! outline (`sweeps.rs`), mitred at every corner, one piece from cut to
//! cut, or round the whole room where nothing cuts them. With a trim
//! sheet they're strips, which a sheet's band can be drawn on.

use axcenity_mesh_edit::profile::{Moulding, Sweep};

use super::*;

/// A baseboard's height and depth.
pub const BASEBOARD: (f32, f32) = (0.6, 0.15);
/// A crown moulding's height and depth.
pub const CROWN: (f32, f32) = (0.4, 0.25);

/// A stretch of a room's wall face: from `a` to `b` on the plan, the room
/// on its left (anticlockwise), with the holes in it as distances along it
/// and their sills and tops.
pub(super) struct Face {
    pub a: Vec2,
    pub b: Vec2,
    /// Each hole's from and to along it, sill, top and how far its trim
    /// reaches past its sides.
    pub holes: Vec<(f32, f32, f32, f32, f32)>,
    /// Whether the room's corner at `a` (and at `b`) turns away from the
    /// room (reflex), where pieces run on past the corner to close it.
    pub reflex: (bool, bool),
    /// The wall behind it, if one runs along it.
    pub wall: Option<usize>,
    // Shaped tops:
    /// Each hole's shape along the face and up, when it isn't its box
    /// (an arch, a circle), in the order of `holes`.
    pub shapes: Vec<Option<Vec<Vec2>>>,
    // Heads and sills:
    /// The bands round each hole (in the order of `holes`) its head and
    /// sill take out of an outside layer (`openings::surrounds`): from and
    /// to along it, and up. Empty on a room's side.
    pub bands: Vec<Vec<(f32, f32, f32, f32)>>,
    // Angled corners:
    /// Which way the outline runs into `a` and on out of `b`: the faces
    /// beside it, whose skins its own meet at its corners.
    pub beside: (Vec2, Vec2),
}

/// The faces of `inner` (the room's outline at the walls' faces) with the
/// holes of `plan`'s openings in them; `outside`, the building's outside,
/// with the bands their heads and sills take.
pub(super) fn faces(plan: &Plan, inner: &[Vec2], outside: bool) -> Vec<Face> {
    let inner = &split_at_steps(plan, inner)[..];
    let n = inner.len();
    let corner_reflex = |k: usize| {
        let (prev, here, next) = (inner[(k + n - 1) % n], inner[k], inner[(k + 1) % n]);
        // By the turn's angle, so a straight run on a turned plan (off by
        // rounding) isn't taken for a corner.
        (here - prev)
            .normalize_or_zero()
            .perp_dot((next - here).normalize_or_zero())
            < -1e-4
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
            let mut behind = None;
            // Else one running on a little past its end (past a T-junction's
            // stem, `floor_plan::tee_stem`).
            let mut past_end = None;
            for (index, wall) in plan.walls.iter().enumerate() {
                let wd = wall.direction();
                // Along this face, with its middle half a wall behind it at
                // both ends (a short face's way is a little off for
                // rounding where the outline turns, a hair, at a T).
                let off = |p: Vec2| ((wall.start - p).dot(normal) + wall.thickness / 2.0).abs();
                if wd.perp_dot(d).abs() > 1e-2 || off(a) > 0.05 || off(b) > 0.05 {
                    continue;
                }
                // The one whose middle line covers the face's middle.
                let middle = (wall.start - (a + b) / 2.0).dot(wd);
                if behind.is_none() && middle <= 0.01 && middle >= -wall.length() - 0.01 {
                    behind = Some(index);
                }
                let reach = 4.0 * wall.thickness;
                if past_end.is_none() && middle <= reach && middle >= -wall.length() - reach {
                    past_end = Some(index);
                }
                for hole in plan.holes(index) {
                    let along = |s: f32| (wall.start + wd * s - a).dot(d);
                    let (from, to) = (along(hole.from), along(hole.to));
                    let (from, to) = (from.min(to).max(0.0), from.max(to).min(length));
                    if to - from > 0.01 {
                        // Shaped tops: its shape along this face.
                        let shape = hole.is_shaped().then(|| {
                            hole.outline()
                                .into_iter()
                                .map(|p| Vec2::new(along(p.x), p.y))
                                .collect()
                        });
                        let bands: Vec<(f32, f32, f32, f32)> = if outside {
                            hole.surround
                                .bands()
                                .map(|band| {
                                    let (a, b) = (along(band.from), along(band.to));
                                    (a.min(b), a.max(b), band.low, band.high)
                                })
                                .collect()
                        } else {
                            Vec::new()
                        };
                        holes.push(((from, to, hole.sill, hole.top, hole.trim), (shape, bands)));
                    }
                }
            }
            holes.sort_by(|x, y| x.0.0.total_cmp(&y.0.0));
            let (holes, extra): (Vec<_>, Vec<_>) = holes.into_iter().unzip();
            let (shapes, bands) = extra.into_iter().unzip();
            // A face no wall runs along can be the end of one: where a
            // wall runs on straight into a thinner one, the short face
            // the outline steps across is the thicker wall's end.
            let behind = behind.or_else(|| end_behind(plan, a, b)).or(past_end);
            Some(Face {
                a,
                b,
                holes,
                reflex: (corner_reflex(i), corner_reflex((i + 1) % n)),
                wall: behind,
                shapes,
                bands,
                beside: (
                    (a - inner[(i + n - 1) % n]).normalize_or_zero(),
                    (inner[(i + 2) % n] - b).normalize_or_zero(),
                ),
            })
        })
        .collect()
}

/// The corners `inner`, with one more on a side where two walls along it,
/// one running on from the other, differ in height (where a T-junction's
/// stem leaning over the one ends beside the other, the side runs on
/// past their joint): there a face on each, as where the outline turns
/// there, so each wall's face gets a skin as high as it is.
fn split_at_steps(plan: &Plan, inner: &[Vec2]) -> Vec<Vec2> {
    let n = inner.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b) = (inner[i], inner[(i + 1) % n]);
        out.push(a);
        let length = a.distance(b);
        if length < 0.1 {
            continue;
        }
        let d = (b - a) / length;
        let normal = d.perp();
        let along: Vec<&Wall> = plan
            .walls
            .iter()
            .filter(|wall| {
                let off = |p: Vec2| ((wall.start - p).dot(normal) + wall.thickness / 2.0).abs();
                wall.direction().perp_dot(d).abs() <= 1e-2 && off(a) <= 0.05 && off(b) <= 0.05
            })
            .collect();
        let top = |wall: &Wall, p: Vec2| wall.top_at((p - wall.start).dot(wall.direction()));
        let mut steps: Vec<f32> = Vec::new();
        for (k, x) in along.iter().enumerate() {
            for y in &along[k + 1..] {
                for p in [x.start, x.end] {
                    let t = (p - a).dot(d);
                    if [y.start, y.end].iter().any(|q| q.distance(p) < 1e-3)
                        && t > 0.05
                        && t < length - 0.05
                        && (top(x, p) - top(y, p)).abs() > 0.01
                    {
                        steps.push(t);
                    }
                }
            }
        }
        steps.sort_by(f32::total_cmp);
        steps.dedup_by(|x, y| (*x - *y).abs() < 1e-3);
        out.extend(steps.into_iter().map(|t| a + d * t));
    }
    out
}

/// The wall whose end the face from `a` to `b` (the open side on its
/// left) lies across, if one's does: square to it, at its start or end,
/// within its thickness, facing out of it.
fn end_behind(plan: &Plan, a: Vec2, b: Vec2) -> Option<usize> {
    let d = (b - a).normalize_or_zero();
    plan.walls.iter().position(|wall| {
        let wd = wall.direction();
        let along = |p: Vec2| (p - wall.start).dot(wd);
        let across = |p: Vec2| (p - wall.start).perp_dot(wd).abs();
        let half = wall.thickness / 2.0 + 2e-3;
        wd.dot(d).abs() < 1e-3
            && [0.0, wall.length()].into_iter().any(|end| {
                let out = if end == 0.0 { -wd } else { wd };
                // At its end, or past it where it runs on past a
                // T-junction's stem (`floor_plan::tee_stem`).
                let past = (along(a) - end) * out.dot(wd);
                past > -2e-3
                    && past < 4.0 * wall.thickness
                    && (along(a) - along(b)).abs() < 2e-3
                    && d.perp().dot(out) > 0.5
            })
            && across(a) <= half
            && across(b) <= half
    })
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
    for &(from, to, sill, head, _) in &face.holes {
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
    /// The PlanRoom it's round.
    pub room: InstanceId,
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
        let inner = wall_faces(plan, &outline, false);
        let top = finish_top(plan, room);
        // A finish (`wall_sides`) covers the paint: none goes under it.
        out.extend(
            faces(plan, &inner, false)
                .into_iter()
                .filter(|face| {
                    face.wall.is_none_or(|wall| {
                        super::wall_sides::inside_finish(plan, wall, Some(room)).is_none()
                    })
                })
                .map(|face| PaintedFace {
                    a: face.a,
                    b: face.b,
                    top,
                    color,
                    room: room.id,
                }),
        );
    }
    out
}

/// How much wall `room` (whose outline at the walls' faces is `inner`)
/// paints with PaintWalls on: its walls' faces from the floor up to its
/// ceiling, less its doors' and windows' holes. Zero with it off.
pub fn paint_area(plan: &Plan, inner: &[Vec2], room: &Room) -> f64 {
    if room.paint.is_none() {
        return 0.0;
    }
    let top = finish_top(plan, room);
    faces(plan, inner, false)
        .iter()
        .map(|face| {
            let length = face.a.distance(face.b);
            let holes: f32 = face
                .holes
                .iter()
                .map(|&(from, to, sill, head, _)| {
                    let wide = to.min(length) - from.max(0.0);
                    let high = head.min(top) - sill.max(0.0);
                    wide.max(0.0) * high.max(0.0)
                })
                .sum();
            f64::from((length * top - holes).max(0.0))
        })
        .sum()
}

/// The runs of a trim from `bottom` to `top` up round `faces` (a room's
/// outline, in order), stopping where a hole reaches into that height
/// (and `trim` past its sides, for a baseboard beside a door's casing):
/// each its points on the plan, and whether it goes all the way round.
fn trim_runs(faces: &[Face], (bottom, top): (f32, f32), trim: bool) -> Vec<(Vec<Vec2>, bool)> {
    // The outline's corners with the cuts between them.
    let mut items: Vec<Option<Vec2>> = Vec::new();
    for face in faces {
        let length = face.a.distance(face.b);
        let d = (face.b - face.a) / length;
        items.push(Some(face.a));
        for &(from, to, sill, head, reach) in &face.holes {
            if !(sill < top && head > bottom) {
                continue;
            }
            let reach = if trim { reach } else { 0.0 };
            let (from, to) = ((from - reach).max(0.0), (to + reach).min(length));
            items.push(Some(face.a + d * from));
            items.push(None);
            items.push(Some(face.a + d * to));
        }
    }
    let Some(first_cut) = items.iter().position(Option::is_none) else {
        return vec![(items.into_iter().flatten().collect(), true)];
    };
    // From just after a cut round to it, split at every cut.
    items.rotate_left(first_cut + 1);
    let mut runs = Vec::new();
    let mut run: Vec<Vec2> = Vec::new();
    for item in items.into_iter().chain([None]) {
        match item {
            Some(p) => {
                if run.last().is_none_or(|q| q.distance(p) > 0.01) {
                    run.push(p);
                }
            }
            None => {
                if run.len() >= 2 {
                    runs.push((std::mem::take(&mut run), false));
                }
                run.clear();
            }
        }
    }
    runs
}

/// `moulding` swept round `faces` at `height`, from cut to cut (see
/// [`trim_runs`] for `band` and `trim`), standing out of the walls into
/// the room. None if any run can't be swept.
fn swept_trims(
    faces: &[Face],
    (name, moulding): (&'static str, Moulding),
    height: f32,
    (band, trim): ((f32, f32), bool),
    look: &Look,
) -> Option<Vec<Block>> {
    let profile = sweeps::profile_of(moulding);
    trim_runs(faces, band, trim)
        .into_iter()
        .map(|(points, closed)| {
            let path: Vec<Vec3> = points.iter().map(|p| Vec3::new(p.x, height, p.y)).collect();
            // Round the outline as `faces` go (anticlockwise on the plan,
            // whose Y is the world's Z: clockwise seen from above), the
            // walls are on the path's left, so the profile, at its right,
            // stands out of them into the room.
            let how = Sweep {
                closed,
                ..sweeps::open()
            };
            sweeps::swept(name, &profile, &path, &how, look)
        })
        .collect()
}

/// The baseboards and crown mouldings `room` (whose outline at the walls'
/// faces is `inner`) has.
pub fn finish_blocks(plan: &Plan, inner: &[Vec2], room: &Room) -> Vec<Block> {
    if !room.baseboard && !room.crown {
        return Vec::new();
    }
    let s = &plan.settings;
    let top = finish_top(plan, room);
    let trim = super::trim_look(s, Material::Plastic);
    let faces = faces(plan, inner, false);
    let mut out = Vec::new();
    // Swept, unless a trim sheet draws them.
    let (mut baseboard, mut crown) = (room.baseboard, room.crown);
    if s.trim_sheet.is_none() {
        let (tall, _) = BASEBOARD;
        if baseboard
            && let Some(pieces) = swept_trims(
                &faces,
                ("Baseboard", Moulding::Baseboard),
                0.0,
                ((0.0, tall.min(top)), true),
                &trim,
            )
        {
            out.extend(pieces);
            baseboard = false;
        }
        let (tall, _) = CROWN;
        if crown
            && let Some(pieces) = swept_trims(
                &faces,
                ("Crown", Moulding::Crown),
                top,
                (((top - tall).max(0.0), top), false),
                &trim,
            )
        {
            out.extend(pieces);
            crown = false;
        }
    }
    // Lying along the walls: a wood's grain runs along them.
    let trim = super::openings::across_grain(&trim);
    for face in &faces {
        if baseboard {
            let (tall, deep) = BASEBOARD;
            out.extend(strip(face, "Baseboard", (0.0, tall.min(top)), deep, &trim));
        }
        if crown {
            let (tall, deep) = CROWN;
            out.extend(strip(
                face,
                "Crown",
                ((top - tall).max(0.0), top),
                deep,
                &trim,
            ));
        }
    }
    out
}
