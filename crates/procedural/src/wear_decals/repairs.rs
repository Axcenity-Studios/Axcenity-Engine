//! Holes and repairs: an open pothole, a tar-sealed patch, a cold patch
//! and a saw-cut utility trench filled with concrete.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use super::bank::PATCH_SINK;
use super::canvas::{Canvas, GroundKind, Grounds, Strokes, cells, fbm, smooth, srgb};
use super::cracks::{CrackLook, Network, chunk, draw_cracks, network};
use super::shapes::{Outline, scatter_stones, stone_palette};
use crate::rng::Rng;

/// Lifts pixel `i` of the repair's real mesh (`canvas.heap`, made on
/// first use) to `metres` above the road, if it's lower.
pub(super) fn lift(canvas: &mut Canvas, i: usize, metres: f32) {
    if canvas.heap.is_empty() {
        canvas.heap = vec![0.0; canvas.w * canvas.h];
    }
    // The heap counts from its edges' depth under the road.
    let heap = metres.max(0.0) + PATCH_SINK;
    if heap > canvas.heap[i] {
        canvas.heap[i] = heap;
    }
}

/// A ragged blob round `centre`, `radii` metres: for each pixel, how far
/// out it is as a share of the edge there (1 at the edge).
fn blob(canvas: &Canvas, rng: &mut Rng, centre: Vec2, radii: Vec2, rough: f32) -> Vec<f32> {
    let outline = Outline::new(rng, rough);
    let seed = rng.next();
    let turn = rng.range(0.0, TAU);
    let (sin, cos) = turn.sin_cos();
    (0..canvas.w * canvas.h)
        .map(|i| {
            let p = canvas.at(i) - centre;
            let local = Vec2::new(p.x * cos + p.y * sin, -p.x * sin + p.y * cos);
            let q = local / radii;
            let frayed = 1.0 + 0.12 * (fbm(p.x / 0.05, p.y / 0.05, 3, seed) - 0.5);
            q.length() / (outline.at(q.y.atan2(q.x)) * frayed)
        })
        .collect()
}

