//! Curb paint: a stretch of curb face painted fire-lane red with
//! NO PARKING or FIRE LANE stencilled on it in white, its letters drawn
//! with a small stroke font (block capitals of straight strokes, as
//! stencils are cut). In the kit's own space: the painted face looks
//! toward -Z (the street) from Z 0, its foot on the ground.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::shapes::{self, bar, bevel_box};
use super::{Fixture, Part, m, put};

/// Fire-lane red curb paint, worn a little.
const CURB_RED: Color3 = Color3::new(0.66, 0.1, 0.08);
/// Stencil white.
const STENCIL_WHITE: Color3 = Color3::new(0.9, 0.9, 0.88);

/// How wide each letter is, as a share of its height, and the gap after.
pub(crate) const LETTER_WIDTH: f64 = 0.6;
const LETTER_GAP: f64 = 0.22;
/// A stroke's width, as a share of the letter's height.
const STROKE: f64 = 0.15;

/// A letter's strokes: polylines in a box `LETTER_WIDTH` wide and 1 tall,
/// from its bottom left. Only the capitals and digits the kit's signs and
/// the road's pavement words use.
pub(crate) fn strokes(letter: char) -> Vec<Vec<(f64, f64)>> {
    let w = LETTER_WIDTH;
    match letter {
        'A' => vec![
            vec![(0.0, 0.0), (w / 2.0, 1.0), (w, 0.0)],
            vec![(w * 0.18, 0.35), (w * 0.82, 0.35)],
        ],
        'B' => vec![vec![
            (0.0, 0.0),
            (0.0, 1.0),
            (w * 0.7, 1.0),
            (w * 0.9, 0.88),
            (w * 0.9, 0.62),
            (w * 0.7, 0.5),
            (0.0, 0.5),
            (w * 0.75, 0.5),
            (w, 0.38),
            (w, 0.12),
            (w * 0.75, 0.0),
            (0.0, 0.0),
        ]],
        'C' => vec![vec![
            (w, 0.8),
            (w * 0.75, 1.0),
            (w * 0.25, 1.0),
            (0.0, 0.8),
            (0.0, 0.2),
            (w * 0.25, 0.0),
            (w * 0.75, 0.0),
            (w, 0.2),
        ]],
        'D' => vec![vec![
            (0.0, 0.0),
            (0.0, 1.0),
            (w * 0.6, 1.0),
            (w, 0.75),
            (w, 0.25),
            (w * 0.6, 0.0),
            (0.0, 0.0),
        ]],
        'E' => vec![
            vec![(w, 0.0), (0.0, 0.0), (0.0, 1.0), (w, 1.0)],
            vec![(0.0, 0.5), (w * 0.75, 0.5)],
        ],
        'F' => vec![
            vec![(0.0, 0.0), (0.0, 1.0), (w, 1.0)],
            vec![(0.0, 0.5), (w * 0.75, 0.5)],
        ],
        'G' => vec![vec![
            (w, 0.8),
            (w * 0.75, 1.0),
            (w * 0.25, 1.0),
            (0.0, 0.8),
            (0.0, 0.2),
            (w * 0.25, 0.0),
            (w * 0.75, 0.0),
            (w, 0.2),
            (w, 0.45),
            (w * 0.55, 0.45),
        ]],
        'H' => vec![
            vec![(0.0, 0.0), (0.0, 1.0)],
            vec![(w, 0.0), (w, 1.0)],
            vec![(0.0, 0.5), (w, 0.5)],
        ],
        'I' => vec![vec![(w / 2.0, 0.0), (w / 2.0, 1.0)]],
        'K' => vec![
            vec![(0.0, 0.0), (0.0, 1.0)],
            vec![(w, 1.0), (0.0, 0.42)],
            vec![(w * 0.3, 0.6), (w, 0.0)],
        ],
        'L' => vec![vec![(0.0, 1.0), (0.0, 0.0), (w, 0.0)]],
        'M' => vec![vec![
            (0.0, 0.0),
            (0.0, 1.0),
            (w / 2.0, 0.45),
            (w, 1.0),
            (w, 0.0),
        ]],
        'N' => vec![vec![(0.0, 0.0), (0.0, 1.0), (w, 0.0), (w, 1.0)]],
        'O' => vec![vec![
            (w * 0.25, 0.0),
            (w * 0.75, 0.0),
            (w, 0.2),
            (w, 0.8),
            (w * 0.75, 1.0),
            (w * 0.25, 1.0),
            (0.0, 0.8),
            (0.0, 0.2),
            (w * 0.25, 0.0),
        ]],
        'P' => vec![vec![
            (0.0, 0.0),
            (0.0, 1.0),
            (w * 0.75, 1.0),
            (w, 0.85),
            (w, 0.65),
            (w * 0.75, 0.5),
            (0.0, 0.5),
        ]],
        'R' => vec![
            vec![
                (0.0, 0.0),
                (0.0, 1.0),
                (w * 0.75, 1.0),
                (w, 0.85),
                (w, 0.65),
                (w * 0.75, 0.5),
                (0.0, 0.5),
            ],
            vec![(w * 0.45, 0.5), (w, 0.0)],
        ],
        'S' => vec![vec![
            (w, 0.85),
            (w * 0.8, 1.0),
            (w * 0.2, 1.0),
            (0.0, 0.85),
            (0.0, 0.62),
            (w * 0.2, 0.5),
            (w * 0.8, 0.5),
            (w, 0.38),
            (w, 0.15),
            (w * 0.8, 0.0),
            (w * 0.2, 0.0),
            (0.0, 0.15),
        ]],
        'T' => vec![
            vec![(0.0, 1.0), (w, 1.0)],
            vec![(w / 2.0, 1.0), (w / 2.0, 0.0)],
        ],
        'U' => vec![vec![
            (0.0, 1.0),
            (0.0, 0.2),
            (w * 0.25, 0.0),
            (w * 0.75, 0.0),
            (w, 0.2),
            (w, 1.0),
        ]],
        'X' => vec![vec![(0.0, 1.0), (w, 0.0)], vec![(0.0, 0.0), (w, 1.0)]],
        'Y' => vec![
            vec![(0.0, 1.0), (w / 2.0, 0.5), (w, 1.0)],
            vec![(w / 2.0, 0.5), (w / 2.0, 0.0)],
        ],
        '.' => vec![vec![(w * 0.4, 0.0), (w * 0.4, 0.12)]],
        '0'..='9' => digit(letter, w),
        _ => Vec::new(),
    }
}

