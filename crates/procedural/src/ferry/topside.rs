//! What stands on the car ferry's passenger deck besides the lounge and
//! the wheelhouse, as on the ferries in the photos: a tall mast at each
//! end of the bridge deck on two raked legs, stayed down to the casings;
//! radar scanners and a dome on the wheelhouse roof, whip antennas at
//! its corners; railings round the lounge and wheelhouse roofs; life
//! raft canisters in cradles along the lounge roof; ring buoys on the
//! railings; and the navigation lights, red to one side, green to the
//! other, white on the masts.

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::casings::{CASING_LEVEL, inner, outer};
use super::upper::{BRIDGE, CAB, CAB_WALL, LEAN, LOUNGE, LOUNGE_IN, MAST_TALL, levels, railing};
use crate::street_kit::{KitLight, m, shapes};

/// The end masts: how far along from the middle, how tall over the
/// bridge deck, where their legs meet them and how far apart their feet
/// are across, and how high their yards are.
const END_MAST_AT: f64 = 8.0;
const END_MAST_TALL: f64 = 12.0;
const LEGS_MEET: f64 = 7.0;
const LEGS_APART: f64 = 3.2;
const YARD_AT: f64 = 9.5;
/// A stay's radius (a steel wire rope), and a whip antenna's.
pub const STAY: f64 = 0.012;
pub const WHIP: f64 = 0.025;
/// The life rafts: where along the lounge roof (either side of the
/// middle), how long a canister is and its radius.
const RAFTS: [f64; 4] = [-4.6, -2.9, 2.9, 4.6];
const RAFT_LONG: f64 = 1.4;
const RAFT_ROUND: f64 = 0.3;
/// A ring buoy's size and its tube's.
const BUOY: f64 = 0.32;
const BUOY_TUBE: f64 = 0.055;

/// What stands on the passenger deck.
#[derive(Default)]
pub(super) struct Topside {
    /// The end masts and their yards (white, as the wheelhouse's mast).
    pub masts: Body,
    /// Radar pedestals and scanners, raft cradles, lamp housings (dark).
    pub dark: Body,
    /// The life raft canisters and the dome (white).
    pub white: Body,
    /// Railings round the roofs.
    pub railings: Body,
    /// The navigation lights: red, green and white.
    pub red: Body,
    pub green: Body,
    pub lamps: Body,
    /// Drawn only near: the masts' stays, the whip antennas and the ring
    /// buoys.
    pub stays: Body,
    pub whips: Body,
    pub buoys: Body,
}

fn tube(body: &mut Body, points: &[DVec3], radius: f64, sides: usize) {
    let units: Vec<DVec3> = points.iter().map(|p| *p / 0.35).collect();
    shapes::add(body, shapes::tube(&units, m(radius), sides));
}

fn block(body: &mut Body, a: [f64; 3], b: [f64; 3]) {
    shapes::add(body, shapes::mbox(a, b, 0.0, false));
}

/// A box `size` across (metres) round `at`.
fn around(body: &mut Body, at: DVec3, size: DVec3) {
    let (a, b) = (at - size / 2.0, at + size / 2.0);
    block(body, a.to_array(), b.to_array());
}

