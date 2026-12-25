//! The small hardware along a curb, at its real size: an inverted-U bike
//! rack, single and double parking meters, a removable bollard in its
//! ground sleeve, a rural mailbox on its post, and a newspaper box (on
//! its own and three in a row). In the kit's own space (Y up, the front,
//! the side a person uses, toward -Z, origin at the middle of the foot on
//! the ground). Nothing carries a maker's or a paper's name: the meters'
//! cards and the boxes' panels are plain or made up. Each is lightly
//! worn: paint chipped at its edges, grime splashed up its foot (thin
//! sheets just proud of a face, ragged at the top), so a street of them
//! doesn't look new out of the box.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::shapes::{self, lathe, mbox, tube};
use super::stencil::{letters, text_length};
use super::{Fixture, Part, m, put};

/// Hot-dip galvanized tube, and the darker grey of a painted meter.
const GALVANIZED: Color3 = Color3::new(0.62, 0.64, 0.64);
const METER_GREY: Color3 = Color3::new(0.5, 0.53, 0.55);
const METER_BLUE: Color3 = Color3::new(0.2, 0.33, 0.55);
/// A meter's display glass, its keys and its slots.
const GLASS: Color3 = Color3::new(0.06, 0.09, 0.1);
const SCREEN: Color3 = Color3::new(0.42, 0.48, 0.42);
const SLOT: Color3 = Color3::new(0.02, 0.02, 0.02);
const STICKER: Color3 = Color3::new(0.86, 0.86, 0.82);
const PRINT: Color3 = Color3::new(0.3, 0.3, 0.3);
/// Safety yellow on steel, and black.
const SAFETY_YELLOW: Color3 = Color3::new(0.93, 0.74, 0.08);
const BLACK: Color3 = Color3::new(0.04, 0.04, 0.04);
/// A mailbox's black enamel, its red flag and its weathered post.
const MAILBOX_BLACK: Color3 = Color3::new(0.1, 0.1, 0.105);
const FLAG_RED: Color3 = Color3::new(0.72, 0.07, 0.05);
const WEATHERED_WOOD: Color3 = Color3::new(0.58, 0.5, 0.4);
/// Newspaper boxes' powder coats.
const BOX_BLUE: Color3 = Color3::new(0.1, 0.27, 0.6);
const BOX_RED: Color3 = Color3::new(0.66, 0.1, 0.09);
const BOX_YELLOW: Color3 = Color3::new(0.88, 0.68, 0.1);
/// Road dirt on bare galvanized steel.
const DIRT: Color3 = Color3::new(0.33, 0.32, 0.3);
/// Paint chipped off to the grey primer and steel under it.
const CHIPPED: Color3 = Color3::new(0.52, 0.52, 0.5);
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
/// to `z1` metres along Z, capped at both ends: [`loft`] between two
/// copies of it.
fn extrude(outline: &[DVec2], z0: f64, z1: f64, collides: bool) -> Body {
    let mut body = loft(&[(outline.to_vec(), z0), (outline.to_vec(), z1)]);
    if collides {
        body.pieces.push(
            outline
                .iter()
                .flat_map(|&p| [DVec3::new(p.x, p.y, z0), DVec3::new(p.x, p.y, z1)])
                .map(|p| (p / 0.35).as_vec3().to_array())
                .collect(),
        );
    }
    body
}

/// [`extrude`] with its front and back edges chamfered `bevel` metres:
/// the outline grown from a copy `bevel` smaller at each face, as a
/// pressed or cast shell's edges are rounded off. `small` is that copy.
fn bevelled(outline: &[DVec2], small: &[DVec2], z0: f64, z1: f64, bevel: f64) -> Body {
    loft(&[
        (small.to_vec(), z0),
        (outline.to_vec(), z0 + bevel),
        (outline.to_vec(), z1 - bevel),
        (small.to_vec(), z1),
    ])
}

