//! Solid modeling: the union, difference and intersection of closed meshes
//! (Phase 50), with a BSP tree of each.
//!
//! Each mesh becomes a tree of planes: a polygon's plane splits space, the
//! polygons in front of it go down one branch and the ones behind it down
//! the other. Clipping one mesh's polygons by the other's tree keeps only
//! the pieces outside (or, inverted, inside) it, and the operations are
//! those clips put together (Evan Wallace's csg.js does the same).
//!
//! Splitting leaves corners in the middle of a neighbour's edge (a
//! T-junction), and the two sides of a split edge can work out its point a
//! hair apart. So afterwards corners that close are made one, each edge
//! gets the corners lying on it, and each polygon is ear-clipped into
//! triangles: the result is closed, so it can be the input of the next
//! operation. Flat faces are then filled again without their needless
//! corners, as after a cut.
//!
//! The work is in f64 with the meshes moved and scaled into a unit box, so
//! one tolerance fits a pebble and a castle alike.
//!
//! That's for two clean solids ([`Mesh::is_clean_solid`]). Anything else,
//! such as an imported model with holes or overlapping pieces, goes through
//! [`open`], which cuts with the same trees but asks a winding number
//! ([`winding`]) what's inside.

mod open;
mod tidy;
mod winding;

use std::collections::HashMap;

use glam::{DVec2, DVec3};

use crate::fill::fill;
use crate::merge::merge_flat_faces;
use crate::{Mesh, Surface, Triangle};

/// Points this close to a plane, in the unit box, count as on it.
const ON_PLANE: f64 = 1e-6;

/// Corners this close together, in the unit box, are one corner.
const SAME_POINT: f64 = 1e-5;

/// Which solid to make of two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Everything inside either.
    Union,
    /// Everything inside the first and outside the second.
    Subtract,
    /// Everything inside both.
    Intersect,
}

impl Mesh {
    /// The number of edges (matched by position) without exactly one
    /// partner running the other way. 0 for a closed mesh whose triangles
    /// all face out (or all in).
    pub fn open_edges(&self) -> usize {
        let key = |corner: u32| crate::position_key(self.positions[corner as usize]);
        let mut edges: HashMap<([u32; 3], [u32; 3]), i32> = HashMap::new();
        for triangle in &self.triangles {
            let [a, b, c] = triangle.corners.map(key);
            for (from, to) in [(a, b), (b, c), (c, a)] {
                if from != to {
                    *edges.entry((from, to)).or_default() += 1;
                }
            }
        }
        edges
            .iter()
            .filter(|&(&(from, to), &count)| count != 1 || edges.get(&(to, from)) != Some(&1))
            .count()
    }

    /// True when it's closed and its separate pieces (shells) don't
    /// overlap, so a BSP tree of it knows its inside exactly. A mesh of two
    /// boxes apart is clean; one box inside another, or two crossing, or
    /// any hole, isn't.
    pub fn is_clean_solid(&self) -> bool {
        if self.open_edges() != 0 {
            return false;
        }
        let shells = self.shell_bounds();
        shells.iter().enumerate().all(|(i, (min_a, max_a))| {
            shells[i + 1..]
                .iter()
                .all(|(min_b, max_b)| min_a.cmpgt(*max_b).any() || min_b.cmpgt(*max_a).any())
        })
    }

    /// The box around each piece of triangles joined edge to edge (matched
    /// by position), in the order their first triangles come.
    fn shell_bounds(&self) -> Vec<(glam::Vec3, glam::Vec3)> {
        let shells = self.shells();
        let mut boxes: Vec<(glam::Vec3, glam::Vec3)> = Vec::new();
        let mut index_of: HashMap<u32, usize> = HashMap::new();
        for (triangle, &shell) in self.triangles.iter().zip(&shells) {
            let at = *index_of.entry(shell).or_insert_with(|| {
                boxes.push((glam::Vec3::INFINITY, glam::Vec3::NEG_INFINITY));
                boxes.len() - 1
            });
            for corner in triangle.corners {
                let p = self.positions[corner as usize];
                boxes[at].0 = boxes[at].0.min(p);
                boxes[at].1 = boxes[at].1.max(p);
            }
        }
        boxes
    }