/// What stands on the passenger deck of a ferry whose car deck is `deck`
/// over the keel.
pub(super) fn topside(deck: f64) -> Topside {
    let mut made = Topside::default();
    let at = levels(deck);
    let (zi, zo) = (inner(0.0), outer(0.0));
    let (lx, lz) = (LOUNGE, zo - LOUNGE_IN);
    let main_head = DVec3::new(0.0, at.roof_top + MAST_TALL, 0.0);
    for out in [-1.0, 1.0] {
        let x = out * END_MAST_AT;
        let foot = DVec3::new(x, at.floor, 0.0);
        let head = foot + DVec3::Y * END_MAST_TALL;
        let meet = foot + DVec3::Y * LEGS_MEET;
        tube(&mut made.masts, &[foot, head], 0.14, 10);
        for z in [-LEGS_APART, LEGS_APART] {
            tube(&mut made.masts, &[foot + DVec3::Z * z, meet], 0.09, 8);
            // Each leg's foot plate.
            around(
                &mut made.dark,
                foot + DVec3::new(0.0, 0.05, z),
                DVec3::new(0.5, 0.1, 0.5),
            );
        }
        let yard = foot + DVec3::Y * YARD_AT;
        tube(
            &mut made.masts,
            &[yard - DVec3::Z * 1.4, yard + DVec3::Z * 1.4],
            0.06,
            8,
        );
        // Its masthead light under the yard, facing the way it leads,
        // and an all-round light at its head.
        lamp(&mut made, yard + DVec3::new(out * 0.12, -0.35, 0.0), out);
        around(&mut made.lamps, head + DVec3::Y * 0.15, DVec3::splat(0.18));
        // Its stays: out to the casings' level tops, back to the lounge
        // roof's corners, and over to the middle mast.
        for s in [-1.0, 1.0] {
            let casing = DVec3::new(out * (CASING_LEVEL - 0.5), at.floor, s * (zo - 0.35));
            let roof = DVec3::new(out * (lx + 0.2), at.lounge_top, s * (lz + 0.1));
            for to in [casing, roof] {
                tube(&mut made.stays, &[head - DVec3::Y * 0.3, to], STAY, 6);
            }
            tube(
                &mut made.stays,
                &[
                    yard + DVec3::Z * s * 1.4,
                    DVec3::new(x, at.floor, s * (zi + 0.2)),
                ],
                STAY,
                6,
            );
        }
        tube(
            &mut made.stays,
            &[head - DVec3::Y * 0.3, main_head - DVec3::Y * 1.2],
            STAY,
            6,
        );
        // A whip on its yard's end.
        let tip = yard + DVec3::Z * 1.4;
        tube(&mut made.whips, &[tip, tip + DVec3::Y * 1.6], WHIP, 6);
        // Ring buoys on the railings at the bridge deck's end.
        for z in [-3.0, 3.0] {
            buoy(
                &mut made.buoys,
                DVec3::new(out * (BRIDGE - 0.08), at.floor + 0.75, z),
                DVec3::X,
            );
        }
    }
    wheelhouse_roof(&mut made, deck);
    lounge_roof(&mut made, deck);
    made
}

/// A lamp at `at` facing `out` along the ship (white): a dark housing,
/// its lens toward `out`.
fn lamp(made: &mut Topside, at: DVec3, out: f64) {
    around(&mut made.dark, at, DVec3::new(0.2, 0.28, 0.28));
    around(
        &mut made.lamps,
        at + DVec3::X * out * 0.11,
        DVec3::new(0.04, 0.2, 0.2),
    );
}

/// A ring buoy round `axis` at `at`.
fn buoy(body: &mut Body, at: DVec3, axis: DVec3) {
    let (u, v) = (DVec3::Y, axis.cross(DVec3::Y).normalize());
    let points: Vec<DVec3> = (0..=16)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / 16.0;
            at + (u * a.cos() + v * a.sin()) * BUOY
        })
        .collect();
    tube(body, &points, BUOY_TUBE, 6);
}

