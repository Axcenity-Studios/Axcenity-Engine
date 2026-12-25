//! The small hardware along a curb, at its real size: an inverted-U bike
//! rack, single and double parking meters, a removable bollard in its
//! ground sleeve, a rural mailbox on its post, and a newspaper box (on
//! its own and three in a row). In the kit's own space (Y up, the front,
//! the side a person uses, toward -Z, origin at the middle of the foot on
//! the ground). Nothing carries a maker's or a paper's name: the meters'
//! and boxes' panels are plain.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::shapes::{self, lathe, mbox, tube};
use super::{Fixture, Part, m, put};

/// Hot-dip galvanized tube, and the darker grey of a painted meter.
const GALVANIZED: Color3 = Color3::new(0.62, 0.64, 0.64);
const METER_GREY: Color3 = Color3::new(0.5, 0.53, 0.55);
const METER_BLUE: Color3 = Color3::new(0.2, 0.33, 0.55);
/// A meter's display glass, its keys and its slots.
const GLASS: Color3 = Color3::new(0.06, 0.09, 0.1);
const SCREEN: Color3 = Color3::new(0.42, 0.48, 0.42);
const KEY_BLUE: Color3 = Color3::new(0.16, 0.36, 0.7);
const SLOT: Color3 = Color3::new(0.02, 0.02, 0.02);
const STICKER: Color3 = Color3::new(0.86, 0.86, 0.82);
const PRINT: Color3 = Color3::new(0.3, 0.3, 0.3);
/// Safety yellow on steel, and black.
const SAFETY_YELLOW: Color3 = Color3::new(0.93, 0.74, 0.08);
const BLACK: Color3 = Color3::new(0.04, 0.04, 0.04);
/// A mailbox's black enamel, its red flag and its weathered post.
const MAILBOX_BLACK: Color3 = Color3::new(0.07, 0.07, 0.075);
const FLAG_RED: Color3 = Color3::new(0.72, 0.07, 0.05);
const WEATHERED_WOOD: Color3 = Color3::new(0.58, 0.5, 0.4);
/// Newspaper boxes' powder coats.
const BOX_BLUE: Color3 = Color3::new(0.1, 0.27, 0.6);
const BOX_RED: Color3 = Color3::new(0.66, 0.1, 0.09);
const BOX_YELLOW: Color3 = Color3::new(0.88, 0.68, 0.1);
/// Stainless steel trim.
const STEEL: Color3 = Color3::new(0.7, 0.71, 0.72);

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

/// A box from `a` to `b` (opposite corners, metres) that collides:
/// [`mbox`] with its convex piece.
fn solid(a: [f64; 3], b: [f64; 3], bevel: f64) -> Body {
    mbox(a, b, bevel, true)
}

/// A flat disc facing `toward` (unit), centred at `centre` (metres),
/// `radius` and `thick` metres.
fn disc(centre: [f64; 3], toward: DVec3, radius: f64, thick: f64, sides: usize) -> Body {
    lathe(
        DVec3::from(centre) / 0.35,
        toward,
        &[(0.0, m(radius)), (m(thick), m(radius))],
        sides,
        false,
    )
}

