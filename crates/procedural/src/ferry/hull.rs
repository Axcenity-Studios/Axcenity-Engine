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

use super::{
    FERRY_BEAM, FERRY_DEPTH, FERRY_DRAUGHT, FERRY_LENGTH, casings, deck as car_deck, lift, looks,
    outside, topside, upper,
};
use crate::street_kit::{Fixture, Part, m, put, shapes};

const HULL: Color3 = Color3::new(0.1, 0.11, 0.14);
/// The band of colour along the casings' feet: the ferry's own.
const BAND: Color3 = Color3::new(0.0, 0.36, 0.42);
/// The light seams on the white casings and the dark hull's.
const WHITE_SEAM: Color3 = Color3::new(0.74, 0.75, 0.75);
const DARK_SEAM: Color3 = Color3::new(0.2, 0.21, 0.24);
/// The navigation lights' red and green, a ring buoy's orange, the
/// masts' stays and the whip antennas.
const RED_LIGHT: Color3 = Color3::new(1.0, 0.1, 0.08);
const GREEN_LIGHT: Color3 = Color3::new(0.1, 1.0, 0.35);
const BUOY: Color3 = Color3::new(0.95, 0.36, 0.06);
const STAY: Color3 = Color3::new(0.3, 0.3, 0.32);
const WHIP: Color3 = Color3::new(0.82, 0.82, 0.8);
const UPPER: Color3 = Color3::new(0.2, 0.23, 0.26);
const RAMP: Color3 = Color3::new(0.3, 0.27, 0.24);
const BOTTOM: Color3 = Color3::new(0.36, 0.1, 0.08);
const WHITE: Color3 = Color3::new(0.9, 0.9, 0.88);
const DECK: Color3 = Color3::new(0.33, 0.36, 0.34);
const GLASS: Color3 = Color3::new(0.06, 0.08, 0.1);
const MAST: Color3 = Color3::new(0.85, 0.85, 0.83);
const SOOT: Color3 = Color3::new(0.06, 0.06, 0.06);
const LOUNGE_WALL: Color3 = Color3::new(0.74, 0.76, 0.77);
const RAIL: Color3 = Color3::new(0.82, 0.83, 0.82);
const PAINT: Color3 = Color3::new(0.92, 0.92, 0.88);
const WALKWAY: Color3 = Color3::new(0.62, 0.56, 0.3);
const LAMP: Color3 = Color3::new(1.0, 0.96, 0.86);
const JOINT: Color3 = Color3::new(0.6, 0.61, 0.62);
const VENT: Color3 = Color3::new(0.22, 0.23, 0.25);
const SLAT: Color3 = Color3::new(0.7, 0.71, 0.72);
const KIOSK: Color3 = Color3::new(0.16, 0.2, 0.3);
const KIOSK_GLOW: Color3 = Color3::new(0.86, 0.9, 0.95);
const SEAT: Color3 = Color3::new(0.18, 0.32, 0.36);
const SHELL: Color3 = Color3::new(0.62, 0.64, 0.65);
const TABLE_TOP: Color3 = Color3::new(0.78, 0.74, 0.66);
const CHAIR_BLUE: Color3 = Color3::new(0.12, 0.3, 0.62);

/// A finish drawn from `image` (a lounge's carpet or signs), matte at
/// `roughness`.
fn textured(
    image: std::sync::Arc<axcenity_assets::Image>,
    roughness: f32,
) -> axcenity_assets::ModelMaterial {
    axcenity_assets::ModelMaterial {
        base_color: [1.0, 1.0, 1.0, 1.0],
        base_color_texture: Some(image),
        metalness: 0.0,
        roughness,
        ..axcenity_assets::ModelMaterial::default()
    }
}