/// A solid through `rings` of outlines (each the same number of corners,
/// x and y in metres, anticlockwise seen from +Z) at rising z, capped at
/// the first and the last. Between two copies of one outline the sides
/// are smooth where the outline turns by less than 30 degrees (a curved
/// top) and hard at sharper corners; between different outlines (a
/// chamfer) each face is flat.
fn loft(rings: &[(Vec<DVec2>, f64)]) -> Body {
    let mut body = Body::default();
    let Some(n) = rings.first().map(|(o, _)| o.len()) else {
        return body;
    };
    if n < 3 || rings.iter().any(|(o, _)| o.len() != n) {
        return body;
    }
    let point = |p: DVec2, z: f64| DVec3::new(p.x, p.y, z) / 0.35;
    let push = |body: &mut Body, p: DVec3, normal: DVec3, uv: [f64; 2]| {
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push([uv[0] as f32, uv[1] as f32]);
    };
    for pair in rings.windows(2) {
        let ((a, za), (b, zb)) = (&pair[0], &pair[1]);
        let same = a == b;
        // Each edge's outward normal (the outline runs anticlockwise).
        let edge_normal = |k: usize| {
            let d = a[(k + 1) % n] - a[k];
            DVec2::new(d.y, -d.x).normalize_or_zero()
        };
        let mut walked = 0.0;
        for k in 0..n {
            let k1 = (k + 1) % n;
            let (a0, b0, a1, b1) = (
                point(a[k], *za),
                point(a[k1], *za),
                point(b[k], *zb),
                point(b[k1], *zb),
            );
            let length = a[k].distance(a[k1]);
            let (n0, n1) = if same {
                let normal = edge_normal(k);
                // Smooth into a neighbouring edge that turns only a
                // little.
                let blend = |other: DVec2| {
                    if other.dot(normal) > 0.866 {
                        (normal + other).normalize_or_zero()
                    } else {
                        normal
                    }
                };
                let (na, nb) = (blend(edge_normal((k + n - 1) % n)), blend(edge_normal(k1)));
                (DVec3::new(na.x, na.y, 0.0), DVec3::new(nb.x, nb.y, 0.0))
            } else {
                let mut flat = (b0 - a0).cross(a1 - a0);
                if flat.length_squared() < 1e-18 {
                    flat = (b1 - a1).cross(b1 - b0);
                }
                let flat = flat.normalize_or_zero();
                (flat, flat)
            };
            let start = body.positions.len() as u32;
            let (v0, v1) = ((za / 1.4), (zb / 1.4));
            push(&mut body, a0, n0, [walked / 1.4, v0]);
            push(&mut body, a1, n0, [walked / 1.4, v1]);
            push(&mut body, b0, n1, [(walked + length) / 1.4, v0]);
            push(&mut body, b1, n1, [(walked + length) / 1.4, v1]);
            walked += length;
            let (i_a0, i_a1, i_b0, i_b1) = (start, start + 1, start + 2, start + 3);
            body.indices.extend([i_a0, i_b0, i_b1, i_a0, i_b1, i_a1]);
        }
    }
    let first = &rings[0];
    let last = &rings[rings.len() - 1];
    for ((outline, z), facing) in [(first, -1.0), (last, 1.0)] {
        let normal = DVec3::new(0.0, 0.0, facing);
        let centre = outline.iter().copied().sum::<DVec2>() / n as f64;
        let middle = body.positions.len() as u32;
        push(
            &mut body,
            point(centre, *z),
            normal,
            [centre.x / 1.4, centre.y / 1.4],
        );
        for p in outline {
            push(&mut body, point(*p, *z), normal, [p.x / 1.4, p.y / 1.4]);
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

/// A steady 0 to 1 from `k` and `salt`: the same each time, so a piece is
/// made the same way each time.
fn hash(k: u32, salt: u32) -> f64 {
    let mut x = k.wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA77);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    f64::from(x) / f64::from(u32::MAX)
}

/// `color` with the street's grime in it: darker and browner.
fn grimed(color: Color3) -> Color3 {
    let mix = |c: f32, g: f32| c * 0.78 + g * 0.22;
    Color3::new(mix(color.r, 0.2), mix(color.g, 0.18), mix(color.b, 0.15))
}

/// Grime splashed up a face from its foot: a sheet just proud of the
/// face, along its foot from `a` to `b` (metres), facing `out`, up to
/// `tall` metres with a ragged top edge.
fn grime(body: &mut Body, a: DVec3, b: DVec3, out: DVec3, tall: f64, salt: u32) {
    // The sheet faces (up × along): run it the way that faces out.
    let (a, b) = if DVec3::Y.cross(b - a).dot(out) >= 0.0 {
        (a, b)
    } else {
        (b, a)
    };
    let length = a.distance(b);
    let columns = ((length / 0.01).ceil() as usize).clamp(4, 80);
    // Knots every 6 cm, eased between, with a little jitter: a soft,
    // uneven top rather than teeth.
    let knots = (length / 0.06).ceil().max(1.0);
    let top = |v: f64| {
        let f = v * knots;
        let k = f.floor() as u32;
        let t = f - f.floor();
        let ease = t * t * (3.0 - 2.0 * t);
        let knot = |k: u32| 0.45 + 0.55 * hash(k, salt);
        let jitter = 0.08 * (hash((v * columns as f64).round() as u32, salt ^ 0x3c) - 0.5);
        tall * (knot(k) + (knot(k + 1) - knot(k)) * ease + jitter)
    };
    let lift = out.normalize_or_zero() * 0.0008;
    shapes::add(
        body,
        shapes::surface(1, columns, |u, v| {
            (a.lerp(b, v) + lift + DVec3::Y * (u * top(v))) / 0.35
        }),
    );
}

/// Grime splashed up round a post's foot: a sleeve just proud of a
/// round post of `radius` standing at `foot` (metres), up to `tall`
/// metres with a ragged top.
fn grime_ring(body: &mut Body, foot: DVec3, radius: f64, tall: f64, salt: u32) {
    let columns = 32;
    let top = |v: f64| {
        let f = v * 8.0;
        let k = f.floor() as u32 % 8;
        let t = f - f.floor();
        let ease = t * t * (3.0 - 2.0 * t);
        let knot = |k: u32| 0.4 + 0.6 * hash(k % 8, salt);
        tall * (knot(k) + (knot(k + 1) - knot(k)) * ease)
    };
    // Round from +X toward +Z, so up × around faces out.
    let sheet = shapes::surface(1, columns, |u, v| {
        let a = std::f64::consts::TAU * v;
        let round = DVec3::new(a.cos(), 0.0, a.sin()) * (radius + 0.0008);
        (foot + round + DVec3::Y * (u * top(v))) / 0.35
    });
    shapes::add(body, sheet);
}

/// Little chips knocked off a painted edge, from `a` to `b` (metres) on
/// a face looking `out`: `count` flecks 3 to 9 mm across, on the face's
/// side of the edge (toward `inside`, a point on the face) so none
/// stands past it, the primer and steel showing.
fn chips(body: &mut Body, a: DVec3, b: DVec3, out: DVec3, inside: DVec3, count: u32, salt: u32) {
    let out = out.normalize_or_zero();
    let along = (b - a).normalize_or_zero();
    // Square to both, so (along, out, side) is right-handed.
    let mut side = along.cross(out);
    if side.dot(inside - a) < 0.0 {
        side = -side;
    }
    for k in 0..count {
        let t = hash(k, salt);
        let size = 0.0015 + 0.003 * hash(k, salt ^ 0x51);
        let off = size * 0.6 + 0.004 * hash(k, salt ^ 0x77);
        let centre = a.lerp(b, t) + side * off + out * 0.0009;
        shapes::add(
            body,
            shapes::bevel_box(
                centre / 0.35,
                [along, out, along.cross(out)],
                [m(size), m(0.0003), m(size * 0.6)],
                0.0,
                false,
            ),
        );
    }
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
    // Grime up each leg's foot.
    let mut dirt = Body::default();
    for (k, x) in [-half, half].into_iter().enumerate() {
        grime_ring(
            &mut dirt,
            DVec3::new(x, 0.012, 0.0),
            r,
            0.06,
            500 + k as u32,
        );
    }
    put(
        &mut parts,
        Part::new("BikeRackGrime", dirt, Material::Plastic, DIRT),
    );
    fixture(parts)
}

/// A meter head's outline seen from the front, `shrink` metres in all
/// round: a narrow neck onto the post, the coin vault, a pinched waist
/// and the wider case under the dome, 0.44 m up to the dome's foot.
fn meter_outline(x: f64, base: f64, shrink: f64) -> Vec<DVec2> {
    let right: [(f64, f64); 6] = [
        (0.042, 0.0),
        (0.068, 0.06),
        (0.068, 0.27),
        (0.061, 0.305),
        (0.075, 0.345),
        (0.075, 0.44),
    ];
    let mut outline: Vec<DVec2> = right
        .iter()
        .map(|&(w, y)| DVec2::new(x + w - shrink, base + y.clamp(shrink, 0.44 - shrink)))
        .collect();
    outline.extend(
        right
            .iter()
            .rev()
            .map(|&(w, y)| DVec2::new(x - w + shrink, base + y.clamp(shrink, 0.44 - shrink))),
    );
    outline
}

/// One single-space meter's head with its middle at `x` (metres), its
/// foot on the post's top at `base`, as the tall narrow heads stand: a
/// domed clear window over the display, the case with its coin plate and
/// instructions card, a pinched waist, and the coin vault below with its
/// raised door and lock. 0.15 m wide, 0.52 m tall and 0.13 m deep, its
/// edges rounded off; its paint a little chipped.
fn meter_head(parts: &mut Vec<Part>, x: f64, base: f64, color: Color3, salt: u32) {
    let (half_depth, round) = (0.065, 0.006);
    let front = -half_depth;
    // The shell: the outline run front to back, its edges chamfered.
    let mut shell = bevelled(
        &meter_outline(x, base, 0.0),
        &meter_outline(x, base, round),
        front,
        half_depth,
        round,
    );
    shell.pieces.push(tube_piece(
        at(x, base + 0.03, 0.0),
        at(x, base + 0.44, 0.0),
        0.075,
    ));
    // The raised vault door, its edges bevelled.
    shapes::add(
        &mut shell,
        mbox(
            [x - 0.046, base + 0.08, front - 0.006],
            [x + 0.046, base + 0.255, front + 0.002],
            0.004,
            false,
        ),
    );
    put(
        parts,
        Part::new("MeterHeads", shell, Material::Plastic, color).colliding(),
    );
    // The dome: clear, over the display face and its digits.
    let dome_foot = base + 0.44;
    let dome: Vec<DVec2> = (0..=16)
        .map(|k| {
            let a = std::f64::consts::PI * k as f64 / 16.0;
            DVec2::new(x + 0.073 * a.cos(), dome_foot + 0.078 * a.sin())
        })
        .collect();
    put(
        parts,
        Part::new(
            "MeterDomes",
            extrude(&dome, front + 0.006, half_depth - 0.006, false),
            Material::Glass,
            GLASS,
        ),
    );
    let face: Vec<DVec2> = dome
        .iter()
        .map(|p| DVec2::new(x + (p.x - x) * 0.9, dome_foot + (p.y - dome_foot) * 0.85))
        .collect();
    let mut inside = extrude(&face, -0.004, 0.004, false);
    // The dark collar the dome sits in.
    shapes::add(
        &mut inside,
        extrude(
            &[
                DVec2::new(x - 0.076, dome_foot - 0.006),
                DVec2::new(x + 0.076, dome_foot - 0.006),
                DVec2::new(x + 0.076, dome_foot + 0.006),
                DVec2::new(x - 0.076, dome_foot + 0.006),
            ],
            front + 0.004,
            half_depth - 0.004,
            false,
        ),
    );
    put(
        parts,
        Part::new("MeterInsides", inside, Material::SmoothPlastic, SLOT),
    );
    let mut screen = Body::default();
    shapes::add(
        &mut screen,
        mbox(
            [x - 0.034, dome_foot + 0.018, -0.006],
            [x + 0.034, dome_foot + 0.042, -0.0045],
            0.0,
            false,
        ),
    );
    put(
        parts,
        Part::new("MeterScreens", screen, Material::SmoothPlastic, SCREEN),
    );
    // The coin plate: steel, raised, its slot hooked at the foot.
    let mut plate = Body::default();
    shapes::add(
        &mut plate,
        mbox(
            [x - 0.03, base + 0.378, front - 0.004],
            [x + 0.03, base + 0.43, front + 0.002],
            0.003,
            false,
        ),
    );
    put(
        parts,
        Part::new("MeterPlates", plate, Material::Metal, STEEL),
    );
    let mut slots = Body::default();
    for (a, b) in [
        (
            [x - 0.005, base + 0.39, front - 0.0045],
            [x + 0.003, base + 0.422, front - 0.0035],
        ),
        (
            [x - 0.005, base + 0.386, front - 0.0045],
            [x + 0.012, base + 0.392, front - 0.0035],
        ),
    ] {
        shapes::add(&mut slots, mbox(a, b, 0.0, false));
    }
    // The vault door's lock: a dark keyway in a steel ring.
    shapes::add(
        &mut slots,
        disc(
            [x, base + 0.232, front - 0.0085],
            DVec3::NEG_Z,
            0.004,
            0.001,
            10,
        ),
    );
    put(
        parts,
        Part::new("MeterSlots", slots, Material::SmoothPlastic, SLOT),
    );
    put(
        parts,
        Part::new(
            "MeterLocks",
            disc(
                [x, base + 0.232, front - 0.006],
                DVec3::NEG_Z,
                0.009,
                0.0025,
                14,
            ),
            Material::Metal,
            STEEL,
        ),
    );
    // The instructions card under the plate, its lines of print.
    let mut card = Body::default();
    shapes::add(
        &mut card,
        mbox(
            [x - 0.036, base + 0.342, front - 0.0005],
            [x + 0.036, base + 0.37, front + 0.001],
            0.0,
            false,
        ),
    );
    put(
        parts,
        Part::new("MeterCards", card, Material::SmoothPlastic, STICKER),
    );
    let mut print = Body::default();
    for k in 0..4 {
        let y = base + 0.346 + k as f64 * 0.0055;
        let w = if k == 3 { 0.022 } else { 0.03 };
        shapes::add(
            &mut print,
            mbox(
                [x - w, y, front - 0.0008],
                [x + w, y + 0.0022, front - 0.0005],
                0.0,
                false,
            ),
        );
    }
    put(
        parts,
        Part::new("MeterPrint", print, Material::SmoothPlastic, PRINT),
    );
    // Wear: chips off the front edges and the door's, the bare metal
    // showing (its grime is at the post's foot).
    let mut bare = Body::default();
    let o = meter_outline(x, base, round);
    let to3 = |p: DVec2| DVec3::new(p.x, p.y, front);
    for (k, pair) in o.windows(2).enumerate() {
        chips(
            &mut bare,
            to3(pair[0]),
            to3(pair[1]),
            DVec3::NEG_Z,
            DVec3::new(x, base + 0.2, front),
            1,
            salt + k as u32,
        );
    }
    chips(
        &mut bare,
        DVec3::new(x - 0.046, base + 0.08, front - 0.006),
        DVec3::new(x + 0.046, base + 0.08, front - 0.006),
        DVec3::NEG_Z,
        DVec3::new(x, base + 0.15, front - 0.006),
        3,
        salt ^ 0xd00,
    );
    put(
        parts,
        Part::new("MeterChips", bare, Material::Plastic, CHIPPED),
    );
}

/// A meter's post: a 60 mm galvanized pipe `top` metres out of the
/// ground with a collar where it goes in, grimy at its foot.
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
    let mut dirt = Body::default();
    grime_ring(&mut dirt, DVec3::new(0.0, 0.03, 0.0), 0.0302, 0.07, 520);
    put(
        parts,
        Part::new("MeterPostGrime", dirt, Material::Plastic, DIRT),
    );
}

/// A single-space parking meter: a grey head on a 60 mm post, the top of
/// its dome 1.5 m up.
pub fn parking_meter() -> Fixture {
    let mut parts = Vec::new();
    meter_post(&mut parts, 0.98);
    meter_head(&mut parts, 0.0, 0.98, METER_GREY, 11);
    fixture(parts)
}

/// Two meters for two spaces on one post, their heads side by side on a
/// yoke: blue, as many cities paint them.
pub fn double_parking_meter() -> Fixture {
    let mut parts = Vec::new();
    meter_post(&mut parts, 0.94);
    let mut yoke = Body::default();
    shapes::add(
        &mut yoke,
        solid([-0.13, 0.94, -0.03], [0.13, 0.98, 0.03], 0.006),
    );
    put(
        &mut parts,
        Part::new("MeterPosts", yoke, Material::Metal, GALVANIZED).colliding(),
    );
    for (x, salt) in [(-0.085, 21), (0.085, 37)] {
        meter_head(&mut parts, x, 0.98, METER_BLUE, salt);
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
    // Wear: chips knocked off the yellow by bumpers, low down, and grime
    // up its foot.
    let mut bare = Body::default();
    for (k, a) in [0.0f64, 1.3, 2.4, 3.9, 5.1].into_iter().enumerate() {
        let out = DVec3::new(a.sin(), 0.0, -a.cos());
        let p = |y: f64| out * (r + 0.0002) + DVec3::Y * y;
        chips(&mut bare, p(0.25), p(0.6), out, p(0.4), 3, 400 + k as u32);
    }
    put(
        &mut parts,
        Part::new("BollardChips", bare, Material::Plastic, CHIPPED),
    );
    let mut dirt = Body::default();
    grime_ring(&mut dirt, DVec3::new(0.0, 0.006, 0.0), r, 0.09, 540);
    put(
        &mut parts,
        Part::new(
            "BollardGrime",
            dirt,
            Material::Plastic,
            grimed(SAFETY_YELLOW),
        ),
    );
    fixture(parts)
}

/// A rural mailbox: a steel box of the postal service's standard size
/// (165 mm wide, 222 mm tall and 483 mm long, round over the top) with
/// ribs stamped round it near each end, its door to the road at -Z with
/// a rolled edge and a latch tab at its top, a red flag on a thin arm
/// pivoted on its right side (down), on a board on a weathered 4x4 post
/// with its bottom at 1.07 m. Black enamel a little chipped, or bare
/// galvanized steel (`galvanized`); grime splashed up the post's foot.
fn mailbox(galvanized: bool) -> Fixture {
    let mut parts = Vec::new();
    let (half, wall, long) = (0.0825, 0.14, 0.483);
    let bottom = 1.07;
    let (front, back) = (-0.32, -0.32 + long);
    let arch = |grow: f64, steps: usize| -> Vec<DVec2> {
        (0..=steps)
            .map(|k| {
                let a = std::f64::consts::PI * k as f64 / steps as f64;
                DVec2::new(
                    (half + grow) * a.cos(),
                    bottom + wall + (half + grow) * a.sin(),
                )
            })
            .collect()
    };
    let outline = |grow: f64| -> Vec<DVec2> {
        let mut o = vec![
            DVec2::new(-half - grow, bottom - grow),
            DVec2::new(half + grow, bottom - grow),
        ];
        o.extend(arch(grow, 12));
        o
    };
    let (finish, color) = if galvanized {
        (Material::Metal, GALVANIZED)
    } else {
        (Material::Plastic, MAILBOX_BLACK)
    };
    let mut boxes = extrude(&outline(0.0), front + 0.008, back, true);
    // The door: the same outline a little larger.
    shapes::add(
        &mut boxes,
        extrude(&outline(0.003), front, front + 0.008, false),
    );
    // Its rolled edge, all the way round.
    let mut roll: Vec<DVec3> = outline(0.004)
        .into_iter()
        .map(|p| at(p.x, p.y, front + 0.004))
        .collect();
    roll.push(roll[0]);
    shapes::add(&mut boxes, tube(&roll, m(0.004), 8));
    // The ribs stamped round the body near each end: up one side, over
    // the top and down the other.
    for z in [front + 0.05, back - 0.05] {
        let mut rib = vec![at(half, bottom + 0.01, z)];
        rib.extend(arch(0.0, 16).into_iter().map(|p| at(p.x, p.y, z)));
        rib.push(at(-half, bottom + 0.01, z));
        shapes::add(&mut boxes, tube(&rib, m(0.003), 6));
    }
    // The latch tab: a strip off the door's top, bent out and up.
    let top = bottom + wall + half;
    shapes::add(
        &mut boxes,
        mbox(
            [-0.014, top - 0.01, front - 0.004],
            [0.014, top + 0.006, front],
            0.001,
            false,
        ),
    );
    shapes::add(
        &mut boxes,
        mbox(
            [-0.014, top + 0.003, front - 0.018],
            [0.014, top + 0.006, front - 0.002],
            0.001,
            false,
        ),
    );
    put(
        &mut parts,
        Part::new("MailboxBoxes", boxes, finish, color).colliding(),
    );
    // The flag: a flat 16 mm arm, its pivot bolt near the back of the
    // right side, lying forward along the box (down), the flag at its
    // end.
    let mut flag = Body::default();
    let side = half + 0.004;
    let (pivot_y, pivot_z) = (bottom + 0.085, back - 0.08);
    shapes::add(
        &mut flag,
        mbox(
            [side, pivot_y - 0.008, pivot_z - 0.24],
            [side + 0.003, pivot_y + 0.008, pivot_z + 0.012],
            0.001,
            false,
        ),
    );
    shapes::add(
        &mut flag,
        mbox(
            [side, pivot_y - 0.008, pivot_z - 0.32],
            [side + 0.0025, pivot_y + 0.07, pivot_z - 0.22],
            0.002,
            false,
        ),
    );
    put(
        &mut parts,
        Part::new("MailboxFlags", flag, Material::Plastic, FLAG_RED),
    );
    put(
        &mut parts,
        Part::new(
            "MailboxPivots",
            disc([side + 0.003, pivot_y, pivot_z], DVec3::X, 0.008, 0.004, 10),
            Material::Metal,
            STEEL,
        ),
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
            [-0.0445, 0.0, -0.0445],
            [0.0445, bottom - 0.038, 0.0445],
            0.005,
        ),
    );
    put(
        &mut parts,
        Part::new("MailboxPosts", wood, Material::Wood, WEATHERED_WOOD).colliding(),
    );
    // Wear: the enamel chipped off the door's edge and the box's bottom
    // corners (bare steel has nothing to chip), grime up the post.
    if !galvanized {
        let mut bare = Body::default();
        let door: Vec<DVec3> = outline(0.003)
            .into_iter()
            .map(|p| DVec3::new(p.x, p.y, front))
            .collect();
        for (k, pair) in door
            .windows(2)
            .enumerate()
            .filter(|(k, _)| hash(*k as u32, 299) > 0.6)
        {
            chips(
                &mut bare,
                pair[0],
                pair[1],
                DVec3::NEG_Z,
                DVec3::new(0.0, bottom + 0.12, front),
                1,
                300 + k as u32,
            );
        }
        for (k, x) in [half, -half].into_iter().enumerate() {
            let out = DVec3::X * x.signum();
            chips(
                &mut bare,
                DVec3::new(x, bottom + 0.004, front + 0.01),
                DVec3::new(x, bottom + 0.004, back),
                out,
                DVec3::new(x, bottom + 0.1, front + 0.2),
                3,
                340 + k as u32,
            );
        }
        put(
            &mut parts,
            Part::new("MailboxChips", bare, Material::Plastic, CHIPPED),
        );
    }
    let mut dirt = Body::default();
    let h = 0.0445;
    for (k, (a, b, out)) in [
        (
            DVec3::new(-h, 0.0, -h),
            DVec3::new(h, 0.0, -h),
            DVec3::NEG_Z,
        ),
        (DVec3::new(-h, 0.0, h), DVec3::new(h, 0.0, h), DVec3::Z),
        (
            DVec3::new(-h, 0.0, -h),
            DVec3::new(-h, 0.0, h),
            DVec3::NEG_X,
        ),
        (DVec3::new(h, 0.0, -h), DVec3::new(h, 0.0, h), DVec3::X),
    ]
    .into_iter()
    .enumerate()
    {
        grime(&mut dirt, a, b, out, 0.12, 360 + k as u32);
    }
    put(
        &mut parts,
        Part::new("MailboxGrime", dirt, Material::Wood, grimed(WEATHERED_WOOD)),
    );
    fixture(parts)
}

/// A black rural mailbox on its post.
pub fn rural_mailbox() -> Fixture {
    mailbox(false)
}

/// A galvanized rural mailbox on its post.
pub fn galvanized_rural_mailbox() -> Fixture {
    mailbox(true)
}

/// One newspaper box with its middle at `x` (metres): a powder-coated
/// steel case 0.5 m wide, 0.42 m deep and 0.95 m tall on a plinth, its
/// door hung on a hinge along its top with a folded rim round it, the
/// paper behind glass in a dark-edged window, a pull handle on
/// standoffs, rivets, a painted panel below lettered PAPERS, and the coin
/// mechanism on top with its price card, slot and return button, 1.2 m
/// up in all. Its paint a little chipped at the edges, grime splashed up
/// its foot. `salt` varies the wear.
fn news_box(parts: &mut Vec<Part>, x: f64, color: Color3, salt: u32) {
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
    // The door, proud of the front over the upper half, and its folded
    // rim standing a little prouder round its edge.
    let (door_left, door_right, door_low, door_high) =
        (x - half + 0.02, x + half - 0.02, 0.5, 0.925);
    let door = front - 0.012;
    shapes::add(
        &mut case,
        mbox(
            [door_left, door_low, door],
            [door_right, door_high, front],
            0.004,
            false,
        ),
    );
    let rim = 0.016;
    for (a, b) in [
        (
            [door_left, door_low, door - 0.004],
            [door_right, door_low + rim, door + 0.001],
        ),
        (
            [door_left, door_high - rim, door - 0.004],
            [door_right, door_high, door + 0.001],
        ),
        (
            [door_left, door_low, door - 0.004],
            [door_left + rim, door_high, door + 0.001],
        ),
        (
            [door_right - rim, door_low, door - 0.004],
            [door_right, door_high, door + 0.001],
        ),
    ] {
        shapes::add(&mut case, mbox(a, b, 0.003, false));
    }
    // The window's folded frame, round the glass.
    let (win_left, win_right, win_low, win_high) = (x - half + 0.06, x + half - 0.06, 0.58, 0.88);
    let frame = 0.012;
    for (a, b) in [
        (
            [win_left - frame, win_low - frame, door - 0.006],
            [win_right + frame, win_low, door + 0.001],
        ),
        (
            [win_left - frame, win_high, door - 0.006],
            [win_right + frame, win_high + frame, door + 0.001],
        ),
        (
            [win_left - frame, win_low, door - 0.006],
            [win_left, win_high, door + 0.001],
        ),
        (
            [win_right, win_low, door - 0.006],
            [win_right + frame, win_high, door + 0.001],
        ),
    ] {
        shapes::add(&mut case, mbox(a, b, 0.003, false));
    }
    // The painted panel below the door, raised a little.
    shapes::add(
        &mut case,
        mbox(
            [x - half + 0.05, 0.17, front - 0.006],
            [x + half - 0.05, 0.42, front + 0.001],
            0.004,
            false,
        ),
    );
    // The hood over the coin mechanism, flush with the front.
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
    // Behind the glass: a dark gap all round, and the paper set back in
    // it with its front page of grey print (no paper's name).
    let mut gap = Body::default();
    shapes::add(
        &mut gap,
        mbox(
            [win_left, win_low, door - 0.0015],
            [win_right, win_high, door + 0.001],
            0.0,
            false,
        ),
    );
    put(
        parts,
        Part::new("NewsBoxGaps", gap, Material::SmoothPlastic, SLOT),
    );
    let mut paper = Body::default();
    shapes::add(
        &mut paper,
        mbox(
            [win_left + 0.018, win_low + 0.012, door - 0.0025],
            [win_right - 0.018, win_high - 0.02, door - 0.0015],
            0.0,
            false,
        ),
    );
    put(
        parts,
        Part::new("NewsBoxPapers", paper, Material::SmoothPlastic, STICKER),
    );
    let mut print = Body::default();
    let (left, right) = (win_left + 0.03, win_right - 0.03);
    let mut lines = vec![(left, right, 0.82, 0.85)];
    for column in 0..3 {
        let w = (right - left - 0.02) / 3.0;
        let c0 = left + column as f64 * (w + 0.01);
        for row in 0..8 {
            let y = 0.8 - row as f64 * 0.022;
            lines.push((c0, c0 + w, y - 0.009, y));
        }
    }
    for (x0, x1, y0, y1) in lines {
        shapes::add(
            &mut print,
            mbox([x0, y0, door - 0.0027], [x1, y1, door - 0.0025], 0.0, false),
        );
    }
    put(
        parts,
        Part::new("NewsBoxPrint", print, Material::SmoothPlastic, PRINT),
    );
    let mut glass = Body::default();
    shapes::add(
        &mut glass,
        mbox(
            [win_left, win_low, door - 0.0045],
            [win_right, win_high, door - 0.0035],
            0.0,
            false,
        ),
    );
    put(
        parts,
        Part::new("NewsBoxWindows", glass, Material::Glass, GLASS),
    );
    // Steel: the hinge along the door's top, the pull handle standing out
    // on its two standoffs, the rivets and the coin slot's bezel.
    let mut steel = lathe(
        at(door_left + 0.01, door_high + 0.004, door + 0.002),
        DVec3::X,
        &[
            (0.0, m(0.007)),
            (m(door_right - door_left - 0.02), m(0.007)),
        ],
        10,
        false,
    );
    let handle = front - 0.05;
    shapes::add(
        &mut steel,
        tube(
            &[at(x - 0.16, 0.53, handle), at(x + 0.16, 0.53, handle)],
            m(0.009),
            12,
        ),
    );
    for bx in [-0.15, 0.15] {
        shapes::add(
            &mut steel,
            lathe(
                at(x + bx, 0.53, handle),
                DVec3::Z,
                &[(0.0, m(0.008)), (m(0.035), m(0.011))],
                10,
                false,
            ),
        );
    }
    let mut rivet = |cx: f64, cy: f64, z: f64| {
        shapes::add(
            &mut steel,
            lathe(
                at(cx, cy, z),
                DVec3::NEG_Z,
                &[(0.0, m(0.0045)), (m(0.002), m(0.0035)), (m(0.003), m(0.0))],
                8,
                false,
            ),
        );
    };
    for k in 0..7 {
        let rx = door_left + 0.03 + k as f64 * (door_right - door_left - 0.06) / 6.0;
        rivet(rx, door_low + rim / 2.0, door - 0.004);
        rivet(rx, door_high - rim / 2.0, door - 0.004);
    }
    for k in 0..6 {
        let ry = 0.12 + k as f64 * 0.15;
        rivet(x - half + 0.012, ry, front);
        rivet(x + half - 0.012, ry, front);
    }
    shapes::add(
        &mut steel,
        mbox(
            [x + 0.03, 1.02, front + 0.002],
            [x + 0.075, 1.09, front + 0.01],
            0.003,
            false,
        ),
    );
    put(
        parts,
        Part::new("NewsBoxSteel", steel, Material::Metal, STEEL),
    );
    // The panel's lettering, made up: PAPERS, and the price card.
    let mut white = front_text("PAPERS", 0.07, x, 0.26, front - 0.006);
    shapes::add(
        &mut white,
        mbox(
            [x - 0.08, 1.12, front + 0.0085],
            [x + 0.08, 1.18, front + 0.0098],
            0.0,
            false,
        ),
    );
    put(
        parts,
        Part::new("NewsBoxLettering", white, Material::SmoothPlastic, STICKER),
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
    // Wear: chips off the case's and the door's front edges, and grime
    // splashed up the foot all round.
    let mut bare = Body::default();
    let corner = |px: f64, py: f64, z: f64| DVec3::new(px, py, z);
    for (k, (a, b)) in [
        (corner(x - half, 0.09, front), corner(x - half, 0.94, front)),
        (corner(x + half, 0.09, front), corner(x + half, 0.94, front)),
        (
            corner(door_left, door_low, door - 0.004),
            corner(door_right, door_low, door - 0.004),
        ),
        (
            corner(door_left, door_low, door - 0.004),
            corner(door_left, door_high, door - 0.004),
        ),
        (
            corner(door_right, door_low, door - 0.004),
            corner(door_right, door_high, door - 0.004),
        ),
        (corner(x - half, 0.95, front), corner(x + half, 0.95, front)),
    ]
    .into_iter()
    .enumerate()
    {
        chips(
            &mut bare,
            a,
            b,
            DVec3::NEG_Z,
            DVec3::new(x, if (2..=4).contains(&k) { 0.7 } else { 0.5 }, a.z),
            5,
            salt * 16 + k as u32,
        );
    }
    put(
        parts,
        Part::new("NewsBoxChips", bare, Material::Plastic, CHIPPED),
    );
    let mut dirt = Body::default();
    for (k, (a, b, out)) in [
        (
            corner(x - half, 0.08, front),
            corner(x + half, 0.08, front),
            DVec3::NEG_Z,
        ),
        (
            corner(x - half, 0.08, front),
            corner(x - half, 0.08, back),
            DVec3::NEG_X,
        ),
        (
            corner(x + half, 0.08, front),
            corner(x + half, 0.08, back),
            DVec3::X,
        ),
        (
            corner(x - half + 0.03, 0.0, front + 0.04),
            corner(x + half - 0.03, 0.0, front + 0.04),
            DVec3::NEG_Z,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        grime(
            &mut dirt,
            a,
            b,
            out,
            if k == 3 { 0.06 } else { 0.05 },
            salt * 16 + 8 + k as u32,
        );
    }
    put(
        parts,
        Part::new("NewsBoxGrime", dirt, Material::Plastic, grimed(color)),
    );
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

/// A newspaper box on its own, blue.
pub fn newspaper_box() -> Fixture {
    let mut parts = Vec::new();
    news_box(&mut parts, 0.0, BOX_BLUE, 1);
    fixture(parts)
}

/// Three newspaper boxes side by side, red, blue and yellow, as they
/// stand at a corner.
pub fn newspaper_boxes() -> Fixture {
    let mut parts = Vec::new();
    for (k, (x, color)) in [(-0.53, BOX_RED), (0.0, BOX_BLUE), (0.53, BOX_YELLOW)]
        .into_iter()
        .enumerate()
    {
        news_box(&mut parts, x, color, 2 + k as u32);
    }
    fixture(parts)
}
