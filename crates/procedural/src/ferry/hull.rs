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

const HULL: Color3 = Color3::new(0.13, 0.19, 0.3);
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
/// The car deck's casings: how high one deck of them stands, and how
/// wide each side's is.
const TWEEN: f64 = 2.6;
const CASING: f64 = 3.2;
/// How far each casing's ends are raked back over a deck's height.
const RAKE: f64 = 2.2;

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
/// upper one from the boot top up to the deck.
fn half_section(x: f64, lower: bool) -> Vec<DVec2> {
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
            let y = BOOT_TOP + (FERRY_DEPTH - BOOT_TOP) * j as f64 / 4.0;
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

/// The ring round a section `x` along, both halves, in units: from the
/// +Z side's top down, across and up the -Z side.
fn ring(x: f64, lower: bool) -> Vec<DVec3> {
    let half = half_section(x, lower);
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
            fan(&mut body, &ring(x, lower), DVec3::X * out);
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

    // A casing down each side of the car deck; the +Z one carries a
    // lounge over it and the wheelhouse.
    let mut white = Body::default();
    let mut glass = Body::default();
    let deck = FERRY_DEPTH;
    for (s, from, to) in [(1.0, -23.0, 23.0), (-1.0, -20.0, 20.0)] {
        let outer = half_beam(0.0) - 0.15;
        let (za, zb) = (s * (outer - CASING), s * outer);
        // Its ends raked back from the deck, as the photos' are.
        prism(
            &mut white,
            &[
                (from, deck),
                (to, deck),
                (to - RAKE, deck + TWEEN),
                (from + RAKE, deck + TWEEN),
            ],
            za.min(zb),
            za.max(zb),
        );
        // A row of portholes down its outside, in dark glass.
        let mut x = from + RAKE + 0.4;
        while x < to - RAKE - 0.3 {
            let z = s * (outer + 0.01);
            shapes::add(
                &mut glass,
                shapes::mbox(
                    [x - 0.35, deck + 1.2, z.min(z - s * 0.03)],
                    [x + 0.35, deck + 1.9, z.max(z - s * 0.03)],
                    0.0,
                    false,
                ),
            );
            x += 3.0;
        }
    }
    // The lounge over the +Z casing, a deck high, windows all down both
    // its sides.
    let outer = half_beam(0.0) - 0.15;
    let lounge = (outer - CASING - 0.4, outer);
    let (l0, l1) = (-16.0, 16.0);
    let lounge_floor = deck + TWEEN;
    prism(
        &mut white,
        &[
            (l0, lounge_floor),
            (l1, lounge_floor),
            (l1 - RAKE, lounge_floor + TWEEN),
            (l0 + RAKE, lounge_floor + TWEEN),
        ],
        lounge.0,
        lounge.1,
    );
    for z in [lounge.0 - 0.01, lounge.1 + 0.01] {
        let s = if z > lounge.0 { 1.0 } else { -1.0 };
        let mut x = l0 + RAKE + 0.4;
        while x + 1.8 <= l1 - RAKE - 0.4 {
            shapes::add(
                &mut glass,
                shapes::mbox(
                    [x, lounge_floor + 0.9, (z).min(z - s * 0.03)],
                    [x + 1.8, lounge_floor + 2.1, (z).max(z - s * 0.03)],
                    0.0,
                    false,
                ),
            );
            x += 2.1;
        }
    }
    // The wheelhouse over the lounge's middle, windows all round, its
    // roof overhanging a little.
    let wh_floor = lounge_floor + TWEEN;
    let (w0, w1) = (-4.5, 4.5);
    let (wz0, wz1) = (lounge.0 + 0.3, lounge.1 - 0.2);
    shapes::add(
        &mut white,
        shapes::mbox([w0, wh_floor, wz0], [w1, wh_floor + 1.1, wz1], 0.05, false),
    );
    shapes::add(
        &mut glass,
        shapes::mbox(
            [w0 + 0.05, wh_floor + 1.1, wz0 + 0.05],
            [w1 - 0.05, wh_floor + 2.3, wz1 - 0.05],
            0.0,
            false,
        ),
    );
    shapes::add(
        &mut white,
        shapes::mbox(
            [w0 - 0.4, wh_floor + 2.3, wz0 - 0.3],
            [w1 + 0.4, wh_floor + 2.55, wz1 + 0.3],
            0.04,
            false,
        ),
    );
    // A slim exhaust stack each side of the -Z casing's middle, black at
    // its top.
    let mut soot = Body::default();
    for x in [-7.0, 7.0] {
        let z = -(outer - CASING / 2.0);
        shapes::add(
            &mut white,
            shapes::mbox(
                [x - 0.45, deck + TWEEN, z - 0.6],
                [x + 0.45, deck + TWEEN + 3.2, z + 0.6],
                0.08,
                false,
            ),
        );
        shapes::add(
            &mut soot,
            shapes::mbox(
                [x - 0.47, deck + TWEEN + 3.2, z - 0.62],
                [x + 0.47, deck + TWEEN + 3.6, z + 0.62],
                0.06,
                false,
            ),
        );
    }
    // A rubbing band round the hull at the deck's edge, and railings
    // along the car deck's ends past the casings.
    let mut belt = Body::default();
    for side in [-1.0, 1.0] {
        let points: Vec<DVec3> = xs
            .iter()
            .map(|&x| DVec3::new(m(x), m(deck - 0.25), m(side * (half_beam(x) + 0.12))))
            .collect();
        shapes::add(&mut belt, shapes::tube(&points, m(0.2), 6));
    }
    let mut rails = Body::default();
    for side in [-1.0, 1.0] {
        for (a, b) in [(-half + 0.5, -23.5), (23.5, half - 0.5)] {
            let along: Vec<f64> = (0..=6).map(|k| a + (b - a) * k as f64 / 6.0).collect();
            for &x in &along {
                let z = side * (half_beam(x) - 0.1);
                shapes::add(
                    &mut rails,
                    shapes::tube(
                        &[
                            DVec3::new(m(x), m(deck), m(z)),
                            DVec3::new(m(x), m(deck + 1.1), m(z)),
                        ],
                        m(0.03),
                        8,
                    ),
                );
            }
            for h in [0.55, 1.1] {
                let line: Vec<DVec3> = along
                    .iter()
                    .map(|&x| DVec3::new(m(x), m(deck + h), m(side * (half_beam(x) - 0.1))))
                    .collect();
                shapes::add(&mut rails, shapes::tube(&line, m(0.025), 8));
            }
        }
    }
    add("FerryStackTops", soot, Material::SmoothPlastic, SOOT);
    add("FerryFenderBelt", belt, Material::Rubber, SOOT);
    add("FerryRailings", rails, Material::SmoothPlastic, WHITE);
    add("FerryCasings", white, Material::SmoothPlastic, WHITE);
    add("FerryWindows", glass, Material::SmoothPlastic, GLASS);

    // A hinged ramp at each end of the car deck, raised as a gate a
    // little over a metre high (lowered at a slip).
    let mut ramps = Body::default();
    for out in [-1.0, 1.0] {
        let x = out * (half - 0.4);
        shapes::add(
            &mut ramps,
            shapes::mbox(
                [x.min(x + out * 0.35), deck, -4.2],
                [x.max(x + out * 0.35), deck + 1.2, 4.2],
                0.04,
                false,
            ),
        );
    }
    add("FerryRamps", ramps, Material::SmoothPlastic, HULL);
    // The mast over the wheelhouse, with a yard across it.
    let mut mast = Body::default();
    let top = wh_floor + 2.55;
    let mz = (wz0 + wz1) / 2.0;
    shapes::add(
        &mut mast,
        shapes::tube(
            &[
                DVec3::new(0.0, m(top), m(mz)),
                DVec3::new(0.0, m(top + 6.5), m(mz)),
            ],
            m(0.12),
            10,
        ),
    );
    shapes::add(
        &mut mast,
        shapes::tube(
            &[
                DVec3::new(0.0, m(top + 4.5), m(mz - 1.6)),
                DVec3::new(0.0, m(top + 4.5), m(mz + 1.6)),
            ],
            m(0.06),
            8,
        ),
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
        assert!(lo.y.abs() < 1e-3 && (hi.y - FERRY_DEPTH).abs() < 1e-3);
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
