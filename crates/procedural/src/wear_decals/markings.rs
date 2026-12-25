//! Paint and rubber on the road: worn white and peeling yellow lines, a
//! faded crosswalk, skid marks, burnout loops and an oil leak.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use super::GHOST_DASH;
use super::canvas::{
    Canvas, GroundKind, Grounds, along_path, cells, fbm, smooth, srgb, wander_path,
};
use crate::rng::Rng;

/// How worn a painted marking is.
pub(super) struct Paint {
    pub(super) color: Vec3,
    /// 0 (fresh) to 1 (nearly gone).
    pub(super) wear: f32,
    /// Cracked into flakes that lift and come away.
    pub(super) peeling: bool,
    /// 0 to 1: how much road dirt greys it.
    pub(super) dirt: f32,
}

/// Paints a marking where `cover(i)` (0 to 1) says, worn off the tops of
/// the asphalt's grains first, chipped, and (when it peels) cracked into
/// lifting flakes.
pub(super) fn paint_marking(
    canvas: &mut Canvas,
    grounds: &Grounds,
    depth_m: f32,
    paint: &Paint,
    cover: &[f32],
    extra_wear: &[f32],
) {
    let asphalt = grounds.get(GroundKind::Asphalt);
    let thickness = (0.0015 / depth_m).min(1.0);
    let (chip_edge, chip_id) = cells(canvas, 0.03, 0.01);
    let (flake_edge, flake_id) = cells(canvas, 0.03, 0.012);
    let wear_noise = canvas.noise_along(0.25, 4, 3.0, 0.0);
    let grime = canvas.noise(0.15, 4);
    for i in 0..canvas.w * canvas.h {
        let c = cover[i];
        if c <= 0.0 {
            continue;
        }
        let p = canvas.at(i);
        let ground = asphalt.read(p);
        let worn = (paint.wear + extra_wear[i] + (wear_noise[i] - 0.5) * 0.6).clamp(0.0, 1.0);
        // Worn down, the paint is left only in the hollows between the
        // grains, then only in the deepest.
        let left = smooth(worn - 0.08, worn + 0.08, 1.0 - ground.height * 0.9 - 0.05)
            .max(smooth(0.25, 0.0, worn) * 0.9);
        let chip_hash = (chip_id[i] >> 8) as f32 / (1u32 << 24) as f32;
        let chipped = chip_hash < worn * worn * 0.5 && chip_edge[i] > 0.0015;
        let mut a = c * left * if chipped { 0.0 } else { 1.0 };
        let mut lift = 0.0;
        if paint.peeling {
            let flake_hash = (flake_id[i] >> 8) as f32 / (1u32 << 24) as f32;
            let crack = smooth(0.0025, 0.0008, flake_edge[i]) * smooth(0.15, 0.4, worn);
            if flake_hash < worn * 0.45 {
                // Gone: the bare road, a paler shadow where it was.
                a *= 0.0;
                canvas.stain(i, 0.07 * c, srgb(150, 146, 136));
            } else {
                a *= 1.0 - crack;
                // Its edges curl up off the road.
                lift = smooth(0.012, 0.0, flake_edge[i]) * (1.0 - crack) * 0.0012 * worn.sqrt();
            }
        }
        if a <= 0.0 {
            continue;
        }
        let dirty = (smooth(0.35, 0.9, grime[i]) * 0.35 + ground.height * 0.08) * paint.dirt;
        let color = paint.color * (1.0 - dirty) + srgb(50, 46, 40) * dirty;
        canvas.paint(i, a, color, 0.5 + 0.2 * dirty);
        canvas.raise(i, 0.0008 * a + lift);
        if chipped {
            canvas.dig(i, thickness, depth_m);
        }
        canvas.detail[i] *= 1.0 - 0.6 * a;
    }
}

/// A line's cover across the picture: `stripes` are (middle, half-width)
/// in metres down from the top, each with a ragged edge, from `start` to
/// `end` metres along.
fn stripes_cover(canvas: &mut Canvas, stripes: &[(f32, f32)], start: f32, end: f32) -> Vec<f32> {
    let ragged = canvas.noise(0.01, 3);
    let wobble = canvas.noise_along(0.6, 2, 6.0, 0.0);
    let end_fray = canvas.noise(0.04, 3);
    (0..canvas.w * canvas.h)
        .map(|i| {
            let p = canvas.at(i);
            let ends = smooth(start - 0.01, start + 0.02, p.x + (end_fray[i] - 0.5) * 0.05)
                * smooth(end + 0.01, end - 0.02, p.x - (end_fray[i] - 0.5) * 0.05);
            stripes
                .iter()
                .map(|(middle, half)| {
                    let d = (p.y - middle - (wobble[i] - 0.5) * 0.006).abs()
                        + (ragged[i] - 0.5) * 0.004;
                    smooth(*half + 0.0015, *half - 0.0015, d)
                })
                .fold(0.0, f32::max)
                * ends
        })
        .collect()
}