/// `outline` (x, y in metres, anticlockwise seen from +Z) run from `z0`
/// to `z1` metres along Z, capped at both ends. Its sides' normals are
/// smooth where the outline turns by less than 30 degrees (a curved
/// top), hard at sharper corners. `collides`: one convex piece (the
/// outline must be convex for that).
fn extrude(outline: &[DVec2], z0: f64, z1: f64, collides: bool) -> Body {
    let mut body = Body::default();
    let n = outline.len();
    if n < 3 {
        return body;
    }
    let point = |p: DVec2, z: f64| DVec3::new(p.x, p.y, z) / 0.35;
    let push = |body: &mut Body, p: DVec3, normal: DVec3, uv: [f64; 2]| {
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push([uv[0] as f32, uv[1] as f32]);
    };
    // Each edge's outward normal (the outline runs anticlockwise).
    let edge_normal = |k: usize| {
        let d = outline[(k + 1) % n] - outline[k];
        DVec2::new(d.y, -d.x).normalize_or_zero()
    };
    let mut walked = 0.0;
    for k in 0..n {
        let (a, b) = (outline[k], outline[(k + 1) % n]);
        let normal = edge_normal(k);
        // Smooth into a neighbouring edge that turns only a little.
        let blend = |other: DVec2| {
            if other.dot(normal) > 0.866 {
                (normal + other).normalize_or_zero()
            } else {
                normal
            }
        };
        let (na, nb) = (
            blend(edge_normal((k + n - 1) % n)),
            blend(edge_normal((k + 1) % n)),
        );
        let start = body.positions.len() as u32;
        let length = a.distance(b);
        for (p, nn, u) in [(a, na, walked), (b, nb, walked + length)] {
            let normal = DVec3::new(nn.x, nn.y, 0.0);
            push(&mut body, point(p, z0), normal, [u / 1.4, 0.0]);
            push(&mut body, point(p, z1), normal, [u / 1.4, (z1 - z0) / 1.4]);
        }
        walked += length;
        // a0 a1 (along z) then b0 b1: outward faces wound anticlockwise.
        let (a0, a1, b0, b1) = (start, start + 1, start + 2, start + 3);
        body.indices.extend([a0, b0, b1, a0, b1, a1]);
    }
    let centre = outline.iter().copied().sum::<DVec2>() / n as f64;
    for (z, facing) in [(z0, -1.0), (z1, 1.0)] {
        let normal = DVec3::new(0.0, 0.0, facing);
        let middle = body.positions.len() as u32;
        push(
            &mut body,
            point(centre, z),
            normal,
            [centre.x / 1.4, centre.y / 1.4],
        );
        for p in outline {
            push(&mut body, point(*p, z), normal, [p.x / 1.4, p.y / 1.4]);
        }
        for k in 0..n as u32 {
            let (a, b) = (middle + 1 + k, middle + 1 + (k + 1) % n as u32);
            // The outline runs anticlockwise seen from +Z.
            if facing > 0.0 {
                body.indices.extend([middle, a, b]);
            } else {
                body.indices.extend([middle, b, a]);
            }
        }
    }
    if collides {
        body.pieces.push(
            outline
                .iter()
                .flat_map(|&p| [point(p, z0), point(p, z1)])
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect(),
        );
    }
    body
}

/// A convex piece round a tube of `radius` (metres) from `a` to `b`
/// (units): the box that holds it.
fn tube_piece(a: DVec3, b: DVec3, radius: f64) -> Vec<[f32; 3]> {
    let r = DVec3::splat(m(radius));
    let (lo, hi) = (a.min(b) - r, a.max(b) + r);
    let mut corners = Vec::new();
    for x in [lo.x, hi.x] {
        for y in [lo.y, hi.y] {
            for z in [lo.z, hi.z] {
                corners.push([x as f32, y as f32, z as f32]);
            }
        }
    }
    corners
}

