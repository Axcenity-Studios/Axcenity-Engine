//! Highway lighting at real sizes: the cobra-head streetlight (a tapered
//! round galvanized pole 9.1 m tall on an anchor-bolted base plate, under
//! a tapered base cover or bare, on a round concrete foundation; a trussed
//! bracket arm; and a rounded light grey cobra-head luminaire with a flat
//! lens) and the high mast (a 16-sided tapered mast 30 m tall with a
//! ring of six floodlights at its head). Sizes in millimetres; a unit is
//! 0.35 m.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::DVec3;

use super::delineators::lathe;
use super::jersey::PRECAST_CONCRETE_MATERIAL;
use super::steel::{self, GALVANIZED_MATERIAL, MM, WEATHERED_MATERIAL};
use super::{BURY, LightBase, StreetLight, add, piece, put};
use crate::roads::Piece;

/// The cobra-head pole: mm from the ground to its top, its radius at the
/// foot and the top, and its arm's reach from the pole's middle.
pub(super) const COBRA_POLE: f64 = 9100.0;
const COBRA_FOOT: f64 = 125.0;
const COBRA_TOP: f64 = 60.0;
pub(super) const COBRA_REACH: f64 = 2100.0;
/// The arm's tube radius, where it leaves the pole (mm under the top),
/// and how far over the top its tip rises.
const ARM: f64 = 32.0;
const ARM_FROM: f64 = 200.0;
/// The bracket's brace: its radius, how far under the top it leaves the
/// pole, and where along the upper tube it meets it; the struts between
/// them (where along the upper tube) and their radius.
const BRACE: f64 = 22.0;
const BRACE_FROM: f64 = 1100.0;
const BRACE_MEETS: f64 = 0.62;
const STRUTS: [f64; 3] = [0.17, 0.31, 0.46];
const STRUT: f64 = 12.0;
const ARM_RISE: f64 = 450.0;
/// The cobra head: length, widest half-width, crown over and lens under
/// its axis.
const HEAD: [f64; 4] = [800.0, 170.0, 105.0, 45.0];
/// The share of the head's half-width its flat bottom (round the lens)
/// takes, and the corners round its cross-section.
const LENS_SHARE: f64 = 0.62;
const SECTION: usize = 17;

/// The high mast: mm tall, its radius at the foot and the top (across the
/// flats of its 16 sides), and its ring of floodlights' radius.
pub(super) const MAST: f64 = 30000.0;
const MAST_FOOT: f64 = 350.0;
const MAST_TOP: f64 = 130.0;
const MAST_RING: f64 = 1000.0;
const FLOODS: usize = 6;

/// The concrete foundation each stands on: radius (wide enough to carry
/// the plate's corners), how far it stands over the ground. And the base
/// plate: half its side, thickness; and the anchor bolts' distance from
/// the middle. And a cobra head's base cover: half its side at the foot
/// and the top, and its height.
const COBRA_FOOTING: [f64; 2] = [380.0, 100.0];
const COBRA_PLATE: [f64; 3] = [200.0, 32.0, 150.0];
const MAST_FOOTING: [f64; 2] = [820.0, 150.0];
const MAST_PLATE: [f64; 3] = [520.0, 50.0, 440.0];
const COVER: [f64; 3] = [240.0, 150.0, 480.0];
/// How far down a foundation's texture is moved, mm, so its road spray
/// lies under the ground.
const FOOTING_CLEAN: f64 = 400.0;

const HOUSING_GREY: Color3 = Color3::new(0.6, 0.62, 0.63);
/// A cobra head's painted aluminium housing, light grey.
const COBRA_GREY: Color3 = Color3::new(0.8, 0.81, 0.8);
const STEEL_TINT: Color3 = Color3::new(0.78, 0.79, 0.8);
const CONCRETE: Color3 = Color3::new(0.62, 0.61, 0.58);

/// Units from the ground to a cobra-head lamp's lens, and from its pole
/// out to the lens's middle.
pub(super) fn cobra_lamp(light_foot: DVec3, inward: DVec3) -> DVec3 {
    let tip = cobra_arm_tip(light_foot, inward);
    tip + inward * (HEAD[0] * 0.55 * MM) - DVec3::Y * (HEAD[3] * MM)
}

