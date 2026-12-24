//! Modifiers that move the mesh's vertices without adding any: Bend,
//! Twist, Taper and Lattice.
//!
//! Each works in the box round the mesh as it comes to it (after the
//! modifiers above it). Bend, Twist and Taper run along one of the
//! object's axes: the low end of the box stays put and the change grows
//! toward the high end, so a column bent 90° keeps its foot on the floor.
//! A Lattice is a grid of points over the box; moving a point drags the
//! mesh near it along, smoothly (each vertex follows a blend of every
//! point, weighted by how near it is, as in a Bézier patch).

use glam::{Quat, Vec3};

use super::Axis;
use crate::half_edge::EditMesh;

/// Points along each side of a Lattice, at most and at least.
pub const MAX_LATTICE: u32 = 6;
pub const MIN_LATTICE: u32 = 2;

/// The box round `mesh`'s vertices, or a point at the origin for none.
pub fn mesh_bounds(mesh: &EditMesh) -> (Vec3, Vec3) {
    let mut positions = mesh.positions().iter();
    let Some(&first) = positions.next() else {
        return (Vec3::ZERO, Vec3::ZERO);
    };
    positions.fold((first, first), |(min, max), &p| (min.min(p), max.max(p)))
}

/// `mesh` with every vertex moved by `to`, then shaded again.
fn moved(mesh: &EditMesh, to: impl Fn(Vec3) -> Vec3) -> EditMesh {
    let positions: Vec<Vec3> = mesh.positions().iter().map(|&p| to(p)).collect();
    let all: Vec<u32> = (0..positions.len() as u32).collect();
    let mut out = mesh.clone();
    out.set_positions(&all, &positions);
    out
}

/// The way a Bend curls: `toward`, or the next axis round when that's the
/// one it runs along (which can't be bent toward).
pub fn bend_toward(axis: Axis, toward: Axis) -> Axis {
    if axis == toward {
        Axis::ALL[(axis.index() + 1) % 3]
    } else {
        toward
    }
}

/// `mesh` curled round an arc of `angle` degrees along `axis`, its far end
/// swinging toward `toward` (away from it for a negative angle). Its
/// middle line along `axis` keeps its length; the side toward the bend
/// is squeezed and the far side stretched, as a bent bar's are.
pub(super) fn bend(mesh: &EditMesh, axis: Axis, toward: Axis, angle: f32) -> EditMesh {
    let (min, max) = mesh_bounds(mesh);
    let a = axis.index();
    let b = bend_toward(axis, toward).index();
    let length = max[a] - min[a];
    let turn = angle.to_radians();
    if length <= 1e-6 || turn.abs() <= 1e-5 {
        return mesh.clone();
    }
    let middle = (min[b] + max[b]) * 0.5;
    // The arc's centre is `radius` from the middle line, toward `b`.
    let radius = length / turn;
    moved(mesh, |p| {
        let along = p[a] - min[a];
        let side = p[b] - middle;
        let swing = turn * along / length;
        let mut out = p;
        out[a] = min[a] + (radius - side) * swing.sin();
        out[b] = middle + radius - (radius - side) * swing.cos();
        out
    })
}

/// `mesh` turned round its middle line along `axis`: not at all at the low
/// end, by `angle` degrees at the high end, evenly between.
pub(super) fn twist(mesh: &EditMesh, axis: Axis, angle: f32) -> EditMesh {
    let (min, max) = mesh_bounds(mesh);
    let a = axis.index();
    let length = max[a] - min[a];
    let turn = angle.to_radians();
    if length <= 1e-6 || turn.abs() <= 1e-5 {
        return mesh.clone();
    }
    let mut middle = (min + max) * 0.5;
    middle[a] = 0.0;
    let mut direction = Vec3::ZERO;
    direction[a] = 1.0;
    moved(mesh, |p| {
        let swing = turn * (p[a] - min[a]) / length;
        let mut offset = p - middle;
        offset[a] = 0.0;
        let mut out = middle + Quat::from_axis_angle(direction, swing) * offset;
        out[a] = p[a];
        out
    })
}

/// `mesh` narrowed (or widened) toward the high end of `axis`: full size
/// at the low end, `end` times it at the high end (0 a point, 1 no
/// change, 2 twice as wide), about its middle line.
pub(super) fn taper(mesh: &EditMesh, axis: Axis, end: f32) -> EditMesh {
    let (min, max) = mesh_bounds(mesh);
    let a = axis.index();
    let length = max[a] - min[a];
    let end = end.max(0.0);
    if length <= 1e-6 || (end - 1.0).abs() <= 1e-6 {
        return mesh.clone();
    }
    let middle = (min + max) * 0.5;
    moved(mesh, |p| {
        let size = 1.0 + (end - 1.0) * (p[a] - min[a]) / length;
        let mut out = middle + (p - middle) * size;
        out[a] = p[a];
        out
    })
}

/// A Lattice's points per side, kept within its limits.
pub fn lattice_size(size: [u32; 3]) -> [usize; 3] {
    size.map(|n| n.clamp(MIN_LATTICE, MAX_LATTICE) as usize)
}

