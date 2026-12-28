//! A double-ended car ferry (stage F2), shaped as the short-crossing
//! ferries in the photos are: the same at both ends, so it never turns
//! round; a hull with full, blunt ends whose bottom rises toward each end;
//! an open car deck the length of it with a hinged ramp at each end; a
//! casing down each side of the car deck, the one on +Z carrying a lounge
//! with windows and, over its middle, a wheelhouse that looks both ways;
//! a mast over the wheelhouse. Our own colours: a navy hull over a red
//! bottom, white casings.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::{FERRY_BEAM, FERRY_DEPTH, FERRY_DRAUGHT, FERRY_LENGTH, prism};
use crate::street_kit::{Fixture, Part, m, put, shapes};

const HULL: Color3 = Color3::new(0.1, 0.12, 0.15);
const UPPER: Color3 = Color3::new(0.2, 0.23, 0.26);
const RAMP: Color3 = Color3::new(0.3, 0.27, 0.24);
const BOTTOM: Color3 = Color3::new(0.5, 0.14, 0.11);
const WHITE: Color3 = Color3::new(0.9, 0.9, 0.88);
const DECK: Color3 = Color3::new(0.33, 0.36, 0.34);
const GLASS: Color3 = Color3::new(0.06, 0.08, 0.1);
const MAST: Color3 = Color3::new(0.85, 0.85, 0.83);
const SOOT: Color3 = Color3::new(0.06, 0.06, 0.06);

/// How far the hull's middle runs with straight sides either side of
/// its middle, metres, and how much narrower its deck is at its ends.
const PARALLEL: f64 = 19.0;
const END_NARROWING: f64 = 0.3;
/// How far its bottom rises at each end, and from how far out.
const END_RISE: f64 = 1.7;
const RISE_FROM: f64 = 21.0;
/// The bilge's radius, where its bottom turns up into its side.
const BILGE: f64 = 0.9;
/// Where the red bottom paint meets the hull's colour: a little over the
/// water, so a band shows at the waterline.
const BOOT_TOP: f64 = FERRY_DRAUGHT + 0.3;
/// One deck's height (the lounge's, the wheelhouse's), metres.
const TWEEN: f64 = 2.6;
/// The casings down each side of the car deck: how wide each is, how
/// high its level top over the middle stands over the car deck and how
/// far either side of the middle it runs level, and how low it comes at
/// its ends, `CASING_END` in from the ship's ends.
const CASING: f64 = 2.6;
const CASING_TOP: f64 = 5.6;
const CASING_LEVEL: f64 = 13.0;
const CASING_LOW: f64 = 1.3;
const CASING_END: f64 = 1.2;
/// How wide each opening down a casing's side is.
const OPENING: f64 = 2.6;
/// The room clear over the car deck under the passenger deck (a truck's
/// 4.5 m and more), and how far either side of the middle that deck
/// bridges across.
const CLEAR: f64 = 4.9;
const BRIDGE: f64 = 9.0;
/// How far either side of the middle the lounge on it runs.
const LOUNGE: f64 = 11.0;
/// Half the wheelhouse's length, and how far its end windows lean out
/// over their height.
const WHEELHOUSE: f64 = 2.4;
const WINDOW_LEAN: f64 = 0.45;
/// The mast's height over the wheelhouse roof.
const MAST_TALL: f64 = 7.0;
/// The hull's sheer: how far its top rises toward each end, from how far
/// out.
const SHEER: f64 = 0.9;
const SHEER_FROM: f64 = 12.0;
/// The ramps: their length, width, and how far raised at sea (degrees).
const RAMP_LONG: f64 = 4.2;
const RAMP_WIDE: f64 = 8.6;
const RAMP_UP: f64 = 68.0;

/// Half the deck's width `x` metres along from the middle.
fn half_beam(x: f64) -> f64 {
    let t = ((x.abs() - PARALLEL) / (FERRY_LENGTH / 2.0 - PARALLEL)).clamp(0.0, 1.0);
    FERRY_BEAM / 2.0 * (1.0 - END_NARROWING * t.powf(1.6))
}