    /// Which shell each triangle is in: the triangles joined edge to edge,
    /// matched by position, share a number (one of theirs).
    pub(crate) fn shells(&self) -> Vec<u32> {
        let mut parent: Vec<u32> = (0..self.triangles.len() as u32).collect();
        fn root(parent: &mut [u32], mut k: u32) -> u32 {
            while parent[k as usize] != k {
                parent[k as usize] = parent[parent[k as usize] as usize];
                k = parent[k as usize];
            }
            k
        }
        let key = |corner: u32| crate::position_key(self.positions[corner as usize]);
        let mut by_edge: HashMap<([u32; 3], [u32; 3]), u32> = HashMap::new();
        for (index, triangle) in self.triangles.iter().enumerate() {
            let [a, b, c] = triangle.corners.map(key);
            for (from, to) in [(a, b), (b, c), (c, a)] {
                if from == to {
                    continue;
                }
                let edge = if from < to { (from, to) } else { (to, from) };
                match by_edge.get(&edge) {
                    Some(&other) => {
                        let (x, y) = (root(&mut parent, other), root(&mut parent, index as u32));
                        if x != y {
                            parent[x.max(y) as usize] = x.min(y);
                        }
                    }
                    None => {
                        by_edge.insert(edge, index as u32);
                    }
                }
            }
        }
        (0..self.triangles.len() as u32)
            .map(|k| root(&mut parent, k))
            .collect()
    }
}

/// `a` and `b` combined by `operation`, with every triangle keeping the
/// surface of the one it came from. An empty mesh when nothing is left
/// (two that don't touch, intersected).
///
/// Two clean solids ([`Mesh::is_clean_solid`]) give a closed result, so it
/// can be combined again the same way. Any other mesh works too: an open
/// sheet has no inside, so it cuts nothing, but its pieces inside the other
/// go (see [`open`]); a closed mesh with a few holes is still inside where
/// it plainly wraps round. The result then has the holes it had.
pub fn boolean(a: &Mesh, b: &Mesh, operation: Operation) -> Mesh {
    let (min_a, max_a) = a.bounds();
    let (min_b, max_b) = b.bounds();
    let (min, max) = match (a.is_empty(), b.is_empty()) {
        (true, true) => return Mesh::default(),
        (false, true) => (min_a, max_a),
        (true, false) => (min_b, max_b),
        (false, false) => (min_a.min(min_b), max_a.max(max_b)),
    };
    let unit = Unit {
        center: ((min + max) / 2.0).as_dvec3(),
        scale: (max - min).max_element().max(1e-9) as f64,
    };
    if !(a.is_clean_solid() && b.is_clean_solid()) {
        let kept = open::boolean(polygons(a, &unit), polygons(b, &unit), operation);
        return finish(to_mesh(kept, &unit));
    }
    let mut first = Node::new(polygons(a, &unit));
    let mut second = Node::new(polygons(b, &unit));
    match operation {
        Operation::Union => {
            first.clip_to(&second);
            second.clip_to(&first);
            second.invert();
            second.clip_to(&first);
            second.invert();
            first.build(second.all_polygons());
        }
        Operation::Subtract => {
            first.invert();
            first.clip_to(&second);
            second.clip_to(&first);
            second.invert();
            second.clip_to(&first);
            second.invert();
            first.build(second.all_polygons());
            first.invert();
        }
        Operation::Intersect => {
            first.invert();
            second.clip_to(&first);
            second.invert();
            first.clip_to(&second);
            second.clip_to(&first);
            first.build(second.all_polygons());
            first.invert();
        }
    }
    finish(to_mesh(first.all_polygons(), &unit))
}

/// `result` with its flat faces filled again without needless corners.
fn finish(result: Mesh) -> Mesh {
    if result.is_empty() {
        return result;
    }
    let merged = merge_flat_faces(&result, &|_| false);
    // Merging only ever leaves out corners both sides agree on; should it
    // open the mesh anyway (or open it more, for one with holes), the
    // unmerged one is kept.
    if merged.open_edges() <= result.open_edges() {
        merged
    } else {
        result
    }
}

