//! Sweeping a profile along a path (sketch modeling; the architecture
//! plan's one profile kernel): a closed 2D outline carried along a line
//! of points into one closed solid, as SketchUp's Follow Me, Revit's rail
//! profiles and Archimatix's PlanSweep do. Handrails, mouldings, gutters,
//! cornices and trims are all one profile on one path.
//!
//! The profile is drawn across the path: its X is to the path's right
//! (walking along it, `up` overhead) and its Y is up, its origin on the
//! path. A moulding sits at X ≥ 0, so with the host (a wall) to the
//! path's left, it stands out of the wall. Corners are mitred: each joint
//! is one ring of profile points on the plane halfway between the two
//! stretches, shared by both, so the solid has no gaps there. Rounded
//! joins bend the path round each corner first ([`Joins::Round`]).
//!
//! A sloping stretch (a stair's handrail) keeps the profile square to the
//! stretch, its Y as near `up` as it can be, so a rail from a flight onto
//! a landing meets in one mitre.

use glam::{DQuat, DVec2, DVec3};

use super::{Body, SMOOTH_DEGREES, TOLERANCE, arc_steps, convex_pieces, signed_area};

/// How a sweep goes round its path's corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Joins {
    /// Sharp, on the plane halfway between the two stretches.
    Mitre,
    /// Bent round an arc of `radius` units (less where the stretches
    /// are too short for it).
    Round { radius: f64 },
}

/// How [`sweep`] carries its profile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    /// The path goes from its last point back to its first (round a
    /// room), so the solid is a ring with no ends.
    pub closed: bool,
    pub joins: Joins,
    /// The way the profile's Y points, as near as the path lets it.
    pub up: DVec3,
    /// The profile mirrored across its Y, to the path's left.
    pub flip: bool,
    /// Units one copy of a texture covers.
    pub tile: f64,
    /// For an open path: the planes its two ends are cut on, as the way
    /// each faces (out of the solid or in), instead of square to its first
    /// and last stretches. A trim cut to meet a door frame at an angle,
    /// or a part-way revolve's ends on its axis.
    pub ends: Option<[DVec3; 2]>,
}

impl Default for Sweep {
    fn default() -> Self {
        Self {
            closed: false,
            joins: Joins::Mitre,
            up: DVec3::Y,
            flip: false,
            tile: 8.0,
            ends: None,
        }
    }
}

/// Most pieces a sweep collides as before each stretch is one hull.
const MOST_PIECES: usize = 512;
/// Joints that turn further than this (degrees) can't be mitred.
const SHARPEST: f64 = 165.0;

