//! Cracked pavement: long wandering cracks with broken-out edges, alligator
//! cracking (with a wheel rut, now and then), tar-sealed cracks and a
//! cracked concrete slab with its joints.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3};

use super::canvas::{Canvas, GroundKind, Grounds, Strokes, cells, fbm, smooth, srgb, wander_path};
use super::shapes::{Stone, scatter_stones, stone, stone_palette};
use crate::rng::Rng;

/// How a network of cracks wanders.
pub(super) struct Network {
    /// How many long cracks.
    pub mains: (usize, usize),
    /// Their length, metres.
    pub length: (f32, f32),
    /// How far they bend (radians).
    pub wander: f32,
    /// How jagged they are, metres.
    pub jag: f32,
    /// Their half-width at its widest, metres.
    pub half: (f32, f32),
    /// Branches a metre of crack.
    pub branching: f32,
    /// Branch length, metres.
    pub branch: (f32, f32),
}

/// Fades a path's width to nothing near the picture's edges, so a crack
/// that runs out of the box narrows away rather than stops.
fn fit(canvas: &Canvas, points: &mut [(Vec2, f32)]) {
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let margin = 0.06 + 0.1 * w.min(h).min(3.0) / 3.0;
    for (p, half) in points.iter_mut() {
        let inside = p.x.min(p.y).min(w - p.x).min(h - p.y);
        *half *= smooth(0.0, margin, inside);
    }
}

/// How wide a crack's tip stays, metres: a hairline, not a gap before it
/// stops.
const HAIRLINE: f32 = 0.0007;

/// A crack's half-width along it: swelling and narrowing, thinning to a
/// hairline at its end. Its start is as wide as where it starts: a branch
/// leaves its crack at the width it has there (until 2026-12-24 branches
/// tapered in from nothing, and sealed ones read as loose sticks beside
/// their crack).
fn widths(path: &[(Vec2, f32)], half: f32, seed: u64) -> Vec<(Vec2, f32)> {
    let length = path.last().map_or(1.0, |(_, along)| *along).max(1e-3);
    path.iter()
        .map(|(p, along)| {
            let t = along / length;
            let swell = 0.35 + 0.9 * fbm(along / 0.35, 0.0, 3, seed);
            let end = smooth(1.0, 0.7, t).powf(0.7);
            let tip = HAIRLINE * (1.0 - end) * smooth(1.0, 0.96, t);
            (*p, half * swell * end + tip)
        })
        .collect()
}

/// A network of cracks wandering over the canvas from `starts` (or
/// anywhere, without), into `strokes`; the paths it drew.
pub(super) fn network(
    canvas: &Canvas,
    rng: &mut Rng,
    strokes: &mut Strokes,
    spec: &Network,
    starts: &[(Vec2, f32)],
) -> Vec<Vec<(Vec2, f32)>> {
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let mains = spec.mains.0 + rng.below(spec.mains.1 - spec.mains.0 + 1);
    let mut drawn = Vec::new();
    let mut queue: Vec<(Vec2, f32, f32, f32, u32)> = Vec::new();
    for k in 0..mains {
        let (start, heading) = match starts.get(k) {
            Some(start) => *start,
            None => {
                // From somewhere near the middle, so it crosses the picture.
                let p = Vec2::new(rng.range(0.25, 0.75) * w, rng.range(0.25, 0.75) * h);
                (p, rng.range(0.0, TAU))
            }
        };
        let length = rng.range(spec.length.0, spec.length.1);
        let half = rng.range(spec.half.0, spec.half.1);
        // Each long crack grows both ways from where it started.
        queue.push((start, heading, length * 0.55, half, 0));
        queue.push((
            start,
            heading + std::f32::consts::PI,
            length * 0.45,
            half,
            0,
        ));
    }
    let step = (canvas.mpp * 3.0).max(0.006);
    while let Some((start, heading, length, half, depth)) = queue.pop() {
        let path = wander_path(rng, start, heading, length, spec.wander, spec.jag, step);
        let mut points = widths(&path, half, rng.next());
        fit(canvas, &mut points);
        strokes.add(canvas, &points, 0.12);
        if depth < 2 {
            let branches = (length * spec.branching * rng.range(0.5, 1.5)).round() as usize;
            for _ in 0..branches {
                let at = rng.below(points.len());
                let (p, width_there) = points[at];
                if width_there < half * 0.25 {
                    continue;
                }
                let next = points[(at + 1).min(points.len() - 1)].0;
                let along = (next - p).to_angle();
                let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
                let turn = side * rng.range(0.45, 1.3);
                let length = rng.range(spec.branch.0, spec.branch.1) * (0.6f32).powi(depth as i32);
                queue.push((
                    p,
                    along + turn,
                    length,
                    width_there * rng.range(0.4, 0.8),
                    depth + 1,
                ));
            }
        }
        drawn.push(points);
    }
    drawn
}

