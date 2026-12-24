//! Fire hydrants and what marks them: a dry-barrel hydrant at its real
//! size (its pumper nozzle toward the street, -Z), the blue raised marker
//! set in the road's middle across from one, and the round cast-iron
//! valve lids flush in the ground over buried valves. In the kit's own
//! space (Y up, front toward -Z, origin at the middle of the foot).

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::shapes::{self, bar, lathe};
use super::{Fixture, Part, m, put};

/// Safety red, the paint most towns use.
const HYDRANT_RED: Color3 = Color3::new(0.7, 0.08, 0.06);
/// Its bonnet and caps, a little darker where hands and wrenches wear it.
const CAP_RED: Color3 = Color3::new(0.55, 0.06, 0.05);
/// Bare cast iron on the operating nuts, worn by wrenches.
const NUT_IRON: Color3 = Color3::new(0.3, 0.29, 0.28);
/// A valve lid's cast iron, rusted brown-black.
const LID_IRON: Color3 = Color3::new(0.2, 0.17, 0.14);
/// The blue of a hydrant marker and its reflector's deeper blue.
const MARKER_BLUE: Color3 = Color3::new(0.08, 0.3, 0.75);
const REFLECTOR_BLUE: Color3 = Color3::new(0.18, 0.45, 0.95);

/// A pentagon operating nut (hydrants take a five-sided wrench) at `base`,
/// pointing along `axis`, `across` wide and `tall`.
fn pentagon_nut(base: DVec3, axis: DVec3, across: f64, tall: f64) -> Body {
    lathe(
        base,
        axis,
        &[
            (0.0, across * 0.5),
            (tall, across * 0.5),
            (tall + m(0.004), across * 0.42),
        ],
        5,
        false,
    )
}

/// A nozzle out of the barrel at height `y`, along `out` (flat, unit):
/// its boss on the barrel, the nozzle, a cap `cap_r` round with ribs and
/// its own pentagon nut.
fn nozzle(
    y: f64,
    out: DVec3,
    barrel_r: f64,
    cap_r: f64,
    body: &mut Body,
    caps: &mut Body,
    nuts: &mut Body,
) {
    let base = DVec3::new(0.0, y, 0.0) + out * (barrel_r * 0.6);
    shapes::add(
        body,
        lathe(
            base,
            out,
            &[
                (0.0, cap_r * 1.15),
                (barrel_r * 0.5, cap_r * 1.15),
                (barrel_r * 0.55, cap_r * 0.95),
                (barrel_r * 0.55 + m(0.03), cap_r * 0.9),
            ],
            16,
            false,
        ),
    );
    let cap_base = base + out * (barrel_r * 0.55 + m(0.03));
    shapes::add(
        caps,
        lathe(
            cap_base,
            out,
            &[
                (0.0, cap_r),
                (m(0.004), cap_r * 1.06),
                (m(0.045), cap_r * 1.06),
                (m(0.05), cap_r * 0.95),
                (m(0.055), cap_r * 0.6),
            ],
            16,
            false,
        ),
    );
    shapes::add(
        nuts,
        pentagon_nut(cap_base + out * m(0.055), out, m(0.04), m(0.022)),
    );
}

