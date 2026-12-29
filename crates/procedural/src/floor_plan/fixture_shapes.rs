//! Pieces modeled in centimetres at their real size and turned onto a
//! wall's outside face: what's by a door ([`super::door_details`]) and
//! the fixtures on a wall ([`super::wall_fixtures`]). A [`Face`] is the
//! wall's face, a [`Piece`] one piece's anchor on it; the bodies are
//! made with `mesh_edit::profile` (extrude, revolve and sweep).

use std::sync::Arc;

use axcenity_mesh_edit::profile::{self, Body, Edge, Extrusion, Joins, Sweep};
use glam::{DQuat, DVec2, DVec3};

use super::*;

/// Units in a centimetre.
pub(super) const CM: f32 = 0.01 / 0.35;
/// Units in a metre.
pub(super) const M: f32 = 1.0 / 0.35;

/// A wall's outside face, seen from outside: `x` to the right along it,
/// `out` out of it, `origin` on it (beside a door, level with the door's
/// middle and floor).
#[derive(Clone, Copy, Debug)]
pub(super) struct Face {
    pub origin: Vec2,
    pub x: Vec2,
    pub out: Vec2,
}

impl Face {
    /// The point `u` units right of the origin, `y` up and `z` out of
    /// the face, on the plan.
    pub fn at(&self, u: f32, y: f32, z: f32) -> Vec3 {
        let p = self.origin + self.x * u + self.out * z;
        Vec3::new(p.x, y, p.y)
    }

    /// The turn taking a box's X along the face (right), its Z out.
    pub fn turn(&self) -> Quat {
        Quat::from_rotation_y((-self.x.y).atan2(self.x.x))
    }
}

/// One piece's anchor on the face: `u` right of its origin, `y` up.
pub(super) struct Piece {
    pub face: Face,
    pub u: f32,
    pub y: f32,
}

impl Piece {
    /// A box `size` cm (across, up, out) round the point `at` cm from the
    /// anchor (right, up, out of the wall).
    pub fn cube(&self, name: &'static str, at: [f32; 3], size: [f32; 3], look: &Look) -> Block {
        Block {
            name,
            center: self
                .face
                .at(self.u + at[0] * CM, self.y + at[1] * CM, at[2] * CM),
            rotation: self.face.turn(),
            size: Vec3::from_array(size) * CM,
            look: look.clone(),
        }
    }

    /// `body` (modeled in cm round the anchor, turned by `turn` first:
    /// X right, Y up, Z out of the wall) as a solid block.
    pub fn solid(
        &self,
        name: &'static str,
        mut body: Body,
        turn: DQuat,
        look: &Look,
    ) -> Option<Block> {
        let Look::Part {
            material,
            color,
            variant,
            ..
        } = look
        else {
            return None;
        };
        let face = self.face.turn().as_dquat() * turn;
        let anchor = self.face.at(self.u, self.y, 0.0);
        let place = |p: &mut [f32; 3]| {
            let local = face * DVec3::from(p.map(f64::from)) * CM as f64;
            *p = (anchor + local.as_vec3()).into();
        };
        body.positions.iter_mut().for_each(place);
        body.pieces.iter_mut().flatten().for_each(place);
        for n in &mut body.normals {
            *n = (face * DVec3::from(n.map(f64::from))).as_vec3().into();
        }
        // Round its box's centre, as a MeshPart's model is.
        let (low, high) = body.positions.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(low, high), &p| (low.min(p.into()), high.max(p.into())),
        );
        if low.x > high.x {
            return None;
        }
        let center = (low + high) / 2.0;
        let around = |p: &mut [f32; 3]| *p = (Vec3::from(*p) - center).into();
        body.positions.iter_mut().for_each(around);
        body.pieces.iter_mut().flatten().for_each(around);
        Some(Block {
            name,
            center,
            rotation: Quat::IDENTITY,
            size: (high - low).max(Vec3::splat(0.01)),
            look: Look::Swept(Arc::new(crate::building::Swept {
                body,
                path: Vec::new(),
                closed: false,
                material: *material,
                color: *color,
                variant: variant.clone(),
                transparency: 0.0,
                wire: None,
                dull: false,
            })),
        })
    }
}

/// Lying a solid modeled rising along Y down flat on the wall: its Y out
/// of the wall, its Z down.
pub(super) fn flat() -> DQuat {
    DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2)
}

