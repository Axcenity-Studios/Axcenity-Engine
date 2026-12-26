//! A glare screen along the top of a median barrier: a row of upright
//! moulded plastic paddles, each turned about 20° to the road, which hide
//! the other way's headlights from a driver looking ahead while leaving the
//! view across open to the side. Each paddle is 230 mm (9 inches) wide and
//! 760 mm (30 inches) tall with its top corners cut off, 610 mm (2 ft)
//! apart, clamped in a galvanized steel channel bolted along the barrier's
//! top, one channel to a barrier segment so it follows the segments round
//! a curve. Dark green, as they're commonly made. Sizes in millimetres.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::steel::{self, GALVANIZED_MATERIAL, MM};
use super::{add, piece, point_at, put, right_of};
use crate::roads::Piece;

/// A paddle's width, height, thickness, the cut off its top corners, and
/// the paddles' spacing and turn to the road.
const PADDLE: (f64, f64, f64) = (230.0, 760.0, 10.0);
const CORNER: f64 = 45.0;
const SPACING: f64 = 610.0;
const TURN: f64 = 20.0;
/// The channel along the barrier's top: its width and height, and how far
/// short of each joint it stops.
const CHANNEL: (f64, f64) = (100.0, 60.0);
const CHANNEL_GAP: f64 = 40.0;
/// Paddles' plastic.
const GREEN: Color3 = Color3::new(0.1, 0.24, 0.13);

/// Where the screen goes: along `open` from `from` to `to` (units), on a
/// barrier `top` millimetres tall standing at `foot` over the line, cut in
/// segments as the barrier is (`segment` and `joint` millimetres).
pub(super) struct Run<'a> {
    pub open: &'a [DVec3],
    pub from: f64,
    pub to: f64,
    pub top: f64,
    pub foot: f64,
    pub segment: f64,
    pub joint: f64,
}

/// Lays the screen's GlareScreenChannels and GlareScreenPaddles.
pub(super) fn lay(run: &Run, out: &mut Vec<Piece>) {
    let length = run.to - run.from;
    if length < 1.0 {
        return;
    }
    // The barrier's own segments (as jersey::lay evens them out).
    let segment = run.segment * MM;
    let count = (length / segment).round().max(1.0);
    let each = length / count;
    let top = run.foot + run.top * MM;
    let mut channels = Body::default();
    let mut paddles = Body::default();
    for k in 0..count as usize {
        let a = run.from + each * k as f64 + CHANNEL_GAP * MM;
        let b = run.from + each * (k + 1) as f64 - run.joint * MM - CHANNEL_GAP * MM;
        let end = |along: f64| point_at(run.open, along).0 + DVec3::Y * top;
        let (start, finish) = (end(a), end(b));
        let along = finish - start;
        if along.length() < 0.2 {
            continue;
        }
        let way = along.normalize();
        let lift = DVec3::Y * (CHANNEL.1 / 2.0 * MM);
        add(
            &mut channels,
            steel::bar(
                start + lift,
                finish + lift,
                DVec3::Y,
                [CHANNEL.1 / 2.0 * MM, CHANNEL.0 / 2.0 * MM],
                [CHANNEL.1 / 2.0 * MM, CHANNEL.0 / 2.0 * MM],
                6.0 * MM,
                0.0,
            ),
        );
        // Paddles evenly along it, half a spacing in from each end.
        let room = along.length();
        let n = (room / (SPACING * MM)).round().max(1.0);
        let gap = room / n;
        let flat = DVec3::new(way.x, 0.0, way.z).normalize_or_zero();
        let across = right_of(flat);
        let (sin, cos) = TURN.to_radians().sin_cos();
        let face = flat * cos + across * sin;
        for i in 0..n as usize {
            let foot = start + way * (gap * (i as f64 + 0.5)) + lift;
            add(&mut paddles, paddle(foot, face));
        }
    }
    let mut channels = piece(
        "GlareScreenChannels",
        channels,
        Material::Metal,
        Color3::new(0.8, 0.8, 0.8),
        false,
    );
    channels.variant = GALVANIZED_MATERIAL.to_owned();
    put(out, channels);
    put(
        out,
        piece(
            "GlareScreenPaddles",
            paddles,
            Material::Plastic,
            GREEN,
            false,
        ),
    );
}

/// One paddle standing up from `foot` (the middle of its bottom edge),
/// its width along `face` (level): a flat plate with its top corners cut.
fn paddle(foot: DVec3, face: DVec3) -> Body {
    let (w, h, t) = (PADDLE.0 * MM / 2.0, PADDLE.1 * MM, PADDLE.2 * MM / 2.0);
    let c = CORNER * MM;
    let outline = [
        DVec2::new(-w, 0.0),
        DVec2::new(w, 0.0),
        DVec2::new(w, h - c),
        DVec2::new(w - c, h),
        DVec2::new(-w + c, h),
        DVec2::new(-w, h - c),
    ];
    let normal = face.cross(DVec3::Y).normalize_or_zero();
    let at = |p: DVec2, side: f64| foot + face * p.x + DVec3::Y * p.y + normal * (t * side);
    let uv = |p: DVec2| [(p.x / 4.0) as f32, (-p.y / 4.0) as f32];
    let mut body = Body::default();
    for side in [1.0, -1.0] {
        let base = body.positions.len() as u32;
        let n = normal * side;
        for p in outline {
            let q = at(p, side);
            body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
            body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
            body.uvs.push(uv(p));
        }
        for k in 1..outline.len() as u32 - 1 {
            let tri = [base, base + k, base + k + 1];
            body.indices.extend(if side > 0.0 {
                tri
            } else {
                [tri[0], tri[2], tri[1]]
            });
        }
    }
    // Its edges round the outline.
    for k in 0..outline.len() {
        let (p, q) = (outline[k], outline[(k + 1) % outline.len()]);
        let edge = q - p;
        let out2 = DVec2::new(edge.y, -edge.x).normalize_or_zero();
        let n = (face * out2.x + DVec3::Y * out2.y).normalize_or_zero();
        let base = body.positions.len() as u32;
        for (r, side) in [(p, 1.0), (q, 1.0), (q, -1.0), (p, -1.0)] {
            let v = at(r, side);
            body.positions.push([v.x as f32, v.y as f32, v.z as f32]);
            body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
            body.uvs.push(uv(r + DVec2::new(side * t, 0.0)));
        }
        let quad = [base, base + 1, base + 2, base, base + 2, base + 3];
        // Wound to face out: flip if the first triangle faces in.
        let (a, b, c) = (at(p, 1.0), at(q, 1.0), at(q, -1.0));
        if (b - a).cross(c - a).dot(n) < 0.0 {
            body.indices
                .extend([quad[0], quad[2], quad[1], quad[3], quad[5], quad[4]]);
        } else {
            body.indices.extend(quad);
        }
    }
    body
}
