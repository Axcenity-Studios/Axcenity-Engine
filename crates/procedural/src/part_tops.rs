//! The tops of the blocks a road is drawn on. A road that follows the
//! ground read only the terrain's height, so one drawn across a baseplate
//! or a block sank to the terrain under it (or, with no terrain, stayed at
//! the height of its points, bumps and all). [`Tops`] gives the top of the
//! highest Part under a spot, so the road lies on it (flat on a flat
//! block, up a tilted one), and Apply leaves the terrain under the block
//! alone ([`Held::on_part`](crate::elevation::Held::on_part)).
//!
//! Only anchored, colliding Parts count (a Block, or any Part's box), not
//! models (a MeshPart's box is far bigger than what's drawn), anything
//! a generator makes (a road's own pieces) nor a character's parts (a
//! controller anchors what it moves, but a character walks about). Each is an
//! [`Obstacle`](crate::obstacles::Obstacle), the box scatter rules keep
//! off and floor plans stand on.

use std::hash::{Hash, Hasher};

use axcenity_core::{ClassName, World};
use glam::Vec2;

use crate::obstacles::Obstacle;

/// How far over a road's drawn point a block's top may be and still be
/// what it's on: clicking a block's top puts the point on it, within a
/// little.
pub(crate) const TOP_REACH: f32 = 1.0;

/// The blocks in a world a road can lie on.
#[derive(Default)]
pub(crate) struct Tops {
    solids: Vec<Obstacle>,
}

impl Tops {
    /// Every anchored, colliding Part in `world`'s Workspace, but those a
    /// generator made and those in a character.
    pub(crate) fn of(world: &World) -> Tops {
        let solids = world
            .all_below(world.workspace(), |class| {
                matches!(class, ClassName::Part | ClassName::SpawnLocation)
            })
            .into_iter()
            .filter(|&id| axcenity_core::spline::generator_of(world, id).is_none())
            .filter(|&id| !crate::obstacles::in_a_character(world, id))
            .filter_map(|id| Obstacle::of(world.get(id)?))
            .collect();
        Tops { solids }
    }

    /// Whether there are none.
    pub(crate) fn is_empty(&self) -> bool {
        self.solids.is_empty()
    }

    /// The highest top of a block under world `at` (X, Z) that's no higher
    /// than `up_to`: where a ray straight down from `up_to` first meets a
    /// block. A block reaching over `up_to` there (the road runs under or
    /// through it) doesn't count.
    pub(crate) fn at(&self, at: Vec2, up_to: f32) -> Option<f32> {
        self.solids
            .iter()
            .filter_map(|solid| solid.top_under(at, up_to))
            .reduce(f32::max)
    }

    /// Feeds where every block whose box, seen from above, reaches within
    /// `margin` of `min`..`max` (world X and Z) is into `hasher`, so a road
    /// that may lie on them is made again when one under it moves, and not
    /// when something moves elsewhere (a door swinging across the map).
    pub(crate) fn hash_near(&self, min: Vec2, max: Vec2, margin: f32, hasher: &mut impl Hasher) {
        for solid in &self.solids {
            if solid.overlaps(min, max, margin) {
                solid.hash.hash(hasher);
            }
        }
    }
}
