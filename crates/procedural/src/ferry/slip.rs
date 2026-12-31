//! A ferry slip (stage F1), as real car ferry terminals have one: a
//! steel ramp (a transfer span) hinged at the quay, its water end hung
//! from a lifting frame between two towers so it meets a ferry's car deck
//! at whatever level the water is, with a hinged apron at its tip that
//! lies on the deck; a walkway for people along one side; wingwalls of
//! timber piles with a rubber-faced fender either side of the berth,
//! flaring out so a ferry is guided in; dolphins (clusters of piles with a
//! cap) further out that it lies against; and bollards on the quay.
//!
//! Sizes from terminal photos and design guides: two 3.6 m lanes, a ramp
//! 22 m long that's never steeper than 1 in 8, towers 10 m over the quay.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::{FERRY_BEAM, deck_over_water, prism};
use crate::street_kit::{Fixture, Part, m, put, shapes};

/// The ramp's length along the water, its deck's width between its
/// curbs, and its deck's thickness, metres.
pub const RAMP_LENGTH: f64 = 22.0;
pub const RAMP_WIDTH: f64 = 8.4;
const DECK: f64 = 0.3;
/// How deep its side girders are under the deck at the hinge and at the
/// tip.
const GIRDER: f64 = 1.1;
const TIP_GIRDER: f64 = 0.45;
/// The apron at its tip, the steepest the ramp may lie and the walkway's
/// width.
pub const APRON: f64 = 2.2;
const STEEPEST: f64 = 1.0 / 8.0;
const WALKWAY: f64 = 1.8;
/// How high the lifting frame's towers stand over the quay.
const TOWER_TOP: f64 = 10.0;
/// Half the spread of each tower's legs, and how deep the plate girder
/// across their tops is.
const TOWER_LEG: f64 = 0.9;
const GIRDER_DEEP: f64 = 2.0;
/// How far the paved approach runs back from the hinge, and its lanes'
/// width.
const APPROACH: f64 = 40.0;
const LANE: f64 = 3.6;
/// How far the paving reaches past the towers either side.
const APRON_WIDE: f64 = 6.0;
/// How deep the water is at the berth, so piles reach the bed.
pub const BERTH_DEPTH: f64 = 5.0;
/// Where along it the railings run across (metres, +Z the walkway's
/// side): either side of the deck and along the walkway's outside, and
/// how high they stand.
const RAILINGS: [f64; 3] = [
    -RAMP_WIDTH / 2.0 - 0.2,
    RAMP_WIDTH / 2.0 + 0.2,
    RAMP_WIDTH / 2.0 + 0.4 + WALKWAY,
];
const RAILING: f64 = 1.1;
/// The gates across its lanes and its walkway near the tip, closed but
/// while a ferry's ramp lies on its apron: how far along, how high their
/// booms are and how thick, and their stripes' length.
const GATE_X: f64 = RAMP_LENGTH - 0.6;
const GATE_HIGH: f64 = 1.0;
const BOOM: f64 = 0.1;
const STRIPE: f64 = 0.5;

const STEEL: Color3 = Color3::new(0.27, 0.42, 0.42);
const SURFACING: Color3 = Color3::new(0.36, 0.36, 0.35);
const CONCRETE: Color3 = Color3::new(0.62, 0.61, 0.58);
const TIMBER: Color3 = Color3::new(0.24, 0.19, 0.14);
const FENDER: Color3 = Color3::new(0.07, 0.07, 0.07);
const RAILS: Color3 = Color3::new(0.62, 0.64, 0.63);
const IRON: Color3 = Color3::new(0.1, 0.1, 0.1);
const CABLE: Color3 = Color3::new(0.15, 0.15, 0.15);
const YELLOW: Color3 = Color3::new(0.86, 0.68, 0.08);
const BLACK: Color3 = Color3::new(0.05, 0.05, 0.05);
const ASPHALT: Color3 = Color3::new(0.17, 0.17, 0.18);
const PAINT: Color3 = Color3::new(0.88, 0.88, 0.85);

/// Units at a point given in metres.
fn at(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(m(x), m(y), m(z))
}

/// How far below the quay's top the ramp's tip lies, metres, for water
/// `water_below` under the quay: level with a ferry's car deck, but never
/// steeper than [`STEEPEST`] either way.
pub fn tip_drop(water_below: f64) -> f64 {
    let most = RAMP_LENGTH * STEEPEST;
    (water_below - deck_over_water()).clamp(-most, most)
}

