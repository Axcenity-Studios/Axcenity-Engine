//! What gathers on a road and beside it: drifts of sand and gravel,
//! debris from a crash, grit, leaves and litter against a curb, and a
//! worn dirt trail.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use super::canvas::{Canvas, GroundKind, Grounds, around, fbm, smooth, srgb};
use super::shapes::{
    Outline, Stone, can, lay_pebbles, leaf, leaf_palette, scatter_stones, scrap, shards, stone,
    stone_palette, stones_from, twig, tyre_shred, weathered,
};
use crate::rng::Rng;

/// A field of soft blobs round `centre`, frayed by noise: how much of a
/// drift lies at each pixel, 0 to 1.
fn drift_field(
    canvas: &mut Canvas,
    rng: &mut Rng,
    centre: Vec2,
    spread: Vec2,
    blobs: usize,
) -> Vec<f32> {
    let angle = rng.range(0.0, TAU);
    let (sin, cos) = angle.sin_cos();
    let parts: Vec<(Vec2, Vec2)> = (0..blobs)
        .map(|_| {
            let offset = Vec2::new(
                rng.range(-1.0, 1.0) * spread.x,
                rng.range(-1.0, 1.0) * spread.y,
            ) * 0.6;
            let at = centre
                + Vec2::new(
                    offset.x * cos - offset.y * sin,
                    offset.x * sin + offset.y * cos,
                );
            (
                at,
                spread * Vec2::new(rng.range(0.3, 0.6), rng.range(0.25, 0.5)),
            )
        })
        .collect();
    let fray = canvas.noise(0.12, 5);
    (0..canvas.w * canvas.h)
        .map(|i| {
            let p = canvas.at(i);
            let field: f32 = parts
                .iter()
                .map(|(c, r)| {
                    let d = p - *c;
                    let q = Vec2::new(d.x * cos + d.y * sin, -d.x * sin + d.y * cos) / *r;
                    (-q.length_squared()).exp()
                })
                .sum();
            smooth(0.15, 0.9, field + (fray[i] - 0.5) * 0.7)
        })
        .collect()
}

/// Sand (and grit) filling the ground's hollows first where `amount` (0
/// to 1) of it lies, in wind ripples.
fn sand(canvas: &mut Canvas, grounds: &Grounds, amount: &[f32], under: GroundKind) {
    let sand = grounds.get(GroundKind::Sand);
    let ground = grounds.get(under);
    let ripple_angle = canvas.rng.range(0.0, TAU);
    let (sin, cos) = ripple_angle.sin_cos();
    let ripple_noise = canvas.noise(0.3, 2);
    for i in 0..canvas.w * canvas.h {
        let a = amount[i];
        if a <= 0.01 {
            continue;
        }
        let p = canvas.at(i);
        let below = ground.read(p);
        let grains = sand.read(p * 0.7);
        // Fills the low parts first, then covers.
        let fill = smooth(below.height - 0.15, below.height + 0.15, a * 1.3 - 0.1);
        if fill <= 0.0 {
            continue;
        }
        let ripples = ((p.x * cos + p.y * sin) / 0.035 + ripple_noise[i] * 6.0).sin();
        canvas.paint(i, fill, grains.color * (0.8 + 0.05 * ripples), 0.92);
        canvas.raise(i, 0.002 * a + 0.0007 * ripples * a);
        canvas.sink[i] *= 1.0 - fill;
        canvas.detail[i] = canvas.detail[i].lerp(grains.lean, fill);
    }
}

pub(super) fn gravel_drift(canvas: &mut Canvas, grounds: &Grounds) {
    let mut rng = Rng::new(canvas.salt(), 30);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let centre =
        Vec2::new(w / 2.0, h / 2.0) + Vec2::new(rng.range(-0.2, 0.2), rng.range(-0.2, 0.2));
    let spread = Vec2::new(w * rng.range(0.35, 0.45), h * rng.range(0.2, 0.35));
    let blobs = 3 + rng.below(5);
    let amount = drift_field(canvas, &mut rng, centre, spread, blobs);
    // Dust round it, then the sand, then the stones.
    for (i, a) in amount.iter().enumerate() {
        canvas.stain(i, 0.3 * smooth(0.0, 0.3, *a), srgb(120, 108, 90));
    }
    sand(canvas, grounds, &amount, GroundKind::Asphalt);
    let palette = stone_palette();
    let grid = canvas.grid();
    let count = 900 + rng.below(900);
    scatter_stones(
        canvas,
        &mut rng,
        count,
        (0.004, 0.03),
        &palette,
        false,
        |p| grid.read(&amount, p, 0.0).powf(0.7),
    );
    // A few strays thrown wider.
    scatter_stones(
        canvas,
        &mut rng,
        120,
        (0.004, 0.015),
        &palette,
        false,
        |_| 0.4,
    );
    // Its biggest loose stones, real ones.
    let count = 14 + rng.below(14);
    lay_pebbles(canvas, &mut rng, count, (0.02, 0.05), &palette, |p| {
        grid.read(&amount, p, 0.0).powf(1.5)
    });
}

