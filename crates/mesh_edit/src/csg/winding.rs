//! The generalized winding number of a triangle soup (Jacobson, Kavan and
//! Sorkine-Hornung 2013): how many times the surface wraps around a point,
//! the sum of the solid angles its triangles fill seen from there, over
//! 4π. Inside a closed mesh it's 1, outside 0; for a mesh with holes,
//! gaps, overlapping shells or flipped bits it's still close to those
//! where it's plain which side a point is on, which is what lets the
//! booleans take any imported model, not only closed ones.
//!
//! Far triangles are taken together (Barill et al. 2018, "Fast winding
//! numbers"): a box of them seen from far away fills the solid angle of
//! one small patch, its area-weighted normals added up, at their middle.

use glam::DVec3;

/// Triangles in a leaf at most.
const LEAF: usize = 8;

/// A cluster counts as far once the point is this many times its radius
/// from its middle (Barill et al. use 2).
const FAR: f64 = 2.0;

#[derive(Clone, Copy, Debug)]
struct Node {
    /// The triangles' middle, weighted by area.
    middle: DVec3,
    /// How far its farthest corner is from `middle`.
    radius: f64,
    /// Each triangle's normal times its area, added up.
    dipole: DVec3,
    /// Its triangles are `order[start..start + count]`.
    start: u32,
    count: u32,
    /// The first child (the second is next to it), or 0 for a leaf.
    left: u32,
}

/// A soup of triangles ready to answer winding numbers.
pub(super) struct Winding {
    triangles: Vec<[DVec3; 3]>,
    order: Vec<u32>,
    nodes: Vec<Node>,
}

impl Winding {
    pub(super) fn new(triangles: Vec<[DVec3; 3]>) -> Winding {
        let centers: Vec<DVec3> = triangles
            .iter()
            .map(|[a, b, c]| (*a + *b + *c) / 3.0)
            .collect();
        let mut winding = Winding {
            order: (0..triangles.len() as u32).collect(),
            nodes: Vec::with_capacity(triangles.len() / LEAF * 2 + 1),
            triangles,
        };
        if winding.triangles.is_empty() {
            return winding;
        }
        winding.nodes.push(winding.node(0, winding.order.len()));
        let mut stack = vec![0usize];
        while let Some(index) = stack.pop() {
            let Node { start, count, .. } = winding.nodes[index];
            let (start, count) = (start as usize, count as usize);
            if count <= LEAF {
                continue;
            }
            // Split at the median along the longest side of the centers'
            // box; ties broken by triangle number, so it's deterministic.
            let run = &mut winding.order[start..start + count];
            let (mut min, mut max) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
            for &t in run.iter() {
                min = min.min(centers[t as usize]);
                max = max.max(centers[t as usize]);
            }
            let extent = max - min;
            let axis = if extent.x >= extent.y && extent.x >= extent.z {
                0
            } else if extent.y >= extent.z {
                1
            } else {
                2
            };
            let half = count / 2;
            run.select_nth_unstable_by(half, |&a, &b| {
                centers[a as usize][axis]
                    .total_cmp(&centers[b as usize][axis])
                    .then(a.cmp(&b))
            });
            let left = winding.nodes.len();
            let first = winding.node(start, half);
            let second = winding.node(start + half, count - half);
            winding.nodes.push(first);
            winding.nodes.push(second);
            winding.nodes[index].left = left as u32;
            stack.push(left);
            stack.push(left + 1);
        }
        winding
    }

    /// A node over `order[start..start + count]`.
    fn node(&self, start: usize, count: usize) -> Node {
        let run = &self.order[start..start + count];
        let (mut weighted, mut area, mut dipole) = (DVec3::ZERO, 0.0, DVec3::ZERO);
        let mut average = DVec3::ZERO;
        for &t in run {
            let [a, b, c] = self.triangles[t as usize];
            let doubled = (b - a).cross(c - a);
            let size = doubled.length() / 2.0;
            weighted += (a + b + c) / 3.0 * size;
            average += (a + b + c) / 3.0;
            area += size;
            dipole += doubled / 2.0;
        }
        let middle = if area > 0.0 {
            weighted / area
        } else {
            average / count.max(1) as f64
        };
        let radius = run
            .iter()
            .flat_map(|&t| self.triangles[t as usize])
            .map(|corner| corner.distance(middle))
            .fold(0.0, f64::max);
        Node {
            middle,
            radius,
            dipole,
            start: start as u32,
            count: count as u32,
            left: 0,
        }
    }

