//! The built-in city bus: a 12.2 m (40 ft) low-floor transit bus of our
//! own design, from reference photos of North American city buses. Doors
//! are on the right (the kerb side), the driver sits front left.
//!
//! The body is lofted from horizontal slices: at each height, its outline
//! in plan is a rectangle with rounded corners (its front face, back face
//! and half width each a curve over height), so the stations of the
//! shell's grid go round the nose, along the side and round the tail, and
//! its rows go from under the floor's middle, up the side and over the
//! roof's rounded edge to its middle. The two sides are built from one
//! grid with their own windows and doors.

mod inside;

use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::shell::{self, Grid, Region, curve, skin};
use super::{
    DoorLeaf, Doorway, Look, Mesh, SeatSpot, SignSpot, Vehicle, VehicleScript, WheelSpot, cabin,
    mirror, wheel,
};

/// Front and back of the body, metres (front is -Z).
pub(crate) const FRONT: f64 = -6.1;
const BACK: f64 = 6.1;
/// Where the rounded corners in plan meet the straight sides.
const FRONT_CORNER_END: f64 = -5.76;
const BACK_CORNER_START: f64 = 5.86;
pub const FRONT_AXLE: f64 = -3.75;
pub const REAR_AXLE: f64 = 3.40;
pub const TYRE_RADIUS: f64 = 0.51;
const TYRE_WIDTH: f64 = 0.305;
const TRACK: f64 = 1.04;
/// The wheel arches' radius round the hubs.
const ARCH: f64 = 0.64;
/// The skirt's lower edge and the roof's middle.
const BOTTOM: f64 = 0.30;
const ROOF: f64 = 3.04;
/// Where the side turns over into the roof, and that edge's radius.
const EAVE: f64 = 2.88;
const EAVE_RADIUS: f64 = 0.15;
/// The window band: the belt below it and its top.
const BELT: f64 = 1.12;
const WINDOW_TOP: f64 = 2.52;
/// The doors on the kerb side, front to back along the body.
const FRONT_DOOR: (f64, f64) = (-5.68, -4.46);
const REAR_DOOR: (f64, f64) = (1.0, 2.22);
/// Each door's rubber seal round its edge, its leaves' frames, and the
/// split down its middle (each side of it).
const DOOR_SEAL: f64 = 0.02;
const DOOR_FRAME: f64 = 0.07;
const DOOR_SPLIT: f64 = 0.008;
/// The driver's side window, on the left.
const DRIVER_WINDOW: (f64, f64) = (-5.70, -4.42);

/// Rows of the grid: under the floor, up the side, over the roof.
const UNDER_ROWS: usize = 4;
const SIDE_HEIGHTS: [f64; 21] = [
    BOTTOM, 0.335, 0.40, 0.48, 0.58, 0.68, 0.78, 0.92, 1.04, BELT, 1.16, 1.6, 2.05, SLIDER.0,
    SLIDER.1, 2.45, WINDOW_TOP, 2.58, 2.70, 2.80, EAVE,
];
/// The bar across each side window under its upper sliding part.
const SLIDER: (f64, f64) = (2.08, 2.11);
const EAVE_ROWS: usize = 4;
const ROOF_ROWS: usize = 3;
const ROWS: usize = UNDER_ROWS + SIDE_HEIGHTS.len() + EAVE_ROWS + ROOF_ROWS;

/// Panels, for gaps between them.
const SKIRT: u16 = 1;
const UPPER: u16 = 2;
const FRONT_CAP: u16 = 3;
const BACK_CAP: u16 = 4;
const ROOF_PANEL: u16 = 5;
const BUMPER: u16 = 6;
const UNDER: u16 = 7;
const GLASS: u16 = 8;
const GLASS_UPPER: u16 = 20;
const SIGN: u16 = 9;
const DOOR: u16 = 10;
const LAMP: u16 = 11;
const LAMP_BACK: u16 = 12;
const LOUVRE: u16 = 13;
const DOOR_LEAF: u16 = 14;
const FRONT_CORNER: u16 = 15;
const FRONT_APRON: u16 = 16;
const ENGINE_DOOR: u16 = 17;
const SIDE_LOUVRE: u16 = 18;
const LIVERY_BAND: u16 = 19;

/// The livery band's foot and top along the skirt, and its foot round
/// the back (over the bumper).
const BAND: (f64, f64) = (0.48, 0.92);
const BAND_REAR_FOOT: f64 = 0.72;
/// The engine bay's louvres in the side behind the rear wheel.
const SIDE_LOUVRES: (f64, f64) = (4.2, 4.95);
const SIDE_LOUVRE_HEIGHT: (f64, f64) = (0.48, 1.04);
/// How far up the headlamp's rows rise at the corners, so the lamps slant
/// up toward the sides.
const LAMP_RISE: f64 = 0.08;

/// The tail lamps' strip round the back (Rear(a)), and how far across the
/// engine louvres over them reach.
const TAIL_ROUND: (f64, f64) = (0.615, 0.715);
const LOUVRE_ROUND: f64 = 0.55;