pub(super) fn lane_line(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32, yellow: bool) {
    let mut rng = Rng::new(canvas.salt(), 20);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let middle = h / 2.0 + rng.range(-0.02, 0.02);
    let (stripes, start, end) = if yellow {
        // A centre line: single or double, unbroken.
        if rng.unit() < 0.6 {
            let gap = rng.range(0.09, 0.12);
            let half = rng.range(0.045, 0.055);
            (
                vec![
                    (middle - gap / 2.0 - half, half),
                    (middle + gap / 2.0 + half, half),
                ],
                -1.0,
                w + 1.0,
            )
        } else {
            (vec![(middle, rng.range(0.05, 0.065))], -1.0, w + 1.0)
        }
    } else {
        // A dash, 3 m or so.
        let length = rng.range(2.8, 3.3);
        let start = (w - length) / 2.0 + rng.range(-0.2, 0.2);
        (
            vec![(middle, rng.range(0.05, 0.075))],
            start,
            start + length,
        )
    };
    let cover = stripes_cover(canvas, &stripes, start, end);
    // Where wheels cross it, now and then, worn more.
    let crossings: Vec<f32> = (0..rng.below(3)).map(|_| rng.range(0.3, w - 0.3)).collect();
    let extra: Vec<f32> = (0..canvas.w * canvas.h)
        .map(|i| {
            let x = canvas.at(i).x;
            crossings
                .iter()
                .map(|c| 0.35 * (-((x - c) / 0.25).powi(2)).exp())
                .sum()
        })
        .collect();
    let paint = Paint {
        color: if yellow {
            srgb(226, 170, 40).lerp(srgb(210, 180, 110), rng.range(0.0, 0.4))
        } else {
            srgb(228, 228, 220)
        },
        // Worn, but still plainly a line.
        wear: if yellow {
            rng.range(0.03, 0.3)
        } else {
            rng.range(0.04, 0.22)
        },
        peeling: yellow || rng.unit() < 0.2,
        dirt: 1.0,
    };
    paint_marking(canvas, grounds, depth_m, &paint, &cover, &extra);
}