/// `profile` (a closed outline, see the module) carried along `path` as
/// `how` says: one closed solid, with a cap at each end of an open path,
/// smooth normals round the profile's curves and across gentle bends of
/// the path, texture coordinates along the path and round the profile in
/// units over the tile, and convex pieces to collide as (the profile cut
/// into convex parts, each carried along every stretch). An error says
/// why it can't be made.
pub fn sweep(profile: &[DVec2], path: &[DVec3], how: &Sweep) -> Result<Body, String> {
    let profile = tidy_profile(profile, how.flip)?;
    let mut path = tidy_path(path, how.closed);
    if path.len() < 2 || (how.closed && path.len() < 3) {
        return Err("its path needs at least two points apart".to_owned());
    }
    if let Joins::Round { radius } = how.joins
        && radius > TOLERANCE
    {
        path = rounded(&path, how.closed, radius);
    }
    let up = how.up.try_normalize().unwrap_or(DVec3::Y);
    let n = path.len();
    let stretches = if how.closed { n } else { n - 1 };
    let ends = |s: usize| (path[s], path[(s + 1) % n]);

    // Each stretch's direction and the profile's axes across it.
    let mut frames: Vec<(DVec3, DVec3, DVec3)> = Vec::with_capacity(stretches);
    let mut last_right: Option<DVec3> = None;
    for s in 0..stretches {
        let (a, b) = ends(s);
        let along = (b - a).normalize();
        let right = along
            .cross(up)
            .try_normalize()
            .filter(|r| r.is_finite())
            .or(last_right)
            .unwrap_or_else(|| along.any_orthonormal_vector());
        // Straight up or down: keep the last stretch's right, squared.
        let right = (right - along * right.dot(along)).normalize();
        let lifted = right.cross(along).normalize();
        last_right = Some(right);
        frames.push((along, right, lifted));
    }
    // A vertical first stretch took any right; give it the next one's.
    if let Some(first) = frames
        .iter()
        .position(|(a, _, _)| a.cross(up).length() > 1e-6)
        && first > 0
    {
        let right = frames[first].1;
        for frame in frames.iter_mut().take(first) {
            let r = (right - frame.0 * right.dot(frame.0)).normalize();
            *frame = (frame.0, r, r.cross(frame.0).normalize());
        }
    }

    // The rings: the profile at each point of the path, mitred at joints.
    let place = |p: DVec2, at: DVec3, (_, right, lifted): (DVec3, DVec3, DVec3)| {
        at + right * p.x + lifted * p.y
    };
    let joint = |k: usize| -> Option<(usize, usize)> {
        if how.closed {
            Some(((k + stretches - 1) % stretches, k))
        } else if k == 0 || k == n - 1 {
            None
        } else {
            Some((k - 1, k))
        }
    };
    // An open path's end planes, when given and not edge on to the path.
    let end_plane = |k: usize| -> Option<DVec3> {
        let [start, end] = how.ends?;
        let (facing, along) = if k == 0 {
            (start, frames[0].0)
        } else {
            (end, frames[stretches - 1].0)
        };
        let facing = facing.try_normalize()?;
        (facing.dot(along).abs() > 0.1).then_some(facing)
    };
    let mut rings: Vec<Vec<DVec3>> = Vec::with_capacity(n);
    for k in 0..n {
        let at = path[k];
        let ring = match joint(k) {
            None => {
                let frame = frames[if k == 0 { 0 } else { stretches - 1 }];
                let square = profile.iter().map(|&p| place(p, at, frame));
                match end_plane(k) {
                    Some(facing) => square
                        .map(|q| q - frame.0 * ((q - at).dot(facing) / frame.0.dot(facing)))
                        .collect(),
                    None => square.collect(),
                }
            }
            Some((before, after)) => {
                let (d0, d1) = (frames[before].0, frames[after].0);
                let mitre = (d0 + d1).normalize_or_zero();
                if d0.dot(d1) < SHARPEST.to_radians().cos() || mitre == DVec3::ZERO {
                    return Err(format!(
                        "its path turns back on itself (sharper than {SHARPEST}°) at point {}",
                        k + 1
                    ));
                }
                // Each side's profile slid along its stretch onto the
                // mitre plane; halfway between them where they differ (a
                // twisting path).
                let onto = |q: DVec3, d: DVec3| q - d * ((q - at).dot(mitre) / d.dot(mitre));
                profile
                    .iter()
                    .map(|&p| {
                        let a = onto(place(p, at, frames[before]), d0);
                        let b = onto(place(p, at, frames[after]), d1);
                        (a + b) / 2.0
                    })
                    .collect()
            }
        };
        rings.push(ring);
    }

    // The axes the normals use at each end of each stretch: shared and
    // smooth across a gentle joint, the stretch's own at a sharp one.
    let smooth_joint = |k: usize| {
        joint(k).filter(|&(before, after)| {
            frames[before].0.dot(frames[after].0) > SMOOTH_DEGREES.to_radians().cos()
        })
    };
    let normal_axes = |s: usize, k: usize| -> (DVec3, DVec3) {
        match smooth_joint(k) {
            Some((before, after)) => (
                (frames[before].1 + frames[after].1).normalize(),
                (frames[before].2 + frames[after].2).normalize(),
            ),
            None => (frames[s].1, frames[s].2),
        }
    };

    // The profile's outward normals, smooth round its curves.
    let m = profile.len();
    let edge_normal: Vec<DVec2> = (0..m)
        .map(|j| {
            let d = profile[(j + 1) % m] - profile[j];
            DVec2::new(d.y, -d.x).normalize()
        })
        .collect();
    let smooth_corner = |j: usize| {
        edge_normal[(j + m - 1) % m].dot(edge_normal[j]) > SMOOTH_DEGREES.to_radians().cos()
    };
    let corner_normal = |j: usize, edge: usize| {
        if smooth_corner(j) {
            (edge_normal[(j + m - 1) % m] + edge_normal[j]).normalize()
        } else {
            edge_normal[edge]
        }
    };
    let mut round = vec![0.0; m + 1];
    for j in 0..m {
        round[j + 1] = round[j] + profile[j].distance(profile[(j + 1) % m]);
    }
    // Texture U runs along the line through the profile's middle, not
    // along the path: a profile set off to one side (a road's sidewalk or
    // curb, swept along the road's centre) would otherwise stretch round
    // the outside of every bend and squash round the inside. The ring
    // point there is halfway between the profile's leftmost and rightmost
    // points, since a ring is the profile placed by an affine map.
    let (mut leftmost, mut rightmost) = (0, 0);
    for (j, p) in profile.iter().enumerate() {
        if p.x < profile[leftmost].x {
            leftmost = j;
        }
        if p.x > profile[rightmost].x {
            rightmost = j;
        }
    }
    let middle = |k: usize| (rings[k][leftmost] + rings[k][rightmost]) / 2.0;
    let mut along = vec![0.0; stretches + 1];
    for s in 0..stretches {
        along[s + 1] = along[s] + middle(s).distance(middle((s + 1) % n));
    }

    let tile = if how.tile.is_finite() && how.tile > 0.0 {
        how.tile
    } else {
        8.0
    };
    let mut body = Body::default();
    let emit = |corners: [DVec3; 3], normals: [DVec3; 3], uvs: [DVec2; 3], body: &mut Body| {
        let facing = normals[0] + normals[1] + normals[2];
        let mut order = [0, 1, 2];
        if (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .dot(facing)
            < 0.0
        {
            order.swap(1, 2);
        }
        for k in order {
            body.indices.push(body.positions.len() as u32);
            body.push(corners[k], normals[k].normalize_or_zero(), uvs[k] / tile);
        }
    };

    // The sides.
    for s in 0..stretches {
        let (ka, kb) = (s, (s + 1) % n);
        let (ra, la) = normal_axes(s, ka);
        let (rb, lb) = normal_axes(s, kb);
        for j in 0..m {
            let j1 = (j + 1) % m;
            let quad = [rings[ka][j], rings[ka][j1], rings[kb][j1], rings[kb][j]];
            let flat = [corner_normal(j, j), corner_normal(j1, j)];
            let normals = [
                ra * flat[0].x + la * flat[0].y,
                ra * flat[1].x + la * flat[1].y,
                rb * flat[1].x + lb * flat[1].y,
                rb * flat[0].x + lb * flat[0].y,
            ];
            let uvs = [
                DVec2::new(along[s], round[j]),
                DVec2::new(along[s], round[j + 1]),
                DVec2::new(along[s + 1], round[j + 1]),
                DVec2::new(along[s + 1], round[j]),
            ];
            for t in [[0, 1, 2], [0, 2, 3]] {
                emit(
                    t.map(|i| quad[i]),
                    t.map(|i| normals[i]),
                    t.map(|i| uvs[i]),
                    &mut body,
                );
            }
        }
    }

    // The profile filled, for the end caps and the collision pieces.
    let triangles = crate::fill::fill(&profile, vec![(0..m as u32).collect()]);
    if triangles.is_empty() {
        return Err("its profile can't be filled (does it cross itself?)".to_owned());
    }
    if !how.closed {
        let first = end_plane(0).map_or(frames[0].0, |f| f * f.dot(frames[0].0).signum());
        let last = end_plane(n - 1).map_or(frames[stretches - 1].0, |f| {
            f * f.dot(frames[stretches - 1].0).signum()
        });
        for (k, facing) in [(0, -first), (n - 1, last)] {
            for t in &triangles {
                emit(
                    t.map(|i| rings[k][i as usize]),
                    [facing; 3],
                    t.map(|i| profile[i as usize]),
                    &mut body,
                );
            }
        }
    }

    // Collision: each convex part of the profile along each stretch, or
    // each stretch as one hull when that would be too many.
    let parts = convex_pieces(&profile, &triangles);
    let corner = |p: DVec3| [p.x as f32, p.y as f32, p.z as f32];
    for s in 0..stretches {
        let (ka, kb) = (s, (s + 1) % n);
        if stretches * parts.len() > MOST_PIECES {
            body.pieces.push(
                rings[ka]
                    .iter()
                    .chain(&rings[kb])
                    .map(|&p| corner(p))
                    .collect(),
            );
            continue;
        }
        for part in &parts {
            body.pieces.push(
                part.iter()
                    .map(|&i| corner(rings[ka][i as usize]))
                    .chain(part.iter().map(|&i| corner(rings[kb][i as usize])))
                    .collect(),
            );
        }
    }
    Ok(body)
}

/// `profile` without repeats, mirrored across its Y when `flip`, turned
/// anticlockwise.
fn tidy_profile(profile: &[DVec2], flip: bool) -> Result<Vec<DVec2>, String> {
    let mut out: Vec<DVec2> = Vec::with_capacity(profile.len());
    for &p in profile {
        if !p.is_finite() {
            return Err("its profile has a point that isn't a number".to_owned());
        }
        let p = if flip { DVec2::new(-p.x, p.y) } else { p };
        if out.last().is_none_or(|last| last.distance(p) > 1e-7) {
            out.push(p);
        }
    }
    while out.len() > 1 && out[0].distance(out[out.len() - 1]) <= 1e-7 {
        out.pop();
    }
    let area = signed_area(&out);
    if out.len() < 3 || area.abs() <= 1e-9 {
        return Err("its profile isn't a closed shape".to_owned());
    }
    if area < 0.0 {
        out.reverse();
    }
    Ok(out)
}

/// `path` without points on top of each other (nor, when `closed`, a last
/// point back on the first) or points in line with their neighbours.
fn tidy_path(path: &[DVec3], closed: bool) -> Vec<DVec3> {
    let mut out: Vec<DVec3> = Vec::with_capacity(path.len());
    for &p in path.iter().filter(|p| p.is_finite()) {
        if out.last().is_none_or(|last| last.distance(p) > 1e-6) {
            out.push(p);
        }
    }
    if closed {
        while out.len() > 1 && out[0].distance(out[out.len() - 1]) <= 1e-6 {
            out.pop();
        }
    }
    // Points in line add rings but no shape.
    let mut k = 1;
    while out.len() > 2 && k + 1 < out.len() {
        let (a, b, c) = (out[k - 1], out[k], out[k + 1]);
        if (b - a).normalize().dot((c - b).normalize()) > 1.0 - 1e-12 {
            out.remove(k);
        } else {
            k += 1;
        }
    }
    out
}

/// `path` with each corner bent round an arc of `radius` (smaller where
/// the stretches beside it are too short to fit it).
fn rounded(path: &[DVec3], closed: bool, radius: f64) -> Vec<DVec3> {
    let n = path.len();
    let mut out = Vec::with_capacity(n * 4);
    for k in 0..n {
        let corner = path[k];
        if !closed && (k == 0 || k == n - 1) {
            out.push(corner);
            continue;
        }
        let (prev, next) = (path[(k + n - 1) % n], path[(k + 1) % n]);
        let (d0, d1) = ((corner - prev).normalize(), (next - corner).normalize());
        let turn = d0.dot(d1).clamp(-1.0, 1.0).acos();
        if turn < 1e-3 {
            out.push(corner);
            continue;
        }
        let half = (turn / 2.0).tan();
        let back = (radius * half)
            .min(corner.distance(prev) / 2.0)
            .min(corner.distance(next) / 2.0);
        let r = back / half;
        let start = corner - d0 * back;
        let inward = (d1 - d0 * d0.dot(d1)).normalize();
        let center = start + inward * r;
        let axis = d0.cross(d1).normalize();
        let steps = arc_steps(r, turn).max(2);
        for i in 0..=steps {
            let spin = DQuat::from_axis_angle(axis, turn * i as f64 / steps as f64);
            out.push(center + spin * (start - center));
        }
    }
    tidy_path(&out, closed)
}

/// A curve's Bezier stretches (each its start, two handle ends and end,
/// as `core::spline::bezier_controls` gives them) cut into straight steps
/// within [`TOLERANCE`], each sharp corner and straight stretch kept
/// exactly: the path a Spline gives a sweep.
pub fn flatten(stretches: &[[DVec3; 4]]) -> Vec<DVec3> {
    let mut out = Vec::new();
    for (i, &[a, b, c, d]) in stretches.iter().enumerate() {
        if i == 0 {
            out.push(a);
        }
        let chord = d - a;
        let off_line = |p: DVec3| {
            let along = chord.length();
            if along <= 1e-9 {
                p.distance(a)
            } else {
                chord.cross(p - a).length() / along
            }
        };
        if off_line(b) > 1e-7 || off_line(c) > 1e-7 {
            let bend = (a - 2.0 * b + c).length().max((b - 2.0 * c + d).length());
            let steps = ((0.75 * bend / TOLERANCE).sqrt().ceil() as usize).clamp(2, 64);
            for k in 1..steps {
                let t = k as f64 / steps as f64;
                let u = 1.0 - t;
                out.push(a * u * u * u + b * 3.0 * u * u * t + c * 3.0 * u * t * t + d * t * t * t);
            }
        }
        out.push(d);
    }
    out
}
