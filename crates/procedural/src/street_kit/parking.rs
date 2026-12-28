//! A parking lot's hardware at its real size: precast wheel stops, a cart
//! corral, a pay station, an EV charger, a dual-head LED lot light, speed
//! humps and tables, an overhead clearance bar and pipe guards. In the
//! kit's own space (Y up, the front toward -Z, origin at the middle of
//! the foot on the ground). A hump and a table cross the way traffic
//! drives along Z.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::shapes::{self, bevel_box, lathe, mbox, surface, tube};
use super::stencil::{letters, text_length};
use super::{Fixture, KitLight, Part, m, put};

/// Precast concrete, a wheel stop's and a light's base.
const PRECAST: Color3 = Color3::new(0.68, 0.67, 0.64);
/// Hot-dip galvanized tube.
const GALVANIZED: Color3 = Color3::new(0.62, 0.64, 0.64);
/// A pay station's powder coat and its blue P.
const KIOSK: Color3 = Color3::new(0.24, 0.25, 0.27);
const PARKING_BLUE: Color3 = Color3::new(0.08, 0.3, 0.72);
/// A charger's white shell, its green lights and its black cables.
const CHARGER: Color3 = Color3::new(0.86, 0.87, 0.86);
const CHARGE_GREEN: Color3 = Color3::new(0.2, 0.85, 0.35);
const CABLE: Color3 = Color3::new(0.05, 0.05, 0.05);
/// Screens, lit a little.
const SCREEN: Color3 = Color3::new(0.25, 0.42, 0.55);
/// Buttons, slots and holes.
const BUTTON: Color3 = Color3::new(0.72, 0.73, 0.74);
const HOLE: Color3 = Color3::new(0.03, 0.03, 0.03);
/// A lot light's grey pole and the LED lens under each head.
const POLE_GREY: Color3 = Color3::new(0.42, 0.43, 0.44);
const LENS: Color3 = Color3::new(0.95, 0.95, 0.9);
/// Worn asphalt (the roads' lighter mix), the traffic yellow on it and
/// white paint.
const ASPHALT: Color3 = Color3::new(0.36, 0.36, 0.35);
const TRAFFIC_YELLOW: Color3 = Color3::new(0.92, 0.72, 0.08);
const PAINT_WHITE: Color3 = Color3::new(0.9, 0.9, 0.88);
/// Safety yellow on steel, and black.
const SAFETY_YELLOW: Color3 = Color3::new(0.93, 0.74, 0.08);
const BLACK: Color3 = Color3::new(0.04, 0.04, 0.04);

fn fixture(parts: Vec<Part>) -> Fixture {
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// A point given in metres, in units.
fn at(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z) / 0.35
}

/// A base plate `size` square at (`x`, `z`) with four anchor bolts.
fn base_plate(x: f64, z: f64, size: f64, plates: &mut Body, bolts: &mut Body) {
    let h = size / 2.0;
    shapes::add(
        plates,
        mbox([x - h, 0.0, z - h], [x + h, 0.015, z + h], 0.003, false),
    );
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        shapes::add(
            bolts,
            lathe(
                at(x + sx * h * 0.72, 0.015, z + sz * h * 0.72),
                DVec3::Y,
                &[(0.0, m(0.014)), (m(0.025), m(0.01))],
                6,
                false,
            ),
        );
    }
}

/// A precast concrete wheel stop, 1.83 m long, 0.23 m across and 0.13 m
/// tall with chamfered edges, two rebar pins through it and drain slots
/// under it.
pub fn wheel_stop() -> Fixture {
    let (length, wide, tall) = (1.83, 0.23, 0.13);
    let mut parts = Vec::new();
    put(
        &mut parts,
        Part::new(
            "WheelStops",
            bevel_box(
                at(0.0, tall / 2.0, 0.0),
                [DVec3::X, DVec3::Y, DVec3::Z],
                [m(length / 2.0), m(tall / 2.0), m(wide / 2.0)],
                m(0.035),
                true,
            ),
            Material::Concrete,
            PRECAST,
        )
        .colliding(),
    );
    let mut holes = Body::default();
    for x in [-0.6, 0.6] {
        shapes::add(
            &mut holes,
            lathe(
                at(x, tall - 0.001, 0.0),
                DVec3::Y,
                &[(0.0, m(0.016)), (m(0.003), m(0.016))],
                10,
                false,
            ),
        );
    }
    for x in [-0.35, 0.35] {
        for z in [-wide / 2.0 - 0.001, wide / 2.0 - 0.02] {
            shapes::add(
                &mut holes,
                mbox([x - 0.05, 0.0, z], [x + 0.05, 0.03, z + 0.021], 0.0, false),
            );
        }
    }
    put(
        &mut parts,
        Part::new("WheelStopHoles", holes, Material::Concrete, HOLE),
    );
    fixture(parts)
}