/// A high mast's lamps: the middle of its ring of floodlights.
pub(super) fn mast_lamp(light_foot: DVec3) -> DVec3 {
    light_foot + DVec3::Y * ((MAST - 400.0) * MM)
}

fn cobra_arm_tip(foot: DVec3, inward: DVec3) -> DVec3 {
    foot + inward * (COBRA_REACH * MM) + DVec3::Y * ((COBRA_POLE + ARM_RISE) * MM)
}

/// Lays one cobra-head streetlight: StreetLightPoles (pole and arm,
/// galvanized, colliding), StreetLightBases (the concrete foundation),
/// StreetLightBolts (base plate, nuts, hand-hole cover), StreetLightHeads
/// (the luminaire) and StreetLightLamps (its lens, glowing).
pub(super) fn cobra_head(
    light: &StreetLight,
    color: Color3,
    base: LightBase,
    out: &mut Vec<Piece>,
) -> Result<(), String> {
    let (foot, inward) = (light.foot, light.inward);
    let along = inward.cross(DVec3::Y).normalize_or_zero();
    let plate_top = COBRA_FOOTING[1] + COBRA_PLATE[1];
    let bare = base == LightBase::Plate;
    footing(
        out,
        foot,
        inward,
        COBRA_FOOTING,
        bare.then_some(COBRA_PLATE),
        4,
        plate_top,
    );
    // The pole, tapering from the plate to its top, capped.
    let mut poles = lathe(
        foot,
        &[
            (0.0, COBRA_POLE + 12.0),
            (COBRA_TOP + 4.0, COBRA_POLE + 12.0),
            (COBRA_TOP + 4.0, COBRA_POLE),
            (COBRA_FOOT, plate_top),
            (COBRA_FOOT + 25.0, plate_top),
            (COBRA_FOOT + 25.0, plate_top - 20.0),
        ],
        16,
    );
    poles
        .pieces
        .push(hull_round(foot, COBRA_FOOT, plate_top, COBRA_POLE));
    // A tapered square cover over the plate and its anchor bolts.
    if base == LightBase::Cover {
        let [low, high, tall] = COVER;
        let from = foot + DVec3::Y * (COBRA_FOOTING[1] * MM);
        add(
            &mut poles,
            steel::bar(
                from,
                from + DVec3::Y * (tall * MM),
                inward,
                [low * MM; 2],
                [high * MM; 2],
                14.0 * MM,
                0.0,
            ),
        );
    }
    // The trussed bracket: a gently curved upper tube from just under the
    // pole's top out to the luminaire, a straight brace from lower down
    // up to meet it, and short struts between the two.
    let top = foot + DVec3::Y * (COBRA_POLE * MM);
    let tip = cobra_arm_tip(foot, inward);
    let root = top - DVec3::Y * (ARM_FROM * MM) + inward * (COBRA_TOP * MM);
    let bend = root + inward * (COBRA_REACH * 0.55 * MM) + DVec3::Y * ((ARM_RISE + 120.0) * MM);
    let upper = |t: f64| root * (1.0 - t) * (1.0 - t) + bend * 2.0 * t * (1.0 - t) + tip * t * t;
    let tube = |path: &[DVec3], radius: f64| {
        profile::sweep(&super::round(radius * MM, 12), path, &Sweep::default())
    };
    let curve: Vec<DVec3> = (0..=10).map(|k| upper(k as f64 / 10.0)).collect();
    add(&mut poles, tube(&curve, ARM)?);
    let brace_from = top - DVec3::Y * (BRACE_FROM * MM) + inward * ((COBRA_TOP + 10.0) * MM);
    let brace_to = upper(BRACE_MEETS);
    add(&mut poles, tube(&[brace_from, brace_to], BRACE)?);
    let out_of = |p: DVec3| (p - foot).dot(inward);
    for t in STRUTS {
        let on_upper = upper(t);
        let share = ((out_of(on_upper) - out_of(brace_from))
            / (out_of(brace_to) - out_of(brace_from)))
        .clamp(0.0, 1.0);
        let on_brace = brace_from + (brace_to - brace_from) * share;
        add(&mut poles, tube(&[on_brace, on_upper], STRUT)?);
    }
    let mut poles = piece("StreetLightPoles", poles, Material::Metal, STEEL_TINT, true);
    poles.variant = GALVANIZED_MATERIAL.to_owned();
    put(out, poles);
    // A clamp where each of the bracket's tubes meets the pole, and the
    // hand hole's cover.
    let mut bolts = Body::default();
    for (at, radius) in [(root, COBRA_TOP + 18.0), (brace_from, COBRA_TOP + 26.0)] {
        add(
            &mut bolts,
            lathe(
                at - inward * (COBRA_TOP * MM) - DVec3::Y * (60.0 * MM),
                &[(radius, 0.0), (radius, 120.0), (0.0, 120.0)],
                16,
            ),
        );
    }
    let hand_at = if bare {
        plate_top + 450.0
    } else {
        COBRA_FOOTING[1] + COVER[2] + 350.0
    };
    let hand = foot + DVec3::Y * (hand_at * MM) + inward * ((COBRA_FOOT - 8.0) * MM);
    add(
        &mut bolts,
        steel::bar(
            hand - DVec3::Y * (100.0 * MM),
            hand + DVec3::Y * (100.0 * MM),
            along,
            [50.0 * MM, 10.0 * MM],
            [50.0 * MM, 10.0 * MM],
            6.0 * MM,
            0.0,
        ),
    );
    let mut bolts = piece(
        "StreetLightBolts",
        bolts,
        Material::Metal,
        STEEL_TINT,
        false,
    );
    bolts.variant = WEATHERED_MATERIAL.to_owned();
    put(out, bolts);
    // The cobra head, on the arm's tip, and its lens.
    let (head, lens) = luminaire(tip, inward);
    put(
        out,
        piece(
            "StreetLightHeads",
            head,
            Material::Plastic,
            COBRA_GREY,
            false,
        ),
    );
    put(out, super::lamp_piece(lens, color));
    Ok(())
}

