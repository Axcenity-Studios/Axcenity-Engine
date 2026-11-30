//! Booleans of meshes that aren't clean closed solids: an imported model
//! with holes, gaps, open sheets (leaves, cards, a ground plane), several
//! shells overlapping or nested, or bits that touch along one edge only.
//!
//! The closed path's BSP trees decide inside from the trees alone, which is
//! only right for a closed mesh. Here a tree is only used to cut each
//! mesh's polygons where the other's surface crosses them; whether a piece
//! is inside the other is then asked of the other's generalized winding
//! number ([`Winding`]) just in front of and just behind the piece's
//! middle. Both inside means it's inside; both outside, outside; one of
//! each means it lies on the other's surface, facing the same way or
//! the other way. An open sheet has no inside (its winding number never
//! reaches a half), so it cuts nothing, but its own pieces inside the
//! other solids are taken away by a union, and kept by an intersection
//! (which clips it to the solid). A cutter's piece is a wall of the hollow
//! it cuts only where the cutter's own winding number crosses a half
//! across it, so a sheet or a cutter's inner shells add no walls.
//!
//! Only polygons in the box where the two meshes' boxes overlap can cut or
//! be cut, so only they go through a tree: a big model unioned with a part
//! at its corner stays quick.

use glam::DVec3;

use super::winding::Winding;
use super::{Node, ON_PLANE, Operation, Polygon};

/// How far either side of a piece its winding number is read, in the unit
/// box: past `ON_PLANE`, well short of any detail worth keeping.
const STEP: f64 = 1e-5;

/// Where a piece of one mesh is, against the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Where {
    Outside,
    Inside,
    /// On the other's surface, facing the way it does.
    Same,
    /// On the other's surface, facing against it.
    Opposite,
}

/// `a` and `b` combined by `operation`, as polygons in the unit box.
pub(super) fn boolean(a: Vec<Polygon>, b: Vec<Polygon>, operation: Operation) -> Vec<Polygon> {
    let winding_a = Winding::new(triangles(&a));
    let winding_b = Winding::new(triangles(&b));
    let (pieces_a, pieces_b) = cut_against_each_other(a, b);
    let mut kept = Vec::new();
    for piece in pieces_a {
        let place = classify(&piece, &winding_b);
        let keep = match operation {
            Operation::Union => matches!(place, Where::Outside | Where::Same),
            Operation::Intersect => matches!(place, Where::Inside | Where::Same),
            Operation::Subtract => matches!(place, Where::Outside | Where::Opposite),
        };
        if keep {
            kept.push(piece);
        }
    }
    for mut piece in pieces_b {
        let place = classify(&piece, &winding_a);
        match operation {
            Operation::Union if place == Where::Outside => kept.push(piece),
            Operation::Intersect if place == Where::Inside => kept.push(piece),
            // The cutter's faces become the hollow's walls, facing in:
            // those that bound its inside. An open sheet's don't (it has
            // none), and nor do the faces of one of its shells inside
            // another.
            Operation::Subtract
                if place == Where::Inside
                    && matches!(classify(&piece, &winding_b), Where::Same | Where::Opposite) =>
            {
                piece.flip();
                kept.push(piece);
            }
            _ => {}
        }
    }
    kept
}

/// Each mesh's polygons cut where the other's surface crosses them, so no
/// piece of one crosses the other's surface (a piece may lie on it).
fn cut_against_each_other(a: Vec<Polygon>, b: Vec<Polygon>) -> (Vec<Polygon>, Vec<Polygon>) {
    let (min_a, max_a) = bounds(&a);
    let (min_b, max_b) = bounds(&b);
    let pad = DVec3::splat(ON_PLANE * 4.0);
    let (low, high) = (min_a.max(min_b) - pad, max_a.min(max_b) + pad);
    if low.cmpgt(high).any() {
        return (a, b);
    }
    let touches = |polygon: &Polygon| {
        let (min, max) = polygon_bounds(polygon);
        min.cmple(high).all() && max.cmpge(low).all()
    };
    let (near_a, mut far_a): (Vec<Polygon>, Vec<Polygon>) = a.into_iter().partition(touches);
    let (near_b, mut far_b): (Vec<Polygon>, Vec<Polygon>) = b.into_iter().partition(touches);
    let tree_a = Node::new(near_a.clone());
    let tree_b = Node::new(near_b.clone());
    far_a.extend(tree_b.fragment(near_a));
    far_b.extend(tree_a.fragment(near_b));
    (far_a, far_b)
}

/// Where `piece` is against the mesh `other` winds round.
fn classify(piece: &Polygon, other: &Winding) -> Where {
    let middle = piece
        .vertices
        .iter()
        .map(|vertex| vertex.position)
        .sum::<DVec3>()
        / piece.vertices.len() as f64;
    let normal = piece.plane.normal;
    let ahead = other.at(middle + normal * STEP) > 0.5;
    let behind = other.at(middle - normal * STEP) > 0.5;
    match (behind, ahead) {
        (false, false) => Where::Outside,
        (true, true) => Where::Inside,
        // The other's inside is behind the piece, as the piece's own is.
        (true, false) => Where::Same,
        (false, true) => Where::Opposite,
    }
}

/// Each polygon as a fan of triangles.
fn triangles(polygons: &[Polygon]) -> Vec<[DVec3; 3]> {
    polygons
        .iter()
        .flat_map(|polygon| {
            let ring = &polygon.vertices;
            (1..ring.len().saturating_sub(1))
                .map(move |k| [ring[0].position, ring[k].position, ring[k + 1].position])
        })
        .collect()
}

fn polygon_bounds(polygon: &Polygon) -> (DVec3, DVec3) {
    polygon.vertices.iter().fold(
        (DVec3::INFINITY, DVec3::NEG_INFINITY),
        |(min, max), vertex| (min.min(vertex.position), max.max(vertex.position)),
    )
}

fn bounds(polygons: &[Polygon]) -> (DVec3, DVec3) {
    polygons.iter().map(polygon_bounds).fold(
        (DVec3::INFINITY, DVec3::NEG_INFINITY),
        |(min, max), (low, high)| (min.min(low), max.max(high)),
    )
}
