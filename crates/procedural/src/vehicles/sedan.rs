//! The four-door family sedan: our own design, sized as a mid-size sedan
//! is (4.86 m long, 1.85 m wide, 1.445 m tall on a 2.82 m wheelbase,
//! 245/45 R19 tyres), shaped after photographs of the kind (a long low
//! hood, a fast windshield, a long roof whose rear glass runs well back
//! over a short deck, a shoulder crease, full-size rear door windows)
//! without any one maker's lines.

use glam::{DVec2, DVec3};

use super::shell::{self, Grid, Region, curve, skin, smoothstep};
use super::{Look, Mesh, SeatSpot, Vehicle, WheelSpot, cabin, trim, wheel};

/// Where the axles are (Z) and the wheels' middles across (X), metres.
pub const FRONT_AXLE: f64 = -1.41;
pub const REAR_AXLE: f64 = 1.41;
pub const TRACK: f64 = 0.80;
/// The tyre's radius and width.
pub const TYRE_RADIUS: f64 = 0.35;
pub const TYRE_WIDTH: f64 = 0.245;

/// The body's plan: its half width at the bumpers' height, its nose and
/// tail, and how deep the rounded corners at each end are.
const HALF_WIDTH: f64 = 0.925;
const NOSE: f64 = -2.36;
const TAIL: f64 = 2.44;
const FRONT_CORNER: f64 = 0.55;
const REAR_CORNER: f64 = 0.52;
/// How square the plan's corners are (2 round, higher squarer).
const FRONT_SQUARENESS: f64 = 2.0;
const REAR_SQUARENESS: f64 = 2.4;
/// The underside's height and how far in the wheel wells reach.
const FLOOR: f64 = 0.16;
const WELL: f64 = 0.30;
/// The sills' bottom edge.
const SILL: f64 = 0.21;
/// The wheel arches: their radius and the height of their middle.
const ARCH: f64 = 0.382;
const ARCH_MIDDLE: f64 = 0.358;

/// Where the windshield meets the hood (its middle), where the roof
/// starts and ends, and where the rear glass meets the trunk lid.
const COWL: f64 = -0.98;
const ROOF_FRONT: f64 = -0.24;
const ROOF_BACK: f64 = 0.95;
const DECK: f64 = 1.80;
/// Where the front door's leading edge is, where the doors meet (inside
/// the B-pillar), the rear door's trailing edge, and where the side
/// glass stops at the C-pillar.
const DOOR_FRONT: f64 = -0.86;
const MIRROR_SAIL: f64 = -0.70;
const B_PILLAR: (f64, f64) = (-0.045, 0.075);
const DOOR_BACK: f64 = 1.0;
const GLASS_BACK: f64 = 1.55;
/// The rear door's window frame, between its glass and the quarter glass.
const DOOR_FRAME: (f64, f64) = (DOOR_BACK - 0.035, DOOR_BACK + 0.012);
/// Where the bumpers end at the sides.
const FRONT_BUMPER_END: f64 = -1.79;
const REAR_BUMPER_END: f64 = 1.79;
/// Where the tail lamps start along the rear quarters, wrapping the
/// corners.
const TAIL_LAMP_SIDE: f64 = 1.62;

/// How far round the nose (0 the middle, 1 the side) the grille reaches
/// and the headlamps start: on a station, so its edge is straight.
pub const GRILLE_HALF: f64 = 0.316;

/// The panels, for gaps between them.
pub mod cage_body;

mod panel {
    pub const HOOD: u16 = 1;
    pub const FRONT_BUMPER: u16 = 2;
    pub const FENDER: u16 = 3;
    pub const FRONT_DOOR: u16 = 4;
    pub const REAR_DOOR: u16 = 5;
    pub const QUARTER: u16 = 6;
    pub const ROOF: u16 = 7;
    pub const TRUNK: u16 = 8;
    pub const REAR_BUMPER: u16 = 9;
    pub const ROCKER: u16 = 10;
    pub const UNDER: u16 = 11;
    pub const LINER: u16 = 12;
    pub const TRIM: u16 = 13;
    pub const GLASS_FRONT: u16 = 14;
    pub const GLASS_REAR: u16 = 15;
    pub const GLASS_SIDE_FRONT: u16 = 16;
    pub const GLASS_SIDE_REAR: u16 = 17;
    pub const HEADLAMP: u16 = 18;
    pub const TAIL_LAMP: u16 = 19;
    pub const GRILLE: u16 = 20;
    pub const INTAKE: u16 = 21;
    pub const PLATE: u16 = 22;
    pub const DIFFUSER: u16 = 23;
    pub const GLASS_QUARTER: u16 = 24;
    pub const WINDOW_CHROME: u16 = 25;
}

