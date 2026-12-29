//! Material files on parts: assigning one by dropping it (or
//! double-clicking it for the selection), and Save as Material.
//!
//! Assigning sets the part's `MaterialVariant`, and a Part's `Color` to
//! white, since the material carries its color; one drop is one undo step.

use axcenity_assets::{MATERIAL_SUFFIX, MATERIALS_FOLDER, material_json};
use axcenity_core::{ClassName, Color3, InstanceId, Value, World};

use super::EditorApp;
use axcenity_project as project;

use super::texture_set::property_changes;
use crate::asset_browser::{AssetEntry, display_name, prefab_file_stem};
use crate::history;
use crate::tree;

/// Draws the part `id` in the material file at `path`: its
/// `MaterialVariant`, and a Part's `Color` white, since the material
/// carries its color. False, with nothing changed, for anything but a
/// part or MeshPart.
pub(super) fn take_material(world: &mut World, id: InstanceId, path: &str) -> bool {
    let Some(class) = world.get(id).map(|instance| instance.class()) else {
        return false;
    };
    if !class.is_base_part() {
        return false;
    }
    let _ = world.set_property(id, "MaterialVariant", Value::String(path.to_owned()));
    super::architectural_materials::turn_grain(world, id, path);
    if matches!(
        class,
        ClassName::Part
            | ClassName::Seat
            | ClassName::VehicleSeat
            | ClassName::DamageZone
            | ClassName::ReverbZone
    ) {
        let _ = world.set_property(id, "Color", Value::Color3(Color3::new(1.0, 1.0, 1.0)));
    }
    true
}

/// Where a material dropped on `id` goes when `id` is a floor plan's (the
/// plan, one of its items, or a part one made, which is made again from
/// the plan): the Instance to set, its material file property and its
/// colour property. A floor takes it as its room's floor, a wall's piece
/// or the plan as the plan's walls, stairs and a roof as their own. `None`
/// for anything else, such as a door's frame.
pub(super) fn plan_material(
    world: &World,
    id: InstanceId,
) -> Option<(InstanceId, &'static str, &'static str)> {
    let instance = world.get(id)?;
    let item = axcenity_core::spline::generator_of(world, id).unwrap_or(id);
    let made = item != id;
    match world.get(item)?.class() {
        ClassName::PlanRoom if !made || instance.name() == "Floor" => {
            Some((item, "FloorMaterialVariant", "FloorColor"))
        }
        ClassName::PlanWall => {
            let plan = world.get(item)?.parent()?;
            Some((plan, "WallMaterialVariant", "WallColor"))
        }
        ClassName::FloorPlan => Some((item, "WallMaterialVariant", "WallColor")),
        ClassName::PlanStair
        | ClassName::PlanRoof
        | ClassName::PlanRailing
        | ClassName::PlanFence
        | ClassName::PlanRamp
        | ClassName::PlanColumn
        | ClassName::PlanBeam
        | ClassName::PlanChimney => Some((item, "MaterialVariant", "Color")),
        _ => None,
    }
}

impl EditorApp {
    /// Draws `hit` in the material file `entry`. With no hit (a
    /// double-click), the selected parts instead.
    pub(super) fn apply_material(&mut self, entry: &AssetEntry, hit: Option<InstanceId>) {
        let targets: Vec<InstanceId> = match hit {
            Some(id) => vec![id],
            None => self.selection.clone(),
        };
        self.use_material(&entry.path, &entry.name, targets);
    }

    /// Draws each Part and MeshPart of `targets` in the material file at
    /// `path` (called `name`), as one undo step.
    pub(super) fn use_material(&mut self, path: &str, name: &str, targets: Vec<InstanceId>) {
        let mut properties = Vec::new();
        let mut done = Vec::new();
        for id in targets {
            // A floor plan's floor, walls, stairs or roof: the plan keeps it.
            let plan = plan_material(&self.world, id);
            let id = plan.map_or(id, |(item, ..)| item);
            if done.contains(&id) {
                continue;
            }
            done.push(id);
            let before = history::snapshot(&self.world, id);
            let taken = match plan {
                Some((item, variant, color)) => {
                    let _ = self
                        .world
                        .set_property(item, variant, Value::String(path.to_owned()));
                    let _ = self.world.set_property(
                        item,
                        color,
                        Value::Color3(Color3::new(1.0, 1.0, 1.0)),
                    );
                    true
                }
                None => take_material(&mut self.world, id, path),
            };
            if !taken {
                continue;
            }
            properties.extend(property_changes(
                id,
                before,
                history::snapshot(&self.world, id),
            ));
        }
        if properties.is_empty() {
            self.output.info(
                "Drop a material onto a part or MeshPart, or select some and double-click the \
                 material.",
            );
            return;
        }
        self.history.record_tree_and_properties(
            &mut self.world,
            format!("Material {name}"),
            Vec::new(),
            properties,
        );
    }