/// How the meshes were moved into the unit box: `(p - center) / scale`.
struct Unit {
    center: DVec3,
    scale: f64,
}

#[derive(Clone, Copy, Debug)]
struct Vertex {
    position: DVec3,
    normal: DVec3,
    uv: DVec2,
}

impl Vertex {
    fn lerp(&self, other: &Vertex, t: f64) -> Vertex {
        Vertex {
            position: self.position.lerp(other.position, t),
            normal: self.normal.lerp(other.normal, t),
            uv: self.uv.lerp(other.uv, t),
        }
    }
}

/// Points p with `normal · p == offset` are on it; greater is in front.
#[derive(Clone, Copy, Debug)]
struct Plane {
    normal: DVec3,
    offset: f64,
}

impl Plane {
    fn flipped(self) -> Plane {
        Plane {
            normal: -self.normal,
            offset: -self.offset,
        }
    }

    fn distance(&self, point: DVec3) -> f64 {
        self.normal.dot(point) - self.offset
    }
}

/// A flat convex polygon, counter-clockwise seen from in front.
#[derive(Clone, Debug)]
struct Polygon {
    vertices: Vec<Vertex>,
    plane: Plane,
    surface: Surface,
}

impl Polygon {
    fn flip(&mut self) {
        self.vertices.reverse();
        for vertex in &mut self.vertices {
            vertex.normal = -vertex.normal;
        }
        self.plane = self.plane.flipped();
    }
}

/// `mesh`'s triangles as polygons in the unit box, with touching triangles
/// in one plane joined into convex polygons (see [`join_flat`]). Triangles
/// with no area are left out: they have no plane.
fn polygons(mesh: &Mesh, unit: &Unit) -> Vec<Polygon> {
    join_flat(triangle_polygons(mesh, unit))
}

/// Each of `mesh`'s triangles as a polygon in the unit box.
fn triangle_polygons(mesh: &Mesh, unit: &Unit) -> Vec<Polygon> {
    mesh.triangles
        .iter()
        .filter_map(|triangle| {
            let vertices: Vec<Vertex> = triangle
                .corners
                .iter()
                .map(|&corner| Vertex {
                    position: (mesh.positions[corner as usize].as_dvec3() - unit.center)
                        / unit.scale,
                    normal: mesh.normals[corner as usize].as_dvec3(),
                    uv: mesh.uvs[corner as usize].as_dvec2(),
                })
                .collect();
            let [a, b, c] = [0, 1, 2].map(|k| vertices[k].position);
            let normal = (b - a).cross(c - a).try_normalize()?;
            Some(Polygon {
                plane: Plane {
                    normal,
                    offset: normal.dot(a),
                },
                vertices,
                surface: triangle.surface,
            })
        })
        .collect()
}

/// Joins touching polygons in one plane, with one surface and the same
/// normals and uvs where they meet, while what they make stays convex.
///
/// A mesh's quads come as two triangles. Kept apart, every plane that cuts
/// across the quad cuts its diagonal too, leaving an extra corner in the
/// middle of the cut, and a cylinder's side cut through comes out as a
/// zig-zag with twice the corners it needs.
fn join_flat(polygons: Vec<Polygon>) -> Vec<Polygon> {
    let key = |vertex: &Vertex| vertex.position.to_array().map(f64::to_bits);
    let mut polygons: Vec<Option<Polygon>> = polygons.into_iter().map(Some).collect();
    let mut by_edge: HashMap<([u64; 3], [u64; 3]), usize> = HashMap::new();
    let edges = |polygon: &Polygon| -> Vec<([u64; 3], [u64; 3])> {
        let ring = &polygon.vertices;
        (0..ring.len())
            .map(|k| (key(&ring[k]), key(&ring[(k + 1) % ring.len()])))
            .collect()
    };
    for (index, polygon) in polygons.iter().enumerate() {
        for edge in edges(polygon.as_ref().expect("all there")) {
            by_edge.insert(edge, index);
        }
    }
    for index in 0..polygons.len() {
        'grow: while let Some(polygon) = &polygons[index] {
            for (k, (from, to)) in edges(polygon).into_iter().enumerate() {
                let Some(&other) = by_edge.get(&(to, from)) else {
                    continue;
                };
                if other == index {
                    continue;
                }
                let Some(joined) = polygons[other]
                    .as_ref()
                    .and_then(|neighbour| joined(polygon, k, neighbour))
                else {
                    continue;
                };
                for edge in edges(polygon) {
                    by_edge.remove(&edge);
                }
                for edge in edges(polygons[other].as_ref().expect("checked")) {
                    by_edge.remove(&edge);
                }
                for edge in edges(&joined) {
                    by_edge.insert(edge, index);
                }
                polygons[index] = Some(joined);
                polygons[other] = None;
                continue 'grow;
            }
            break;
        }
    }
    polygons.into_iter().flatten().collect()
}