/// Gravel and dirt carried onto asphalt where an unpaved road meets it:
/// thick against the picture's top edge (where the unpaved road comes
/// in), spreading wider and thinning out into the road, drawn out
/// furthest down a car's two wheel tracks, dust staining round it.
pub(super) fn gravel_fan(canvas: &mut Canvas, grounds: &Grounds) {
    let mut rng = Rng::new(canvas.salt(), 34);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let middle = w / 2.0 + rng.range(-0.15, 0.15);
    // Half as wide as the way in where it starts, how far it spreads.
    let mouth = rng.range(0.28, 0.36) * w;
    let reach = rng.range(0.5, 0.75) * h;
    let tracks = rng.unit() < 0.8;
    // Most cars turn one way coming off (to the town, say), dragging the
    // gravel round with them: the fan swings and spreads that way.
    let turn = if rng.unit() < 0.5 { -1.0 } else { 1.0 } * rng.range(0.6, 1.0);
    let swing = |t: f32| turn * 0.28 * w * smooth(0.0, 1.0, t).powf(1.4);
    let ragged = canvas.noise(0.4, 3);
    let clumps = canvas.noise(0.2, 3);
    let along = canvas.noise_along(0.25, 3, 4.0, std::f32::consts::FRAC_PI_2);
    let border = canvas.noise(0.35, 3);
    // Finer raggedness, so even its sides by the mouth don't run straight.
    let fringe = canvas.noise(0.07, 3);
    let wobble = rng.next();
    let amount: Vec<f32> = (0..canvas.w * canvas.h)
        .map(|i| {
            let p = canvas.at(i);
            let t = p.y / reach;
            // Lobed and ragged at its sides, rounded where it starts,
            // swinging round and spreading further on the side the cars
            // turn to.
            let centre = middle + swing(t);
            let off = p.x - centre;
            let wide = if off * turn > 0.0 {
                1.0 + 0.6 * t.min(1.0)
            } else {
                0.9
            };
            let half = (mouth * (0.85 + 0.75 * t.min(1.2)) * wide * (0.75 + 0.5 * ragged[i]))
                .min(0.45 * w);
            let across = off.abs() / half + 0.35 * (fringe[i] - 0.5);
            // Thickest where the wheels came off the dirt, thinning fast.
            let body = (-2.4 * t.powf(0.9)).exp()
                * smooth(1.1, 0.3, across)
                * (0.5 + 0.7 * clumps[i]).min(1.0);
            // Down the wheel tracks it's carried further, in broken
            // smears.
            let streak = if tracks {
                [-1.0f32, 1.0]
                    .iter()
                    .map(|side| {
                        let drift = 0.12 * (fbm(p.y / 1.2, *side, 2, wobble) - 0.5) * 2.0;
                        let at = middle + swing(t) + side * (0.775 + 0.06 * t) + drift;
                        smooth(1.0, 0.25, (p.x - at).abs() / 0.16)
                    })
                    .fold(0.0, f32::max)
                    * (-1.2 * t).exp()
                    * smooth(0.35, 0.75, along[i])
            } else {
                0.0
            };
            // Fading out unevenly well before every edge, so no side of
            // its box shows.
            let reach = 0.3 + 0.6 * border[i];
            let edges = smooth(0.0, 0.12, p.y)
                * smooth(0.0, reach + 0.2, h - p.y)
                * smooth(0.0, reach, p.x.min(w - p.x));
            body.max(0.8 * streak) * edges
        })
        .collect();
    for (i, a) in amount.iter().enumerate() {
        canvas.stain(i, 0.65 * smooth(0.0, 0.25, *a), srgb(124, 108, 86));
    }
    sand(canvas, grounds, &amount, GroundKind::Asphalt);
    // The dirt road's own stones.
    let palette = stones_from(grounds, GroundKind::Gravel, &mut rng);
    let grid = canvas.grid();
    let count = 4500 + rng.below(2000);
    scatter_stones(
        canvas,
        &mut rng,
        count,
        (0.003, 0.03),
        &palette,
        false,
        |p| grid.read(&amount, p, 0.0).powf(0.9),
    );
    // A few strays kicked further.
    scatter_stones(
        canvas,
        &mut rng,
        160,
        (0.004, 0.014),
        &palette,
        false,
        |p| 0.35 * grid.read(&amount, p, 0.0).sqrt().min(1.0),
    );
    // The biggest loose stones, real ones, most near where it comes in.
    let count = 40 + rng.below(30);
    lay_pebbles(canvas, &mut rng, count, (0.02, 0.06), &palette, |p| {
        grid.read(&amount, p, 0.0).powf(1.5)
    });
}