/// Half the bottom's width `x` along: the ends' bottoms narrow more than
/// their decks, so they flare.
fn half_bottom(x: f64) -> f64 {
    let t = ((x.abs() - PARALLEL) / (FERRY_LENGTH / 2.0 - PARALLEL)).clamp(0.0, 1.0);
    half_beam(x) - 2.6 * t.powf(1.3) - 0.27
}

/// How far the hull's top rises over the car deck `x` along: its sheer,
/// a curve up toward both ends.
fn sheer(x: f64) -> f64 {
    let t = ((x.abs() - SHEER_FROM) / (FERRY_LENGTH / 2.0 - SHEER_FROM)).clamp(0.0, 1.0);
    SHEER * t * t
}

/// How high the keel is `x` along.
fn keel(x: f64) -> f64 {
    let t = ((x.abs() - RISE_FROM) / (FERRY_LENGTH / 2.0 - RISE_FROM)).clamp(0.0, 1.0);
    END_RISE * t * t
}

/// How far out the hull's side is at height `y`, `x` along.
fn side_at(x: f64, y: f64) -> f64 {
    let (k, top) = (keel(x) + BILGE, FERRY_DEPTH);
    let t = ((y - k) / (top - k)).clamp(0.0, 1.0);
    let (b0, b1) = (half_bottom(x) + 0.2, half_beam(x));
    b0 + (b1 - b0) * t.powf(0.6)
}

/// The hull's half section `x` along (across, up): the `lower` one from
/// the keel's middle out round the bilge and up to the boot top, the
/// upper one from the boot top up to `top` (the car deck, or the
/// sheer's line over it).
fn half_section(x: f64, lower: bool, top: f64) -> Vec<DVec2> {
    let k = keel(x);
    let mut points = Vec::new();
    if lower {
        let b = half_bottom(x);
        // Across the bottom.
        for j in 0..=3 {
            points.push(DVec2::new((b - BILGE) * j as f64 / 3.0, k));
        }
        // Round the bilge.
        let side = side_at(x, k + BILGE);
        let centre = DVec2::new(b - BILGE, k + BILGE);
        for j in 1..=4 {
            let a = (-90.0 + 90.0 * j as f64 / 4.0f64).to_radians();
            let round = centre + DVec2::new(a.cos(), a.sin()) * BILGE;
            // Bent out toward the side's line at the bilge's top.
            let lean = (side - b) * j as f64 / 4.0;
            points.push(round + DVec2::new(lean, 0.0));
        }
        // Up the side to the boot top.
        for j in 1..=3 {
            let y = k + BILGE + (BOOT_TOP - k - BILGE) * j as f64 / 3.0;
            points.push(DVec2::new(side_at(x, y), y));
        }
    } else {
        for j in 0..=4 {
            let y = BOOT_TOP + (top - BOOT_TOP) * j as f64 / 4.0;
            points.push(DVec2::new(side_at(x, y), y));
        }
    }
    points
}

/// The stations along the hull its skin is drawn through, metres.
fn stations() -> Vec<f64> {
    let half = FERRY_LENGTH / 2.0;
    let mut xs: Vec<f64> = (0..=12)
        .map(|k| -PARALLEL + 2.0 * PARALLEL * k as f64 / 12.0)
        .collect();
    for k in 1..=8 {
        let x = PARALLEL + (half - PARALLEL) * k as f64 / 8.0;
        xs.push(x);
        xs.push(-x);
    }
    xs.sort_by(f64::total_cmp);
    xs
}

