//! The arithmetic behind the Measure tool (`docs/editor/measure.md`):
//! lengths along a clicked path, the area a closed path encloses, and the
//! volume and surface area of parts. Everything is in world units (one
//! unit is 0.35 m, `axcenity_core::units`); the editor writes the results
//! in the unit chosen in Settings.
//!
//! Lengths and areas are worked out in `f64`, so a long path of many
//! clicks doesn't lose the small segments to rounding.

use axcenity_core::PartType;
use axcenity_render::glam::{DVec3, Vec3};

/// The length of each segment of `points`, in order (one fewer than the
/// points; none for fewer than two). With `closed`, the segment from the
/// last point back to the first comes last.
pub fn segments(points: &[Vec3], closed: bool) -> Vec<f64> {
    let mut lengths: Vec<f64> = points
        .windows(2)
        .map(|pair| pair[0].as_dvec3().distance(pair[1].as_dvec3()))
        .collect();
    if closed
        && points.len() > 2
        && let (Some(first), Some(last)) = (points.first(), points.last())
    {
        lengths.push(last.as_dvec3().distance(first.as_dvec3()));
    }
    lengths
}

/// The whole length of the path through `points` (closed back to the
/// first point with `closed`).
pub fn path_length(points: &[Vec3], closed: bool) -> f64 {
    segments(points, closed).iter().sum()
}

/// The area enclosed by `points` read as a closed loop, in square units.
/// The loop can lie on any plane (a floor, a sloping roof, a wall); for a
/// loop that isn't flat, this is the area of its shadow on the plane that
/// fits it best (Newell's method). 0 for fewer than three points.
pub fn polygon_area(points: &[Vec3]) -> f64 {
    polygon_normal(points).length() / 2.0
}

/// The sum of the cross products of the loop's edges (Newell's method):
/// it points out of the side the loop turns counter-clockwise round, and
/// its length is twice the loop's area.
fn polygon_normal(points: &[Vec3]) -> DVec3 {
    if points.len() < 3 {
        return DVec3::ZERO;
    }
    // Measured from the first point, so a loop far from the origin keeps
    // its precision.
    let origin = points[0].as_dvec3();
    let mut sum = DVec3::ZERO;
    for (i, point) in points.iter().enumerate() {
        let a = point.as_dvec3() - origin;
        let b = points[(i + 1) % points.len()].as_dvec3() - origin;
        sum += a.cross(b);
    }
    sum
}

/// Where to write a closed loop's area: the middle of its points.
pub fn middle(points: &[Vec3]) -> Option<Vec3> {
    if points.is_empty() {
        return None;
    }
    let sum: DVec3 = points.iter().map(|point| point.as_dvec3()).sum();
    Some((sum / points.len() as f64).as_vec3())
}

/// How far one point's change in height is over the level distance it
/// covers, as `(rise, run)`: a ramp's slope is `rise / run` (1:12 is
/// 0.083).
pub fn rise_and_run(from: Vec3, to: Vec3) -> (f64, f64) {
    let (from, to) = (from.as_dvec3(), to.as_dvec3());
    let rise = (to.y - from.y).abs();
    let run = DVec3::new(to.x - from.x, 0.0, to.z - from.z).length();
    (rise, run)
}

/// A solid's size: how much space it fills and how much surface it has.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bulk {
    /// Cubic units.
    pub volume: f64,
    /// Square units.
    pub area: f64,
    /// False when a mesh has holes in its surface, so its volume is only
    /// a guess.
    pub closed: bool,
}

impl Bulk {
    /// `self` and `other` together.
    pub fn plus(self, other: Bulk) -> Bulk {
        Bulk {
            volume: self.volume + other.volume,
            area: self.area + other.area,
            closed: self.closed && other.closed,
        }
    }
}

/// The volume and surface area of a Part of `shape` sized `size`, from
/// the shapes' formulas (exact, not from the drawn triangles): a Ball's
/// diameter is the smallest size, and a Cylinder's and Capsule's the
/// smaller of Y and Z, as `PartType` says.
pub fn shape_bulk(shape: PartType, size: Vec3) -> Bulk {
    use std::f64::consts::PI;
    let size = size.abs().as_dvec3();
    let (x, y, z) = (size.x, size.y, size.z);
    let (volume, area) = match shape {
        PartType::Block => (x * y * z, 2.0 * (x * y + y * z + z * x)),
        PartType::Ball => {
            let d = x.min(y).min(z);
            (PI * d.powi(3) / 6.0, PI * d * d)
        }
        PartType::Cylinder => {
            let r = y.min(z) / 2.0;
            (PI * r * r * x, 2.0 * PI * r * r + 2.0 * PI * r * x)
        }
        PartType::Capsule => {
            let r = (y.min(z) / 2.0).min(x / 2.0);
            let middle = (x - 2.0 * r).max(0.0);
            (
                PI * r * r * middle + 4.0 / 3.0 * PI * r.powi(3),
                2.0 * PI * r * middle + 4.0 * PI * r * r,
            )
        }
        // Bottom, back, the slope and two triangular sides.
        PartType::Wedge => (
            x * y * z / 2.0,
            x * z + x * y + x * (y * y + z * z).sqrt() + y * z,
        ),
        // A pyramid over the bottom: two upright triangles (right, back)
        // and two sloping ones.
        PartType::CornerWedge => (
            x * y * z / 3.0,
            x * z
                + y * z / 2.0
                + x * y / 2.0
                + x * (y * y + z * z).sqrt() / 2.0
                + z * (x * x + y * y).sqrt() / 2.0,
        ),
    };
    Bulk {
        volume,
        area,
        closed: true,
    }
}