/// An old line taken off when the road was re-striped, its ghost still
/// there: ground off (a pale, rough scar sunk a millimetre or two, the
/// grinder's chatter across it, stones cut open, flecks of the old paint
/// left in its lows) or, one in three, painted out in black, the old
/// line's edges still showing through. Single or double, white or yellow,
/// it runs the decal's whole width and fades at both ends, so a road
/// chains it.
pub(super) fn ghost_line(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32, dashed: bool) {
    let mut rng = Rng::new(canvas.salt(), 28);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let middle = h / 2.0;
    let yellow = rng.unit() < 0.5;
    let half = rng.range(0.05, 0.065);
    let lines: Vec<f32> = if yellow && rng.unit() < 0.6 {
        let gap = rng.range(0.09, 0.12);
        vec![middle - gap / 2.0 - half, middle + gap / 2.0 + half]
    } else {
        vec![middle]
    };
    let blackout = rng.unit() < 0.35;
    // The grinder (or the brush) took a band a little wider than the
    // paint, over both lines of a double one.
    let band = (lines[lines.len() - 1] - lines[0]) / 2.0 + half + rng.range(0.025, 0.05);
    let old = if yellow {
        srgb(214, 176, 92)
    } else {
        srgb(220, 220, 212)
    };
    let seed = rng.next();
    let chatter = rng.range(0.012, 0.02);
    let remnant = canvas.noise(0.015, 3);
    let patchy = canvas.noise_along(0.35, 3, 3.0, 0.0);
    let grit = canvas.noise(0.005, 2);
    // A dash's ends: square, where the paint stopped, a little ragged.
    let (dash_from, dash_to) = (w / 2.0 - GHOST_DASH / 2.0, w / 2.0 + GHOST_DASH / 2.0);
    for i in 0..canvas.w * canvas.h {
        let p = canvas.at(i);
        let ends = if dashed {
            let rag = 0.01 * (grit[i] - 0.5) + 0.015 * (patchy[i] - 0.5);
            smooth(dash_from - 0.01, dash_from + 0.01, p.x + rag)
                * smooth(dash_to + 0.01, dash_to - 0.01, p.x - rag)
        } else {
            // Faded in and out over the ends, so neighbours overlap
            // smoothly.
            smooth(0.0, 0.8, p.x) * smooth(w, w - 0.8, p.x)
        };
        if ends <= 0.0 {
            continue;
        }
        // It wanders a touch (little, so chained pieces line up).
        let y = p.y - 0.008 * (fbm(p.x / 2.0, 0.0, 2, seed) - 0.5) * 2.0;
        // A ragged edge where the grinder bit unevenly.
        let edge = (y - middle).abs() - band + 0.008 * (grit[i] - 0.5);
        let inside = smooth(0.006, -0.006, edge) * ends;
        if inside <= 0.0 {
            continue;
        }
        let under_paint = lines
            .iter()
            .map(|line| smooth(1.05, 0.85, (y - line).abs() / half))
            .fold(0.0f32, f32::max);
        let patch = 0.55 + 0.6 * patchy[i];
        if blackout {
            // Black paint over it, a little smoother than the road, the old
            // line's thickness still showing through it as a faint ridge,
            // and worn through here and there to the old paint.
            canvas.paint(i, (0.8 * inside * patch).min(0.8), srgb(42, 41, 40), 0.45);
            canvas.raise(i, 0.0004 * under_paint * inside);
            if under_paint > 0.0 {
                canvas.paint(i, 0.035 * under_paint * inside, old, 0.45);
                let through = smooth(0.86, 0.95, remnant[i]) * under_paint * inside;
                canvas.paint(i, 0.45 * through, old, 0.55);
            }
        } else {
            // Ground off: the dark binder gone, paler and rough (not a
            // flat pale sticker: its grooves and cut stones show).
            canvas.paint(
                i,
                (0.45 * inside * patch).min(0.55),
                srgb(114, 111, 106),
                0.85,
            );
            canvas.detail[i] *= 1.0 - 0.3 * inside;
            // Stones cut open by the drum.
            if grit[i] > 0.72 {
                let cut = smooth(0.72, 0.85, grit[i]) * inside;
                canvas.paint(i, 0.45 * cut, srgb(158, 152, 144), 0.7);
            }
            // The grinder's chatter: fine grooves across the band.
            let phase = p.x / chatter + 1.5 * fbm(p.x / 0.2, y / 0.2, 2, seed ^ 1);
            let groove = smooth(0.55, 1.0, (phase * PI).sin().abs());
            canvas.dig(i, inside * (0.45 + 0.35 * groove), depth_m);
            // Flecks of the old paint left in the lows.
            if under_paint > 0.0 {
                let left = smooth(0.74, 0.88, remnant[i] + 0.12 * (patchy[i] - 0.5))
                    * under_paint
                    * inside;
                canvas.paint(i, 0.45 * left, old.lerp(srgb(122, 119, 114), 0.35), 0.6);
            }
        }
    }
}

pub(super) fn crosswalk(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32) {
    let mut rng = Rng::new(canvas.salt(), 21);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    // Bars along the road, across the whole picture.
    let bar = rng.range(0.4, 0.55);
    let gap = rng.range(0.45, 0.6);
    let first = rng.range(0.0, bar + gap);
    let mut stripes = Vec::new();
    let mut y = first - (bar + gap);
    while y < h + bar {
        stripes.push((y + bar / 2.0, bar / 2.0));
        y += bar + gap;
    }
    let cover = stripes_cover(
        canvas,
        &stripes,
        rng.range(0.1, 0.3),
        w - rng.range(0.1, 0.3),
    );
    // Worn most where the wheels run: two paths a car's track apart.
    let lane = rng.range(0.4, 0.6) * h;
    let extra: Vec<f32> = (0..canvas.w * canvas.h)
        .map(|i| {
            let y = canvas.at(i).y;
            [lane - 0.78, lane + 0.78]
                .iter()
                .map(|c| 0.45 * (-((y - c) / 0.3).powi(2)).exp())
                .sum()
        })
        .collect();
    let paint = Paint {
        color: srgb(230, 230, 222),
        wear: rng.range(0.1, 0.4),
        peeling: rng.unit() < 0.5,
        dirt: 1.0,
    };
    paint_marking(canvas, grounds, depth_m, &paint, &cover, &extra);
}