/// An inverted-U bike rack: one 60 mm galvanized pipe bent into a U
/// 0.9 m tall and 0.75 m wide with 150 mm bends, on two round surface
/// flanges with three anchor bolts each. Two bikes lean on it, one each
/// side.
pub fn bike_rack() -> Fixture {
    let mut parts = Vec::new();
    let (r, half, tall, bend) = (0.0302, 0.375, 0.9, 0.15);
    let mut path = vec![at(-half, 0.012, 0.0), at(-half, tall - bend, 0.0)];
    for k in 1..=8 {
        let a = std::f64::consts::FRAC_PI_2 * k as f64 / 8.0;
        path.push(at(
            -half + bend - bend * a.cos(),
            tall - bend + bend * a.sin(),
            0.0,
        ));
    }
    for k in 0..8 {
        let a = std::f64::consts::FRAC_PI_2 * k as f64 / 8.0;
        path.push(at(
            half - bend + bend * a.sin(),
            tall - bend + bend * a.cos(),
            0.0,
        ));
    }
    path.extend([at(half, tall - bend, 0.0), at(half, 0.012, 0.0)]);
    let mut pipe = tube(&path, m(r), 16);
    for (a, b) in [
        (at(-half, 0.0, 0.0), at(-half, tall, 0.0)),
        (at(half, 0.0, 0.0), at(half, tall, 0.0)),
        (at(-half, tall - r, 0.0), at(half, tall - r, 0.0)),
    ] {
        pipe.pieces.push(tube_piece(a, b, r));
    }
    put(
        &mut parts,
        Part::new("BikeRackPipe", pipe, Material::Metal, GALVANIZED).colliding(),
    );
    let mut flanges = Body::default();
    let mut bolts = Body::default();
    for x in [-half, half] {
        shapes::add(
            &mut flanges,
            lathe(
                at(x, 0.0, 0.0),
                DVec3::Y,
                &[(0.0, m(0.075)), (m(0.01), m(0.075)), (m(0.014), m(0.045))],
                24,
                false,
            ),
        );
        for k in 0..3 {
            let a = std::f64::consts::TAU * (k as f64 + 0.25) / 3.0;
            shapes::add(
                &mut bolts,
                lathe(
                    at(x + 0.055 * a.cos(), 0.01, 0.055 * a.sin()),
                    DVec3::Y,
                    &[(0.0, m(0.011)), (m(0.009), m(0.009)), (m(0.012), m(0.004))],
                    6,
                    false,
                ),
            );
        }
    }
    put(
        &mut parts,
        Part::new("BikeRackFlanges", flanges, Material::Metal, GALVANIZED),
    );
    put(
        &mut parts,
        Part::new("BikeRackBolts", bolts, Material::Metal, STEEL),
    );
    fixture(parts)
}