/// The beltline (where the side glass starts; over the front wheels, the
/// fender's top edge) along the car.
fn belt(z: f64) -> f64 {
    curve(
        &[
            (-1.84, 0.75),
            (-1.60, 0.79),
            (-1.41, 0.828),
            (-0.84, 0.892),
            (0.0, 0.912),
            (1.0, 0.938),
            (1.6, 0.958),
            (2.01, 0.965),
        ],
        z,
    )
}

/// The height of the middle of the top (hood, windshield, roof, rear
/// glass, trunk lid) along the car.
fn top(z: f64) -> f64 {
    curve(
        &[
            (-1.84, 0.755),
            (-1.60, 0.80),
            (-1.40, 0.845),
            (-1.05, 0.914),
            (COWL, 0.93),
            (-0.75, 1.095),
            (-0.50, 1.25),
            (-0.36, 1.33),
            (ROOF_FRONT, 1.385),
            (-0.05, 1.425),
            (0.20, 1.445),
            (0.55, 1.442),
            (ROOF_BACK, 1.415),
            (1.15, 1.345),
            (1.40, 1.235),
            (1.60, 1.135),
            (DECK, 1.035),
            (1.95, 1.04),
            (2.01, 1.04),
        ],
        z,
    )
}

/// The top of the side glass at the side (the A-pillar, the roof rail,
/// the C-pillar), never below the beltline.
fn glass_top(z: f64) -> f64 {
    if !(-0.86..=1.68).contains(&z) {
        return belt(z);
    }
    let y = curve(
        &[
            (-0.86, 0.92),
            (-0.60, 1.075),
            (-0.40, 1.205),
            (-0.22, 1.31),
            (-0.05, 1.362),
            (0.20, 1.385),
            (0.60, 1.382),
            (0.95, 1.35),
            (1.15, 1.28),
            (1.35, 1.18),
            (1.50, 1.095),
            (1.62, 1.02),
            (1.68, 0.99),
        ],
        z,
    );
    y.max(belt(z))
}

/// How far out the greenhouse's foot is.
fn glass_foot(z: f64) -> f64 {
    curve(
        &[
            (-0.98, 0.73),
            (-0.80, 0.79),
            (-0.30, 0.802),
            (0.60, 0.80),
            (1.30, 0.785),
            (1.68, 0.74),
        ],
        z,
    )
}

/// The wheel arch's height at `z`: its curve over a wheel, else the floor.
fn arch(z: f64) -> f64 {
    for axle in [FRONT_AXLE, REAR_AXLE] {
        let dz = z - axle;
        if dz.abs() < ARCH {
            return ARCH_MIDDLE + (ARCH * ARCH - dz * dz).sqrt();
        }
    }
    FLOOR
}

/// Which part of the plan a station is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Zone {
    /// Round the nose: 0 in the middle, 1 at the side.
    Front(f64),
    /// Along the side, at this Z.
    Side(f64),
    /// Round the tail: 0 in the middle, 1 at the side.
    Rear(f64),
}

/// A station: its point on the plan (at the ground), the way out from
/// it, and where it is.
#[derive(Clone, Copy, Debug)]
struct Station {
    at: DVec3,
    out: DVec3,
    zone: Zone,
}

fn side_half_width(z: f64) -> f64 {
    // Narrowing a little more toward the tail, so the rear tapers in plan.
    let tail = ((z - 1.6) / 0.8).max(0.0);
    HALF_WIDTH - 0.012 * ((z - 0.05) / 2.0).powi(2) - 0.035 * tail * tail
}

/// A rounded corner of the plan (a superellipse quadrant) at angle
/// fraction `a` (0 the middle, 1 the side), from `end` (where the side
/// starts) out to `tip`.
fn corner(a: f64, end: f64, tip: f64, squareness: f64) -> DVec3 {
    let theta = a * std::f64::consts::FRAC_PI_2;
    let e = 2.0 / squareness;
    let w = side_half_width(end);
    let (s, c) = (theta.sin().max(0.0), theta.cos().max(0.0));
    DVec3::new(w * s.powf(e), 0.0, end + (tip - end) * c.powf(e))
}

