//! A character with nothing under it falls as Play starts, for ever (until
//! `FallOutHeight` kills it): the game-jobs walk (2026-12-30) dragged an
//! Enemy Fighter 0.9 units past the edge of a new project's 40 by 40
//! ground, where the editor's grid still goes on, and it fell with nothing
//! to say why. Play now says which character has no ground under it, in
//! the Output and a toast, before the game starts.

use axcenity_locale::tr_args;

use super::drop_to_surface::drop_distance;
use super::*;

impl EditorApp {
    /// Warns about each character in the Workspace with nothing under it.
    pub(super) fn warn_of_characters_over_nothing(&mut self) {
        let falling = characters_over_nothing(&self.world, &self.assets);
        let names: Vec<String> = falling
            .iter()
            .filter_map(|&model| Some(self.world.get(model)?.name().to_owned()))
            .collect();
        let text = match names.as_slice() {
            [] => return,
            [only] => tr_args(
                "{name} has no ground under it, so it falls as Play starts. Move it over the ground (End drops it onto what's below).",
                &[("name", only)],
            ),
            _ => tr_args(
                "{names} have no ground under them, so they fall as Play starts. Move them over the ground (End drops them onto what's below).",
                &[("names", &names.join(", "))],
            ),
        };
        self.output.warning(text.clone());
        self.toasts.warning(text);
    }
}

/// The characters (Models with a character controller) in the Workspace
/// with nothing under them: no part or terrain straight below.
pub(super) fn characters_over_nothing(world: &World, assets: &Assets) -> Vec<InstanceId> {
    let workspace = world.workspace();
    let mut models: Vec<InstanceId> = world
        .all_of(ClassName::ThirdPersonController)
        .chain(world.all_of(ClassName::FirstPersonController))
        .filter_map(|controller| world.get(controller)?.parent())
        .filter(|&model| world.is_descendant_of(model, workspace))
        .filter(|&model| world.get(model).is_some_and(|m| m.class() == ClassName::Model))
        .collect();
    models.sort();
    models.dedup();
    models
        .into_iter()
        .filter(|&model| drop_distance(world, assets, &[model]).is_none())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::inserted;

    /// In a new project an Enemy Fighter on the ground isn't warned about;
    /// moved past the ground's edge (as the walk dragged it, to z -20.9),
    /// Play says it has no ground under it.
    #[test]
    fn play_warns_of_a_character_past_the_edge_of_the_ground() {
        let parent = std::env::temp_dir().join(format!(
            "axcenity-editor-nothing-under-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&parent);
        std::fs::create_dir_all(&parent).unwrap();
        let folder = axcenity_project::create_project_from(
            &parent,
            "My Game",
            axcenity_project::Template::Ground,
        )
        .unwrap();
        let mut app = EditorApp::new(Some(&folder));
        let enemy = inserted(&mut app, Insertable::EnemyFighter, None);
        assert!(characters_over_nothing(&app.world, &app.assets).is_empty());
        for part in app.world.descendants(enemy) {
            if let Some(at) = app
                .world
                .get(part)
                .and_then(|p| p.property("Position"))
                .and_then(Value::as_vector3)
            {
                let to = Vector3::new(at.x, at.y, at.z - 22.0);
                app.world
                    .set_property(part, "Position", Value::Vector3(to))
                    .unwrap();
            }
        }
        assert_eq!(characters_over_nothing(&app.world, &app.assets), [enemy]);
        app.play();
        assert!(
            app.output
                .lines()
                .iter()
                .any(|line| line.text.contains("has no ground under it")),
            "Play says so"
        );
        let _ = std::fs::remove_dir_all(&parent);
    }
}
