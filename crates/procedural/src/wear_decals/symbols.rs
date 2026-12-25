//! Pavement words and symbols in worn road paint: lane arrows (through,
//! turn, through with a turn, left or right, U-turn, and the long curved
//! arrow where a lane ends and merges), the words ONLY, STOP and SCHOOL in the
//! tall, narrow letters a driver reads at a shallow angle, a railroad
//! crossing's X and Rs, a shared-lane bicycle with its chevrons, a yield
//! line's teeth and a lane's diamond. Sizes are the US marking manual's
//! (MUTCD part 3, or a little smaller where a city street's lane needs).
//!
//! On the picture, X runs the way traffic goes (an arrow points to +X, a
//! word's letters stand with their tops toward +X) and Y across the lane
//! towards the driver's right, so a word reads from the driver's left to
//! right; each shape is centred across its picture, as in a lane.

use glam::Vec2;

use super::canvas::{Canvas, GroundKind, Grounds, smooth, srgb};
use super::markings::{Paint, paint_marking};
use crate::rng::Rng;
use crate::street_kit::stencil::{LETTER_WIDTH, strokes};

/// Metres a shape keeps in from its picture's edges.
pub(super) const MARGIN: f32 = 0.1;
/// Lane arrows: the shaft's half-width, the head's half-width and length.
const SHAFT: f32 = 0.125;
const HEAD: f32 = 0.45;
const HEAD_LONG: f32 = 0.95;
/// A turn's bend: the radius of the shaft's middle round it.
const BEND: f32 = 0.5;
/// Pavement letters: 2.44 m (8 ft) tall, each this wide, this far apart,
/// their upright strokes this wide.
pub(super) const LETTER_TALL: f32 = 2.44;
pub(super) const LETTER_WIDE: f32 = 0.42;
pub(super) const LETTER_GAP: f32 = 0.12;
const LETTER_STROKE: f32 = 0.11;
/// The picture a word of `letters` pavement letters needs: metres along
/// and across.
pub(super) const fn word_metres(letters: u8) -> [f32; 2] {
    let n = letters as f32;
    [
        LETTER_TALL + 2.0 * MARGIN,
        n * LETTER_WIDE + (n - 1.0) * LETTER_GAP + 2.0 * MARGIN,
    ]
}
/// The wheel paths in a lane, either side of its middle, where paint
/// across it wears first.
const WHEEL_PATH: f32 = 0.78;

/// A painted shape's piece, in metres on the picture.
#[derive(Clone, Debug)]
pub(super) enum Part {
    /// A polygon, its corners round it either way.
    Polygon(Vec<Vec2>),
    /// A stroke from `a` to `b`, `half` wide each side, with round ends.
    Stroke { a: Vec2, b: Vec2, half: f32 },
    /// A ring round `middle` from `inner` to `outer` (metres across the
    /// lane), drawn `stretch` times longer along it.
    Ring {
        middle: Vec2,
        inner: f32,
        outer: f32,
        stretch: f32,
    },
}

impl Part {
    /// A bar from `a` to `b`, `half` wide each side, its ends square and
    /// run `half` past them.
    fn bar(a: Vec2, b: Vec2, half: f32) -> Part {
        let along = (b - a).normalize_or_zero() * half;
        let across = along.perp();
        Part::Polygon(vec![
            a - along - across,
            b + along - across,
            b + along + across,
            a - along + across,
        ])
    }

    /// How far `p` is outside it (below 0 inside).
    fn distance(&self, p: Vec2) -> f32 {
        match self {
            Part::Polygon(corners) => {
                let mut nearest = f32::MAX;
                let mut inside = false;
                for k in 0..corners.len() {
                    let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
                    nearest = nearest.min(to_segment(p, a, b));
                    if (a.y > p.y) != (b.y > p.y)
                        && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y)
                    {
                        inside = !inside;
                    }
                }
                if inside { -nearest } else { nearest }
            }
            Part::Stroke { a, b, half } => to_segment(p, *a, *b) - half,
            Part::Ring {
                middle,
                inner,
                outer,
                stretch,
            } => {
                let d = p - *middle;
                let r = Vec2::new(d.x / stretch, d.y).length();
                (r - outer).max(inner - r)
            }
        }
    }

    /// The box it lies in: its least and greatest corners.
    fn reach(&self) -> (Vec2, Vec2) {
        match self {
            Part::Polygon(corners) => corners.iter().fold(
                (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
                |(lo, hi), &p| (lo.min(p), hi.max(p)),
            ),
            Part::Stroke { a, b, half } => (a.min(*b) - *half, a.max(*b) + *half),
            Part::Ring {
                middle,
                outer,
                stretch,
                ..
            } => {
                let r = Vec2::new(outer * stretch, *outer);
                (*middle - r, *middle + r)
            }
        }
    }

    /// The same mirrored across a picture `height` metres tall (a left
    /// turn to a right one).
    fn mirrored(&self, height: f32) -> Part {
        let flip = |p: Vec2| Vec2::new(p.x, height - p.y);
        match self {
            Part::Polygon(corners) => Part::Polygon(corners.iter().map(|&p| flip(p)).collect()),
            Part::Stroke { a, b, half } => Part::Stroke {
                a: flip(*a),
                b: flip(*b),
                half: *half,
            },
            Part::Ring {
                middle,
                inner,
                outer,
                stretch,
            } => Part::Ring {
                middle: flip(*middle),
                inner: *inner,
                outer: *outer,
                stretch: *stretch,
            },
        }
    }
}