pub(super) fn vehicle_debris(canvas: &mut Canvas, grounds: &Grounds) {
    let mut rng = Rng::new(canvas.salt(), 31);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let centre = Vec2::new(w / 2.0, h / 2.0);
    // Grit and dust shaken loose, thin and patchy.
    let amount = drift_field(canvas, &mut rng, centre, Vec2::new(w * 0.4, h * 0.35), 4);
    let thin: Vec<f32> = amount.iter().map(|a| a * 0.3).collect();
    sand(canvas, grounds, &thin, GroundKind::Asphalt);
    let inside = |rng: &mut Rng| Vec2::new(rng.range(0.12, 0.88) * w, rng.range(0.12, 0.88) * h);
    // A coolant or oil splash, now and then.
    if rng.unit() < 0.5 {
        let at = inside(&mut rng);
        let r = rng.range(0.15, 0.35);
        let fray = canvas.noise(0.06, 3);
        for i in 0..canvas.w * canvas.h {
            let d = canvas.at(i).distance(at) / r + (fray[i] - 0.5) * 0.6;
            canvas.paint(i, 0.7 * smooth(1.0, 0.6, d), srgb(18, 16, 14), 0.3);
        }
    }
    for _ in 0..2 + rng.below(4) {
        let at = inside(&mut rng);
        let length = rng.range(0.2, 0.8);
        tyre_shred(canvas, &mut rng, at, length);
    }
    for _ in 0..1 + rng.below(2) {
        let at = inside(&mut rng);
        let tint = if rng.unit() < 0.6 {
            srgb(150, 170, 160)
        } else {
            srgb(180, 40, 30)
        };
        let spread = rng.range(0.2, 0.5);
        shards(canvas, &mut rng, at, spread * 0.7, weathered(tint) * 0.7);
    }
    // Broken plastic: bits of trim, a lamp's lens.
    let plastic = [
        srgb(20, 20, 22),
        srgb(30, 30, 34),
        weathered(srgb(170, 30, 25)),
        weathered(srgb(220, 120, 20)),
        srgb(120, 120, 120),
    ];
    for _ in 0..6 + rng.below(10) {
        let s = Stone {
            centre: inside(&mut rng),
            radius: rng.range(0.01, 0.05),
            angle: rng.range(0.0, TAU),
            stretch: rng.range(1.2, 3.0),
            height: rng.range(0.002, 0.006),
            color: plastic[rng.below(plastic.len())],
            rough: 0.35,
            flat: true,
            shadow: 0.5,
        };
        stone(canvas, &mut rng, &s);
    }
    for _ in 0..rng.below(5) {
        let at = inside(&mut rng);
        let length = rng.range(0.08, 0.3);
        let thickness = rng.range(0.002, 0.005);
        twig(canvas, &mut rng, at, length, thickness);
    }
    let palette = stone_palette();
    let grid = canvas.grid();
    scatter_stones(
        canvas,
        &mut rng,
        250,
        (0.003, 0.015),
        &palette,
        false,
        |p| 0.2 + 0.8 * grid.read(&amount, p, 0.0),
    );
}

/// How much gathers against the curb (the picture's top) at `p`: deepest
/// at the curb, its far edge wandering along the way.
fn against_curb(canvas: &mut Canvas, rng: &mut Rng, reach: (f32, f32)) -> Vec<f32> {
    let seed = rng.next();
    let fray = canvas.noise(0.08, 4);
    let (lo, hi) = reach;
    let w = canvas.width_m();
    // It tapers off towards both ends, each its own way, rather than
    // stopping at the picture's edge, and thins out here and there along
    // the curb where the water ran faster.
    let tapers = [rng.range(0.2, 0.45) * w, rng.range(0.2, 0.45) * w];
    let thin_seed = rng.next();
    (0..canvas.w * canvas.h)
        .map(|i| {
            let p = canvas.at(i);
            let ragged = 0.15 * w * (fbm(p.y / 0.2, 7.0, 2, seed ^ 3) - 0.5);
            let ends =
                smooth(0.0, tapers[0], p.x + ragged) * smooth(w, w - tapers[1], p.x - ragged);
            let thin = 0.45 + 0.55 * smooth(0.25, 0.6, fbm(p.x / 1.2, 0.0, 2, thin_seed));
            let far = (lo + (hi - lo) * fbm(p.x / 0.6, 0.0, 3, seed)) * ends.powf(0.6) * thin;
            let t = p.y / far.max(0.01) + (fray[i] - 0.5) * 0.5;
            smooth(1.0, 0.0, t).powf(0.8) * smooth(0.0, 0.3, ends)
        })
        .collect()
}

pub(super) fn curb_gravel(canvas: &mut Canvas, grounds: &Grounds) {
    let mut rng = Rng::new(canvas.salt(), 32);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let h = canvas.height_m();
    let amount = against_curb(canvas, &mut rng, (h * 0.35, h * 0.95));
    for (i, a) in amount.iter().enumerate() {
        canvas.stain(i, 0.35 * smooth(0.0, 0.4, *a), srgb(70, 62, 52));
    }
    sand(canvas, grounds, &amount, GroundKind::Asphalt);
    let palette = stone_palette();
    let grid = canvas.grid();
    let count = 700 + rng.below(700);
    scatter_stones(
        canvas,
        &mut rng,
        count,
        (0.004, 0.03),
        &palette,
        false,
        |p| 0.08 + grid.read(&amount, p, 0.0),
    );
    for _ in 0..rng.below(8) {
        let at = Vec2::new(
            rng.range(0.1, canvas.width_m() - 0.1),
            rng.range(0.02, h * 0.4),
        );
        let color = leaf_palette()[rng.below(6)];
        let length = rng.range(0.04, 0.09);
        leaf(canvas, &mut rng, at, length, color);
    }
}

