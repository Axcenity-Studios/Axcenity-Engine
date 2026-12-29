//! Utility poles: a tapered wooden pole (a 12 m class pole set about 1.8 m
//! into the ground) or a spun concrete one, with a crossarm on braces,
//! three insulators for the primary lines, a neutral on its spool, a
//! three-spool secondary rack, two phone or cable lines, a ground wire in
//! its guard, a pole tag, and on some poles a transformer can hung below
//! the arm with its fused cutout and leads. Guy wires to an anchor in the
//! ground, with their yellow guards, are added where a line ends or bends.
//!
//! In the pole's own space the crossarm runs along X, the lines along Z
//! (to the next pole and the one before), Y up from the ground. The
//! transformer hangs on the -X side and the low lines run on the +X side,
//! so a road turns the pole's -X toward itself.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::shapes::{Place, bar, bevel_box, lathe, sheds, tube};
use super::wires::Wire;
use super::{Fixture, Part, m, put};

/// Units a pole reaches below the ground it stands on.
pub const POLE_BURY: f64 = 1.5;

/// What a pole is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PoleKind {
    /// A creosoted wooden pole with a timber crossarm and porcelain
    /// insulators.
    #[default]
    Wood,
    /// A spun concrete pole with a galvanized steel crossarm and polymer
    /// insulators.
    Concrete,
}

/// A point a line is strung from, in the pole's own space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WirePoint {
    pub wire: Wire,
    pub at: DVec3,
}

/// A pole made: its parts and its line points (always the same ones, in
/// the same order, for a kind, so a line runs from a point to the same
/// point on the next pole).
#[derive(Clone, Debug)]
pub struct Pole {
    pub parts: Vec<Part>,
    pub points: Vec<WirePoint>,
    /// Where a guy wire is fixed to the pole.
    pub guy: DVec3,
}

/// Colours (sRGB).
/// A wooden pole's, up from the ground (Wood's grain map darkens what it
/// tints by about a fifth): near-black tar where it soaked at the ground
/// line, then the creosote's mid brown, weathered to grey-brown higher up,
/// with dark checks (the cracks wood splits in as it dries) up its sides.
const WOOD_TAR: Color3 = Color3::new(0.2, 0.15, 0.11);
const WOOD_POLE: Color3 = Color3::new(0.58, 0.45, 0.33);
const WOOD_WEATHERED: Color3 = Color3::new(0.62, 0.58, 0.52);
const WOOD_CHECK: Color3 = Color3::new(0.08, 0.06, 0.05);
const CROSSARM: Color3 = Color3::new(0.56, 0.5, 0.42);
const CONCRETE_POLE: Color3 = Color3::new(0.66, 0.65, 0.62);
const CONCRETE_BUTT: Color3 = Color3::new(0.47, 0.45, 0.42);
const GALVANIZED: Color3 = Color3::new(0.62, 0.64, 0.64);
const PORCELAIN: Color3 = Color3::new(0.78, 0.79, 0.77);
const POLYMER: Color3 = Color3::new(0.43, 0.46, 0.44);
const BROWN_GLAZE: Color3 = Color3::new(0.38, 0.21, 0.12);
const TRANSFORMER: Color3 = Color3::new(0.6, 0.64, 0.62);
const MOLDING: Color3 = Color3::new(0.24, 0.25, 0.24);
const TAG: Color3 = Color3::new(0.8, 0.81, 0.8);
const FUSE: Color3 = Color3::new(0.14, 0.14, 0.13);

/// Sizes, in metres turned to units.
struct Size {
    height: f64,
    foot_radius: f64,
    top_radius: f64,
    sides: usize,
}

impl PoleKind {
    fn size(self) -> Size {
        match self {
            PoleKind::Wood => Size {
                height: m(10.4),
                foot_radius: m(0.155),
                top_radius: m(0.105),
                sides: 14,
            },
            PoleKind::Concrete => Size {
                height: m(11.0),
                foot_radius: m(0.19),
                top_radius: m(0.11),
                sides: 16,
            },
        }
    }
}

/// The pole's radius `y` units above the ground.
fn radius_at(size: &Size, y: f64) -> f64 {
    let t = (y / size.height).clamp(0.0, 1.0);
    size.foot_radius + (size.top_radius - size.foot_radius) * t
}

