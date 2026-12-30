//! The front door on the left, open for boarding: the opening it leaves
//! through the skin and the cabin's wall (the fuselage and the lining are
//! drawn round it), the frame lining the opening from the skin in to the
//! wall, its sill level with the cabin floor, and the door itself swung
//! out and forward, flat against the body ahead of the opening, the way
//! an airliner's plug door opens. Metres, in the airliner's own space.

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::airliner::{BODY_Y, NOSE, ROUND_POWER, fuselage_at};
use super::airliner_skin::{DOOR_LONG, DOOR_SILL, DOOR_TOP, DOORS, angle_at, wound_to_normals};
use super::cabin::{LINING, wall_at};
use crate::street_kit::shapes;

/// Where the open door's opening runs along the body (Z).
pub(super) fn opening() -> (f64, f64) {
    let from = NOSE + DOORS[0];
    (from, from + DOOR_LONG)
}

/// The opening's sill and top heights.
pub(super) const SILL: f64 = BODY_Y + DOOR_SILL;
pub(super) const TOP: f64 = BODY_Y + DOOR_TOP;

/// How far the open door stands out from the skin, how far forward of
/// its opening it lies, and how thick it is.
const OUT: f64 = 0.25;
const AHEAD: f64 = DOOR_LONG + 0.3;
const THICK: f64 = 0.08;

/// How far out from the middle the body's section is at `z`, `y` high,
/// brought in by `inset` (0 above or below it).
pub(super) fn reach(z: f64, y: f64, inset: f64) -> f64 {
    let (top, bottom, wide) = fuselage_at(z);
    let tall = (top - bottom) / 2.0 - inset;
    let s = ((y - (top + bottom) / 2.0) / tall).abs();
    if s >= 1.0 || tall <= 0.0 {
        return 0.0;
    }
    // On the section (wide cos^p, tall sin^p): from its height, its
    // reach out.
    (wide - inset).max(0.0) * (1.0 - s.powf(2.0 / ROUND_POWER)).powf(ROUND_POWER / 2.0)
}

/// The angles round the skin at `z` the opening leaves out, on the left:
/// from its top (the smaller) to its sill.
pub(super) fn skin_angles(z: f64) -> (f64, f64) {
    (angle_at(z, TOP, -1.0), angle_at(z, SILL, -1.0))
}

/// `rows` (Z, front to back) cut at `from` and `to`: those between, with
/// both ends.
pub(super) fn rows_within(rows: &[f64], from: f64, to: f64) -> Vec<f64> {
    std::iter::once(from)
        .chain(
            rows.iter()
                .copied()
                .filter(|&z| z > from + 1e-6 && z < to - 1e-6),
        )
        .chain(std::iter::once(to))
        .collect()
}

/// A sheet over the rows `rows` (Z) by `columns` steps round, each
/// corner at `at(z, v)` for `v` from 0 to 1.
pub(super) fn sheet_on_rows(rows: &[f64], columns: usize, at: impl Fn(f64, f64) -> DVec3) -> Body {
    let n = rows.len().saturating_sub(1).max(1);
    let z_at = |u: f64| {
        let f = (u * n as f64).clamp(0.0, n as f64);
        let i = (f.floor() as usize).min(n - 1);
        rows[i] + (rows[(i + 1).min(rows.len() - 1)] - rows[i]) * (f - i as f64)
    };
    shapes::surface(n, columns, |u, v| at(z_at(u), v))
}

/// `body` with each corner's normal turned to point away from
/// `inside(p)` (a point inside what it bounds), its triangles wound to
/// match.
fn facing_away(mut body: Body, inside: impl Fn(DVec3) -> DVec3) -> Body {
    for (p, n) in body.positions.iter().zip(body.normals.iter_mut()) {
        let p = DVec3::from(p.map(f64::from));
        if DVec3::from(n.map(f64::from)).dot(p - inside(p)) < 0.0 {
            *n = n.map(|c| -c);
        }
    }
    wound_to_normals(body)
}

