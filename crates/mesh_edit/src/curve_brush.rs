//! The curve brush's shapes: a path drawn over a surface, made into a
//! tube along it, or into copies of another mesh laid end to end along it
//! (bent to follow it). The Model Studio draws the path in Sculpt mode
//! (`editor-model-studio/src/curve_brush.rs`) and adds what this makes as
//! a new object.
//!
//! Along the path each point has a frame: the way the path runs, the
//! surface's normal (made square to that), and the side, so a tube's
//! seam and a copy's top stay on the surface's side as the path turns.

use glam::{Vec2, Vec3};

use crate::half_edge::{EditMesh, Polygon};

/// Sides a tube has, at least and at most.
pub const MIN_SIDES: u32 = 3;
pub const MAX_SIDES: u32 = 64;
/// Copies a path holds at most.
pub const MAX_COPIES: usize = 2000;

/// A point of a path drawn over a surface: where, and the surface's
/// normal there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathPoint {
    pub position: Vec3,
    pub normal: Vec3,
}

/// A place along a path, and its frame: `along` the way the path runs,
/// `up` the surface's normal square to it, `side` = `along` × `up`.
#[derive(Clone, Copy, Debug)]
struct Frame {
    position: Vec3,
    along: Vec3,
    up: Vec3,
    side: Vec3,
}

/// `points` evened out: smoothed `smoothing` times (each inner point
/// halfway to its neighbours' middle; the ends stay), then spaced
/// `spacing` apart along it, both ends kept. Fewer than two points, or a
/// path shorter than a hundredth of `spacing`, gives nothing.
pub fn even_path(points: &[PathPoint], spacing: f32, smoothing: u32) -> Vec<PathPoint> {
    let mut path: Vec<PathPoint> = Vec::with_capacity(points.len());
    for point in points {
        // Points on top of each other add nothing but a kink.
        if path
            .last()
            .is_none_or(|last| last.position.distance(point.position) > 1e-6)
        {
            path.push(*point);
        }
    }
    for _ in 0..smoothing {
        let before = path.clone();
        for k in 1..path.len().saturating_sub(1) {
            let middle = (before[k - 1].position + before[k + 1].position) * 0.5;
            path[k].position = (before[k].position + middle) * 0.5;
            let normal = before[k - 1].normal + before[k].normal * 2.0 + before[k + 1].normal;
            path[k].normal = normal.normalize_or(before[k].normal);
        }
    }
    let length = path_length(&path);
    let spacing = spacing.max(1e-5);
    if path.len() < 2 || length < spacing * 0.01 {
        return Vec::new();
    }
    let steps = (length / spacing).round().max(1.0) as usize;
    (0..=steps)
        .map(|k| point_at(&path, length * k as f32 / steps as f32))
        .collect()
}

fn path_length(path: &[PathPoint]) -> f32 {
    path.windows(2)
        .map(|pair| pair[0].position.distance(pair[1].position))
        .sum()
}

/// The point `distance` along `path` (two points at least), its normal
/// blended between its neighbours'; past either end, along the end's
/// direction.
fn point_at(path: &[PathPoint], distance: f32) -> PathPoint {
    let last = path.len() - 2;
    let mut left = distance;
    for (k, pair) in path.windows(2).enumerate() {
        let step = pair[0].position.distance(pair[1].position);
        if left <= step || k == last {
            let t = if step > 0.0 { left / step } else { 0.0 };
            return PathPoint {
                position: pair[0].position.lerp(pair[1].position, t),
                normal: pair[0]
                    .normal
                    .lerp(pair[1].normal, t.clamp(0.0, 1.0))
                    .normalize_or(pair[0].normal),
            };
        }
        left -= step;
    }
    path[0]
}

/// The frames of an even path, one a point.
fn frames(path: &[PathPoint]) -> Vec<Frame> {
    let last = path.len() - 1;
    let mut up_before = path[0].normal.normalize_or(Vec3::Y);
    (0..path.len())
        .map(|k| {
            let ahead = path[(k + 1).min(last)].position - path[k.saturating_sub(1)].position;
            let along = ahead.normalize_or(Vec3::X);
            // The surface's normal square to the path; where it runs along
            // the path, the last point's up carries on.
            let mut up = path[k].normal - along * path[k].normal.dot(along);
            if up.length_squared() < 1e-6 {
                up = up_before - along * up_before.dot(along);
            }
            let up = up.normalize_or(along.any_orthonormal_vector());
            up_before = up;
            Frame {
                position: path[k].position,
                along,
                up,
                side: along.cross(up),
            }
        })
        .collect()
}