/// `a` and `b` as one convex polygon, joined along `a`'s `k`th edge (which
/// `b` has the other way round), or `None` if they can't be.
fn joined(a: &Polygon, k: usize, b: &Polygon) -> Option<Polygon> {
    let same_vertex = |x: &Vertex, y: &Vertex| {
        x.position == y.position
            && x.normal.distance(y.normal) <= ON_PLANE
            && x.uv.distance(y.uv) <= ON_PLANE
    };
    if a.surface != b.surface || a.plane.normal.dot(b.plane.normal) < 1.0 - 1e-9 {
        return None;
    }
    if b.vertices
        .iter()
        .any(|vertex| a.plane.distance(vertex.position).abs() > ON_PLANE)
    {
        return None;
    }
    let n = a.vertices.len();
    let (from, to) = (a.vertices[k], a.vertices[(k + 1) % n]);
    let start = b
        .vertices
        .iter()
        .position(|vertex| vertex.position == to.position)?;
    let m = b.vertices.len();
    if !same_vertex(&b.vertices[start], &to) || !same_vertex(&b.vertices[(start + 1) % m], &from) {
        return None;
    }
    // Round `a` from the end of the shared edge back to its start, then
    // `b`'s corners between them.
    let mut ring: Vec<Vertex> = (0..n).map(|i| a.vertices[(k + 1 + i) % n]).collect();
    ring.extend((2..m).map(|i| b.vertices[(start + i) % m]));
    // Sharing more than one edge would list a corner twice.
    for (i, vertex) in ring.iter().enumerate() {
        if ring[i + 1..]
            .iter()
            .any(|other| other.position == vertex.position)
        {
            return None;
        }
    }
    let convex = (0..ring.len()).all(|i| {
        let [p, q, r] = [i, i + 1, i + 2].map(|j| ring[j % ring.len()].position);
        (q - p).cross(r - q).dot(a.plane.normal) >= -ON_PLANE * ON_PLANE
    });
    convex.then_some(Polygon {
        vertices: ring,
        plane: a.plane,
        surface: a.surface,
    })
}

const COPLANAR: u8 = 0;
const FRONT: u8 = 1;
const BACK: u8 = 2;
const SPANNING: u8 = 3;