/// Ship's paint in `color` (sRGB), dulled to `roughness`: the hull's
/// dark sides read dark from far off as matte paint does, not grey with
/// the sky's light as a glossy plastic would.
fn paint(color: Color3, roughness: f32) -> axcenity_assets::ModelMaterial {
    axcenity_assets::ModelMaterial {
        roughness,
        ..crate::sketch::material_look(Material::SmoothPlastic, color)
    }
}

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
pub(super) const BOOT_TOP: f64 = FERRY_DRAUGHT + 0.3;
/// The hull's sheer: how far its top rises toward each end, from how far
/// out.
const SHEER: f64 = 0.9;
const SHEER_FROM: f64 = 12.0;
/// The ramps: their length, width, and how far raised at sea (degrees).
const RAMP_LONG: f64 = 4.2;
const RAMP_WIDE: f64 = 8.6;
pub(super) const RAMP_UP: f64 = 68.0;
/// How far below level a docked end's ramp hangs, degrees: out of the way
/// of the slip's apron.
pub(super) const RAMP_DOWN: f64 = 80.0;
/// How far from the middle each ramp's hinge is, along, metres.
pub(super) const RAMP_HINGE: f64 = FERRY_LENGTH / 2.0 - 0.2;

/// What an end's ramp is in the ferry's model: raised as at sea, let
/// down where it's docked, or left out, a part of its own a ferry on its
/// way swings ([`ferry_ramp`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    Raised,
    Down,
    Apart,
}