/// How broken cracks look.
pub(super) struct CrackLook {
    pub ground: GroundKind,
    /// Metres the broken edges reach out from the crack at most.
    pub spall: f32,
    /// How deep the broken-out chunks are (0 to 1 of the decal's depth).
    pub spall_depth: f32,
    /// The size of the chunks the edges break into, metres.
    pub chunk: f32,
    /// What's down in the crack, linear.
    pub floor: Vec3,
    /// How far grime reaches beside the cracks, metres.
    pub grime: f32,
    /// Broken edges come up lighter (fresh aggregate) by this.
    pub fresh: f32,
}

/// Draws `strokes` as cracks `depth_m` deep at their deepest.
pub(super) fn draw_cracks(
    canvas: &mut Canvas,
    grounds: &Grounds,
    strokes: &Strokes,
    look: &CrackLook,
    depth_m: f32,
) {
    let photo = grounds.get(look.ground);
    let (chunk_edge, chunk_id) = cells(canvas, look.chunk, look.chunk * 0.35);
    let spall_noise = canvas.noise(0.18, 3);
    let grime_noise = canvas.noise(0.3, 4);
    let floor_noise = canvas.noise(0.012, 2);
    let seed = canvas.salt();
    let grime_tint = srgb(28, 25, 22);
    for i in 0..canvas.w * canvas.h {
        let out = strokes.edge(i);
        if out == f32::MAX {
            continue;
        }
        let half = strokes.half[i];
        let d = strokes.dist[i];
        let id = strokes.id[i];
        // The broken edge's reach here: wider where the crack is wide,
        // varying along it, in whole chunks.
        let chunk = chunk_id[i];
        let chunk_hash = (chunk >> 8) as f32 / (1u32 << 24) as f32;
        let along = strokes.along[i];
        let swell = fbm(
            along / 0.3,
            id as f32 * 7.31 + strokes.side[i] * 3.7,
            3,
            seed,
        );
        let reach = look.spall
            * smooth(0.0, 0.006, half)
            * (0.15 + 1.1 * swell * swell)
            * (0.6 + 0.4 * spall_noise[i]);
        let broken = out < reach * (0.45 + 0.9 * chunk_hash);
        let p = canvas.at(i);
        let ground = photo.read(p);
        if d < half {
            // Down in the crack: dark, a little grit, deepest in the middle.
            let t = d / half.max(1e-5);
            let floor = look.floor * (0.6 + 0.8 * floor_noise[i]);
            canvas.paint(i, 1.0, floor, 0.95);
            canvas.dig(i, 1.0 - 0.25 * t * t, depth_m);
            continue;
        }
        if broken {
            // A chunk broken out: sunk by its own amount, its floor rough
            // aggregate, the gaps between chunks deeper still.
            let sunk =
                look.spall_depth * (0.45 + 0.55 * chunk_hash) * (1.0 - 0.4 * out / reach.max(1e-5));
            let gap = smooth(0.004, 0.0005, chunk_edge[i]);
            let sunk = (sunk + gap * 0.25).min(0.95);
            // Broken surfaces down in the shade: darker and dirtier than the
            // road, a chunk of fresh aggregate catching the light here and
            // there.
            let fresh = look.fresh * smooth(0.65, 1.0, chunk_hash) * 3.0;
            let lit = ground.color * (0.55 + 0.2 * chunk_hash + fresh) * (1.0 - 0.6 * gap);
            let shade = 1.0 - 0.5 * sunk;
            canvas.paint(i, 1.0, lit * shade, (ground.rough + 0.05).min(1.0));
            canvas.dig(i, sunk, depth_m);
            canvas.bump[i] -= 0.003 * (floor_noise[i] - 0.5);
            continue;
        }
        // The worn rim, then grime washed in beside it.
        let past = out - reach * (0.45 + 0.9 * chunk_hash).min(1.0);
        let rim = smooth(0.012, 0.0, past.max(0.0)) * smooth(0.0, 0.004, reach);
        if rim > 0.0 {
            let ravelled = ground.color * (1.0 + look.fresh * 0.4);
            canvas.paint(i, rim * 0.5, ravelled, ground.rough);
            canvas.dig(i, 0.03 * rim, depth_m);
        }
        let grime = (-(past.max(0.0)) / (look.grime * (0.3 + grime_noise[i]))).exp()
            * smooth(0.0, 0.003, half);
        canvas.stain(i, grime * 0.55 * (0.4 + 0.6 * grime_noise[i]), grime_tint);
    }
}