/// The station at `zone`: its point on the plan and the way out.
fn station(zone: Zone) -> Station {
    let front_end = NOSE + FRONT_CORNER;
    let rear_end = TAIL - REAR_CORNER;
    let round = |a: f64, front: bool| {
        if front {
            corner(a, front_end, NOSE, FRONT_SQUARENESS)
        } else {
            corner(a, rear_end, TAIL, REAR_SQUARENESS)
        }
    };
    let normal = |a: f64, front: bool| {
        if a <= 0.0 {
            return if front { -DVec3::Z } else { DVec3::Z };
        }
        let (p, q) = (
            round((a - 1e-4).max(0.0), front),
            round((a + 1e-4).min(1.0), front),
        );
        let t = q - p;
        let n = DVec3::new(t.z, 0.0, -t.x).normalize_or_zero();
        if front { n } else { -n }
    };
    match zone {
        Zone::Front(a) => Station {
            at: round(a, true),
            out: normal(a, true),
            zone,
        },
        Zone::Rear(a) => Station {
            at: round(a, false),
            out: normal(a, false),
            zone,
        },
        Zone::Side(z) => {
            let w = side_half_width(z);
            let dw = (side_half_width(z + 1e-4) - side_half_width(z - 1e-4)) / 2e-4;
            Station {
                at: DVec3::new(w, 0.0, z),
                out: DVec3::new(1.0, 0.0, -dw).normalize(),
                zone,
            }
        }
    }
}

/// Every station, nose to tail.
fn stations() -> Vec<Station> {
    let front_end = NOSE + FRONT_CORNER;
    let rear_end = TAIL - REAR_CORNER;
    let mut out = Vec::new();
    const CAP: usize = 18;
    for k in 0..CAP {
        // Closer together near the middle, where the face is broad.
        let a = (k as f64 / CAP as f64).powf(0.9);
        out.push(station(Zone::Front(a)));
    }
    // The side, with every station line a panel or window starts at.
    let mut keys = vec![
        front_end,
        FRONT_BUMPER_END,
        COWL,
        DOOR_FRONT,
        MIRROR_SAIL,
        B_PILLAR.0,
        B_PILLAR.1,
        ROOF_FRONT,
        ROOF_BACK,
        GLASS_BACK,
        DOOR_BACK,
        DOOR_FRAME.0,
        DOOR_FRAME.1,
        DECK,
        REAR_BUMPER_END,
        rear_end,
        COWL + 0.035,
        DECK - 0.04,
        TAIL_LAMP_SIDE,
    ];
    for axle in [FRONT_AXLE, REAR_AXLE] {
        for edge in [-ARCH - 0.004, -ARCH + 0.004, ARCH - 0.004, ARCH + 0.004] {
            keys.push(axle + edge);
        }
    }
    keys.sort_by(f64::total_cmp);
    keys.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let mut zs = Vec::new();
    for w in keys.windows(2) {
        let (a, b) = (w[0], w[1]);
        let mid = (a + b) / 2.0;
        let fine = [FRONT_AXLE, REAR_AXLE]
            .iter()
            .any(|axle| (mid - axle).abs() < ARCH + 0.01);
        let step = if fine { 0.022 } else { 0.05 };
        let count = ((b - a) / step).ceil().max(1.0) as usize;
        for k in 0..count {
            zs.push(a + (b - a) * k as f64 / count as f64);
        }
    }
    zs.push(rear_end);
    for z in zs {
        out.push(station(Zone::Side(z)));
    }
    for k in (0..CAP).rev() {
        let a = (k as f64 / CAP as f64).powf(0.9);
        out.push(station(Zone::Rear(a)));
    }
    out
}

/// A point on the body's outside at `zone`, `k` rows up its ring (a
/// fraction between rows), with the way out there: where the outside
/// fittings sit.
pub(super) fn surface(zone: Zone, k: f64) -> (DVec3, DVec3) {
    let at = |zone: Zone, k: f64| {
        let st = station(zone);
        let ring = ring(zone);
        let k = k.clamp(0.0, (RING - 1) as f64);
        let (lo, t) = (
            (k.floor() as usize).min(RING - 2),
            k - k.floor().min((RING - 2) as f64),
        );
        let p = ring[lo] + (ring[lo + 1] - ring[lo]) * t;
        st.at + st.out * p.x + DVec3::Y * p.y
    };
    let p = at(zone, k);
    let up = at(zone, k + 0.05) - at(zone, k - 0.05);
    let along = match zone {
        Zone::Side(z) => at(Zone::Side(z + 0.01), k) - at(Zone::Side(z - 0.01), k),
        Zone::Front(a) => {
            at(Zone::Front((a + 0.01).min(1.0)), k) - at(Zone::Front((a - 0.01).max(0.0)), k)
        }
        Zone::Rear(a) => {
            at(Zone::Rear((a - 0.01).max(0.0)), k) - at(Zone::Rear((a + 0.01).min(1.0)), k)
        }
    };
    (p, up.cross(along).normalize_or_zero())
}