pub(super) fn curb_leaves(canvas: &mut Canvas, grounds: &Grounds) {
    let mut rng = Rng::new(canvas.salt(), 33);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let amount = against_curb(canvas, &mut rng, (h * 0.4, h * 0.95));
    // Dirt washed in, dark and damp at the curb.
    let dirt = grounds.get(GroundKind::Dirt);
    let damp = canvas.noise(0.3, 3);
    // Lumps of silt and crumbled leaf, so the heap isn't a smooth smear.
    let lumps = canvas.noise(0.025, 4);
    for i in 0..canvas.w * canvas.h {
        let a = amount[i];
        if a <= 0.01 {
            continue;
        }
        let p = canvas.at(i);
        let ground = dirt.read(p);
        let wet = smooth(0.5, 1.0, a) * damp[i];
        // Darkest and wettest right at the curb, where the water runs.
        let silt = 1.0 - 0.35 * smooth(0.75, 1.0, a);
        let lump = lumps[i];
        canvas.paint(
            i,
            smooth(0.0, 0.5, a),
            ground.color * (1.0 - 0.4 * wet) * silt * (0.75 + 0.4 * lump),
            0.9 - 0.3 * wet,
        );
        canvas.raise(i, (0.004 + 0.012 * lump) * a);
        canvas.detail[i] = canvas.detail[i].lerp(ground.lean * 1.5, a);
    }
    silt_bank(canvas, &mut rng, grounds, &amount, &lumps);
    let grid = canvas.grid();
    let palette = stone_palette();
    scatter_stones(
        canvas,
        &mut rng,
        250,
        (0.003, 0.012),
        &palette,
        false,
        |p| grid.read(&amount, p, 0.0),
    );
    // Grit washed up on the bank.
    let bank: Vec<f32> = canvas.heap.iter().map(|m| (m / 0.03).min(1.0)).collect();
    scatter_stones(
        canvas,
        &mut rng,
        700,
        (0.002, 0.007),
        &palette,
        false,
        |p| grid.read(&bank, p, 0.0),
    );
    // Twigs and stems caught in the pile, a few lying out on the road.
    for _ in 0..14 + rng.below(14) {
        let at = Vec2::new(rng.range(0.05, w - 0.05), rng.range(0.02, h * 0.7));
        let length = rng.range(0.06, 0.35);
        let thickness = rng.range(0.0015, 0.005);
        twig(canvas, &mut rng, at, length, thickness);
    }
    // Leaves heaped against the curb, overlapping, the odd big one.
    let leaves = 170 + rng.below(120);
    let colors = leaf_palette();
    let mut placed = 0;
    let mut tries = 0;
    while placed < leaves && tries < leaves * 10 {
        tries += 1;
        let at = Vec2::new(rng.range(0.03, w - 0.03), rng.range(0.02, h - 0.05));
        // Fewer on the bank's top, where the silt shows (and the real
        // leaves lie).
        let on_bank = grid.read(&bank, at, 0.0);
        if rng.unit() > grid.read(&amount, at, 0.0) * 1.3 * (1.0 - 0.7 * on_bank) + 0.03 {
            continue;
        }
        placed += 1;
        let color = colors[rng.below(colors.len())] * rng.range(0.75, 1.15);
        let length = if rng.unit() < 0.15 {
            rng.range(0.1, 0.16)
        } else {
            rng.range(0.04, 0.11)
        };
        leaf(canvas, &mut rng, at, length, color);
    }
    // Strays blown out of the pile, wherever the wind left them.
    for _ in 0..8 + rng.below(12) {
        let at = Vec2::new(rng.range(0.08, w - 0.08), rng.range(h * 0.3, h - 0.08));
        let color = colors[rng.below(colors.len())] * rng.range(0.75, 1.15);
        let length = rng.range(0.04, 0.11);
        leaf(canvas, &mut rng, at, length, color);
    }
    // The fringe, so the pile doesn't stop at a line: crumbs of dirt,
    // broken bits of leaf and needles out onto the bare road.
    let fringe: Vec<f32> = amount
        .iter()
        .map(|&a| smooth(0.0, 0.15, a) * smooth(0.6, 0.2, a))
        .collect();
    let crumbs = [srgb(58, 48, 38), srgb(74, 62, 48), srgb(46, 40, 34)];
    scatter_stones(
        canvas,
        &mut rng,
        450,
        (0.0015, 0.005),
        &crumbs,
        false,
        |p| grid.read(&fringe, p, 0.0),
    );
    let mut bits = 0;
    let mut tries = 0;
    while bits < 50 && tries < 1000 {
        tries += 1;
        let at = Vec2::new(rng.range(0.05, w - 0.05), rng.range(0.02, h - 0.05));
        if rng.unit() > grid.read(&fringe, at, 0.0) {
            continue;
        }
        bits += 1;
        if rng.unit() < 0.3 {
            let (length, thickness) = (rng.range(0.02, 0.07), rng.range(0.0007, 0.0015));
            twig(canvas, &mut rng, at, length, thickness);
        } else {
            let color = colors[rng.below(colors.len())] * rng.range(0.7, 1.1);
            let length = rng.range(0.012, 0.03);
            leaf(canvas, &mut rng, at, length, color);
        }
    }
}

