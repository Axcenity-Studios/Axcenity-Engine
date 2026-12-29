//! The ribbon's Combine group (Phase 50): Union, Negate, Intersect
//! and Separate, each one undo step that keeps the whole world
//! (`History::record_world`), Group as Mesh and Ungroup Mesh
//! (`group_mesh.rs`), To Terrain (`to_terrain.rs`), and Conform to
//! Terrain and Blend into Terrain (`terrain_objects.rs`, procedural worlds
//! PW5).
//!
//! Union and Intersect combine the selected parts, Parts, MeshParts and
//! unions in any mix, with `mesh_edit` and save the result as
//! `assets/models/<name>.union.glb` (the file stays when the step is
//! undone, like a Fracture's pieces). Each face keeps the look of the part
//! it came from, textures and all. The new UnionOperation takes the first
//! part's place, and the parts go inside it, out of the world, for
//! Separate. A boolean that fails (nothing left, a model that can't be
//! loaded) says why in Output and changes nothing.

use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_mesh_edit::Operation;

use super::EditorApp;
use crate::history::{self, Place};
use crate::theme::icons;
use crate::tree;

/// One of the Combine buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolidAction {
    Union,
    Negate,
    Intersect,
    Separate,
    GroupAsMesh,
    UngroupMesh,
    ToTerrain,
    ConformToTerrain,
    BlendIntoTerrain,
}

impl SolidAction {
    pub const ALL: [SolidAction; 9] = [
        SolidAction::Union,
        SolidAction::Negate,
        SolidAction::Intersect,
        SolidAction::Separate,
        SolidAction::GroupAsMesh,
        SolidAction::UngroupMesh,
        SolidAction::ToTerrain,
        SolidAction::ConformToTerrain,
        SolidAction::BlendIntoTerrain,
    ];

    /// The Combine group's (Build ▸ Shape & Models).
    pub const COMBINE: [SolidAction; 6] = [
        SolidAction::Union,
        SolidAction::Negate,
        SolidAction::Intersect,
        SolidAction::Separate,
        SolidAction::GroupAsMesh,
        SolidAction::UngroupMesh,
    ];