/// The number of rows round a station's section.
const UNDER_ROWS: usize = 4;
const RING: usize = 31;
const TOP_ROWS: usize = 8;
pub const ROWS: usize = UNDER_ROWS + RING + TOP_ROWS;

/// The side's section at `z`: each ring row's offset out from the plan
/// (negative is in) and height.
fn side_ring(z: f64) -> [DVec2; RING] {
    let belt = belt(z);
    let crease = belt - 0.118;
    let arch = arch(z);
    let raised = arch > FLOOR + 1e-6;
    let fa = if raised { 1.0 } else { 0.0 };
    let foot = glass_foot(z);
    let w = side_half_width(z);
    let gtop = glass_top(z);
    let rise = gtop - belt;
    let open = (rise / 0.06).clamp(0.0, 1.0);
    let corner_x = foot - 0.16 * (rise / 0.42).clamp(0.0, 1.2);
    let v = DVec2::new;
    let mut ring = [DVec2::ZERO; RING];
    ring[0] = v(-WELL, FLOOR);
    ring[1] = v(-WELL, FLOOR + (arch - FLOOR) / 3.0);
    ring[2] = v(-WELL, FLOOR + (arch - FLOOR) * 2.0 / 3.0);
    ring[3] = v(-WELL, arch);
    ring[4] = v(-0.17, arch);
    ring[5] = v(-0.075, arch);
    let lerp = |a: DVec2, b: DVec2| a + (b - a) * fa;
    ring[6] = lerp(v(-0.052, FLOOR + 0.022), v(-0.024, arch + 0.002));
    ring[7] = lerp(v(-0.04, SILL), v(-0.009, arch + 0.011));
    // The side from the sill up: pressed up over an arch.
    // A lower character line, the hollow above it that catches the light,
    // and the shoulder crease.
    let nominal = [
        v(-0.05, SILL + 0.03),
        v(-0.036, 0.30),
        v(-0.012, 0.38),
        v(0.004, 0.44),
        v(-0.013, 0.56),
        v(-0.003, crease - 0.06),
        v(0.009, crease),
        v(-0.004, crease + 0.01),
        v(-0.013, belt - 0.055),
    ];
    let lifted_to = (crease - 0.01).max(arch + 0.09);
    for (k, p) in nominal.iter().enumerate() {
        let mut p = *p;
        if raised && p.y < lifted_to {
            let from = arch + 0.026;
            let t = (p.y - SILL) / (lifted_to - SILL);
            p.y = from + t.clamp(0.0, 1.0) * (lifted_to - from);
            // The arch's lip stands flush with the side.
            if k < 3 {
                p.x *= 0.15;
            }
        }
        ring[8 + k] = p;
    }
    ring[17] = v(-0.026, belt - 0.026);
    ring[18] = v(-0.046, belt - 0.007);
    ring[19] = v(-0.07, belt);
    ring[20] = v(-0.07 + (foot - w + 0.07) * 0.45, belt + 0.008);
    ring[21] = v(foot - w, belt + 0.013);
    // The greenhouse: leaning in as it rises (tumblehome), then round
    // over the roof rail.
    let base = ring[21];
    for k in 0..6 {
        let t = k as f64 / 5.0;
        let x = foot - (foot - corner_x) * t.powf(1.15);
        let y = belt + 0.02 + (gtop - 0.045 - belt - 0.02) * t;
        ring[22 + k] = base + (v(x - w, y) - base) * open;
    }
    for (k, (dx, dy)) in [(-0.008, -0.018), (-0.024, -0.004), (-0.045, 0.002)]
        .into_iter()
        .enumerate()
    {
        ring[28 + k] = base + (v(corner_x - w + dx, gtop + dy) - base) * open;
    }
    ring
}