pub(super) fn open_pothole(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32) {
    let mut rng = Rng::new(canvas.salt(), 10);
    let asphalt = grounds.get(GroundKind::Asphalt);
    let gravel = grounds.get(GroundKind::Gravel);
    let mud = grounds.get(GroundKind::Mud);
    canvas.lay_grain(asphalt, 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let centre = Vec2::new(w * rng.range(0.45, 0.55), h * rng.range(0.45, 0.55));
    let size = rng.range(0.75, 1.0);
    let radii = Vec2::new(w * 0.33 * size, h * 0.32 * size);
    let hole = blob(canvas, &mut rng, centre, radii, 0.3);
    let (chunk_edge, chunk_id) = cells(canvas, 0.05, 0.02);
    let floor_noise = canvas.noise(0.12, 4);
    let wet = rng.unit() < 0.65;
    let level = rng.range(0.82, 0.9);
    let ring_cells = cells(canvas, rng.range(0.08, 0.14), 0.03).0;
    for i in 0..canvas.w * canvas.h {
        let t = hole[i];
        let p = canvas.at(i);
        let ground = asphalt.read(p);
        let chunk_hash = (chunk_id[i] >> 8) as f32 / (1u32 << 24) as f32;
        // Its edge breaks away in chunks, so the wall isn't a smooth line.
        let wall_at = 1.0 - 0.1 * chunk_hash;
        if t < wall_at {
            // The wall slopes in over a fifth of the way, so it's broken
            // rather than sheer (and parallax at a low angle doesn't
            // smear it).
            let depth_in = smooth(wall_at, wall_at - 0.22, t);
            let base = gravel.read(p * 1.3);
            let floor = 0.78 + 0.2 * floor_noise[i] + 0.06 * (base.height - 0.5);
            let sunk = floor * depth_in;
            // The asphalt's broken layer in the wall, then the base below.
            let layer = smooth(0.4, 0.2, sunk);
            let shade = 0.45 + 0.55 * smooth(wall_at - 0.05, wall_at - 0.35, t);
            let dirt = base.color.lerp(mud.read(p).color, 0.5);
            let grey = Vec3::splat(dirt.dot(Vec3::splat(1.0 / 3.0)));
            let mut color = grey.lerp(dirt, 0.5) * 0.5 * shade;
            color = color.lerp(ground.color * 0.55, layer);
            canvas.paint(i, 1.0, color, 0.9);
            canvas.dig(i, sunk, depth_m);
            canvas.detail[i] = base.lean * (1.0 - layer);
            if wet && sunk > level {
                // A puddle: flat, dark and mirror-smooth, the floor faint
                // under it.
                let deep = smooth(level, level + 0.06, sunk);
                let water = color * (1.0 - 0.7 * deep) * 0.6 + srgb(6, 7, 8) * deep;
                canvas.color[i] = water;
                canvas.rough[i] = 0.04;
                canvas.sink[i] = level;
                canvas.bump[i] = -level * depth_m;
                canvas.detail[i] = Vec2::ZERO;
            }
        } else if t < 1.0 + 0.5 {
            // Round it, the asphalt crazed into small blocks, breaking up.
            let ring = smooth(1.5, 1.05, t);
            let crack = ring_cells[i] < 0.002 + 0.003 * ring;
            let broken = t < 1.0 + 0.12 && chunk_hash < 0.5 && chunk_edge[i] > 0.002;
            if broken {
                canvas.paint(i, 1.0, ground.color * 0.8, ground.rough);
                canvas.dig(i, 0.18 + 0.1 * chunk_hash, depth_m);
            } else if crack {
                canvas.paint(i, ring, srgb(12, 11, 10), 0.95);
                canvas.dig(i, 0.2 * ring, depth_m);
            }
            canvas.stain(i, 0.35 * ring * ring, srgb(34, 30, 26));
        }
    }
    // Broken chunks in it and kicked out round it, loose gravel spilled.
    let chunks = 6 + rng.below(10);
    for _ in 0..chunks {
        let a = rng.range(0.0, TAU);
        let r = rng.range(0.0, 1.25);
        let at = centre + Vec2::new(a.cos() * radii.x, a.sin() * radii.y) * r;
        let size = rng.range(0.04, 0.16) * if r > 1.0 { 0.5 } else { 1.0 };
        let color = asphalt.read(at).color * rng.range(0.45, 0.7);
        chunk(canvas, &mut rng, at, size, color);
    }
    // Loose grit, as dark as the broken asphalt it came from (light
    // pebbles read as bright specks round the rim).
    let palette: Vec<Vec3> = stone_palette().iter().map(|c| *c * 0.5).collect();
    let grid = canvas.grid();
    scatter_stones(
        canvas,
        &mut rng,
        150,
        (0.004, 0.016),
        &palette,
        false,
        |p| {
            let t = grid.read(&hole, p, 9.0);
            smooth(1.7, 1.0, t) * if t < 0.8 { 0.5 } else { 1.0 }
        },
    );
    // A few cracks running away from it.
    let mut strokes = Strokes::new(canvas);
    let starts: Vec<(Vec2, f32)> = (0..2 + rng.below(3))
        .map(|_| {
            let a = rng.range(0.0, TAU);
            (centre + Vec2::new(a.cos() * radii.x, a.sin() * radii.y), a)
        })
        .collect();
    let spec = Network {
        mains: (starts.len(), starts.len()),
        length: (0.4, 0.9),
        wander: 0.5,
        jag: 0.0015,
        half: (0.003, 0.007),
        branching: 1.5,
        branch: (0.1, 0.3),
    };
    network(canvas, &mut rng, &mut strokes, &spec, &starts);
    let look = CrackLook {
        ground: GroundKind::Asphalt,
        spall: 0.03,
        spall_depth: 0.25,
        chunk: 0.02,
        floor: srgb(14, 13, 12),
        grime: 0.02,
        fresh: 0.2,
    };
    for i in 0..canvas.w * canvas.h {
        if hole[i] < 1.0 {
            strokes.id[i] = 0;
        }
    }
    draw_cracks(canvas, grounds, &strokes, &look, depth_m);
}

pub(super) fn sealed_patch(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32) {
    let mut rng = Rng::new(canvas.salt(), 11);
    let asphalt = grounds.get(GroundKind::Asphalt);
    canvas.lay_grain(asphalt, 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let centre = Vec2::new(w * rng.range(0.45, 0.55), h * rng.range(0.45, 0.55));
    let radii = Vec2::new(w * rng.range(0.28, 0.36), h * rng.range(0.26, 0.34));
    // Saw-cut square, or the hole's own ragged shape.
    let squared = rng.unit() < 0.45;
    let patch: Vec<f32> = if squared {
        let turn = rng.range(-0.15, 0.15);
        let (sin, cos) = turn.sin_cos();
        (0..canvas.w * canvas.h)
            .map(|i| {
                let p = canvas.at(i) - centre;
                let q = Vec2::new(p.x * cos + p.y * sin, -p.x * sin + p.y * cos) / radii;
                (q.x.abs().powi(8) + q.y.abs().powi(8)).powf(1.0 / 8.0)
            })
            .collect()
    } else {
        blob(canvas, &mut rng, centre, radii, 0.22)
    };
    let settle = rng.range(0.1, 0.3);
    // Hot mix rolled in a little proud of the road, its edge a real step.
    let proud = rng.range(0.003, 0.006);
    let offset = Vec2::new(rng.range(0.0, 2.0), rng.range(0.0, 2.0));
    let wear = canvas.noise(0.25, 4);
    let lumps = canvas.noise(0.03, 3);
    let seal_noise = canvas.noise(0.04, 3);
    let seal_half = rng.range(0.009, 0.018) / radii.min_element();
    for i in 0..canvas.w * canvas.h {
        let t = patch[i];
        let p = canvas.at(i);
        let edge = (t - 1.0) + (seal_noise[i] - 0.5) * 0.04;
        if t < 1.0 {
            // Newer asphalt: darker, its own finer grain, standing proud
            // of the road, dished a little in the middle as it settled.
            let fill = asphalt.read(p * 1.4 + offset);
            let dish = settle * (1.0 - t * t);
            let color = fill.color * (0.55 + 0.25 * wear[i]);
            canvas.paint(i, 1.0, color, 0.75);
            let height = proud * (1.0 - 0.5 * dish) + 0.001 * (lumps[i] - 0.5);
            lift(canvas, i, height);
            canvas.raise(i, height);
            canvas.detail[i] = fill.lean * 0.8;
        }
        if edge.abs() < seal_half {
            // The tar sealing its edge, smeared out each side.
            let core = 1.0 - edge.abs() / seal_half;
            let color = srgb(14, 14, 15).lerp(srgb(52, 50, 48), smooth(0.5, 0.95, wear[i]) * 0.7);
            canvas.paint(i, 0.9 * smooth(0.0, 0.25, core), color, 0.2 + 0.4 * wear[i]);
            // Smeared over the step: on the patch, and thin on the road.
            let under = if edge < 0.0 { proud } else { 0.0 };
            let tar = under.max(proud * smooth(seal_half, 0.0, edge)) + 0.0015 * core.sqrt();
            lift(canvas, i, tar);
            canvas.raise(i, tar);
            canvas.sink[i] *= 1.0 - core;
        } else if edge > 0.0 && edge < seal_half * 3.0 {
            canvas.stain(
                i,
                0.3 * smooth(seal_half * 3.0, seal_half, edge),
                srgb(26, 24, 22),
            );
        }
    }
    // Hairline cracks in the old asphalt round it.
    let mut strokes = Strokes::new(canvas);
    let starts: Vec<(Vec2, f32)> = (0..1 + rng.below(3))
        .map(|_| {
            let a = rng.range(0.0, TAU);
            (
                centre + Vec2::new(a.cos() * radii.x, a.sin() * radii.y) * 1.08,
                a,
            )
        })
        .collect();
    let spec = Network {
        mains: (starts.len(), starts.len()),
        length: (0.3, 0.8),
        wander: 0.5,
        jag: 0.001,
        half: (0.002, 0.005),
        branching: 1.0,
        branch: (0.1, 0.3),
    };
    network(canvas, &mut rng, &mut strokes, &spec, &starts);
    for i in 0..canvas.w * canvas.h {
        if patch[i] < 1.0 + seal_half {
            strokes.id[i] = 0;
        }
    }
    let look = CrackLook {
        ground: GroundKind::Asphalt,
        spall: 0.02,
        spall_depth: 0.2,
        chunk: 0.02,
        floor: srgb(14, 13, 12),
        grime: 0.02,
        fresh: 0.2,
    };
    draw_cracks(canvas, grounds, &strokes, &look, depth_m);
}

pub(super) fn cold_patch(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32) {
    let mut rng = Rng::new(canvas.salt(), 12);
    let asphalt = grounds.get(GroundKind::Asphalt);
    canvas.lay_grain(asphalt, 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let centre = Vec2::new(w * rng.range(0.45, 0.55), h * rng.range(0.45, 0.55));
    let radii = Vec2::new(w * rng.range(0.28, 0.36), h * rng.range(0.27, 0.35));
    let patch = blob(canvas, &mut rng, centre, radii, 0.35);
    let lumps = canvas.noise(0.06, 4);
    let fine = canvas.noise(0.012, 2);
    // Where wheels have pressed it flat.
    let track_y = h * rng.range(0.3, 0.7);
    let pits = canvas.noise(0.08, 3);
    let offset = Vec2::new(rng.range(0.0, 2.0), rng.range(0.0, 2.0));
    for i in 0..canvas.w * canvas.h {
        let t = patch[i] + (fine[i] - 0.5) * 0.08;
        if t >= 1.0 {
            continue;
        }
        let p = canvas.at(i);
        let fill = asphalt.read(p * 2.2 + offset);
        let pressed = (-((p.y - track_y) / 0.18).powi(2)).exp();
        let mound = smooth(1.0, 0.6, t);
        let rise = (0.004 + 0.012 * lumps[i] * (1.0 - 0.7 * pressed)) * mound;
        let color = fill.color * (0.35 + 0.25 * fine[i]) * (1.0 + 0.2 * pressed);
        canvas.paint(i, smooth(1.0, 0.95, t), color, 0.65 - 0.25 * pressed);
        canvas.raise(i, rise);
        // Its lumps stand up off the road for real, a crumbling edge.
        let out = if pits[i] > 0.86 && t < 0.85 {
            1.0 - 0.8 * smooth(0.86, 0.92, pits[i])
        } else {
            1.0
        };
        lift(canvas, i, rise * out);
        canvas.detail[i] = fill.lean * 1.2;
        // Bits of it have come out, here and there.
        if pits[i] > 0.86 && t < 0.85 {
            let open = smooth(0.86, 0.92, pits[i]);
            canvas.paint(i, open, srgb(30, 28, 24), 0.9);
            canvas.dig(i, 0.6 * open, depth_m);
        }
    }
    // Crumbs of it scattered round its edge.
    let dark = [srgb(26, 25, 24), srgb(34, 32, 30), srgb(20, 20, 20)];
    let grid = canvas.grid();
    let count = 300 + rng.below(300);
    scatter_stones(canvas, &mut rng, count, (0.004, 0.025), &dark, false, |p| {
        smooth(1.5, 1.0, grid.read(&patch, p, 9.0))
    });
}

pub(super) fn trench_patch(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32) {
    let mut rng = Rng::new(canvas.salt(), 13);
    let asphalt = grounds.get(GroundKind::Asphalt);
    let concrete = grounds.get(GroundKind::Concrete);
    canvas.lay_grain(asphalt, 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let centre =
        Vec2::new(w / 2.0, h / 2.0) + Vec2::new(rng.range(-0.1, 0.1), rng.range(-0.05, 0.05));
    // Room left round it in its picture for the road's cracks out of it.
    let half = Vec2::new(w * rng.range(0.33, 0.4), h * rng.range(0.2, 0.28));
    let turn = rng.range(-0.04, 0.04);
    let (sin, cos) = turn.sin_cos();
    let local = |p: Vec2| {
        let p = p - centre;
        Vec2::new(p.x * cos + p.y * sin, -p.x * sin + p.y * cos)
    };
    // Where the saw ran on past each corner.
    let overcut: [f32; 4] = std::array::from_fn(|_| rng.range(0.03, 0.15));
    let settle = rng.range(0.15, 0.35);
    // The concrete fill stands a few millimetres proud of the sawn edge.
    let proud = rng.range(0.003, 0.008);
    let wear = canvas.noise(0.3, 4);
    let stains = canvas.noise(0.5, 3);
    let edge_noise = canvas.noise(0.02, 3);
    // Traffic's grime streaked across it, the way the wheels run.
    let grime = canvas.noise_along(0.25, 4, 4.0, turn + std::f32::consts::FRAC_PI_2);
    // Most are filled with hot mix, darker and finer than the worn road
    // round it; the rest with concrete. Its own stream, so the rest of a
    // look is drawn as before.
    let mut fill_rng = Rng::new(canvas.salt(), 14);
    let hot_mix = fill_rng.unit() < 0.75;
    let fill_offset = Vec2::new(fill_rng.range(0.0, 2.0), fill_rng.range(0.0, 2.0));
    // Hot mix is always sealed, half the concrete ones: a band of tar over
    // each saw cut.
    let sealed = rng.unit() < 0.5 || hot_mix;
    let tar_half = if sealed { rng.range(0.02, 0.035) } else { 0.0 };
    for i in 0..canvas.w * canvas.h {
        let p = canvas.at(i);
        let q = local(p);
        let inside = (half.x - q.x.abs()).min(half.y - q.y.abs());
        // The saw cuts: thin straight grooves round it, running on.
        let along_x = (q.y.abs() - half.y).abs() < 0.002
            && q.x.abs() < half.x + overcut[if q.x > 0.0 { 0 } else { 1 }];
        let along_y = (q.x.abs() - half.x).abs() < 0.002
            && q.y.abs() < half.y + overcut[if q.y > 0.0 { 2 } else { 3 }];
        if inside > 0.0 {
            let dirty = (1.0 - 0.3 * smooth(0.5, 0.9, stains[i]))
                * (1.0 - 0.3 * smooth(0.4, 0.85, grime[i]));
            let (fill, color) = if hot_mix {
                // Newer asphalt: darker than the road, its own finer grain,
                // dusted grey where the wheels run over it.
                let fill = asphalt.read(p * 1.4 + fill_offset);
                let dust = 1.0 + 0.25 * smooth(0.5, 0.9, grime[i]);
                (fill, fill.color * (0.45 + 0.2 * wear[i]) * dust)
            } else {
                // Old concrete in a road goes grey with dirt and rubber:
                // about as light as worn asphalt, not a sidewalk's white.
                let fill = concrete.read(p * 0.8);
                let grey = Vec3::splat(fill.color.dot(Vec3::splat(1.0 / 3.0)));
                (
                    fill,
                    fill.color.lerp(grey, 0.4) * (0.2 + 0.08 * wear[i]) * dirty,
                )
            };
            canvas.paint(i, 1.0, color, fill.rough.max(0.7));
            // Proud of the road, settled a little lower in its middle; its
            // sawn edge a sharp step (a few millimetres in).
            let mut height = proud
                * (1.0 - 0.4 * settle * smooth(0.0, half.y, inside))
                * smooth(0.0, 0.004, inside);
            canvas.detail[i] = fill.lean;
            // Its edge chipped in a few places: a shadowed break in the
            // picture, the mesh's lip left whole (a notch cut in it showed
            // the picture stretched down its side as pale tabs).
            if inside < 0.015 && edge_noise[i] > 0.7 {
                let chip = smooth(0.7, 0.8, edge_noise[i]);
                canvas.paint(i, chip, color * 0.75, 0.9);
                canvas.dig(i, (settle + 0.25) * chip, depth_m);
                height *= 1.0 - 0.15 * chip;
            }
            lift(canvas, i, height);
            canvas.raise(i, height);
        }
        let from_cut = inside.abs();
        if tar_half > 0.0 && from_cut < tar_half {
            // The tar band: shiny where new, grey and dusty where worn.
            let core = 1.0 - from_cut / tar_half;
            let ragged = tar_half * (0.7 + 0.6 * edge_noise[i]);
            if from_cut < ragged {
                let color =
                    srgb(14, 14, 15).lerp(srgb(50, 48, 46), smooth(0.4, 0.9, wear[i]) * 0.7);
                canvas.paint(i, 0.9, color, 0.25 + 0.4 * wear[i]);
                // Over the step, on the fill and thin on the road.
                let under = if inside > 0.0 { proud } else { 0.0 };
                let tar = under.max(proud * smooth(ragged, 0.0, from_cut)) + 0.0015 * core.sqrt();
                lift(canvas, i, tar);
                canvas.raise(i, tar);
                canvas.sink[i] *= 1.0 - core;
            }
        } else if along_x || along_y {
            canvas.paint(i, 0.9, srgb(18, 17, 16), 0.95);
            canvas.dig(i, 0.7, depth_m);
        } else if inside > -0.04 && inside < 0.0 {
            canvas.stain(i, 0.3 * smooth(-0.04, 0.0, inside), srgb(30, 28, 26));
        }
    }
    // Its own cracks, across it.
    let mut strokes = Strokes::new(canvas);
    let starts: Vec<(Vec2, f32)> = (0..1 + rng.below(3))
        .map(|_| {
            let x = rng.range(-0.8, 0.8) * half.x;
            let p = centre + Vec2::new(x * cos, x * sin);
            (p, turn + std::f32::consts::FRAC_PI_2 + rng.range(-0.4, 0.4))
        })
        .collect();
    let spec = Network {
        mains: (starts.len(), starts.len()),
        length: (half.y * 1.6, half.y * 2.2),
        wander: 0.4,
        jag: 0.002,
        half: (0.002, 0.004),
        branching: 0.8,
        branch: (0.05, 0.2),
    };
    network(canvas, &mut rng, &mut strokes, &spec, &starts);
    for i in 0..canvas.w * canvas.h {
        let q = local(canvas.at(i));
        if (half.x - q.x.abs()).min(half.y - q.y.abs()) < 0.01 {
            strokes.id[i] = 0;
        }
    }
    // Hot mix's cracks are narrow and dark: its broken edges show its own
    // darker grain, not the pale stone of broken concrete.
    let look = if hot_mix {
        CrackLook {
            ground: GroundKind::Asphalt,
            spall: 0.006,
            spall_depth: 0.2,
            chunk: 0.012,
            floor: srgb(12, 11, 10),
            grime: 0.015,
            fresh: 0.0,
        }
    } else {
        CrackLook {
            ground: GroundKind::Concrete,
            spall: 0.015,
            spall_depth: 0.2,
            chunk: 0.015,
            floor: srgb(22, 21, 20),
            grime: 0.02,
            fresh: 0.1,
        }
    };
    draw_cracks(canvas, grounds, &strokes, &look, depth_m);
    // The road cracks out from the cut's corners, where it was weakened
    // (each crack grows both ways: the half over the fill is left out).
    let mut corners = Strokes::new(canvas);
    let corner = |sx: f32, sy: f32| {
        let q = Vec2::new(sx * half.x, sy * half.y);
        centre + Vec2::new(q.x * cos - q.y * sin, q.x * sin + q.y * cos)
    };
    let mut starts = Vec::new();
    for (sx, sy) in [(1.0f32, 1.0f32), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        if fill_rng.unit() < 0.8 {
            let heading = sy.atan2(sx) + turn + fill_rng.range(-0.35, 0.35);
            starts.push((corner(sx, sy), heading));
        }
    }
    if starts.is_empty() {
        starts.push((corner(1.0, 1.0), turn + 0.8));
    }
    // And a few out of its long sides.
    for sy in [1.0f32, -1.0] {
        for _ in 0..fill_rng.below(3) {
            let sx = fill_rng.range(-0.7, 0.7);
            let heading = sy * std::f32::consts::FRAC_PI_2 + turn + fill_rng.range(-0.4, 0.4);
            starts.push((corner(sx, sy), heading));
        }
    }
    let spec = Network {
        mains: (starts.len(), starts.len()),
        length: (0.4, 0.9),
        wander: 0.5,
        jag: 0.003,
        half: (0.002, 0.0035),
        branching: 0.8,
        branch: (0.04, 0.12),
    };
    network(canvas, &mut fill_rng, &mut corners, &spec, &starts);
    for i in 0..canvas.w * canvas.h {
        let q = local(canvas.at(i));
        if (half.x - q.x.abs()).min(half.y - q.y.abs()) > -0.006 {
            corners.id[i] = 0;
        }
    }
    let look = CrackLook {
        ground: GroundKind::Asphalt,
        spall: 0.03,
        spall_depth: 0.3,
        chunk: 0.02,
        floor: srgb(13, 12, 11),
        grime: 0.02,
        fresh: 0.2,
    };
    draw_cracks(canvas, grounds, &corners, &look, depth_m);
}