/// A ferry slip for water `water_below` metres under the quay's top.
pub fn ferry_slip(water_below: f64) -> Fixture {
    let drop = tip_drop(water_below);
    let water = -water_below;
    let bed = water - BERTH_DEPTH;
    // The deck's top `x` along the ramp.
    let top = |x: f64| -drop * (x / RAMP_LENGTH).clamp(0.0, 1.0);
    let half = RAMP_WIDTH / 2.0;
    let mut parts = Vec::new();
    let mut add =
        |name, body, material, color| put(&mut parts, Part::new(name, body, material, color));

    // The deck, its surfacing on a steel plate, and the girders under its
    // sides with cross beams between them.
    let (a, b) = (
        at(0.0, -DECK / 2.0, 0.0),
        at(RAMP_LENGTH, -drop - DECK / 2.0, 0.0),
    );
    add(
        "SlipDeck",
        shapes::bar(a, b, m(RAMP_WIDTH + 0.6), m(DECK), DVec3::Y, m(0.02)),
        Material::Concrete,
        SURFACING,
    );
    let mut steel = Body::default();
    for z in [-half - 0.2, half + 0.2] {
        // Each side girder deepest at the hinge and tapering to the tip,
        // where it has to clear the water.
        prism(
            &mut steel,
            &[
                (0.0, -DECK - GIRDER),
                (RAMP_LENGTH, -drop - DECK - TIP_GIRDER),
                (RAMP_LENGTH, -drop - DECK),
                (0.0, -DECK),
            ],
            z - 0.2,
            z + 0.2,
        );
        // A curb along the deck's edge.
        shapes::add(
            &mut steel,
            shapes::bar(
                at(0.0, 0.12, z),
                at(RAMP_LENGTH, -drop + 0.12, z),
                m(0.3),
                m(0.24),
                DVec3::Y,
                m(0.02),
            ),
        );
    }
    let beams = 6;
    for k in 0..=beams {
        let x = RAMP_LENGTH * k as f64 / beams as f64;
        let deep = GIRDER + (TIP_GIRDER - GIRDER) * x / RAMP_LENGTH;
        let y = top(x) - DECK;
        shapes::add(
            &mut steel,
            shapes::block(
                at(x - 0.15, y - deep * 0.8, -half),
                at(x + 0.15, y, half),
                m(0.02),
                false,
            ),
        );
    }
    // The apron at the tip, lying a little down toward the ferry.
    let tip = DVec3::new(RAMP_LENGTH, -drop, 0.0);
    let apron_end = tip + DVec3::new(APRON, -0.12, 0.0);
    shapes::add(
        &mut steel,
        shapes::bar(
            at(tip.x, tip.y - 0.08, 0.0),
            at(apron_end.x, apron_end.y - 0.08, 0.0),
            m(RAMP_WIDTH - 0.4),
            m(0.16),
            DVec3::Y,
            m(0.01),
        ),
    );
    // The walkway along the +Z side, on brackets off the girder.
    let wz = half + 0.4 + WALKWAY / 2.0;
    shapes::add(
        &mut steel,
        shapes::bar(
            at(-0.5, -0.1, wz),
            at(RAMP_LENGTH, -drop - 0.1, wz),
            m(WALKWAY),
            m(0.2),
            DVec3::Y,
            m(0.02),
        ),
    );
    // The two towers either side of the tip, each two legs braced, a beam
    // across their tops, and a counterweight hung in each.
    let tower_z = half + WALKWAY + 1.4;
    let tower_x = RAMP_LENGTH - 0.8;
    let mut weights = Body::default();
    let mut cables = Body::default();
    let mut piers = Body::default();
    for s in [-1.0, 1.0] {
        let z = s * tower_z;
        // Four legs, square, braced across every face and tied at each
        // panel's top.
        let leg = TOWER_LEG;
        for dx in [-leg, leg] {
            for dz in [-leg, leg] {
                shapes::add(
                    &mut steel,
                    shapes::block(
                        at(tower_x + dx - 0.2, water + 0.6, z + dz - 0.2),
                        at(tower_x + dx + 0.2, TOWER_TOP, z + dz + 0.2),
                        m(0.02),
                        false,
                    ),
                );
            }
        }
        let panel = (TOWER_TOP - water - 0.6) / 4.0;
        for k in 0..4 {
            let y = water + 0.6 + panel * k as f64;
            for d in [-leg, leg] {
                // The faces along the ramp and across it.
                for (a, b, up) in [
                    ((-leg, d), (leg, d), DVec3::Z),
                    ((d, -leg), (d, leg), DVec3::X),
                ] {
                    for (lo, hi) in [(a, b), (b, a)] {
                        shapes::add(
                            &mut steel,
                            shapes::bar(
                                at(tower_x + lo.0, y, z + lo.1),
                                at(tower_x + hi.0, y + panel, z + hi.1),
                                m(0.12),
                                m(0.12),
                                up,
                                0.0,
                            ),
                        );
                    }
                    shapes::add(
                        &mut steel,
                        shapes::bar(
                            at(tower_x + a.0, y + panel, z + a.1),
                            at(tower_x + b.0, y + panel, z + b.1),
                            m(0.18),
                            m(0.18),
                            DVec3::Y,
                            0.0,
                        ),
                    );
                }
            }
        }
        shapes::add(
            &mut weights,
            shapes::block(
                at(tower_x - 0.55, TOWER_TOP - 4.2, z - 0.55),
                at(tower_x + 0.55, TOWER_TOP - 2.4, z + 0.55),
                m(0.03),
                false,
            ),
        );
        // Each tower on a pier of piles under a concrete cap at the water.
        shapes::add(
            &mut piers,
            shapes::block(
                at(tower_x - 1.6, water - 0.4, z - 1.2),
                at(tower_x + 1.6, water + 0.6, z + 1.2),
                m(0.05),
                false,
            ),
        );
        // The hoist cables down to the ramp's tip.
        for dx in [-0.4, 0.4] {
            shapes::add(
                &mut cables,
                shapes::tube(
                    &[
                        at(tower_x + dx, TOWER_TOP - 0.6, s * (half + 0.2)),
                        at(tower_x + dx, -drop + 0.2, s * (half + 0.2)),
                    ],
                    m(0.03),
                    6,
                ),
            );
        }
    }
    // A deep plate girder across the towers' tops: a web between two
    // flanges, stiffened every metre and a half.
    let (g0, g1) = (TOWER_TOP, TOWER_TOP + GIRDER_DEEP);
    let span = (-tower_z - TOWER_LEG - 0.3, tower_z + TOWER_LEG + 0.3);
    shapes::add(
        &mut steel,
        shapes::block(
            at(tower_x - 0.06, g0, span.0),
            at(tower_x + 0.06, g1, span.1),
            0.0,
            false,
        ),
    );
    for y in [g0, g1 - 0.1] {
        shapes::add(
            &mut steel,
            shapes::block(
                at(tower_x - 0.45, y, span.0),
                at(tower_x + 0.45, y + 0.1, span.1),
                m(0.01),
                false,
            ),
        );
    }
    let mut z = span.0 + 0.75;
    while z < span.1 - 0.5 {
        shapes::add(
            &mut steel,
            shapes::block(
                at(tower_x - 0.4, g0, z - 0.04),
                at(tower_x + 0.4, g1, z + 0.04),
                0.0,
                false,
            ),
        );
        z += 1.5;
    }
    // The abutment the ramp is hinged to, flush with the quay.
    shapes::add(
        &mut piers,
        shapes::block(
            at(-1.5, bed, -tower_z),
            at(0.2, 0.0, tower_z),
            m(0.04),
            false,
        ),
    );
    add("SlipSteel", steel, Material::Plastic, STEEL);
    add("SlipCounterweights", weights, Material::Concrete, CONCRETE);
    add("SlipPiers", piers, Material::Concrete, CONCRETE);
    add("SlipCables", cables, Material::Plastic, CABLE);

    // Railings either side of the deck and along the walkway's outside.
    let mut rails = Body::default();
    for z in RAILINGS {
        let mut x = 0.0;
        while x <= RAMP_LENGTH + 1e-9 {
            shapes::add(
                &mut rails,
                shapes::tube(&[at(x, top(x), z), at(x, top(x) + RAILING, z)], m(0.03), 8),
            );
            x += 2.0;
        }
        for h in [0.55, RAILING] {
            shapes::add(
                &mut rails,
                shapes::tube(&[at(0.0, h, z), at(RAMP_LENGTH, -drop + h, z)], m(0.025), 8),
            );
        }
    }
    add("SlipRailings", rails, Material::Plastic, RAILS);

    // Wingwalls: a row of piles each side of the berth from the tip,
    // flaring out, faced with a rubber fender toward the ferry.
    let (mut piles, mut fenders, mut caps, mut bollards) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    let face = FERRY_BEAM / 2.0 + 0.4;
    for s in [-1.0, 1.0] {
        let from = DVec3::new(RAMP_LENGTH + APRON + 0.6, 0.0, s * face);
        let to = DVec3::new(RAMP_LENGTH + APRON + 16.0, 0.0, s * (face + 3.2));
        let length = (to - from).length();
        let piles_along = (length / 1.6).round() as usize;
        for k in 0..=piles_along {
            let p = from + (to - from) * (k as f64 / piles_along as f64);
            pile(&mut piles, p.x, p.z + s * 0.35, bed, water + 2.6, 0.22);
        }
        for (y0, y1) in [(water - 0.8, water + 0.2), (water + 0.8, water + 2.2)] {
            shapes::add(
                &mut fenders,
                shapes::bar(
                    at(from.x, (y0 + y1) / 2.0, from.z),
                    at(to.x, (y0 + y1) / 2.0, to.z),
                    m(0.35),
                    m(y1 - y0),
                    DVec3::Y,
                    m(0.04),
                ),
            );
        }
        // A walkway cap along its top.
        shapes::add(
            &mut caps,
            shapes::bar(
                at(from.x, water + 2.7, from.z + s * 0.35),
                at(to.x, water + 2.7, to.z + s * 0.35),
                m(1.0),
                m(0.2),
                DVec3::Y,
                m(0.02),
            ),
        );
        // Dolphins out along the berth.
        for x in [RAMP_LENGTH + 36.0, RAMP_LENGTH + 58.0] {
            let z = s * (face + 1.0);
            for k in 0..7 {
                let (dx, dz) = if k == 0 {
                    (0.0, 0.0)
                } else {
                    let a = (k as f64 * 60.0).to_radians();
                    (0.62 * a.cos(), 0.62 * a.sin())
                };
                pile(&mut piles, x + dx, z + dz, bed, water + 3.0, 0.26);
            }
            shapes::add(
                &mut caps,
                shapes::block(
                    at(x - 1.2, water + 2.6, z - 1.2),
                    at(x + 1.2, water + 3.4, z + 1.2),
                    m(0.05),
                    false,
                ),
            );
            shapes::add(
                &mut fenders,
                shapes::block(
                    at(x - 1.3, water - 0.6, z - s * 1.0 - 0.2),
                    at(x + 1.3, water + 2.6, z - s * 1.0 + 0.2),
                    m(0.04),
                    false,
                ),
            );
            bollard(&mut bollards, x, water + 3.4, z);
        }
    }
    // Bollards along the quay's edge each side of the abutment.
    for s in [-1.0, 1.0] {
        bollard(&mut bollards, -0.6, 0.0, s * (tower_z + 3.0));
    }
    add("SlipPiles", piles, Material::Wood, TIMBER);
    add("SlipFenders", fenders, Material::Rubber, FENDER);
    add("SlipCaps", caps, Material::Concrete, CONCRETE);
    add("SlipBollards", bollards, Material::Plastic, IRON);

    // The hinge at the quay and at the apron: a steel plate across the
    // joint, a row of knuckles under it.
    let mut hinges = Body::default();
    for (x, y) in [(0.0, 0.0), (RAMP_LENGTH, -drop)] {
        shapes::add(
            &mut hinges,
            shapes::block(
                at(x - 0.5, y, -half),
                at(x + 0.5, y + 0.03, half),
                m(0.01),
                false,
            ),
        );
        let mut z = -half + 0.5;
        while z < half {
            shapes::add(
                &mut hinges,
                shapes::tube(
                    &[at(x, y - 0.2, z - 0.25), at(x, y - 0.2, z + 0.25)],
                    m(0.16),
                    8,
                ),
            );
            z += 1.2;
        }
    }
    // Side guides at the tip: a steel beam each side flaring out over the
    // apron, to steer wheels on and off.
    for s in [-1.0, 1.0] {
        shapes::add(
            &mut hinges,
            shapes::bar(
                at(RAMP_LENGTH - 3.0, -drop + 0.3, s * (half - 0.15)),
                at(RAMP_LENGTH + APRON - 0.2, -drop + 0.2, s * (half + 0.35)),
                m(0.25),
                m(0.4),
                DVec3::Y,
                m(0.02),
            ),
        );
    }
    add("SlipHinges", hinges, Material::Metal, IRON);
    // The approach on the quay: paved back from the hinge and out past
    // the towers, two lanes
    // with edge lines, a dashed line between them and a stop line, and at
    // the ramp's foot a yellow and black striped post either side and a
    // barrier arm across each lane.
    let (mut asphalt, mut paint, mut yellow, mut black) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    let road = LANE + 0.6;
    shapes::add(
        &mut asphalt,
        shapes::block(
            at(-APPROACH, -0.3, -tower_z - APRON_WIDE),
            at(-0.5, 0.05, tower_z + APRON_WIDE),
            0.0,
            false,
        ),
    );
    let line = |body: &mut Body, x: (f64, f64), z: f64, wide: f64| {
        shapes::add(
            body,
            shapes::block(
                at(x.0, 0.05, z - wide / 2.0),
                at(x.1, 0.06, z + wide / 2.0),
                0.0,
                false,
            ),
        );
    };
    for z in [-LANE, LANE] {
        line(&mut paint, (-APPROACH, -0.6), z, 0.15);
    }
    let mut x = -APPROACH + 1.0;
    while x < -6.0 {
        line(&mut paint, (x, x + 3.0), 0.0, 0.12);
        x += 6.0;
    }
    shapes::add(
        &mut paint,
        shapes::block(at(-5.6, 0.05, -LANE), at(-5.2, 0.06, LANE), 0.0, false),
    );
    let striped = |yellow: &mut Body, black: &mut Body, x: f64, z: f64, tall: f64| {
        let mut y = 0.0;
        let mut k = 0;
        while y < tall {
            let body = if k % 2 == 0 {
                &mut *yellow
            } else {
                &mut *black
            };
            shapes::add(
                body,
                shapes::block(
                    at(x - 0.2, y, z - 0.2),
                    at(x + 0.2, (y + 0.3).min(tall), z + 0.2),
                    0.0,
                    false,
                ),
            );
            y += 0.3;
            k += 1;
        }
    };
    for s in [-1.0, 1.0] {
        striped(&mut yellow, &mut black, -1.0, s * (half + 0.45), 2.4);
        // Each lane's barrier: a post at the road's edge and an arm across
        // its lane, striped.
        let post_z = s * (road - 0.2);
        striped(&mut yellow, &mut black, -4.0, post_z, 1.1);
        let mut z = post_z;
        let mut k = 0;
        while (z - post_z).abs() < LANE - 0.3 {
            let next = z - s * 0.5;
            let body = if k % 2 == 0 { &mut yellow } else { &mut black };
            shapes::add(
                body,
                shapes::block(
                    at(-4.05, 0.95, z.min(next)),
                    at(-3.95, 1.05, z.max(next)),
                    0.0,
                    false,
                ),
            );
            z = next;
            k += 1;
        }
    }
    add("SlipApproach", asphalt, Material::Concrete, ASPHALT);
    add("SlipLaneLines", paint, Material::SmoothPlastic, PAINT);
    add("SlipStripesYellow", yellow, Material::SmoothPlastic, YELLOW);
    add("SlipStripesBlack", black, Material::SmoothPlastic, BLACK);
    // What's solid of it, so people and vehicles go from the quay down
    // the ramp and over the apron onto a ferry's car deck: pieces only.
    let solids = solids(drop, water, tower_z, tower_x);
    parts.push(Part {
        collides: true,
        ..Part::new(
            "SlipSolid",
            Body {
                pieces: solids,
                ..Body::default()
            },
            Material::Concrete,
            CONCRETE,
        )
    });
    Fixture {
        parts,
        ..Fixture::default()
    }
}