/// The nose's section (round the front of its plan).
fn front_ring() -> [DVec2; RING] {
    let v = DVec2::new;
    let mut ring = side_ring(NOSE + FRONT_CORNER);
    // Its face: the bumper standing furthest out at the plate, then the
    // bonnet sloping down to meet it over a long curve.
    let face = [
        v(-0.20, 0.17),
        v(-0.15, 0.20),
        v(-0.09, 0.24),
        v(-0.05, 0.29),
        v(-0.02, 0.35),
        v(0.0, 0.41),
        v(0.0, 0.46),
        v(-0.012, 0.51),
        v(-0.035, 0.555),
        v(-0.07, 0.60),
        v(-0.115, 0.64),
        v(-0.165, 0.675),
        v(-0.22, 0.70),
        v(-0.28, 0.72),
        v(-0.34, 0.735),
        v(-0.40, 0.745),
    ];
    for p in &mut ring[..6] {
        *p = v(p.x, FLOOR);
    }
    ring[3..6].copy_from_slice(&[v(-WELL, FLOOR), v(-0.24, FLOOR), v(-0.19, FLOOR)]);
    ring[6..22].copy_from_slice(&face);
    for k in 22..RING {
        ring[k] = ring[21];
    }
    ring
}

/// The tail's section.
fn rear_ring() -> [DVec2; RING] {
    let v = DVec2::new;
    let mut ring = side_ring(TAIL - REAR_CORNER);
    // Its face: a bumper standing out below, stepping in at its top, the
    // boot lid leaning in above it to a lip along the deck's edge.
    let face = [
        v(-0.20, 0.20),
        v(-0.12, 0.25),
        v(-0.06, 0.30),
        v(-0.02, 0.36),
        v(0.0, 0.43),
        v(0.008, 0.50),
        v(0.004, 0.555),
        v(-0.022, 0.59),
        v(-0.032, 0.66),
        v(-0.042, 0.74),
        v(-0.056, 0.81),
        v(-0.075, 0.87),
        v(-0.098, 0.925),
        v(-0.116, 0.975),
        v(-0.126, 1.022),
        v(-0.17, 1.038),
    ];
    ring[3..6].copy_from_slice(&[v(-WELL, FLOOR), v(-0.20, FLOOR), v(-0.15, FLOOR)]);
    ring[6..22].copy_from_slice(&face);
    for k in 22..RING {
        ring[k] = ring[21];
    }
    ring
}

/// The section at a station, blending from the side's to the nose's or
/// tail's round the plan's corners.
fn ring(zone: Zone) -> [DVec2; RING] {
    match zone {
        Zone::Side(z) => side_ring(z),
        Zone::Front(a) | Zone::Rear(a) => {
            let (end, face) = match zone {
                Zone::Front(_) => (side_ring(NOSE + FRONT_CORNER), front_ring()),
                _ => (side_ring(TAIL - REAR_CORNER), rear_ring()),
            };
            let w = 1.0 - smoothstep(0.45, 1.0, a);
            let mut ring = [DVec2::ZERO; RING];
            for k in 0..RING {
                ring[k] = end[k] + (face[k] - end[k]) * w;
            }
            ring
        }
    }
}

/// The body's grid: every station's section, from the middle underneath
/// round to the middle on top.
fn grid() -> (Grid, Vec<Station>) {
    let stations = stations();
    let mut points = Vec::with_capacity(stations.len() * ROWS);
    for st in &stations {
        let (hub_z, hub_top) = match st.zone {
            Zone::Side(z) => (z, top(z)),
            Zone::Front(_) => (NOSE + FRONT_CORNER, top(NOSE + FRONT_CORNER)),
            Zone::Rear(_) => (TAIL - REAR_CORNER, top(TAIL - REAR_CORNER)),
        };
        let ring = ring(st.zone);
        let at = |p: DVec2| st.at + st.out * p.x + DVec3::Y * p.y;
        let first = at(ring[0]);
        let bottom_hub = DVec3::new(0.0, FLOOR, hub_z);
        for k in 0..UNDER_ROWS {
            let t = k as f64 / UNDER_ROWS as f64;
            points.push(bottom_hub + (first - bottom_hub) * t);
        }
        for p in ring {
            points.push(at(p));
        }
        let rim = at(ring[RING - 1]);
        let hub = DVec3::new(0.0, hub_top, hub_z);
        for k in 1..=TOP_ROWS {
            let t = k as f64 / TOP_ROWS as f64;
            let flat = rim + (hub - rim) * t;
            let y = rim.y + (hub.y - rim.y) * (1.0 - (1.0 - t).powi(2));
            points.push(DVec3::new(flat.x, y, flat.z));
        }
    }
    (
        Grid {
            stations: stations.len(),
            rows: ROWS,
            points,
        },
        stations,
    )
}