/// Sorts `polygon` by `plane`: into `coplanar_front` or `coplanar_back` if
/// it's in the plane (by which way it faces), `front` or `back` if it's on
/// one side, or split in two across it.
fn split_polygon(
    plane: &Plane,
    polygon: Polygon,
    coplanar_front: &mut Vec<Polygon>,
    coplanar_back: &mut Vec<Polygon>,
    front: &mut Vec<Polygon>,
    back: &mut Vec<Polygon>,
) {
    let sides: Vec<u8> = polygon
        .vertices
        .iter()
        .map(|vertex| {
            let distance = plane.distance(vertex.position);
            if distance < -ON_PLANE {
                BACK
            } else if distance > ON_PLANE {
                FRONT
            } else {
                COPLANAR
            }
        })
        .collect();
    match sides.iter().fold(COPLANAR, |all, side| all | side) {
        COPLANAR => {
            if plane.normal.dot(polygon.plane.normal) > 0.0 {
                coplanar_front.push(polygon);
            } else {
                coplanar_back.push(polygon);
            }
        }
        FRONT => front.push(polygon),
        BACK => back.push(polygon),
        _ => {
            let count = polygon.vertices.len();
            let (mut ahead, mut behind) = (Vec::new(), Vec::new());
            for i in 0..count {
                let j = (i + 1) % count;
                let (side_i, side_j) = (sides[i], sides[j]);
                let (vi, vj) = (&polygon.vertices[i], &polygon.vertices[j]);
                if side_i != BACK {
                    ahead.push(*vi);
                }
                if side_i != FRONT {
                    behind.push(*vi);
                }
                if (side_i | side_j) == SPANNING {
                    // Worked out from the lower point of the two, so both
                    // polygons beside this edge get the very same point.
                    let (from, to) = if key(vi.position) <= key(vj.position) {
                        (vi, vj)
                    } else {
                        (vj, vi)
                    };
                    let t = plane.distance(from.position)
                        / plane.normal.dot(from.position - to.position);
                    let crossing = from.lerp(to, t);
                    ahead.push(crossing);
                    behind.push(crossing);
                }
            }
            let piece = |vertices: Vec<Vertex>| Polygon {
                vertices,
                plane: polygon.plane,
                surface: polygon.surface,
            };
            if ahead.len() >= 3 {
                front.push(piece(ahead));
            }
            if behind.len() >= 3 {
                back.push(piece(behind));
            }
        }
    }
}

/// A point's bits, for ordering the ends of an edge the same way from
/// either side.
fn key(point: DVec3) -> [u64; 3] {
    (point + DVec3::ZERO).to_array().map(f64::to_bits)
}

/// A BSP tree: the polygons in its plane, and the trees in front of and
/// behind it.
///
/// Every plane is a polygon's, the first one left at each node, so a convex
/// mesh's tree is as deep as it has polygons: every polygon is behind every
/// other's plane. So nothing here recurses: walks keep their own stack, and
/// dropping a tree takes it apart a node at a time (REM-P1-07: two
/// 2,000-triangle balls overflowed a small thread's stack).
#[derive(Default)]
struct Node {
    plane: Option<Plane>,
    front: Option<Box<Node>>,
    back: Option<Box<Node>>,
    polygons: Vec<Polygon>,
}

impl Drop for Node {
    fn drop(&mut self) {
        let mut below: Vec<Box<Node>> = self.front.take().into_iter().collect();
        below.extend(self.back.take());
        while let Some(mut node) = below.pop() {
            below.extend(node.front.take());
            below.extend(node.back.take());
            // `node` goes here with no children, so its drop doesn't recurse.
        }
    }
}

impl Node {
    fn new(polygons: Vec<Polygon>) -> Node {
        let mut node = Node::default();
        node.build(polygons);
        node
    }

    /// Every node, each once, in no particular order.
    fn each_mut(&mut self, mut visit: impl FnMut(&mut Node)) {
        let mut stack: Vec<&mut Node> = vec![self];
        while let Some(node) = stack.pop() {
            visit(node);
            let Node { front, back, .. } = node;
            stack.extend(front.as_deref_mut());
            stack.extend(back.as_deref_mut());
        }
    }

    /// Turns the solid inside out: inside becomes outside.
    fn invert(&mut self) {
        self.each_mut(|node| {
            for polygon in &mut node.polygons {
                polygon.flip();
            }
            node.plane = node.plane.map(Plane::flipped);
            std::mem::swap(&mut node.front, &mut node.back);
        });
    }