/// The slip's solid pieces (units, its own space): its paved approach,
/// its ramp's deck from the quay to the tip `drop` under it (reaching
/// back under the hinge to the paving), the curbs along it, its walkway,
/// the apron lying on a ferry's deck, and each tower standing from the
/// `water` at `tower_x`, `tower_z` either side.
fn solids(drop: f64, water: f64, tower_z: f64, tower_x: f64) -> super::solid::Pieces {
    use super::solid::{cuboid, hull};
    let mut pieces = super::solid::Pieces::new();
    let half = RAMP_WIDTH / 2.0;
    cuboid(
        &mut pieces,
        DVec3::new(-APPROACH, -0.3, -tower_z - APRON_WIDE),
        DVec3::new(-0.5, 0.05, tower_z + APRON_WIDE),
    );
    // A slab from `a` to `b` along the ramp (its top's ends, along and
    // up), `wide` across about `z`, `deep` under its top.
    let slab = |pieces: &mut super::solid::Pieces,
                a: (f64, f64),
                b: (f64, f64),
                z: f64,
                wide: f64,
                deep: f64| {
        hull(
            pieces,
            [a, b].into_iter().flat_map(|(x, y)| {
                [-1.0, 1.0].into_iter().flat_map(move |s| {
                    [
                        DVec3::new(x, y, z + s * wide / 2.0),
                        DVec3::new(x, y - deep, z + s * wide / 2.0),
                    ]
                })
            }),
        );
    };
    slab(
        &mut pieces,
        (-0.5, 0.0),
        (RAMP_LENGTH, -drop),
        0.0,
        RAMP_WIDTH + 0.6,
        DECK,
    );
    for z in [-half - 0.2, half + 0.2] {
        slab(
            &mut pieces,
            (0.0, 0.24),
            (RAMP_LENGTH, -drop + 0.24),
            z,
            0.3,
            0.24,
        );
    }
    slab(
        &mut pieces,
        (-0.5, 0.0),
        (RAMP_LENGTH, -drop),
        half + 0.4 + WALKWAY / 2.0,
        WALKWAY,
        0.2,
    );
    slab(
        &mut pieces,
        (RAMP_LENGTH, -drop),
        (RAMP_LENGTH + APRON, -drop - 0.12),
        0.0,
        RAMP_WIDTH - 0.4,
        0.16,
    );
    // Its railings, so nobody steps off its sides into the water, and the
    // posts its gates hang from and rest on.
    for z in RAILINGS {
        slab(
            &mut pieces,
            (0.0, RAILING),
            (RAMP_LENGTH, -drop + RAILING),
            z,
            0.1,
            RAILING,
        );
    }
    for gate in gates(drop) {
        for z in [gate.pivot.z, gate.pivot.z + gate.long * gate.across] {
            let y = -drop * GATE_X / RAMP_LENGTH;
            cuboid(
                &mut pieces,
                DVec3::new(GATE_X - 0.08, y, z - 0.08),
                DVec3::new(GATE_X + 0.08, y + GATE_HIGH + 0.1, z + 0.08),
            );
        }
    }
    let leg = TOWER_LEG + 0.2;
    for s in [-1.0, 1.0] {
        cuboid(
            &mut pieces,
            DVec3::new(tower_x - leg, water + 0.6, s * tower_z - leg),
            DVec3::new(tower_x + leg, TOWER_TOP, s * tower_z + leg),
        );
    }
    pieces
}