/// One single-space meter's head with its middle at `x` (metres), its
/// foot on the post's top at `base`: a round coin vault at the bottom
/// with its door and lock, the mechanism above it with a coin slot, a
/// card slot and a keypad, under a domed hood with the display behind
/// its glass. 0.21 m wide, 0.47 m tall and 0.17 m deep.
fn meter_head(parts: &mut Vec<Part>, x: f64, base: f64, color: Color3) {
    let (vault_r, depth) = (0.105, 0.17);
    let front = -depth / 2.0;
    let vault_y = base + vault_r;
    let mut shell = Body::default();
    // The vault: a short round drum, its axis front to back.
    shapes::add(
        &mut shell,
        lathe(
            at(x, vault_y, front),
            DVec3::Z,
            &[
                (0.0, m(vault_r - 0.008)),
                (m(0.008), m(vault_r)),
                (m(depth - 0.008), m(vault_r)),
                (m(depth), m(vault_r - 0.008)),
            ],
            28,
            true,
        ),
    );
    // The neck down to the post.
    shapes::add(
        &mut shell,
        lathe(
            at(x, base - 0.04, 0.0),
            DVec3::Y,
            &[(0.0, m(0.04)), (m(0.05), m(0.045))],
            16,
            false,
        ),
    );
    // The mechanism's case, narrowing a little up to the hood.
    let (case_low, case_high) = (vault_y + 0.04, vault_y + 0.27);
    shapes::add(
        &mut shell,
        extrude(
            &[
                DVec2::new(x - 0.088, case_low),
                DVec2::new(x + 0.088, case_low),
                DVec2::new(x + 0.082, case_high),
                DVec2::new(x - 0.082, case_high),
            ],
            front + 0.012,
            -front - 0.012,
            true,
        ),
    );
    // The hood: half a drum over the case.
    let hood: Vec<DVec2> = (0..=14)
        .map(|k| {
            let a = std::f64::consts::PI * k as f64 / 14.0;
            DVec2::new(x + 0.086 * a.cos(), case_high - 0.01 + 0.07 * a.sin())
        })
        .collect();
    shapes::add(
        &mut shell,
        extrude(&hood, front + 0.006, -front - 0.006, true),
    );
    put(
        parts,
        Part::new("MeterHeads", shell, Material::Plastic, color).colliding(),
    );
    // The display behind its glass, set into the hood's front.
    let face = front + 0.004;
    let mut glass = Body::default();
    shapes::add(
        &mut glass,
        mbox(
            [x - 0.062, case_high - 0.005, face - 0.003],
            [x + 0.062, case_high + 0.052, face],
            0.002,
            false,
        ),
    );
    put(
        parts,
        Part::new("MeterGlass", glass, Material::Glass, GLASS),
    );
    let mut screen = Body::default();
    shapes::add(
        &mut screen,
        mbox(
            [x - 0.04, case_high + 0.008, face - 0.004],
            [x + 0.04, case_high + 0.038, face - 0.003],
            0.0,
            false,
        ),
    );
    put(
        parts,
        Part::new("MeterScreens", screen, Material::SmoothPlastic, SCREEN),
    );
    // The case's front: a coin slot in a raised bezel, a card slot, the
    // keypad and the instructions sticker.
    let case_face = front + 0.012;
    let mut bezels = Body::default();
    shapes::add(
        &mut bezels,
        mbox(
            [x - 0.05, case_high - 0.075, case_face - 0.012],
            [x - 0.005, case_high - 0.02, case_face],
            0.004,
            false,
        ),
    );
    shapes::add(
        &mut bezels,
        mbox(
            [x + 0.012, case_high - 0.07, case_face - 0.008],
            [x + 0.07, case_high - 0.05, case_face],
            0.003,
            false,
        ),
    );
    put(
        parts,
        Part::new("MeterBezels", bezels, Material::Metal, STEEL),
    );
    let mut slots = Body::default();
    shapes::add(
        &mut slots,
        mbox(
            [x - 0.031, case_high - 0.068, case_face - 0.0125],
            [x - 0.024, case_high - 0.027, case_face - 0.011],
            0.0,
            false,
        ),
    );
    shapes::add(
        &mut slots,
        mbox(
            [x + 0.018, case_high - 0.062, case_face - 0.0085],
            [x + 0.064, case_high - 0.058, case_face - 0.0075],
            0.0,
            false,
        ),
    );
    // The vault door's keyhole.
    shapes::add(
        &mut slots,
        disc([x, vault_y, front - 0.0045], DVec3::NEG_Z, 0.011, 0.001, 12),
    );
    put(
        parts,
        Part::new("MeterSlots", slots, Material::SmoothPlastic, SLOT),
    );
    let mut keys = Body::default();
    shapes::add(
        &mut keys,
        mbox(
            [x - 0.05, case_low + 0.03, case_face - 0.004],
            [x + 0.012, case_low + 0.105, case_face],
            0.002,
            false,
        ),
    );
    put(
        parts,
        Part::new("MeterKeypads", keys, Material::SmoothPlastic, KEY_BLUE),
    );
    let mut buttons = Body::default();
    for (bx, by) in [
        (-0.035, 0.085),
        (-0.006, 0.085),
        (-0.035, 0.05),
        (-0.006, 0.05),
    ] {
        shapes::add(
            &mut buttons,
            mbox(
                [x + bx - 0.01, case_low + by - 0.01, case_face - 0.008],
                [x + bx + 0.01, case_low + by + 0.01, case_face - 0.004],
                0.002,
                false,
            ),
        );
    }
    put(
        parts,
        Part::new("MeterButtons", buttons, Material::SmoothPlastic, STEEL),
    );
    let mut stickers = Body::default();
    shapes::add(
        &mut stickers,
        mbox(
            [x + 0.022, case_low + 0.02, case_face - 0.001],
            [x + 0.075, case_low + 0.15, case_face],
            0.0,
            false,
        ),
    );
    put(
        parts,
        Part::new("MeterStickers", stickers, Material::SmoothPlastic, STICKER),
    );
    // The vault's door: a round plate proud of the drum with a rim.
    let mut door = Body::default();
    shapes::add(
        &mut door,
        lathe(
            at(x, vault_y, front),
            DVec3::NEG_Z,
            &[(0.0, m(0.088)), (m(0.003), m(0.088)), (m(0.004), m(0.082))],
            28,
            false,
        ),
    );
    put(
        parts,
        Part::new("MeterVaultDoors", door, Material::Plastic, color),
    );
}

