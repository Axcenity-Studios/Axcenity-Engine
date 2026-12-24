//! Triangle order for the graphics card's vertex reuse: each imported
//! primitive's triangles, and its simpler copies', are put in the order
//! meshoptimizer's vertex cache optimisation picks (`meshopt`, MIT, already
//! the simplifier's library), so a corner shared by neighbouring triangles
//! is shaded once rather than once per triangle as often as the card
//! allows. The corners themselves and what each triangle is don't change,
//! only the order triangles are listed in.
//!
//! Exported files list triangles in their modelling tool's order; the
//! repository's own models averaged 1.39 vertex shader runs a triangle
//! (ACMR, a 16-entry cache) and 0.73 once ordered
//! (`docs/research/native-rt-virtual-geometry-gi.md`). Every pass that
//! draws a model's triangles gains: the prepass, each shadow cascade and
//! lamp shadow, the scene pass and motion vectors.
//!
//! Left in their file's order: see-through primitives (`AlphaMode::Blend`),
//! whose triangles may be listed back to front on purpose, and small ones
//! ([`MIN_TRIANGLES`]). `AXCENITY_NO_VERTEX_ORDER` turns it off, to
//! measure without; cooked models made with it on aren't read with it off
//! (`cooked_model.rs`).

use super::{AlphaMode, Primitive};

/// Primitives with fewer triangles than this keep their order: there is
/// little to reuse, and a card does such a mesh's corners in one go.
pub(super) const MIN_TRIANGLES: usize = 64;

/// Whether triangles are ordered: unless `AXCENITY_NO_VERTEX_ORDER` is set.
pub(crate) fn on() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    !*OFF.get_or_init(|| std::env::var_os("AXCENITY_NO_VERTEX_ORDER").is_some())
}

/// Orders the triangles of each of `primitives` and of their simpler
/// copies, when [`on`].
pub(super) fn order(primitives: &mut [Primitive]) {
    if !on() {
        return;
    }
    for primitive in primitives {
        order_one(primitive);
        order(&mut primitive.lods);
    }
}

fn order_one(primitive: &mut Primitive) {
    let corners = primitive.positions.len();
    let indices = &primitive.indices;
    let worth_it = indices.len() / 3 >= MIN_TRIANGLES
        && indices.len().is_multiple_of(3)
        && !matches!(primitive.material.alpha_mode, AlphaMode::Blend)
        // meshoptimizer asserts every index is a corner.
        && indices.iter().all(|&index| (index as usize) < corners);
    if worth_it {
        primitive.indices = meshopt::optimize_vertex_cache(indices, corners);
    }
}

/// The average number of corners a 16-entry vertex cache shades per
/// triangle of `indices` (ACMR): 3 with no reuse, about 0.5 at best on a
/// big grid.
#[cfg(test)]
pub(super) fn acmr(indices: &[u32], corners: usize) -> f32 {
    meshopt::analyze_vertex_cache(indices, corners, 16, 0, 0).acmr
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `cells` by `cells` grid of squares, its triangles listed in a
    /// scrambled (but fixed) order, as a modelling tool's export can be.
    fn scrambled_grid(cells: u32) -> Primitive {
        let side = cells + 1;
        let mut primitive = Primitive {
            key: super::super::new_key(),
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            regions: Vec::new(),
            skin_uvs: Vec::new(),
            colors: Vec::new(),
            tangents: Vec::new(),
            indices: Vec::new(),
            material: Default::default(),
            joints: Vec::new(),
            weights: Vec::new(),
            morphs: Vec::new(),
            anchors: Vec::new(),
            strands: Vec::new(),
            lods: Vec::new(),
            clusters: None,
            level: 0,
            object: String::new(),
        };
        for y in 0..side {
            for x in 0..side {
                primitive.positions.push([x as f32, 0.0, y as f32]);
                primitive.normals.push([0.0, 1.0, 0.0]);
            }
        }
        let mut triangles = Vec::new();
        for y in 0..cells {
            for x in 0..cells {
                let at = y * side + x;
                triangles.push([at, at + side, at + 1]);
                triangles.push([at + 1, at + side, at + side + 1]);
            }
        }
        // A fixed shuffle: step through the list by a stride prime to its
        // length.
        let count = triangles.len();
        let stride = 7919 % count.max(1);
        let stride = if stride == 0 { 1 } else { stride };
        let mut at = 0;
        for _ in 0..count {
            primitive.indices.extend(triangles[at]);
            at = (at + stride) % count;
        }
        primitive
    }

    fn sorted_triangles(indices: &[u32]) -> Vec<[u32; 3]> {
        let mut triangles: Vec<[u32; 3]> = indices
            .chunks_exact(3)
            .map(|triangle| {
                // The same triangle may start at another of its corners.
                let turn = (0..3).min_by_key(|&start| triangle[start]).unwrap_or(0);
                [0, 1, 2].map(|k| triangle[(turn + k) % 3])
            })
            .collect();
        triangles.sort_unstable();
        triangles
    }

    #[test]
    fn a_big_primitive_is_reordered_for_reuse_and_keeps_its_triangles() {
        let mut primitives = vec![scrambled_grid(40)];
        let before = primitives[0].indices.clone();
        let corners = primitives[0].positions.len();
        order(&mut primitives);
        let after = &primitives[0].indices;
        if on() {
            assert!(
                acmr(after, corners) < 0.8 * acmr(&before, corners),
                "{} -> {}",
                acmr(&before, corners),
                acmr(after, corners)
            );
        }
        // The same triangles, each facing the same way.
        assert_eq!(sorted_triangles(after), sorted_triangles(&before));
    }

    #[test]
    fn simpler_copies_are_reordered_too() {
        let mut full = scrambled_grid(20);
        full.lods.push(scrambled_grid(12));
        let before = full.lods[0].indices.clone();
        let corners = full.lods[0].positions.len();
        let mut primitives = vec![full];
        order(&mut primitives);
        if on() {
            assert!(acmr(&primitives[0].lods[0].indices, corners) < acmr(&before, corners));
        }
    }

    #[test]
    fn see_through_and_small_primitives_keep_their_order() {
        let mut glass = scrambled_grid(20);
        glass.material.alpha_mode = AlphaMode::Blend;
        let small = scrambled_grid(4);
        assert!(small.indices.len() / 3 < MIN_TRIANGLES);
        let before = [glass.indices.clone(), small.indices.clone()];
        let mut primitives = vec![glass, small];
        order(&mut primitives);
        assert_eq!(primitives[0].indices, before[0]);
        assert_eq!(primitives[1].indices, before[1]);
    }

    #[test]
    fn a_triangle_naming_a_missing_corner_is_left_alone() {
        let mut broken = scrambled_grid(20);
        broken.indices[0] = broken.positions.len() as u32;
        let before = broken.indices.clone();
        let mut primitives = vec![broken];
        order(&mut primitives);
        assert_eq!(primitives[0].indices, before);
    }
}
