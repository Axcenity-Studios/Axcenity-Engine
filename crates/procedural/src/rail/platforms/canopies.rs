//! A platform's canopy, over the middle 40% of a platform 40 m or longer,
//! in one of two styles drawn from station photos:
//!
//! - **Modern**: steel columns of 160 mm box section every 6 m, 2.6 m
//!   back from the edge, each carrying a tapered arm out both ways under
//!   a profiled steel roof that falls from 3.55 m at its front to 3.3 m at
//!   its back, on four purlins; a deep painted fascia along its front and
//!   ends, a box gutter at its back with a downpipe on every other column,
//!   and a light batten in each bay.
//! - **Traditional**: round cast-iron columns with a base and a capital
//!   every 4.5 m down the platform's middle, curved brackets up to a
//!   beam on them and cross beams, a slate roof pitched both ways from a
//!   ridge at 3.75 m to eaves at 3.35 m, boarded underneath, and along
//!   each eave and across each end a valance of painted boards cut to a
//!   point; a lantern hung in each bay.

use axcenity_core::{Color3, Material};
use glam::{DVec2, DVec3};

use super::super::{Piece, brick, put, u};
use super::{DEPTH, Side, prism, sweep};
use crate::street_kit::shapes;

/// Which canopy a station's platforms have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Canopy {
    None,
    /// Steel and profiled sheet.
    #[default]
    Modern,
    /// Cast iron, slate and a boarded valance.
    Traditional,
}