/// Lays rubber along `path` (metres, with how dark at each, 0 to 1): a
/// tyre `half` metres wide each side, its tread's grooves along it.
fn rubber(canvas: &mut Canvas, rng: &mut Rng, path: &[(Vec2, f32)], half: f32, darkness: f32) {
    let points: Vec<(Vec2, f32)> = path.iter().map(|(p, _)| (*p, half)).collect();
    let strength: Vec<f32> = path.iter().map(|(_, dark)| *dark).collect();
    let mut lengths = vec![0.0];
    for pair in path.windows(2) {
        let last = *lengths.last().unwrap_or(&0.0);
        lengths.push(last + pair[0].0.distance(pair[1].0));
    }
    let grooves = 3.0 + rng.below(3) as f32;
    let seed = rng.next();
    let rubber_color = srgb(16, 15, 15);
    along_path(canvas, &points, 0.02, |canvas, i, d, along, side, half| {
        let k = lengths
            .partition_point(|l| *l < along)
            .min(strength.len() - 1);
        let dark = strength[k] * darkness;
        let across = (side * d / half + 1.0) / 2.0;
        // The tread: lighter grooves along it, the shoulders darker.
        let tread = 0.65 + 0.35 * ((across * grooves * PI).sin().abs()).powf(0.5);
        let shoulder = smooth(1.0, 0.85, d / half);
        let streak = fbm(along / 0.4, across * 6.0, 3, seed);
        // Faint marks are narrower too: the tyre's middle bites first,
        // so the ends taper instead of stopping square.
        let narrow = smooth(1.0, 0.55 + 0.4 * strength[k].sqrt(), d / half);
        let a = dark * tread * shoulder * narrow * (0.55 + 0.6 * streak);
        canvas.paint(i, a.min(0.92), rubber_color, 0.55);
        canvas.detail[i] *= 1.0 - 0.5 * a;
    });
}

pub(super) fn skid_marks(canvas: &mut Canvas, grounds: &Grounds) {
    let mut rng = Rng::new(canvas.salt(), 22);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let track = TRACK;
    let middle = h / 2.0 + rng.range(-0.1, 0.1);
    // A swerve: the car slides sideways a little as it skids.
    // Along the lane: a car braking hard runs nearly straight.
    let swerve = rng.range(-0.12, 0.12);
    let bend = rng.range(-0.06, 0.06);
    let start = rng.range(0.1, 1.2);
    let end = w - rng.range(0.1, 0.8);
    let sets = 1 + usize::from(rng.unit() < 0.4);
    for set in 0..sets {
        let offset = if set == 0 { 0.0 } else { rng.range(0.15, 0.35) };
        let dark = if set == 0 { 0.7 } else { 0.4 };
        for wheel in [-0.5, 0.5] {
            // Each tyre locks and stops a little apart from the other.
            let (start, end) = (start + rng.range(-0.2, 0.2), end + rng.range(-0.15, 0.1));
            let path: Vec<(Vec2, f32)> = (0..=120)
                .map(|k| {
                    let t = k as f32 / 120.0;
                    let x = start + (end - start) * t;
                    let y = middle
                        + wheel * track
                        + swerve * smooth(0.2, 1.0, t)
                        + bend * (PI * t).sin()
                        + offset;
                    // Faint as the tyres lock, darkest as the car slows,
                    // fading out where it stopped rather than cut off.
                    let darkness =
                        smooth(0.0, 0.5, t).powi(2) * (0.6 + 0.4 * t) * smooth(1.0, 0.75, t);
                    (Vec2::new(x, y), darkness)
                })
                .collect();
            let half = rng.range(0.07, 0.1);
            let darkness = dark * rng.range(0.9, 1.1);
            rubber(canvas, &mut rng, &path, half, darkness);
        }
    }
    // An older pair crossing it, now and then.
    if rng.unit() < 0.45 {
        let angle = rng.range(0.03, 0.1) * if rng.unit() < 0.5 { 1.0 } else { -1.0 };
        let (sin, cos) = angle.sin_cos();
        let centre = Vec2::new(w * rng.range(0.4, 0.6), h / 2.0);
        for wheel in [-0.5, 0.5] {
            let path: Vec<(Vec2, f32)> = (0..=100)
                .map(|k| {
                    let t = k as f32 / 100.0;
                    let x = (t - 0.5) * w * 0.8;
                    let y = wheel * track;
                    let p = centre + Vec2::new(x * cos - y * sin, x * sin + y * cos);
                    (p, smooth(0.0, 0.35, t) * smooth(1.0, 0.65, t))
                })
                .collect();
            rubber(canvas, &mut rng, &path, 0.08, 0.3);
        }
    }
}

/// Metres between a car's left and right tyres, as its skids lie.
const TRACK: f32 = 1.55;