/// Where point `(i, j, k)` of a lattice of `size` is in its list.
pub fn lattice_index(size: [usize; 3], [i, j, k]: [usize; 3]) -> usize {
    i + size[0] * (j + size[1] * k)
}

/// The points of a Lattice of `size` over the box `min`..`max`, each moved
/// by its entry in `moves` (a missing one by nothing), in list order.
pub fn lattice_points(min: Vec3, max: Vec3, size: [u32; 3], moves: &[[f32; 3]]) -> Vec<Vec3> {
    let size = lattice_size(size);
    let mut points = Vec::with_capacity(size[0] * size[1] * size[2]);
    for k in 0..size[2] {
        for j in 0..size[1] {
            for i in 0..size[0] {
                let at = Vec3::new(
                    i as f32 / (size[0] - 1) as f32,
                    j as f32 / (size[1] - 1) as f32,
                    k as f32 / (size[2] - 1) as f32,
                );
                let index = lattice_index(size, [i, j, k]);
                let shift = moves.get(index).copied().map_or(Vec3::ZERO, Vec3::from);
                points.push(min + (max - min) * at + shift);
            }
        }
    }
    points
}

/// The pairs of neighbouring points of a lattice of `size` (by list
/// place), for drawing its lines.
pub fn lattice_lines(size: [u32; 3]) -> Vec<[usize; 2]> {
    let size = lattice_size(size);
    let mut lines = Vec::new();
    for k in 0..size[2] {
        for j in 0..size[1] {
            for i in 0..size[0] {
                let here = lattice_index(size, [i, j, k]);
                if i + 1 < size[0] {
                    lines.push([here, lattice_index(size, [i + 1, j, k])]);
                }
                if j + 1 < size[1] {
                    lines.push([here, lattice_index(size, [i, j + 1, k])]);
                }
                if k + 1 < size[2] {
                    lines.push([here, lattice_index(size, [i, j, k + 1])]);
                }
            }
        }
    }
    lines
}

/// The `count` Bernstein weights at `t` (0..1): how much each of `count`
/// points in a row pulls on a place `t` of the way along it. They add up
/// to 1, and only the end ones pull at the ends.
fn weights(count: usize, t: f32) -> [f32; MAX_LATTICE as usize] {
    let degree = count - 1;
    let mut out = [0.0; MAX_LATTICE as usize];
    let mut choose = 1.0_f32;
    for (i, weight) in out.iter_mut().enumerate().take(count) {
        if i > 0 {
            choose = choose * (degree + 1 - i) as f32 / i as f32;
        }
        *weight = choose * t.powi(i as i32) * (1.0 - t).powi((degree - i) as i32);
    }
    out
}

/// How far a place `at` in the box `min`..`max` is moved by a lattice of
/// `size` whose points are moved by `moves`.
fn lattice_shift(min: Vec3, max: Vec3, size: [usize; 3], moves: &[[f32; 3]], at: Vec3) -> Vec3 {
    let extent = max - min;
    let t = |axis: usize| {
        if extent[axis] <= 1e-6 {
            0.5
        } else {
            ((at[axis] - min[axis]) / extent[axis]).clamp(0.0, 1.0)
        }
    };
    let [wx, wy, wz] = [0, 1, 2].map(|axis| weights(size[axis], t(axis)));
    let mut shift = Vec3::ZERO;
    for (k, &z) in wz.iter().enumerate().take(size[2]) {
        for (j, &y) in wy.iter().enumerate().take(size[1]) {
            for (i, &x) in wx.iter().enumerate().take(size[0]) {
                if let Some(&step) = moves.get(lattice_index(size, [i, j, k])) {
                    shift += Vec3::from(step) * (x * y * z);
                }
            }
        }
    }
    shift
}

/// `mesh` bent by a Lattice of `size` over its box, whose points are moved
/// by `moves` (in the mesh's units, in list order). Unmoved, it changes
/// nothing.
pub(super) fn lattice(mesh: &EditMesh, size: [u32; 3], moves: &[[f32; 3]]) -> EditMesh {
    if moves.iter().all(|step| *step == [0.0; 3]) {
        return mesh.clone();
    }
    let (min, max) = mesh_bounds(mesh);
    let size = lattice_size(size);
    moved(mesh, |p| p + lattice_shift(min, max, size, moves, p))
}

/// The moves of a lattice of `size`, re-spaced for one of `new_size`
/// points per side: each new point takes the shift the old lattice gives
/// its place, so the shape stays near what it was.
pub fn resize_lattice(size: [u32; 3], moves: &[[f32; 3]], new_size: [u32; 3]) -> Vec<[f32; 3]> {
    let old = lattice_size(size);
    let new = lattice_size(new_size);
    let mut out = Vec::with_capacity(new[0] * new[1] * new[2]);
    for k in 0..new[2] {
        for j in 0..new[1] {
            for i in 0..new[0] {
                let at = Vec3::new(
                    i as f32 / (new[0] - 1) as f32,
                    j as f32 / (new[1] - 1) as f32,
                    k as f32 / (new[2] - 1) as f32,
                );
                out.push(lattice_shift(Vec3::ZERO, Vec3::ONE, old, moves, at).to_array());
            }
        }
    }
    out
}