/// A tube `radius` thick round `path` (an even path), with `sides` sides
/// and closed ends. Its middle is `lift` above the surface along each
/// point's normal (0 sinks it halfway; `radius` sits it on top). Its uvs
/// go once round and a circumference along per unit. `None` for a path of
/// fewer than two points.
pub fn tube(path: &[PathPoint], radius: f32, sides: u32, lift: f32) -> Option<EditMesh> {
    if path.len() < 2 || radius <= 0.0 {
        return None;
    }
    let sides = sides.clamp(MIN_SIDES, MAX_SIDES) as usize;
    let frames = frames(path);
    let mut positions = Vec::with_capacity(frames.len() * sides);
    let mut lengths = Vec::with_capacity(frames.len());
    let mut run = 0.0;
    for (k, frame) in frames.iter().enumerate() {
        if k > 0 {
            run += frame.position.distance(frames[k - 1].position);
        }
        lengths.push(run / (std::f32::consts::TAU * radius));
        let middle = frame.position + frame.up * lift;
        for i in 0..sides {
            let angle = std::f32::consts::TAU * i as f32 / sides as f32;
            let out = frame.up * angle.cos() + frame.side * angle.sin();
            positions.push(middle + out * radius);
        }
    }
    let at = |ring: usize, i: usize| (ring * sides + i % sides) as u32;
    let mut polygons = Vec::with_capacity((frames.len() - 1) * sides + 2);
    for ring in 0..frames.len() - 1 {
        for i in 0..sides {
            let (u0, u1) = (i as f32 / sides as f32, (i + 1) as f32 / sides as f32);
            let (v0, v1) = (lengths[ring], lengths[ring + 1]);
            polygons.push(Polygon {
                corners: vec![
                    at(ring, i),
                    at(ring, i + 1),
                    at(ring + 1, i + 1),
                    at(ring + 1, i),
                ],
                uvs: vec![
                    Vec2::new(u0, v0),
                    Vec2::new(u1, v0),
                    Vec2::new(u1, v1),
                    Vec2::new(u0, v1),
                ],
                smooth: true,
                ..Polygon::default()
            });
        }
    }
    // The ends, flat: the start faces back along the path, the end ahead.
    let cap = |ring: usize, forward: bool| {
        let mut corners: Vec<u32> = (0..sides).map(|i| at(ring, i)).collect();
        if !forward {
            corners.reverse();
        }
        let uvs = corners
            .iter()
            .map(|&c| {
                let angle = std::f32::consts::TAU * (c as usize % sides) as f32 / sides as f32;
                Vec2::new(0.5 + 0.5 * angle.cos(), 0.5 + 0.5 * angle.sin())
            })
            .collect();
        Polygon {
            corners,
            uvs,
            ..Polygon::default()
        }
    };
    polygons.push(cap(0, false));
    polygons.push(cap(frames.len() - 1, true));
    Some(EditMesh::new(positions, &polygons))
}

/// Copies of `source` laid end to end along `path` (an even path), each
/// `scale` times its size and `gap` of its length from the next (0 end to
/// end, 1 a copy's length apart, below 0 overlapping, to −0.9). A copy's
/// own X runs along the path and its Y up from the surface, its bottom on
/// it; each vertex follows the path, so copies bend round its turns. As
/// many as fit (at least one, at most [`MAX_COPIES`]). `None` for an empty
/// source or a path of fewer than two points.
pub fn copies(source: &EditMesh, path: &[PathPoint], scale: f32, gap: f32) -> Option<EditMesh> {
    if path.len() < 2 || source.vertex_count() == 0 || source.face_count() == 0 {
        return None;
    }
    let scale = scale.max(1e-4);
    let first = source.position(0);
    let (min, max) = source
        .positions()
        .iter()
        .fold((first, first), |(min, max), &p| (min.min(p), max.max(p)));
    let length = ((max.x - min.x) * scale).max(1e-5);
    let step = length * (1.0 + gap.max(-0.9));
    let frames = frames(path);
    let mut distances = Vec::with_capacity(frames.len());
    let mut run = 0.0;
    for (k, frame) in frames.iter().enumerate() {
        if k > 0 {
            run += frame.position.distance(frames[k - 1].position);
        }
        distances.push(run);
    }
    let total = run;
    let count = (((total - length) / step).floor() as i64 + 1).clamp(1, MAX_COPIES as i64) as usize;
    // The copies' middles, centred on the path.
    let used = length + step * (count - 1) as f32;
    let first = (total - used) * 0.5 + length * 0.5;
    let foot = Vec3::new((min.x + max.x) * 0.5, min.y, (min.z + max.z) * 0.5);
    let place = |distance: f32, local: Vec3| {
        let frame = frame_at(&frames, &distances, distance);
        let past = distance - distance.clamp(0.0, total);
        frame.position + frame.along * past + frame.up * local.y + frame.side * local.z
    };

    let faces: Vec<(Vec<u32>, Vec<Vec2>, u32, bool)> = (0..source.face_count() as u32)
        .map(|face| {
            let edges = source.face_half_edges(face);
            let corners = edges.iter().map(|&e| source.half_edge(e).vertex).collect();
            let uvs = edges.iter().map(|&e| source.half_edge(e).uv).collect();
            let face = source.face(face);
            (corners, uvs, face.material, face.smooth)
        })
        .collect();
    let mut positions = Vec::with_capacity(source.vertex_count() * count);
    let mut polygons = Vec::with_capacity(faces.len() * count);
    for copy in 0..count {
        let middle = first + step * copy as f32;
        let offset = positions.len() as u32;
        for &p in source.positions() {
            let local = (p - foot) * scale;
            positions.push(place(middle + local.x, local));
        }
        for (corners, uvs, material, smooth) in &faces {
            polygons.push(Polygon {
                corners: corners.iter().map(|&c| c + offset).collect(),
                uvs: uvs.clone(),
                material: *material,
                smooth: *smooth,
                ..Polygon::default()
            });
        }
    }
    Some(EditMesh::new(positions, &polygons))
}

/// The frame `distance` along a path whose frames are `distances` along
/// it, blended between its neighbours (the end ones past the ends).
fn frame_at(frames: &[Frame], distances: &[f32], distance: f32) -> Frame {
    let last = frames.len() - 1;
    let k = distances.partition_point(|&d| d <= distance).clamp(1, last);
    let (a, b) = (&frames[k - 1], &frames[k]);
    let span = distances[k] - distances[k - 1];
    let t = if span > 0.0 {
        ((distance - distances[k - 1]) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let along = a.along.lerp(b.along, t).normalize_or(a.along);
    let up = a.up.lerp(b.up, t);
    let up = (up - along * up.dot(along)).normalize_or(a.up);
    Frame {
        position: a.position.lerp(b.position, t),
        along,
        up,
        side: along.cross(up),
    }
}