/// On the wheelhouse roof: two radar scanners, a dome, a whip at each
/// corner and a railing round its edge; and the side lights on the
/// wheelhouse's walls, red on the -Z side and green on +Z, one toward
/// each end.
fn wheelhouse_roof(made: &mut Topside, deck: f64) {
    let at = levels(deck);
    let top = at.roof_top;
    let (rx, rz) = (CAB.0 + LEAN + 0.3, CAB.1 + LEAN + 0.3);
    // A scanner on a pedestal by the mast, and one on a platform part way
    // up it, each a long bar across the ship.
    let scanner = |made: &mut Topside, base: DVec3, rise: f64, long: f64| {
        around(
            &mut made.dark,
            base + DVec3::Y * rise / 2.0,
            DVec3::new(0.35, rise, 0.35),
        );
        let bar = base + DVec3::Y * (rise + 0.2);
        around(&mut made.dark, bar, DVec3::new(0.22, 0.3, long));
    };
    scanner(made, DVec3::new(-1.5, top, 0.0), 0.9, 2.6);
    let deck_up = top + MAST_TALL * 0.45;
    block(
        &mut made.dark,
        [0.2, deck_up - 0.08, -0.6],
        [1.7, deck_up, 0.6],
    );
    scanner(made, DVec3::new(1.05, deck_up, 0.0), 0.4, 2.0);
    // A dome on a short post, and one on the mast's head.
    let dome = |made: &mut Topside, base: DVec3, post: f64, r: f64| {
        tube(&mut made.dark, &[base, base + DVec3::Y * post], 0.06, 8);
        let rings: Vec<(f64, f64)> = (0..=8)
            .map(|k| {
                let a = std::f64::consts::PI * k as f64 / 8.0;
                (m(r * (1.0 - a.cos())), m(r * a.sin()))
            })
            .collect();
        shapes::add(
            &mut made.white,
            shapes::lathe((base + DVec3::Y * post) / 0.35, DVec3::Y, &rings, 12, false),
        );
    };
    dome(made, DVec3::new(1.8, top, -2.8), 0.7, 0.45);
    dome(made, DVec3::new(0.0, top + MAST_TALL, 0.0), 0.05, 0.3);
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let base = DVec3::new(sx * (rx - 0.35), top, sz * (rz - 0.35));
        tube(&mut made.whips, &[base, base + DVec3::Y * 3.0], WHIP, 6);
    }
    let corners = [(-rx, -rz), (rx, -rz), (rx, rz), (-rx, rz)]
        .map(|(x, z)| DVec3::new(x * 0.95, top, z * 0.95));
    for k in 0..4 {
        railing(&mut made.railings, corners[k], corners[(k + 1) % 4]);
    }
    // The side lights, in housings on the wall under the windows.
    let y = at.cab + CAB_WALL * 0.55;
    for (s, body) in [(-1.0, 0), (1.0, 1)] {
        for x in [-(CAB.0 - 0.45), CAB.0 - 0.45] {
            let p = DVec3::new(x, y, s * (CAB.1 + 0.1));
            around(&mut made.dark, p, DVec3::new(0.4, 0.34, 0.2));
            let lens = if body == 0 {
                &mut made.red
            } else {
                &mut made.green
            };
            around(lens, p + DVec3::Z * s * 0.1, DVec3::new(0.3, 0.22, 0.04));
        }
    }
}

/// On the lounge roof: a railing round its edge, the life raft
/// canisters in their cradles along each side, and ring buoys.
fn lounge_roof(made: &mut Topside, deck: f64) {
    let at = levels(deck);
    let top = at.lounge_top;
    let (lx, lz) = (LOUNGE + 0.15, outer(0.0) - LOUNGE_IN + 0.15);
    let corners = [(-lx, -lz), (lx, -lz), (lx, lz), (-lx, lz)].map(|(x, z)| DVec3::new(x, top, z));
    for k in 0..4 {
        railing(&mut made.railings, corners[k], corners[(k + 1) % 4]);
    }
    for s in [-1.0, 1.0] {
        let z = s * (lz - 0.55);
        for &x in &RAFTS {
            let middle = DVec3::new(x, top + 0.12 + RAFT_ROUND, z);
            let start = middle - DVec3::X * RAFT_LONG / 2.0;
            let r = RAFT_ROUND;
            let rings = [
                (0.0, 0.0),
                (0.04, r * 0.7),
                (0.12, r),
                (RAFT_LONG - 0.12, r),
                (RAFT_LONG - 0.04, r * 0.7),
                (RAFT_LONG, 0.0),
            ]
            .map(|(a, b)| (m(a), m(b)));
            shapes::add(
                &mut made.white,
                shapes::lathe(start / 0.35, DVec3::X, &rings, 12, false),
            );
            // Its cradle: a saddle under each end, and a band round it.
            for t in [0.25, 0.75] {
                let p = start + DVec3::X * RAFT_LONG * t;
                around(
                    &mut made.dark,
                    DVec3::new(p.x, top + 0.12, z),
                    DVec3::new(0.12, 0.24, 2.0 * r * 0.9),
                );
            }
        }
        buoy(
            &mut made.buoys,
            DVec3::new(0.0, top + 0.7, s * (lz + 0.06)),
            DVec3::Z,
        );
    }
}