/// A cobra head on an arm's `tip`, its nose pointing `inward`: a slip
/// fitter round the arm, then the housing, swelling and narrowing to a
/// rounded nose, its crown curved and its underside flat round the lens.
fn luminaire(tip: DVec3, inward: DVec3) -> (Body, Body) {
    let along = inward.cross(DVec3::Y).normalize_or_zero();
    let [long, wide, crown, under] = HEAD;
    // Stations along it: (mm from the fitter's back, half-width, crown
    // over the axis, underside under it).
    let stations: [(f64, f64, f64, f64); 8] = [
        (0.0, 48.0, 48.0, 48.0),
        (140.0, 48.0, 48.0, 48.0),
        (160.0, 110.0, 70.0, under),
        (300.0, wide, crown, under),
        (520.0, wide - 8.0, crown - 10.0, under),
        (680.0, wide - 40.0, crown - 35.0, under),
        (760.0, wide - 90.0, crown - 62.0, under - 12.0),
        (long, 30.0, 20.0, 10.0),
    ];
    let sides = SECTION;
    let back = tip - inward * (40.0 * MM);
    // Round it: a hood over the axis, and under it rounded sides curling
    // in to a flat bottom round the lens.
    let ring = |&(s, w, c, u): &(f64, f64, f64, f64)| -> Vec<(DVec3, DVec3)> {
        let flat = w * LENS_SHARE;
        let mut section: Vec<(f64, f64, f64, f64)> = Vec::new();
        for k in 0..=8 {
            let a = std::f64::consts::PI * k as f64 / 8.0;
            let (x, y) = (w * a.cos(), c * a.sin());
            section.push((x, y, x / (w * w), y / (c * c)));
        }
        // Down the far side and round under, to the flat bottom.
        let (rx, ry) = (w - flat, u);
        for k in 1..=4 {
            let a = std::f64::consts::FRAC_PI_2 * k as f64 / 4.0;
            let (dx, dy) = (rx * a.cos(), ry * a.sin());
            section.push((-flat - dx, -dy, -dx / (rx * rx), -dy / (ry * ry)));
        }
        for k in 0..4 {
            let a = std::f64::consts::FRAC_PI_2 * (4 - k) as f64 / 4.0;
            let (dx, dy) = (rx * a.cos(), ry * a.sin());
            section.push((flat + dx, -dy, dx / (rx * rx), -dy / (ry * ry)));
        }
        section
            .into_iter()
            .map(|(x, y, nx, ny)| {
                let p = back + inward * (s * MM) + along * (x * MM) + DVec3::Y * (y * MM);
                let n = (along * nx + DVec3::Y * ny).normalize_or_zero();
                (p, n)
            })
            .collect()
    };
    let rings: Vec<Vec<(DVec3, DVec3)>> = stations.iter().map(ring).collect();
    let mut head = Body::default();
    for pair in rings.windows(2) {
        let base = head.positions.len() as u32;
        for (k, ((p0, n0), (p1, n1))) in pair[0].iter().zip(&pair[1]).enumerate() {
            for (p, n) in [(p0, n0), (p1, n1)] {
                head.positions.push([p.x as f32, p.y as f32, p.z as f32]);
                head.normals.push([n.x as f32, n.y as f32, n.z as f32]);
                head.uvs.push([k as f32 / sides as f32, 0.0]);
            }
        }
        for k in 0..sides as u32 {
            let j = (k + 1) % sides as u32;
            let (a, b, c, d) = (
                base + 2 * k,
                base + 2 * k + 1,
                base + 2 * j,
                base + 2 * j + 1,
            );
            head.indices.extend([a, c, b, b, c, d]);
        }
    }
    // The fitter's back and the nose, closed.
    for (ring, normal) in [(&rings[0], -inward), (&rings[rings.len() - 1], inward)] {
        let points: Vec<DVec3> = ring.iter().map(|(p, _)| *p).collect();
        steel::face(&mut head, &points, normal, &vec![[0.0; 2]; points.len()]);
    }
    fix_winding(&mut head);
    // The lens, a flat panel under the housing.
    let middle = back + inward * (480.0 * MM) - DVec3::Y * ((under + 4.0) * MM);
    let lens = steel::bar(
        middle - inward * (200.0 * MM),
        middle + inward * (200.0 * MM),
        along,
        [(wide * LENS_SHARE - 12.0) * MM, 5.0 * MM],
        [(wide * LENS_SHARE - 12.0) * MM, 5.0 * MM],
        3.0 * MM,
        0.0,
    );
    (head, lens)
}