/// Where the crossarm's middle is, above the ground.
pub fn arm_height(kind: PoleKind) -> f64 {
    kind.size().height - m(0.3)
}

/// How far a skin of colour stands out from the pole's own surface: a
/// hair (3 mm), and its checks a hair over that.
const SKIN: f64 = m(0.003);
const CHECK_RISE: f64 = m(0.005);

/// A skin over the pole between the heights `rings` (above the ground),
/// following its taper.
fn skin(size: &Size, heights: &[f64]) -> Body {
    let rings: Vec<(f64, f64)> = heights
        .iter()
        .map(|&y| (y, radius_at(size, y) + SKIN))
        .collect();
    lathe(DVec3::ZERO, DVec3::Y, &rings, size.sides, false)
}

/// The checks up a wooden pole: where round it (degrees from +X), from
/// and to what height (metres) and how wide at their widest (mm). Fixed,
/// so a pole looks the same each time it's made.
const CHECKS: [(f64, f64, f64, f64); 9] = [
    (12.0, 0.4, 3.1, 14.0),
    (71.0, 2.2, 4.0, 9.0),
    (118.0, 0.9, 2.4, 11.0),
    (160.0, 3.4, 7.2, 15.0),
    (205.0, 0.2, 1.6, 9.0),
    (238.0, 4.6, 6.1, 10.0),
    (282.0, 1.3, 5.0, 16.0),
    (317.0, 6.4, 8.6, 9.0),
    (345.0, 2.8, 3.9, 8.0),
];