pub(super) fn curb_litter(canvas: &mut Canvas, grounds: &Grounds) {
    let mut rng = Rng::new(canvas.salt(), 34);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let amount = against_curb(canvas, &mut rng, (h * 0.2, h * 0.55));
    // Storm runoff: tide lines along the gutter where water stood and
    // dried, silt in its lowest strip.
    let seed = rng.next();
    let tide = canvas.noise_along(0.5, 3, 5.0, 0.0);
    for i in 0..canvas.w * canvas.h {
        let p = canvas.at(i);
        let wave = fbm(p.x / 0.8, 0.0, 3, seed) * 0.12;
        let line = ((p.y - wave) / 0.07).fract();
        let edge = smooth(0.85, 0.95, line) * smooth(0.8, 0.2, p.y / h);
        let silt = smooth(0.4, 0.0, p.y / h) * tide[i];
        canvas.stain(i, 0.2 * edge + 0.35 * silt, srgb(62, 54, 44));
    }
    let thin: Vec<f32> = amount.iter().map(|a| a * 0.6).collect();
    sand(canvas, grounds, &thin, GroundKind::Asphalt);
    let grid = canvas.grid();
    let palette = stone_palette();
    scatter_stones(
        canvas,
        &mut rng,
        200,
        (0.003, 0.012),
        &palette,
        false,
        |p| grid.read(&amount, p, 0.0) + 0.05,
    );
    let near_curb = |rng: &mut Rng| {
        Vec2::new(
            rng.range(0.1, w - 0.1),
            h * rng.unit().powf(1.6) * 0.75 + 0.04,
        )
    };
    for _ in 0..20 + rng.below(30) {
        let at = near_curb(&mut rng);
        let color = leaf_palette()[rng.below(6)];
        let length = rng.range(0.035, 0.08);
        leaf(canvas, &mut rng, at, length, color);
    }
    for _ in 0..4 + rng.below(8) {
        let at = near_curb(&mut rng);
        let size = rng.range(0.05, 0.16);
        scrap(canvas, &mut rng, at, size);
    }
    for _ in 0..1 + rng.below(4) {
        let at = near_curb(&mut rng);
        can(canvas, &mut rng, at);
    }
    // Bottle caps and cigarette ends.
    for _ in 0..6 + rng.below(12) {
        let at = near_curb(&mut rng);
        let butt = rng.unit() < 0.6;
        let s = Stone {
            centre: at,
            radius: if butt { 0.004 } else { 0.013 },
            angle: rng.range(0.0, TAU),
            stretch: if butt { 3.5 } else { 1.0 },
            height: if butt { 0.004 } else { 0.003 },
            color: if butt {
                weathered(if rng.unit() < 0.5 {
                    srgb(210, 200, 180)
                } else {
                    srgb(190, 120, 60)
                })
            } else {
                srgb(170, 170, 175) * rng.range(0.5, 1.1)
            },
            rough: if butt { 0.9 } else { 0.3 },
            flat: !butt,
            shadow: 0.4,
        };
        stone(canvas, &mut rng, &s);
    }
    for _ in 0..3 + rng.below(6) {
        let at = near_curb(&mut rng);
        let length = rng.range(0.05, 0.2);
        let thickness = rng.range(0.0015, 0.004);
        twig(canvas, &mut rng, at, length, thickness);
    }
}