fn to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// A straight arrow along the picture's middle `y` from `tail` to its
/// tip at `tip`.
fn straight(y: f32, tail: f32, tip: f32) -> Vec<Part> {
    let base = tip - HEAD_LONG;
    vec![
        Part::bar(Vec2::new(tail + SHAFT, y), Vec2::new(base + 0.05, y), SHAFT),
        Part::Polygon(vec![
            Vec2::new(base, y - HEAD),
            Vec2::new(tip, y),
            Vec2::new(base, y + HEAD),
        ]),
    ]
}

/// A straight shaft along `y` from the picture's tail to `start`, where a
/// bend takes over: its square end stops at `start`, flush with the
/// bend's first stroke, so the two make one smooth edge.
fn stem(y: f32, start: f32) -> Part {
    Part::bar(
        Vec2::new(MARGIN + SHAFT, y),
        Vec2::new(start - SHAFT, y),
        SHAFT,
    )
}

/// A shaft turning off to the driver's left (toward the picture's top)
/// from `from` (along the picture, at its middle `y`), round a bend, to a
/// head pointing straight across.
fn turn(from: Vec2) -> Vec<Part> {
    let centre = from - Vec2::Y * BEND;
    let mut parts: Vec<Part> = (0..8)
        .map(|k| {
            let at = |k: usize| {
                let a = std::f32::consts::FRAC_PI_2 * k as f32 / 8.0;
                centre + BEND * Vec2::new(a.sin(), a.cos())
            };
            Part::Stroke {
                a: at(k),
                b: at(k + 1),
                half: SHAFT,
            }
        })
        .collect();
    let base = centre + Vec2::X * BEND;
    parts.push(Part::Polygon(vec![
        base - Vec2::X * HEAD + Vec2::Y * 0.02,
        base - Vec2::Y * HEAD_LONG,
        base + Vec2::X * HEAD + Vec2::Y * 0.02,
    ]));
    parts
}

/// A through arrow on a picture `width` metres along and `height` across.
pub(super) fn through_arrow(width: f32, height: f32) -> Vec<Part> {
    straight(height / 2.0, MARGIN, width - MARGIN)
}

/// A turn arrow, to the left or (`right`) the right, on a picture
/// `width` by `height`: a short shaft, then a bend to a head straight
/// across the lane.
pub(super) fn turn_arrow(width: f32, height: f32, right: bool) -> Vec<Part> {
    // The shaft runs in the picture's lower part, the head points up it.
    let y = MARGIN + HEAD_LONG + BEND;
    let start = width - MARGIN - BEND - HEAD - 0.3;
    let mut parts = vec![stem(y, start)];
    parts.extend(turn(Vec2::new(start, y)));
    mirror_for(parts, height, right)
}

/// A through arrow with a turn off it, to the left or (`right`) right.
pub(super) fn through_turn_arrow(width: f32, height: f32, right: bool) -> Vec<Part> {
    let y = MARGIN + HEAD_LONG + BEND;
    let mut parts = straight(y, MARGIN, width - MARGIN);
    parts.extend(turn(Vec2::new(0.75, y)));
    mirror_for(parts, height, right)
}

/// A lane arrow splitting into a left and a right turn, on a picture
/// `width` by `height`: a shaft up the lane's middle, then a turn each
/// way.
pub(super) fn left_right_arrow(width: f32, height: f32) -> Vec<Part> {
    let y = height / 2.0;
    let start = width - MARGIN - BEND - HEAD - 0.3;
    let mut parts = vec![stem(y, start)];
    let left = turn(Vec2::new(start, y));
    parts.extend(left.iter().map(|p| p.mirrored(height)));
    parts.extend(left);
    parts
}