/// Where a cell is along the car: the Z of its middle for the side, or
/// its zone's angle round the nose or tail.
fn cell_zone(stations: &[Station], i: usize) -> Zone {
    match (stations[i].zone, stations[i + 1].zone) {
        (Zone::Side(a), Zone::Side(b)) => Zone::Side((a + b) / 2.0),
        (Zone::Front(a), Zone::Front(b)) => Zone::Front((a + b) / 2.0),
        (Zone::Front(_), Zone::Side(_)) => Zone::Front(1.0),
        (Zone::Rear(a), Zone::Rear(b)) => Zone::Rear((a + b) / 2.0),
        (Zone::Side(_), Zone::Rear(_)) => Zone::Rear(1.0),
        (a, _) => a,
    }
}

/// What the cell at station `i`, row `j` is.
fn region(stations: &[Station], i: usize, j: usize) -> Option<Region> {
    use panel::*;
    let paint = Region::panel;
    let black = |p| Region {
        gap: 0.002,
        flange: 0.01,
        ..Region::plain(Look::GlossBlack, p)
    };
    let under = Region::plain(Look::Underbody, UNDER);
    if j < UNDER_ROWS {
        return Some(under);
    }
    let zone = cell_zone(stations, i);
    if j >= UNDER_ROWS + RING - 1 {
        // The top, across to the middle.
        let first = j == UNDER_ROWS + RING - 1;
        return Some(match zone {
            Zone::Front(_) => paint(HOOD),
            Zone::Rear(_) => paint(TRUNK),
            Zone::Side(z) => match z {
                z if z < COWL => paint(HOOD),
                z if z < COWL + 0.035 => black(TRIM),
                z if z < ROOF_FRONT => {
                    if first {
                        black(TRIM)
                    } else {
                        Region::glass(Look::Glass, GLASS_FRONT, 0.004)
                    }
                }
                z if z < ROOF_BACK => paint(ROOF),
                z if z < DECK - 0.04 => {
                    if first {
                        black(TRIM)
                    } else {
                        Region::glass(Look::TintedGlass, GLASS_REAR, 0.004)
                    }
                }
                z if z < DECK => black(TRIM),
                _ => paint(TRUNK),
            },
        });
    }
    let k = j - UNDER_ROWS;
    let headlamp = Region {
        cavity: 0.065,
        flange_look: Look::LampHousing,
        ..Region::glass(Look::HeadLens, HEADLAMP, 0.002)
    };
    let tail_lamp = Region {
        cavity: 0.05,
        flange_look: Look::TailHousing,
        gap: 0.002,
        ..Region::glass(Look::TailLens, TAIL_LAMP, 0.001)
    };
    let grille = Region::recessed(Look::GlossBlack, GRILLE, 0.055, Look::BlackPlastic);
    let intake = Region::recessed(Look::BlackPlastic, INTAKE, 0.05, Look::BlackPlastic);
    Some(match zone {
        // The face: a black lip, a wide lower intake with a pocket at
        // each corner, a body-coloured bumper bar, then the grille opening
        // between the headlamps, narrowing a little toward its foot.
        Zone::Front(a) => match k {
            0..=5 => under,
            6 => Region::plain(Look::BlackPlastic, DIFFUSER),
            7..=8 if a < 0.56 => intake,
            k if (8..=10).contains(&k) && (0.64..0.86).contains(&a) => intake,
            k if (11..=16).contains(&k) && a < GRILLE_HALF => grille,
            k if (15..=17).contains(&k) && a >= GRILLE_HALF => headlamp,
            19.. => paint(HOOD),
            _ => paint(FRONT_BUMPER),
        },
        Zone::Rear(a) => match k {
            0..=5 => under,
            6..=7 => Region::plain(Look::BlackPlastic, DIFFUSER),
            // The boot lid: between the lamps down to under the plate,
            // above them out to the corners, as one shape.
            k if (14..=15).contains(&k) && a < 0.19 => Region {
                flange_look: Look::Paint,
                ..Region::recessed(Look::Paint, PLATE, 0.012, Look::Paint)
            },
            k if (15..=17).contains(&k) && a >= 0.22 => tail_lamp,
            k if k >= 13 && a < 0.22 => paint(TRUNK),
            18.. => paint(TRUNK),
            _ => paint(REAR_BUMPER),
        },
        Zone::Side(z) => {
            let arched = arch(z) > FLOOR + 1e-6;
            let body = if z < DOOR_FRONT {
                FENDER
            } else if z < (B_PILLAR.0 + B_PILLAR.1) / 2.0 {
                FRONT_DOOR
            } else if z < DOOR_BACK {
                REAR_DOOR
            } else {
                QUARTER
            };
            let glass = z > MIRROR_SAIL
                && z < GLASS_BACK
                && !(z > B_PILLAR.0 && z < B_PILLAR.1)
                && !(z > DOOR_FRAME.0 && z < DOOR_FRAME.1);
            match k {
                0..=4 if arched => Region::plain(Look::Underbody, LINER),
                0..=5 if !arched => under,
                _ if z < FRONT_BUMPER_END && (15..=17).contains(&k) => headlamp,
                _ if z > TAIL_LAMP_SIDE && (16..=17).contains(&k) => tail_lamp,
                _ if z < FRONT_BUMPER_END && k < 19 => paint(FRONT_BUMPER),
                _ if z > REAR_BUMPER_END && k < 16 => paint(REAR_BUMPER),
                k if (5..=8).contains(&k) && !arched => paint(ROCKER),
                k if (5..=18).contains(&k) => paint(if arched && (5..=8).contains(&k) {
                    if z < 0.0 { FENDER } else { QUARTER }
                } else {
                    body
                }),
                19..=20 if z < COWL + 0.1 => paint(HOOD),
                19..=20 if z > DECK => paint(TRUNK),
                19 => paint(body),
                20 if glass => black(TRIM),
                20 => paint(if z < DOOR_FRONT { FENDER } else { QUARTER }),
                21 if z > MIRROR_SAIL && z < GLASS_BACK => Region {
                    gap: 0.002,
                    flange: 0.008,
                    ..Region::plain(Look::Chrome, WINDOW_CHROME)
                },
                26 if glass => black(TRIM),
                21..=26 if glass => Region::glass(
                    Look::Glass,
                    if z < B_PILLAR.0 {
                        GLASS_SIDE_FRONT
                    } else if z < DOOR_FRAME.0 {
                        GLASS_SIDE_REAR
                    } else {
                        GLASS_QUARTER
                    },
                    0.006,
                ),
                21..=26 if z > B_PILLAR.0 && z < B_PILLAR.1 => black(TRIM),
                21..=26 if z > DOOR_FRAME.0 && z < DOOR_FRAME.1 => black(TRIM),
                21..=26 if z <= MIRROR_SAIL => black(TRIM),
                _ => paint(ROOF),
            }
        }
    })
}

