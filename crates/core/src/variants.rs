//! Variant sets (engineering toolkit M6): design options switched as one.
//!
//! A `VariantSet` lives in DataLayerService. Its `Variant`s are the
//! choices, and at most one is active: the set's `ActiveVariant` names it.
//! A Variant holds `VariantOverride`s, each setting its `Target`'s
//! `Property` to the override's `Value` attribute, and switches the data
//! layers its `ShowLayers` and `HideLayers` name on and off.
//!
//! Applying a Variant writes its values into the world itself, so whatever
//! reads the tree (the renderer, physics, saving, other players by
//! replication) sees the option without knowing about variants. What each
//! property was before is kept on the override as its `Base` attribute
//! while the Variant is active, and put back when it stops being active,
//! so switching back restores everything, and a project saved with a
//! Variant active still knows what to go back to.
//!
//! An override's value is an attribute, so it can be any value an
//! attribute holds (numbers, colours, vectors, text, enum items such as a
//! Material), but not an Instance reference.

use crate::{ClassName, InstanceId, Value, World, data_layers};

/// The attribute holding what a [`VariantOverride`](ClassName::VariantOverride)
/// sets.
pub const VALUE: &str = "Value";
/// The attribute holding what its property was before its Variant was
/// applied, while it is.
pub const BASE: &str = "Base";

/// How a Variant's data layers are switched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layers {
    /// In a running game: the layers are switched on and off
    /// (`data_layers::set_active`, parking what's off).
    Running,
    /// While editing: each layer's `ActiveOnStart`, which a game starts
    /// with (the editor hides and shows them in its own view).
    Editing,
}

/// Why a Variant couldn't be switched to.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum VariantError {
    #[error("that isn't a VariantSet")]
    NotASet,
    #[error("the VariantSet has no Variant named \"{0}\"")]
    NoSuchVariant(String),
}

/// Every VariantSet, in order.
pub fn sets(world: &World) -> Vec<InstanceId> {
    children_of(world, world.data_layer_service(), ClassName::VariantSet)
}

/// The Variants of `set`, in order.
pub fn variants(world: &World, set: InstanceId) -> Vec<InstanceId> {
    children_of(world, set, ClassName::Variant)
}

/// The overrides of `variant`, in order.
pub fn overrides(world: &World, variant: InstanceId) -> Vec<InstanceId> {
    children_of(world, variant, ClassName::VariantOverride)
}

fn children_of(world: &World, parent: InstanceId, class: ClassName) -> Vec<InstanceId> {
    world
        .get(parent)
        .map(|parent| {
            parent
                .children()
                .iter()
                .copied()
                .filter(|&id| world.get(id).is_some_and(|i| i.class() == class))
                .collect()
        })
        .unwrap_or_default()
}

/// The Variant of `set` named `name`.
pub fn variant(world: &World, set: InstanceId, name: &str) -> Option<InstanceId> {
    variants(world, set)
        .into_iter()
        .find(|&id| world.get(id).is_some_and(|v| v.name() == name))
}

/// The Variant of `set` that's active, if one is.
pub fn active(world: &World, set: InstanceId) -> Option<InstanceId> {
    let name = match world.get(set)?.property("ActiveVariant") {
        Some(Value::String(name)) if !name.is_empty() => name.clone(),
        _ => return None,
    };
    variant(world, set, &name)
}

/// Makes the Variant `name` of `set` the active one (`None`: none), first
/// putting back what the one active before changed. Returns whether
/// anything changed.
pub fn activate(
    world: &mut World,
    set: InstanceId,
    name: Option<&str>,
    layers: Layers,
) -> Result<bool, VariantError> {
    if world.get(set).map(|s| s.class()) != Some(ClassName::VariantSet) {
        return Err(VariantError::NotASet);
    }
    let next = match name.filter(|name| !name.is_empty()) {
        Some(name) => Some(
            variant(world, set, name)
                .ok_or_else(|| VariantError::NoSuchVariant(name.to_owned()))?,
        ),
        None => None,
    };
    let before = active(world, set);
    if before == next {
        return Ok(false);
    }
    if let Some(before) = before {
        restore(world, before, layers);
    }
    let shown = next
        .and_then(|id| world.get(id))
        .map(|v| v.name().to_owned())
        .unwrap_or_default();
    let _ = world.set_property(set, "ActiveVariant", Value::String(shown));
    if let Some(next) = next {
        apply(world, next, layers);
    }
    Ok(true)
}

/// Writes `variant`'s values into the world, keeping what each was.
fn apply(world: &mut World, variant: InstanceId, layers: Layers) {
    for id in overrides(world, variant) {
        let Some((target, property)) = aim(world, id) else {
            continue;
        };
        let Some(value) = world.get(id).and_then(|o| o.attribute(VALUE)).cloned() else {
            continue;
        };
        let Some(current) = world
            .get(target)
            .and_then(|t| t.property(&property))
            .cloned()
        else {
            continue;
        };
        if world.get(id).and_then(|o| o.attribute(BASE)).is_none() && current.is_attribute() {
            let _ = world.set_attribute(id, BASE, Some(current.clone()));
        }
        if let Some(value) = typed_like(value, &current) {
            let _ = world.set_property(target, &property, value);
        }
    }
    switch_layers(world, variant, true, layers);
}