/// A shopping cart corral of 48 mm galvanized tube: two rails a side at
/// 0.5 and 1.0 m, 1.0 m apart, flared open at the front (-Z) and bent
/// round at the back, 3.6 m long, on posts with bolted plates.
pub fn cart_corral() -> Fixture {
    let mut parts = Vec::new();
    let (half, straight, flare, back_r) = (0.5, 1.55, 0.25, 0.5);
    let radius = m(0.024);
    let mut rails = Body::default();
    let mut plates = Body::default();
    let mut bolts = Body::default();
    // One rail's path at height `y`: in at the left front flare, along,
    // round the back and out to the right front.
    let path = |y: f64| {
        let mut points = vec![
            at(half + flare, y, -straight - 0.45),
            at(half + flare * 0.35, y, -straight - 0.15),
            at(half, y, -straight + 0.05),
            at(half, y, straight),
        ];
        let steps = 10;
        for k in 1..steps {
            let a = std::f64::consts::PI * k as f64 / steps as f64;
            points.push(at(half * a.cos(), y, straight + back_r * a.sin()));
        }
        points.extend([
            at(-half, y, straight),
            at(-half, y, -straight + 0.05),
            at(-half - flare * 0.35, y, -straight - 0.15),
            at(-half - flare, y, -straight - 0.45),
        ]);
        points
    };
    for y in [0.5, 1.0] {
        shapes::add(&mut rails, tube(&path(y), radius, 10));
    }
    // Posts where the rails start, midway and at the back's bend, and
    // the back's middle.
    let posts = [
        (half + flare, -straight - 0.45),
        (-half - flare, -straight - 0.45),
        (half, 0.0),
        (-half, 0.0),
        (half, straight),
        (-half, straight),
        (0.0, straight + back_r),
    ];
    for (x, z) in posts {
        shapes::add(
            &mut rails,
            tube(&[at(x, 0.015, z), at(x, 1.0, z)], radius, 10),
        );
        base_plate(x, z, 0.15, &mut plates, &mut bolts);
    }
    // Something to bump into along each side and across the back: thin
    // boxes round the rails, never drawn.
    let mut hits = Body::default();
    for x in [-half, half] {
        hits.pieces.extend(
            mbox(
                [x - 0.03, 0.0, -straight],
                [x + 0.03, 1.03, straight],
                0.0,
                true,
            )
            .pieces,
        );
    }
    hits.pieces.extend(
        mbox(
            [-half, 0.0, straight + back_r - 0.03],
            [half, 1.03, straight + back_r + 0.03],
            0.0,
            true,
        )
        .pieces,
    );
    shapes::add(&mut rails, hits);
    put(
        &mut parts,
        Part::new("CartCorralRails", rails, Material::Plastic, GALVANIZED).colliding(),
    );
    put(
        &mut parts,
        Part::new("CartCorralPlates", plates, Material::Plastic, GALVANIZED),
    );
    put(
        &mut parts,
        Part::new("CartCorralBolts", bolts, Material::Metal, GALVANIZED),
    );
    fixture(parts)
}

/// Letters `height` tall on a face looking toward -Z at `z`, centred on
/// `x`, their foot at `y` (metres).
fn front_text(text: &str, height: f64, x: f64, y: f64, z: f64) -> Body {
    let length = text_length(text) * height;
    letters(
        text,
        m(height),
        at(x + length / 2.0, y, z),
        -DVec3::X,
        DVec3::Y,
        m(0.0015),
    )
}