/// The lamps' insides: each lamp's cells again, sunk to the back of its
/// housing (a reflector in a headlamp with its running-lamp strip in
/// front, a red glow in a tail lamp).
fn lamp_back(stations: &[Station], i: usize, j: usize) -> Option<Region> {
    let r = region(stations, i, j)?;
    let k = j.checked_sub(UNDER_ROWS)?;
    match r.look {
        Look::HeadLens => Some(Region::sunk(Look::LampHousing, 30, 0.065)),
        Look::TailLens if k == 16 => Some(Region::sunk(Look::TailHousing, 32, 0.05)),
        Look::TailLens => Some(Region::sunk(Look::TailGlow, 33, 0.03)),
        _ => None,
    }
}

/// The sedan's body shell (both halves), its lamps' insides and the
/// pieces it collides as.
pub fn body() -> Mesh {
    let (grid, stations) = grid();
    let mut mesh = skin(&grid, |i, j| region(&stations, i, j));
    mesh.extend(skin(&grid, |i, j| lamp_back(&stations, i, j)));
    mesh = mesh.mirrored_too();
    // What it collides as: the lower body and the greenhouse.
    let lower: Vec<[f32; 3]> = [-HALF_WIDTH, HALF_WIDTH]
        .iter()
        .flat_map(|&x| {
            [
                (0.20, NOSE + 0.08),
                (0.20, TAIL - 0.08),
                (0.92, NOSE + 0.25),
                (0.98, TAIL - 0.15),
            ]
            .map(move |(y, z)| [x as f32, y as f32, z as f32])
        })
        .collect();
    let upper: Vec<[f32; 3]> = [-1.0f64, 1.0]
        .iter()
        .flat_map(|&s| {
            [
                (0.79, 0.95, COWL),
                (0.78, 0.99, DECK),
                (0.62, 1.40, ROOF_FRONT),
                (0.62, 1.40, ROOF_BACK),
            ]
            .map(move |(x, y, z)| [(s * x) as f32, y as f32, z as f32])
        })
        .collect();
    if let Some((_, paint)) = mesh.bodies.iter_mut().find(|(l, _)| *l == Look::Paint) {
        paint.pieces = vec![lower, upper];
    }
    mesh
}

