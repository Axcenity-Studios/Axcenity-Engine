//! Things lying on the ground, drawn one at a time onto a [`Canvas`]:
//! stones, broken chunks, leaves, twigs, cans, paper, tyre shreds and
//! glass. Each is raised in the canvas's bumps (so the normal map shapes
//! it), shades the ground round it a little, and never sinks.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use super::canvas::{Canvas, GroundKind, Grounds, along_path, around, smooth, srgb, wander_path};
use crate::rng::Rng;

/// A ragged outline: how far out it reaches at `angle`, as a share of its
/// radius, from a few random waves.
#[derive(Clone, Copy)]
pub(super) struct Outline {
    waves: [(f32, f32, f32); 4],
}

impl Outline {
    /// `rough` is how far it strays from round (0 to about 0.5).
    pub fn new(rng: &mut Rng, rough: f32) -> Self {
        let mut waves = [(0.0, 0.0, 0.0); 4];
        for (k, wave) in waves.iter_mut().enumerate() {
            let order = (k + 2) as f32
                + if k == 3 {
                    rng.range(2.0, 5.0).floor()
                } else {
                    0.0
                };
            *wave = (
                order,
                rng.range(0.0, TAU),
                rough * rng.range(0.4, 1.0) / (k as f32 + 1.0),
            );
        }
        Self { waves }
    }

    pub fn at(&self, angle: f32) -> f32 {
        1.0 + self
            .waves
            .iter()
            .map(|(order, phase, amp)| amp * (order * angle + phase).sin())
            .sum::<f32>()
    }
}

/// A stone or a broken chunk lying on the ground.
pub(super) struct Stone {
    pub centre: Vec2,
    /// Metres from its middle to its edge, on average.
    pub radius: f32,
    pub angle: f32,
    /// How much longer than wide.
    pub stretch: f32,
    /// Metres it stands up.
    pub height: f32,
    /// Linear.
    pub color: Vec3,
    pub rough: f32,
    /// Flat-topped (a chunk of asphalt or concrete) rather than rounded.
    pub flat: bool,
    /// How much it darkens the ground round it, 0 to 1.
    pub shadow: f32,
}

pub(super) fn stone(canvas: &mut Canvas, rng: &mut Rng, s: &Stone) {
    let outline = Outline::new(rng, if s.flat { 0.35 } else { 0.18 });
    let grain = rng.next();
    let reach = s.radius * s.stretch * 1.9;
    let shade_tint = Vec3::splat(0.015);
    let mut cells = Vec::new();
    around(canvas, s.centre, s.angle, reach, |i, local| {
        cells.push((i, local))
    });
    for (i, local) in cells {
        let q = Vec2::new(local.x / s.stretch, local.y);
        let d = q.length();
        let edge = s.radius * outline.at(q.y.atan2(q.x));
        let t = d / edge.max(1e-5);
        if t < 1.0 {
            let profile = if s.flat {
                // Steep sides, a flat broken top.
                smooth(1.0, 0.75, t)
            } else {
                (1.0 - t * t).max(0.0).powf(0.6)
            };
            let speckle = Canvas::noise_at(grain, local, s.radius * 0.35, 3);
            // A broken piece of asphalt shows its stones in its top.
            let stones = if s.flat {
                Canvas::noise_at(grain ^ 0x5a, local, 0.004, 2) - 0.5
            } else {
                0.0
            };
            let color =
                (s.color * (0.72 + 0.56 * speckle) + Vec3::splat(0.08 * stones)).max(Vec3::ZERO);
            canvas.paint(i, smooth(1.0, 0.85, t), color, s.rough);
            canvas.raise(
                i,
                s.height * profile * (0.85 + 0.3 * speckle) + 0.003 * stones * profile,
            );
            canvas.sink[i] *= t * t;
        } else if s.shadow > 0.0 {
            // Where it sits, the ground round it in its shade.
            let out = (t - 1.0) / 0.8;
            canvas.stain(i, s.shadow * (1.0 - out).max(0.0).powi(2), shade_tint);
        }
    }
}

