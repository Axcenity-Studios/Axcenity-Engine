//! The interference check (tool comparison stage 9; the editor's Check
//! Overlaps, `docs/editor/transforms.md`): which parts' solids overlap
//! each other, and how deep, from the same colliders physics uses. Parts
//! that only touch (stacked bricks, a wall on a floor) don't count, and
//! the pieces one generator makes (a floor plan's walls, a road's curbs)
//! aren't checked against each other, since they're meant to meet. Does
//! not create a physics world or change the tree.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, World, spline};
use rapier3d::parry::bounding_volume::{Aabb, BoundingVolume};
use rapier3d::parry::query;
use rapier3d::prelude::Collider;

use super::PartState;
use crate::shapes::{self, Form};

/// Two parts whose solids overlap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overlap {
    pub a: InstanceId,
    pub b: InstanceId,
    /// How far one goes into the other, in units, or `None` when the
    /// shapes say they overlap but can't say how far (two triangle meshes).
    pub depth: Option<f32>,
}

/// Every pair of overlapping parts among `among` and what's inside them
/// (all of the Workspace with `None`), deepest first. Overlaps no deeper
/// than `tolerance` units are touches, not overlaps. A part counts whether
/// or not `CanCollide` is on; Terrains aren't checked.
pub fn overlaps(
    world: &World,
    assets: &Assets,
    among: Option<&[InstanceId]>,
    tolerance: f32,
) -> Vec<Overlap> {
    let roots = match among {
        Some(ids) => ids.to_vec(),
        None => vec![world.workspace()],
    };
    let mut ids: Vec<InstanceId> = Vec::new();
    for root in roots {
        ids.push(root);
        ids.extend(world.descendants_iter(root));
    }
    ids.sort();
    ids.dedup();
    let mut solids: Vec<Checked> = ids
        .into_iter()
        .filter_map(|id| Checked::read(world, assets, id))
        .collect();
    // Sweep along X: only boxes that reach each other along it are tried.
    solids.sort_by(|a, b| a.aabb.mins.x.total_cmp(&b.aabb.mins.x));
    let mut found = Vec::new();
    for (i, a) in solids.iter().enumerate() {
        for b in &solids[i + 1..] {
            if b.aabb.mins.x > a.aabb.maxs.x {
                break;
            }
            if !a.aabb.intersects(&b.aabb) || (a.owner.is_some() && a.owner == b.owner) {
                continue;
            }
            if let Some(depth) = depth(a, b, tolerance) {
                let (first, second) = if a.id < b.id {
                    (a.id, b.id)
                } else {
                    (b.id, a.id)
                };
                found.push(Overlap {
                    a: first,
                    b: second,
                    depth,
                });
            }
        }
    }
    found.sort_by(|x, y| {
        let deep = |o: &Overlap| o.depth.unwrap_or(f32::INFINITY);
        deep(y)
            .total_cmp(&deep(x))
            .then((x.a, x.b).cmp(&(y.a, y.b)))
    });
    found
}

/// One part's solid, ready to test.
struct Checked {
    id: InstanceId,
    collider: Collider,
    aabb: Aabb,
    /// The outermost generator that made it, if one did.
    owner: Option<InstanceId>,
}

impl Checked {
    fn read(world: &World, assets: &Assets, id: InstanceId) -> Option<Self> {
        if !world.get(id)?.class().is_base_part() {
            return None;
        }
        let state = PartState::read(world, id, assets)?;
        if matches!(state.shape, Form::Terrain(_)) {
            return None;
        }
        let mut collider = shapes::collider(&state.shape, super::to_vec3(state.size));
        collider.set_position(state.pose());
        let aabb = collider.compute_aabb();
        Some(Checked {
            id,
            collider,
            aabb,
            owner: owner(world, id),
        })
    }
}

/// What made `id`, as a whole: the outermost generator (or FloorPlan)
/// above the one that made it, so a floor plan's walls, floors and roofs
/// are one owner.
fn owner(world: &World, id: InstanceId) -> Option<InstanceId> {
    let made = spline::generator_of(world, id)?;
    let mut owner = made;
    let mut at = world.get(made)?.parent();
    while let Some(above) = at {
        let instance = world.get(above)?;
        if spline::is_generator(instance.class()) || instance.class() == ClassName::FloorPlan {
            owner = above;
        }
        at = instance.parent();
    }
    Some(owner)
}

/// How far `a` and `b` overlap past `tolerance`: `None` when they don't,
/// `Some(None)` when they do by an unknown depth.
fn depth(a: &Checked, b: &Checked, tolerance: f32) -> Option<Option<f32>> {
    let (pa, sa) = (a.collider.position(), a.collider.shape());
    let (pb, sb) = (b.collider.position(), b.collider.shape());
    match query::contact(pa, sa, pb, sb, 0.0) {
        Ok(Some(contact)) => (-contact.dist > tolerance).then_some(Some(-contact.dist)),
        Ok(None) => None,
        // Pairs `contact` can't measure (two triangle meshes): whether they
        // meet at all, depth unknown.
        Err(_) => query::intersection_test(pa, sa, pb, sb)
            .is_ok_and(|test| test.intersecting)
            .then_some(None),
    }
}

#[cfg(test)]
mod tests {
    use axcenity_core::{ClassName, Value, Vector3};

    use super::*;

    fn part(world: &mut World, x: f32, y: f32, size: f32) -> InstanceId {
        let id = world.create(ClassName::Part).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        let v = |x, y, z| Value::Vector3(Vector3::new(x, y, z));
        world.set_property(id, "Position", v(x, y, 0.0)).unwrap();
        world.set_property(id, "Size", v(size, size, size)).unwrap();
        id
    }

    #[test]
    fn parts_that_go_into_each_other_are_listed_deepest_first_and_touching_ones_are_not() {
        let mut world = World::new();
        let assets = Assets::new(std::env::temp_dir());
        let a = part(&mut world, 0.0, 0.0, 4.0);
        // 1 into A from the side, and 0.25 into it from the other.
        let b = part(&mut world, 3.0, 0.0, 4.0);
        let c = part(&mut world, -3.75, 0.0, 4.0);
        // Sitting on A's top, and far off.
        let _on_top = part(&mut world, 0.0, 4.0, 4.0);
        let _far = part(&mut world, 50.0, 0.0, 1.0);
        // A sensor counts too: it's still in the way.
        world
            .set_property(c, "CanCollide", Value::Bool(false))
            .unwrap();

        let found = overlaps(&world, &assets, None, 0.01);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!((found[0].a, found[0].b), (a, b));
        assert!((found[0].depth.unwrap() - 1.0).abs() < 1e-3, "{found:?}");
        assert_eq!((found[1].a, found[1].b), (a, c));
        assert!((found[1].depth.unwrap() - 0.25).abs() < 1e-3, "{found:?}");

        // Only among what's asked about.
        let found = overlaps(&world, &assets, Some(&[a, c]), 0.01);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].b, c);
    }
}