/// A pay station 1.65 m tall: a narrow pedestal and a head with its
/// screen, keypad, card and coin slots, receipt slot, the blue P, and a
/// small solar panel on its sloped top.
pub fn pay_station() -> Fixture {
    let mut parts = Vec::new();
    let mut shell = Body::default();
    let mut plates = Body::default();
    let mut bolts = Body::default();
    base_plate(0.0, 0.0, 0.36, &mut plates, &mut bolts);
    shapes::add(
        &mut shell,
        mbox([-0.14, 0.015, -0.11], [0.14, 0.78, 0.11], 0.01, true),
    );
    let (hw, hz0, hz1, hy0, hy1) = (0.2, -0.16, 0.14, 0.78, 1.6);
    shapes::add(
        &mut shell,
        mbox([-hw, hy0, hz0], [hw, hy1, hz1], 0.015, true),
    );
    // The sloped top and the panel on it, tilted toward the front.
    let tilt = 20f64.to_radians();
    let up = DVec3::new(0.0, tilt.sin(), tilt.cos());
    let normal = DVec3::new(0.0, tilt.cos(), -tilt.sin());
    let centre = DVec3::new(0.0, hy1 + 0.04, (hz0 + hz1) / 2.0);
    shapes::add(
        &mut shell,
        bevel_box(
            centre / 0.35,
            [DVec3::X, up, normal],
            [
                m(hw + 0.01),
                m((hz1 - hz0) / 2.0 / tilt.cos() + 0.01),
                m(0.03),
            ],
            m(0.008),
            false,
        ),
    );
    let mut cells = Body::default();
    shapes::add(
        &mut cells,
        bevel_box(
            (centre + normal * 0.031) / 0.35,
            [DVec3::X, up, normal],
            [m(hw - 0.03), m((hz1 - hz0) / 2.0 - 0.02), m(0.001)],
            0.0,
            false,
        ),
    );
    let z = hz0;
    let mut screen = Body::default();
    shapes::add(
        &mut screen,
        mbox([-0.17, 1.33, z - 0.003], [0.03, 1.5, z], 0.0, false),
    );
    let mut blue = Body::default();
    shapes::add(
        &mut blue,
        mbox([0.07, 1.36, z - 0.003], [0.17, 1.5, z], 0.006, false),
    );
    let mut white = Body::default();
    shapes::add(&mut white, front_text("P", 0.09, 0.12, 1.385, z - 0.003));
    let mut buttons = Body::default();
    for row in 0..4 {
        for column in 0..3 {
            let (x, y) = (-0.13 + column as f64 * 0.045, 1.08 + row as f64 * 0.045);
            shapes::add(
                &mut buttons,
                mbox(
                    [x - 0.016, y - 0.014, z - 0.008],
                    [x + 0.016, y + 0.014, z],
                    0.003,
                    false,
                ),
            );
        }
    }
    let mut slots = Body::default();
    // Card slot and coin slot to the right of the keypad, the receipt
    // slot under it.
    for (x0, x1, y0, y1) in [
        (0.06, 0.16, 1.24, 1.255),
        (0.1, 0.112, 1.1, 1.16),
        (-0.14, 0.0, 0.98, 0.995),
    ] {
        shapes::add(
            &mut slots,
            mbox([x0, y0, z - 0.004], [x1, y1, z], 0.0, false),
        );
    }
    put(
        &mut parts,
        Part::new("PayStations", shell, Material::Plastic, KIOSK).colliding(),
    );
    put(
        &mut parts,
        Part::new("PayStationPlates", plates, Material::Plastic, KIOSK),
    );
    put(
        &mut parts,
        Part::new("PayStationBolts", bolts, Material::Metal, GALVANIZED),
    );
    put(
        &mut parts,
        Part::new("PayStationScreens", screen, Material::Neon, SCREEN),
    );
    put(
        &mut parts,
        Part::new(
            "PayStationSigns",
            blue,
            Material::SmoothPlastic,
            PARKING_BLUE,
        ),
    );
    put(
        &mut parts,
        Part::new(
            "PayStationLetters",
            white,
            Material::SmoothPlastic,
            PAINT_WHITE,
        ),
    );
    put(
        &mut parts,
        Part::new("PayStationButtons", buttons, Material::Plastic, BUTTON),
    );
    put(
        &mut parts,
        Part::new("PayStationSlots", slots, Material::Plastic, HOLE),
    );
    put(
        &mut parts,
        Part::new(
            "PayStationCells",
            cells,
            Material::SmoothPlastic,
            Color3::new(0.05, 0.08, 0.2),
        ),
    );
    fixture(parts)
}