    /// Fitting parts to the ground, in World ▸ Terrain's Fit to Terrain
    /// menu beside the Terrain Studio (coordinator 2026-12-29: they were
    /// in Combine, away from the terrain).
    pub const FIT: [SolidAction; 3] = [
        SolidAction::ToTerrain,
        SolidAction::ConformToTerrain,
        SolidAction::BlendIntoTerrain,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SolidAction::Union => "Union",
            SolidAction::Negate => "Negate",
            SolidAction::Intersect => "Intersect",
            SolidAction::Separate => "Separate",
            SolidAction::GroupAsMesh => "Group as Mesh",
            SolidAction::UngroupMesh => "Ungroup Mesh",
            SolidAction::ToTerrain => "To Terrain",
            SolidAction::ConformToTerrain => "Conform to Terrain",
            SolidAction::BlendIntoTerrain => "Blend into Terrain",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            SolidAction::Union => icons::UNITE,
            SolidAction::Negate => icons::SUBTRACT,
            SolidAction::Intersect => icons::INTERSECT_SQUARE,
            SolidAction::Separate => icons::ARROWS_SPLIT,
            SolidAction::GroupAsMesh => icons::ARROWS_MERGE,
            SolidAction::UngroupMesh => icons::ARROWS_OUT_SIMPLE,
            SolidAction::ToTerrain => icons::MOUNTAINS,
            SolidAction::ConformToTerrain => icons::ARROW_LINE_DOWN,
            SolidAction::BlendIntoTerrain => icons::BULLDOZER,
        }
    }

    pub fn hover(self) -> &'static str {
        match self {
            SolidAction::Union => {
                "Join the selected parts (Parts, MeshParts and unions, in any mix) into one \
                 solid, a UnionPart; each face keeps its part's look. Negated parts are \
                 cut out of it. Separate gives the parts back."
            }
            SolidAction::Negate => {
                "Make the selected parts negative (pink and see-through): Parts, MeshParts and \
                 unions alike. Unioned with other parts, they cut themselves out. Negate again \
                 to turn them back."
            }
            SolidAction::Intersect => {
                "Keep only where the selected parts (Parts, MeshParts and unions) all overlap, \
                 as a UnionPart. Negated parts are cut out of it."
            }
            SolidAction::Separate => {
                "Break the selected UnionParts back into the parts they were made of."
            }
            SolidAction::GroupAsMesh => {
                "Make the selected parts (MeshParts, Parts, unions, and those in selected                  Models) one MeshPart with one optimized model: faces pressed together or                  hidden inside are taken away and flat faces merged, so it draws fewer                  triangles and looks the same. The parts are kept inside it, listed dimmed in                  the Explorer, for Ungroup Mesh."
            }
            SolidAction::UngroupMesh => {
                "Give back the parts the selected grouped MeshParts were made of, moved, turned                  and resized as each MeshPart has been since."
            }
            SolidAction::ToTerrain => {
                "Turn the selected parts into ground: the Terrain under each rises to its top \
                 and is painted with the layer most like it, and the part is removed."
            }
            SolidAction::ConformToTerrain => {
                "Move each selected part or model straight up or down so its bottom sits on \
                 the Terrain under its middle. One undo step."
            }
            SolidAction::BlendIntoTerrain => {
                "Level the Terrain under each selected part or model to its bottom and paint \
                 it with the Terrain Studio's Paint layer, fading into the ground 6 units \
                 around, so it neither floats nor sinks. One undo step."
            }
        }
    }

    /// What has to be selected for it.
    pub fn needs(self) -> &'static str {
        match self {
            SolidAction::Union | SolidAction::Intersect => "Select two or more parts.",
            SolidAction::Negate => "Select a Part, MeshPart, union or negated part.",
            SolidAction::Separate => "Select a UnionPart.",
            SolidAction::GroupAsMesh => "Select two or more parts, or a Model with them.",
            SolidAction::UngroupMesh => "Select a MeshPart made by Group as Mesh.",
            SolidAction::ToTerrain
            | SolidAction::ConformToTerrain
            | SolidAction::BlendIntoTerrain => "Select parts over a Terrain.",
        }
    }

    /// Whether the button does something for `parts` (the selected parts).
    pub fn usable(self, world: &World, parts: &[InstanceId]) -> bool {
        let class = |id: InstanceId| world.get(id).map(|instance| instance.class());
        match self {
            SolidAction::Union | SolidAction::Intersect => parts.len() >= 2,
            SolidAction::Negate => parts.iter().any(|&id| class(id).is_some_and(negatable)),
            SolidAction::Separate => parts
                .iter()
                .any(|&id| class(id) == Some(ClassName::UnionOperation)),
            SolidAction::GroupAsMesh => {
                parts
                    .iter()
                    .filter(|&&id| class(id) != Some(ClassName::NegateOperation))
                    .count()
                    >= 2
            }
            SolidAction::UngroupMesh => parts
                .iter()
                .any(|&id| axcenity_core::csg::grouped_parts(world, id).is_some()),
            SolidAction::ToTerrain
            | SolidAction::ConformToTerrain
            | SolidAction::BlendIntoTerrain => {
                !parts.is_empty()
                    && world.descendants(world.workspace()).into_iter().any(|id| {
                        world
                            .get(id)
                            .is_some_and(|instance| instance.class() == ClassName::Terrain)
                    })
            }
        }
    }
}