/// Stones scattered where `density(p)` (0 to 1) is high, up to `count`
/// of them: each from `palette`, `size` metres across at most.
#[allow(clippy::too_many_arguments)]
pub(super) fn scatter_stones(
    canvas: &mut Canvas,
    rng: &mut Rng,
    count: usize,
    size: (f32, f32),
    palette: &[Vec3],
    flat: bool,
    density: impl Fn(Vec2) -> f32,
) {
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let mut tries = 0;
    let mut placed = 0;
    while placed < count && tries < count * 8 {
        tries += 1;
        let p = Vec2::new(rng.range(0.0, w), rng.range(0.0, h));
        if rng.unit() > density(p) {
            continue;
        }
        placed += 1;
        // Many small ones, a few big.
        let radius = (size.0 + (size.1 - size.0) * rng.unit().powi(3)) / 2.0;
        let color = palette[rng.below(palette.len())] * rng.range(0.8, 1.2);
        let s = Stone {
            centre: p,
            radius,
            angle: rng.range(0.0, TAU),
            stretch: rng.range(1.0, 1.7),
            height: radius * rng.range(0.5, 0.9),
            color,
            rough: rng.range(0.6, 0.9),
            flat,
            shadow: 0.45,
        };
        stone(canvas, rng, &s);
    }
}

/// Loose stones, up to `count` of them where `density(p)` (0 to 1) is
/// high, `size` metres across at most, drawn and kept on the canvas as
/// real stones ([`super::canvas::Pebble`]) that don't overlap.
pub(super) fn lay_pebbles(
    canvas: &mut Canvas,
    rng: &mut Rng,
    count: usize,
    size: (f32, f32),
    palette: &[Vec3],
    density: impl Fn(Vec2) -> f32,
) {
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let mut tries = 0;
    while canvas.pebbles.len() < count && tries < count * 20 {
        tries += 1;
        let p = Vec2::new(rng.range(0.1, w - 0.1), rng.range(0.1, h - 0.1));
        if rng.unit() > density(p) {
            continue;
        }
        let radius = (size.0 + (size.1 - size.0) * rng.unit().powi(2)) / 2.0;
        let stretch = rng.range(1.0, 1.5);
        let reach = radius * stretch * 1.25;
        let crowded = canvas
            .pebbles
            .iter()
            .any(|other| other.centre.distance(p) < reach + other.radius * other.stretch * 1.25);
        if crowded {
            continue;
        }
        let s = Stone {
            centre: p,
            radius,
            angle: rng.range(0.0, TAU),
            stretch,
            height: radius * rng.range(0.55, 0.85),
            color: palette[rng.below(palette.len())] * rng.range(0.85, 1.15),
            rough: rng.range(0.6, 0.85),
            flat: false,
            shadow: 0.7,
        };
        stone(canvas, rng, &s);
        let seed = rng.next();
        canvas.pebbles.push(super::canvas::Pebble {
            centre: s.centre,
            radius: s.radius,
            stretch: s.stretch,
            angle: s.angle,
            height: s.height,
            seed,
        });
    }
}

/// The stones of gravel and road grit, linear.
pub(super) fn stone_palette() -> [Vec3; 6] {
    [
        srgb(128, 124, 118),
        srgb(96, 92, 88),
        srgb(150, 142, 128),
        srgb(78, 74, 70),
        srgb(140, 120, 100),
        srgb(170, 166, 158),
    ]
}

/// Six stone colours taken from `kind`'s ground photo (where its stones
/// stand highest, so their tops rather than the gaps between), each a
/// little lighter or darker: so gravel carried off a dirt road is that
/// road's own stones. A plain grey stone palette without a photo.
pub(super) fn stones_from(grounds: &Grounds, kind: GroundKind, rng: &mut Rng) -> [Vec3; 6] {
    let ground = grounds.get(kind);
    let mut samples: Vec<(f32, Vec3)> = (0..96)
        .map(|_| {
            let at = Vec2::new(rng.range(0.0, 2.0), rng.range(0.0, 2.0));
            let g = ground.read(at);
            (g.height, g.color)
        })
        .collect();
    samples.sort_by(|a, b| b.0.total_cmp(&a.0));
    let tops: Vec<Vec3> = samples.iter().take(24).map(|s| s.1).collect();
    let spread = tops
        .iter()
        .map(|c| c.max_element() - c.min_element())
        .sum::<f32>();
    if tops.is_empty() || (spread == 0.0 && tops.iter().all(|c| *c == tops[0])) {
        return stone_palette();
    }
    std::array::from_fn(|k| tops[(k * 4) % tops.len()] * rng.range(0.8, 1.1))
}

