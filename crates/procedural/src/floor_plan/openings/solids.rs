//! Solids for an opening's pieces, made in a frame of its own (a door
//! leaf's, a window's wall or sash) and turned with it, so the door and
//! window rigs move them as they do the pieces' boxes: door styles'
//! raised panels, boards and braces, and window grilles' bars and glass.

use std::sync::Arc;

use axcenity_mesh_edit::profile::{self, Body, Edge, Extrusion};

use super::*;
use crate::building::{Swept, TILE_SIZE};

/// `x` by `y` on the leaf, anticlockwise.
pub(super) fn rectangle(x: (f32, f32), y: (f32, f32)) -> Vec<DVec2> {
    let (x0, x1, y0, y1) = (
        f64::from(x.0),
        f64::from(x.1),
        f64::from(y.0),
        f64::from(y.1),
    );
    vec![
        DVec2::new(x0, y0),
        DVec2::new(x1, y0),
        DVec2::new(x1, y1),
        DVec2::new(x0, y1),
    ]
}

/// A box `x` by `y` by `z` in the leaf's frame.
pub(super) fn solid_box(x: (f32, f32), y: (f32, f32), z: (f32, f32)) -> Option<Body> {
    extruded(&rectangle(x, y), z.0, 1.0, z.1 - z.0, 0.0, Edge::Sharp)
}

/// `outline` (along and up the leaf, anticlockwise) pushed `height`
/// across it from `z` (in the leaf's frame), towards +z when `towards` is
/// 1 or -z when -1, its sides leaning in `taper` degrees, its far edge
/// finished `edge`.
pub(super) fn extruded(
    outline: &[DVec2],
    z: f32,
    towards: f64,
    height: f32,
    taper: f64,
    edge: Edge,
) -> Option<Body> {
    extruded_sides(&[outline.to_vec()], z, towards, height, taper, edge)
}

fn extruded_sides(
    sides: &[Vec<DVec2>],
    z: f32,
    towards: f64,
    height: f32,
    taper: f64,
    edge: Edge,
) -> Option<Body> {
    let body = profile::extrude(
        sides,
        &Extrusion {
            bottom: 0.0,
            top: f64::from(height),
            taper,
            tile: f64::from(TILE_SIZE),
            top_edge: edge,
            ..Extrusion::default()
        },
    )
    .ok()?;
    // The extrusion rises along Y from its outline on X and Z: up the
    // leaf is its Z, across it its Y.
    let z = f64::from(z);
    Some(mapped(
        body,
        |p| DVec3::new(p.x, p.z, z + towards * p.y),
        |n| DVec3::new(n.x, n.z, towards * n.y),
        towards > 0.0,
    ))
}

/// `body` with each point moved by `point` and each normal turned by
/// `normal`; `mirrors` when that turns it inside out, so its triangles
/// are wound the other way to face out still.
pub(super) fn mapped(
    mut body: Body,
    point: impl Fn(DVec3) -> DVec3,
    normal: impl Fn(DVec3) -> DVec3,
    mirrors: bool,
) -> Body {
    let moved = |p: &mut [f32; 3]| *p = point(DVec3::from(p.map(f64::from))).as_vec3().into();
    body.positions.iter_mut().for_each(moved);
    body.pieces.iter_mut().flatten().for_each(moved);
    for n in &mut body.normals {
        *n = normal(DVec3::from(n.map(f64::from))).as_vec3().into();
    }
    if mirrors {
        for triangle in body.indices.chunks_exact_mut(3) {
            triangle.swap(1, 2);
        }
    }
    body
}

/// `bodies` as one.
pub(super) fn joined(bodies: impl IntoIterator<Item = Body>) -> Body {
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

/// A block of `body` (made in the leaf's frame: along it, up, and across
/// as the frame's Z), drawn as `look`, turned with the leaf as its boxes
/// are, so the door rig can swing it.
pub(super) fn leaf_solid(
    frame: &Frame,
    name: &'static str,
    body: Body,
    look: &Look,
) -> Option<Block> {
    let Look::Part {
        material,
        color,
        variant,
        transparency,
        ..
    } = look
    else {
        return None;
    };
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    );
    if low.x > high.x {
        return None;
    }
    let c = (low + high) / 2.0;
    // A box's Z (the turn's) is the frame's X turned left: the frame's Z
    // is that or its opposite.
    let s = f64::from(frame.z.dot(frame.x.perp()).signum());
    let c64 = c.as_dvec3();
    let body = mapped(
        body,
        |p| {
            let p = p - c64;
            DVec3::new(p.x, p.y, s * p.z)
        },
        |n| DVec3::new(n.x, n.y, s * n.z),
        s < 0.0,
    );
    let middle = frame.origin + frame.x * c.x + frame.z * c.z;
    Some(Block {
        name,
        center: Vec3::new(middle.x, c.y, middle.y),
        rotation: turn(frame.x),
        size: (high - low).max(Vec3::splat(0.01)),
        look: Look::Swept(Arc::new(Swept {
            body,
            path: Vec::new(),
            closed: false,
            material: *material,
            color: *color,
            variant: variant.clone(),
            transparency: *transparency,
            wire: None,
            dull: false,
        })),
    })
}