/// Turns each triangle of `body` to face the way its corners' normals do.
fn fix_winding(body: &mut Body) {
    let at = |i: u32| DVec3::from(body.positions[i as usize].map(f64::from));
    let normal = |i: u32| DVec3::from(body.normals[i as usize].map(f64::from));
    for tri in body.indices.chunks_mut(3) {
        let face = (at(tri[1]) - at(tri[0])).cross(at(tri[2]) - at(tri[0]));
        if face.dot(normal(tri[0]) + normal(tri[1]) + normal(tri[2])) < 0.0 {
            tri.swap(1, 2);
        }
    }
}

/// Lays one high mast: StreetLightPoles (the mast, colliding),
/// StreetLightBases, StreetLightBolts, StreetLightHeads (the head frame,
/// lowering ring and floodlights) and StreetLightLamps (their lenses).
pub(super) fn high_mast(
    light: &StreetLight,
    color: Color3,
    out: &mut Vec<Piece>,
) -> Result<(), String> {
    let (foot, inward) = (light.foot, light.inward);
    let along = inward.cross(DVec3::Y).normalize_or_zero();
    let plate_top = MAST_FOOTING[1] + MAST_PLATE[1];
    footing(
        out,
        foot,
        inward,
        MAST_FOOTING,
        Some(MAST_PLATE),
        8,
        plate_top,
    );
    // Sixteen flat sides, tapering all the way up: the lathe's corners are
    // its edges, a little further out than the flats.
    let corner = 1.0 / (std::f64::consts::PI / 16.0).cos();
    let mut mast = lathe(
        foot,
        &[
            (0.0, MAST + 15.0),
            (MAST_TOP * corner + 10.0, MAST + 15.0),
            (MAST_TOP * corner, MAST),
            (MAST_FOOT * corner, plate_top),
            (MAST_FOOT * corner + 40.0, plate_top),
            (MAST_FOOT * corner + 40.0, plate_top - 30.0),
        ],
        16,
    );
    flat_sided(&mut mast, foot);
    mast.pieces
        .push(hull_round(foot, MAST_FOOT, plate_top, MAST));
    let mut mast = piece("StreetLightPoles", mast, Material::Metal, STEEL_TINT, true);
    mast.variant = GALVANIZED_MATERIAL.to_owned();
    put(out, mast);
    // The door near its foot, on the side away from the road.
    let door = foot + DVec3::Y * ((plate_top + 800.0) * MM) - inward * ((MAST_FOOT - 20.0) * MM);
    let mut bolts = steel::bar(
        door - DVec3::Y * (300.0 * MM),
        door + DVec3::Y * (300.0 * MM),
        along,
        [110.0 * MM, 14.0 * MM],
        [110.0 * MM, 14.0 * MM],
        8.0 * MM,
        0.0,
    );
    // The head: a ring frame round the top, a lowering ring under it, and
    // six floodlights round it tilted out and down.
    let crown = foot + DVec3::Y * (MAST * MM);
    let mut heads = lathe(
        crown - DVec3::Y * (900.0 * MM),
        &[
            (0.0, 1100.0),
            (MAST_TOP + 120.0, 1100.0),
            (MAST_TOP + 160.0, 950.0),
            (MAST_TOP + 160.0, 700.0),
            (MAST_TOP + 40.0, 650.0),
        ],
        16,
    );
    add(
        &mut heads,
        lathe(
            crown - DVec3::Y * (650.0 * MM),
            &[
                (MAST_RING - 30.0, 60.0),
                (MAST_RING + 30.0, 60.0),
                (MAST_RING + 30.0, 0.0),
                (MAST_RING - 30.0, 0.0),
                (MAST_RING - 30.0, 60.0),
            ],
            24,
        ),
    );
    let mut lenses = Body::default();
    for k in 0..FLOODS {
        let turn = std::f64::consts::TAU * (k as f64 + 0.5) / FLOODS as f64;
        let out_way = inward * turn.cos() + along * turn.sin();
        let side = DVec3::Y.cross(out_way).normalize_or_zero();
        let at = crown - DVec3::Y * (620.0 * MM) + out_way * (MAST_RING * MM);
        // A spoke from the mast out to the ring.
        add(
            &mut heads,
            steel::bar(
                crown - DVec3::Y * (620.0 * MM) + out_way * (MAST_TOP * MM),
                at,
                side,
                [25.0 * MM, 25.0 * MM],
                [25.0 * MM, 25.0 * MM],
                4.0 * MM,
                0.0,
            ),
        );
        // The floodlight: a box 550 × 450 × 180 mm on a yoke, its face
        // turned 55° down from level, out from the mast.
        let tilt = 55f64.to_radians();
        let face = (out_way * tilt.cos() - DVec3::Y * tilt.sin()).normalize();
        let centre = at + out_way * (120.0 * MM) - DVec3::Y * (220.0 * MM);
        add(
            &mut heads,
            steel::bar(
                centre - face * (90.0 * MM),
                centre + face * (90.0 * MM),
                side,
                [275.0 * MM, 225.0 * MM],
                [255.0 * MM, 205.0 * MM],
                20.0 * MM,
                0.0,
            ),
        );
        add(
            &mut heads,
            steel::bar(
                at,
                centre,
                side,
                [20.0 * MM, 20.0 * MM],
                [20.0 * MM, 20.0 * MM],
                3.0 * MM,
                0.0,
            ),
        );
        add(
            &mut lenses,
            steel::bar(
                centre + face * (90.0 * MM),
                centre + face * (96.0 * MM),
                side,
                [235.0 * MM, 185.0 * MM],
                [235.0 * MM, 185.0 * MM],
                2.0 * MM,
                0.0,
            ),
        );
    }
    add(&mut bolts, Body::default());
    let mut bolts = piece(
        "StreetLightBolts",
        bolts,
        Material::Metal,
        STEEL_TINT,
        false,
    );
    bolts.variant = WEATHERED_MATERIAL.to_owned();
    put(out, bolts);
    put(
        out,
        piece(
            "StreetLightHeads",
            heads,
            Material::Metal,
            HOUSING_GREY,
            false,
        ),
    );
    put(out, super::lamp_piece(lenses, color));
    Ok(())
}