    /// `polygons` sorted down the tree and split by every plane they meet.
    /// What reaches the front of a last plane is kept, and what reaches the
    /// back of one too when `keep_behind` (else that's inside the solid
    /// and goes). In the tree's order: what went in front, then behind.
    fn sort_down(&self, polygons: Vec<Polygon>, keep_behind: bool) -> Vec<Polygon> {
        /// What's left to do, last pushed first.
        enum Task<'a> {
            Sort(&'a Node, Vec<Polygon>),
            Keep(Vec<Polygon>),
        }
        let mut kept = Vec::new();
        let mut stack = vec![Task::Sort(self, polygons)];
        while let Some(task) = stack.pop() {
            let (node, polygons) = match task {
                Task::Keep(polygons) => {
                    kept.extend(polygons);
                    continue;
                }
                Task::Sort(node, polygons) => (node, polygons),
            };
            let Some(plane) = &node.plane else {
                kept.extend(polygons);
                continue;
            };
            let (mut front, mut back) = (Vec::new(), Vec::new());
            for polygon in polygons {
                // Coplanar polygons go with the side they face.
                let (mut coplanar_front, mut coplanar_back) = (Vec::new(), Vec::new());
                split_polygon(
                    plane,
                    polygon,
                    &mut coplanar_front,
                    &mut coplanar_back,
                    &mut front,
                    &mut back,
                );
                front.append(&mut coplanar_front);
                back.append(&mut coplanar_back);
            }
            // The back's work is pushed first, so the front's is done (and
            // its pieces kept) before it.
            match &node.back {
                Some(behind) => stack.push(Task::Sort(behind, back)),
                None if keep_behind => stack.push(Task::Keep(back)),
                // Nothing behind the last plane: that's inside, so it goes.
                None => {}
            }
            match &node.front {
                Some(ahead) => stack.push(Task::Sort(ahead, front)),
                None => stack.push(Task::Keep(front)),
            }
        }
        kept
    }

    /// `polygons` without the pieces inside this tree's solid.
    fn clip_polygons(&self, polygons: Vec<Polygon>) -> Vec<Polygon> {
        self.sort_down(polygons, false)
    }

    /// Removes the pieces of this tree's polygons inside `other`'s solid.
    fn clip_to(&mut self, other: &Node) {
        self.each_mut(|node| {
            node.polygons = other.clip_polygons(std::mem::take(&mut node.polygons));
        });
    }

    /// `polygons` cut by every plane they meet going down the tree, all
    /// kept: no piece crosses one of the tree's polygons.
    fn fragment(&self, polygons: Vec<Polygon>) -> Vec<Polygon> {
        self.sort_down(polygons, true)
    }

    /// Every polygon in the tree: a node's, then its front's, then its
    /// back's.
    fn all_polygons(&self) -> Vec<Polygon> {
        let mut all = Vec::new();
        let mut stack: Vec<&Node> = vec![self];
        while let Some(node) = stack.pop() {
            all.extend(node.polygons.iter().cloned());
            stack.extend(node.back.as_deref());
            stack.extend(node.front.as_deref());
        }
        all
    }

    /// Adds `polygons` to the tree, splitting them by its planes.
    fn build(&mut self, polygons: Vec<Polygon>) {
        let mut stack: Vec<(&mut Node, Vec<Polygon>)> = vec![(self, polygons)];
        while let Some((node, polygons)) = stack.pop() {
            let Some(first) = polygons.first() else {
                continue;
            };
            let plane = *node.plane.get_or_insert(first.plane);
            let (mut front, mut back) = (Vec::new(), Vec::new());
            let mut coplanar = Vec::new();
            for polygon in polygons {
                let mut coplanar_back = Vec::new();
                split_polygon(
                    &plane,
                    polygon,
                    &mut coplanar,
                    &mut coplanar_back,
                    &mut front,
                    &mut back,
                );
                coplanar.append(&mut coplanar_back);
            }
            let Node {
                front: ahead,
                back: behind,
                polygons: own,
                ..
            } = node;
            own.extend(coplanar);
            if !front.is_empty() {
                stack.push((ahead.get_or_insert_with(Box::default), front));
            }
            if !back.is_empty() {
                stack.push((behind.get_or_insert_with(Box::default), back));
            }
        }
    }
}