/// The volume and surface area of a triangle mesh (`corners` index
/// `positions`, counter-clockwise seen from outside). The volume comes
/// from the divergence theorem, so it's right only for a closed surface:
/// `closed` says whether every edge is shared by exactly two triangles,
/// matching corners by position (meshes split corners for their normals
/// and UVs).
pub fn mesh_bulk(positions: &[Vec3], corners: &[[u32; 3]]) -> Bulk {
    let at = |index: u32| {
        positions
            .get(index as usize)
            .map_or(DVec3::ZERO, |p| p.as_dvec3())
    };
    // From the middle of the box, so a mesh far from the origin keeps its
    // precision.
    let (low, high) = positions.iter().fold(
        (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
        |(low, high), p| (low.min(p.as_dvec3()), high.max(p.as_dvec3())),
    );
    let origin = if positions.is_empty() {
        DVec3::ZERO
    } else {
        (low + high) / 2.0
    };
    let mut volume = 0.0;
    let mut area = 0.0;
    for &[a, b, c] in corners {
        let (a, b, c) = (at(a) - origin, at(b) - origin, at(c) - origin);
        volume += a.dot(b.cross(c)) / 6.0;
        area += (b - a).cross(c - a).length() / 2.0;
    }
    Bulk {
        volume: volume.abs(),
        area,
        closed: is_closed(positions, corners),
    }
}

/// Whether every edge of the mesh is shared by exactly two triangles, with
/// corners at the same place (to a thousandth of a unit) counted as one.
fn is_closed(positions: &[Vec3], corners: &[[u32; 3]]) -> bool {
    use std::collections::HashMap;
    if corners.is_empty() {
        return false;
    }
    let key = |index: u32| {
        let p = positions.get(index as usize).copied().unwrap_or(Vec3::ZERO);
        let q = (p * 1000.0).round();
        (q.x as i64, q.y as i64, q.z as i64)
    };
    let mut edges: HashMap<_, u32> = HashMap::new();
    for &[a, b, c] in corners {
        let (a, b, c) = (key(a), key(b), key(c));
        for (from, to) in [(a, b), (b, c), (c, a)] {
            if from == to {
                continue;
            }
            let edge = if from < to { (from, to) } else { (to, from) };
            *edges.entry(edge).or_default() += 1;
        }
    }
    edges.values().all(|&count| count == 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, within: f64) -> bool {
        (a - b).abs() <= within
    }

    #[test]
    fn a_path_adds_up_its_segments_and_a_closed_one_goes_back_to_the_start() {
        let points = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(3.0, 0.0, 0.0),
            Vec3::new(3.0, 0.0, 4.0),
        ];
        assert_eq!(segments(&points, false), vec![3.0, 4.0]);
        assert_eq!(path_length(&points, false), 7.0);
        assert_eq!(segments(&points, true), vec![3.0, 4.0, 5.0]);
        assert_eq!(path_length(&points, true), 12.0);
        assert!(segments(&points[..1], true).is_empty());
        // Two points don't close into a loop.
        assert_eq!(segments(&points[..2], true), vec![3.0]);
    }

    #[test]
    fn a_loop_on_any_plane_gives_its_area() {
        // A 4 × 3 floor, far from the origin.
        let floor = [
            Vec3::new(1000.0, 5.0, 1000.0),
            Vec3::new(1004.0, 5.0, 1000.0),
            Vec3::new(1004.0, 5.0, 1003.0),
            Vec3::new(1000.0, 5.0, 1003.0),
        ];
        assert!(close(polygon_area(&floor), 12.0, 1e-6));
        // Clicked the other way round: still 12.
        let mut back = floor;
        back.reverse();
        assert!(close(polygon_area(&back), 12.0, 1e-6));
        // An L-shaped room: 4 × 4 less a 2 × 2 corner.
        let l = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 2.0),
            Vec3::new(2.0, 0.0, 2.0),
            Vec3::new(2.0, 0.0, 4.0),
            Vec3::new(0.0, 0.0, 4.0),
        ];
        assert!(close(polygon_area(&l), 12.0, 1e-9));
        // A wall: a triangle standing up, 6 wide and 2 high.
        let gable = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(6.0, 0.0, 0.0),
            Vec3::new(3.0, 2.0, 0.0),
        ];
        assert!(close(polygon_area(&gable), 6.0, 1e-9));
        // A roof sloping at 45°: 2 across, 2 up the slope's run.
        let roof = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(2.0, 2.0, 2.0),
            Vec3::new(0.0, 2.0, 2.0),
        ];
        assert!(close(polygon_area(&roof), 2.0 * 8f64.sqrt(), 1e-6));
        assert_eq!(polygon_area(&floor[..2]), 0.0);
        assert_eq!(middle(&floor), Some(Vec3::new(1002.0, 5.0, 1001.5)));
    }

    #[test]
    fn a_ramp_rises_over_its_level_run() {
        let (rise, run) = rise_and_run(Vec3::new(0.0, 1.0, 0.0), Vec3::new(9.0, 2.0, 12.0));
        assert!(close(rise, 1.0, 1e-9));
        assert!(close(run, 15.0, 1e-9));
    }

    #[test]
    fn shapes_have_their_formula_volumes_and_areas() {
        let size = Vec3::new(4.0, 2.0, 3.0);
        let block = shape_bulk(PartType::Block, size);
        assert_eq!((block.volume, block.area), (24.0, 52.0));
        let wedge = shape_bulk(PartType::Wedge, size);
        assert_eq!(wedge.volume, 12.0);
        // 12 bottom + 8 back + 4·√13 slope + 6 for the two sides.
        assert!(close(wedge.area, 26.0 + 4.0 * 13f64.sqrt(), 1e-9));
        let corner = shape_bulk(PartType::CornerWedge, size);
        assert!(close(corner.volume, 8.0, 1e-9));
        // A ball's diameter is its smallest size.
        let ball = shape_bulk(PartType::Ball, Vec3::new(2.0, 5.0, 9.0));
        assert!(close(ball.volume, 4.0 / 3.0 * std::f64::consts::PI, 1e-9));
        assert!(close(ball.area, 4.0 * std::f64::consts::PI, 1e-9));
        // A cylinder lies along X.
        let cylinder = shape_bulk(PartType::Cylinder, Vec3::new(10.0, 2.0, 4.0));
        assert!(close(cylinder.volume, 10.0 * std::f64::consts::PI, 1e-9));
        // A capsule 4 long with radius 1 is a 2-long cylinder and a ball.
        let capsule = shape_bulk(PartType::Capsule, Vec3::new(4.0, 2.0, 2.0));
        let pi = std::f64::consts::PI;
        assert!(close(capsule.volume, 2.0 * pi + 4.0 / 3.0 * pi, 1e-9));
        assert!(close(capsule.area, 4.0 * pi + 4.0 * pi, 1e-9));
    }

    /// The 12 triangles of a box from `low` to `high`, with each face's
    /// corners of its own (as meshes with normals have them).
    fn box_mesh(low: Vec3, high: Vec3) -> (Vec<Vec3>, Vec<[u32; 3]>) {
        let corner = |i: u32| {
            Vec3::new(
                if i & 1 == 0 { low.x } else { high.x },
                if i & 2 == 0 { low.y } else { high.y },
                if i & 4 == 0 { low.z } else { high.z },
            )
        };
        // Each face counter-clockwise seen from outside.
        let faces: [[u32; 4]; 6] = [
            [0, 2, 3, 1], // -Z
            [4, 5, 7, 6], // +Z
            [0, 4, 6, 2], // -X
            [1, 3, 7, 5], // +X
            [0, 1, 5, 4], // -Y
            [2, 6, 7, 3], // +Y
        ];
        let mut positions = Vec::new();
        let mut triangles = Vec::new();
        for face in faces {
            let base = positions.len() as u32;
            positions.extend(face.iter().map(|&i| corner(i)));
            triangles.push([base, base + 1, base + 2]);
            triangles.push([base, base + 2, base + 3]);
        }
        (positions, triangles)
    }

    #[test]
    fn a_closed_mesh_gives_its_volume_and_area() {
        let (positions, triangles) =
            box_mesh(Vec3::new(500.0, 0.0, -2.0), Vec3::new(504.0, 2.0, 1.0));
        let bulk = mesh_bulk(&positions, &triangles);
        assert!(close(bulk.volume, 24.0, 1e-6), "{bulk:?}");
        assert!(close(bulk.area, 52.0, 1e-6), "{bulk:?}");
        assert!(bulk.closed);
        // Without its top it's open, and says so.
        let open = mesh_bulk(&positions, &triangles[..10]);
        assert!(!open.closed);
        assert!(!mesh_bulk(&[], &[]).closed);
        assert!(!bulk.plus(open).closed);
        assert!(close(bulk.plus(bulk).volume, 48.0, 1e-6));
    }
}