/// One of a slip's gates: a striped boom hinged at a post at one end of
/// it, lying across its way to a post at its other end.
pub struct Gate {
    /// Its boom, its hinge at its own origin, lying along its own +Z or
    /// -Z (`across`), solid as one box from its top to the deck.
    pub fixture: Fixture,
    /// Its hinge (metres, the slip's own space).
    pub pivot: DVec3,
    /// How long it is (metres) and which way across it lies (+1 or -1 Z).
    pub long: f64,
    pub across: f64,
}

impl Gate {
    /// How it's turned open, about its hinge: raised upright.
    pub fn raised(&self) -> glam::DQuat {
        glam::DQuat::from_rotation_x(-self.across * std::f64::consts::FRAC_PI_2)
    }
}

/// The gates of a slip whose tip lies `drop` metres under its hinge: one
/// across its two lanes, hinged on the far side from the walkway, and one
/// across its walkway, hinged at its outside.
pub fn gates(drop: f64) -> [Gate; 2] {
    let y = -drop * GATE_X / RAMP_LENGTH + GATE_HIGH;
    let [lanes, inside, outside] = RAILINGS;
    let gate = |pivot_z: f64, long: f64, across: f64| {
        let (mut yellow, mut black) = (Body::default(), Body::default());
        let count = (long / STRIPE).ceil().max(1.0) as usize;
        let stripe = long / count as f64;
        for k in 0..count {
            let body = if k % 2 == 0 { &mut yellow } else { &mut black };
            let (a, b) = (k as f64 * stripe * across, (k + 1) as f64 * stripe * across);
            shapes::add(
                body,
                shapes::block(
                    at(-BOOM / 2.0, -BOOM / 2.0, a.min(b)),
                    at(BOOM / 2.0, BOOM / 2.0, a.max(b)),
                    m(0.01),
                    false,
                ),
            );
        }
        let mut solid = super::solid::Pieces::new();
        super::solid::cuboid(
            &mut solid,
            DVec3::new(-BOOM / 2.0, -GATE_HIGH, 0.0),
            DVec3::new(BOOM / 2.0, BOOM / 2.0, long * across),
        );
        let mut parts = Vec::new();
        put(
            &mut parts,
            Part::new("SlipGateYellow", yellow, Material::SmoothPlastic, YELLOW),
        );
        put(
            &mut parts,
            Part::new("SlipGateBlack", black, Material::SmoothPlastic, BLACK),
        );
        parts.push(Part {
            collides: true,
            ..Part::new(
                "SlipGateSolid",
                Body {
                    pieces: solid,
                    ..Body::default()
                },
                Material::SmoothPlastic,
                YELLOW,
            )
        });
        Gate {
            fixture: Fixture {
                parts,
                ..Fixture::default()
            },
            pivot: DVec3::new(GATE_X, y, pivot_z),
            long,
            across,
        }
    };
    [
        gate(lanes, inside - lanes, 1.0),
        gate(outside, outside - inside, -1.0),
    ]
}