/// Grit and broken aggregate lying in and beside cracks.
fn loose_aggregate(
    canvas: &mut Canvas,
    rng: &mut Rng,
    strokes: &Strokes,
    count_a_m2: f32,
    size: (f32, f32),
) {
    let area = canvas.width_m() * canvas.height_m();
    let count = (area * count_a_m2) as usize;
    let near: Vec<f32> = strokes
        .dist
        .iter()
        .zip(&strokes.half)
        .map(|(d, h)| d - h)
        .collect();
    let grid = canvas.grid();
    // Grit in a crack is dirty: darker than loose gravel.
    let palette = stone_palette().map(|color| color * 0.6);
    scatter_stones(canvas, rng, count, size, &palette, false, |p| {
        smooth(0.06, 0.0, grid.read(&near, p, f32::MAX))
    });
}

pub(super) fn asphalt_cracks(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32) {
    let mut rng = Rng::new(canvas.salt(), 1);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let mut strokes = Strokes::new(canvas);
    // One crack, wandering and branching, thinning to hairlines: several
    // crossing read as sticks laid over each other.
    let spec = Network {
        mains: (1, 1),
        length: (2.4, 3.8),
        wander: 0.65,
        jag: 0.002,
        half: (0.016, 0.034),
        branching: 1.8,
        branch: (0.25, 1.1),
    };
    network(canvas, &mut rng, &mut strokes, &spec, &[]);
    // Fine block cracking near the long ones, here and there.
    let (edge, _) = cells(canvas, rng.range(0.16, 0.3), 0.06);
    let patchy = canvas.noise(0.5, 3);
    for i in 0..canvas.w * canvas.h {
        let near = strokes.edge(i);
        let fine = smooth(0.45, 0.05, near) * smooth(0.5, 0.75, patchy[i]);
        if fine > 0.0 && edge[i] < 0.0025 * fine && strokes.dist[i] > strokes.half[i] {
            let t = edge[i] / (0.0025 * fine);
            canvas.paint(i, fine * (1.0 - t), srgb(14, 13, 12), 0.95);
            canvas.dig(i, 0.4 * fine * (1.0 - t), depth_m);
            strokes_mark(&mut strokes, i, 0.0015);
        }
    }
    let look = CrackLook {
        ground: GroundKind::Asphalt,
        spall: 0.06,
        spall_depth: 0.4,
        chunk: 0.028,
        floor: srgb(14, 13, 12),
        grime: 0.035,
        fresh: 0.25,
    };
    draw_cracks(canvas, grounds, &strokes, &look, depth_m);
    loose_aggregate(canvas, &mut rng, &strokes, 60.0, (0.003, 0.012));
}