/// A car's tyres sliding wide round a bend: two thin, scuffed lines of
/// rubber a car's track apart (sometimes two where the tread's ribs bit),
/// broken where the tyres gripped again for a moment, striped across at
/// a slant by the tread scraping sideways, the outer tyre's (the
/// picture's top, carrying the car's weight) darker, with a crisp outer
/// edge and a feathered inner one. They fade in and out at the decal's
/// ends, so a slide's few pieces chain.
pub(super) fn bend_skids(canvas: &mut Canvas, grounds: &Grounds) {
    let mut rng = Rng::new(canvas.salt(), 27);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let middle = h / 2.0;
    // How hard this car slid.
    let hard = rng.range(0.6, 1.0);
    let patchy = canvas.noise_along(0.25, 3, 2.0, 0.0);
    let scuffs = canvas.noise(0.05, 2);
    let rubber_color = srgb(18, 17, 16);
    struct Track {
        centre: f32,
        half: f32,
        dark: f32,
        slant: f32,
        spacing: f32,
        seed: u64,
        // Where the tyre gripped again for a moment: plain road.
        gaps: Vec<f32>,
        cut: f32,
    }
    let mut tracks = Vec::new();
    // Now and then a second car's fainter pair beside the first.
    let cars = 1 + usize::from(rng.unit() < 0.35);
    for car in 0..cars {
        let shift = if car == 0 { 0.0 } else { rng.range(0.2, 0.45) };
        let faint = if car == 0 { 1.0 } else { rng.range(0.4, 0.6) };
        // The tread scrapes sideways, so its stripes cross the band.
        let slant = rng.range(0.45, 0.8);
        for (outer, side) in [(true, -1.0f32), (false, 1.0)] {
            // A thin line, or two where the tread's ribs bit hardest.
            let ribs = 1 + usize::from(rng.unit() < 0.4);
            for rib in 0..ribs {
                let apart = if rib == 0 {
                    0.0
                } else {
                    rng.range(0.07, 0.12) * side
                };
                tracks.push(Track {
                    centre: middle + side * TRACK / 2.0 + shift + apart + rng.range(-0.015, 0.015),
                    half: rng.range(0.05, 0.09) * if rib == 0 { 1.0 } else { 0.7 },
                    dark: faint
                        * hard
                        * if outer { 1.0 } else { rng.range(0.5, 0.7) }
                        * if rib == 0 { 1.0 } else { 0.7 },
                    slant: slant + rng.range(-0.08, 0.08),
                    spacing: rng.range(0.03, 0.05),
                    seed: rng.next(),
                    gaps: canvas.noise_along(0.3, 2, 3.0, 0.0),
                    cut: rng.range(0.3, 0.45),
                });
            }
        }
    }
    let oil = canvas.noise_along(0.3, 3, 5.0, 0.0);
    for i in 0..canvas.w * canvas.h {
        let p = canvas.at(i);
        // Faded in and out over the ends, so neighbours overlap smoothly.
        let ends = smooth(0.0, 0.8, p.x) * smooth(w, w - 0.8, p.x);
        if ends <= 0.0 {
            continue;
        }
        // Down the lane's middle between the wheels, cars' oil drips: dark
        // and glossy in patches, not rubber.
        let drips = smooth(0.3, 0.06, (p.y - middle).abs()) * smooth(0.55, 0.8, oil[i]) * ends;
        if drips > 0.0 {
            canvas.paint(i, 0.35 * drips, srgb(24, 21, 17), 0.2);
        }
        for track in &tracks {
            // Each band wanders a touch (little, so pieces chained round a
            // bend line up) and swells where the slide bit harder.
            let wander = 0.015 * (fbm(p.x / 1.8, 0.0, 2, track.seed) - 0.5) * 2.0;
            let swell = 0.92 + 0.12 * fbm(p.x / 0.9, 3.0, 2, track.seed);
            let half = track.half * swell;
            // Signed across the band, the outside (the top) below 0.
            let s = (p.y - track.centre - wander) / half;
            if s.abs() >= 1.0 {
                continue;
            }
            let across = smooth(-1.0, -0.8, s) * smooth(1.0, 0.1, s);
            let (sin, cos) = track.slant.sin_cos();
            let phase = (p.x * cos + p.y * sin) / track.spacing
                + 2.0 * fbm(p.x / 0.3, p.y / 0.3, 2, track.seed ^ 1);
            let stripe = 0.6 + 0.4 * (phase * TAU).sin().abs().powf(0.6);
            let broken = smooth(track.cut, track.cut + 0.15, track.gaps[i]);
            let a = track.dark
                * ends
                * across
                * stripe
                * broken
                * (0.78 + 0.3 * patchy[i]).min(1.0)
                * (0.8 + 0.3 * scuffs[i]);
            // Polished glossy where the tread scraped hardest, in its
            // middle; matte with rubber dust out to its edges and between
            // the stripes.
            let polish =
                smooth(0.85, 0.15, s.abs()) * smooth(0.75, 0.95, stripe) * (0.6 + 0.4 * scuffs[i]);
            let rough = 0.88 - 0.45 * polish;
            canvas.paint(i, (1.6 * a).min(0.85), rubber_color, rough);
            canvas.detail[i] *= 1.0 - 0.45 * a;
            // Rubber dust at its edges: a pale grey matte haze.
            let fringe =
                smooth(0.55, 0.95, s.abs()) * track.dark * ends * broken * (0.4 + 0.6 * patchy[i]);
            canvas.paint(i, 0.12 * fringe, srgb(70, 68, 66), 0.95);
        }
    }
}