impl EditorApp {
    /// The selected parts (and the parts in selected Models), leaving out
    /// the ones kept inside a UnionOperation.
    pub(in crate::app) fn solid_parts(&self) -> Vec<InstanceId> {
        self.tool_parts()
            .into_iter()
            .filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|instance| instance.class().is_base_part())
                    && !axcenity_core::csg::in_union(&self.world, id)
            })
            .collect()
    }

    pub(in crate::app) fn solid_action(&mut self, action: SolidAction) {
        if self.playing() || self.viewport.is_dragging() {
            return;
        }
        match action {
            SolidAction::Union => self.combine_selected(Operation::Union),
            SolidAction::Intersect => self.combine_selected(Operation::Intersect),
            SolidAction::Negate => self.negate_selected(),
            SolidAction::Separate => self.separate_selected(),
            SolidAction::GroupAsMesh => self.request_group_as_mesh(),
            SolidAction::UngroupMesh => self.ungroup_mesh(),
            SolidAction::ToTerrain => self.convert_to_terrain(),
            SolidAction::ConformToTerrain => self.conform_to_terrain(),
            SolidAction::BlendIntoTerrain => self.blend_into_terrain(),
        }
    }

    /// Union or Intersect the selected parts into a new UnionOperation.
    fn combine_selected(&mut self, operation: Operation) {
        let verb = match operation {
            Operation::Intersect => "intersect",
            _ => "union",
        };
        let parts = self.solid_parts();
        if parts.len() < 2 {
            self.output
                .warning(format!("Select two or more parts to {verb}."));
            return;
        }
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output
                .warning("Open or save a project first: the solid is saved in it.");
            return;
        };
        let combined = match axcenity_mesh_edit::combine_parts_with(
            &self.world,
            &self.assets,
            &parts,
            operation,
            super::group_mesh::built_in_embedded,
        ) {
            Ok(combined) => combined,
            Err(problem) => {
                self.output.warning(format!(
                    "Could not {verb} the parts: {problem}. Nothing was changed."
                ));
                return;
            }
        };
        let first = parts[0];
        let Some(place) = history::place_of(&self.world, first) else {
            return;
        };
        let before = self.world.clone();
        let (union, path) = match self.make_union(&folder, place, "Union", &combined, &parts) {
            Ok(made) => made,
            Err(problem) => {
                self.output.error(problem);
                return;
            }
        };
        let label = format!("{} {} parts", capitalized(verb), parts.len());
        self.history.record_world(&mut self.world, label, before);
        self.select_from_viewport(Some(union));
        for note in combined.notes {
            self.output.warning(note);
        }
        self.output.info(format!("Saved the solid in {path}."));
    }

    /// A UnionOperation of `parts` shaped as `combined`: its model saved
    /// in the project at `folder` and named from `base`, the first part's
    /// colour, physics and shadows, SurfaceAppearances for looks glTF
    /// can't hold, put at `place` with `parts` moved inside it. Records
    /// nothing: the caller makes it one step.
    pub(in crate::app) fn make_union(
        &mut self,
        folder: &std::path::Path,
        place: Place,
        base: &str,
        combined: &axcenity_mesh_edit::Combined,
        parts: &[InstanceId],
    ) -> Result<(InstanceId, String), String> {
        let name = tree::unique_name(&self.world, place.parent, base);
        let path = axcenity_mesh_edit::save_union(folder, &self.assets, &name, combined)?;
        let union = self
            .world
            .create(ClassName::UnionOperation)
            .expect("a UnionPart can be made");
        let _ = self.world.set_name(union, name);
        let size = combined.size;
        let position = combined.position;
        let mut properties = vec![
            ("MeshId", Value::String(path.clone())),
            (
                "Position",
                Value::Vector3(axcenity_core::Vector3::new(
                    position.x, position.y, position.z,
                )),
            ),
            ("Orientation", Value::Vector3(combined.orientation())),
            (
                "Size",
                Value::Vector3(axcenity_core::Vector3::new(size.x, size.y, size.z)),
            ),
        ];
        // The rest as the first part has them.
        if let Some(instance) = parts.first().and_then(|&first| self.world.get(first)) {
            for name in [
                "Anchored",
                "Color",
                "CastShadow",
                "Transparency",
                "CanCollide",
                "CanTouch",
                "CanQuery",
                "CollisionGroup",
                "CustomPhysicalProperties",
            ] {
                if let Some(value) = instance.property(name) {
                    properties.push((name, value.clone()));
                }
            }
        }
        for (name, value) in properties {
            let _ = self.world.set_property(union, name, value);
        }
        // A SurfaceAppearance for each look that needs maps glTF can't
        // hold, matched by its MaterialName, as Group as Mesh does.
        for look in &combined.looks {
            if let Some(extra) = &look.surface_properties {
                let Ok(appearance) = self.world.create(ClassName::SurfaceAppearance) else {
                    continue;
                };
                let name = look.material.name.clone();
                let _ = self.world.set_name(appearance, name.clone());
                let _ = self
                    .world
                    .set_property(appearance, "MaterialName", Value::String(name));
                for (property, value) in extra {
                    let _ = self.world.set_property(appearance, property, value.clone());
                }
                let _ = self.world.set_parent(appearance, Some(union));
            }
        }
        let _ = history::put(&mut self.world, union, Some(place));
        for &part in parts {
            let _ = self.world.set_parent(part, Some(union));
        }
        Ok((union, path))
    }

    /// Turns each selected Part, MeshPart or union into a NegateOperation,
    /// and each negated part back into what it was.
    fn negate_selected(&mut self) {
        let parts: Vec<InstanceId> = self
            .solid_parts()
            .into_iter()
            .filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|instance| negatable(instance.class()))
            })
            .collect();
        if parts.is_empty() {
            self.output
                .warning("Select a Part, MeshPart, union or negated part to negate.");
            return;
        }
        let before = self.world.clone();
        let mut made = Vec::new();
        for part in parts {
            let made_one = match self.world.get(part).map(|instance| instance.class()) {
                Some(ClassName::MeshPart | ClassName::UnionOperation) => {
                    negate_model(&mut self.world, part)
                }
                Some(ClassName::NegateOperation) => match kept_model(&self.world, part) {
                    Some(kept) => unnegate_model(&mut self.world, part, kept),
                    None if axcenity_core::csg::negated_model(self.world.get(part).unwrap())
                        .is_some() =>
                    {
                        replace_class(&mut self.world, part, ClassName::MeshPart)
                    }
                    None => replace_class(&mut self.world, part, ClassName::Part),
                },
                _ => replace_class(&mut self.world, part, ClassName::NegateOperation),
            };
            made.extend(made_one);
        }
        let label = format!("Negate {} parts", made.len());
        self.history.record_world(&mut self.world, label, before);
        self.select_many(made);
    }

    /// Puts each selected UnionOperation's parts back where it is, and
    /// takes it out.
    fn separate_selected(&mut self) {
        let unions: Vec<InstanceId> = self
            .solid_parts()
            .into_iter()
            .filter(|&id| {
                self.world.get(id).map(|instance| instance.class())
                    == Some(ClassName::UnionOperation)
            })
            .collect();
        if unions.is_empty() {
            self.output.warning("Select a UnionPart to separate.");
            return;
        }
        let before = self.world.clone();
        let mut parts = Vec::new();
        for union in unions {
            let Some(place) = history::place_of(&self.world, union) else {
                continue;
            };
            // The union's own SurfaceAppearances go with it.
            let inside: Vec<InstanceId> = self
                .world
                .get(union)
                .map(|instance| instance.children().to_vec())
                .unwrap_or_default()
                .into_iter()
                .filter(|&child| {
                    self.world.get(child).map(|instance| instance.class())
                        != Some(ClassName::SurfaceAppearance)
                })
                .collect();
            for (offset, child) in inside.into_iter().enumerate() {
                let at = Place {
                    parent: place.parent,
                    index: place.index + 1 + offset,
                };
                if history::put(&mut self.world, child, Some(at)).is_ok() {
                    parts.push(child);
                }
            }
            let _ = self.world.set_parent(union, None);
        }
        let label = format!("Separate into {} parts", parts.len());
        self.history.record_world(&mut self.world, label, before);
        self.select_many(parts);
    }
}