/// A wooden pole's weathering: the tar-dark foot fading up into the
/// brown, the brown fading into the grey-brown upper pole (skins over the
/// pole in narrow bands), and the checks.
fn wood_weathering(size: &Size, parts: &mut Vec<Part>) {
    let h = size.height;
    // Stepped in narrow bands, so the colour fades rather than stops.
    let mix = |a: Color3, b: Color3, t: f32| {
        Color3::new(
            a.r + (b.r - a.r) * t,
            a.g + (b.g - a.g) * t,
            a.b + (b.b - a.b) * t,
        )
    };
    let foot: [(&'static str, f64, f64, f32); 5] = [
        ("UtilityPoleFeet", -POLE_BURY * 0.3, m(0.7), 0.0),
        ("UtilityPoleSoak1", m(0.7), m(1.05), 0.3),
        ("UtilityPoleSoak2", m(1.05), m(1.4), 0.55),
        ("UtilityPoleSoak3", m(1.4), m(1.75), 0.75),
        ("UtilityPoleSoak4", m(1.75), m(2.1), 0.9),
    ];
    for (name, from, to, t) in foot {
        let color = mix(WOOD_TAR, WOOD_POLE, t);
        put(
            parts,
            Part::new(name, skin(size, &[from, to]), Material::Wood, color),
        );
    }
    let top: [(&'static str, f64, f64, f32); 4] = [
        ("UtilityPoleFading1", m(4.6), m(5.2), 0.3),
        ("UtilityPoleFading2", m(5.2), m(5.8), 0.6),
        ("UtilityPoleFading3", m(5.8), m(6.4), 0.82),
        ("UtilityPoleTops", m(6.4), h - m(0.05), 1.0),
    ];
    for (name, from, to, t) in top {
        let color = mix(WOOD_POLE, WOOD_WEATHERED, t);
        put(
            parts,
            Part::new(name, skin(size, &[from, to]), Material::Wood, color),
        );
    }
    // The top's cone, weathered with it.
    let top = size.top_radius + SKIN;
    put(
        parts,
        Part::new(
            "UtilityPoleTops",
            lathe(
                DVec3::ZERO,
                DVec3::Y,
                &[
                    (h - m(0.05), top),
                    (h, top * 0.5),
                    (h + m(0.015) + SKIN, 0.0),
                ],
                size.sides,
                false,
            ),
            Material::Wood,
            WOOD_WEATHERED,
        ),
    );
    for (degrees, from, to, wide) in CHECKS {
        put(
            parts,
            Part::new(
                "UtilityPoleChecks",
                check(size, degrees.to_radians(), m(from), m(to), m(wide / 1000.0)),
                Material::Wood,
                WOOD_CHECK,
            ),
        );
    }
}

/// A check: a thin dark strip up the pole at `angle`, from `from` to `to`
/// units above the ground, widest (`wide`) in its middle and closing to
/// nothing at its ends, wandering a little round the pole as it rises.
fn check(size: &Size, angle: f64, from: f64, to: f64, wide: f64) -> Body {
    const STEPS: usize = 10;
    let mut body = Body::default();
    for step in 0..=STEPS {
        let t = step as f64 / STEPS as f64;
        let y = from + (to - from) * t;
        let a = angle + 0.06 * (t * std::f64::consts::PI * 1.7 + angle).sin();
        let out = DVec3::new(a.cos(), 0.0, a.sin());
        let side = DVec3::new(-a.sin(), 0.0, a.cos());
        let middle = out * (radius_at(size, y) + CHECK_RISE) + DVec3::Y * y;
        let half = 0.5 * wide * (std::f64::consts::PI * t).sin().sqrt();
        for p in [middle - side * half, middle + side * half] {
            body.positions.push(p.as_vec3().to_array());
            body.normals.push(out.as_vec3().to_array());
            body.uvs.push([t as f32, 0.0]);
        }
    }
    for step in 0..STEPS as u32 {
        let a = step * 2;
        body.indices.extend([a, a + 2, a + 3, a, a + 3, a + 1]);
    }
    body
}

/// A pole of `kind`, with a transformer when `transformer`.
pub fn pole(kind: PoleKind, transformer: bool) -> Pole {
    let size = kind.size();
    let mut parts = Vec::new();
    let mut points = Vec::new();
    let wood = kind == PoleKind::Wood;
    let h = size.height;

    // The pole itself, tapered, its top cut to a low cone that sheds rain.
    let pole_rings = [
        (-POLE_BURY, size.foot_radius * 1.02),
        (0.0, size.foot_radius),
        (h - m(0.05), size.top_radius),
        (h, size.top_radius * 0.5),
        (h + m(0.015), 0.0),
    ];
    let (pole_material, pole_color) = if wood {
        (Material::Wood, WOOD_POLE)
    } else {
        (Material::Concrete, CONCRETE_POLE)
    };
    put(
        &mut parts,
        Part::new(
            "UtilityPoles",
            lathe(DVec3::ZERO, DVec3::Y, &pole_rings, size.sides, true),
            pole_material,
            pole_color,
        )
        .colliding(),
    );
    if wood {
        wood_weathering(&size, &mut parts);
    } else {
        // The darker foot, where it's splashed: a skin a hair outside the
        // pole.
        let top = m(0.35);
        put(
            &mut parts,
            Part::new(
                "UtilityPoleFeet",
                skin(&size, &[-POLE_BURY * 0.3, top]),
                Material::Concrete,
                CONCRETE_BUTT,
            ),
        );
    }

    // The crossarm on the pole's front (-Z), through-bolted, on two
    // braces.
    let arm_y = arm_height(kind);
    let r_arm = radius_at(&size, arm_y);
    let (arm_half, arm_depth) = if wood {
        ([m(1.22), m(0.057), m(0.045)], m(0.045))
    } else {
        ([m(1.2), m(0.045), m(0.045)], m(0.045))
    };
    let arm_z = -(r_arm + arm_depth);
    let axes = [DVec3::X, DVec3::Y, DVec3::Z];
    let arm = bevel_box(
        DVec3::new(0.0, arm_y, arm_z),
        axes,
        arm_half,
        if wood { m(0.012) } else { m(0.006) },
        false,
    );
    if wood {
        put(
            &mut parts,
            Part::new("UtilityCrossarms", arm, Material::Wood, CROSSARM),
        );
    } else {
        put(
            &mut parts,
            Part::new("UtilityHardware", arm, Material::Metal, GALVANIZED),
        );
    }
    let mut hardware = Vec::new();
    // The through-bolt's washer and nut on the arm's face, and the
    // brace bolts.
    let face = arm_z - arm_depth;
    hardware.push(bevel_box(
        DVec3::new(0.0, arm_y, face - m(0.004)),
        axes,
        [m(0.035), m(0.035), m(0.004)],
        m(0.004),
        false,
    ));
    hardware.push(lathe(
        DVec3::new(0.0, arm_y, face - m(0.008)),
        -DVec3::Z,
        &[
            (0.0, m(0.014)),
            (m(0.018), m(0.014)),
            (m(0.03), m(0.007)),
            (m(0.035), 0.0),
        ],
        6,
        false,
    ));
    let brace_top = arm_y - arm_half[1] * 0.4;
    let brace_foot = arm_y - m(0.6);
    let r_brace = radius_at(&size, brace_foot);
    for side in [-1.0, 1.0] {
        let top = DVec3::new(side * m(0.55), brace_top, face - m(0.006));
        let foot = DVec3::new(side * m(0.03), brace_foot, -r_brace - m(0.006));
        hardware.push(bar(top, foot, m(0.045), m(0.008), DVec3::NEG_Z, m(0.002)));
        hardware.push(bevel_box(
            top - DVec3::Z * m(0.008),
            axes,
            [m(0.012), m(0.012), m(0.006)],
            m(0.003),
            false,
        ));
    }
    hardware.push(bevel_box(
        DVec3::new(0.0, brace_foot, -r_brace - m(0.016)),
        axes,
        [m(0.04), m(0.02), m(0.008)],
        m(0.004),
        false,
    ));

    // Three insulators on the arm for the primary lines, clear of the
    // pole: two at the ends and one part way out on the +X side.
    let arm_top = arm_y + arm_half[1];
    for x in [-1.05, 0.42, 1.05] {
        let base = DVec3::new(m(x), arm_top, arm_z);
        // The steel pin under it.
        hardware.push(lathe(
            base,
            DVec3::Y,
            &[(0.0, m(0.03)), (m(0.012), m(0.022)), (m(0.07), m(0.012))],
            8,
            false,
        ));
        let (rings, top, color, material) = if wood {
            (
                sheds(m(0.05), m(0.16), m(0.03), m(0.068), 2),
                m(0.16),
                PORCELAIN,
                Material::SmoothPlastic,
            )
        } else {
            (
                sheds(m(0.04), m(0.32), m(0.022), m(0.058), 5),
                m(0.32),
                POLYMER,
                Material::SmoothPlastic,
            )
        };
        put(
            &mut parts,
            Part::new(
                "UtilityInsulators",
                lathe(base, DVec3::Y, &rings, 12, false),
                material,
                color,
            ),
        );
        points.push(WirePoint {
            wire: Wire::Primary,
            at: base + DVec3::Y * (top - m(0.01)),
        });
    }

    // The neutral on a spool on a clevis bracket, on the +X side.
    let neutral_y = arm_y - m(1.1);
    let spool = |hardware: &mut Vec<_>, parts: &mut Vec<Part>, y: f64| {
        let r = radius_at(&size, y);
        let out = r + m(0.1);
        hardware.push(bar(
            DVec3::new(r - m(0.01), y + m(0.05), 0.0),
            DVec3::new(out + m(0.03), y + m(0.05), 0.0),
            m(0.04),
            m(0.008),
            DVec3::Y,
            m(0.002),
        ));
        hardware.push(bar(
            DVec3::new(r - m(0.01), y - m(0.05), 0.0),
            DVec3::new(out + m(0.03), y - m(0.05), 0.0),
            m(0.04),
            m(0.008),
            DVec3::Y,
            m(0.002),
        ));
        let spool_rings = [
            (-m(0.045), m(0.03)),
            (-m(0.04), m(0.042)),
            (-m(0.02), m(0.042)),
            (-m(0.012), m(0.028)),
            (m(0.012), m(0.028)),
            (m(0.02), m(0.042)),
            (m(0.04), m(0.042)),
            (m(0.045), m(0.03)),
        ];
        put(
            parts,
            Part::new(
                "UtilityInsulators",
                lathe(
                    DVec3::new(out, y - m(0.045), 0.0),
                    DVec3::Y,
                    &spool_rings
                        .iter()
                        .map(|&(a, b)| (a + m(0.045), b))
                        .collect::<Vec<_>>(),
                    10,
                    false,
                ),
                Material::SmoothPlastic,
                if wood { BROWN_GLAZE } else { PORCELAIN },
            ),
        );
        DVec3::new(out + m(0.028), y, 0.0)
    };
    points.push(WirePoint {
        wire: Wire::Neutral,
        at: spool(&mut hardware, &mut parts, neutral_y),
    });

    // The secondary rack: a steel strap with three spools, lower down.
    let rack_top = arm_y - m(2.1);
    let r_rack = radius_at(&size, rack_top);
    hardware.push(bar(
        DVec3::new(r_rack + m(0.006), rack_top + m(0.1), 0.0),
        DVec3::new(r_rack + m(0.006), rack_top - m(0.55), 0.0),
        m(0.05),
        m(0.012),
        DVec3::X,
        m(0.003),
    ));
    for k in 0..3 {
        let y = rack_top - m(0.2) * k as f64;
        points.push(WirePoint {
            wire: Wire::Secondary,
            at: spool(&mut hardware, &mut parts, y),
        });
    }

    // Two phone or cable lines on through-bolt clamps, lower again.
    for y in [m(5.9), m(5.5)] {
        let r = radius_at(&size, y);
        hardware.push(bevel_box(
            DVec3::new(r + m(0.03), y, 0.0),
            axes,
            [m(0.035), m(0.05), m(0.03)],
            m(0.006),
            false,
        ));
        points.push(WirePoint {
            wire: Wire::Telecom,
            at: DVec3::new(r + m(0.075), y - m(0.04), 0.0),
        });
    }

    // The ground wire in its guard up the back (+Z), then bare up to the
    // neutral, and the pole tag on the road side (-X).
    let guard_top = m(2.4);
    let r_guard = radius_at(&size, guard_top / 2.0);
    put(
        &mut parts,
        Part::new(
            "UtilityGroundGuards",
            bevel_box(
                DVec3::new(0.0, guard_top / 2.0 - m(0.1), r_guard + m(0.012)),
                axes,
                [m(0.022), guard_top / 2.0 + m(0.1), m(0.012)],
                m(0.006),
                false,
            ),
            Material::Plastic,
            MOLDING,
        ),
    );
    let mut ground_wire = Vec::new();
    for k in 0..=6 {
        let y = guard_top + (neutral_y - guard_top) * k as f64 / 6.0;
        ground_wire.push(DVec3::new(0.0, y, radius_at(&size, y) + m(0.006)));
    }
    let neutral_at = points[3].at;
    ground_wire.push(DVec3::new(
        neutral_at.x * 0.5,
        neutral_y - m(0.05),
        radius_at(&size, neutral_y) * 0.7,
    ));
    ground_wire.push(neutral_at - DVec3::X * m(0.03));
    hardware.push(tube(&ground_wire, m(0.005), 5));
    let tag_y = m(1.7);
    put(
        &mut parts,
        Part::new(
            "UtilityPoleTags",
            bevel_box(
                DVec3::new(-radius_at(&size, tag_y) - m(0.003), tag_y, 0.0),
                [DVec3::Z, DVec3::Y, DVec3::NEG_X],
                [m(0.045), m(0.055), m(0.003)],
                m(0.002),
                false,
            ),
            Material::Metal,
            TAG,
        ),
    );

    if transformer {
        transformer_parts(&size, arm_y, arm_z, &points, &mut parts, &mut hardware);
    }

    for body in hardware {
        put(
            &mut parts,
            Part::new("UtilityHardware", body, Material::Metal, GALVANIZED),
        );
    }
    Pole {
        parts,
        points,
        guy: DVec3::new(0.0, arm_y - m(0.25), 0.0),
    }
}

/// A pole-mounted transformer on the pole's -X side below the arm: a can
/// with its lid, a primary bushing on top fed through a fused cutout on
/// the arm from the nearest primary line, three low-voltage bushings on
/// its side and leads round to the secondary rack.
fn transformer_parts(
    size: &Size,
    arm_y: f64,
    arm_z: f64,
    points: &[WirePoint],
    parts: &mut Vec<Part>,
    hardware: &mut Vec<axcenity_mesh_edit::profile::Body>,
) {
    let top = arm_y - m(1.05);
    let can_h = m(0.85);
    let can_r = m(0.22);
    let r_pole = radius_at(size, top - can_h / 2.0);
    let x = -(r_pole + m(0.1) + can_r);
    let foot = DVec3::new(x, top - can_h, 0.0);
    let rings = [
        (0.0, can_r * 0.86),
        (m(0.02), can_r * 0.97),
        (m(0.03), can_r),
        (can_h - m(0.06), can_r),
        (can_h - m(0.055), can_r * 1.05),
        (can_h - m(0.03), can_r * 1.05),
        (can_h - m(0.025), can_r * 0.96),
        (can_h + m(0.02), can_r * 0.75),
        (can_h + m(0.035), 0.0),
    ];
    put(
        parts,
        Part::new(
            "UtilityTransformers",
            lathe(foot, DVec3::Y, &rings, 18, false),
            Material::Metal,
            TRANSFORMER,
        ),
    );
    // Its hanger brackets to the pole.
    for y in [top - m(0.18), top - can_h + m(0.18)] {
        hardware.push(bar(
            DVec3::new(-r_pole + m(0.01), y, 0.0),
            DVec3::new(x + can_r * 0.9, y, 0.0),
            m(0.09),
            m(0.012),
            DVec3::Y,
            m(0.003),
        ));
    }
    // The primary bushing on the lid.
    let bushing_base = foot + DVec3::Y * (can_h + m(0.02)) + DVec3::X * (-can_r * 0.35);
    put(
        parts,
        Part::new(
            "UtilityInsulators",
            lathe(
                bushing_base,
                DVec3::Y,
                &sheds(0.0, m(0.13), m(0.022), m(0.045), 3),
                10,
                false,
            ),
            Material::SmoothPlastic,
            BROWN_GLAZE,
        ),
    );
    // The low-voltage bushings on the can's side, facing away from the
    // pole.
    let mut low = Vec::new();
    for k in 0..3 {
        let z = m(0.1) * (k as f64 - 1.0);
        let base = DVec3::new(x - can_r * 0.97, top - m(0.2), z);
        put(
            parts,
            Part::new(
                "UtilityInsulators",
                lathe(
                    base,
                    DVec3::NEG_X,
                    &[
                        (0.0, m(0.025)),
                        (m(0.05), m(0.02)),
                        (m(0.06), m(0.012)),
                        (m(0.07), 0.0),
                    ],
                    8,
                    false,
                ),
                Material::SmoothPlastic,
                BROWN_GLAZE,
            ),
        );
        low.push(base - DVec3::X * m(0.065));
    }
    // The fused cutout on a bracket under the arm's -X end: a porcelain
    // body and a black fuse tube hanging at an angle.
    let primary = points[0].at;
    let cutout = DVec3::new(primary.x * 0.72, arm_y - m(0.35), arm_z - m(0.1));
    hardware.push(bar(
        DVec3::new(cutout.x, arm_y - m(0.06), arm_z),
        cutout + DVec3::Z * m(0.02),
        m(0.04),
        m(0.01),
        DVec3::NEG_X,
        m(0.002),
    ));
    put(
        parts,
        Part::new(
            "UtilityInsulators",
            lathe(
                cutout - DVec3::Y * m(0.12),
                DVec3::new(0.25, 1.0, 0.0).normalize(),
                &sheds(0.0, m(0.28), m(0.022), m(0.05), 4),
                10,
                false,
            ),
            Material::SmoothPlastic,
            PORCELAIN,
        ),
    );
    let fuse_top = cutout + DVec3::new(-m(0.02), m(0.16), -m(0.07));
    let fuse_foot = cutout + DVec3::new(m(0.06), -m(0.16), -m(0.07));
    put(
        parts,
        Part::new(
            "UtilityFuses",
            tube(&[fuse_foot, fuse_top], m(0.02), 8),
            Material::Plastic,
            FUSE,
        ),
    );
    // The leads: the line to the cutout's top, the cutout's foot to the
    // bushing, and the low side round the pole to the secondary rack.
    let mut leads = vec![
        tube(
            &[
                primary - DVec3::Y * m(0.02),
                primary.lerp(fuse_top, 0.5) + DVec3::Y * m(0.08),
                fuse_top,
            ],
            m(0.006),
            5,
        ),
        tube(
            &[
                fuse_foot,
                fuse_foot.lerp(bushing_base, 0.5) - DVec3::Y * m(0.15),
                bushing_base + DVec3::Y * m(0.14),
            ],
            m(0.006),
            5,
        ),
    ];
    // The low side: each lead drops from its bushing below the can, then
    // runs under the pole's front to its spool on the rack, sagging a
    // little as a slack lead does.
    for (k, &from) in low.iter().enumerate() {
        let to = points[4 + k].at - DVec3::X * m(0.02);
        let r = radius_at(size, to.y);
        let drop = DVec3::new(
            from.x - m(0.03),
            foot.y - m(0.12) - m(0.05) * k as f64,
            from.z,
        );
        let front = -r - m(0.06) - m(0.025) * k as f64;
        leads.push(tube(
            &[
                from,
                from - DVec3::X * m(0.04) - DVec3::Y * m(0.08),
                drop,
                DVec3::new(drop.x * 0.5, drop.y - m(0.08), front),
                DVec3::new(-r * 0.2, (drop.y + to.y) / 2.0 - m(0.1), front),
                DVec3::new(r * 0.9, to.y - m(0.06), front * 0.6),
                to,
            ],
            super::wires::LINE_RADIUS,
            5,
        ));
    }
    for lead in leads {
        put(
            parts,
            Part::new("UtilityLines", lead, Material::Metal, super::wires::BARE),
        );
    }
}

/// The pole's guy wire from `pole.guy` to `anchor` (the anchor rod's eye
/// at the ground, both in the world), as world parts: the strand, its
/// bolt on the pole, its yellow guard over the lowest 2.4 m, and the
/// anchor rod.
pub fn guy_parts(attach: DVec3, anchor: DVec3, parts: &mut Vec<Part>) {
    let way = (anchor - attach).normalize_or_zero();
    if way == DVec3::ZERO {
        return;
    }
    put(
        parts,
        Part::new(
            "UtilityGuys",
            tube(&[attach, anchor], super::wires::GUY_RADIUS, 5),
            Material::Metal,
            GALVANIZED,
        ),
    );
    let length = attach.distance(anchor);
    let guard = m(2.4).min(length * 0.5);
    put(
        parts,
        Part::new(
            "UtilityGuyGuards",
            lathe(
                anchor - way * m(0.15),
                -way,
                &[
                    (0.0, m(0.03)),
                    (m(0.04), m(0.042)),
                    (guard, m(0.042)),
                    (guard + m(0.03), m(0.025)),
                ],
                10,
                false,
            ),
            Material::Plastic,
            Color3::new(0.95, 0.76, 0.08),
        ),
    );
    put(
        parts,
        Part::new(
            "UtilityGuys",
            tube(&[anchor, anchor + way * m(0.8)], m(0.012), 6),
            Material::Metal,
            GALVANIZED,
        ),
    );
    put(
        parts,
        Part::new(
            "UtilityGuys",
            lathe(
                anchor - DVec3::Y * m(0.02),
                DVec3::Y,
                &[(0.0, m(0.06)), (m(0.04), m(0.05)), (m(0.06), 0.0)],
                8,
                false,
            ),
            Material::Metal,
            GALVANIZED,
        ),
    );
}

/// The name of a standing pole's point its guy wire is fixed to (no line
/// is strung from it).
pub const GUY_POINT: &str = "Guy";

/// A pole placed on its own: its parts and its line points, named for
/// their lines (`Primary1`… `Neutral`, `Secondary1`…, `Telecom1`…), for
/// the editor to put an Attachment at each, and where a guy wire is fixed
/// to it ([`GUY_POINT`]).
pub fn fixture(kind: PoleKind, transformer: bool) -> Fixture {
    let pole = pole(kind, transformer);
    let mut counts = [0usize; 4];
    let points = pole
        .points
        .iter()
        .map(|point| {
            let index = point.wire as usize;
            counts[index] += 1;
            let name = match point.wire {
                Wire::Neutral => "Neutral".to_owned(),
                wire => format!("{}{}", wire.name(), counts[index]),
            };
            (name, point.at)
        })
        .chain([(GUY_POINT.to_owned(), pole.guy)])
        .collect();
    Fixture {
        parts: pole.parts,
        points,
        lights: Vec::new(),
    }
}

/// `pole` carried to `place` in the world: its parts and its line
/// points.
pub fn placed(pole: &Pole, place: &Place) -> (Vec<Part>, Vec<WirePoint>) {
    let parts = pole
        .parts
        .iter()
        .map(|part| Part {
            body: place.body(&part.body),
            ..part.clone()
        })
        .collect();
    let points = pole
        .points
        .iter()
        .map(|point| WirePoint {
            wire: point.wire,
            at: place.point(point.at),
        })
        .collect();
    (parts, points)
}