pub(super) fn burnout(canvas: &mut Canvas, grounds: &Grounds) {
    let mut rng = Rng::new(canvas.salt(), 23);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let centre = Vec2::new(w / 2.0, h / 2.0);
    let loops = 2 + rng.below(4);
    for _ in 0..loops {
        // Each loop a little off the last, drifting, not quite round.
        let c = centre + Vec2::new(rng.range(-0.35, 0.35), rng.range(-0.35, 0.35));
        let r = rng.range(0.9, 1.5);
        let squash = rng.range(0.8, 1.0);
        let turn = rng.range(0.0, TAU);
        let sweep = rng.range(1.2, 2.0) * TAU;
        let drift = Vec2::new(rng.range(-0.15, 0.15), rng.range(-0.15, 0.15));
        let start = rng.range(0.0, TAU);
        let wobble = rng.next();
        let (s, co) = turn.sin_cos();
        let point = |t: f32| {
            let a = start + sweep * t;
            let rr = r * (1.0 + 0.05 * (fbm(t * 6.0, 0.0, 2, wobble) - 0.5));
            let local = Vec2::new(a.cos() * rr, a.sin() * rr * squash);
            c + drift * t + Vec2::new(local.x * co - local.y * s, local.x * s + local.y * co)
        };
        let half = rng.range(0.09, 0.13);
        let darkness = rng.range(0.5, 0.85);
        // Drawn in pieces of under a turn, each fading in and out over
        // the last, so a loop that runs over itself has no seam where
        // one lap meets the next.
        let piece = 0.75 * TAU / sweep;
        let mut from = 0.0;
        while from < 1.0 {
            let to = (from + piece).min(1.0);
            let path: Vec<(Vec2, f32)> = (0..=120)
                .map(|k| {
                    let local = k as f32 / 120.0;
                    let t = from + (to - from) * local;
                    let ends = smooth(0.0, 0.2, t) * smooth(1.0, 0.8, t);
                    let lap_in = if from > 0.0 {
                        smooth(0.0, 0.33, local)
                    } else {
                        1.0
                    };
                    let lap_out = if to < 1.0 {
                        smooth(1.0, 0.67, local)
                    } else {
                        1.0
                    };
                    (point(t), ends * lap_in * lap_out)
                })
                .collect();
            rubber(canvas, &mut rng, &path, half, darkness);
            if to >= 1.0 {
                break;
            }
            from += piece * 0.67;
        }
    }
    // A haze of rubber dust over the middle.
    let haze = canvas.noise(0.4, 4);
    for (i, value) in haze.iter().enumerate() {
        let d = canvas.at(i).distance(centre) / (w.min(h) * 0.5);
        canvas.stain(i, 0.18 * smooth(1.0, 0.3, d) * value, srgb(20, 19, 19));
    }
}