/// An EV charging pedestal 1.5 m tall on its concrete pad: a white shell
/// with a screen and a green light up each front edge, a connector
/// holstered each side, its cable hanging in a loop.
pub fn ev_charger() -> Fixture {
    let mut parts = Vec::new();
    let (w, d, tall) = (0.32, 0.22, 1.5);
    put(
        &mut parts,
        Part::new(
            "EvChargerPads",
            mbox([-0.35, -0.1, -0.28], [0.35, 0.05, 0.28], 0.008, true),
            Material::Concrete,
            PRECAST,
        )
        .colliding(),
    );
    let mut shell = Body::default();
    shapes::add(
        &mut shell,
        mbox(
            [-w / 2.0, 0.05, -d / 2.0],
            [w / 2.0, tall, d / 2.0],
            0.03,
            true,
        ),
    );
    let mut dark = Body::default();
    shapes::add(
        &mut dark,
        mbox(
            [-w / 2.0 - 0.005, tall - 0.06, -d / 2.0 - 0.005],
            [w / 2.0 + 0.005, tall + 0.01, d / 2.0 + 0.005],
            0.01,
            false,
        ),
    );
    shapes::add(
        &mut dark,
        mbox(
            [-w / 2.0 + 0.04, 1.1, -d / 2.0 - 0.003],
            [w / 2.0 - 0.04, 1.34, -d / 2.0],
            0.006,
            false,
        ),
    );
    let mut screen = Body::default();
    shapes::add(
        &mut screen,
        mbox(
            [-w / 2.0 + 0.055, 1.14, -d / 2.0 - 0.004],
            [w / 2.0 - 0.055, 1.3, -d / 2.0 - 0.003],
            0.0,
            false,
        ),
    );
    let mut green = Body::default();
    for x in [-w / 2.0 + 0.012, w / 2.0 - 0.012] {
        shapes::add(
            &mut green,
            mbox(
                [x - 0.007, 0.3, -d / 2.0 - 0.003],
                [x + 0.007, 1.36, -d / 2.0],
                0.0,
                false,
            ),
        );
    }
    // A holster each side and its connector, the cable from the shell's
    // foot hanging in a loop up to it.
    let mut cables = Body::default();
    for side in [-1.0, 1.0] {
        let x = side * (w / 2.0);
        shapes::add(
            &mut dark,
            mbox([x, 0.96, -0.05], [x + side * 0.06, 1.1, 0.05], 0.01, false),
        );
        let handle = [
            at(x + side * 0.03, 1.12, 0.0),
            at(x + side * 0.075, 1.02, -0.02),
            at(x + side * 0.075, 0.9, -0.03),
        ];
        shapes::add(&mut cables, tube(&handle, m(0.025), 10));
        let mut hang = vec![at(x - side * 0.02, 0.45, 0.06)];
        let loop_points = 9;
        for k in 0..=loop_points {
            let t = k as f64 / loop_points as f64;
            let sag = (std::f64::consts::PI * t).sin();
            hang.push(at(
                x + side * (0.03 + 0.12 * sag),
                0.45 - 0.33 * sag + 0.45 * t * t,
                0.06 - 0.09 * t,
            ));
        }
        hang.push(at(x + side * 0.075, 0.9, -0.03));
        shapes::add(&mut cables, tube(&hang, m(0.012), 8));
    }
    put(
        &mut parts,
        Part::new("EvChargers", shell, Material::Plastic, CHARGER).colliding(),
    );
    put(
        &mut parts,
        Part::new("EvChargerTrim", dark, Material::Plastic, KIOSK),
    );
    put(
        &mut parts,
        Part::new("EvChargerScreens", screen, Material::Neon, SCREEN),
    );
    put(
        &mut parts,
        Part::new("EvChargerLights", green, Material::Neon, CHARGE_GREEN),
    );
    put(
        &mut parts,
        Part::new("EvChargerCables", cables, Material::Rubber, CABLE),
    );
    fixture(parts)
}