    /// Saves the look of the Part `id` as a new material file in
    /// `assets/materials`, named after the part.
    pub(super) fn save_material(&mut self, id: InstanceId) {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let Some(file) = axcenity_scene::part_material_file(&self.world, id, &self.assets) else {
            self.output
                .error("Only a Part's look can be saved as a material.");
            return;
        };
        let name = self
            .world
            .get(id)
            .map(|instance| instance.name().to_owned())
            .unwrap_or_default();
        let stem = prefab_file_stem(&name);
        let path = tree::numbered_names(&stem)
            .map(|stem| format!("{MATERIALS_FOLDER}/{stem}{MATERIAL_SUFFIX}"))
            .find(|path| !folder.join(path).exists())
            .expect("numbered names never run out");
        let text = material_json(&file);
        match project::write_script(&folder, &path, &text) {
            Ok(()) => {
                self.toasts.success(format!("Saved the material `{path}`"));
                self.output.info(format!(
                    "Saved the material `{path}`. Drag it onto parts to use it."
                ));
                self.assets.forget(&path);
                self.record_asset_files(
                    format!("Create {}", display_name(&path)),
                    vec![crate::animation::store::FileDiff {
                        path,
                        before: None,
                        after: Some(text),
                    }],
                    None,
                );
            }
            Err(err) => self
                .output
                .error(format!("Could not save the material `{path}`: {err}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use axcenity_core::Material;

    use super::*;
    use crate::app::tests::{copy_of_example, part};
    use crate::asset_browser::AssetKind;
    use crate::explorer::Action;

    fn text(app: &EditorApp, id: InstanceId, name: &str) -> String {
        app.world
            .get(id)
            .unwrap()
            .property(name)
            .and_then(Value::as_str)
            .unwrap()
            .to_owned()
    }

    #[test]
    fn a_parts_look_saves_as_a_material_that_drops_onto_another_part_as_one_undo_step() {
        let folder = copy_of_example("touched", "save-material");
        let mut app = EditorApp::new(Some(&folder));
        let (pad, ball) = (part(&app, "Pad"), part(&app, "Ball"));
        app.world
            .set_property(pad, "Material", Value::Material(Material::Metal))
            .unwrap();
        app.act(Action::SaveMaterial(pad));
        let path = "assets/materials/Pad.material.json";
        let saved = axcenity_assets::read_material_file(&folder.join(path)).unwrap();
        assert_eq!(saved.metalness, Some(1.0));
        let pad_color = app.world.get(pad).unwrap().property("Color").cloned();
        let [r, g, b] = saved.color.unwrap();
        assert_eq!(pad_color, Some(Value::Color3(Color3::new(r, g, b))));
        assert_eq!(
            crate::asset_browser::kind_of(path),
            Some(AssetKind::Material)
        );

        let ball_color = app.world.get(ball).unwrap().property("Color").cloned();
        let entry = AssetEntry {
            kind: AssetKind::Material,
            path: path.to_owned(),
            name: "Pad".to_owned(),
        };
        app.drop_asset(&entry, None);
        // Nothing selected: nothing changes.
        assert_eq!(text(&app, ball, "MaterialVariant"), "");
        app.apply_material(&entry, Some(ball));
        assert_eq!(text(&app, ball, "MaterialVariant"), path);
        let white = Value::Color3(Color3::new(1.0, 1.0, 1.0));
        assert_eq!(app.world.get(ball).unwrap().property("Color"), Some(&white));
        app.undo();
        assert_eq!(text(&app, ball, "MaterialVariant"), "");
        assert_eq!(
            app.world.get(ball).unwrap().property("Color").cloned(),
            ball_color
        );
        app.redo();
        assert_eq!(text(&app, ball, "MaterialVariant"), path);

        // Saving it again doesn't overwrite the first file.
        app.act(Action::SaveMaterial(pad));
        assert!(folder.join("assets/materials/Pad2.material.json").exists());
        let _ = std::fs::remove_dir_all(folder);
    }

    /// Properties' Material row (ease-of-use M5): picking a file draws the
    /// part with it and picking a built-in takes it away, each one undo
    /// step; Edit opens the file in the Material tab.
    #[test]
    fn the_material_rows_picks_are_one_undo_step_each_and_edit_opens_the_file() {
        use crate::properties::Edit;
        let folder = copy_of_example("touched", "material-row");
        let mut app = EditorApp::new(Some(&folder));
        let (pad, ball) = (part(&app, "Pad"), part(&app, "Ball"));
        app.act(Action::SaveMaterial(pad));
        let path = "assets/materials/Pad.material.json";
        let steps = app.history.undo_labels().len();

        app.apply(ball, Edit::UseMaterialFile(path.to_owned()));
        assert_eq!(text(&app, ball, "MaterialVariant"), path);
        assert_eq!(app.history.undo_labels().len(), steps + 1);
        app.apply(ball, Edit::BuiltInMaterial(Material::Marble));
        assert_eq!(text(&app, ball, "MaterialVariant"), "");
        assert_eq!(
            app.world.get(ball).unwrap().property("Material"),
            Some(&Value::Material(Material::Marble))
        );
        assert_eq!(app.history.undo_labels().len(), steps + 2);
        app.undo();
        assert_eq!(text(&app, ball, "MaterialVariant"), path);
        app.undo();
        assert_eq!(text(&app, ball, "MaterialVariant"), "");
        assert_eq!(app.history.undo_labels().len(), steps);

        app.apply(ball, Edit::OpenMaterial(path.to_owned()));
        assert!(app.layout.is_open(crate::layout::Pane::Material));
        assert_eq!(
            app.materials.current().map(|doc| doc.path.as_str()),
            Some(path)
        );
        let _ = std::fs::remove_dir_all(folder);
    }
}