/// A skin through `rings` (each round a section, in units), faces wound
/// to point away from the hull's middle line at `middle` up, with no
/// faces between each ring's corners `gap` and `gap + 1`.
fn skin(body: &mut Body, rings: &[Vec<DVec3>], middle: f64, gap: Option<usize>) {
    let n = rings[0].len();
    let start = body.positions.len() as u32;
    let p = |r: usize, i: usize| rings[r][i];
    let mut normals = vec![DVec3::ZERO; rings.len() * n];
    let mut faces = Vec::new();
    for r in 0..rings.len() - 1 {
        for i in (0..n - 1).filter(|&i| Some(i) != gap) {
            let c = [(r, i), (r, i + 1), (r + 1, i + 1), (r + 1, i)];
            let [a, b, cc, d] = c.map(|(r, i)| p(r, i));
            let mut normal = (b - a).cross(cc - a) + (cc - a).cross(d - a);
            let centre = (a + b + cc + d) / 4.0;
            let away = DVec3::new(0.0, centre.y - middle, centre.z);
            let flip = normal.dot(away) < 0.0;
            if flip {
                normal = -normal;
            }
            for (r, i) in c {
                normals[r * n + i] += normal;
            }
            faces.push((c, flip));
        }
    }
    for (r, ring) in rings.iter().enumerate() {
        for (i, q) in ring.iter().enumerate() {
            body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
            let normal = normals[r * n + i].normalize_or_zero();
            body.normals
                .push([normal.x as f32, normal.y as f32, normal.z as f32]);
            body.uvs.push([(q.x / 4.0) as f32, (q.y / 4.0) as f32]);
        }
    }
    for (c, flip) in faces {
        let k = c.map(|(r, i)| start + (r * n + i) as u32);
        if flip {
            body.indices.extend([k[0], k[2], k[1], k[0], k[3], k[2]]);
        } else {
            body.indices.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
        }
    }
}

/// A flat face through `corners` (units, in order round it, a fan from
/// the first) facing `normal`.
fn fan(body: &mut Body, corners: &[DVec3], normal: DVec3) {
    let start = body.positions.len() as u32;
    for q in corners {
        body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push([(q.z / 4.0) as f32, (q.y / 4.0) as f32]);
    }
    for k in 1..corners.len() as u32 - 1 {
        let (a, b, c) = (corners[0], corners[k as usize], corners[k as usize + 1]);
        if (b - a).cross(c - a).dot(normal) >= 0.0 {
            body.indices.extend([start, start + k, start + k + 1]);
        } else {
            body.indices.extend([start, start + k + 1, start + k]);
        }
    }
}

/// A flat plate from a hinge line at `hinge` (along, up; metres) running
/// `way` (a unit direction in the side view) for `length`, `thick` deep
/// and `half_width` either side of the middle across, as a closed box.
fn plate(body: &mut Body, hinge: DVec2, way: DVec2, (length, thick): (f64, f64), half_width: f64) {
    let across = DVec2::new(-way.y, way.x) * thick;
    let side = [
        hinge,
        hinge + way * length,
        hinge + way * length + across,
        hinge + across,
    ];
    let at = |p: DVec2, z: f64| DVec3::new(m(p.x), m(p.y), m(z));
    let middle = (side[0] + side[2]) / 2.0;
    let centre = DVec3::new(m(middle.x), m(middle.y), 0.0);
    let mut face = |c: [DVec3; 4]| {
        let mid = (c[0] + c[1] + c[2] + c[3]) / 4.0;
        let normal = (c[1] - c[0]).cross(c[2] - c[0]).normalize_or_zero();
        let normal = if normal.dot(mid - centre) < 0.0 {
            -normal
        } else {
            normal
        };
        fan(body, &c, normal);
    };
    let (z0, z1) = (-half_width, half_width);
    face([
        at(side[0], z0),
        at(side[1], z0),
        at(side[2], z0),
        at(side[3], z0),
    ]);
    face([
        at(side[0], z1),
        at(side[1], z1),
        at(side[2], z1),
        at(side[3], z1),
    ]);
    for k in 0..4 {
        let (p, q) = (side[k], side[(k + 1) % 4]);
        face([at(p, z0), at(q, z0), at(q, z1), at(p, z1)]);
    }
}

/// The ring round a section `x` along, both halves, in units: from the
/// +Z side's top down, across and up the -Z side.
fn ring(x: f64, lower: bool) -> Vec<DVec3> {
    ring_to(x, lower, FERRY_DEPTH + sheer(x))
}