/// A digit's strokes, drawn as a display's segments are (with a slant
/// on 1, 4 and 7 so they don't read as letters).
fn digit(letter: char, w: f64) -> Vec<Vec<(f64, f64)>> {
    let p = |x: f64, y: f64| (x * w, y);
    match letter {
        '0' => vec![vec![
            p(0.0, 0.0),
            p(0.0, 1.0),
            p(1.0, 1.0),
            p(1.0, 0.0),
            p(0.0, 0.0),
        ]],
        '1' => vec![vec![p(0.2, 0.8), p(0.55, 1.0), p(0.55, 0.0)]],
        '2' => vec![vec![
            p(0.0, 1.0),
            p(1.0, 1.0),
            p(1.0, 0.5),
            p(0.0, 0.5),
            p(0.0, 0.0),
            p(1.0, 0.0),
        ]],
        '3' => vec![
            vec![p(0.0, 1.0), p(1.0, 1.0), p(1.0, 0.0), p(0.0, 0.0)],
            vec![p(0.2, 0.5), p(1.0, 0.5)],
        ],
        '4' => vec![vec![p(0.7, 0.0), p(0.7, 1.0), p(0.0, 0.35), p(1.0, 0.35)]],
        '5' => vec![vec![
            p(1.0, 1.0),
            p(0.0, 1.0),
            p(0.0, 0.5),
            p(1.0, 0.5),
            p(1.0, 0.0),
            p(0.0, 0.0),
        ]],
        '6' => vec![vec![
            p(1.0, 1.0),
            p(0.0, 1.0),
            p(0.0, 0.0),
            p(1.0, 0.0),
            p(1.0, 0.5),
            p(0.0, 0.5),
        ]],
        '7' => vec![vec![p(0.0, 1.0), p(1.0, 1.0), p(0.35, 0.0)]],
        '8' => vec![
            vec![
                p(0.0, 0.0),
                p(0.0, 1.0),
                p(1.0, 1.0),
                p(1.0, 0.0),
                p(0.0, 0.0),
            ],
            vec![p(0.0, 0.5), p(1.0, 0.5)],
        ],
        _ => vec![vec![
            p(0.0, 0.0),
            p(1.0, 0.0),
            p(1.0, 1.0),
            p(0.0, 1.0),
            p(0.0, 0.5),
            p(1.0, 0.5),
        ]],
    }
}

/// How long `text` is, in letter heights.
pub fn text_length(text: &str) -> f64 {
    let n = text.chars().count() as f64;
    (n * (LETTER_WIDTH + LETTER_GAP) - LETTER_GAP).max(0.0)
}

/// `text` in block capitals `height` tall, starting at `origin` and
/// running along `right`, its letters' tops toward `up`, standing `out`
/// (toward the viewer) `depth` thick. Letters the font lacks are spaces.
pub fn letters(
    text: &str,
    height: f64,
    origin: DVec3,
    right: DVec3,
    up: DVec3,
    depth: f64,
) -> Body {
    stroked(text, height, STROKE, false, origin, right, up, depth)
}

