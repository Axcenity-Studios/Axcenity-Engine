//! Environment presets in the editor (`environment_presets.rs` is the
//! Properties panel's section): applying one to the world being edited and
//! saving the world's look as a new one, each one undo step.

use axcenity_anim::environment::{
    EnvironmentPreset, EnvironmentTarget, apply_preset, capture, find_preset, is_preset_name,
    preset_path,
};

use super::*;
use crate::environment_presets::EnvironmentAction;

impl EditorApp {
    /// Applies what the viewport's wind dial did: a new `GlobalWind` on
    /// the Workspace (a drag is one undo step, as the Properties panel's
    /// are), or hiding the dial.
    pub(in crate::app) fn wind_dial_action(&mut self, action: crate::viewport::WindDialAction) {
        match action {
            crate::viewport::WindDialAction::Set(wind) => {
                let workspace = self.world.workspace();
                self.change(
                    workspace,
                    Field::Property("GlobalWind"),
                    "Change Wind".to_owned(),
                    vec![Edit::Property("GlobalWind", Value::Vector3(wind))],
                );
            }
            crate::viewport::WindDialAction::Hide => self.wind_dial = false,
        }
    }

    pub(in crate::app) fn environment_action(&mut self, action: EnvironmentAction) {
        match action {
            EnvironmentAction::Apply(name) => self.apply_environment_preset(&name),
            EnvironmentAction::Save(name) => self.save_environment_preset(&name),
        }
    }

    /// Puts the world being edited where the preset `name` has it, as one
    /// undo step. Lighting gets the Atmosphere and Clouds a new project
    /// has, if the preset sets theirs and it has none, so the sky follows
    /// the preset's time of day (under the flat sky colors alone an
    /// evening went nearly black); a world with its own sky picture keeps
    /// it, and only its sun and light change. A Weather is added the same
    /// way; a ColorCorrectionEffect changes more than the preset says, so
    /// it isn't.
    pub(in crate::app) fn apply_environment_preset(&mut self, name: &str) {
        if self.playing() {
            return;
        }
        let preset = match find_preset(&self.assets, name) {
            Ok(preset) => preset,
            Err(why) => {
                self.output
                    .error(format!("Could not apply the preset: {why}."));
                return;
            }
        };
        let before = self.world.clone();
        let added = add_sky_for(&mut self.world, &preset);
        let missing = apply_preset(&mut self.world, &preset, |_, _| false);
        self.history
            .record_world(&mut self.world, format!("Apply {name}"), before);
        if !added.sky.is_empty() {
            self.output.info(format!(
                "Applied the preset `{name}` and added {} to Lighting, as a new project has, \
                 so the sky follows its time of day (Undo takes both back).",
                added.sky.join(" and ")
            ));
        } else if added.own_sky && missing.contains(&EnvironmentTarget::Atmosphere) {
            self.output.info(format!(
                "Applied the preset `{name}`'s time of day and light. The world's own sky \
                 picture stays; its haze needs an Atmosphere in Lighting \
                 (Lights & Sky > Sky > Atmosphere) to show."
            ));
        }
    }

    /// Saves the world's look as the project's preset `name`
    /// (`assets/environments/<name>.environment.json`), as one undo step.
    /// A preset of that name is replaced.
    pub(in crate::app) fn save_environment_preset(&mut self, name: &str) {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        // Letters, digits, spaces, `-` and `_`, as other asset names.
        if !name.chars().any(char::is_alphanumeric) {
            self.output
                .error("A preset needs a name, such as Dusk.".to_owned());
            return;
        }
        let name = axcenity_anim::files::file_safe(name);
        if !is_preset_name(&name) {
            return;
        }
        let preset: EnvironmentPreset = capture(&self.world);
        let path = preset_path(&name);
        let before = std::fs::read_to_string(folder.join(&path)).ok();
        let text = preset.to_json();
        if let Err(err) = axcenity_anim::files::write_file(&folder.join(&path), &text) {
            self.output.error(format!("Could not save `{path}`: {err}"));
            return;
        }
        let replaced = before.is_some();
        self.record_asset_files(
            format!("Save preset {name}"),
            vec![crate::animation::store::FileDiff {
                path: path.clone(),
                before,
                after: Some(text),
            }],
            None,
        );
        self.environment_presets_changed();
        self.output.info(if replaced {
            format!("Saved the environment preset `{name}` again ({path}).")
        } else {
            format!(
                "Saved the environment preset `{name}` ({path}). Key it on the Sequencer's \
                 Environment track, or call Lighting:TransitionToPreset(\"{name}\", seconds)."
            )
        });
    }

    /// A preset's file was written, removed or put back: the list is read
    /// again and the Sequencer's preview made again with it.
    pub(in crate::app) fn environment_presets_changed(&mut self) {
        self.environment_presets.refresh();
        self.sequencer.presets_changed();
    }
}

/// What [`add_sky_for`] added.
struct AddedSky {
    /// "an Atmosphere", "Clouds": the sky's objects added.
    sky: Vec<&'static str>,
    /// Whether the world has a sky picture of its own (Lighting's
    /// `SkyImage`), which no Atmosphere or Clouds are added over.
    own_sky: bool,
}

/// Adds to `world`'s Lighting what `preset` sets values of and it hasn't
/// got: the Atmosphere and Clouds a new project has (with the values a new
/// project gives them, `new_project_values`), unless the world has its own
/// sky picture, and a Weather.
fn add_sky_for(world: &mut World, preset: &EnvironmentPreset) -> AddedSky {
    let lighting = world.lighting();
    let own_sky = world.get(lighting).is_some_and(|lighting| {
        matches!(lighting.property("SkyImage"), Some(Value::String(path)) if !path.trim().is_empty())
    });
    let mut sky = Vec::new();
    for (target, named) in [
        (EnvironmentTarget::Atmosphere, "an Atmosphere"),
        (EnvironmentTarget::Clouds, "Clouds"),
        (EnvironmentTarget::Weather, ""),
    ] {
        let is_sky = !named.is_empty();
        if preset.values(target).is_empty() || target.find(world).is_some() || (is_sky && own_sky) {
            continue;
        }
        let Ok(id) = world.create(target.class()) else {
            continue;
        };
        for (property, value) in axcenity_project::new_project_values(target.class(), true) {
            let _ = world.set_property(id, property, value.clone());
        }
        let _ = world.set_parent(id, Some(lighting));
        if is_sky {
            sky.push(named);
        }
    }
    AddedSky { sky, own_sky }
}