/// Half the deck's width `x` metres along from the middle.
pub(super) fn half_beam(x: f64) -> f64 {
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
pub(super) fn sheer(x: f64) -> f64 {
    let t = ((x.abs() - SHEER_FROM) / (FERRY_LENGTH / 2.0 - SHEER_FROM)).clamp(0.0, 1.0);
    SHEER * t * t
}

/// How high the keel is `x` along.
fn keel(x: f64) -> f64 {
    let t = ((x.abs() - RISE_FROM) / (FERRY_LENGTH / 2.0 - RISE_FROM)).clamp(0.0, 1.0);
    END_RISE * t * t
}

/// How far out the hull's side is at height `y`, `x` along.
pub(super) fn side_at(x: f64, y: f64) -> f64 {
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
pub(super) fn fan(body: &mut Body, corners: &[DVec3], normal: DVec3) {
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
/// The corners of the plate [`plate`] makes (metres).
fn plate_corners(
    hinge: DVec2,
    way: DVec2,
    (length, thick): (f64, f64),
    half_width: f64,
) -> Vec<DVec3> {
    let across = DVec2::new(-way.y, way.x) * thick;
    let side = [
        hinge,
        hinge + way * length,
        hinge + way * length + across,
        hinge + across,
    ];
    side.into_iter()
        .flat_map(|p| [-half_width, half_width].map(|z| DVec3::new(p.x, p.y, z)))
        .collect()
}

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
    docked_ferry([false, false])
}

/// The car ferry with the ramp at each end (-X, +X) let down where it's
/// `docked` at a slip, out of the way under the slip's apron, which lies
/// on its car deck; raised as at sea where it isn't.
pub fn docked_ferry(docked: [bool; 2]) -> Fixture {
    ferry_with(docked.map(|down| if down { End::Down } else { End::Raised }))
}

/// One ferry ramp on its own, its hinge on its origin's Z axis, lying
/// level along +X with its top at the origin: turned about Z (up is
/// positive), it swings as on the ship.
pub fn ferry_ramp() -> Fixture {
    let mut ramp = Body::default();
    let (hinge, way) = (DVec2::new(0.0, -0.3), DVec2::X);
    plate(&mut ramp, hinge, way, (RAMP_LONG, 0.3), RAMP_WIDE / 2.0);
    let corners = plate_corners(hinge, way, (RAMP_LONG, 0.3), RAMP_WIDE / 2.0);
    let mut solid = super::solid::Pieces::new();
    super::solid::hull(&mut solid, corners);
    ramp.pieces = solid;
    Fixture {
        parts: vec![Part {
            collides: true,
            ..Part::new("FerryRamp", ramp, Material::SmoothPlastic, RAMP)
        }],
        ..Fixture::default()
    }
}

/// What of the car ferry is drawn only near
/// ([`outside::DETAILS_DRAWN_WITHIN`]): its plates' welded seams. A model
/// of its own, with the same origin as the ferry's (its keel's middle).
pub fn ferry_details() -> Fixture {
    let seams = outside::seams(FERRY_DEPTH);
    let top = topside::topside(FERRY_DEPTH);
    let mut parts = Vec::new();
    // Seams, stays and whips are drawn as wires: never thinner than a
    // pixel, fading as they get thinner than that, so they don't break
    // into dashes.
    for (name, body, material, color) in [
        (
            "FerryWhiteSeams",
            seams.white,
            Material::SmoothPlastic,
            WHITE_SEAM,
        ),
        (
            "FerryHullSeams",
            seams.dark,
            Material::SmoothPlastic,
            DARK_SEAM,
        ),
        ("FerryStays", top.stays, Material::Metal, STAY),
        ("FerryWhips", top.whips, Material::SmoothPlastic, WHIP),
        ("FerryRingBuoys", top.buoys, Material::SmoothPlastic, BUOY),
    ] {
        put(&mut parts, Part::new(name, body, material, color));
    }
    Fixture {
        parts,
        ..Fixture::default()
    }
}

/// The car ferry with each end's ramp (-X, +X) as `ends` has it.
pub fn ferry_with(ends: [End; 2]) -> Fixture {
    let mut parts = Vec::new();
    // Parts drawn in a finish of their own, put in after the rest.
    let mut finished = Vec::new();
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
        if lower {
            add(name, body, Material::SmoothPlastic, color);
        } else {
            finished.push(Part::finished(name, body, paint(color, 0.65)));
        }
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

    let deck = FERRY_DEPTH;
    let made = casings::casings(deck);
    let up = upper::upper(deck);
    let top = topside::topside(deck);
    let walks = (up.rails.clone(), up.steps.clone());
    let fit = car_deck::deck_fittings(deck);
    let lifts = lift::lifts(deck);
    let finish = outside::outside(deck, &xs);
    // The bulwarks' insides where the sheer rises past the car deck, at
    // the ends outside the casings' low points.
    let mut bulwarks = Body::default();
    for side in [-1.0, 1.0] {
        let rings: Vec<Vec<DVec3>> = xs
            .iter()
            .filter(|x| x.abs() >= casings::FOOT_END - 0.5)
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
    finished.push(Part::finished(
        "FerryStrakes",
        finish.strakes,
        paint(HULL, 0.5),
    ));
    finished.push(Part::finished("FerryBulwarks", bulwarks, paint(HULL, 0.65)));
    add("FerryBand", finish.band, Material::SmoothPlastic, BAND);
    let mut glass = up.glass;
    shapes::add(&mut glass, finish.windows);
    let mut frames = made.frames;
    shapes::add(&mut frames, up.frames);
    let mut white = made.white;
    shapes::add(&mut white, up.white);
    shapes::add(&mut white, finish.doors);
    shapes::add(&mut white, top.white);
    add("FerryCasings", white, Material::SmoothPlastic, WHITE);
    finished.push(Part::finished(
        "FerryHullSides",
        made.hull,
        paint(HULL, 0.65),
    ));
    let l = up.lounge;
    add("FerryLounge", l.walls, Material::SmoothPlastic, LOUNGE_WALL);
    add("FerryLoungeGlass", l.glass, Material::Glass, GLASS);
    add(
        "FerryLoungeFrames",
        l.frames,
        Material::SmoothPlastic,
        LOUNGE_WALL,
    );
    finished.push(Part::finished(
        "FerryLoungeFloor",
        l.floor,
        textured(looks::carpet(), 1.0),
    ));
    add(
        "FerryLoungeCeiling",
        l.ceiling,
        Material::SmoothPlastic,
        WHITE,
    );
    add("FerryLoungeLights", l.lights, Material::Neon, LAMP);
    add(
        "FerryLoungeCeilingJoints",
        l.joints,
        Material::SmoothPlastic,
        JOINT,
    );
    add("FerryLoungeVents", l.vents, Material::SmoothPlastic, VENT);
    add("FerryLoungeVentSlats", l.slats, Material::Metal, SLAT);
    add(
        "FerryLoungeSignBacks",
        l.sign_backs,
        Material::SmoothPlastic,
        VENT,
    );
    finished.push(Part::finished(
        "FerryLoungeSigns",
        l.signs,
        textured(looks::signs(), 0.6),
    ));
    add("FerryKiosk", l.kiosk, Material::SmoothPlastic, KIOSK);
    add(
        "FerryKioskFronts",
        l.kiosk_fronts,
        Material::Neon,
        KIOSK_GLOW,
    );
    add("FerryLoungeSeats", l.cushions, Material::Fabric, SEAT);
    add(
        "FerryLoungeSeatShells",
        l.shells,
        Material::SmoothPlastic,
        SHELL,
    );
    add(
        "FerryLoungeTables",
        l.tables,
        Material::SmoothPlastic,
        TABLE_TOP,
    );
    add("FerryLoungeSteel", l.steel, Material::Metal, RAIL);
    add("FerryLoungeHandles", l.handles, Material::Metal, RAIL);
    add(
        "FerryWheelchairSpaces",
        l.chair_mats,
        Material::SmoothPlastic,
        CHAIR_BLUE,
    );
    add("FerryLifts", lifts.houses, Material::SmoothPlastic, WHITE);
    add("FerryLiftDoors", lifts.doors, Material::Metal, RAIL);
    add(
        "FerryLiftFrames",
        lifts.frames,
        Material::SmoothPlastic,
        UPPER,
    );
    add(
        "FerryLiftSigns",
        lifts.signs,
        Material::SmoothPlastic,
        CHAIR_BLUE,
    );
    finished.push(Part::finished(
        "FerryLiftPictograms",
        lifts.pictograms,
        textured(looks::signs(), 0.6),
    ));
    let mut dark = up.dark;
    shapes::add(&mut dark, top.dark);
    add("FerryUpperWorks", dark, Material::SmoothPlastic, UPPER);
    add("FerryWindows", glass, Material::SmoothPlastic, GLASS);
    add("FerryWindowFrames", frames, Material::SmoothPlastic, WHITE);
    let mut railings = up.railings;
    shapes::add(&mut railings, top.railings);
    add("FerryRailings", railings, Material::Metal, RAIL);
    add("FerryStairs", up.stairs, Material::Metal, UPPER);
    add("FerryLaneLines", fit.paint, Material::SmoothPlastic, PAINT);
    add(
        "FerryWalkways",
        fit.walkway_paint,
        Material::SmoothPlastic,
        WALKWAY,
    );
    add("FerryTieDowns", fit.ties, Material::Metal, SOOT);
    let mut lamps = fit.lamps;
    shapes::add(&mut lamps, top.lamps);
    add("FerryDeckLamps", lamps, Material::Neon, LAMP);
    add("FerryRedLights", top.red, Material::Neon, RED_LIGHT);
    add("FerryGreenLights", top.green, Material::Neon, GREEN_LIGHT);
    add("FerryHandrails", fit.handrails, Material::Metal, RAIL);

    // A hinged ramp at each end of the car deck, raised as at sea: a
    // ribbed steel plate on hinges at the deck's end.
    let mut ramps = Body::default();
    let mut raised = Vec::new();
    for (out, end) in [(-1.0, ends[0]), (1.0, ends[1])] {
        let hinge = DVec2::new(out * RAMP_HINGE, deck);
        let angle = if end == End::Down {
            -RAMP_DOWN
        } else {
            RAMP_UP
        }
        .to_radians();
        let way = DVec2::new(out * angle.cos(), angle.sin());
        if end != End::Apart {
            plate(&mut ramps, hinge, way, (RAMP_LONG, 0.3), RAMP_WIDE / 2.0);
        }
        if end == End::Raised {
            raised.push(plate_corners(hinge, way, (RAMP_LONG, 0.3), RAMP_WIDE / 2.0));
        }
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
    let mut mast = up.mast;
    shapes::add(&mut mast, top.masts);
    add("FerryMast", mast, Material::SmoothPlastic, MAST);
    for part in finished {
        put(&mut parts, part);
    }
    // What's solid of it: pieces only, no faces (so pushed, not put,
    // which leaves out a part with none).
    let solids = super::solid::ferry(deck, &walks, &raised);
    parts.push(Part {
        collides: true,
        ..Part::new(
            "FerrySolid",
            Body {
                pieces: solids,
                ..Body::default()
            },
            Material::SmoothPlastic,
            HULL,
        )
    });
    Fixture {
        parts,
        lights: topside::lights(deck),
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
            .filter(|p| p.name == "FerryHull" || p.name == "FerryBottom")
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