/// A meter's post: a 60 mm galvanized pipe 1.0 m out of the ground with a
/// collar where it goes in.
fn meter_post(parts: &mut Vec<Part>, top: f64) {
    let mut post = lathe(
        at(0.0, 0.0, 0.0),
        DVec3::Y,
        &[(0.0, m(0.0302)), (m(top), m(0.0302))],
        16,
        true,
    );
    shapes::add(
        &mut post,
        lathe(
            at(0.0, 0.0, 0.0),
            DVec3::Y,
            &[(0.0, m(0.05)), (m(0.02), m(0.05)), (m(0.03), m(0.033))],
            16,
            false,
        ),
    );
    put(
        parts,
        Part::new("MeterPosts", post, Material::Metal, GALVANIZED).colliding(),
    );
}

/// A single-space parking meter: a grey head on a 60 mm post, its
/// display 1.4 m up.
pub fn parking_meter() -> Fixture {
    let mut parts = Vec::new();
    meter_post(&mut parts, 1.0);
    meter_head(&mut parts, 0.0, 1.04, METER_GREY);
    fixture(parts)
}

/// Two meters for two spaces on one post, their heads side by side on a
/// yoke: blue, as many cities paint them.
pub fn double_parking_meter() -> Fixture {
    let mut parts = Vec::new();
    meter_post(&mut parts, 0.96);
    let mut yoke = Body::default();
    shapes::add(
        &mut yoke,
        solid([-0.15, 0.96, -0.03], [0.15, 1.0, 0.03], 0.006),
    );
    put(
        &mut parts,
        Part::new("MeterPosts", yoke, Material::Metal, GALVANIZED).colliding(),
    );
    for x in [-0.11, 0.11] {
        meter_head(&mut parts, x, 1.04, METER_BLUE);
    }
    fixture(parts)
}