/// A round pile at (`x`, `z`) from `bottom` to `top`, metres.
fn pile(body: &mut Body, x: f64, z: f64, bottom: f64, top: f64, radius: f64) {
    shapes::add(
        body,
        shapes::lathe(
            at(x, bottom, z),
            DVec3::Y,
            &[
                (0.0, m(radius)),
                (m(top - bottom - 0.05), m(radius)),
                (m(top - bottom), m(radius * 0.8)),
                (m(top - bottom), 0.0),
            ],
            12,
            false,
        ),
    );
}

/// A cast mooring bollard standing on `y` at (`x`, `z`), metres.
fn bollard(body: &mut Body, x: f64, y: f64, z: f64) {
    shapes::add(
        body,
        shapes::lathe(
            at(x, y, z),
            DVec3::Y,
            &[
                (0.0, m(0.24)),
                (m(0.08), m(0.24)),
                (m(0.1), m(0.15)),
                (m(0.45), m(0.13)),
                (m(0.52), m(0.2)),
                (m(0.6), m(0.18)),
                (m(0.62), 0.0),
            ],
            14,
            false,
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ramp_meets_a_ferrys_deck_but_never_lies_steeper_than_one_in_eight() {
        // Water 1.4 m under the quay: the tip lies level with a deck 1.4 m
        // over the water.
        assert!((tip_drop(1.4) - (1.4 - deck_over_water())).abs() < 1e-9);
        // A very low tide or a very high one: no steeper than 1 in 8.
        assert!((tip_drop(9.0) - RAMP_LENGTH / 8.0).abs() < 1e-9);
        assert!((tip_drop(-6.0) + RAMP_LENGTH / 8.0).abs() < 1e-9);
    }

    #[test]
    fn a_slip_has_its_ramp_towers_wingwalls_and_dolphins() {
        let slip = ferry_slip(1.4);
        for name in [
            "SlipDeck",
            "SlipSteel",
            "SlipRailings",
            "SlipPiles",
            "SlipFenders",
            "SlipCaps",
            "SlipBollards",
            "SlipHinges",
            "SlipApproach",
            "SlipLaneLines",
            "SlipStripesYellow",
        ] {
            assert!(slip.parts.iter().any(|p| p.name == name), "{name}");
        }
        // The towers stand over the quay by TOWER_TOP, the girder on top.
        let steel = slip.parts.iter().find(|p| p.name == "SlipSteel").unwrap();
        let highest = steel
            .body
            .positions
            .iter()
            .map(|p| f64::from(p[1]) * 0.35)
            .fold(f64::MIN, f64::max);
        assert!(
            highest > TOWER_TOP && highest < TOWER_TOP + GIRDER_DEEP + 0.1,
            "{highest}"
        );
    }
}