pub(super) fn dirt_trail(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32) {
    let mut rng = Rng::new(canvas.salt(), 35);
    let dirt = grounds.get(GroundKind::Dirt);
    let mud = grounds.get(GroundKind::Mud);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    canvas.lay_grain(dirt, 0.8);
    // Its middle wanders across the picture; its width swells and narrows.
    let seed = rng.next();
    let width_seed = rng.next();
    let base_half = h * rng.range(0.28, 0.36);
    let fray = canvas.noise(0.06, 5);
    let clumps = canvas.noise(0.15, 4);
    let wet = canvas.noise(0.35, 3);
    let muddy = rng.unit() < 0.5;
    let ruts = rng.unit() < 0.4;
    for i in 0..canvas.w * canvas.h {
        let p = canvas.at(i);
        let middle = h / 2.0 + (fbm(p.x / 1.6, 0.0, 3, seed) - 0.5) * h * 0.35;
        let half = base_half * (0.7 + 0.6 * fbm(p.x / 0.9, 3.0, 3, width_seed));
        let across = (p.y - middle) / half;
        let ragged = across.abs() + (fray[i] - 0.5) * 0.55 + (clumps[i] - 0.5) * 0.3;
        if ragged >= 1.0 {
            continue;
        }
        let ground = dirt.read(p);
        let cover = smooth(1.0, 0.8, ragged);
        // Trodden lower in the middle, two shallow ruts in it now and
        // then, mud where it's lowest and wet.
        let mut sunk = (1.0 - ragged * ragged).max(0.0) * 0.6 + 0.15 * (ground.height - 0.5);
        if ruts {
            sunk += 0.25 * (-((across.abs() - 0.45) / 0.15).powi(2)).exp();
        }
        let sunk = sunk.clamp(0.0, 1.0) * cover;
        let mut color = ground.color * (0.9 - 0.25 * sunk);
        let mut rough = ground.rough.max(0.75);
        if muddy && wet[i] > 0.6 && sunk > 0.45 {
            let m = smooth(0.6, 0.75, wet[i]);
            let mud_here = mud.read(p);
            color = color.lerp(mud_here.color * 0.6, m);
            rough -= 0.5 * m;
            canvas.detail[i] = canvas.detail[i].lerp(mud_here.lean * 0.4, m);
        }
        canvas.paint(i, cover, color, rough);
        canvas.dig(i, sunk, depth_m);
    }
    let palette = stone_palette();
    scatter_stones(canvas, &mut rng, 300, (0.004, 0.03), &palette, false, |p| {
        let middle = h / 2.0 + (fbm(p.x / 1.6, 0.0, 3, seed) - 0.5) * h * 0.35;
        smooth(base_half * 1.2, base_half * 0.5, (p.y - middle).abs())
    });
    // Boot prints pressed into it here and there.
    let prints = rng.below(10);
    for _ in 0..prints {
        let x = rng.range(0.2, w - 0.2);
        let middle = h / 2.0 + (fbm(x / 1.6, 0.0, 3, seed) - 0.5) * h * 0.35;
        let at = Vec2::new(x, middle + rng.range(-0.2, 0.2));
        let angle = rng.range(-0.3, 0.3)
            + if rng.unit() < 0.5 {
                0.0
            } else {
                std::f32::consts::PI
            };
        boot_print(canvas, at, angle, depth_m);
    }
}

/// A boot's print pressed into soft ground, heel and sole, its tread.
fn boot_print(canvas: &mut Canvas, at: Vec2, angle: f32, depth_m: f32) {
    let (sin, cos) = angle.sin_cos();
    let (x0, y0, x1, y1) = canvas.window(at, Vec2::splat(0.17));
    for y in y0..y1 {
        for x in x0..x1 {
            let i = y * canvas.w + x;
            let p = canvas.at(i) - at;
            let q = Vec2::new(p.x * cos + p.y * sin, -p.x * sin + p.y * cos);
            // A sole 28 cm long: the ball wider than the heel.
            let t = (q.x / 0.14).clamp(-1.0, 1.0);
            let half = 0.04 + 0.012 * (t * 1.6).sin();
            let heel_gap = (q.x + 0.045).abs() < 0.012;
            let inside = q.x.abs() < 0.14 && q.y.abs() < half && !heel_gap;
            if !inside {
                continue;
            }
            let lug = ((q.x / 0.012).sin() * (q.y / 0.01).cos()).abs() > 0.5;
            let press = if lug { 0.16 } else { 0.1 };
            let current = canvas.sink[i];
            canvas.dig(i, current + press, depth_m);
            canvas.color[i] *= 0.85;
        }
    }
}