/// A removable bollard: a 114 mm steel pipe in safety yellow, 0.9 m tall
/// with a domed cap, two reflective bands and a lifting handle, standing
/// in a sleeve set flush in the ground, its square frame and hinged lid
/// (open, laid back) round it and a padlock through the hasp at its foot.
pub fn removable_bollard() -> Fixture {
    let mut parts = Vec::new();
    let (r, tall) = (0.057, 0.9);
    let mut pipe = lathe(
        at(0.0, 0.0, 0.0),
        DVec3::Y,
        &[
            (0.0, m(r)),
            (m(tall - 0.02), m(r)),
            (m(tall), m(r * 0.8)),
            (m(tall + 0.018), m(0.0)),
        ],
        24,
        true,
    );
    // The lifting handle: a loop of 12 mm bar on the cap.
    let handle: Vec<DVec3> = (0..=10)
        .map(|k| {
            let a = std::f64::consts::PI * k as f64 / 10.0;
            at(0.035 * a.cos(), tall + 0.012 + 0.04 * a.sin(), 0.0)
        })
        .collect();
    shapes::add(&mut pipe, tube(&handle, m(0.006), 8));
    put(
        &mut parts,
        Part::new("BollardPipes", pipe, Material::Plastic, SAFETY_YELLOW).colliding(),
    );
    let mut bands = Body::default();
    for y in [tall - 0.16, tall - 0.3] {
        shapes::add(
            &mut bands,
            lathe(
                at(0.0, y, 0.0),
                DVec3::Y,
                &[(0.0, m(r + 0.0015)), (m(0.075), m(r + 0.0015))],
                24,
                false,
            ),
        );
    }
    put(
        &mut parts,
        Part::new("BollardBands", bands, Material::SmoothPlastic, STICKER),
    );
    // The sleeve's frame, flush with the ground, and the lid laid back on
    // its hinge behind it.
    let mut frame = Body::default();
    let (outer, inner) = (0.11, 0.065);
    for (a, b) in [
        ([-outer, 0.0, -outer], [outer, 0.006, -inner]),
        ([-outer, 0.0, inner], [outer, 0.006, outer]),
        ([-outer, 0.0, -inner], [-inner, 0.006, inner]),
        ([inner, 0.0, -inner], [outer, 0.006, inner]),
    ] {
        shapes::add(&mut frame, mbox(a, b, 0.002, false));
    }
    shapes::add(
        &mut frame,
        solid([-0.095, 0.0, outer], [0.095, 0.008, outer + 0.19], 0.003),
    );
    // The hinge's knuckle between them.
    shapes::add(
        &mut frame,
        lathe(
            at(-0.06, 0.008, outer + 0.004),
            DVec3::X,
            &[(0.0, m(0.008)), (m(0.12), m(0.008))],
            10,
            false,
        ),
    );
    // The hasp: a steel tab off the pipe's foot.
    shapes::add(
        &mut frame,
        mbox(
            [-0.01, 0.006, -r - 0.035],
            [0.01, 0.07, -r + 0.004],
            0.002,
            false,
        ),
    );
    put(
        &mut parts,
        Part::new("BollardSleeves", frame, Material::Metal, STEEL),
    );
    // The padlock through the hasp's hole.
    let mut lock = Body::default();
    shapes::add(
        &mut lock,
        mbox(
            [-0.022, 0.012, -r - 0.05],
            [0.022, 0.05, -r - 0.03],
            0.004,
            false,
        ),
    );
    let shackle: Vec<DVec3> = (0..=8)
        .map(|k| {
            let a = std::f64::consts::PI * k as f64 / 8.0;
            at(0.014 * a.cos(), 0.05 + 0.018 * a.sin(), -r - 0.04)
        })
        .collect();
    shapes::add(&mut lock, tube(&shackle, m(0.003), 6));
    put(
        &mut parts,
        Part::new("BollardLocks", lock, Material::Metal, BLACK),
    );
    fixture(parts)
}