/// A parking lot light: a 115 mm square steel pole 7.5 m above a 0.75 m
/// concrete base, two arms out along X at its top, and an LED shoebox
/// head on each, its lens lit underneath and a SpotLight shining down
/// from it.
pub fn lot_light() -> Fixture {
    let mut parts = Vec::new();
    let (base_up, base_down, base_half) = (0.75, 0.3, 0.28);
    put(
        &mut parts,
        Part::new(
            "LotLightBases",
            mbox(
                [-base_half, -base_down, -base_half],
                [base_half, base_up, base_half],
                0.03,
                true,
            ),
            Material::Concrete,
            PRECAST,
        )
        .colliding(),
    );
    let mut pole = Body::default();
    let mut bolts = Body::default();
    let mut plate = Body::default();
    base_plate(0.0, 0.0, 0.3, &mut plate, &mut bolts);
    let plate = shapes_moved(plate, base_up);
    let bolts = shapes_moved(bolts, base_up);
    let top = base_up + 7.5;
    // A 115 mm square steel shaft.
    shapes::add(
        &mut pole,
        mbox(
            [-0.0575, base_up, -0.0575],
            [0.0575, top, 0.0575],
            0.008,
            true,
        ),
    );
    shapes::add(
        &mut pole,
        mbox([-0.06, top, -0.06], [0.06, top + 0.03, 0.06], 0.008, false),
    );
    let mut heads = Body::default();
    let mut lens = Body::default();
    let mut lights = Vec::new();
    for side in [-1.0, 1.0] {
        shapes::add(
            &mut pole,
            mbox(
                [0.0, top - 0.14, -0.035],
                [side * 0.75, top - 0.06, 0.035],
                0.006,
                false,
            ),
        );
        let x0 = side * 0.72;
        let x1 = side * (0.72 + 0.62);
        shapes::add(
            &mut heads,
            mbox([x0, top - 0.17, -0.2], [x1, top - 0.05, 0.2], 0.02, false),
        );
        let (lo, hi) = (x0.min(x1) + 0.04, x0.max(x1) - 0.04);
        shapes::add(
            &mut lens,
            mbox(
                [lo, top - 0.175, -0.16],
                [hi, top - 0.168, 0.16],
                0.0,
                false,
            ),
        );
        // A 4000 K LED head of about 15,000 lumens, shining down and a
        // little out over the lot.
        lights.push(KitLight {
            at: at((x0 + x1) / 2.0, top - 0.2, 0.0),
            toward: DVec3::new(side * 0.25, -1.0, 0.0).normalize(),
            angle: 130.0,
            range: 80.0,
            lumens: 15_000.0,
            brightness: 2.0,
            color: Color3::new(1.0, 0.94, 0.86),
            point: false,
        });
    }
    shapes::add(&mut pole, plate);
    put(
        &mut parts,
        Part::new("LotLightPoles", pole, Material::Plastic, POLE_GREY).colliding(),
    );
    put(
        &mut parts,
        Part::new("LotLightBolts", bolts, Material::Metal, GALVANIZED),
    );
    put(
        &mut parts,
        Part::new("LotLightHeads", heads, Material::Plastic, KIOSK),
    );
    put(
        &mut parts,
        Part::new("LotLightLenses", lens, Material::Neon, LENS),
    );
    Fixture {
        lights,
        ..fixture(parts)
    }
}

/// `body` lifted `up` metres.
fn shapes_moved(mut body: Body, up: f64) -> Body {
    let lift = m(up) as f32;
    for p in &mut body.positions {
        p[1] += lift;
    }
    for piece in &mut body.pieces {
        for p in piece {
            p[1] += lift;
        }
    }
    body
}