/// A U-turn arrow on a picture `width` by `height`: a shaft, a half
/// turn to the driver's left and a short way back to a head pointing
/// back down the lane.
pub(super) fn u_turn_arrow(width: f32, height: f32) -> Vec<Part> {
    const ROUND: f32 = 0.45;
    let y = height - MARGIN - SHAFT;
    let start = width - MARGIN - SHAFT - ROUND;
    let mut parts = vec![stem(y, start)];
    let centre = Vec2::new(start, y - ROUND);
    let at = |k: usize| {
        let a = std::f32::consts::PI * k as f32 / 12.0;
        centre + ROUND * Vec2::new(a.sin(), a.cos())
    };
    parts.extend((0..12).map(|k| Part::Stroke {
        a: at(k),
        b: at(k + 1),
        half: SHAFT,
    }));
    // Back the other way to the head.
    let back = y - 2.0 * ROUND;
    let tip = (start - HEAD_LONG - 0.35).max(MARGIN);
    let base = tip + HEAD_LONG;
    // Square on where the half turn ends, as the stem is where it starts.
    parts.push(Part::bar(
        Vec2::new(start - SHAFT, back),
        Vec2::new(base - 0.05, back),
        SHAFT,
    ));
    parts.push(Part::Polygon(vec![
        Vec2::new(base, back - HEAD),
        Vec2::new(tip, back),
        Vec2::new(base, back + HEAD),
    ]));
    parts
}

/// A lane-reduction arrow, sweeping to the driver's left or (`right`)
/// right, on a picture `width` by `height`: a shaft curving smoothly
/// across from one side of the lane to the other, then a head pointing on
/// along it.
pub(super) fn merge_arrow(width: f32, height: f32, right: bool) -> Vec<Part> {
    let (from, to) = (height - MARGIN - SHAFT, MARGIN + HEAD);
    let base = width - MARGIN - HEAD_LONG;
    let tail = MARGIN + SHAFT;
    let at = |t: f32| {
        let s = t * t * (3.0 - 2.0 * t);
        Vec2::new(tail + (base - tail) * t, from + (to - from) * s)
    };
    let mut parts: Vec<Part> = (0..16)
        .map(|k| Part::Stroke {
            a: at(k as f32 / 16.0),
            b: at((k + 1) as f32 / 16.0),
            half: SHAFT,
        })
        .collect();
    parts.push(Part::Polygon(vec![
        Vec2::new(base, to - HEAD),
        Vec2::new(width - MARGIN, to),
        Vec2::new(base, to + HEAD),
    ]));
    mirror_for(parts, height, right)
}

fn mirror_for(parts: Vec<Part>, height: f32, right: bool) -> Vec<Part> {
    if right {
        parts.iter().map(|p| p.mirrored(height)).collect()
    } else {
        parts
    }
}

/// `text` in pavement letters ([`LETTER_TALL`] tall, [`LETTER_WIDE`]
/// wide), starting at `along` and centred across a picture `height`
/// across: the street kit's stroke font, stretched along the road so its
/// cross strokes come out thick, as drivers see them foreshortened.
pub(super) fn word(text: &str, along: f32, height: f32) -> Vec<Part> {
    let n = text.chars().count() as f32;
    let wide = n * LETTER_WIDE + (n - 1.0) * LETTER_GAP;
    let first = (height - wide) / 2.0;
    let mut parts = Vec::new();
    for (k, letter) in text.chars().enumerate() {
        let left = first + k as f32 * (LETTER_WIDE + LETTER_GAP);
        parts.extend(letter_parts(
            letter,
            Vec2::new(along, left),
            LETTER_TALL,
            LETTER_WIDE,
        ));
    }
    parts
}