/// A fallen leaf, `length` metres from stalk to tip.
pub(super) fn leaf(canvas: &mut Canvas, rng: &mut Rng, centre: Vec2, length: f32, color: Vec3) {
    let angle = rng.range(0.0, TAU);
    turned_leaf(canvas, rng, centre, angle, length, color);
}

/// A leaf as [`leaf`], its stalk to tip turned `angle` radians from the
/// picture's x (0: pointing right).
pub(super) fn turned_leaf(
    canvas: &mut Canvas,
    rng: &mut Rng,
    centre: Vec2,
    angle: f32,
    length: f32,
    color: Vec3,
) {
    let half_width = length * rng.range(0.22, 0.38);
    let curl = length * rng.range(0.03, 0.12);
    // Broad leaves come in, now and then, with a few lobes.
    let lobes = if rng.unit() < 0.35 {
        rng.range(3.0, 5.0).floor()
    } else {
        0.0
    };
    let blotch = rng.next();
    let dry = rng.unit();
    let mut cells = Vec::new();
    around(canvas, centre, angle, length * 0.8, |i, local| {
        cells.push((i, local))
    });
    for (i, local) in cells {
        // Along it from the stalk (-0.5) to the tip (0.5).
        let t = local.x / length;
        if !(-0.5..=0.5).contains(&t) {
            if t < -0.5 && t > -0.62 && local.y.abs() < length * 0.012 {
                canvas.paint(i, 1.0, color * 0.6, 0.7);
                canvas.raise(i, curl * 0.6);
            }
            continue;
        }
        let along = t + 0.5;
        let mut width = half_width * (PI * along).sin().powf(0.8);
        if lobes > 0.0 {
            width *= 0.75 + 0.25 * (lobes * TAU * along).cos().abs();
        }
        let across = local.y.abs() / width.max(1e-5);
        if across >= 1.0 {
            // Its shadow, just beside it.
            if across < 1.5 {
                canvas.stain(i, 0.3 * (1.5 - across) / 0.5, Vec3::splat(0.02));
            }
            continue;
        }
        let vein = smooth(0.06, 0.0, across) * 0.35
            + smooth(
                0.04,
                0.0,
                ((along * 9.0 + across * 3.0).fract() - 0.5).abs(),
            ) * 0.12;
        let spots = Canvas::noise_at(blotch, local, length * 0.25, 3);
        let shade = (0.75 + 0.5 * spots) * (1.0 - vein);
        let browned = color.lerp(srgb(92, 62, 34), dry * smooth(0.4, 0.8, spots));
        canvas.paint(
            i,
            smooth(1.0, 0.9, across),
            browned * shade,
            0.55 + 0.3 * dry,
        );
        // Its edges curl up off the ground, its veins stand out.
        canvas.raise(i, 0.0015 + curl * across * across + 0.0004 * vein);
        canvas.sink[i] = 0.0;
    }
}

/// The colours of fallen leaves, linear.
pub(super) fn leaf_palette() -> [Vec3; 6] {
    [
        srgb(150, 92, 34),
        srgb(122, 70, 30),
        srgb(176, 128, 46),
        srgb(98, 58, 30),
        srgb(140, 104, 50),
        srgb(110, 96, 44),
    ]
}