/// The polygons as a closed triangle mesh back in the meshes' own space:
/// near corners made one, every corner lying on an edge added to it, then
/// each polygon ear-clipped.
fn to_mesh(polygons: Vec<Polygon>, unit: &Unit) -> Mesh {
    // One id per distinct corner, by a grid of SAME_POINT cells: a point
    // takes the id of any close one in its cell or the cells around it.
    let mut points: Vec<DVec3> = Vec::new();
    let mut grid: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
    let cell = |p: DVec3| (p / (SAME_POINT * 4.0)).floor().as_i64vec3().to_array();
    let mut id_of = |p: DVec3| -> u32 {
        let [x, y, z] = cell(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(ids) = grid.get(&[x + dx, y + dy, z + dz]) {
                        for &id in ids {
                            if points[id as usize].distance(p) <= SAME_POINT {
                                return id;
                            }
                        }
                    }
                }
            }
        }
        let id = points.len() as u32;
        points.push(p);
        grid.entry([x, y, z]).or_default().push(id);
        id
    };
    let rings: Vec<Vec<(u32, Vertex)>> = polygons
        .iter()
        .map(|polygon| {
            let mut ring: Vec<(u32, Vertex)> = polygon
                .vertices
                .iter()
                .map(|vertex| (id_of(vertex.position), *vertex))
                .collect();
            ring.dedup_by_key(|(id, _)| *id);
            while ring.len() > 1 && ring.first().map(|c| c.0) == ring.last().map(|c| c.0) {
                ring.pop();
            }
            ring
        })
        .collect();

    // Corners on each polygon's edges, found through a coarse grid of the
    // points so each edge only looks at the points near it.
    let reach = 1.0 / 16.0;
    let coarse = |p: DVec3| (p / reach).floor().as_i64vec3();
    let mut near: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
    for (id, &point) in points.iter().enumerate() {
        near.entry(coarse(point).to_array())
            .or_default()
            .push(id as u32);
    }

    let mut mesh = Mesh::default();
    for (polygon, ring) in polygons.iter().zip(rings) {
        if ring.len() < 3 {
            continue;
        }
        let mut corners: Vec<(u32, Vertex)> = Vec::new();
        for k in 0..ring.len() {
            let (a, va) = ring[k];
            let (b, vb) = ring[(k + 1) % ring.len()];
            corners.push((a, va));
            let (pa, pb) = (points[a as usize], points[b as usize]);
            let length2 = pa.distance_squared(pb);
            if length2 <= 0.0 {
                continue;
            }
            let pad = DVec3::splat(SAME_POINT);
            let (low, high) = (coarse(pa.min(pb) - pad), coarse(pa.max(pb) + pad));
            let mut on_edge: Vec<(f64, u32)> = Vec::new();
            for x in low.x..=high.x {
                for y in low.y..=high.y {
                    for z in low.z..=high.z {
                        let Some(ids) = near.get(&[x, y, z]) else {
                            continue;
                        };
                        for &id in ids {
                            if id == a || id == b {
                                continue;
                            }
                            let p = points[id as usize];
                            let t = (p - pa).dot(pb - pa) / length2;
                            if t <= 0.0 || t >= 1.0 {
                                continue;
                            }
                            if (pa + (pb - pa) * t).distance(p) <= SAME_POINT {
                                on_edge.push((t, id));
                            }
                        }
                    }
                }
            }
            on_edge.sort_by(|x, y| x.0.total_cmp(&y.0));
            for (t, id) in on_edge {
                corners.push((id, va.lerp(&vb, t)));
            }
        }

        // Flattened onto the polygon's plane and ear-clipped, which copes
        // with the corners now lying in a straight line along its edges.
        let normal = polygon.plane.normal;
        let u = normal.any_orthonormal_vector();
        let v = normal.cross(u);
        let flat: Vec<DVec2> = corners
            .iter()
            .map(|(id, _)| {
                let p = points[*id as usize];
                DVec2::new(p.dot(u), p.dot(v))
            })
            .collect();
        let lap: Vec<u32> = (0..corners.len() as u32).collect();
        let first = mesh.positions.len() as u32;
        for (id, vertex) in &corners {
            let position = points[*id as usize] * unit.scale + unit.center;
            mesh.push_vertex(
                position.as_vec3(),
                vertex.normal.normalize_or_zero().as_vec3(),
                vertex.uv.as_vec2(),
            );
        }
        for triangle in fill(&flat, vec![lap]) {
            mesh.triangles.push(Triangle {
                corners: triangle.map(|k| first + k),
                surface: polygon.surface,
            });
        }
    }
    // Every corner of one id is the same f32 position, so edges match.
    mesh
}
