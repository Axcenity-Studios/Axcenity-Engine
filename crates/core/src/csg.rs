//! Parts kept out of the world for the way back: the parts a
//! UnionOperation was made of (Phase 50), kept inside it for Separate, and
//! the parts a grouped MeshPart was made of, kept in its GroupedParts for
//! Ungroup Mesh. They're out of the world: not drawn, not colliding and
//! not hit by queries. The union's or MeshPart's own model stands for them.
//!
//! A NegateOperation made from a MeshPart or a union has that model as its
//! `MeshId` ([`negated_model`]): it's drawn, collided and cut as the model
//! ([`uses_model`]), and a negated union keeps the union's parts inside it
//! the same way, for when it's negated back.

use crate::{ClassName, Instance, InstanceId, Value, World};

/// True when `id` is inside a UnionOperation (not the union itself), a
/// negated union or MeshPart, or a GroupedParts, so it's one of the parts
/// kept for Separate or Ungroup Mesh.
pub fn in_union(world: &World, id: InstanceId) -> bool {
    inside(world, id, |instance| {
        keeps_parts(instance.class()) || negated_model(instance).is_some()
    })
}

/// True when `id` is inside a GroupedParts: one of the parts a grouped
/// MeshPart was made of.
pub fn in_group(world: &World, id: InstanceId) -> bool {
    inside(world, id, |instance| {
        instance.class() == ClassName::GroupedParts
    })
}

/// True when an ancestor of `id` is one `kind` accepts.
fn inside(world: &World, id: InstanceId, kind: impl Fn(&Instance) -> bool) -> bool {
    let mut at = world.get(id).and_then(|instance| instance.parent());
    while let Some(current) = at {
        let Some(instance) = world.get(current) else {
            return false;
        };
        if kind(instance) {
            return true;
        }
        at = instance.parent();
    }
    false
}

/// The model a NegateOperation made from a MeshPart or a union is (its
/// `MeshId`), or `None` for any other Instance, a negated Part among them
/// (that one is its `Shape`).
pub fn negated_model(instance: &Instance) -> Option<&str> {
    if instance.class() != ClassName::NegateOperation {
        return None;
    }
    instance
        .property("MeshId")
        .and_then(Value::as_str)
        .filter(|mesh| !mesh.is_empty())
}

/// True when `instance` is drawn, collided and combined as the model its
/// `MeshId` names, stretched to its `Size`: a MeshPart, a UnionOperation,
/// or a NegateOperation made from one of those.
pub fn uses_model(instance: &Instance) -> bool {
    instance.class().has_model() || negated_model(instance).is_some()
}

/// A UnionOperation or a GroupedParts: what's inside it is out of the
/// world (and inside a negated union, [`in_union`]).
pub fn keeps_parts(class: ClassName) -> bool {
    matches!(class, ClassName::UnionOperation | ClassName::GroupedParts)
}

/// The GroupedParts inside the MeshPart `id`, if it was made by Group as
/// Mesh and still has its parts.
pub fn grouped_parts(world: &World, id: InstanceId) -> Option<InstanceId> {
    let instance = world.get(id)?;
    if instance.class() != ClassName::MeshPart {
        return None;
    }
    instance.children().iter().copied().find(|&child| {
        world
            .get(child)
            .is_some_and(|child| child.class() == ClassName::GroupedParts)
    })
}

/// True when `id` is out of the world: in a put-away Tool (Phase 45), or
/// kept inside a UnionOperation or a GroupedParts.
pub fn out_of_world(world: &World, id: InstanceId) -> bool {
    in_union(world, id) || crate::tool::is_stored(world, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_inside_a_union_are_out_of_the_world() {
        let mut world = World::new();
        let union = world.create(ClassName::UnionOperation).unwrap();
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(union)).unwrap();
        world.set_parent(union, Some(world.workspace())).unwrap();
        assert!(in_union(&world, part));
        assert!(out_of_world(&world, part));
        assert!(!in_union(&world, union));
        assert!(!in_group(&world, part));
    }

    #[test]
    fn a_grouped_mesh_parts_kept_parts_are_out_of_the_world_and_it_is_not() {
        let mut world = World::new();
        let mesh = world.create(ClassName::MeshPart).unwrap();
        let kept = world.create(ClassName::GroupedParts).unwrap();
        let model = world.create(ClassName::Model).unwrap();
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(model)).unwrap();
        world.set_parent(model, Some(kept)).unwrap();
        world.set_parent(kept, Some(mesh)).unwrap();
        world.set_parent(mesh, Some(world.workspace())).unwrap();
        assert!(out_of_world(&world, part), "deep inside counts too");
        assert!(in_group(&world, part));
        assert!(!out_of_world(&world, mesh));
        assert!(!out_of_world(&world, kept));
        assert_eq!(grouped_parts(&world, mesh), Some(kept));
        assert_eq!(grouped_parts(&world, part), None);
    }

    #[test]
    fn a_negated_mesh_part_uses_its_model_and_keeps_its_parts_out_of_the_world() {
        let mut world = World::new();
        let negate = world.create(ClassName::NegateOperation).unwrap();
        world.set_parent(negate, Some(world.workspace())).unwrap();
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(negate)).unwrap();
        // Negated from a Part: its Shape, and nothing inside is kept.
        assert!(!uses_model(world.get(negate).unwrap()));
        assert!(!in_union(&world, part));
        world
            .set_property(
                negate,
                "MeshId",
                Value::String("assets/models/a.union.glb".into()),
            )
            .unwrap();
        assert_eq!(
            negated_model(world.get(negate).unwrap()),
            Some("assets/models/a.union.glb")
        );
        assert!(uses_model(world.get(negate).unwrap()));
        assert!(in_union(&world, part));
        assert!(!in_union(&world, negate));
    }
}