/// A raised hump across a lane, `width` along X and `length` along Z
/// (metres), its height over z by `rise(z)`, eased to nothing over its
/// last 0.3 m at each side. With yellow triangles on both slopes pointing
/// up them and a white dashed line along the crest.
fn hump(width: f64, length: f64, rise: impl Fn(f64) -> f64) -> Vec<Part> {
    let taper = 0.3;
    let height = |x: f64, z: f64| {
        let edge = ((width / 2.0 - x.abs()) / taper).clamp(0.0, 1.0);
        let ease = edge * edge * (3.0 - 2.0 * edge);
        rise(z) * ease - 0.005
    };
    let body = surface(48, 24, |u, v| {
        let (x, z) = ((v - 0.5) * width, (u - 0.5) * length);
        at(x, height(x, z), z)
    });
    // Collides as slabs across, each a convex piece from the ground to
    // its top.
    let mut body = body;
    let slabs = 12;
    for k in 0..slabs {
        let (z0, z1) = (
            -length / 2.0 + length * k as f64 / slabs as f64,
            -length / 2.0 + length * (k + 1) as f64 / slabs as f64,
        );
        let (h0, h1) = (rise(z0).max(0.0), rise(z1).max(0.0));
        let half = width / 2.0 - taper * 0.5;
        let corners: Vec<[f32; 3]> = [
            (-half, 0.0, z0),
            (half, 0.0, z0),
            (-half, 0.0, z1),
            (half, 0.0, z1),
            (-half, h0, z0),
            (half, h0, z0),
            (-half, h1, z1),
            (half, h1, z1),
        ]
        .iter()
        .map(|&(x, y, z)| {
            let p = at(x, y, z);
            [p.x as f32, p.y as f32, p.z as f32]
        })
        .collect();
        body.pieces.push(corners);
    }
    // Paint laid over the surface: a triangle's corners in plan, its
    // grid drawn up onto the hump.
    let draped = |corners: [(f64, f64); 3]| {
        surface(6, 6, |u, v| {
            // A triangle as a squashed square: v pulls toward the apex.
            let (a, b, c) = (corners[0], corners[1], corners[2]);
            let base = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
            let (x, z) = (base.0 + (c.0 - base.0) * v, base.1 + (c.1 - base.1) * v);
            at(x, height(x, z) + 0.004, z)
        })
    };
    let mut yellow = Body::default();
    for slope in [-1.0, 1.0] {
        // Triangles from the slope's foot pointing up it, toward the crest.
        let foot = slope * length * 0.46;
        let tip = slope * length * 0.22;
        for x in [-width * 0.25, width * 0.25] {
            let half = width * 0.075;
            let mut corners = [(x - half, foot), (x + half, foot), (x, tip)];
            if slope < 0.0 {
                corners.swap(0, 1);
            }
            shapes::add(&mut yellow, draped(corners));
        }
    }
    let mut white = Body::default();
    let dash = 0.3;
    let mut x = -width / 2.0 + taper + 0.1;
    while x + dash < width / 2.0 - taper {
        let (x0, x1) = (x, x + dash);
        shapes::add(
            &mut white,
            surface(1, 4, |u, v| {
                let (px, z) = (x0 + (x1 - x0) * v, (u - 0.5) * 0.1);
                at(px, height(px, z) + 0.004, z)
            }),
        );
        x += dash * 2.0;
    }
    let mut parts = Vec::new();
    put(
        &mut parts,
        Part::new("SpeedHumps", body, Material::Concrete, ASPHALT).colliding(),
    );
    put(
        &mut parts,
        Part::new("SpeedHumpPaint", yellow, Material::Plastic, TRAFFIC_YELLOW),
    );
    put(
        &mut parts,
        Part::new("SpeedHumpLines", white, Material::Plastic, PAINT_WHITE),
    );
    parts
}

/// A speed hump across a 3.6 m lane: 3.7 m along the way traffic drives
/// and 80 mm high in a parabola.
pub fn speed_hump() -> Fixture {
    let (length, rise) = (3.7, 0.08);
    fixture(hump(3.6, length, |z| {
        let t = 2.0 * z / length;
        rise * (1.0 - t * t)
    }))
}

/// A speed table across a 3.6 m lane: 6.7 m long, a 3.1 m flat top 80 mm
/// up between 1.8 m ramps, their ends eased.
pub fn speed_table() -> Fixture {
    let (length, ramp, rise) = (6.7, 1.8, 0.08);
    fixture(hump(3.6, length, |z| {
        let from_end = length / 2.0 - z.abs();
        let t = (from_end / ramp).clamp(0.0, 1.0);
        rise * t * t * (3.0 - 2.0 * t)
    }))
}