/// A rural mailbox: a black steel box of the postal service's standard
/// size (165 mm wide, 222 mm tall and 483 mm long, round over the top),
/// its door to the road at -Z with a latch tab, a red flag on its right
/// side (down), on a board on a weathered 4x4 post with its bottom at
/// 1.07 m.
pub fn rural_mailbox() -> Fixture {
    let mut parts = Vec::new();
    let (half, wall, long) = (0.0825, 0.14, 0.483);
    let bottom = 1.07;
    let (front, back) = (-0.32, -0.32 + long);
    let outline = |grow: f64| -> Vec<DVec2> {
        let mut o = vec![
            DVec2::new(-half - grow, bottom - grow),
            DVec2::new(half + grow, bottom - grow),
        ];
        for k in 0..=12 {
            let a = std::f64::consts::PI * k as f64 / 12.0;
            o.push(DVec2::new(
                (half + grow) * a.cos(),
                bottom + wall + (half + grow) * a.sin(),
            ));
        }
        o
    };
    let mut boxes = extrude(&outline(0.0), front + 0.008, back, true);
    // The door: the same outline a little larger, with its pull tab.
    shapes::add(
        &mut boxes,
        extrude(&outline(0.003), front, front + 0.008, false),
    );
    shapes::add(
        &mut boxes,
        mbox(
            [-0.012, bottom + wall + half - 0.002, front - 0.012],
            [0.012, bottom + wall + half + 0.02, front + 0.002],
            0.002,
            false,
        ),
    );
    put(
        &mut parts,
        Part::new("MailboxBoxes", boxes, Material::Plastic, MAILBOX_BLACK).colliding(),
    );
    // The flag, down along the box's right side, on its pivot.
    let mut flag = Body::default();
    let side = half + 0.006;
    shapes::add(
        &mut flag,
        mbox(
            [side, bottom + 0.07, back - 0.2],
            [side + 0.004, bottom + 0.09, back - 0.07],
            0.001,
            false,
        ),
    );
    shapes::add(
        &mut flag,
        mbox(
            [side, bottom + 0.05, back - 0.33],
            [side + 0.004, bottom + 0.13, back - 0.2],
            0.002,
            false,
        ),
    );
    shapes::add(
        &mut flag,
        disc(
            [side - 0.004, bottom + 0.08, back - 0.07],
            DVec3::X,
            0.012,
            0.006,
            10,
        ),
    );
    put(
        &mut parts,
        Part::new("MailboxFlags", flag, Material::Plastic, FLAG_RED),
    );
    // The board under it and the post.
    let mut wood = Body::default();
    shapes::add(
        &mut wood,
        solid(
            [-0.07, bottom - 0.038, front + 0.02],
            [0.07, bottom, back - 0.01],
            0.004,
        ),
    );
    shapes::add(
        &mut wood,
        solid(
            [-0.0445, -0.0, -0.0445],
            [0.0445, bottom - 0.038, 0.0445],
            0.005,
        ),
    );
    put(
        &mut parts,
        Part::new("MailboxPosts", wood, Material::Wood, WEATHERED_WOOD).colliding(),
    );
    fixture(parts)
}