pub(super) fn oil_stain(canvas: &mut Canvas, grounds: &Grounds) {
    let mut rng = Rng::new(canvas.salt(), 24);
    let asphalt = grounds.get(GroundKind::Asphalt);
    canvas.lay_grain(asphalt, 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let centre = Vec2::new(w * rng.range(0.4, 0.6), h * rng.range(0.4, 0.6));
    // A main pool from a few soaked blobs, and drips leading away where
    // the car moved off.
    let mut blobs: Vec<(Vec2, f32)> = (0..3 + rng.below(4))
        .map(|_| {
            (
                centre + Vec2::new(rng.range(-0.25, 0.25), rng.range(-0.25, 0.25)),
                rng.range(0.12, 0.35),
            )
        })
        .collect();
    let heading = rng.range(0.0, TAU);
    let drip_length = rng.range(0.4, 0.8);
    let drips = wander_path(&mut rng, centre, heading, drip_length, 0.3, 0.0, 0.05);
    for (p, along) in drips.iter().skip(2) {
        if rng.unit() < 0.7 {
            blobs.push((
                *p + Vec2::new(rng.range(-0.02, 0.02), rng.range(-0.02, 0.02)),
                0.02 + 0.04 * rng.unit() * (1.0 - along),
            ));
        }
    }
    for _ in 0..12 + rng.below(20) {
        let a = rng.range(0.0, TAU);
        let r = rng.range(0.3, 0.75);
        blobs.push((
            centre + Vec2::new(a.cos(), a.sin()) * r,
            rng.range(0.006, 0.025),
        ));
    }
    let fray = canvas.noise(0.05, 4);
    let film = canvas.noise(0.07, 3);
    let fresh = rng.range(0.3, 1.0);
    let oil = srgb(14, 11, 9);
    let mut field = vec![0.0f32; canvas.w * canvas.h];
    for (i, value) in field.iter_mut().enumerate() {
        let p = canvas.at(i);
        *value = blobs
            .iter()
            .map(|(c, r)| (-(p.distance_squared(*c)) / (r * r)).exp())
            .sum::<f32>()
            + (fray[i] - 0.5) * 0.3;
    }
    for i in 0..canvas.w * canvas.h {
        let f = field[i];
        if f < 0.25 {
            continue;
        }
        let p = canvas.at(i);
        let ground = asphalt.read(p);
        // Soaked in, darkest in the hollows, the grains' tops lighter.
        let soaked = smooth(0.25, 0.7, f);
        let ring = smooth(0.25, 0.32, f) * smooth(0.45, 0.32, f);
        let a = (0.5 + 0.4 * soaked) * (1.0 - 0.3 * ground.height) + ring * 0.3;
        let wet = smooth(0.8, 1.4, f) * fresh;
        canvas.paint(i, a.min(0.95), oil, 0.75 - 0.6 * wet);
        if wet > 0.05 {
            // A rainbow film on the fresh oil: its colour from the film's
            // thickness.
            let thick = film[i] * 3.0 + f * 0.5;
            let rainbow = Vec3::new(
                (thick * TAU).cos() * 0.5 + 0.5,
                (thick * TAU + 2.1).cos() * 0.5 + 0.5,
                (thick * TAU + 4.2).cos() * 0.5 + 0.5,
            );
            let sheen = wet * 0.22 * smooth(0.3, 0.7, film[i]);
            canvas.color[i] = canvas.color[i] * (1.0 - sheen) + rainbow * 0.25 * sheen;
            canvas.detail[i] *= 1.0 - 0.7 * wet;
        }
    }
}

/// Metres from a lane's middle to each of its wheel paths (a car's track
/// is about 1.55 to 1.8 m).
pub(super) const WHEEL_PATH: f32 = 0.85;

/// A lane's two wheel paths worn by years of traffic: darker with rubber
/// and oil, polished smooth, the binder worn off the odd stone, sunk a
/// little into ruts, with oil drips between them down the lane's middle.
/// Real wheel paths aren't even bands: each comes and goes in uneven
/// worn patches, stronger in one path than the other, with plain road
/// between. The picture's width runs down the lane, its middle the
/// lane's middle; it fades out raggedly at both ends, so a road chains
/// them.
pub(super) fn wheel_ruts(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32) {
    let mut rng = Rng::new(canvas.salt(), 26);
    let asphalt = grounds.get(GroundKind::Asphalt);
    canvas.lay_grain(asphalt, 0.6);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let middle = h / 2.0;
    // How worn this stretch is; each wheel path wears in its own
    // patches (the nearside one, with more water and weaker ground under
    // it, often more), with bare road between them.
    let worn = rng.range(0.4, 0.8);
    let paths = [rng.range(0.55, 1.0), rng.range(0.55, 1.0)];
    let patches = [
        canvas.noise_along(0.9, 3, 6.0, 0.0),
        canvas.noise_along(0.9, 3, 6.0, 0.0),
    ];
    let cuts = [rng.range(0.3, 0.5), rng.range(0.3, 0.5)];
    let ragged = canvas.noise(0.5, 2);
    let streaks = canvas.noise_along(0.1, 3, 4.0, 0.0);
    let stones = canvas.noise(0.012, 2);
    let seeds = [rng.next(), rng.next()];
    let halves = [rng.range(0.22, 0.3), rng.range(0.22, 0.3)];
    let offsets = [rng.range(-0.08, 0.08), rng.range(-0.08, 0.08)];
    for i in 0..canvas.w * canvas.h {
        let p = canvas.at(i);
        // Faded in and out raggedly over the ends.
        let reach = 0.8 + 0.9 * ragged[i];
        let ends = smooth(0.0, reach, p.x) * smooth(w, w - reach, p.x);
        if ends <= 0.0 {
            continue;
        }
        for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            // Worn in patches: under its cut, plain road.
            let patch = smooth(cuts[k], cuts[k] + 0.3, patches[k][i]);
            let strength = worn * paths[k] * ends * patch;
            if strength <= 0.0 {
                continue;
            }
            // Each wheel path wanders a little down the lane.
            let wander = 0.05 * (fbm(p.x / 1.5, 0.0, 2, seeds[k]) - 0.5) * 2.0;
            let centre = middle + side * WHEEL_PATH + offsets[k] + wander;
            let d = (p.y - centre).abs() / halves[k];
            if d >= 1.0 {
                continue;
            }
            // Softest at its edges, most worn in the middle of the tyre's
            // track, a little streaked down the lane.
            let across = smooth(1.0, 0.35, d);
            let a = strength * across * (0.8 + 0.3 * streaks[i]);
            // Rubber and oil darken it a little; traffic polishes it
            // smoother.
            canvas.paint(i, (0.7 * a).min(0.45), srgb(44, 43, 41), 0.5);
            canvas.detail[i] *= 1.0 - 0.4 * a;
            // A shallow rut, deepest under the tyres.
            canvas.dig(i, 0.6 * a * (1.0 - d * d), depth_m);
            // The binder worn off the odd stone: pale, polished aggregate.
            if stones[i] > 0.83 && a > 0.25 {
                let shine = smooth(0.83, 0.9, stones[i]) * a;
                canvas.paint(i, 0.5 * shine, srgb(118, 114, 108), 0.35);
                canvas.raise(i, 0.0006 * shine);
            }
        }
    }
    // Oil dripped down the lane's middle, between the wheel paths: drops
    // and short smears, thicker where cars wait.
    let drips = 6 + rng.below(18);
    for _ in 0..drips {
        let at = Vec2::new(
            rng.range(0.4, w - 0.4),
            middle + rng.range(-0.35, 0.35) * rng.unit(),
        );
        let reach = rng.range(0.02, 0.06);
        let stretch = rng.range(1.0, 2.5);
        let (x0, y0, x1, y1) = canvas.window(at, Vec2::new(reach * stretch, reach));
        for y in y0..y1 {
            for x in x0..x1 {
                let i = y * canvas.w + x;
                let q = canvas.at(i) - at;
                let d = Vec2::new(q.x / stretch, q.y).length() / reach;
                if d < 1.0 {
                    canvas.paint(i, 0.55 * smooth(1.0, 0.3, d), srgb(14, 13, 12), 0.3);
                }
            }
        }
    }
}