/// A thin twig or a stalk of dry grass.
pub(super) fn twig(canvas: &mut Canvas, rng: &mut Rng, start: Vec2, length: f32, thickness: f32) {
    let heading = rng.range(0.0, TAU);
    let path = wander_path(rng, start, heading, length, 0.4, 0.0, length / 8.0);
    let points: Vec<(Vec2, f32)> = path
        .iter()
        .map(|(p, along)| (*p, thickness * (1.0 - 0.5 * along / length)))
        .collect();
    let color = srgb(88, 66, 46) * rng.range(0.7, 1.2);
    along_path(
        canvas,
        &points,
        thickness * 1.5,
        |canvas, i, d, _, _, half| {
            let t = d / half.max(1e-5);
            if t < 1.0 {
                let round = (1.0 - t * t).sqrt();
                canvas.paint(i, smooth(1.0, 0.7, t), color * (0.7 + 0.3 * round), 0.75);
                canvas.raise(i, half * round);
                canvas.sink[i] = 0.0;
            } else {
                canvas.stain(i, 0.25 * (1.5 - t).max(0.0) * 2.0, Vec3::splat(0.02));
            }
        },
    );
}

/// `color` faded by sun, dust and rain: litter and broken bits that have
/// lain in the road a while, not freshly dropped.
pub(super) fn weathered(color: Vec3) -> Vec3 {
    let grey = Vec3::splat(color.dot(Vec3::new(0.2126, 0.7152, 0.0722)));
    color.lerp(grey, 0.5) * 0.85 + srgb(60, 54, 46) * 0.08
}

/// A drink can lying on its side (plain painted metal, no label).
pub(super) fn can(canvas: &mut Canvas, rng: &mut Rng, centre: Vec2) {
    let angle = rng.range(0.0, TAU);
    let (length, radius) = (0.122, 0.033);
    let crushed = rng.unit() < 0.5;
    let paint = weathered(
        [
            srgb(180, 30, 30),
            srgb(30, 70, 160),
            srgb(200, 200, 205),
            srgb(40, 130, 60),
            srgb(220, 180, 40),
        ][rng.below(5)],
    );
    let dents = rng.next();
    let mut cells = Vec::new();
    around(canvas, centre, angle, length, |i, local| {
        cells.push((i, local))
    });
    for (i, local) in cells {
        let squash = if crushed {
            1.0 - 0.35 * smooth(0.0, 0.05, 0.05 - local.x.abs())
        } else {
            1.0
        };
        let r = radius * squash;
        let (u, v) = (local.x.abs() / (length / 2.0), local.y.abs() / r);
        if u > 1.0 || v > 1.0 {
            // Its shadow on the side away from it.
            let out = ((u - 1.0).max(0.0) * length / 2.0).hypot((v - 1.0).max(0.0) * r);
            if out < 0.02 {
                canvas.stain(i, 0.45 * (1.0 - out / 0.02), Vec3::splat(0.015));
            }
            continue;
        }
        let rise = (1.0 - v * v).sqrt() * r;
        let dent = Canvas::noise_at(dents, local, 0.02, 2);
        let rim = u > 0.9;
        let color = if rim || u > 0.86 && u < 0.9 {
            srgb(190, 190, 195)
        } else {
            paint * (0.8 + 0.3 * dent)
        };
        canvas.paint(i, 1.0, color, if rim { 0.25 } else { 0.35 });
        canvas.raise(i, rise * (if crushed { 0.6 + 0.4 * dent } else { 1.0 }));
        canvas.sink[i] = 0.0;
    }
}