/// One newspaper box with its middle at `x` (metres): a powder-coated
/// steel case 0.5 m wide, 0.42 m deep and 0.95 m tall on a plinth, its
/// door's window showing the paper, a pull bar, a blank panel below and
/// the coin mechanism on top with its price card, slot and return
/// button, 1.2 m up in all.
fn news_box(parts: &mut Vec<Part>, x: f64, color: Color3) {
    let (half, front, back) = (0.25, -0.21, 0.21);
    let mut case = Body::default();
    // The plinth, set in a little, and the case.
    shapes::add(
        &mut case,
        solid(
            [x - half + 0.03, 0.0, front + 0.04],
            [x + half - 0.03, 0.08, back - 0.02],
            0.004,
        ),
    );
    shapes::add(
        &mut case,
        solid([x - half, 0.08, front], [x + half, 0.95, back], 0.008),
    );
    // The door, proud of the front over the upper half.
    shapes::add(
        &mut case,
        mbox(
            [x - half + 0.02, 0.5, front - 0.012],
            [x + half - 0.02, 0.93, front],
            0.004,
            false,
        ),
    );
    // The hood over the coin mechanism.
    shapes::add(
        &mut case,
        solid(
            [x - 0.11, 0.95, front + 0.01],
            [x + 0.11, 1.2, back - 0.17],
            0.01,
        ),
    );
    put(
        parts,
        Part::new("NewsBoxCases", case, Material::Plastic, color).colliding(),
    );
    // The window and the paper behind it.
    let mut glass = Body::default();
    shapes::add(
        &mut glass,
        mbox(
            [x - half + 0.06, 0.58, front - 0.017],
            [x + half - 0.06, 0.88, front - 0.0155],
            0.0,
            false,
        ),
    );
    put(
        parts,
        Part::new("NewsBoxWindows", glass, Material::Glass, GLASS),
    );
    let mut paper = Body::default();
    shapes::add(
        &mut paper,
        mbox(
            [x - half + 0.08, 0.6, front - 0.0135],
            [x + half - 0.08, 0.86, front - 0.0125],
            0.0,
            false,
        ),
    );
    put(
        parts,
        Part::new("NewsBoxPapers", paper, Material::SmoothPlastic, STICKER),
    );
    // The front page seen through the glass: a headline and columns of
    // grey print, no paper's name.
    let mut print = Body::default();
    let (left, right) = (x - half + 0.095, x + half - 0.095);
    let mut lines = vec![(left, right, 0.8, 0.835)];
    for column in 0..3 {
        let w = (right - left - 0.02) / 3.0;
        let c0 = left + column as f64 * (w + 0.01);
        for row in 0..7 {
            let y = 0.775 - row as f64 * 0.022;
            lines.push((c0, c0 + w, y - 0.009, y));
        }
    }
    for (x0, x1, y0, y1) in lines {
        shapes::add(
            &mut print,
            mbox(
                [x0, y0, front - 0.0137],
                [x1, y1, front - 0.0135],
                0.0,
                false,
            ),
        );
    }
    put(
        parts,
        Part::new("NewsBoxPrint", print, Material::SmoothPlastic, PRINT),
    );
    // Its trim: the pull bar under the window, the blank card panel on
    // the case below, the coin slot's plate and return button.
    let mut trim = Body::default();
    shapes::add(
        &mut trim,
        mbox(
            [x - 0.16, 0.52, front - 0.035],
            [x + 0.16, 0.545, front - 0.012],
            0.006,
            false,
        ),
    );
    for bx in [-0.15, 0.15] {
        shapes::add(
            &mut trim,
            mbox(
                [x + bx - 0.01, 0.52, front - 0.035],
                [x + bx + 0.01, 0.545, front - 0.002],
                0.003,
                false,
            ),
        );
    }
    // The coin slot's bezel.
    shapes::add(
        &mut trim,
        mbox(
            [x + 0.03, 1.02, front + 0.002],
            [x + 0.075, 1.09, front + 0.01],
            0.003,
            false,
        ),
    );
    put(
        parts,
        Part::new("NewsBoxTrim", trim, Material::Metal, STEEL),
    );
    let mut panel = Body::default();
    shapes::add(
        &mut panel,
        mbox(
            [x - half + 0.06, 0.18, front - 0.003],
            [x + half - 0.06, 0.4, front],
            0.002,
            false,
        ),
    );
    shapes::add(
        &mut panel,
        mbox(
            [x - 0.08, 1.12, front + 0.0085],
            [x + 0.08, 1.18, front + 0.0098],
            0.0,
            false,
        ),
    );
    put(
        parts,
        Part::new("NewsBoxPanels", panel, Material::SmoothPlastic, STICKER),
    );
    let mut slot = Body::default();
    shapes::add(
        &mut slot,
        mbox(
            [x + 0.049, 1.035, front + 0.0015],
            [x + 0.056, 1.075, front + 0.0025],
            0.0,
            false,
        ),
    );
    shapes::add(
        &mut slot,
        disc(
            [x - 0.05, 1.055, front + 0.01],
            DVec3::NEG_Z,
            0.012,
            0.003,
            10,
        ),
    );
    put(
        parts,
        Part::new("NewsBoxSlots", slot, Material::SmoothPlastic, SLOT),
    );
}

/// A newspaper box on its own, blue.
pub fn newspaper_box() -> Fixture {
    let mut parts = Vec::new();
    news_box(&mut parts, 0.0, BOX_BLUE);
    fixture(parts)
}

/// Three newspaper boxes side by side, red, blue and yellow, as they
/// stand at a corner.
pub fn newspaper_boxes() -> Fixture {
    let mut parts = Vec::new();
    for (x, color) in [(-0.53, BOX_RED), (0.0, BOX_BLUE), (0.53, BOX_YELLOW)] {
        news_box(&mut parts, x, color);
    }
    fixture(parts)
}