/// Turns a lathe's smooth round normals into flat ones for each of its
/// sides (a mast's sixteen flats), so it reads as faceted.
fn flat_sided(body: &mut Body, foot: DVec3) {
    for (k, normal) in body.normals.iter_mut().enumerate() {
        let n = DVec3::from(normal.map(f64::from));
        if n.y.abs() > 0.9 {
            continue;
        }
        // Each quad's corners come in pairs round the lathe: average the
        // turn of this corner with its neighbour's to land on the flat.
        let p = DVec3::from(body.positions[k].map(f64::from)) - foot;
        let turn = p.z.atan2(p.x);
        let step = std::f64::consts::TAU / 16.0;
        let flat = ((turn / step).floor() + 0.5) * step;
        let flat = DVec3::new(flat.cos(), 0.0, flat.sin());
        let horizontal = DVec3::new(n.x, 0.0, n.z).length();
        let m = (flat * horizontal + DVec3::Y * n.y).normalize_or_zero();
        *normal = [m.x as f32, m.y as f32, m.z as f32];
    }
}

/// A round concrete foundation standing `footing[1]` mm over the ground
/// (radius `footing[0]`), a square base plate on it and `bolts` anchor
/// bolts with nuts through the plate: StreetLightBases and
/// StreetLightBolts.
fn footing(
    out: &mut Vec<Piece>,
    foot: DVec3,
    inward: DVec3,
    footing: [f64; 2],
    plate: Option<[f64; 3]>,
    bolts: usize,
    plate_top: f64,
) {
    let along = inward.cross(DVec3::Y).normalize_or_zero();
    let [radius, over] = footing;
    let mut base = lathe(
        foot,
        &[
            (0.0, over),
            (radius - 20.0, over),
            (radius, over - 20.0),
            (radius, -BURY / MM),
        ],
        32,
    );
    // Its texture's foot (the road spray) under the ground, so the part
    // that shows reads as clean concrete.
    for uv in &mut base.uvs {
        uv[1] -= (FOOTING_CLEAN * MM / 8.0) as f32;
    }
    base.pieces.push(hull_round(foot, radius, -BURY / MM, over));
    let mut base = piece("StreetLightBases", base, Material::Concrete, CONCRETE, true);
    base.variant = PRECAST_CONCRETE_MATERIAL.to_owned();
    put(out, base);
    // Under a base cover (no plate given), the plate and its bolts don't
    // show.
    let Some([half, thick, reach]) = plate else {
        return;
    };
    let middle = foot + DVec3::Y * ((over + thick / 2.0) * MM);
    let mut steel_bits = steel::bar(
        middle - DVec3::Y * (thick / 2.0 * MM),
        middle + DVec3::Y * (thick / 2.0 * MM),
        inward,
        [half * MM; 2],
        [half * MM; 2],
        6.0 * MM,
        0.0,
    );
    for k in 0..bolts {
        let turn = std::f64::consts::TAU * (k as f64 + 0.5) / bolts as f64;
        let way = inward * turn.cos() + along * turn.sin();
        let at = foot + way * (reach * MM) + DVec3::Y * (plate_top * MM);
        let size = if bolts > 4 { 55.0 } else { 38.0 };
        add(
            &mut steel_bits,
            steel::bar(
                at,
                at + DVec3::Y * (size * 0.8 * MM),
                inward,
                [size / 2.0 * MM; 2],
                [size / 2.0 * MM; 2],
                size * 0.2 * MM,
                0.0,
            ),
        );
        add(
            &mut steel_bits,
            lathe(
                at,
                &[
                    (0.0, size * 1.6),
                    (size * 0.3, size * 1.6),
                    (size * 0.3, size * 0.8),
                ],
                8,
            ),
        );
    }
    let mut steel_bits = piece(
        "StreetLightBolts",
        steel_bits,
        Material::Metal,
        STEEL_TINT,
        false,
    );
    steel_bits.variant = WEATHERED_MATERIAL.to_owned();
    put(out, steel_bits);
}

/// A convex hull of a round thing `radius` mm round from `from` to `to`
/// mm up from `foot`: an octagon at each end.
fn hull_round(foot: DVec3, radius: f64, from: f64, to: f64) -> Vec<[f32; 3]> {
    [from, to]
        .iter()
        .flat_map(|&y| {
            (0..8).map(move |k| {
                let turn = std::f64::consts::TAU * k as f64 / 8.0;
                let p = foot + DVec3::new(turn.cos() * radius, y, turn.sin() * radius) * MM;
                [p.x as f32, p.y as f32, p.z as f32]
            })
        })
        .collect()
}