/// The frame lining the opening, from the skin in to the cabin's wall:
/// its sill (level with the floor), its top and the jambs fore and aft.
pub(super) fn frame() -> Body {
    let (z0, z1) = opening();
    let middle = DVec3::new(
        -(reach((z0 + z1) / 2.0, (SILL + TOP) / 2.0, LINING / 2.0)),
        (SILL + TOP) / 2.0,
        (z0 + z1) / 2.0,
    );
    // Facing into the opening: away from a point outside it, past the
    // frame's own face.
    let mut body = Body::default();
    let strip = |y_or_z: &dyn Fn(f64) -> (f64, f64), into: &mut Body| {
        let sheet = shapes::surface(12, 1, |u, v| {
            let (y, z) = y_or_z(u);
            let x = -(reach(z, y, 0.0) + (wall_at(z, y) - reach(z, y, 0.0)) * v);
            DVec3::new(x, y, z)
        });
        shapes::add(into, sheet);
    };
    // The sill and the top, along the opening.
    strip(&|u| (SILL, z0 + (z1 - z0) * u), &mut body);
    strip(&|u| (TOP, z0 + (z1 - z0) * u), &mut body);
    // The jambs, sill to top.
    strip(&|u| (SILL + (TOP - SILL) * u, z0), &mut body);
    strip(&|u| (SILL + (TOP - SILL) * u, z1), &mut body);
    // Each strip faces the opening's middle.
    for (p, n) in body.positions.iter().zip(body.normals.iter_mut()) {
        let p = DVec3::from(p.map(f64::from));
        let toward = DVec3::new(0.0, middle.y - p.y, middle.z - p.z);
        if DVec3::from(n.map(f64::from)).dot(toward) < 0.0 {
            *n = n.map(|c| -c);
        }
    }
    wound_to_normals(body)
}

/// The door, open: the skin over its opening, moved out and forward,
/// a slab `THICK` deep.
pub(super) fn leaf() -> Body {
    let (z0, z1) = opening();
    let shift = DVec3::new(-OUT, 0.0, -AHEAD);
    let on_skin =
        |z: f64, y: f64, deeper: f64| DVec3::new(-(reach(z, y, 0.0) - deeper), y, z) + shift;
    let at =
        |u: f64, v: f64, deeper: f64| on_skin(z0 + (z1 - z0) * u, SILL + (TOP - SILL) * v, deeper);
    let mut body = Body::default();
    shapes::add(&mut body, shapes::surface(6, 16, |u, v| at(u, v, 0.0)));
    shapes::add(&mut body, shapes::surface(6, 16, |u, v| at(u, v, THICK)));
    // Its four edges.
    for edge in 0..4 {
        shapes::add(
            &mut body,
            shapes::surface(if edge < 2 { 6 } else { 16 }, 1, |t, d| {
                let deeper = THICK * d;
                match edge {
                    0 => at(t, 0.0, deeper),
                    1 => at(t, 1.0, deeper),
                    2 => at(0.0, t, deeper),
                    _ => at(1.0, t, deeper),
                }
            }),
        );
    }
    let centre = at(0.5, 0.5, THICK / 2.0);
    // Away from its middle, its thickness's way at each point.
    facing_away(body, |p| {
        let mut c = centre;
        // Its faces bend with the skin: measure from the middle of its
        // thickness at the point's own height and place along.
        let (z, y) = (p.z - shift.z, p.y);
        c.x = -(reach(z, y, 0.0) - THICK / 2.0) + shift.x;
        c
    })
}

/// The open door's corners, for what of it is solid.
pub(super) fn leaf_corners() -> Vec<DVec3> {
    let (z0, z1) = opening();
    let shift = DVec3::new(-OUT, 0.0, -AHEAD);
    let mut corners = Vec::new();
    for z in [z0, z1] {
        for k in 0..=4 {
            let y = SILL + (TOP - SILL) * k as f64 / 4.0;
            for deeper in [0.0, THICK] {
                corners.push(DVec3::new(-(reach(z, y, 0.0) - deeper), y, z) + shift);
            }
        }
    }
    corners
}