/// The real bank of silt under the curb's leaves (`bank.rs`): heaped
/// where the dirt is thickest, highest at the curb, lumpy, tapering out
/// into the road and at either end, with clods of dirt sitting on it
/// (painted as well, so the mesh shows them in its own colours).
fn silt_bank(canvas: &mut Canvas, rng: &mut Rng, grounds: &Grounds, amount: &[f32], lumps: &[f32]) {
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let reach = h * super::bank::REACH;
    // The bank's own swell along the curb, so it isn't one even ridge.
    let swell_seed = rng.next();
    let mut heap = vec![0.0; canvas.w * canvas.h];
    for (i, cell) in heap.iter_mut().enumerate() {
        let p = canvas.at(i);
        let taper = smooth(reach * 0.85, reach * 0.55, p.y)
            * smooth(0.0, 0.004, p.y)
            * smooth(0.0, 0.18, p.x)
            * smooth(w, w - 0.18, p.x);
        if taper <= 0.0 {
            continue;
        }
        let swell = 0.5 + 0.8 * fbm(p.x / 0.5, 0.0, 3, swell_seed);
        let base = smooth(0.3, 0.95, amount[i]).powf(1.4);
        // Banked up against the curb, sloping away from it.
        let banked = 0.3 + 0.7 * smooth(reach * 0.7, 0.0, p.y);
        *cell = 0.045 * base * banked * swell * (0.5 + 0.5 * lumps[i]) * taper;
    }
    // Clods: lumps of caked dirt, darker than the silt, mostly small.
    let dirt = grounds.get(GroundKind::Dirt);
    let grid = canvas.grid();
    let clods = 30 + rng.below(30);
    let (mut placed, mut tries) = (0, 0);
    while placed < clods && tries < clods * 20 {
        tries += 1;
        let centre = Vec2::new(rng.range(0.15, w - 0.15), rng.range(0.01, reach * 0.55));
        let thick = grid.read(&heap, centre, 0.0) / 0.03;
        if rng.unit() > thick * 1.5 {
            continue;
        }
        placed += 1;
        let radius = rng.range(0.008, 0.028) * (0.6 + 0.4 * rng.unit());
        let height = radius * rng.range(0.45, 0.8);
        let outline = Outline::new(rng, 0.25);
        let speckle_seed = rng.next();
        let tone = rng.range(0.5, 0.75);
        let mut cells = Vec::new();
        around(
            canvas,
            centre,
            rng.range(0.0, TAU),
            radius * 1.4,
            |i, local| cells.push((i, local)),
        );
        for (i, local) in cells {
            let edge = radius * outline.at(local.y.atan2(local.x));
            let t = local.length() / edge.max(1e-5);
            if t >= 1.0 {
                continue;
            }
            let dome = (1.0 - t * t).powf(0.6) * height;
            heap[i] += dome;
            let speckle = Canvas::noise_at(speckle_seed, local, radius * 0.4, 3);
            let color = dirt.read(canvas.at(i)).color * tone * (0.8 + 0.4 * speckle);
            canvas.paint(i, smooth(1.0, 0.8, t), color, 0.95);
            let under = canvas.bump[i];
            canvas.raise(i, under + dome);
        }
    }
    // A soft contact shadow round the bank's thin foot, where it meets the
    // road, and the crevice against the curb in deep shade.
    for (i, &metres) in heap.iter().enumerate() {
        let thick = metres / 0.03;
        let foot = smooth(0.0, 0.1, thick) * smooth(0.5, 0.12, thick);
        let crevice = smooth(0.05, 0.0, canvas.at(i).y);
        let shade = (0.35 * foot).max(0.5 * crevice * smooth(0.0, 0.3, amount[i]));
        canvas.stain(i, shade, Vec3::splat(0.012));
    }
    canvas.heap = heap;
}

