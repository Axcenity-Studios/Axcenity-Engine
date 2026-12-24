//! Cutting a sketch's solid (sketch modeling, stage 2): a [`Body`] placed
//! in the world, with cutting tools (a Cut Extrude's solid, a hole's
//! drill) taken out of it by the CSG booleans (`crate::boolean`). The
//! cut faces get texture coordinates from the box projection a Part's
//! faces use, in units over a tile, so a built-in material lines up.

use glam::{Quat, Vec2, Vec3};

use super::Body;
use crate::csg::{Operation, boolean};
use crate::{Mesh, Surface, Triangle};

/// `body` placed at `origin`, turned by `turn`, as a mesh to combine.
pub fn body_mesh(body: &Body, origin: Vec3, turn: Quat) -> Mesh {
    let mut mesh = Mesh {
        positions: body
            .positions
            .iter()
            .map(|&p| origin + turn * Vec3::from(p))
            .collect(),
        normals: body.normals.iter().map(|&n| turn * Vec3::from(n)).collect(),
        uvs: body.uvs.iter().map(|&uv| Vec2::from(uv)).collect(),
        triangles: body
            .indices
            .chunks_exact(3)
            .map(|t| Triangle {
                corners: [t[0], t[1], t[2]],
                surface: Surface::Outer(0),
            })
            .collect(),
    };
    mesh.tidy_for_combining();
    mesh
}

/// Whether two boxes (lowest and highest corners) overlap.
pub fn boxes_meet(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> bool {
    a.0.cmple(b.1).all() && b.0.cmple(a.1).all()
}

/// `body` (placed at `origin`, turned by `turn`) with each of `tools` (in
/// the world) that reaches it cut out, back in the body's own space, its
/// uvs in units over `tile`. `None` when no tool reaches it; an error when
/// nothing is left. The result has no convex pieces: it collides as its
/// MeshPart's precise decomposition.
pub fn cut(
    body: &Body,
    origin: Vec3,
    turn: Quat,
    tools: &[Mesh],
    tile: f64,
) -> Result<Option<Body>, String> {
    let mut mesh = body_mesh(body, origin, turn);
    let mut cut_any = false;
    for tool in tools {
        if tool.is_empty() || !boxes_meet(mesh.bounds(), tool.bounds()) {
            continue;
        }
        mesh = boolean(&mesh, tool, Operation::Subtract);
        cut_any = true;
        if mesh.is_empty() {
            return Err("its cuts take away all of it".to_owned());
        }
    }
    if !cut_any {
        return Ok(None);
    }
    let back = turn.inverse();
    let tile = tile.max(1e-6) as f32;
    let mut result = Body::default();
    for triangle in &mesh.triangles {
        let corners = triangle
            .corners
            .map(|i| back * (mesh.positions[i as usize] - origin));
        let face = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        if face.length_squared() < 1e-12 {
            continue;
        }
        let face = face.normalize();
        for (k, &i) in triangle.corners.iter().enumerate() {
            let p = corners[k];
            let normal = back * mesh.normals[i as usize];
            // Keep a smooth normal near the face's own; else the face's.
            let normal = if normal.dot(face) > 0.7 { normal } else { face };
            result.indices.push(result.positions.len() as u32);
            result.positions.push(p.to_array());
            result.normals.push(normal.to_array());
            result.uvs.push(box_uv(p, face, tile));
        }
    }
    Ok(Some(result))
}

/// The uv a Part's face facing `normal` gives the point `p`, laid out as
/// [`crate::BLOCK_FACES`] has it (a side's picture upright and unmirrored
/// from outside), in units over `tile`.
fn box_uv(p: Vec3, normal: Vec3, tile: f32) -> [f32; 2] {
    let a = normal.abs();
    let uv = if a.y >= a.x && a.y >= a.z {
        Vec2::new(p.x, p.z * normal.y.signum())
    } else if a.x >= a.z {
        Vec2::new(-p.z * normal.x.signum(), -p.y)
    } else {
        Vec2::new(p.x * normal.z.signum(), -p.y)
    };
    (uv / tile).to_array()
}