/// The lamps' warm white.
const LAMPLIGHT: axcenity_core::Color3 = axcenity_core::Color3::new(1.0, 0.93, 0.8);

/// The lights a ferry whose car deck is `deck` over the keel shines
/// (units, in its own space): floodlights down onto the car deck under
/// the bridge and along it, one from each end mast onto the bridge
/// deck's end, and lamps in the lounge, all shining down. None casts a
/// shadow.
pub(super) fn lights(deck: f64) -> Vec<KitLight> {
    let at = levels(deck);
    // How bright each is (the renderer's light falls off as one over the
    // square of the distance in units, plus one): a pool of light on the
    // deck under it, not a glare.
    let spot = |p: DVec3, angle: f64, range: f64, brightness: f64| KitLight {
        at: p / 0.35,
        toward: -DVec3::Y,
        angle,
        range: range / 0.35,
        lumens: brightness * 100.0,
        brightness,
        color: LAMPLIGHT,
        point: false,
    };
    let mut made: Vec<KitLight> = [-18.0, -6.0, 6.0, 18.0]
        .into_iter()
        .map(|x| spot(DVec3::new(x, deck + 4.6, 0.0), 120.0, 14.0, 110.0))
        .collect();
    // Each end mast's, clear of its pole and leaning out over the deck's
    // end, so it lights the deck and not the mast.
    for out in [-1.0, 1.0] {
        made.push(KitLight {
            toward: DVec3::new(out * 0.6, -1.0, 0.0).normalize(),
            ..spot(
                DVec3::new(out * (END_MAST_AT + 0.6), at.floor + LEGS_MEET - 0.5, 0.0),
                100.0,
                16.0,
                90.0,
            )
        });
    }
    for x in [-3.5, 0.0, 3.5] {
        // Down only: with no shadows a lamp shining all round would light
        // the wheelhouse over the lounge's roof.
        made.push(spot(DVec3::new(x, at.floor + 2.3, 0.0), 150.0, 9.0, 25.0));
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_masts_stand_on_the_bridge_deck_clear_of_the_lounge() {
        const { assert!(END_MAST_AT > LOUNGE + 0.5 && END_MAST_AT < BRIDGE - 0.5) };
        assert!(LEGS_APART < inner(0.0), "their feet on the bridge deck");
        const { assert!(LEGS_MEET < YARD_AT && YARD_AT < END_MAST_TALL) };
    }

    #[test]
    fn the_floodlights_shine_down_from_inside_the_ship() {
        let deck = super::super::FERRY_DEPTH;
        let lights = lights(deck);
        assert_eq!(lights.len(), 9);
        for light in &lights {
            let at = light.at * 0.35;
            assert!(at.x.abs() < super::super::FERRY_LENGTH / 2.0, "{at}");
            assert!(at.z.abs() < outer(0.0) && at.y > deck, "{at}");
            assert!(!light.point && light.toward.y < -0.5, "{at} shines down");
        }
    }

    #[test]
    fn there_are_red_and_green_side_lights_and_white_ones_on_the_masts() {
        let made = topside(super::super::FERRY_DEPTH);
        for (name, body) in [
            ("red", &made.red),
            ("green", &made.green),
            ("white", &made.lamps),
        ] {
            assert!(!body.indices.is_empty(), "{name}");
        }
        // Red to -Z, green to +Z.
        assert!(made.red.positions.iter().all(|p| p[2] < 0.0));
        assert!(made.green.positions.iter().all(|p| p[2] > 0.0));
    }
}
