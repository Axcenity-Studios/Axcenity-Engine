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
    /// How high that wall is along it, at its lowest (infinite with none):
    /// a crown keeps off a wall lower than it (a half wall).
    pub top: f32,
    // Passages:
    /// For each hole (in the order of `holes`), how deep its sides go into
    /// the wall behind, from this face to the wall's middle line, where
    /// it's an open passage (its sides the wall's own: a room's trims turn
    /// into them); `None` for a door's or window's.
    pub reveals: Vec<Option<f32>>,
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
                        // Passages: to the wall's middle, where the room
                        // on its other side meets it.
                        let reveal = hole.passage.then_some(wall.thickness / 2.0);
                        holes.push((
                            (from, to, hole.sill, hole.top, hole.trim),
                            ((shape, bands), reveal),
                        ));
                    }
                }
            }
            holes.sort_by(|x, y| x.0.0.total_cmp(&y.0.0));
            let (holes, extra): (Vec<_>, Vec<_>) = holes.into_iter().unzip();
            let (extra, reveals): (Vec<_>, Vec<_>) = extra.into_iter().unzip();
            let (shapes, bands) = extra.into_iter().unzip();
            // A face no wall runs along can be the end of one: where a
            // wall runs on straight into a thinner one, the short face
            // the outline steps across is the thicker wall's end.
            let behind = behind.or_else(|| end_behind(plan, a, b)).or(past_end);
            let top = behind.map_or(f32::INFINITY, |index| {
                let wall = &plan.walls[index];
                let along = |p: Vec2| (p - wall.start).dot(wall.direction());
                wall.top_at(along(a)).min(wall.top_at(along(b)))
            });
            Some(Face {
                a,
                b,
                holes,
                reflex: (corner_reflex(i), corner_reflex((i + 1) % n)),
                wall: behind,
                top,
                reveals,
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
    // Kept off a wall lower than it.
    if face.top < top - 0.01 {
        return Vec::new();
    }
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
    let mut reveals = Vec::new();
    for (k, &(from, to, sill, head, _)) in face.holes.iter().enumerate() {
        let cuts = sill < top && head > bottom;
        if !cuts {
            continue;
        }
        // Passages: run on past each side, as round a corner, and on into
        // the passage's sides.
        let reveal = face.reveals.get(k).copied().flatten();
        let past = if reveal.is_some() { depth } else { 0.0 };
        piece(at, from + past, bottom, top);
        piece(from + past, to - past, bottom, sill.max(bottom));
        piece(from, to, head.min(top), top);
        if let Some(reveal) = reveal {
            for (side, inward) in [(from, 1.0), (to, -1.0)] {
                reveals.push((side, inward, reveal, (bottom, head.min(top))));
            }
        }
        at = to - past;
    }
    piece(at, end, bottom, top);
    // Each passage's side: a piece from this face to the wall's middle,
    // standing out of the side into the passage.
    for (side, inward, reveal, (low, high)) in reveals {
        if high - low < 0.01 {
            continue;
        }
        let middle = face.a + d * (side + inward * depth / 2.0) - normal * (reveal / 2.0);
        out.push(Block {
            name,
            center: Vec3::new(middle.x, (low + high) / 2.0, middle.y),
            rotation: turn(normal),
            size: Vec3::new(reveal, high - low, depth),
            look: look.clone(),
        });
    }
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
    /// Under an open passage's head instead: the strip facing down at
    /// `top`, from `a`-`b` this far into the wall (to its middle).
    pub soffit: Option<f32>,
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
            rings(plan, &inner)
                .into_iter()
                .flatten()
                .filter(|face| {
                    face.wall.is_none_or(|wall| {
                        super::wall_sides::inside_finish(plan, wall, Some(room)).is_none()
                    })
                })
                .flat_map(|face| {
                    let top = top.min(face.top);
                    let length = face.a.distance(face.b);
                    let d = (face.b - face.a) / length;
                    let into = -d.perp();
                    // Each passage's sides, from this face to the wall's
                    // middle (the room on their left, facing into it), and the
                    // underside of its head.
                    let reveals = face.holes.iter().zip(&face.reveals).flat_map(
                        move |(&(from, to, _, head, _), reveal)| {
                            reveal.map_or_else(Vec::new, |reveal| {
                                let (at_from, at_to) = (face.a + d * from, face.a + d * to);
                                let mut out = vec![
                                    (at_from, at_from + into * reveal, head.min(top), None),
                                    (at_to + into * reveal, at_to, head.min(top), None),
                                ];
                                // Its head's underside, if under the ceiling.
                                if head < top - 0.01 {
                                    out.push((at_from, at_to, head, Some(reveal)));
                                }
                                out
                            })
                        },
                    );
                    std::iter::once((face.a, face.b, top, None))
                        .chain(reveals)
                        .collect::<Vec<_>>()
                })
                .map(|(a, b, top, soffit)| PaintedFace {
                    a,
                    b,
                    top,
                    color,
                    room: room.id,
                    soffit,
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
    rings(plan, inner)
        .iter()
        .flatten()
        .map(|face| {
            let top = top.min(face.top);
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
/// (and `trim` past its sides, for a baseboard beside a door's casing),
/// and along a wall lower than `top` (a half wall), which it keeps off:
/// each its points on the plan, whether it goes all the way round, and
/// whether each end (its first, its last) stops at such a wall, where it
/// returns into the wall it's on rather than ending cut square.
fn trim_runs(
    faces: &[Face],
    (bottom, top): (f32, f32),
    trim: bool,
) -> Vec<(Vec<Vec2>, bool, (bool, bool))> {
    // The outline's corners with the cuts between them (`Err(low)`: low
    // where it's a wall lower than the trim).
    let mut items: Vec<Result<Vec2, bool>> = Vec::new();
    for face in faces {
        let length = face.a.distance(face.b);
        let d = (face.b - face.a) / length;
        items.push(Ok(face.a));
        if face.top < top - 0.01 {
            items.push(Err(true));
            continue;
        }
        // Into the wall behind (the room is on the face's left).
        let into = -d.perp();
        for (k, &(from, to, sill, head, reach)) in face.holes.iter().enumerate() {
            if !(sill < top && head > bottom) {
                continue;
            }
            let reach = if trim { reach } else { 0.0 };
            let (from, to) = ((from - reach).max(0.0), (to + reach).min(length));
            // A passage: turn the corner into each of its sides and run on
            // to the wall's middle, where the room on its other side meets
            // it.
            let reveal = face.reveals.get(k).copied().flatten();
            items.push(Ok(face.a + d * from));
            if let Some(reveal) = reveal {
                items.push(Ok(face.a + d * from + into * reveal));
            }
            items.push(Err(false));
            if let Some(reveal) = reveal {
                items.push(Ok(face.a + d * to + into * reveal));
            }
            items.push(Ok(face.a + d * to));
        }
    }
    let Some(first_cut) = items.iter().position(Result::is_err) else {
        return vec![(items.into_iter().flatten().collect(), true, (false, false))];
    };
    // From just after a cut round to it, split at every cut.
    let low_start = items[first_cut] == Err(true);
    items.rotate_left(first_cut + 1);
    let mut runs = Vec::new();
    let mut run: Vec<Vec2> = Vec::new();
    let mut returns_at_start = low_start;
    for item in items {
        match item {
            Ok(p) => {
                if run.last().is_none_or(|q| q.distance(p) > 0.01) {
                    run.push(p);
                }
            }
            Err(low) => {
                if run.len() >= 2 {
                    runs.push((std::mem::take(&mut run), false, (returns_at_start, low)));
                }
                run.clear();
                returns_at_start = low;
            }
        }
    }
    runs
}

/// `moulding` (`deep` out of the wall) swept round `faces` at `height`,
/// from cut to cut (see [`trim_runs`] for `band` and `trim`), standing
/// out of the walls into the room. None if any run can't be swept.
fn swept_trims(
    faces: &[Face],
    (name, moulding, deep): (&'static str, Moulding, f32),
    height: f32,
    (band, trim): ((f32, f32), bool),
    look: &Look,
) -> Option<Vec<Block>> {
    let profile = sweeps::profile_of(moulding);
    trim_runs(faces, band, trim)
        .into_iter()
        .map(|(mut points, closed, (back_first, back_last))| {
            returned(&mut points, (back_first, back_last), deep);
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

/// A run's ends (its first, its last, as `ends` say) turned back into the
/// wall it's on, the way a joiner returns a moulding that has to stop: it
/// stops `deep` short of its end and turns into the wall (on the run's
/// right, the room on its left), so its profile, standing off the turn,
/// reaches the end and closes it, its shape showing there rather than a
/// cut through it.
fn returned(points: &mut Vec<Vec2>, (first, last): (bool, bool), deep: f32) {
    let n = points.len();
    if n < 2 {
        return;
    }
    let way = |a: Vec2, b: Vec2| (b - a).normalize_or_zero();
    if last && points[n - 2].distance(points[n - 1]) > deep * 2.0 {
        let d = way(points[n - 2], points[n - 1]);
        let turn = points[n - 1] - d * deep;
        points[n - 1] = turn;
        points.push(turn - d.perp() * deep);
    }
    if first && points[0].distance(points[1]) > deep * 2.0 {
        let d = way(points[0], points[1]);
        let turn = points[0] + d * deep;
        points[0] = turn;
        points.insert(0, turn - d.perp() * deep);
    }
}

/// The baseboards and crown mouldings `room` (whose outline at the walls'
/// faces is `inner`) has: round the outline, and round each wall standing
/// into it with an end of its own ([`stub_rings`]).
pub fn finish_blocks(plan: &Plan, inner: &[Vec2], room: &Room) -> Vec<Block> {
    if !room.baseboard && !room.crown {
        return Vec::new();
    }
    let s = &plan.settings;
    let top = finish_top(plan, room);
    let trim = super::trim_look(s, Material::Plastic);
    let rings = rings(plan, inner);
    let mut out = Vec::new();
    // Swept, unless a trim sheet draws them.
    let (mut baseboard, mut crown) = (room.baseboard, room.crown);
    let swept_round = |moulding, height: f32, band| -> Option<Vec<Block>> {
        let mut pieces = Vec::new();
        for faces in &rings {
            pieces.extend(swept_trims(faces, moulding, height, band, &trim)?);
        }
        Some(pieces)
    };
    if s.trim_sheet.is_none() {
        let (tall, deep) = BASEBOARD;
        if baseboard
            && let Some(pieces) = swept_round(
                ("Baseboard", Moulding::Baseboard, deep),
                0.0,
                ((0.0, tall.min(top)), true),
            )
        {
            out.extend(pieces);
            baseboard = false;
        }
        let (tall, deep) = CROWN;
        if crown
            && let Some(pieces) = swept_round(
                ("Crown", Moulding::Crown, deep),
                top,
                (((top - tall).max(0.0), top), false),
            )
        {
            out.extend(pieces);
            crown = false;
        }
    }
    // Lying along the walls: a wood's grain runs along them.
    let trim = super::openings::across_grain(&trim);
    for face in rings.iter().flatten() {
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

/// How thick the floor laid through an open passage is, on the wall's
/// foot (whose top is the floor's): a hair, so the two don't share a face.
const PASSAGE_FLOOR: f32 = 0.01;

/// The floor through each open passage round `inner` (a room's outline at
/// the walls' faces), in the room's floor `look`: from the room's side to
/// the wall's middle, where the room on the other side lays its own, so
/// the floor runs on through instead of the wall's foot showing.
pub(super) fn passage_floors(plan: &Plan, inner: &[Vec2], look: &Look) -> Vec<Block> {
    let mut out = Vec::new();
    for face in faces(plan, inner, false) {
        let length = face.a.distance(face.b);
        let d = (face.b - face.a) / length;
        for (&(from, to, sill, _, _), reveal) in face.holes.iter().zip(&face.reveals) {
            let Some(reveal) = *reveal else {
                continue;
            };
            if sill > 0.05 || to - from < 0.01 {
                continue;
            }
            let middle = face.a + d * ((from + to) / 2.0) - d.perp() * (reveal / 2.0);
            out.push(Block {
                name: "Floor",
                center: Vec3::new(middle.x, sill + PASSAGE_FLOOR / 2.0, middle.y),
                rotation: turn(d),
                size: Vec3::new(to - from, PASSAGE_FLOOR, reveal),
                look: look.clone(),
            });
        }
    }
    out
}

/// A room's faces (whose outline at the walls' faces is `inner`): the
/// outline's, then each of its [`stub_rings`]'.
fn rings(plan: &Plan, inner: &[Vec2]) -> Vec<Vec<Face>> {
    std::iter::once(faces(plan, inner, false))
        .chain(stub_rings(plan, inner).iter().map(|ring| {
            // Its end and foot have no wall along them: they're
            // as high as its sides.
            let mut faces = faces(plan, ring, false);
            let low = faces
                .iter()
                .map(|face| face.top)
                .fold(f32::INFINITY, f32::min);
            for face in &mut faces {
                face.top = face.top.min(low);
            }
            faces
        }))
        .collect()
}

/// The faces round each wall standing into the room whose outline at the
/// walls' faces is `inner` with an end of its own: a stub off another
/// wall, or a wall standing free. The room's outline leaves such walls
/// out (the plan's spaces close round walls that meet at both ends), so
/// each gets a ring of its own, the room on its left as the outline has
/// it: along one side from the wall it stands off (that wall's face) to
/// its end, across its end, back along its other side, and across its
/// foot (inside that wall, out of sight).
pub(super) fn stub_rings(plan: &Plan, inner: &[Vec2]) -> Vec<Vec<Vec2>> {
    // The other wall `p` (one end of wall `me`) is on, if any.
    let on = |p: Vec2, me: usize| {
        plan.walls.iter().enumerate().find_map(|(k, wall)| {
            let length = wall.length();
            if k == me || length < 1e-4 {
                return None;
            }
            let d = wall.direction();
            let along = (p - wall.start).dot(d).clamp(0.0, length);
            (wall.start + d * along)
                .distance(p)
                .lt(&(JOIN + 1e-3))
                .then_some(wall)
        })
    };
    plan.walls
        .iter()
        .enumerate()
        .filter_map(|(i, wall)| {
            let length = wall.length();
            if length < 0.1 || !inside(inner, (wall.start + wall.end) / 2.0) {
                return None;
            }
            let (at_start, at_end) = (on(wall.start, i), on(wall.end, i));
            // From the end on another wall (if one is) to the free end.
            let (foot, end, host) = match (at_start, at_end) {
                (Some(_), Some(_)) => return None,
                (host, None) => (wall.start, wall.end, host),
                (None, host) => (wall.end, wall.start, host),
            };
            let d = (end - foot) / length;
            let n = d.perp();
            let half = wall.thickness / 2.0;
            // Off the face of the wall it stands off.
            let clear = host.map_or(0.0, |host| {
                let sin = d.perp_dot(host.direction()).abs();
                if sin > 0.3 {
                    host.thickness / 2.0 / sin
                } else {
                    0.0
                }
            });
            let foot = foot + d * clear;
            Some(vec![
                foot + n * half,
                end + n * half,
                end - n * half,
                foot - n * half,
            ])
        })
        .collect()
}