/// A crack running along a road (the picture's width): down a wheel
/// path, along a joint between lanes or in from an edge, where the
/// asphalt flexes or was laid in two passes. One main crack, nearly
/// straight but wandering a little and stepping now and then, sometimes
/// with a second, finer one beside it overlapping in echelon, short
/// branches off it, narrowing away near the picture's ends so a road's
/// runs of them break and overlap rather than join in one line.
pub(super) fn lengthwise_cracks(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32) {
    let mut rng = Rng::new(canvas.salt(), 3);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let mut strokes = Strokes::new(canvas);
    let middle = h / 2.0 + rng.range(-0.05, 0.05);
    let heading = rng.range(-0.04, 0.04) + if rng.unit() < 0.5 { 0.0 } else { PI };
    let mut starts = vec![(Vec2::new(w * rng.range(0.4, 0.6), middle), heading)];
    // A finer one beside it, overlapping it part of the way.
    if rng.unit() < 0.45 {
        let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
        starts.push((
            Vec2::new(
                w * rng.range(0.25, 0.75),
                middle + side * rng.range(0.08, 0.22),
            ),
            heading + rng.range(-0.05, 0.05),
        ));
    }
    let spec = Network {
        mains: (starts.len(), starts.len()),
        length: (2.6, 3.8),
        wander: 0.07,
        jag: 0.002,
        half: (0.0025, 0.007),
        branching: 0.3,
        branch: (0.1, 0.3),
    };
    network(canvas, &mut rng, &mut strokes, &spec, &starts);
    // Narrowing and widening along it, closed up here and there.
    let gaps = rng.next();
    for i in 0..canvas.w * canvas.h {
        if strokes.id[i] == 0 {
            continue;
        }
        let open = fbm(strokes.along[i] / 0.35, strokes.id[i] as f32 * 5.3, 2, gaps);
        let width = smooth(0.3, 0.5, open);
        if width <= 0.02 {
            strokes.id[i] = 0;
        } else {
            strokes.half[i] *= 0.35 + 0.9 * width;
        }
    }
    // Mostly the asphalt's own darker tone, not black.
    let look = CrackLook {
        ground: GroundKind::Asphalt,
        spall: 0.015,
        spall_depth: 0.2,
        chunk: 0.012,
        floor: srgb(42, 40, 37),
        grime: 0.02,
        fresh: 0.1,
    };
    draw_cracks(canvas, grounds, &strokes, &look, depth_m);
    loose_aggregate(canvas, &mut rng, &strokes, 15.0, (0.002, 0.006));
}

/// Marks pixel `i` as a hairline crack `half` wide where no crack is, so
/// grime and grit find it too.
fn strokes_mark(strokes: &mut Strokes, i: usize, half: f32) {
    if strokes.id[i] == 0 {
        strokes.id[i] = u32::MAX;
        strokes.dist[i] = half * 1.01;
        strokes.half[i] = half;
    }
}