/// Wear over a road's painted line, laid over it (the line down its
/// middle, a double one's both lines too): the paint faded and dirtied
/// towards the asphalt, unevenly along it, and chipped through to the
/// asphalt in clusters where wheels cross it, fading out at both ends so
/// pieces overlap along a line.
pub(super) fn paint_wear(canvas: &mut Canvas, grounds: &Grounds, depth_m: f32) {
    let asphalt = grounds.get(GroundKind::Asphalt);
    let (w, h) = (canvas.width_m(), canvas.height_m());
    let middle = h / 2.0;
    let band = 0.2;
    let patchy = canvas.noise_along(0.5, 3, 3.0, 0.0);
    let chips = canvas.noise(0.01, 2);
    let clusters = canvas.noise_along(0.25, 3, 2.0, 0.0);
    let grime = srgb(72, 68, 62);
    for i in 0..canvas.w * canvas.h {
        let p = canvas.at(i);
        let ends = smooth(0.0, 0.7, p.x) * smooth(w, w - 0.7, p.x);
        let inside = smooth(band, band - 0.05, (p.y - middle).abs()) * ends;
        if inside <= 0.0 {
            continue;
        }
        let ground = asphalt.read(p);
        // Faded and dirty: the asphalt's tone over it, more in places.
        let fade = (0.2 + 0.35 * patchy[i]) * inside;
        canvas.paint(i, fade, ground.color.lerp(grime, 0.35), 0.85);
        // Chipped through, in clusters.
        let through = 0.74 - 0.3 * clusters[i] * clusters[i];
        if chips[i] > through {
            let gone = smooth(through, through + 0.04, chips[i]) * inside;
            canvas.paint(i, 0.97 * gone, ground.color * 0.9, 0.92);
            canvas.dig(i, gone, depth_m);
            canvas.detail[i] = ground.lean * 0.6;
        }
    }
}