impl Canopy {
    pub const NAMES: [&'static str; 3] = ["None", "Modern", "Traditional"];

    pub fn from_name(name: &str) -> Canopy {
        match name {
            "None" => Canopy::None,
            "Traditional" => Canopy::Traditional,
            _ => Canopy::Modern,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Canopy::None => "None",
            Canopy::Modern => "Modern",
            Canopy::Traditional => "Traditional",
        }
    }
}

/// What a canopy covers, for what stands under it: from and to along the
/// line, where its columns stand along it, and how high under it a clock can hang (metres over the top).
pub(super) struct Covered {
    pub from: f64,
    pub to: f64,
    pub columns: Vec<f64>,
    pub hang: f64,
}

const STEEL: Color3 = Color3::new(0.24, 0.27, 0.29);
const SHEET: Color3 = Color3::new(0.5, 0.52, 0.53);
const FASCIA: Color3 = Color3::new(0.17, 0.22, 0.28);
const GUTTER: Color3 = Color3::new(0.2, 0.21, 0.22);
const LIGHT: Color3 = Color3::new(0.96, 0.95, 0.9);
const IRON: Color3 = Color3::new(0.7, 0.71, 0.68);
const SLATE: Color3 = Color3::new(0.29, 0.3, 0.32);
const CREAM: Color3 = Color3::new(0.88, 0.86, 0.78);

/// The canopy `style` over platform `p`, if it's long enough for one.
pub(super) fn lay(p: &Side, style: Canopy, pieces: &mut Vec<Piece>) -> Option<Covered> {
    let long = p.to - p.from;
    if style == Canopy::None || long < u(40.0) {
        return None;
    }
    let middle = (p.from + p.to) / 2.0;
    let (from, to) = (middle - long * 0.2, middle + long * 0.2);
    Some(match style {
        Canopy::Traditional => traditional(p, from, to, pieces),
        _ => modern(p, from, to, pieces),
    })
}

/// Where `count` columns stand between `from` and `to`, half a bay in
/// from each end.
fn columns(from: f64, to: f64, spacing: f64) -> Vec<f64> {
    let count = ((to - from) / u(spacing)).round().max(1.0) as usize;
    let bay = (to - from) / count as f64;
    (0..count).map(|i| from + bay * (i as f64 + 0.5)).collect()
}

fn modern(p: &Side, from: f64, to: f64, pieces: &mut Vec<Piece>) -> Covered {
    const COLUMN_X: f64 = 2.6;
    let (front, back) = (0.25, DEPTH - 0.03);
    // The roof's top over the platform, `x` metres back from its edge.
    let roof = |x: f64| 3.55 + (3.3 - 3.55) * (x - front) / (back - front);
    let base = |s: f64| p.top(s);
    let rows = p.rows(from, to);
    let (mut steel, mut sheet, mut fascia, mut gutters, mut lights) = Default::default();
    let column_alongs = columns(from, to, 6.0);
    // The roof sheet and its ribs down the slope, every 0.25 m.
    let thick = 0.05;
    sweep(
        &mut sheet,
        p,
        &rows,
        &[
            (front, roof(front) - thick),
            (back, roof(back) - thick),
            (back, roof(back)),
            (front, roof(front)),
        ],
        base,
    );
    let ribs = ((to - from) / u(0.25)).floor() as usize;
    for k in 0..=ribs {
        let along = from + (to - from) * k as f64 / ribs.max(1) as f64;
        let (Some(a), Some(b)) = (
            p.point(along, front + 0.02, roof(front + 0.02) + 0.015),
            p.point(along, back - 0.02, roof(back - 0.02) + 0.015),
        ) else {
            continue;
        };
        shapes::add(
            &mut sheet,
            shapes::bar(a, b, u(0.035), u(0.03), DVec3::Y, 0.0),
        );
    }
    // Four purlins under it.
    for x in [0.45, 1.5, COLUMN_X, 3.7] {
        let h = roof(x) - thick;
        sweep(
            &mut steel,
            p,
            &rows,
            &[
                (x - 0.04, h - 0.14),
                (x + 0.04, h - 0.14),
                (x + 0.04, h),
                (x - 0.04, h),
            ],
            base,
        );
    }
    // The fascia along its front, and the box gutter along its back.
    let (f0, f1) = (front - 0.04, front);
    sweep(
        &mut fascia,
        p,
        &rows,
        &[
            (f0, roof(front) - 0.38),
            (f1, roof(front) - 0.38),
            (f1, roof(front) + 0.06),
            (f0, roof(front) + 0.06),
        ],
        base,
    );
    let g = roof(back);
    sweep(
        &mut gutters,
        p,
        &rows,
        &[
            (back, g - 0.16),
            (back + 0.15, g - 0.16),
            (back + 0.15, g + 0.02),
            (back, g + 0.02),
        ],
        base,
    );
    // Across each end, the fascia too.
    for (along, sign) in [(from, -1.0), (to, 1.0)] {
        let (Some(at), Some((way, out))) = (p.point(along, 0.0, 0.0), p.axes(along)) else {
            continue;
        };
        let outline = [
            DVec2::new(front, roof(front) - 0.3),
            DVec2::new(back, roof(back) - 0.3),
            DVec2::new(back, roof(back) + 0.06),
            DVec2::new(front, roof(front) + 0.06),
        ];
        prism(
            &mut fascia,
            at + way * (sign * u(0.02)),
            (out, DVec3::Y, way),
            &outline,
            u(0.04),
        );
    }
    // Each column, its arm out both ways, a light batten in each bay.
    for (i, &along) in column_alongs.iter().enumerate() {
        let (Some(foot), Some((way, out)), Some(at)) = (
            p.point(along, COLUMN_X, 0.0),
            p.axes(along),
            p.point(along, 0.0, 0.0),
        ) else {
            continue;
        };
        let arm_top = |x: f64| roof(x) - thick - 0.14;
        shapes::add(
            &mut steel,
            shapes::bar(
                foot,
                foot + DVec3::Y * u(arm_top(COLUMN_X) - 0.2),
                u(0.16),
                u(0.16),
                way,
                u(0.005),
            ),
        );
        brick(
            &mut steel,
            foot + DVec3::Y * u(0.01),
            [way, DVec3::Y, out],
            [u(0.18), u(0.01), u(0.18)],
        );
        // The steel collides as its columns only: without pieces of its
        // own it would be one hull over the whole canopy, which shuts
        // anyone under it in.
        let height = u(arm_top(COLUMN_X) - 0.2);
        steel.pieces.extend(
            shapes::bevel_box(
                foot + DVec3::Y * (height / 2.0),
                [way, DVec3::Y, out],
                [u(0.08), height / 2.0, u(0.08)],
                0.0,
                true,
            )
            .pieces,
        );
        let outline = [
            DVec2::new(front + 0.05, arm_top(front + 0.05) - 0.1),
            DVec2::new(COLUMN_X, arm_top(COLUMN_X) - 0.42),
            DVec2::new(back - 0.05, arm_top(back - 0.05) - 0.1),
            DVec2::new(back - 0.05, arm_top(back - 0.05)),
            DVec2::new(front + 0.05, arm_top(front + 0.05)),
        ];
        prism(&mut steel, at, (out, DVec3::Y, way), &outline, u(0.12));
        if i % 2 == 0 {
            let (Some(top), Some(low)) = (
                p.point(along, back + 0.075, g - 0.16),
                p.point(along, back + 0.075, 0.05),
            ) else {
                continue;
            };
            shapes::add(&mut gutters, shapes::tube(&[top, low], u(0.04), 8));
        }
    }
    let bay = (to - from) / column_alongs.len().max(1) as f64;
    for &along in &column_alongs {
        for x in [1.0, 3.2] {
            let Some(at) = p.point(along + bay / 2.0, x, roof(x) - thick - 0.17) else {
                continue;
            };
            if along + bay / 2.0 > to {
                continue;
            }
            let Some((way, out)) = p.axes(along) else {
                continue;
            };
            brick(
                &mut lights,
                at,
                [way, DVec3::Y, out],
                [u(0.75), u(0.02), u(0.04)],
            );
        }
    }
    put(pieces, "CanopySteel", steel, (Material::Plastic, STEEL));
    put(pieces, "CanopyRoof", sheet, (Material::Metal, SHEET));
    put(
        pieces,
        "CanopyFascia",
        fascia,
        (Material::SmoothPlastic, FASCIA),
    );
    put(
        pieces,
        "CanopyGutters",
        gutters,
        (Material::Plastic, GUTTER),
    );
    put(pieces, "CanopyLights", lights, (Material::Neon, LIGHT));
    Covered {
        from,
        to,
        columns: column_alongs,
        hang: roof(1.3) - thick - 0.14,
    }
}

fn traditional(p: &Side, from: f64, to: f64, pieces: &mut Vec<Piece>) -> Covered {
    const COLUMN_X: f64 = 2.2;
    const RIDGE: f64 = 3.78;
    const EAVE: f64 = 3.36;
    let (front, back) = (0.3, DEPTH + 0.05);
    // The roof's top over the platform, `x` metres back from its edge.
    let roof = |x: f64| {
        let t = if x < COLUMN_X {
            (x - front) / (COLUMN_X - front)
        } else {
            (back - x) / (back - COLUMN_X)
        };
        EAVE + (RIDGE - EAVE) * t.clamp(0.0, 1.0)
    };
    let base = |s: f64| p.top(s);
    let rows = p.rows(from, to);
    let (mut iron, mut slate, mut soffit, mut valance, mut gutters, mut glass) = Default::default();
    let column_alongs = columns(from, to, 4.5);
    // The slate roof both ways from its ridge, boarded under.
    let thick = 0.06;
    for (a, b) in [(front, COLUMN_X), (COLUMN_X, back)] {
        sweep(
            &mut slate,
            p,
            &rows,
            &[
                (a, roof(a)),
                (b, roof(b)),
                (b, roof(b) + thick),
                (a, roof(a) + thick),
            ],
            base,
        );
        sweep(
            &mut soffit,
            p,
            &rows,
            &[
                (a, roof(a) - 0.03),
                (b, roof(b) - 0.03),
                (b, roof(b)),
                (a, roof(a)),
            ],
            base,
        );
    }
    // The beam along the columns' tops, and a half-round gutter along
    // each eave.
    let beam = EAVE - 0.18;
    sweep(
        &mut iron,
        p,
        &rows,
        &[
            (COLUMN_X - 0.09, beam - 0.24),
            (COLUMN_X + 0.09, beam - 0.24),
            (COLUMN_X + 0.09, beam),
            (COLUMN_X - 0.09, beam),
        ],
        base,
    );
    for (x, out) in [(front, -1.0), (back, 1.0)] {
        let h = roof(x);
        let section: Vec<(f64, f64)> = (0..=6)
            .map(|i| {
                let a = std::f64::consts::PI * (1.0 + i as f64 / 6.0);
                (x + out * (0.07 + 0.07 * a.cos()), h + 0.07 * a.sin())
            })
            .collect();
        sweep(&mut gutters, p, &rows, &section, base);
    }
    // The valance along each eave: a rail and the boards hung from it.
    let board_top = EAVE + 0.04;
    let tip = board_top - 0.72;
    let dagger = |w: f64| {
        [
            DVec2::new(-w / 2.0, tip + 0.16),
            DVec2::new(0.0, tip),
            DVec2::new(w / 2.0, tip + 0.16),
            DVec2::new(w / 2.0, board_top),
            DVec2::new(-w / 2.0, board_top),
        ]
    };
    for x in [front - 0.03, back + 0.03] {
        sweep(
            &mut valance,
            p,
            &rows,
            &[
                (x - 0.015, board_top - 0.12),
                (x + 0.015, board_top - 0.12),
                (x + 0.015, board_top + 0.06),
                (x - 0.015, board_top + 0.06),
            ],
            base,
        );
        let count = ((to - from) / u(0.15)).floor().max(1.0) as usize;
        for k in 0..count {
            let along = from + (to - from) * (k as f64 + 0.5) / count as f64;
            let (Some(at), Some((way, out))) = (p.point(along, x, 0.0), p.axes(along)) else {
                continue;
            };
            prism(
                &mut valance,
                at,
                (way, DVec3::Y, out),
                &dagger(0.135),
                u(0.022),
            );
        }
    }
    // Across each end: the gable boarded in and its own valance.
    for (along, sign) in [(from, -1.0), (to, 1.0)] {
        let (Some(at), Some((way, out))) = (p.point(along, 0.0, 0.0), p.axes(along)) else {
            continue;
        };
        let end = at + way * (sign * u(0.03));
        prism(
            &mut valance,
            end,
            (out, DVec3::Y, way),
            &[
                DVec2::new(front, board_top),
                DVec2::new(back, board_top),
                DVec2::new(COLUMN_X, RIDGE + thick),
            ],
            u(0.025),
        );
        let count = ((back - front) / 0.15).floor() as usize;
        for k in 0..count {
            let x = front + (back - front) * (k as f64 + 0.5) / count as f64;
            let shifted = end + out * u(x) + way * (sign * u(0.01));
            prism(
                &mut valance,
                shifted,
                (out, DVec3::Y, way),
                &dagger(0.135),
                u(0.022),
            );
        }
    }
    // The columns, cast with a base and a capital; curved brackets up to
    // the beam and a cross beam to each eave; a lantern in each bay.
    let rings: Vec<(f64, f64)> = [
        (0.0, 0.17),
        (0.22, 0.17),
        (0.25, 0.12),
        (0.36, 0.085),
        (0.42, 0.07),
        (beam - 0.42, 0.062),
        (beam - 0.38, 0.09),
        (beam - 0.32, 0.09),
        (beam - 0.3, 0.13),
        (beam - 0.24, 0.13),
    ]
    .iter()
    .map(|&(h, r)| (u(h), u(r)))
    .collect();
    for &along in &column_alongs {
        let Some(foot) = p.point(along, COLUMN_X, 0.0) else {
            continue;
        };
        shapes::add(&mut iron, shapes::lathe(foot, DVec3::Y, &rings, 16, true));
        let at = |x: f64, h: f64| p.point(along, x, h);
        let (Some(a), Some(b)) = (at(front + 0.05, EAVE - 0.06), at(back - 0.05, EAVE - 0.06))
        else {
            continue;
        };
        shapes::add(
            &mut iron,
            shapes::bar(a, b, u(0.08), u(0.16), DVec3::Y, 0.0),
        );
        for sign in [-1.0, 1.0] {
            let centre = DVec2::new(COLUMN_X + sign * 0.6, beam - 0.84);
            let arc: Vec<DVec3> = (0..=10)
                .filter_map(|i| {
                    let t = i as f64 / 10.0 * std::f64::consts::FRAC_PI_2;
                    let q = centre + DVec2::new(-sign * 0.6 * t.cos(), 0.6 * t.sin());
                    at(q.x, q.y)
                })
                .collect();
            shapes::add(&mut iron, shapes::tube(&arc, u(0.025), 6));
            let ring_middle = centre + DVec2::new(-sign * 0.2, 0.42);
            let ring: Vec<DVec3> = (0..=12)
                .filter_map(|i| {
                    let t = i as f64 / 12.0 * std::f64::consts::TAU;
                    let q = ring_middle + DVec2::new(0.1 * t.cos(), 0.1 * t.sin());
                    at(q.x, q.y)
                })
                .collect();
            shapes::add(&mut iron, shapes::tube(&ring, u(0.015), 5));
        }
    }
    let bay = (to - from) / column_alongs.len().max(1) as f64;
    for &along in &column_alongs {
        let middle = along + bay / 2.0;
        if middle > to {
            continue;
        }
        let (Some(hook), Some(lamp), Some((way, out))) = (
            p.point(middle, 1.2, roof(1.2) - 0.03),
            p.point(middle, 1.2, 2.75),
            p.axes(middle),
        ) else {
            continue;
        };
        shapes::add(
            &mut iron,
            shapes::tube(&[hook, lamp + DVec3::Y * u(0.2)], u(0.012), 5),
        );
        // A lantern: a cap, glass and a foot.
        let axes = [way, DVec3::Y, out];
        brick(
            &mut iron,
            lamp + DVec3::Y * u(0.17),
            axes,
            [u(0.13), u(0.03), u(0.13)],
        );
        brick(&mut glass, lamp, axes, [u(0.1), u(0.14), u(0.1)]);
        brick(
            &mut iron,
            lamp - DVec3::Y * u(0.16),
            axes,
            [u(0.07), u(0.02), u(0.07)],
        );
    }
    put(pieces, "CanopyColumns", iron, (Material::Plastic, IRON));
    put(pieces, "CanopyRoof", slate, (Material::Slate, SLATE));
    put(
        pieces,
        "CanopySoffit",
        soffit,
        (Material::WoodPlanks, CREAM),
    );
    put(
        pieces,
        "CanopyValance",
        valance,
        (Material::SmoothPlastic, CREAM),
    );
    put(
        pieces,
        "CanopyGutters",
        gutters,
        (Material::Plastic, Color3::new(0.18, 0.19, 0.2)),
    );
    put(pieces, "CanopyLights", glass, (Material::Neon, LIGHT));
    Covered {
        from,
        to,
        columns: column_alongs,
        hang: beam - 0.24,
    }
}