    /// The winding number at `point`: about 1 inside, 0 outside.
    pub(super) fn at(&self, point: DVec3) -> f64 {
        if self.nodes.is_empty() {
            return 0.0;
        }
        let mut sum = 0.0;
        let mut stack = vec![0usize];
        while let Some(index) = stack.pop() {
            let node = &self.nodes[index];
            let to = node.middle - point;
            let distance = to.length();
            if distance > FAR * node.radius && distance > 0.0 {
                // Seen from here, the cluster is one small patch.
                sum += node.dipole.dot(to) / (distance * distance * distance);
                continue;
            }
            if node.left == 0 {
                let run = &self.order[node.start as usize..(node.start + node.count) as usize];
                for &t in run {
                    sum += solid_angle(self.triangles[t as usize], point);
                }
            } else {
                stack.push(node.left as usize);
                stack.push(node.left as usize + 1);
            }
        }
        sum / (4.0 * std::f64::consts::PI)
    }
}

/// The signed solid angle triangle `abc` fills seen from `point`: positive
/// when the point is behind it (its corners counter-clockwise seen from in
/// front). Van Oosterom and Strackee's formula.
fn solid_angle([a, b, c]: [DVec3; 3], point: DVec3) -> f64 {
    let (a, b, c) = (a - point, b - point, c - point);
    let (la, lb, lc) = (a.length(), b.length(), c.length());
    let numerator = a.dot(b.cross(c));
    let denominator = la * lb * lc + a.dot(b) * lc + b.dot(c) * la + c.dot(a) * lb;
    2.0 * numerator.atan2(denominator)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cube from -1 to 1, facing out.
    fn cube() -> Vec<[DVec3; 3]> {
        let mesh = crate::Mesh::block(glam::Vec3::splat(2.0));
        mesh.triangles
            .iter()
            .map(|t| t.corners.map(|k| mesh.positions[k as usize].as_dvec3()))
            .collect()
    }

    #[test]
    fn a_closed_cube_winds_once_round_its_inside_and_never_round_the_outside() {
        let winding = Winding::new(cube());
        assert!((winding.at(DVec3::ZERO) - 1.0).abs() < 1e-9);
        assert!((winding.at(DVec3::new(0.9, -0.5, 0.3)) - 1.0).abs() < 1e-9);
        assert!(winding.at(DVec3::new(3.0, 0.0, 0.0)).abs() < 1e-9);
        assert!(winding.at(DVec3::new(1.1, 1.1, 1.1)).abs() < 1e-9);
    }

    #[test]
    fn a_cube_missing_a_face_is_still_mostly_inside() {
        let mut triangles = cube();
        triangles.truncate(10);
        let winding = Winding::new(triangles);
        assert!(winding.at(DVec3::ZERO) > 0.75);
        assert!(winding.at(DVec3::new(0.0, 0.0, 5.0)).abs() < 0.1);
    }

    #[test]
    fn far_clusters_agree_with_adding_up_every_triangle() {
        // A ball of many triangles, measured from points near and far.
        let mesh = crate::Mesh::ball(glam::Vec3::splat(2.0));
        let triangles: Vec<[DVec3; 3]> = mesh
            .triangles
            .iter()
            .map(|t| t.corners.map(|k| mesh.positions[k as usize].as_dvec3()))
            .collect();
        let winding = Winding::new(triangles.clone());
        for point in [
            DVec3::new(0.2, 0.1, 0.0),
            DVec3::new(0.0, 0.95, 0.0),
            DVec3::new(1.2, 0.0, 0.3),
            DVec3::new(4.0, 3.0, -2.0),
        ] {
            let exact: f64 = triangles
                .iter()
                .map(|&t| solid_angle(t, point))
                .sum::<f64>()
                / (4.0 * std::f64::consts::PI);
            assert!((winding.at(point) - exact).abs() < 0.05, "{point}");
            assert_eq!(winding.at(point) > 0.5, exact > 0.5, "{point}");
        }
    }
}