/// [`ring`] with its top at `top`.
fn ring_to(x: f64, lower: bool, top: f64) -> Vec<DVec3> {
    let half = half_section(x, lower, top);
    let mut ring: Vec<DVec3> = half
        .iter()
        .rev()
        .map(|q| DVec3::new(m(x), m(q.y), m(q.x)))
        .collect();
    ring.extend(
        half.iter()
            .skip(usize::from(lower))
            .map(|q| DVec3::new(m(x), m(q.y), m(-q.x))),
    );
    ring
}

/// The double-ended car ferry, its origin on its keel's middle.
pub fn car_ferry() -> Fixture {
    let mut parts = Vec::new();
    let mut add =
        |name, body, material, color| put(&mut parts, Part::new(name, body, material, color));
    let xs = stations();
    let half = FERRY_LENGTH / 2.0;
    // The hull: its red bottom and its sides over the boot top, each a
    // skin through the stations, closed flat at each end.
    for (name, lower, color) in [("FerryBottom", true, BOTTOM), ("FerryHull", false, HULL)] {
        let rings: Vec<Vec<DVec3>> = xs.iter().map(|&x| ring(x, lower)).collect();
        let mut body = Body::default();
        // The upper band's ring is two sides: no face across between them.
        let gap = (!lower).then(|| rings[0].len() / 2 - 1);
        skin(&mut body, &rings, m(FERRY_DEPTH / 2.0), gap);
        for (x, out) in [(-half, -1.0), (half, 1.0)] {
            // Up to the car deck only: the ramps go out over the end.
            fan(&mut body, &ring_to(x, lower, FERRY_DEPTH), DVec3::X * out);
        }
        add(name, body, Material::SmoothPlastic, color);
    }
    // The car deck, the hull's top.
    let mut deck = Body::default();
    let deck_rings: Vec<Vec<DVec3>> = xs
        .iter()
        .map(|&x| {
            let b = half_beam(x);
            vec![
                DVec3::new(m(x), m(FERRY_DEPTH), m(b)),
                DVec3::new(m(x), m(FERRY_DEPTH), m(-b)),
            ]
        })
        .collect();
    skin(&mut deck, &deck_rings, -1000.0, None);
    add("FerryCarDeck", deck, Material::Concrete, DECK);

    // A tall casing down each side of the car deck, the length of the
    // ship, its top level over the middle and sloping down to a low point
    // at each end: what the ship is known by from afar.
    let mut white = Body::default();
    let mut glass = Body::default();
    let mut frames = Body::default();
    let deck = FERRY_DEPTH;
    let outer = half_beam(0.0) - 0.05;
    let inner = outer - CASING;
    let low_x = half - CASING_END;
    let outline = [
        (-low_x, deck),
        (low_x, deck),
        (low_x, deck + CASING_LOW),
        (CASING_LEVEL, deck + CASING_TOP),
        (-CASING_LEVEL, deck + CASING_TOP),
        (-low_x, deck + CASING_LOW),
    ];
    // How high the casing's top is `x` along.
    let casing_top = |x: f64| {
        let t = ((x.abs() - CASING_LEVEL) / (low_x - CASING_LEVEL)).clamp(0.0, 1.0);
        deck + CASING_TOP + (CASING_LOW - CASING_TOP) * t
    };
    for s in [-1.0, 1.0] {
        prism(
            &mut white,
            &outline,
            (s * inner).min(s * outer),
            (s * inner).max(s * outer),
        );
        // Big framed openings down its outside: tall ones under the level
        // top, and down the slopes ones whose tops follow the slope.
        let z = s * (outer + 0.02);
        let mut openings: Vec<(f64, f64, f64, f64)> = Vec::new();
        let mut x = -CASING_LEVEL + 1.2;
        while x + OPENING <= CASING_LEVEL - 1.0 {
            openings.push((x, x + OPENING, deck + 1.4, deck + CASING_TOP - 0.7));
            x += OPENING + 1.4;
        }
        for out in [-1.0, 1.0] {
            let mut a = CASING_LEVEL + 1.5;
            while a + OPENING < low_x - 3.0 {
                let (xa, xb) = (out * a, out * (a + OPENING));
                openings.push((xa.min(xb), xa.max(xb), deck + 1.0, f64::NAN));
                a += OPENING + 1.6;
            }
        }
        for (xa, xb, ya, yb) in openings {
            // Its top: level, or under the slope by the same margin.
            let top = |x: f64| if yb.is_nan() { casing_top(x) - 0.8 } else { yb };
            if top(xa).min(top(xb)) < ya + 0.8 {
                continue;
            }
            let corners = [
                DVec3::new(m(xa), m(ya), m(z)),
                DVec3::new(m(xb), m(ya), m(z)),
                DVec3::new(m(xb), m(top(xb)), m(z)),
                DVec3::new(m(xa), m(top(xa)), m(z)),
            ];
            fan(&mut glass, &corners, DVec3::Z * s);
            // Its frame round it, and a grid of bars across it.
            let zf = (z, z + s * 0.08);
            let bar = |body: &mut Body, a: (f64, f64), b: (f64, f64)| {
                shapes::add(
                    body,
                    shapes::mbox(
                        [a.0, a.1, zf.0.min(zf.1)],
                        [b.0, b.1, zf.0.max(zf.1)],
                        0.0,
                        false,
                    ),
                );
            };
            bar(&mut frames, (xa - 0.12, ya - 0.12), (xb + 0.12, ya));
            bar(&mut frames, (xa - 0.12, ya), (xa, top(xa)));
            bar(&mut frames, (xb, ya), (xb + 0.12, top(xb)));
            let steps = ((xb - xa) / 0.25).round() as usize;
            for k in 0..=steps {
                let x = xa + (xb - xa) * k as f64 / steps as f64;
                let (x0, x1) = (x - 0.06, x + 0.06);
                // The top edge, a short sloped run as one bar per step.
                bar(&mut frames, (x0, top(x) - 0.06), (x1, top(x) + 0.06));
            }
            let mut x = xa + 0.9;
            while x < xb - 0.3 {
                bar(&mut frames, (x - 0.04, ya), (x + 0.04, top(x)));
                x += 0.9;
            }
            let mut y = ya + 0.9;
            while y < top(xa).max(top(xb)) - 0.3 {
                let (mut a, mut b) = (xa, xb);
                // Only as far as the opening reaches at this height.
                while a < b && top(a) < y {
                    a += 0.05;
                }
                while b > a && top(b) < y {
                    b -= 0.05;
                }
                if b - a > 0.2 {
                    bar(&mut frames, (a, y - 0.04), (b, y + 0.04));
                }
                y += 0.9;
            }
        }
    }
    // The passenger deck: a bridge across the car deck between the
    // casings' level tops, a truck's height and more clear under it, and
    // on it the lounge, the ship's width, windows all down both sides.
    let bridge = deck + CLEAR;
    prism(
        &mut white,
        &[
            (-BRIDGE, bridge),
            (BRIDGE, bridge),
            (BRIDGE, deck + CASING_TOP),
            (-BRIDGE, deck + CASING_TOP),
        ],
        -inner - 0.05,
        inner + 0.05,
    );
    let lounge = deck + CASING_TOP;
    let (l0, l1) = (-LOUNGE, LOUNGE);
    let mut dark = Body::default();
    prism(
        &mut dark,
        &[
            (l0, lounge),
            (l1, lounge),
            (l1 - 0.6, lounge + TWEEN),
            (l0 + 0.6, lounge + TWEEN),
        ],
        -outer + 0.6,
        outer - 0.6,
    );
    for z in [-outer + 0.58, outer - 0.58] {
        let s = z.signum();
        let mut x = l0 + 1.0;
        while x + 1.8 <= l1 - 1.0 {
            shapes::add(
                &mut glass,
                shapes::mbox(
                    [x, lounge + 0.9, z.min(z + s * 0.03)],
                    [x + 1.8, lounge + 2.1, z.max(z + s * 0.03)],
                    0.0,
                    false,
                ),
            );
            x += 2.1;
        }
    }
    // The wheelhouse on top of the lounge in the middle, nearly the ship's
    // width so it sees past both casings, short along it, its windows at
    // both ends leaning outward under an overhanging roof.
    let wh = lounge + TWEEN;
    let (wz0, wz1) = (-outer + 1.0, outer - 1.0);
    shapes::add(
        &mut dark,
        shapes::mbox(
            [-WHEELHOUSE, wh, wz0],
            [WHEELHOUSE, wh + 1.1, wz1],
            0.05,
            false,
        ),
    );
    for out in [-1.0, 1.0] {
        let (x0, x1) = (out * WHEELHOUSE, out * (WHEELHOUSE + WINDOW_LEAN));
        let corners = [
            DVec3::new(m(x0), m(wh + 1.1), m(wz0)),
            DVec3::new(m(x0), m(wh + 1.1), m(wz1)),
            DVec3::new(m(x1), m(wh + 2.5), m(wz1)),
            DVec3::new(m(x1), m(wh + 2.5), m(wz0)),
        ];
        let normal = DVec3::new(1.4 * out, -WINDOW_LEAN, 0.0).normalize();
        fan(&mut glass, &corners, normal);
        // Its sides, closing the leaning end down to the wheelhouse's.
        for z in [wz0, wz1] {
            let s = z.signum();
            fan(
                &mut dark,
                &[
                    DVec3::new(0.0, m(wh + 1.1), m(z)),
                    DVec3::new(m(x0), m(wh + 1.1), m(z)),
                    DVec3::new(m(x1), m(wh + 2.5), m(z)),
                    DVec3::new(0.0, m(wh + 2.5), m(z)),
                ],
                DVec3::Z * s,
            );
        }
        // The window's posts.
        let mut z = wz0 + 1.2;
        while z < wz1 - 0.6 {
            shapes::add(
                &mut frames,
                shapes::mbox(
                    [x0.min(x1) - 0.02, wh + 1.1, z - 0.05],
                    [x0.max(x1) + 0.02, wh + 2.5, z + 0.05],
                    0.0,
                    false,
                ),
            );
            z += 1.2;
        }
    }
    let roof = wh + 2.5;
    shapes::add(
        &mut white,
        shapes::mbox(
            [-WHEELHOUSE - WINDOW_LEAN - 0.4, roof, wz0 - 0.3],
            [WHEELHOUSE + WINDOW_LEAN + 0.4, roof + 0.25, wz1 + 0.3],
            0.04,
            false,
        ),
    );
    // A rubbing band round the hull just under its top.
    let mut belt = Body::default();
    for side in [-1.0, 1.0] {
        let points: Vec<DVec3> = xs
            .iter()
            .map(|&x| {
                DVec3::new(
                    m(x),
                    m(deck - 0.25 + sheer(x)),
                    m(side * (half_beam(x) + 0.12)),
                )
            })
            .collect();
        shapes::add(&mut belt, shapes::tube(&points, m(0.2), 6));
    }
    // The bulwarks' insides where the sheer rises past the car deck, at
    // the ends outside the casings' low points.
    let mut bulwarks = Body::default();
    for side in [-1.0, 1.0] {
        let rings: Vec<Vec<DVec3>> = xs
            .iter()
            .filter(|x| x.abs() >= low_x - 0.5)
            .map(|&x| {
                let z = side * (half_beam(x) - 0.12);
                vec![
                    DVec3::new(m(x), m(deck), m(z)),
                    DVec3::new(m(x), m(deck + sheer(x)), m(z)),
                ]
            })
            .collect();
        for run in rings.split(|r| r.is_empty()).filter(|r| r.len() > 1) {
            skin(&mut bulwarks, run, -1000.0, None);
        }
    }
    add("FerryFenderBelt", belt, Material::Rubber, SOOT);
    add("FerryBulwarks", bulwarks, Material::SmoothPlastic, HULL);
    add("FerryCasings", white, Material::SmoothPlastic, WHITE);
    add("FerryUpperWorks", dark, Material::SmoothPlastic, UPPER);
    add("FerryWindows", glass, Material::SmoothPlastic, GLASS);
    add("FerryWindowFrames", frames, Material::SmoothPlastic, WHITE);

    // A hinged ramp at each end of the car deck, raised as at sea: a
    // ribbed steel plate on hinges at the deck's end.
    let mut ramps = Body::default();
    for out in [-1.0, 1.0] {
        let hinge = DVec2::new(out * (half - 0.2), deck);
        let way = DVec2::new(out * RAMP_UP.to_radians().cos(), RAMP_UP.to_radians().sin());
        plate(&mut ramps, hinge, way, (RAMP_LONG, 0.3), RAMP_WIDE / 2.0);
        // Its hinge knuckles.
        let mut z = -RAMP_WIDE / 2.0 + 0.4;
        while z < RAMP_WIDE / 2.0 {
            shapes::add(
                &mut ramps,
                shapes::tube(
                    &[
                        DVec3::new(m(hinge.x), m(deck), m(z - 0.3)),
                        DVec3::new(m(hinge.x), m(deck), m(z + 0.3)),
                    ],
                    m(0.18),
                    8,
                ),
            );
            z += 1.4;
        }
    }
    add("FerryRamps", ramps, Material::SmoothPlastic, RAMP);
    // The mast on the wheelhouse's roof: a tall pole held by two raked
    // legs, a yard across it for the lamps and the radar.
    let mut mast = Body::default();
    let top = roof + 0.25;
    let pole = |body: &mut Body, a: DVec3, b: DVec3, r: f64| {
        shapes::add(
            body,
            shapes::tube(&[a * (1.0 / 0.35), b * (1.0 / 0.35)], m(r), 10),
        );
    };
    let head = DVec3::new(0.0, top + MAST_TALL, 0.0);
    pole(&mut mast, DVec3::new(0.0, top, 0.0), head, 0.16);
    for z in [-2.4, 2.4] {
        pole(
            &mut mast,
            DVec3::new(0.0, top, z),
            DVec3::new(0.0, top + MAST_TALL * 0.7, 0.0),
            0.09,
        );
    }
    pole(
        &mut mast,
        DVec3::new(0.0, top + MAST_TALL * 0.72, -1.8),
        DVec3::new(0.0, top + MAST_TALL * 0.72, 1.8),
        0.07,
    );
    pole(
        &mut mast,
        DVec3::new(-0.9, top + MAST_TALL * 0.5, 0.0),
        DVec3::new(0.9, top + MAST_TALL * 0.5, 0.0),
        0.05,
    );
    add("FerryMast", mast, Material::SmoothPlastic, MAST);
    Fixture {
        parts,
        ..Fixture::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ferry_is_its_length_and_beam_and_the_same_at_both_ends() {
        let ferry = car_ferry();
        let hull: Vec<DVec3> = ferry
            .parts
            .iter()
            .filter(|p| p.name.starts_with("FerryHull") || p.name == "FerryBottom")
            .flat_map(|p| {
                p.body
                    .positions
                    .iter()
                    .map(|q| DVec3::from(q.map(f64::from)) * 0.35)
            })
            .collect();
        let (lo, hi) = hull.iter().fold(
            (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
            |(l, h), q| (l.min(*q), h.max(*q)),
        );
        assert!((hi.x - lo.x - FERRY_LENGTH).abs() < 1e-3);
        assert!((hi.z - lo.z - FERRY_BEAM).abs() < 1e-3, "{lo} {hi}");
        assert!(lo.y.abs() < 1e-3 && (hi.y - FERRY_DEPTH - SHEER).abs() < 1e-3);
        assert!((hi.x + lo.x).abs() < 1e-3, "double-ended");
    }

    #[test]
    fn its_bottom_rises_and_narrows_toward_each_end() {
        assert_eq!(keel(0.0), 0.0);
        assert!((keel(FERRY_LENGTH / 2.0) - END_RISE).abs() < 1e-9);
        assert!(half_bottom(FERRY_LENGTH / 2.0) < half_beam(FERRY_LENGTH / 2.0) - 2.0);
        assert!(half_beam(0.0) == FERRY_BEAM / 2.0);
    }
}