/// A crumpled scrap of paper, card or a wrapper.
pub(super) fn scrap(canvas: &mut Canvas, rng: &mut Rng, centre: Vec2, size: f32) {
    let angle = rng.range(0.0, TAU);
    let (w, h) = (size * rng.range(0.6, 1.0), size * rng.range(0.4, 0.8));
    let colors = [
        srgb(220, 216, 204),
        srgb(170, 130, 90),
        srgb(200, 190, 160),
        srgb(60, 90, 150),
        srgb(230, 230, 230),
    ];
    let color = weathered(colors[rng.below(colors.len())]);
    let crumple = rng.next();
    let lift = size * rng.range(0.02, 0.08);
    let outline = Outline::new(rng, 0.12);
    let mut cells = Vec::new();
    around(canvas, centre, angle, size, |i, local| {
        cells.push((i, local))
    });
    for (i, local) in cells {
        let q = Vec2::new(local.x / w * 2.0, local.y / h * 2.0);
        // A torn rectangle.
        let edge = outline.at(q.y.atan2(q.x)) * 0.92;
        let inside = q.x.abs().max(q.y.abs()) / edge;
        if inside >= 1.0 {
            if inside < 1.15 {
                canvas.stain(i, 0.3 * (1.15 - inside) / 0.15, Vec3::splat(0.02));
            }
            continue;
        }
        let folds = Canvas::noise_at(crumple, local, size * 0.15, 3);
        let grime = Canvas::noise_at(crumple ^ 1, local, size * 0.4, 2);
        let color = color * (0.75 + 0.4 * folds) * (1.0 - 0.3 * smooth(0.5, 0.9, grime));
        canvas.paint(i, smooth(1.0, 0.95, inside), color, 0.85);
        canvas.raise(i, 0.0008 + lift * folds);
        canvas.sink[i] = 0.0;
    }
}

/// A strip of tyre tread torn off a truck's tyre: black rubber with its
/// grooves, frayed steel wire at its torn ends.
pub(super) fn tyre_shred(canvas: &mut Canvas, rng: &mut Rng, start: Vec2, length: f32) {
    let half = rng.range(0.025, 0.07);
    let heading = rng.range(0.0, TAU);
    let path = wander_path(rng, start, heading, length, 0.8, 0.0, length / 12.0);
    let points: Vec<(Vec2, f32)> = path
        .iter()
        .map(|(p, along)| {
            let t = along / length;
            (*p, half * (0.55 + 0.45 * (PI * t).sin()))
        })
        .collect();
    let lift = rng.range(0.006, 0.014);
    let groove = rng.range(0.012, 0.022);
    along_path(canvas, &points, 0.03, |canvas, i, d, along, side, half| {
        let t = d / half.max(1e-5);
        if t < 1.0 {
            let across = side * d;
            // Tread grooves across it and one down the middle.
            let lug = smooth(0.25, 0.1, ((along / groove).fract() - 0.5).abs())
                * smooth(0.2, 0.3, (across / half).abs());
            let channel = smooth(0.15, 0.05, (across / half).abs());
            let low = (lug + channel).min(1.0);
            let wire = if along < 0.02 || along > length - 0.02 {
                0.3
            } else {
                0.0
            };
            let color = srgb(22, 22, 24).lerp(srgb(120, 110, 100), wire * (1.0 - low));
            canvas.paint(
                i,
                smooth(1.0, 0.85, t),
                color * (1.0 - 0.4 * low),
                0.7 - 0.2 * low,
            );
            canvas.raise(i, lift * (1.0 - 0.5 * low) * smooth(1.0, 0.6, t));
            canvas.sink[i] = 0.0;
        } else {
            canvas.stain(i, 0.45 * smooth(1.6, 1.0, t), Vec3::splat(0.012));
        }
    });
}

/// A scatter of glass or hard plastic splinters about `spread` metres
/// across: a broken lamp's or window's.
pub(super) fn shards(canvas: &mut Canvas, rng: &mut Rng, centre: Vec2, spread: f32, color: Vec3) {
    let count = (spread * spread * 1500.0) as usize + 15;
    for _ in 0..count {
        let r = spread * rng.unit().powf(1.5) * 0.5;
        let a = rng.range(0.0, TAU);
        let p = centre + Vec2::new(a.cos(), a.sin()) * r;
        let size = rng.range(0.002, 0.012) * (1.0 - r / spread);
        let s = Stone {
            centre: p,
            radius: size,
            angle: rng.range(0.0, TAU),
            stretch: rng.range(1.0, 2.5),
            height: rng.range(0.0005, 0.002),
            color: color * rng.range(0.7, 1.6),
            rough: 0.08,
            flat: true,
            shadow: 0.0,
        };
        stone(canvas, rng, &s);
    }
}