/// A dry-barrel fire hydrant (as most US towns stand): 0.9 m tall, an
/// 8-inch barrel on a bolted breakaway flange just above the ground, two
/// 2½-inch hose nozzles to the sides, a 4½-inch pumper nozzle toward the
/// street, and a domed bonnet with its pentagon operating nut on top.
pub fn hydrant() -> Fixture {
    let mut parts = Vec::new();
    let mut body = Body::default();
    let mut caps = Body::default();
    let mut nuts = Body::default();
    let r = m(0.1);
    // The standpipe in the ground, the breakaway flange with its bolts,
    // the barrel, the nozzle section's belly and the bonnet's flange.
    let rings = [
        (-m(0.15), r * 0.95),
        (m(0.02), r * 0.95),
        (m(0.02), r * 1.6),
        (m(0.06), r * 1.6),
        (m(0.065), r * 1.05),
        (m(0.12), r),
        (m(0.36), r),
        (m(0.4), r * 1.12),
        (m(0.62), r * 1.12),
        (m(0.66), r * 1.02),
        (m(0.7), r * 1.02),
        (m(0.705), r * 1.3),
        (m(0.74), r * 1.3),
        (m(0.745), r * 1.12),
    ];
    let mut barrel = lathe(DVec3::ZERO, DVec3::Y, &rings, 20, true);
    // The bonnet: a dome over the top flange.
    shapes::add(
        &mut barrel,
        lathe(
            DVec3::new(0.0, m(0.745), 0.0),
            DVec3::Y,
            &[
                (0.0, r * 1.12),
                (m(0.04), r * 1.05),
                (m(0.08), r * 0.8),
                (m(0.1), r * 0.5),
                (m(0.11), r * 0.3),
            ],
            20,
            false,
        ),
    );
    shapes::add(&mut body, barrel);
    // The flanges' bolts: eight on the breakaway flange, six on the bonnet.
    let mut bolts = Body::default();
    for (y, ring, count) in [(m(0.06), r * 1.4, 8), (m(0.74), r * 1.2, 6)] {
        for k in 0..count {
            let a = std::f64::consts::TAU * (f64::from(k) + 0.5) / f64::from(count);
            let at = DVec3::new(a.cos() * ring, y, a.sin() * ring);
            shapes::add(
                &mut bolts,
                lathe(
                    at,
                    DVec3::Y,
                    &[(0.0, m(0.012)), (m(0.012), m(0.012))],
                    6,
                    false,
                ),
            );
        }
    }
    shapes::add(&mut nuts, bolts);
    // The nozzles: hose to each side, the pumper toward the street.
    let y = m(0.51);
    nozzle(y, DVec3::X, r, m(0.045), &mut body, &mut caps, &mut nuts);
    nozzle(y, -DVec3::X, r, m(0.045), &mut body, &mut caps, &mut nuts);
    nozzle(y, -DVec3::Z, r, m(0.075), &mut body, &mut caps, &mut nuts);
    // The caps' chains, hanging from each cap's rim back to the barrel.
    let mut chains = Body::default();
    for (out, cap_r) in [
        (DVec3::X, m(0.045)),
        (-DVec3::X, m(0.045)),
        (-DVec3::Z, m(0.075)),
    ] {
        let cap = DVec3::new(0.0, y - cap_r * 0.9, 0.0) + out * (r * 0.6 + r * 0.55 + m(0.06));
        let barrel =
            DVec3::new(0.0, y - m(0.11), 0.0) + out * (r * 1.12) + out.cross(DVec3::Y) * m(0.03);
        let points: Vec<DVec3> = (0..=8)
            .map(|k| {
                let t = f64::from(k) / 8.0;
                cap.lerp(barrel, t) - DVec3::Y * (m(0.05) * 4.0 * t * (1.0 - t))
            })
            .collect();
        shapes::add(&mut chains, shapes::tube(&points, m(0.004), 4));
    }
    put(
        &mut parts,
        Part::new("HydrantChains", chains, Material::Metal, NUT_IRON),
    );
    // The operating nut, and its weather shield.
    let top = m(0.855);
    shapes::add(
        &mut caps,
        lathe(
            DVec3::new(0.0, top - m(0.01), 0.0),
            DVec3::Y,
            &[(0.0, m(0.035)), (m(0.012), m(0.035)), (m(0.014), m(0.02))],
            12,
            false,
        ),
    );
    shapes::add(
        &mut nuts,
        pentagon_nut(DVec3::new(0.0, top, 0.0), DVec3::Y, m(0.035), m(0.03)),
    );
    put(
        &mut parts,
        Part::new("Hydrants", body, Material::Plastic, HYDRANT_RED).colliding(),
    );
    put(
        &mut parts,
        Part::new("HydrantCaps", caps, Material::Plastic, CAP_RED),
    );
    put(
        &mut parts,
        Part::new("HydrantNuts", nuts, Material::Metal, NUT_IRON),
    );
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// The blue raised pavement marker set across the road from a hydrant
/// (in the middle of the road, or the lane nearest it): 100 mm square,
/// 18 mm tall, its sloped faces to and from the traffic carrying the
/// reflectors. Seen front-on along Z, as the traffic sees it.
pub fn hydrant_marker() -> Fixture {
    let mut parts = Vec::new();
    let (w, h) = (m(0.1), m(0.018));
    let (top_w, top_d) = (m(0.07), m(0.05));
    // A frustum: the wide foot, a narrower top, sloped faces.
    let foot = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let low: Vec<DVec3> = foot
        .iter()
        .map(|&(x, z)| DVec3::new(x * w / 2.0, 0.0, z * w / 2.0))
        .collect();
    let high: Vec<DVec3> = foot
        .iter()
        .map(|&(x, z)| DVec3::new(x * top_w / 2.0, h, z * top_d / 2.0))
        .collect();
    let mut shell = Body::default();
    let mut reflectors = Body::default();
    let quad = |body: &mut Body, q: [DVec3; 4]| {
        let n = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or_zero();
        let start = body.positions.len() as u32;
        for (k, p) in q.iter().enumerate() {
            body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
            body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
            body.uvs.push([(k % 2) as f32, (k / 2) as f32]);
        }
        body.indices
            .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
    };
    // The top, then each side (the two along Z carry the reflectors).
    quad(&mut shell, [high[0], high[3], high[2], high[1]]);
    for k in 0..4 {
        let (a, b) = (k, (k + 1) % 4);
        let face = [low[a], low[b], high[b], high[a]];
        if k % 2 == 0 {
            quad(&mut reflectors, face);
        } else {
            quad(&mut shell, face);
        }
    }
    put(
        &mut parts,
        Part::new("HydrantMarkers", shell, Material::Plastic, MARKER_BLUE),
    );
    put(
        &mut parts,
        Part::new(
            "HydrantMarkerReflectors",
            reflectors,
            Material::SmoothPlastic,
            REFLECTOR_BLUE,
        ),
    );
    // A thin bed of the adhesive it sits in, so it never floats.
    put(
        &mut parts,
        Part::new(
            "HydrantMarkers",
            bar(
                DVec3::new(-w / 2.0 - m(0.004), -m(0.004), 0.0),
                DVec3::new(w / 2.0 + m(0.004), -m(0.004), 0.0),
                w + m(0.008),
                m(0.008),
                DVec3::Y,
                0.0,
            ),
            Material::Plastic,
            MARKER_BLUE,
        ),
    );
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// A valve box lid (over a buried water or gas valve): round cast iron,
/// 0.22 m across, flush with the ground but for 5 mm, with a raised rim,
/// a cross of ribs and a pry notch.
pub fn valve_lid() -> Fixture {
    let mut parts = Vec::new();
    let r = m(0.11);
    let mut lid = lathe(
        DVec3::new(0.0, -m(0.06), 0.0),
        DVec3::Y,
        &[
            (0.0, r * 1.25),
            (m(0.06), r * 1.25),
            (m(0.065), r * 1.18),
            (m(0.066), r),
            (m(0.064), r * 0.96),
            (m(0.064), 0.0),
        ],
        24,
        true,
    );
    // Concentric rings and a cross of ribs on its face.
    for ring in [0.45, 0.75] {
        shapes::add(
            &mut lid,
            lathe(
                DVec3::new(0.0, m(0.004), 0.0),
                DVec3::Y,
                &[
                    (0.0, r * ring + m(0.005)),
                    (m(0.003), r * ring + m(0.004)),
                    (m(0.003), r * ring - m(0.004)),
                    (0.0, r * ring - m(0.005)),
                ],
                24,
                false,
            ),
        );
    }
    for along in [DVec3::X, DVec3::Z] {
        shapes::add(
            &mut lid,
            bar(
                -along * r * 0.9 + DVec3::Y * m(0.0055),
                along * r * 0.9 + DVec3::Y * m(0.0055),
                m(0.01),
                m(0.003),
                DVec3::Y,
                m(0.001),
            ),
        );
    }
    put(
        &mut parts,
        Part::new("ValveLids", lid, Material::Metal, LID_IRON).colliding(),
    );
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}