/// [`letters`] as cast in iron: strokes `stroke` of `height` wide (0.15
/// there; bolder, since thin ones are lost at a distance) meeting in
/// rounded joints, with no corners sticking out where two meet at a
/// slant, and ending square.
pub fn weighted_letters(
    text: &str,
    height: f64,
    stroke: f64,
    origin: DVec3,
    right: DVec3,
    up: DVec3,
    depth: f64,
) -> Body {
    stroked(text, height, stroke, true, origin, right, up, depth)
}

/// [`letters`] with strokes `stroke` of `height` wide, their joints
/// `round` or square (each stroke run on half its width past its ends).
#[allow(clippy::too_many_arguments)]
fn stroked(
    text: &str,
    height: f64,
    stroke: f64,
    round: bool,
    origin: DVec3,
    right: DVec3,
    up: DVec3,
    depth: f64,
) -> Body {
    let mut body = Body::default();
    let out = right.cross(up).normalize();
    let half = height * stroke / 2.0;
    for (k, letter) in text.chars().enumerate() {
        let start = k as f64 * (LETTER_WIDTH + LETTER_GAP);
        // Strokes keep inside the letter's box: pulled in by half a stroke.
        let at = |(x, y): (f64, f64)| {
            let p = DVec2::new(
                start * height + half + x * (LETTER_WIDTH * height - 2.0 * half) / LETTER_WIDTH,
                half + y * (height - 2.0 * half),
            );
            origin + right * p.x + up * p.y + out * (depth / 2.0)
        };
        for line in strokes(letter) {
            if round {
                // A disc where two strokes meet fills the notch outside
                // the bend; the ends stay square.
                // (A gentle bend, round a curve, leaves no notch to see.)
                let closed = line.len() > 2 && line.first() == line.last();
                let n = line.len();
                let bends = (0..n).filter_map(|k| {
                    let (before, after) = match k {
                        0 if closed => (line[n - 2], line[1]),
                        k if k > 0 && k + 1 < n => (line[k - 1], line[k + 1]),
                        _ => return None,
                    };
                    let p = DVec2::from(line[k]);
                    let (a, b) = (p - DVec2::from(before), DVec2::from(after) - p);
                    let turn = a.normalize_or_zero().dot(b.normalize_or_zero());
                    (turn < 0.9).then_some(line[k])
                });
                for point in bends {
                    let foot = at(point) - out * (depth / 2.0);
                    let rings = [(0.0, half), (depth, half)];
                    shapes::add(&mut body, shapes::lathe(foot, out, &rings, 6, false));
                }
            }
            // Square, each stroke runs half its width past its ends, so
            // corners close.
            let past = if round { 0.0 } else { half };
            for pair in line.windows(2) {
                let (a, b) = (at(pair[0]), at(pair[1]));
                let along = (b - a).normalize_or_zero();
                shapes::add(
                    &mut body,
                    bar(
                        a - along * past,
                        b + along * past,
                        height * stroke,
                        depth,
                        out,
                        0.0,
                    ),
                );
            }
        }
    }
    body
}

/// A stretch of curb face `long` long and `tall` (a 150 mm curb), painted
/// red, with `text` stencilled in white across its middle.
fn painted_curb(text: &str, long: f64, tall: f64) -> Fixture {
    let mut parts = Vec::new();
    let paint = m(0.002);
    put(
        &mut parts,
        Part::new(
            "CurbPaint",
            bevel_box(
                DVec3::new(0.0, tall / 2.0, -paint / 2.0),
                [DVec3::X, DVec3::Y, DVec3::Z],
                [long / 2.0, tall / 2.0, paint / 2.0],
                0.0,
                false,
            ),
            Material::Plastic,
            CURB_RED,
        ),
    );
    let height = tall * 0.62;
    let length = text_length(text) * height;
    // Seen from the street (-Z), the text reads left to right along -X.
    let origin = DVec3::new(length / 2.0, (tall - height) / 2.0, -paint);
    put(
        &mut parts,
        Part::new(
            "CurbStencils",
            letters(text, height, origin, -DVec3::X, DVec3::Y, m(0.001)),
            Material::Plastic,
            STENCIL_WHITE,
        ),
    );
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// A curb face painted red with FIRE LANE stencilled in white: 2.4 m of a
/// 150 mm curb.
pub fn fire_lane() -> Fixture {
    painted_curb("FIRE LANE", m(2.4), m(0.15))
}

/// A curb face painted red with NO PARKING stencilled in white: 2.4 m of
/// a 150 mm curb.
pub fn no_parking() -> Fixture {
    painted_curb("NO PARKING", m(2.4), m(0.15))
}