/// The strokes of `letter`, its foot's left corner at `at` (along, across)
/// on the picture, `tall` along it and `wide` across.
fn letter_parts(letter: char, at: Vec2, tall: f32, wide: f32) -> Vec<Part> {
    // Drawn at the letter's own proportions (`wide` across, as tall as the
    // font draws it), then stretched to `tall`.
    let own = wide / LETTER_WIDTH as f32;
    let stretch = tall / own;
    let half = LETTER_STROKE / 2.0;
    // Font coordinates to the letter's own metres: X across (the reading
    // way), Y up it; pulled in half a stroke so the strokes keep inside.
    let local = |(x, y): (f64, f64)| {
        Vec2::new(
            half + x as f32 * (wide - 2.0 * half) / LETTER_WIDTH as f32,
            half + y as f32 * (own - 2.0 * half),
        )
    };
    // Up the letter is along the picture, its reading way across it.
    let place = |p: Vec2| at + Vec2::new(p.y * stretch, p.x);
    let mut parts = Vec::new();
    for line in strokes(letter) {
        let closed = line.len() > 2 && line.first() == line.last();
        let last = line.len().saturating_sub(2);
        for (k, pair) in line.windows(2).enumerate() {
            let (a, b) = (local(pair[0]), local(pair[1]));
            let along = (b - a).normalize_or_zero() * half;
            let across = along.perp();
            // Run on past a free end so it's square to the stroke; at a
            // bend a disc rounds the join instead, so no corner sticks out
            // (stretched, it would be a long spike).
            let start = if k == 0 && !closed { along } else { Vec2::ZERO };
            let end = if k == last && !closed {
                along
            } else {
                Vec2::ZERO
            };
            parts.push(Part::Polygon(
                [
                    a - start - across,
                    b + end - across,
                    b + end + across,
                    a - start + across,
                ]
                .into_iter()
                .map(place)
                .collect(),
            ));
        }
        let bends = if closed {
            &line[..line.len() - 1]
        } else {
            &line[1..line.len() - 1]
        };
        for &point in bends {
            let middle = local(point);
            parts.push(Part::Polygon(
                (0..12)
                    .map(|k| {
                        let turn = std::f32::consts::TAU * k as f32 / 12.0;
                        place(middle + Vec2::new(turn.cos(), turn.sin()) * half)
                    })
                    .collect(),
            ));
        }
    }
    parts
}

/// A railroad crossing ahead: a big X across the lane with an R either
/// side of its middle, on a picture `width` along and `height` across.
pub(super) fn railroad(width: f32, height: f32) -> Vec<Part> {
    let (x0, x1) = (MARGIN + 0.4, width - MARGIN - 0.4);
    let (y0, y1) = (MARGIN + 0.35, height - MARGIN - 0.35);
    let half = 0.2;
    let mut parts = vec![
        Part::bar(Vec2::new(x0, y0), Vec2::new(x1, y1), half),
        Part::bar(Vec2::new(x0, y1), Vec2::new(x1, y0), half),
    ];
    let (tall, wide) = (1.8, 0.42);
    let foot = width / 2.0 - tall / 2.0;
    for left in [MARGIN + 0.2, height - MARGIN - 0.2 - wide] {
        parts.extend(letter_parts('R', Vec2::new(foot, left), tall, wide));
    }
    parts
}

/// A shared-lane marking: a bicycle seen from the side, lying along the
/// lane, and two chevrons ahead of it, on a picture `width` along and
/// `height` across.
pub(super) fn sharrow(width: f32, height: f32) -> Vec<Part> {
    // The bicycle in metres, X the way it faces, Y up it, its wheels on
    // the ground at 0, laid along the lane stretched `STRETCH` times and
    // its top towards the picture's top (the driver's left).
    const STRETCH: f32 = 1.25;
    let middle = height / 2.0;
    let bike = |x: f32, y: f32| Vec2::new(MARGIN + (x + 0.645) * STRETCH, middle + 0.31 - y);
    let mut parts = Vec::new();
    let (rear, front, crank) = ((-0.38, 0.28), (0.38, 0.28), (0.0, 0.28));
    let (saddle, head_tube) = ((-0.12, 0.6), (0.25, 0.6));
    for (a, b) in [
        (rear, crank),
        (crank, saddle),
        (saddle, rear),
        (saddle, head_tube),
        (head_tube, crank),
        (head_tube, front),
        // The saddle and the handlebars.
        ((-0.2, 0.62), (-0.04, 0.62)),
        ((0.25, 0.6), (0.18, 0.68)),
    ] {
        parts.push(Part::Stroke {
            a: bike(a.0, a.1),
            b: bike(b.0, b.1),
            half: 0.032,
        });
    }
    for hub in [rear, front] {
        parts.push(Part::Ring {
            middle: bike(hub.0, hub.1),
            inner: 0.2,
            outer: 0.265,
            stretch: STRETCH,
        });
    }
    // Two chevrons pointing the way traffic goes.
    for tip in [width - MARGIN - 0.55, width - MARGIN - 0.05] {
        let (wing, back) = (height / 2.0 - MARGIN - 0.05, 0.42);
        let apex = Vec2::new(tip, middle);
        for side in [-1.0, 1.0] {
            parts.push(Part::bar(
                apex - Vec2::X * 0.06,
                apex + Vec2::new(-back, side * wing),
                0.07,
            ));
        }
    }
    parts
}