/// The cabin's lining, both sides: carpet over the floor and up to the
/// sills, door cards and pillar trims below the glass, the headliner
/// over the roof, all a little inside the shell so every panel is
/// trimmed from inside. The windows are left open.
pub fn lining() -> Mesh {
    let (grid, stations) = grid();
    let inside = |i: usize| match (stations[i].zone, stations[i + 1].zone) {
        (Zone::Side(a), Zone::Side(b)) => a >= COWL + 0.035 && b <= DECK - 0.04,
        _ => false,
    };
    shell::lining(&grid, 0.035, |i, j| {
        if !inside(i) {
            return None;
        }
        let r = region(&stations, i, j)?;
        if matches!(r.look, Look::Glass | Look::TintedGlass) {
            return None;
        }
        // Over a wheel the tub is lined, but not the arch's lip round it,
        // which would stand out into the arch.
        let arched = |i: usize| match stations[i].zone {
            Zone::Side(z) => arch(z) > FLOOR + 1e-6,
            _ => false,
        };
        if (arched(i) || arched(i + 1)) && (UNDER_ROWS + 5..UNDER_ROWS + 12).contains(&j) {
            return None;
        }
        // Nor the twisted cells where an arch starts, low down.
        let arch_starts = |i: usize| match stations[i].zone {
            Zone::Side(z) => [FRONT_AXLE, REAR_AXLE]
                .iter()
                .any(|axle| ((z - axle).abs() - ARCH).abs() < 0.04),
            _ => false,
        };
        if (arch_starts(i) || arch_starts(i + 1)) && j < UNDER_ROWS + 12 {
            return None;
        }
        Some(match j {
            j if j < UNDER_ROWS + 8 => Look::Carpet,
            j if j < UNDER_ROWS + 12 => Look::InteriorPlastic,
            // A cloth insert along the doors.
            j if j < UNDER_ROWS + 16 => Look::Upholstery,
            j if j < UNDER_ROWS + 22 => Look::DashSoft,
            _ => Look::Headliner,
        })
    })
    .mirrored_too()
}

/// The sedan, made.
pub fn sedan() -> Vehicle {
    let mut body = body();
    body.extend(trim::sedan_trim());
    body.extend(lining());
    body.extend(cabin::sedan_cabin());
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
        driven: front,
        left: x < 0.0,
    })
    .to_vec();
    let seats = vec![
        SeatSpot {
            name: "DriverSeat",
            at: cabin::DRIVER_HIP,
            driver: true,
        },
        SeatSpot {
            name: "PassengerSeat",
            at: DVec3::new(
                -cabin::DRIVER_HIP.x,
                cabin::DRIVER_HIP.y,
                cabin::DRIVER_HIP.z,
            ),
            driver: false,
        },
        SeatSpot {
            name: "RearLeftSeat",
            at: cabin::REAR_HIP,
            driver: false,
        },
        SeatSpot {
            name: "RearMiddleSeat",
            at: DVec3::new(0.0, cabin::REAR_HIP.y + 0.02, cabin::REAR_HIP.z),
            driver: false,
        },
        SeatSpot {
            name: "RearRightSeat",
            at: DVec3::new(-cabin::REAR_HIP.x, cabin::REAR_HIP.y, cabin::REAR_HIP.z),
            driver: false,
        },
    ];
    let (steering_wheel, steering_at, steering_axis) = cabin::steering_wheel();
    Vehicle {
        name: "Sedan",
        preset: "Car",
        body,
        wheel: wheel::wheel(TYRE_RADIUS, TYRE_WIDTH, 0.2413),
        wheel_radius: TYRE_RADIUS,
        wheel_width: TYRE_WIDTH,
        wheels,
        seats,
        steering_wheel,
        steering_at,
        steering_axis,
        lights: trim::sedan_headlights(),
        exit: DVec3::new(-1.6, 0.0, -0.35),
        mass: 1550.0,
    }
}