/// An overhead clearance bar across a 4 m drive: yellow steel posts with
/// black bands, a beam 3 m up and a board hung on chains, its foot at
/// 2.1 m, reading CLEARANCE 2.1 M.
pub fn clearance_bar() -> Fixture {
    let mut parts = Vec::new();
    let (span, top, board_low) = (4.0, 3.0, 2.1);
    let post = 0.1;
    let mut steel = Body::default();
    let mut black = Body::default();
    let mut plates = Body::default();
    let mut bolts = Body::default();
    for x in [-span / 2.0, span / 2.0] {
        shapes::add(
            &mut steel,
            mbox(
                [x - post / 2.0, 0.015, -post / 2.0],
                [x + post / 2.0, top + 0.12, post / 2.0],
                0.006,
                true,
            ),
        );
        base_plate(x, 0.0, 0.3, &mut plates, &mut bolts);
        for k in 0..3 {
            let y = 0.2 + k as f64 * 0.3;
            shapes::add(
                &mut black,
                mbox(
                    [x - post / 2.0 - 0.001, y, -post / 2.0 - 0.001],
                    [x + post / 2.0 + 0.001, y + 0.15, post / 2.0 + 0.001],
                    0.0,
                    false,
                ),
            );
        }
    }
    shapes::add(
        &mut steel,
        mbox(
            [-span / 2.0 - post / 2.0, top, -0.05],
            [span / 2.0 + post / 2.0, top + 0.12, 0.05],
            0.006,
            true,
        ),
    );
    // The board, hung on two chains of links.
    let (bw, bh) = (2.6, 0.3);
    shapes::add(
        &mut steel,
        mbox(
            [-bw / 2.0, board_low, -0.02],
            [bw / 2.0, board_low + bh, 0.02],
            0.006,
            true,
        ),
    );
    let mut chains = Body::default();
    for x in [-bw / 2.0 + 0.2, bw / 2.0 - 0.2] {
        let mut y = board_low + bh;
        let mut turn = false;
        while y < top {
            let link = 0.05;
            let points = [at(x, y, 0.0), at(x, y + link, 0.0)];
            let body = tube(&points, m(if turn { 0.006 } else { 0.008 }), 6);
            shapes::add(&mut chains, body);
            y += link * 0.8;
            turn = !turn;
        }
    }
    for (z, toward) in [(-0.02, -1.0), (0.02, 1.0)] {
        let height = 0.14;
        let text = "CLEARANCE 2.1 M";
        let length = text_length(text) * height;
        let right = DVec3::X * toward;
        let start = -right.x * length / 2.0;
        shapes::add(
            &mut black,
            letters(
                text,
                m(height),
                at(start, board_low + (bh - height) / 2.0, z),
                right,
                DVec3::Y,
                m(0.0015),
            ),
        );
    }
    put(
        &mut parts,
        Part::new("ClearanceBars", steel, Material::Plastic, SAFETY_YELLOW).colliding(),
    );
    put(
        &mut parts,
        Part::new("ClearanceBarBands", black, Material::Plastic, BLACK),
    );
    put(
        &mut parts,
        Part::new(
            "ClearanceBarPlates",
            plates,
            Material::Plastic,
            SAFETY_YELLOW,
        ),
    );
    put(
        &mut parts,
        Part::new("ClearanceBarBolts", bolts, Material::Metal, GALVANIZED),
    );
    put(
        &mut parts,
        Part::new("ClearanceBarChains", chains, Material::Metal, GALVANIZED),
    );
    fixture(parts)
}

/// A pipe guard: a 168 mm steel pipe in safety yellow, 1.07 m above the
/// ground and 0.9 m set in it, filled and domed with concrete, with two
/// white reflective bands near its top.
pub fn pipe_guard() -> Fixture {
    let mut parts = Vec::new();
    let (r, up, down) = (0.084, 1.07, 0.9);
    put(
        &mut parts,
        Part::new(
            "PipeGuards",
            lathe(
                at(0.0, -down, 0.0),
                DVec3::Y,
                &[
                    (0.0, m(r)),
                    (m(down + up), m(r)),
                    (m(down + up + 0.03), m(r * 0.75)),
                    (m(down + up + 0.05), m(0.0)),
                ],
                20,
                true,
            ),
            Material::Plastic,
            SAFETY_YELLOW,
        )
        .colliding(),
    );
    let mut bands = Body::default();
    for y in [up - 0.2, up - 0.36] {
        shapes::add(
            &mut bands,
            lathe(
                at(0.0, y, 0.0),
                DVec3::Y,
                &[(0.0, m(r + 0.002)), (m(0.08), m(r + 0.002))],
                20,
                false,
            ),
        );
    }
    put(
        &mut parts,
        Part::new(
            "PipeGuardBands",
            bands,
            Material::SmoothPlastic,
            PAINT_WHITE,
        ),
    );
    fixture(parts)
}