/// A yield line: a row of triangles across the lane pointing back at the
/// traffic coming up to it, on a picture `width` along and `height`
/// across: 450 mm bases 150 mm apart, 600 mm long.
pub(super) fn yield_teeth(width: f32, height: f32) -> Vec<Part> {
    let (base, gap) = (0.45, 0.15);
    let count = ((height - 2.0 * MARGIN + gap) / (base + gap))
        .floor()
        .max(1.0) as usize;
    let used = count as f32 * (base + gap) - gap;
    let first = (height - used) / 2.0;
    let (back, tip) = (width - MARGIN, MARGIN);
    (0..count)
        .map(|k| {
            let y = first + k as f32 * (base + gap);
            Part::Polygon(vec![
                Vec2::new(back, y),
                Vec2::new(back, y + base),
                Vec2::new(tip, y + base / 2.0),
            ])
        })
        .collect()
}

/// A lane's diamond (a lane kept for buses or full cars): an outline,
/// long along the lane, on a picture `width` along and `height` across.
pub(super) fn diamond(width: f32, height: f32) -> Vec<Part> {
    let half = 0.075;
    let m = MARGIN + half;
    let corners = [
        Vec2::new(m, height / 2.0),
        Vec2::new(width / 2.0, m),
        Vec2::new(width - m, height / 2.0),
        Vec2::new(width / 2.0, height - m),
    ];
    (0..4)
        .map(|k| Part::Stroke {
            a: corners[k],
            b: corners[(k + 1) % 4],
            half,
        })
        .collect()
}

/// How far a fresh symbol's paint is held from its patchy wear.
const FRESH_HOLD: f32 = 0.32;

/// Paints `parts` in white road paint on asphalt grain, a little ragged
/// at their edges, `wear` (0 to 1) old: at 0 fresh and whole but for its
/// edges, older worn off the grain's tops, in patches, then peeling; one
/// that lies `across` the lane wears most where its wheels run.
pub(super) fn paint_symbol(
    canvas: &mut Canvas,
    grounds: &Grounds,
    depth_m: f32,
    parts: &[Part],
    across: bool,
    wear: f32,
) {
    let mut rng = Rng::new(canvas.salt(), 31);
    canvas.lay_grain(grounds.get(GroundKind::Asphalt), 0.6);
    let cover = cover(canvas, parts);
    let lane = canvas.height_m() / 2.0;
    // The paint's own patchy wear runs up to 0.3 over its even wear: this
    // holds a fresh symbol clear of it, and lets it in as it ages.
    let held = FRESH_HOLD * (1.0 - wear);
    let extra: Vec<f32> = (0..canvas.w * canvas.h)
        .map(|i| {
            if !across {
                return -held;
            }
            let y = canvas.at(i).y;
            let wheels: f32 = [lane - WHEEL_PATH, lane + WHEEL_PATH]
                .iter()
                .map(|c| 0.2 * wear * (-((y - c) / 0.3).powi(2)).exp())
                .sum();
            wheels - held
        })
        .collect();
    let paint = Paint {
        color: srgb(230, 230, 222),
        wear: wear * rng.range(0.25, 0.4),
        peeling: wear > 0.5 && rng.unit() < 0.5,
        dirt: 0.25 + 0.75 * wear,
    };
    paint_marking(canvas, grounds, depth_m, &paint, &cover, &extra);
}

/// How much of each pixel `parts` cover (0 to 1), their edges a little
/// ragged, as a stencil's paint runs.
fn cover(canvas: &mut Canvas, parts: &[Part]) -> Vec<f32> {
    let ragged = canvas.noise(0.01, 3);
    let (w, h, mpp) = (canvas.w, canvas.h, canvas.mpp);
    let mut nearest = vec![f32::MAX; w * h];
    for part in parts {
        let (lo, hi) = part.reach();
        let pixel = |m: f32, most: usize| ((m / mpp).floor().max(0.0) as usize).min(most);
        let (x0, x1) = (pixel(lo.x - 0.01, w), pixel(hi.x + 0.01, w - 1) + 1);
        let (y0, y1) = (pixel(lo.y - 0.01, h), pixel(hi.y + 0.01, h - 1) + 1);
        for y in y0..y1.min(h) {
            for x in x0..x1.min(w) {
                let i = y * w + x;
                nearest[i] = nearest[i].min(part.distance(canvas.at(i)));
            }
        }
    }
    nearest
        .iter()
        .zip(&ragged)
        .map(|(&d, &r)| {
            if d == f32::MAX {
                return 0.0;
            }
            smooth(0.0015, -0.0015, d + (r - 0.5) * 0.004)
        })
        .collect()
}