/// Puts back what `variant` changed.
fn restore(world: &mut World, variant: InstanceId, layers: Layers) {
    for id in overrides(world, variant) {
        let Some(base) = world.get(id).and_then(|o| o.attribute(BASE)).cloned() else {
            continue;
        };
        if let Some((target, property)) = aim(world, id)
            && let Some(current) = world
                .get(target)
                .and_then(|t| t.property(&property))
                .cloned()
            && let Some(base) = typed_like(base, &current)
        {
            let _ = world.set_property(target, &property, base);
        }
        let _ = world.set_attribute(id, BASE, None);
    }
    switch_layers(world, variant, false, layers);
}

/// An override's target and property, if it has both.
fn aim(world: &World, id: InstanceId) -> Option<(InstanceId, String)> {
    let item = world.get(id)?;
    let target = item.property("Target").and_then(Value::as_instance)?;
    let property = match item.property("Property") {
        Some(Value::String(name)) if !name.is_empty() => name.clone(),
        _ => return None,
    };
    world.contains(target).then_some((target, property))
}

/// The names in a comma-separated list, trimmed, empty ones left out.
pub fn names(list: &str) -> impl Iterator<Item = &str> {
    list.split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

/// Switches `variant`'s layers: its ShowLayers on and HideLayers off when
/// it's applied (`on`), the other way when it's taken off.
fn switch_layers(world: &mut World, variant: InstanceId, on: bool, layers: Layers) {
    let list = |name: &str| match world.get(variant).and_then(|v| v.property(name)) {
        Some(Value::String(list)) => names(list).map(str::to_owned).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let changes: Vec<(String, bool)> = list("ShowLayers")
        .into_iter()
        .map(|name| (name, on))
        .chain(list("HideLayers").into_iter().map(|name| (name, !on)))
        .collect();
    for (name, active) in changes {
        match layers {
            Layers::Running => {
                let _ = data_layers::set_active(world, &name, active);
            }
            Layers::Editing => {
                if let Some(layer) = data_layers::layer(world, &name) {
                    let _ = world.set_property(layer, "ActiveOnStart", Value::Bool(active));
                }
            }
        }
    }
}

/// `value` as the kind `like` is: an attribute keeps a Material or another
/// property enum as an enum item, which the property takes back as its own
/// kind. `None` if it can't be.
pub fn typed_like(value: Value, like: &Value) -> Option<Value> {
    if value.kind() == like.kind() {
        return Some(value);
    }
    let Value::EnumItem(item) = &value else {
        return None;
    };
    let name = item.item.as_str();
    Some(match like {
        Value::Material(_) => Value::Material(crate::Material::from_name(name)?),
        Value::PartType(_) => Value::PartType(crate::PartType::from_name(name)?),
        Value::TextureChannel(_) => Value::TextureChannel(crate::TextureChannel::from_name(name)?),
        Value::ParticleType(_) => Value::ParticleType(crate::ParticleType::from_name(name)?),
        Value::ToneMapping(_) => Value::ToneMapping(crate::ToneMapping::from_name(name)?),
        _ => return None,
    })
}

/// Makes `variant` set `target`'s `property` to `value` (adding an
/// override, or changing the one it has), for the editor's recording: the
/// change has just been made to the world, from `before`, while `variant`
/// is active, so `before` is what to put back. Returns the override.
pub fn record(
    world: &mut World,
    variant: InstanceId,
    target: InstanceId,
    property: &str,
    before: &Value,
    value: Value,
) -> Option<InstanceId> {
    if !value.is_attribute() {
        return None;
    }
    let existing = overrides(world, variant)
        .into_iter()
        .find(|&id| aim(world, id).is_some_and(|(t, p)| t == target && p == property));
    let id = match existing {
        Some(id) => id,
        None => {
            let id = world.create(ClassName::VariantOverride).ok()?;
            let label = world.get(target).map_or_else(
                || property.to_owned(),
                |t| format!("{} {property}", t.name()),
            );
            let _ = world.set_name(id, label);
            let _ = world.set_property(id, "Target", Value::Instance(Some(target)));
            let _ = world.set_property(id, "Property", Value::String(property.to_owned()));
            if before.is_attribute() {
                let _ = world.set_attribute(id, BASE, Some(before.clone()));
            }
            world.set_parent(id, Some(variant)).ok()?;
            id
        }
    };
    world.set_attribute(id, VALUE, Some(value)).ok()?;
    Some(id)
}

#[cfg(test)]
#[path = "variants_tests.rs"]
mod tests;