/// The ground where a downspout pours out, the wall at its top edge: a
/// hollow splashed out where the water lands, a channel it has washed
/// down from there with the fines gone and its stones left bare, a fan
/// of pale silt where it slows and drops what it carried, all of it in
/// damp, darker ground, green with algae nearest the wall.
pub(super) fn downspout_stain(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32) {
    let mut rng = Rng::new(canvas.salt(), 36);
    let dirt = grounds.get(GroundKind::Dirt);
    let mud = grounds.get(GroundKind::Mud);
    canvas.lay_grain(dirt, 0.8);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let mouth = Vec2::new(w / 2.0 + rng.range(-0.06, 0.06), rng.range(0.1, 0.16));
    // How far it washes before it drops its silt, and how it wanders.
    let reach = rng.range(0.55, 0.72) * h;
    let bend = rng.range(0.08, 0.18) * if rng.unit() < 0.5 { -1.0 } else { 1.0 };
    let wander = rng.next();
    let middle = move |y: f32| {
        let t = ((y - mouth.y) / reach).max(0.0);
        mouth.x + bend * t * t + 0.12 * (fbm(y / 0.35, 0.0, 2, wander) - 0.5) * t.min(1.0)
    };
    let hollow = Vec2::new(rng.range(0.11, 0.15), rng.range(0.09, 0.12));
    let ragged = canvas.noise(0.05, 4);
    let blotches = canvas.noise(0.18, 3);
    let algae = canvas.noise(0.07, 4);
    let ripples = canvas.noise_along(0.02, 2, 6.0, 0.0);
    let green = rng.unit() < 0.75;
    // Where water ran, 0 to 1, for the stones scattered after.
    let mut washed = vec![0.0f32; canvas.w * canvas.h];
    let mut silt = vec![0.0f32; canvas.w * canvas.h];
    let mut hollows = vec![0.0f32; canvas.w * canvas.h];
    for i in 0..canvas.w * canvas.h {
        let p = canvas.at(i);
        let t = (p.y - mouth.y) / reach;
        let off = p.x - middle(p.y);
        let rag = (ragged[i] - 0.5) * 0.5;
        // The splash hollow, an oval just under the mouth.
        let d = Vec2::new(off, p.y - mouth.y - hollow.y * 0.5) / hollow;
        let in_hollow = smooth(
            1.1,
            0.55,
            d.length() + rag * 0.8 + (blotches[i] - 0.5) * 0.3,
        );
        // The channel down from it, narrow, widening, shallowing.
        let half = 0.05 + 0.06 * t.clamp(0.0, 1.0);
        let in_channel = smooth(1.0, 0.55, off.abs() / half + rag)
            * smooth(-0.05, 0.1, t)
            * smooth(1.05, 0.8, t);
        // The fan of silt it drops where it slows, wide and rounded.
        let fan_at = Vec2::new(middle(mouth.y + reach), mouth.y + reach * 1.08);
        let fan = Vec2::new(
            (p.x - fan_at.x) / (0.24 + 0.08 * blotches[i]),
            (p.y - fan_at.y) / 0.2,
        );
        let in_fan = smooth(
            1.2,
            0.45,
            fan.length() + rag * 0.8 + (blotches[i] - 0.5) * 0.5,
        ) * smooth(0.6, 0.85, t);
        // Damp all round, most near the wall and along the water's way.
        let near = (-(p.y - mouth.y).max(0.0) / (0.3 * h)).exp();
        let beside = (-(off.abs() / (0.16 + 0.1 * t.clamp(0.0, 1.0))).powi(2)).exp();
        let damp = ((0.3 + 0.7 * near) * beside * (0.7 + 0.6 * blotches[i]) * smooth(1.3, 0.9, t))
            .max(in_hollow)
            .max(0.8 * in_channel)
            .max(0.5 * in_fan)
            .min(1.0);
        let edges = smooth(0.0, 0.06, p.y)
            * smooth(h, h - 0.15, p.y)
            * smooth(0.0, 0.18, p.x)
            * smooth(w, w - 0.18, p.x);
        let cover = smooth(0.15, 0.5, damp) * edges;
        // A wider halo of damp darkening whatever grows round it.
        let halo = (0.3 + 0.7 * near)
            * (-(off.abs() / (0.3 + 0.15 * t.clamp(0.0, 1.0))).powi(2)).exp()
            * smooth(1.5, 1.0, t)
            * (0.6 + 0.8 * blotches[i]).min(1.0)
            * edges;
        if cover <= 0.0 {
            canvas.stain(i, 0.3 * halo, srgb(28, 30, 18));
            continue;
        }
        let ground = dirt.read(p);
        let wet = mud.read(p);
        let water = in_hollow.max(in_channel);
        let mut color = ground.color.lerp(wet.color * 0.7, 0.7 * water)
            * (1.0 - 0.35 * damp - 0.25 * in_hollow);
        // Damp but not glittering: little of the ground's own speckle.
        let mut rough = 0.85 + 0.1 * (ground.rough - 0.5) - 0.3 * damp - 0.3 * in_hollow;
        if green {
            // Algae where it stays wettest: the hollow, the wall's foot.
            let g = smooth(0.45, 0.75, algae[i])
                * (in_hollow.max(0.7 * near * beside) * smooth(0.5, 0.9, damp));
            color = color.lerp(srgb(46, 62, 30), 0.7 * g);
            rough -= 0.1 * g;
        }
        // Silt: pale, fine, drying in thin ripples where it last flowed.
        let s = in_fan.max(0.4 * in_channel * smooth(0.5, 0.95, t));
        if s > 0.0 {
            let pale = srgb(132, 118, 98) * (0.9 + 0.15 * ripples[i]);
            color = color.lerp(pale, 0.55 * s * (0.55 + 0.6 * blotches[i]).min(1.0));
            rough += (0.9 - rough) * 0.6 * s;
            canvas.detail[i] *= 1.0 - 0.8 * s;
            canvas.raise(i, 0.004 * s * (0.7 + 0.3 * ripples[i]));
        }
        canvas.paint(i, cover, color, rough.clamp(0.25, 1.0));
        let deep = in_hollow.max(in_channel * (0.7 - 0.5 * t.clamp(0.0, 1.0)));
        canvas.dig(i, deep * (1.0 - 0.5 * s), depth_m);
        washed[i] = water * (1.0 - s);
        silt[i] = s;
        hollows[i] = in_hollow;
    }
    // Stones the water has left bare in the hollow and the channel, sat
    // on their floor (not standing up to the ground's surface), a few
    // washed out into the silt.
    let floor_sink = canvas.sink.clone();
    let grid = canvas.grid();
    let palette: Vec<Vec3> = stone_palette().iter().map(|c| *c * 0.8).collect();
    let count = 220 + rng.below(160);
    scatter_stones(
        canvas,
        &mut rng,
        count,
        (0.003, 0.013),
        &palette,
        false,
        |p| grid.read(&washed, p, 0.0).powf(1.3),
    );
    scatter_stones(canvas, &mut rng, 40, (0.003, 0.008), &palette, false, |p| {
        0.3 * grid.read(&silt, p, 0.0)
    });
    for (i, floor) in floor_sink.iter().enumerate() {
        if *floor > 0.0 && canvas.sink[i] < *floor {
            canvas.sink[i] = (*floor - 0.25).max(canvas.sink[i]);
        }
        // The stones down the channel matte with silt, not glinting: only
        // the hollow's pool is glossy.
        if washed[i] > 0.0 {
            canvas.rough[i] = canvas.rough[i].max(0.7 - 0.4 * hollows[i]);
        }
    }
}