/// The headlamps round the front corners: how far round (Front(a)) and
/// how high.
const LAMP_ROUND: (f64, f64) = (0.5, 0.95);
const LAMP_HEIGHT: (f64, f64) = (0.68, 0.92);
/// The headsigns' rows, and where along the kerb side the side one is.
const SIGN_ROWS: (f64, f64) = (2.58, 2.80);
const SIDE_SIGN: (f64, f64) = (-4.3, -3.0);
/// The glass band's black frame along its foot and top.
const GLASS_FOOT: f64 = 1.16;
const GLASS_TOP: f64 = 2.45;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Zone {
    /// Round the nose: 0 its middle, 1 where the side begins.
    Front(f64),
    Side(f64),
    /// Round the tail: 0 its middle, 1 where the side ends.
    Rear(f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hand {
    Right,
    Left,
}

/// The front face's Z at height `y`: the deep bumper standing out, the
/// windscreen leaning back, and over it the brow round the headsign
/// sloping back to the roof.
fn front_z(y: f64) -> f64 {
    curve(
        &[
            (BOTTOM, -6.06),
            (0.36, -6.13),
            (0.56, -6.13),
            (0.62, -6.085),
            (BELT, -6.07),
            (WINDOW_TOP, -5.965),
            // The brow standing out over the windscreen, round the sign.
            (2.58, -6.03),
            (2.80, -6.0),
            // No further back than the roof's edge can round over from:
            // its eave must stay ahead of where the roof's rows meet.
            (EAVE, -5.925),
        ],
        y,
    )
}

fn back_z(y: f64) -> f64 {
    curve(
        &[
            (BOTTOM, 6.05),
            (0.40, 6.10),
            (0.70, 6.10),
            (0.80, 6.065),
            (EAVE, 6.045),
        ],
        y,
    )
}

/// Half the width at height `y`: the sides lean in a little above the belt.
fn half_width(y: f64) -> f64 {
    curve(
        &[
            (BOTTOM, 1.272),
            (0.40, 1.295),
            (BELT, 1.295),
            (WINDOW_TOP, 1.27),
            (EAVE, 1.262),
        ],
        y,
    )
}

/// How far row height `y` is lifted at `zone`: the headlamp's rows rise
/// toward the front corners (and die away along the side), so the lamps
/// slant up toward the sides with their edges still on rows.
fn lamp_lift(zone: Zone, y: f64) -> f64 {
    let toward = match zone {
        Zone::Front(a) => shell::smoothstep(0.45, 0.95, a),
        Zone::Side(z) => 1.0 - ((z - FRONT_CORNER_END) / 0.25).clamp(0.0, 1.0),
        Zone::Rear(_) => 0.0,
    };
    if toward == 0.0 {
        return 0.0;
    }
    let share = curve(
        &[
            (0.58, 0.0),
            (0.68, 0.35),
            (0.78, 0.7),
            (0.92, 1.0),
            (1.04, 0.5),
            (BELT, 0.0),
        ],
        y,
    )
    .max(0.0);
    let share = if (0.58..BELT).contains(&y) {
        share
    } else {
        0.0
    };
    LAMP_RISE * toward * share
}

/// The wheel arch's top at `z`, or nothing where there's no arch.
/// The front wheels' furthest turn (the inner wheel's, at the Truck
/// preset's 38° with full Ackermann, and a little more), degrees.
pub(crate) const FRONT_LOCK: f64 = 42.0;

/// How far in from the middle a wheel well's inner wall stands: in from
/// the tyre's inner face at its furthest turn, 3 cm clear.
pub(super) fn well_inside(axle: f64) -> f64 {
    let lock = if axle == FRONT_AXLE {
        FRONT_LOCK.to_radians()
    } else {
        0.0
    };
    let reach = TYRE_WIDTH / 2.0 * lock.cos() + TYRE_RADIUS * lock.sin();
    TRACK - reach.max(TYRE_WIDTH / 2.0) - 0.03
}

fn arch(z: f64) -> Option<f64> {
    [FRONT_AXLE, REAR_AXLE].iter().find_map(|&axle| {
        let d = (z - axle).abs();
        (d <= ARCH).then(|| TYRE_RADIUS + (ARCH * ARCH - d * d).sqrt())
    })
}

/// A point of the outline at height `y`, and its way out in plan.
fn outline(zone: Zone, y: f64) -> (DVec3, DVec3) {
    let w = half_width(y);
    let corner = |face: f64, end: f64, a: f64, sign: f64| {
        // Straight across the face, then a quarter round to the side.
        let r = (end - face).abs();
        let straight = w - r;
        let arc = std::f64::consts::FRAC_PI_2 * r;
        let s = a * (straight + arc);
        if s <= straight {
            (DVec3::new(s, y, face), DVec3::new(0.0, 0.0, -sign))
        } else {
            let t = (s - straight) / r;
            let out = DVec3::new(t.sin(), 0.0, -sign * t.cos());
            (DVec3::new(straight, y, end) + out * r, out)
        }
    };
    match zone {
        Zone::Front(a) => corner(front_z(y), FRONT_CORNER_END, a, 1.0),
        Zone::Rear(a) => corner(back_z(y), BACK_CORNER_START, a, -1.0),
        Zone::Side(z) => (DVec3::new(w, y, z), DVec3::X),
    }
}

fn stations() -> Vec<Zone> {
    let mut zones: Vec<Zone> = (0..=12).map(|k| Zone::Front(k as f64 / 12.0)).collect();
    let mut keys: Vec<f64> = vec![FRONT_CORNER_END + 0.001, BACK_CORNER_START - 0.001];
    let mut z = FRONT_CORNER_END;
    while z < BACK_CORNER_START {
        keys.push(z);
        z += 0.3;
    }
    for axle in [FRONT_AXLE, REAR_AXLE] {
        for k in 0..=36 {
            keys.push(axle - ARCH + 2.0 * ARCH * k as f64 / 36.0);
        }
        keys.extend([axle - ARCH - 0.003, axle + ARCH + 0.003]);
    }
    for (a, b) in [FRONT_DOOR, REAR_DOOR] {
        let mid = (a + b) / 2.0;
        keys.extend([
            a,
            b,
            a + DOOR_SEAL,
            b - DOOR_SEAL,
            a + DOOR_FRAME,
            b - DOOR_FRAME,
            mid - DOOR_SPLIT,
            mid + DOOR_SPLIT,
            mid - DOOR_FRAME + DOOR_SEAL,
            mid + DOOR_FRAME - DOOR_SEAL,
        ]);
    }
    let (a, b) = DRIVER_WINDOW;
    keys.extend([a, b, a + 0.06, b - 0.06]);
    keys.extend([SIDE_LOUVRES.0, SIDE_LOUVRES.1, SIDE_SIGN.0, SIDE_SIGN.1]);
    keys.extend(window_pillars().iter().flat_map(|&(a, b)| [a, b]));
    keys.retain(|&z| z > FRONT_CORNER_END && z < BACK_CORNER_START);
    keys.sort_by(f64::total_cmp);
    keys.dedup_by(|a, b| (*a - *b).abs() < 0.002);
    zones.extend(keys.into_iter().map(Zone::Side));
    zones.extend((0..=10).rev().map(|k| Zone::Rear(k as f64 / 10.0)));
    zones
}

/// The side windows' pillars, front to back.
fn window_pillars() -> Vec<(f64, f64)> {
    [-3.0, -1.55, -0.1, 2.38, 3.83, 5.2]
        .iter()
        .map(|&z| (z - 0.025, z + 0.025))
        .collect()
}

/// The middle of the roof or the floor that a station's rows run to.
fn hub_z(zone: Zone) -> f64 {
    match zone {
        Zone::Front(_) => FRONT_CORNER_END,
        Zone::Side(z) => z,
        Zone::Rear(_) => BACK_CORNER_START,
    }
}

fn grid(zones: &[Zone]) -> Grid {
    let mut points = Vec::with_capacity(zones.len() * ROWS);
    for &zone in zones {
        let lift = match zone {
            Zone::Side(z) => arch(z),
            _ => None,
        };
        let side: Vec<DVec3> = SIDE_HEIGHTS
            .iter()
            .map(|&y| {
                let y = y + lamp_lift(zone, y);
                outline(zone, lift.map_or(y, |top| y.max(top))).0
            })
            .collect();
        let under_hub = DVec3::new(0.0, BOTTOM, hub_z(zone));
        for k in 0..UNDER_ROWS {
            let t = k as f64 / UNDER_ROWS as f64;
            let first = DVec3::new(side[0].x, BOTTOM, side[0].z);
            points.push(under_hub + (first - under_hub) * t);
        }
        points.extend(&side);
        let (rim, out) = outline(zone, EAVE);
        for k in 1..=EAVE_ROWS {
            let phi = k as f64 / EAVE_ROWS as f64 * std::f64::consts::FRAC_PI_2;
            let d = EAVE_RADIUS * (1.0 - phi.cos());
            points.push(rim - out * d + DVec3::Y * (EAVE_RADIUS * phi.sin()));
        }
        let edge = rim - out * EAVE_RADIUS + DVec3::Y * EAVE_RADIUS;
        let hub = DVec3::new(0.0, ROOF, hub_z(zone));
        for k in 1..=ROOF_ROWS {
            let t = k as f64 / ROOF_ROWS as f64;
            points.push(edge + (hub - edge) * t);
        }
    }
    Grid {
        stations: zones.len(),
        rows: ROWS,
        points,
    }
}

/// The zone of the cell after station `i`.
fn cell_zone(zones: &[Zone], i: usize) -> Zone {
    match (zones[i], zones[i + 1]) {
        (Zone::Side(a), Zone::Side(b)) => Zone::Side((a + b) / 2.0),
        (Zone::Front(a), Zone::Front(b)) => Zone::Front((a + b) / 2.0),
        (Zone::Front(_), Zone::Side(_)) => Zone::Front(1.0),
        (Zone::Rear(a), Zone::Rear(b)) => Zone::Rear((a + b) / 2.0),
        (Zone::Side(_), Zone::Rear(_)) => Zone::Rear(1.0),
        (a, _) => a,
    }
}

/// The door leaves: each door's two, fore and aft, front door first.
const LEAVES: [&str; 4] = [
    "FrontDoorFore",
    "FrontDoorAft",
    "RearDoorFore",
    "RearDoorAft",
];
/// Seconds a door takes to open or close, and the kneel to go down or up.
pub const DOOR_TIME: f64 = 1.8;
pub const KNEEL_TIME: f64 = 2.0;
/// How far kneeling lowers the front kerb-side corner, metres.
pub const KNEEL_DROP: f64 = 0.09;
/// How far each leaf swings out, degrees.
const DOOR_SWING: f64 = 85.0;

/// Which leaf (an index into [`LEAVES`]) the cell at station `i`, row `j`
/// on the right is, if any: the doorway inside its seal, under the
/// window tops.
fn leaf_of(zones: &[Zone], i: usize, j: usize) -> Option<usize> {
    let Zone::Side(z) = cell_zone(zones, i) else {
        return None;
    };
    if j < UNDER_ROWS || j - UNDER_ROWS + 1 >= SIDE_HEIGHTS.len() {
        return None;
    }
    let mid = (SIDE_HEIGHTS[j - UNDER_ROWS] + SIDE_HEIGHTS[j - UNDER_ROWS + 1]) / 2.0;
    let (door, (a, b)) = [FRONT_DOOR, REAR_DOOR]
        .into_iter()
        .enumerate()
        .find(|(_, (a, b))| z > *a && z < *b)?;
    let centre = (a + b) / 2.0;
    let inside = z > a + DOOR_SEAL && z < b - DOOR_SEAL && (z - centre).abs() > DOOR_SPLIT;
    (inside && mid < WINDOW_TOP).then_some(door * 2 + usize::from(z > centre))
}

/// What the cell at station `i`, row `j` is on the `hand` side of the
/// body: the doorways are left open for the leaves.
fn region(zones: &[Zone], i: usize, j: usize, hand: Hand) -> Option<Region> {
    if hand == Hand::Right && leaf_of(zones, i, j).is_some() {
        return None;
    }
    region_with_leaves(zones, i, j, hand)
}

/// What the cell at station `i`, row `j` is on the `hand` side, the door
/// leaves included.
fn region_with_leaves(zones: &[Zone], i: usize, j: usize, hand: Hand) -> Option<Region> {
    let zone = cell_zone(zones, i);
    let paint = Region::panel;
    let glass = |panel| Region::glass(Look::TintedGlass, panel, 0.012);
    let black = |panel| Region::plain(Look::GlossBlack, panel);
    if j < UNDER_ROWS {
        if let Zone::Side(z) = zone
            && arch(z).is_some()
        {
            return None;
        }
        return Some(Region::plain(Look::Underbody, UNDER));
    }
    let side_row = j - UNDER_ROWS;
    if side_row + 1 >= SIDE_HEIGHTS.len() {
        return Some(paint(ROOF_PANEL));
    }
    let (y0, y1) = (SIDE_HEIGHTS[side_row], SIDE_HEIGHTS[side_row + 1]);
    let mid = (y0 + y1) / 2.0;
    match zone {
        Zone::Front(a) => Some(if mid < 0.53 {
            Region::plain(Look::BlackPlastic, BUMPER)
        } else if mid < LAMP_HEIGHT.0 {
            paint(FRONT_APRON)
        } else if (LAMP_HEIGHT.0..LAMP_HEIGHT.1).contains(&mid)
            && (LAMP_ROUND.0..LAMP_ROUND.1).contains(&a)
        {
            Region {
                cavity: 0.06,
                flange_look: Look::LampHousing,
                gap: 0.003,
                ..Region::glass(Look::HeadLens, LAMP, 0.002)
            }
        } else if mid > BELT && mid < WINDOW_TOP && a < 0.97 {
            if !(GLASS_FOOT..=GLASS_TOP).contains(&mid) || a > 0.93 {
                black(GLASS)
            } else {
                glass(GLASS)
            }
        } else if mid > WINDOW_TOP + 0.04 && mid < 2.80 && a < 0.78 {
            black(SIGN)
        } else if mid < BELT && a > LAMP_ROUND.0 {
            paint(FRONT_CORNER)
        } else {
            paint(FRONT_CAP)
        }),
        Zone::Rear(a) => Some(if mid < 0.72 {
            Region::plain(Look::BlackPlastic, BUMPER)
        } else if (0.78..1.6).contains(&mid) && (TAIL_ROUND.0..TAIL_ROUND.1).contains(&a) {
            black(LAMP)
        } else if (1.6..GLASS_TOP).contains(&mid) && a < LOUVRE_ROUND {
            Region::recessed(Look::BlackPlastic, LOUVRE, 0.035, Look::BlackPlastic)
        } else if (SIGN_ROWS.0..SIGN_ROWS.1).contains(&mid) && a < 0.4 {
            black(SIGN)
        } else if (0.78..1.6).contains(&mid) && a < LOUVRE_ROUND {
            paint(ENGINE_DOOR)
        } else {
            paint(BACK_CAP)
        }),
        Zone::Side(z) => {
            if let Some(top) = arch(z)
                && y1 <= top + 1e-6
            {
                return None;
            }
            let door = match hand {
                Hand::Right => [FRONT_DOOR, REAR_DOOR]
                    .into_iter()
                    .find(|&(a, b)| z > a && z < b),
                Hand::Left => None,
            };
            if let Some((a, b)) = door {
                // Two leaves meeting down the middle: each a glass pane in
                // a frame, a rubber seal round the doorway and the split.
                let centre = (a + b) / 2.0;
                let leaf = if z < centre { DOOR } else { DOOR_LEAF };
                let off_centre = (z - centre).abs();
                let frame = Region::plain(Look::WheelSteel, leaf);
                return Some(if mid >= WINDOW_TOP {
                    paint(UPPER)
                } else if z < a + DOOR_SEAL || z > b - DOOR_SEAL || off_centre < DOOR_SPLIT {
                    Region::plain(Look::BlackPlastic, DOOR + 100)
                } else if z < a + DOOR_FRAME
                    || z > b - DOOR_FRAME
                    || off_centre < DOOR_FRAME - DOOR_SEAL
                    || !(0.48..=GLASS_TOP).contains(&mid)
                {
                    frame
                } else {
                    glass(leaf)
                });
            }
            if hand == Hand::Right
                && (SIDE_SIGN.0..SIDE_SIGN.1).contains(&z)
                && (SIGN_ROWS.0..SIGN_ROWS.1).contains(&mid)
            {
                return Some(black(SIGN));
            }
            if (SIDE_LOUVRES.0..SIDE_LOUVRES.1).contains(&z)
                && (SIDE_LOUVRE_HEIGHT.0..SIDE_LOUVRE_HEIGHT.1).contains(&mid)
            {
                return Some(Region::recessed(
                    Look::BlackPlastic,
                    SIDE_LOUVRE,
                    0.03,
                    Look::BlackPlastic,
                ));
            }
            let pillar = window_pillars().iter().any(|&(a, b)| z > a && z < b);
            let windows = match hand {
                Hand::Right => z > FRONT_DOOR.1 && z < 5.6,
                Hand::Left => (z > DRIVER_WINDOW.0 && z < DRIVER_WINDOW.1) || (z > -4.3 && z < 5.6),
            };
            Some(if mid > BELT && mid < WINDOW_TOP && windows {
                if pillar
                    || !(GLASS_FOOT..=GLASS_TOP).contains(&mid)
                    || (SLIDER.0..SLIDER.1).contains(&mid)
                {
                    black(GLASS)
                } else if mid > SLIDER.1 {
                    // The upper sliding part, standing a little proud.
                    Region::glass(Look::TintedGlass, GLASS_UPPER, 0.004)
                } else {
                    glass(GLASS)
                }
            } else if mid < BELT {
                paint(SKIRT)
            } else {
                paint(UPPER)
            })
        }
    }
}

/// The livery band on the `hand` side: a coat over the paint along the
/// skirt and round the back, its edges on rows.
fn livery(zones: &[Zone], i: usize, j: usize, hand: Hand) -> Option<Region> {
    let r = region(zones, i, j, hand)?;
    if r.look != Look::Paint || j < UNDER_ROWS {
        return None;
    }
    let side_row = j - UNDER_ROWS;
    if side_row + 1 >= SIDE_HEIGHTS.len() {
        return None;
    }
    let mid = (SIDE_HEIGHTS[side_row] + SIDE_HEIGHTS[side_row + 1]) / 2.0;
    let foot = match cell_zone(zones, i) {
        Zone::Front(_) => return None,
        Zone::Rear(_) => BAND_REAR_FOOT,
        Zone::Side(_) => BAND.0,
    };
    (foot..BAND.1)
        .contains(&mid)
        .then(|| Region::sunk(Look::Livery, LIVERY_BAND, -0.0015))
}

/// The headlamps' insides on the right: two projectors in each, in
/// chrome bowls behind the lens, and an amber indicator beside them.
fn lamps() -> Mesh {
    let mut mesh = Mesh::default();
    let y = (LAMP_HEIGHT.0 + LAMP_HEIGHT.1) / 2.0;
    for (a, size) in [(0.6, 1.25), (0.72, 1.25), (0.86, 0.8)] {
        let (p, out) = outline(Zone::Front(a), y + lamp_lift(Zone::Front(a), y));
        let base = p - out * 0.055;
        let scaled = |pts: &[(f64, f64)]| -> Vec<DVec2> {
            pts.iter()
                .map(|&(x, r)| DVec2::new(x * size, r * size))
                .collect()
        };
        let bowl = scaled(&[(0.0, 0.0), (0.0, 0.05), (0.03, 0.055), (0.045, 0.05)]);
        let lens = scaled(&[(0.045, 0.038), (0.05, 0.02), (0.052, 0.0)]);
        let mut body = super::wheel::revolve(&bowl, 28, |_, _, _| 0.0);
        super::trim::orient_x_to(&mut body, base, out);
        mesh.add(Look::LampChrome, body);
        let mut body = super::wheel::revolve(&lens, 28, |_, _, _| 0.0);
        super::trim::orient_x_to(&mut body, base, out);
        mesh.add(
            if size < 1.0 {
                Look::AmberLens
            } else {
                Look::Glass
            },
            body,
        );
    }
    mesh
}

/// The front plate in its holder on the bumper, and a grab handle on each
/// door leaf beside the split.
fn plate_and_handles() -> Mesh {
    let mut mesh = Mesh::default();
    let (y, z) = (0.44, front_z(0.44));
    mesh.add(
        Look::BlackPlastic,
        super::trim::blob(
            DVec3::new(0.0, y, z - 0.006),
            [DVec3::X, DVec3::Y, DVec3::Z],
            [0.165, 0.085, 0.008],
            6.0,
            20,
        ),
    );
    mesh.add(
        Look::Plate,
        super::trim::blob(
            DVec3::new(0.0, y, z - 0.015),
            [DVec3::X, DVec3::Y, DVec3::Z],
            [0.152, 0.076, 0.002],
            8.0,
            20,
        ),
    );
    mesh
}

/// A grab handle on the outside of a leaf, beside the split (`side` -1 on
/// the fore leaf, 1 on the aft).
fn door_handle(door: (f64, f64), side: f64) -> Mesh {
    let mut mesh = Mesh::default();
    let z = (door.0 + door.1) / 2.0 + side * 0.11;
    let x = |y: f64| half_width(y) + 0.008;
    let points = [
        DVec3::new(x(0.95), 0.95, z),
        DVec3::new(x(0.95) + 0.045, 0.98, z),
        DVec3::new(x(1.5) + 0.045, 1.47, z),
        DVec3::new(x(1.5), 1.5, z),
    ];
    mesh.add(
        Look::WheelSteel,
        super::wheel::beam(&points, &|_| 0.022, 0.022, DVec3::Z),
    );
    mesh
}

/// The door leaves, each skinned from the body's own grid (so a shut
/// leaf is the body's surface) with its inside face and its handle,
/// hinged on the doorway's edge to swing out.
fn doors() -> Vec<DoorLeaf> {
    let zones = stations();
    let grid = grid(&zones);
    LEAVES
        .iter()
        .enumerate()
        .map(|(k, &name)| {
            let mine = |i: usize, j: usize| leaf_of(&zones, i, j) == Some(k);
            let mut mesh = skin(&grid, |i, j| {
                mine(i, j)
                    .then(|| region_with_leaves(&zones, i, j, Hand::Right))
                    .flatten()
            });
            mesh.extend(shell::lining(&grid, 0.04, |i, j| {
                let r = region_with_leaves(&zones, i, j, Hand::Right)?;
                (mine(i, j) && !matches!(r.look, Look::TintedGlass)).then_some(Look::WheelSteel)
            }));
            let door = [FRONT_DOOR, REAR_DOOR][k / 2];
            let aft = k % 2 == 1;
            mesh.extend(door_handle(door, if aft { 1.0 } else { -1.0 }));
            let y = 1.2;
            let z = if aft {
                door.1 - DOOR_SEAL
            } else {
                door.0 + DOOR_SEAL
            };
            DoorLeaf {
                name,
                mesh,
                hinge: DVec3::new(half_width(y), y, z),
                swing: if aft { -DOOR_SWING } else { DOOR_SWING },
                open_time: DOOR_TIME,
            }
        })
        .collect()
}

/// The bus kneeling `k` of the way down (0 to 1): how the level bus is
/// moved, as `p -> turn * p + shift` in metres from the ground under its
/// middle. It tips about the rear left tyre's foot, so the front kerb-side
/// corner goes down [`KNEEL_DROP`], the front left and rear right half
/// that.
pub fn kneel_pose(k: f64) -> (DVec3, glam::DQuat) {
    let drop = KNEEL_DROP * k.clamp(0.0, 1.0);
    let roll = (drop / 2.0 / (2.0 * TRACK)).atan();
    let pitch = (drop / 2.0 / (REAR_AXLE - FRONT_AXLE)).atan();
    let turn = glam::DQuat::from_rotation_z(-roll) * glam::DQuat::from_rotation_x(-pitch);
    let foot = DVec3::new(-TRACK, 0.0, REAR_AXLE);
    (foot - turn * foot, turn)
}

/// The slats in the engine bay's louvres behind the rear wheel, on the
/// right.
fn side_louvres() -> Mesh {
    let mut slats = Body::default();
    let mut y = SIDE_LOUVRE_HEIGHT.0 + 0.04;
    let (z0, z1) = SIDE_LOUVRES;
    while y < SIDE_LOUVRE_HEIGHT.1 - 0.02 {
        crate::street_kit::shapes::add(
            &mut slats,
            super::trim::blob(
                DVec3::new(half_width(y) - 0.016, y, (z0 + z1) / 2.0),
                [DVec3::X, DVec3::Y, DVec3::Z],
                [0.014, 0.012, (z1 - z0) / 2.0 - 0.012],
                5.0,
                12,
            ),
        );
        y += 0.055;
    }
    let mut mesh = Mesh::default();
    mesh.add(Look::Paint, slats);
    mesh
}

/// The tail lamps on the right, a column of round lamps up the black
/// strip (stop, tail, indicator, reversing), and the engine louvres' slats.
fn tail() -> Mesh {
    let mut mesh = Mesh::default();
    let a = (TAIL_ROUND.0 + TAIL_ROUND.1) / 2.0;
    for (y, look) in [
        (0.88, Look::TailLens),
        (1.07, Look::TailLens),
        (1.27, Look::AmberLens),
        (1.47, Look::Glass),
    ] {
        let (p, out) = outline(Zone::Rear(a), y);
        let ring = [
            DVec2::new(0.0, 0.074),
            DVec2::new(0.012, 0.074),
            DVec2::new(0.016, 0.066),
        ];
        let lens = [
            DVec2::new(0.006, 0.066),
            DVec2::new(0.018, 0.045),
            DVec2::new(0.022, 0.0),
        ];
        for (outline, look) in [(&ring[..], Look::LampChrome), (&lens[..], look)] {
            let mut body = super::wheel::revolve(outline, 32, |_, _, _| 0.0);
            super::trim::orient_x_to(&mut body, p, out);
            mesh.add(look, body);
        }
    }
    let edge = outline(Zone::Rear(LOUVRE_ROUND), 2.0).0.x;
    let mut slats = Body::default();
    let mut y = 1.64;
    while y < GLASS_TOP - 0.02 {
        crate::street_kit::shapes::add(
            &mut slats,
            super::trim::blob(
                DVec3::new(0.0, y, back_z(y) - 0.016),
                [DVec3::X, DVec3::Y, DVec3::Z],
                [edge - 0.01, 0.013, 0.016],
                5.0,
                12,
            ),
        );
        y += 0.068;
    }
    mesh.add(Look::Paint, slats);
    mesh
}

/// The mirrors on the right, each on an arm from over the windscreen's
/// corner, curving out and down to its head ahead of the corner, and the
/// wipers parked up the windscreen.
fn mirrors_and_wipers() -> (Mesh, Mesh) {
    let mut mirrors = Mesh::default();
    let top = 2.62;
    let foot = outline(Zone::Front(0.86), top).0;
    let head = DVec3::new(1.52, 2.02, -6.42);
    let arm: Vec<DVec3> = (0..=10)
        .map(|k| {
            let t = k as f64 / 10.0;
            // Out and forward first, then down to the head.
            let bend = DVec3::new(head.x, top - 0.04, head.z + 0.05);
            let a = foot.lerp(bend, t);
            let b = bend.lerp(head + DVec3::Y * 0.2, t);
            a.lerp(b, t)
        })
        .collect();
    mirrors.add(
        Look::GlossBlack,
        super::wheel::beam(&arm, &|_| 0.03, 0.03, DVec3::Y),
    );
    mirrors.add(
        Look::GlossBlack,
        super::trim::blob(
            head,
            [DVec3::X, DVec3::Y, DVec3::Z],
            [0.11, 0.2, 0.045],
            3.0,
            20,
        ),
    );
    mirrors.add(
        Look::Chrome,
        super::trim::blob(
            head + DVec3::Z * 0.042,
            [DVec3::X, DVec3::Y, DVec3::Z],
            [0.095, 0.18, 0.006],
            3.0,
            20,
        ),
    );
    let mut wipers = Mesh::default();
    for (from, to) in [((0.62, 1.22), (0.42, 2.32)), ((-0.08, 1.22), (-0.28, 2.32))] {
        let points: Vec<DVec3> = (0..=8)
            .map(|k| {
                let t = k as f64 / 8.0;
                let (x, y) = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
                DVec3::new(x, y, front_z(y) - 0.03)
            })
            .collect();
        wipers.add(
            Look::BlackPlastic,
            super::wheel::beam(&points, &|_| 0.025, 0.018, -DVec3::Z),
        );
    }
    (mirrors, wipers)
}

/// The wheel wells' liners on the right: an arched roof over each wheel
/// and an inner wall, so the arches show dark depth.
fn wells() -> Mesh {
    let mut body = Body::default();
    for axle in [FRONT_AXLE, REAR_AXLE] {
        let inner = well_inside(axle);
        let n = 48;
        let arc: Vec<DVec2> = (0..=n)
            .map(|k| {
                let t = std::f64::consts::PI * k as f64 / n as f64;
                DVec2::new(axle - ARCH * t.cos(), TYRE_RADIUS + ARCH * t.sin())
            })
            .collect();
        // The roof over the wheel, facing down and in toward it.
        let base = body.positions.len() as u32;
        for p in &arc {
            let down = DVec3::new(0.0, TYRE_RADIUS - p.y, axle - p.x).normalize();
            for x in [1.29, inner] {
                shell::push(&mut body, DVec3::new(x, p.y, p.x), down, [x, p.x]);
            }
        }
        for k in 0..n as u32 {
            let (a, b, c, d) = (
                base + 2 * k,
                base + 2 * k + 1,
                base + 2 * k + 3,
                base + 2 * k + 2,
            );
            // Wound to face down, toward the wheel.
            body.indices.extend([a, c, b, a, d, c]);
        }
        // The inner wall, facing out toward the wheel.
        let base = body.positions.len() as u32;
        for p in &arc {
            shell::push(&mut body, DVec3::new(inner, p.y, p.x), DVec3::X, [p.x, p.y]);
            shell::push(
                &mut body,
                DVec3::new(inner, BOTTOM, p.x),
                DVec3::X,
                [p.x, BOTTOM],
            );
        }
        for k in 0..n as u32 {
            let (a, b, c, d) = (
                base + 2 * k,
                base + 2 * k + 1,
                base + 2 * k + 3,
                base + 2 * k + 2,
            );
            body.indices.extend([a, c, b, a, d, c]);
        }
        // Its ends under the arch's foot, facing the wheel, so nothing of
        // the floor shows past the tyre.
        for end in [-1.0, 1.0] {
            let z = axle + end * ARCH;
            let toward = DVec3::Z * -end;
            let base = body.positions.len() as u32;
            for (x, y) in [
                (inner, BOTTOM),
                (1.29, BOTTOM),
                (1.29, TYRE_RADIUS),
                (inner, TYRE_RADIUS),
            ] {
                shell::push(&mut body, DVec3::new(x, y, z), toward, [x, y]);
            }
            let quad = [base, base + 1, base + 2, base, base + 2, base + 3];
            let normal = DVec3::X.cross(DVec3::Y);
            body.indices.extend(if normal.dot(toward) > 0.0 {
                quad
            } else {
                [base, base + 2, base + 1, base, base + 3, base + 2]
            });
        }
    }
    let mut mesh = Mesh::default();
    mesh.add(Look::Underbody, body);
    mesh
}

/// The fairing along the roof that hides its air conditioning and tanks:
/// lofted like the body, smaller, its front rising out of the brow over
/// the headsign.
fn fairing() -> Mesh {
    let mut body = Body::default();
    let (front, back, half, height) = (-5.74, 4.9, 1.02, 0.34);
    let slope = 1.5;
    let stations = 40;
    let section: Vec<DVec2> = vec![
        DVec2::new(half, 0.0),
        DVec2::new(half, height * 0.7),
        DVec2::new(half - 0.04, height * 0.92),
        DVec2::new(half - 0.12, height),
        DVec2::new(0.0, height + 0.01),
    ];
    let z_at = |k: usize| front + (back - front) * k as f64 / stations as f64;
    let scale = |z: f64| {
        let t = ((z - front) / slope).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        let u = ((back - z) / 0.25).clamp(0.0, 1.0);
        (t.max(0.08), u.max(0.3))
    };
    let r = section.len() as u32;
    for k in 0..=stations {
        let z = z_at(k);
        let (rise, end) = scale(z);
        for p in &section {
            let q = DVec3::new(
                p.x * (0.6 + 0.4 * rise) * (0.85 + 0.15 * end),
                ROOF - 0.02 + p.y * rise * end,
                z,
            );
            shell::push(&mut body, q, DVec3::Y, [z, p.y]);
        }
    }
    for k in 0..stations as u32 {
        for j in 0..r - 1 {
            let (a, b, c, d) = (
                k * r + j,
                k * r + j + 1,
                (k + 1) * r + j + 1,
                (k + 1) * r + j,
            );
            body.indices.extend([a, b, c, a, c, d]);
        }
    }
    recompute_normals(&mut body);
    let mut mesh = Mesh::default();
    mesh.add(Look::Paint, body);
    mesh
}

/// Smooth normals from the triangles.
fn recompute_normals(body: &mut Body) {
    let mut sum = vec![DVec3::ZERO; body.positions.len()];
    let p = |i: u32| {
        let q = body.positions[i as usize];
        DVec3::new(q[0].into(), q[1].into(), q[2].into())
    };
    for t in body.indices.chunks_exact(3) {
        let n = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
        for &i in t {
            sum[i as usize] += n;
        }
    }
    body.normals = sum
        .iter()
        .map(|n| {
            let n = n.normalize_or(DVec3::Y);
            [n.x as f32, n.y as f32, n.z as f32]
        })
        .collect();
}

/// The inside of the `hand` side: floor, walls and ceiling, leaving the
/// glass and doors open and the arches to their liners.
fn lining(zones: &[Zone], grid: &Grid, hand: Hand) -> Mesh {
    shell::lining(grid, 0.05, |i, j| {
        let r = region(zones, i, j, hand)?;
        if matches!(r.look, Look::Glass | Look::TintedGlass) || r.panel == DOOR {
            return None;
        }
        let near_arch = [i, i + 1].iter().any(|&k| match zones[k] {
            Zone::Side(z) => [FRONT_AXLE, REAR_AXLE]
                .iter()
                .any(|axle| (z - axle).abs() < ARCH + 0.01),
            _ => false,
        });
        if near_arch && j < UNDER_ROWS + 9 {
            return None;
        }
        Some(match j {
            j if j < UNDER_ROWS => Look::Carpet,
            j if j < UNDER_ROWS + 20 => Look::Lining,
            _ => Look::Headliner,
        })
    })
}

/// The bus's body: both sides, the wells, the roof fairing.
pub fn body() -> Mesh {
    let zones = stations();
    let grid = grid(&zones);
    let mut mesh = skin(&grid, |i, j| region(&zones, i, j, Hand::Right));
    mesh.extend(
        skin(&grid, |i, j| {
            let r = region(&zones, i, j, Hand::Right)?;
            (r.look == Look::HeadLens).then(|| Region::sunk(Look::LampHousing, LAMP_BACK, 0.06))
        })
        .mirrored_too(),
    );
    mesh.extend(lamps().mirrored_too());
    mesh.extend(tail().mirrored_too());
    let (mirrors, wipers) = mirrors_and_wipers();
    mesh.extend(mirrors.mirrored_too());
    mesh.extend(wipers);
    let left = skin(&grid, |i, j| region(&zones, i, j, Hand::Left));
    mesh.extend(skin(&grid, |i, j| livery(&zones, i, j, Hand::Right)));
    for (look, body) in &skin(&grid, |i, j| livery(&zones, i, j, Hand::Left)).bodies {
        mesh.add(*look, mirror(body));
    }
    mesh.extend(plate_and_handles());
    mesh.extend(side_louvres().mirrored_too());
    for (look, body) in &left.bodies {
        mesh.add(*look, mirror(body));
    }
    mesh.extend(wells().mirrored_too());
    for hand in [Hand::Right, Hand::Left] {
        let inside = lining(&zones, &grid, hand);
        if hand == Hand::Right {
            mesh.extend(inside);
        } else {
            for (look, body) in &inside.bodies {
                mesh.add(*look, mirror(body));
            }
        }
    }
    mesh.extend(fairing().mirrored_too());
    mesh.extend(inside::inside().mesh);
    // What it collides as: a shell people can walk in.
    let pieces: Vec<Vec<[f32; 3]>> = inside::walkable()
        .iter()
        .map(|&(low, high)| {
            (0..8)
                .map(|k| {
                    let pick = |bit: usize, a: f64, b: f64| if k & bit == 0 { a } else { b };
                    [
                        pick(1, low.x, high.x) as f32,
                        pick(2, low.y, high.y) as f32,
                        pick(4, low.z, high.z) as f32,
                    ]
                })
                .collect()
        })
        .collect();
    if let Some((_, paint)) = mesh.bodies.iter_mut().find(|(l, _)| *l == Look::Paint) {
        paint.pieces = pieces;
    }
    mesh
}

/// The headsigns: over the windscreen, on the kerb side over the first
/// windows behind the front door, and over the back, each on its black
/// panel and standing just off it.
fn signs() -> Vec<SignSpot> {
    let y = (SIGN_ROWS.0 + SIGN_ROWS.1) / 2.0;
    let height = SIGN_ROWS.1 - SIGN_ROWS.0 - 0.03;
    let (side_from, side_to) = SIDE_SIGN;
    vec![
        SignSpot {
            name: "HeadsignFront",
            at: DVec3::new(0.0, y, front_z(y) - 0.008),
            size: (1.9, height),
            yaw: 0.0,
        },
        SignSpot {
            name: "HeadsignSide",
            at: DVec3::new(half_width(y) + 0.008, y, (side_from + side_to) / 2.0),
            size: (side_to - side_from - 0.06, height),
            yaw: -90.0,
        },
        SignSpot {
            name: "HeadsignRear",
            at: DVec3::new(0.0, y, back_z(y) + 0.008),
            size: (1.0, height),
            yaw: 180.0,
        },
    ]
}

/// The city bus, made.
pub fn city_bus() -> Vehicle {
    let body = body();
    let wheels = [
        ("FrontLeft", -TRACK, FRONT_AXLE, true),
        ("FrontRight", TRACK, FRONT_AXLE, true),
        ("BackLeft", -TRACK, REAR_AXLE, false),
        ("BackRight", TRACK, REAR_AXLE, false),
    ]
    .map(|(name, x, z, front)| WheelSpot {
        name,
        at: DVec3::new(x, TYRE_RADIUS, z),
        steers: front,
        driven: !front,
        left: x < 0.0,
    })
    .to_vec();
    let driver_hip = DVec3::new(-0.72, 1.12, -4.95);
    let mut seats = vec![SeatSpot {
        name: "DriverSeat".into(),
        at: driver_hip,
        driver: true,
        facing: 0.0,
        stand_at: None,
    }];
    let room = inside::inside();
    for (k, (at, facing, stand)) in inside::passenger_seats(&room).into_iter().enumerate() {
        seats.push(SeatSpot {
            name: format!("Seat{}", k + 1),
            at,
            driver: false,
            facing,
            stand_at: Some(stand),
        });
    }
    // The sedan's wheel for now, moved to the driver.
    let (mut steering_wheel, at, axis) = cabin::steering_wheel();
    let to = DVec3::new(-0.72, 1.55, -5.45);
    moved(&mut steering_wheel, to - at);
    Vehicle {
        name: "City Bus",
        preset: "Truck",
        // 0 to 50 km/h in about 8 s, 80 km/h at most, braking at about
        // 5 m/s² (units per second, and per second squared).
        drive: vec![
            ("Torque", 16.0),
            ("MaxSpeed", 63.0),
            ("BrakeStrength", 14.0),
        ],
        body,
        wheel: wheel::truck_wheel(TYRE_RADIUS, TYRE_WIDTH, 0.286),
        wheel_radius: TYRE_RADIUS,
        wheel_width: TYRE_WIDTH,
        wheels,
        seats,
        steering_wheel,
        steering_at: to,
        steering_axis: axis,
        lights: Vec::new(),
        exit: DVec3::new(1.9, 0.0, -5.0),
        mass: 13000.0,
        signs: signs(),
        doors: doors(),
        doorways: inside::doorways()
            .map(|(name, (low, high))| Doorway { name, low, high })
            .to_vec(),
        scripts: vec![VehicleScript {
            name: "BusControls",
            source: include_str!("bus/controls.server.lua"),
        }],
        attributes: vec![
            ("DoorsOpen", axcenity_core::Value::String("None".into())),
            ("Kneel", axcenity_core::Value::Bool(false)),
            ("PosedBy", axcenity_core::Value::String(String::new())),
        ],
    }
}

fn moved(mesh: &mut Mesh, by: DVec3) {
    for (_, body) in &mut mesh.bodies {
        for p in &mut body.positions {
            *p = [p[0] + by.x as f32, p[1] + by.y as f32, p[2] + by.z as f32];
        }
    }
}