/// Whether Negate turns a part of `class` (or back).
fn negatable(class: ClassName) -> bool {
    matches!(
        class,
        ClassName::Part
            | ClassName::MeshPart
            | ClassName::UnionOperation
            | ClassName::NegateOperation
    )
}

/// Puts a NegateOperation in the MeshPart or union `id`'s place, cut as its
/// model (its `MeshId`), with the properties both have; `id` itself is kept
/// inside it, out of the world, as it was (children, a union's parts and
/// all), for negating back.
fn negate_model(world: &mut World, id: InstanceId) -> Option<InstanceId> {
    let place = history::place_of(world, id)?;
    let negate = world.create(ClassName::NegateOperation).ok()?;
    let instance = world.get(id)?;
    let name = instance.name().to_owned();
    let shared: Vec<(&'static str, Value)> = world
        .get(negate)?
        .properties()
        .filter_map(|(property, _)| Some((property, instance.property(property)?.clone())))
        .collect();
    let _ = world.set_name(negate, name);
    for (property, value) in shared {
        let _ = world.set_property(negate, property, value);
    }
    world.set_parent(id, None).ok()?;
    history::put(world, negate, Some(place)).ok()?;
    world.set_parent(id, Some(negate)).ok()?;
    Some(negate)
}

/// The MeshPart or union a negated one keeps inside it, if any.
fn kept_model(world: &World, negate: InstanceId) -> Option<InstanceId> {
    world
        .get(negate)?
        .children()
        .iter()
        .copied()
        .find(|&child| {
            world.get(child).is_some_and(|child| {
                matches!(
                    child.class(),
                    ClassName::MeshPart | ClassName::UnionOperation
                )
            })
        })
}

/// Puts `kept` (the MeshPart or union inside the NegateOperation `negate`)
/// back in `negate`'s place, with the properties both have as `negate` has
/// them now (moved, turned or resized as it was), and the negate's other
/// children. `negate` leaves the tree.
fn unnegate_model(world: &mut World, negate: InstanceId, kept: InstanceId) -> Option<InstanceId> {
    let place = history::place_of(world, negate)?;
    let instance = world.get(negate)?;
    let name = instance.name().to_owned();
    let others: Vec<InstanceId> = instance
        .children()
        .iter()
        .copied()
        .filter(|&child| child != kept)
        .collect();
    let target = world.get(kept)?;
    let shared: Vec<(&'static str, Value)> = instance
        .properties()
        .filter(|(property, _)| target.property(property).is_some())
        .map(|(property, value)| (property, value.clone()))
        .collect();
    let _ = world.set_name(kept, name);
    for (property, value) in shared {
        let _ = world.set_property(kept, property, value);
    }
    for child in others {
        let _ = world.set_parent(child, Some(kept));
    }
    world.set_parent(negate, None).ok()?;
    history::put(world, kept, Some(place)).ok()?;
    Some(kept)
}

fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Puts a `class` copy of `id` in its place: the same name, the properties
/// both classes have, attributes, tags and children. `id` leaves the tree.
fn replace_class(world: &mut World, id: InstanceId, class: ClassName) -> Option<InstanceId> {
    let place = history::place_of(world, id)?;
    let copy = world.create(class).ok()?;
    let instance = world.get(id)?;
    let name = instance.name().to_owned();
    let properties: Vec<(&'static str, Value)> = instance
        .properties()
        .map(|(name, value)| (name, value.clone()))
        .collect();
    let attributes = instance.attributes().clone();
    let tags = instance.tags().to_vec();
    let children = instance.children().to_vec();
    let _ = world.set_name(copy, name);
    for (name, value) in properties {
        let _ = world.set_property(copy, name, value);
    }
    for (name, value) in attributes {
        let _ = world.set_attribute(copy, &name, Some(value));
    }
    for tag in tags {
        let _ = world.add_tag(copy, &tag);
    }
    for child in children {
        let _ = world.set_parent(child, Some(copy));
    }
    world.set_parent(id, None).ok()?;
    history::put(world, copy, Some(place)).ok()?;
    Some(copy)
}