pub(super) fn alligator_cracks(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32) {
    let mut rng = Rng::new(canvas.salt(), 2);
    let photo = grounds.get(GroundKind::Asphalt);
    canvas.lay_grain(photo, 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    // Where it's cracked: a few overlapping blobs, frayed by noise, often
    // drawn out along a wheel path.
    let rut = rng.unit() < 0.55;
    let rut_y = rng.range(0.35, 0.65) * h;
    let rut_half = rng.range(0.25, 0.4);
    let rut_bend = rng.range(-0.25, 0.25);
    let blobs: Vec<(Vec2, Vec2)> = (0..3 + rng.below(4))
        .map(|_| {
            let c = if rut {
                Vec2::new(rng.range(0.2, 0.8) * w, rut_y + rng.range(-0.15, 0.15))
            } else {
                Vec2::new(rng.range(0.3, 0.7) * w, rng.range(0.3, 0.7) * h)
            };
            let r = Vec2::new(rng.range(0.5, 1.0), rng.range(0.4, 0.75));
            (
                c,
                if rut {
                    Vec2::new(r.x * 1.4, r.y * 0.8)
                } else {
                    r
                },
            )
        })
        .collect();
    let fray = canvas.noise(0.25, 4);
    let mut mask = vec![0.0; canvas.w * canvas.h];
    let rut_at = |p: Vec2| {
        let middle = rut_y + rut_bend * ((p.x / w - 0.5) * 2.0).powi(2);
        (p.y - middle) / rut_half
    };
    for (i, m) in mask.iter_mut().enumerate() {
        let p = canvas.at(i);
        let field: f32 = blobs
            .iter()
            .map(|(c, r)| {
                let q = (p - *c) / *r;
                (-q.length_squared() * 1.5).exp()
            })
            .sum();
        let inside = p.x.min(p.y).min(w - p.x).min(h - p.y);
        *m = smooth(0.35, 0.7, field + (fray[i] - 0.5) * 0.6) * smooth(0.02, 0.25, inside);
    }
    // The rut: worn lower and smoother where the wheels run.
    if rut {
        let polish = canvas.noise_along(0.4, 3, 4.0, 0.0);
        for i in 0..canvas.w * canvas.h {
            let p = canvas.at(i);
            let across = rut_at(p);
            let fade = smooth(0.0, 0.4, p.x.min(w - p.x));
            let low = (-across * across * 2.0).exp() * fade;
            if low > 0.02 {
                let ground = photo.read(p);
                canvas.paint(i, low * 0.55, ground.color * (0.75 + 0.2 * polish[i]), 0.55);
                canvas.dig(i, 0.22 * low, depth_m);
            }
        }
    }
    let cell = rng.range(0.11, 0.2);
    let (edge, ids) = cells(canvas, cell, cell * 0.3);
    let width_noise = canvas.noise(0.2, 3);
    let lost_seed = rng.next();
    let mut strokes = Strokes::new(canvas);
    for i in 0..canvas.w * canvas.h {
        let m = mask[i];
        if m <= 0.0 {
            continue;
        }
        // Thin: the cells still lie flat and tight, not loose stones.
        let half = (0.001 + 0.0045 * width_noise[i]) * m;
        if edge[i] < half + 0.12 {
            strokes.id[i] = 1;
            strokes.dist[i] = edge[i];
            strokes.half[i] = half;
        }
        strokes.along[i] = (ids[i] % 997) as f32 * 0.37;
    }
    let look = CrackLook {
        ground: GroundKind::Asphalt,
        spall: 0.012,
        spall_depth: 0.2,
        chunk: 0.012,
        floor: srgb(13, 12, 11),
        grime: 0.02,
        fresh: 0.2,
    };
    draw_cracks(canvas, grounds, &strokes, &look, depth_m);
    // Where it's worst, whole cells have come out: the gravel base shows.
    let base = grounds.get(GroundKind::Gravel);
    for i in 0..canvas.w * canvas.h {
        let m = mask[i];
        let id = ids[i];
        let chance =
            ((id >> 8) as f32 / (1u32 << 24) as f32 + (lost_seed % 97) as f32 / 97.0).fract();
        if m > 0.75 && chance < 0.22 * (m - 0.75) * 4.0 {
            let p = canvas.at(i);
            let floor = base.read(p * 1.6);
            let wall = smooth(0.0, 0.012, edge[i]);
            let grey = Vec3::splat(floor.color.dot(Vec3::splat(1.0 / 3.0)));
            canvas.paint(
                i,
                1.0,
                grey.lerp(floor.color, 0.3) * (0.09 + 0.14 * wall),
                0.9,
            );
            canvas.dig(i, 0.55 + 0.1 * floor.height, depth_m);
            canvas.detail[i] = floor.lean;
        }
    }
    loose_aggregate(canvas, &mut rng, &strokes, 50.0, (0.003, 0.014));
}

pub(super) fn sealed_cracks(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32) {
    let mut rng = Rng::new(canvas.salt(), 3);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let mut cracks = Strokes::new(canvas);
    // One crack, wandering and branching (see `asphalt_cracks`).
    let spec = Network {
        mains: (1, 1),
        length: (2.4, 3.8),
        wander: 0.65,
        jag: 0.0015,
        half: (0.003, 0.006),
        branching: 1.4,
        branch: (0.3, 1.0),
    };
    let paths = network(canvas, &mut rng, &mut cracks, &spec, &[]);
    // The sealer laid over the crack: a wobbly band a few centimetres
    // wide, squeegeed out thin at its edges, as wide as the crack is (one
    // band, narrowing along its branches, not a band of its own on each).
    let mut seal = Strokes::new(canvas);
    let wide = rng.range(0.018, 0.03);
    let widest = paths
        .iter()
        .flatten()
        .fold(1e-4f32, |m, (_, half)| m.max(*half));
    for path in &paths {
        let seed = rng.next();
        let points: Vec<(Vec2, f32)> = path
            .iter()
            .enumerate()
            .map(|(k, (p, half))| {
                let wobble = 0.75 + 0.5 * fbm(k as f32 * 0.05, 0.0, 3, seed);
                (*p, wide * wobble * smooth(0.0, 0.6, half / widest).sqrt())
            })
            .collect();
        seal.add(canvas, &points, 0.03);
    }
    let reopened = canvas.noise(0.35, 3);
    let dust = canvas.noise(0.2, 4);
    let edge_noise = canvas.noise(0.02, 3);
    let blobs = canvas.salt();
    for i in 0..canvas.w * canvas.h {
        let out = seal.edge(i) + (edge_noise[i] - 0.5) * 0.012;
        if out == f32::MAX || out > 0.03 {
            continue;
        }
        let half = seal.half[i];
        if half <= 0.0 {
            continue;
        }
        if out < 0.0 {
            // On the sealer: black, glossy where fresh, greyed with dust.
            let thick = smooth(0.0, -0.012, out);
            let dusty = smooth(0.4, 0.9, dust[i]);
            let color = srgb(12, 12, 13).lerp(srgb(52, 50, 48), dusty * 0.6);
            canvas.paint(i, smooth(0.0, -0.002, out), color, 0.22 + 0.45 * dusty);
            let lump = Canvas::noise_at(blobs, canvas.at(i), 0.015, 2);
            // A real band of tar, a couple of millimetres proud of the road.
            let proud = (0.0012 + 0.0016 * lump) * thick;
            canvas.raise(i, proud);
            super::repairs::lift(canvas, i, proud);
            // Here and there the crack has opened again through it.
            let crack = cracks.edge(i);
            if crack < 0.0 && reopened[i] > 0.68 {
                let open = smooth(0.68, 0.8, reopened[i]);
                canvas.paint(i, open, srgb(8, 8, 8), 0.95);
                canvas.dig(i, 0.9 * open, depth_m);
            }
        } else {
            // Its thin, smeared edge.
            canvas.stain(i, 0.35 * smooth(0.03, 0.0, out), srgb(20, 20, 20));
        }
    }
}

pub(super) fn concrete_cracks(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32) {
    let mut rng = Rng::new(canvas.salt(), 4);
    let photo = grounds.get(GroundKind::Concrete);
    canvas.lay_grain(photo, 0.7);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    // The slab's joints: one straight across, or two crossing.
    let mut joints = Strokes::new(canvas);
    let crossing = rng.unit() < 0.5;
    let tilt = rng.range(-0.06, 0.06);
    let along_x = rng.unit() < 0.5;
    let at = rng.range(0.3, 0.7);
    let mut joint_lines = Vec::new();
    let mut line = |from: Vec2, to: Vec2| {
        let points: Vec<(Vec2, f32)> = (0..=60)
            .map(|k| (from.lerp(to, k as f32 / 60.0), 0.005))
            .collect();
        joint_lines.push((from, to));
        points
    };
    let first = if along_x {
        line(
            Vec2::new(-0.1, at * h - tilt),
            Vec2::new(w + 0.1, at * h + tilt),
        )
    } else {
        line(
            Vec2::new(at * w - tilt, -0.1),
            Vec2::new(at * w + tilt, h + 0.1),
        )
    };
    joints.add(canvas, &first, 0.1);
    if crossing {
        let other = rng.range(0.3, 0.7);
        let second = if along_x {
            line(
                Vec2::new(other * w + tilt, -0.1),
                Vec2::new(other * w - tilt, h + 0.1),
            )
        } else {
            line(
                Vec2::new(-0.1, other * h + tilt),
                Vec2::new(w + 0.1, other * h - tilt),
            )
        };
        joints.add(canvas, &second, 0.1);
    }
    // Cracks start off the joints and wander across the slab.
    let mut cracks = Strokes::new(canvas);
    let mut starts = Vec::new();
    for _ in 0..1 + rng.below(3) {
        let (from, to) = joint_lines[rng.below(joint_lines.len())];
        let p = from.lerp(to, rng.range(0.2, 0.8));
        let direction = (to - from).to_angle();
        let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
        starts.push((
            p,
            direction + side * rng.range(FRAC_PI_2 - 0.6, FRAC_PI_2 + 0.6),
        ));
    }
    let spec = Network {
        mains: (starts.len(), starts.len() + 1),
        length: (1.6, 3.4),
        wander: 0.55,
        jag: 0.003,
        half: (0.002, 0.006),
        branching: 1.1,
        branch: (0.2, 0.9),
    };
    network(canvas, &mut rng, &mut cracks, &spec, &starts);
    // A corner broken off where the joints cross, or at a joint's end.
    if crossing || rng.unit() < 0.5 {
        let (from, to) = joint_lines[0];
        let corner = if crossing {
            let (a, b) = joint_lines[1];
            intersection(from, to, a, b).unwrap_or((from + to) / 2.0)
        } else {
            from.lerp(to, rng.range(0.3, 0.7))
        };
        let radius = rng.range(0.25, 0.5);
        let start = rng.range(0.0, TAU);
        let points: Vec<(Vec2, f32)> = (0..=40)
            .map(|k| {
                let a = start + k as f32 / 40.0 * rng.range(1.2, 1.8);
                let r = radius * (1.0 + 0.15 * (a * 5.0).sin());
                (corner + Vec2::new(a.cos(), a.sin()) * r, 0.004)
            })
            .collect();
        cracks.add(canvas, &points, 0.1);
    }
    let look = CrackLook {
        ground: GroundKind::Concrete,
        spall: 0.03,
        spall_depth: 0.3,
        chunk: 0.02,
        floor: srgb(20, 19, 18),
        grime: 0.025,
        fresh: 0.05,
    };
    draw_cracks(canvas, grounds, &cracks, &look, depth_m);
    // The joints: a clean groove, sealed black or full of grit, its edges
    // chipped.
    let sealed = rng.unit() < 0.5;
    let joint_look = CrackLook {
        ground: GroundKind::Concrete,
        spall: 0.04,
        spall_depth: 0.4,
        chunk: 0.03,
        floor: if sealed {
            srgb(16, 16, 17)
        } else {
            srgb(60, 54, 46)
        },
        grime: 0.04,
        fresh: 0.1,
    };
    draw_cracks(canvas, grounds, &joints, &joint_look, depth_m);
    if sealed {
        for i in 0..canvas.w * canvas.h {
            if joints.edge(i) < 0.0 {
                canvas.rough[i] = 0.4;
                canvas.sink[i] = canvas.sink[i].min(0.35);
                canvas.bump[i] = canvas.bump[i].max(-0.35 * depth_m);
            }
        }
    }
    // Stains on the slab: damp and rust.
    let damp = canvas.noise(0.6, 4);
    for (i, value) in damp.iter().enumerate() {
        canvas.stain(i, 0.25 * smooth(0.7, 0.95, *value), srgb(60, 56, 50));
    }
    // Broken bits beside the corner break and the cracks.
    let mut chips = Rng::new(rng.next(), 5);
    let near: Vec<f32> = (0..canvas.w * canvas.h)
        .map(|i| cracks.edge(i).min(joints.edge(i)))
        .collect();
    let grid = canvas.grid();
    let palette = [
        srgb(170, 168, 160),
        srgb(140, 138, 132),
        srgb(120, 118, 112),
    ];
    scatter_stones(canvas, &mut chips, 80, (0.004, 0.02), &palette, true, |p| {
        smooth(0.05, 0.0, grid.read(&near, p, f32::MAX))
    });
}

/// Where two lines cross, if they do.
fn intersection(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<Vec2> {
    let (r, s) = (b - a, d - c);
    let denominator = r.perp_dot(s);
    if denominator.abs() < 1e-6 {
        return None;
    }
    let t = (c - a).perp_dot(s) / denominator;
    Some(a + r * t)
}

/// One broken chunk of pavement, `size` metres across, at `centre`: for
/// a pothole's floor and its edges.
pub(super) fn chunk(canvas: &mut Canvas, rng: &mut Rng, centre: Vec2, size: f32, color: Vec3) {
    let s = Stone {
        centre,
        radius: size / 2.0,
        angle: rng.range(0.0, TAU),
        stretch: rng.range(1.0, 1.6),
        height: size * rng.range(0.25, 0.45),
        color,
        rough: 0.85,
        flat: true,
        shadow: 0.6,
    };
    stone(canvas, rng, &s);
}