/// A rounded rectangle `w` by `h` cm round (0, 0), its corners `r` round.
pub(super) fn rounded(w: f32, h: f32, r: f32) -> Vec<DVec2> {
    let (w, h) = (f64::from(w) / 2.0, f64::from(h) / 2.0);
    let r = f64::from(r).clamp(0.01, w.min(h) - 0.001);
    let mut points = Vec::new();
    for (cx, cy, from) in [
        (w - r, h - r, 0.0),
        (-w + r, h - r, 90.0),
        (-w + r, -h + r, 180.0),
        (w - r, -h + r, 270.0),
    ] {
        for step in 0..=8 {
            let a = (from + f64::from(step) * 90.0 / 8.0_f64).to_radians();
            points.push(DVec2::new(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    points
}

/// A square `side` cm across round (0, 0), anticlockwise.
pub(super) fn square(side: f32) -> Vec<DVec2> {
    let h = f64::from(side) / 2.0;
    vec![
        DVec2::new(h, h),
        DVec2::new(-h, h),
        DVec2::new(-h, -h),
        DVec2::new(h, -h),
    ]
}

/// A plate of `outline` lying on the wall, from `z0` to `z1` cm out, its
/// front edge rounded `fillet` cm.
pub(super) fn plate(outline: Vec<DVec2>, z0: f32, z1: f32, fillet: f32) -> Option<Body> {
    profile::extrude(
        &[outline],
        &Extrusion {
            bottom: f64::from(z0),
            top: f64::from(z1),
            top_edge: if fillet > 0.0 {
                Edge::Fillet(f64::from(fillet))
            } else {
                Edge::Sharp
            },
            ..Extrusion::default()
        },
    )
    .ok()
}

/// A round solid of `section` (radius, height; cm, top first, see
/// [`profile::revolve`]) turned round Y.
pub(super) fn turned(section: &[(f32, f32)]) -> Option<Body> {
    let section: Vec<DVec2> = section
        .iter()
        .map(|&(r, y)| DVec2::new(f64::from(r), f64::from(y)))
        .collect();
    profile::revolve(&section, 8.0).ok()
}

/// `body` moved `by` cm.
pub(super) fn moved(mut body: Body, by: [f32; 3]) -> Body {
    let by = Vec3::from_array(by);
    for p in &mut body.positions {
        *p = (Vec3::from(*p) + by).into();
    }
    for p in body.pieces.iter_mut().flatten() {
        *p = (Vec3::from(*p) + by).into();
    }
    body
}

/// `bodies` as one.
pub(super) fn merged(bodies: impl IntoIterator<Item = Body>) -> Body {
    let mut all = Body::default();
    for body in bodies {
        let base = all.positions.len() as u32;
        all.positions.extend(body.positions);
        all.normals.extend(body.normals);
        all.uvs.extend(body.uvs);
        all.indices
            .extend(body.indices.into_iter().map(|i| i + base));
        all.pieces.extend(body.pieces);
    }
    all
}

/// A ball `r` cm round, as a section for [`turned`].
pub(super) fn ball_section(r: f32) -> Vec<(f32, f32)> {
    (0..=12)
        .map(|i| {
            let a = std::f32::consts::PI * (0.5 - i as f32 / 12.0);
            (r * a.cos().max(0.0), r * a.sin())
        })
        .collect()
}

/// A square bar `side` cm across from point to point along `path` (cm,
/// in the piece's own frame).
pub(super) fn bar(side: f32, path: &[DVec3]) -> Option<Body> {
    let h = f64::from(side) / 2.0;
    let square = [
        DVec2::new(-h, -h),
        DVec2::new(h, -h),
        DVec2::new(h, h),
        DVec2::new(-h, h),
    ];
    let along = (path[path.len() - 1] - path[0]).normalize_or_zero();
    // Any way across the bar will do for its profile's up.
    let up = if along.x.abs() < 0.9 {
        DVec3::X
    } else {
        DVec3::Y
    };
    profile::sweep(
        &square,
        path,
        &Sweep {
            up,
            ..Sweep::default()
        },
    )
    .ok()
}

/// `body` turned by `turn` round the piece's own origin, then moved `by`
/// cm.
pub(super) fn placed(mut body: Body, turn: DQuat, by: [f32; 3]) -> Body {
    let by = DVec3::from(by.map(f64::from));
    let place = |p: &mut [f32; 3]| {
        *p = (turn * DVec3::from(p.map(f64::from)) + by).as_vec3().into();
    };
    body.positions.iter_mut().for_each(place);
    body.pieces.iter_mut().flatten().for_each(place);
    for n in &mut body.normals {
        *n = (turn * DVec3::from(n.map(f64::from))).as_vec3().into();
    }
    body
}

/// A box `size` cm round the origin.
pub(super) fn cuboid(size: [f32; 3]) -> Option<Body> {
    let (w, d) = (f64::from(size[0]) / 2.0, f64::from(size[2]) / 2.0);
    let h = f64::from(size[1]) / 2.0;
    profile::extrude(
        &[vec![
            DVec2::new(w, d),
            DVec2::new(-w, d),
            DVec2::new(-w, -d),
            DVec2::new(w, -d),
        ]],
        &Extrusion {
            bottom: -h,
            top: h,
            ..Extrusion::default()
        },
    )
    .ok()
}

/// A circle `r` cm round (0, 0), anticlockwise, in `sides` steps.
pub(super) fn circle(r: f32, sides: usize) -> Vec<DVec2> {
    (0..sides)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / sides as f64;
            DVec2::new(f64::from(r) * a.cos(), f64::from(r) * a.sin())
        })
        .collect()
}

/// A round tube `r` cm across its middle along `path` (cm), bent round
/// `bend` cm at its corners; `closed` for a ring.
pub(super) fn tube(r: f32, path: &[DVec3], bend: f32, closed: bool) -> Option<Body> {
    // Its section's up: the axis furthest from square to every stretch
    // of it. Along a stretch, the section has no up to turn by and
    // pinches (a whip ending along the wall it set off up did).
    let worst = |axis: DVec3| {
        path.windows(2)
            .map(|w| (w[1] - w[0]).normalize_or_zero().dot(axis).abs())
            .fold(0.0, f64::max)
    };
    let up = [DVec3::Y, DVec3::X, DVec3::Z]
        .into_iter()
        .min_by(|a, b| worst(*a).total_cmp(&worst(*b)))
        .unwrap_or(DVec3::Y);
    profile::sweep(
        &circle(r, 12),
        path,
        &Sweep {
            up,
            closed,
            joins: if bend > 0.0 {
                Joins::Round {
                    radius: f64::from(bend),
                }
            } else {
                Joins::Mitre
            },
            ..Sweep::default()
        },
    )
    .ok()
}

/// A flat ring of wire `r` cm thick, `radius` cm round the Y axis at
/// height `y`.
pub(super) fn hoop(radius: f32, r: f32, y: f32) -> Option<Body> {
    let path: Vec<DVec3> = circle(radius, 48)
        .into_iter()
        .map(|p| DVec3::new(p.x, f64::from(y), p.y))
        .collect();
    tube(r, &path, 0.0, true)
}
