//! The ribbon's Interface ▸ Game Menu: the templates' game menu kit in any
//! project. It writes the kit's files (the `GameMenu` prefab and its mark,
//! `menu.css`, the menu's scripts, its settings module and the save slot;
//! `axcenity_project::add_game_menu`, which keeps any the project has) and
//! places a linked copy of the prefab in the Workspace as one undo step.
//! The files stay on undo, as the Controls menu's script does.

use super::*;

impl EditorApp {
    /// Adds the game menu kit to the open project and places its menu, or
    /// selects the menu when the Workspace has one.
    pub(super) fn insert_game_menu(&mut self) {
        let Some(project) = &self.project else {
            return;
        };
        let folder = project.folder.clone();
        let workspace = self.world.workspace();
        if let Some(menu) = self.world.find_first_child(workspace, "GameMenu") {
            self.select_from_viewport(Some(menu));
            self.output.info(
                "The Workspace has a GameMenu already. Open it in the UI Designer to change it, \
                 or its colours in menu.css.",
            );
            return;
        }
        let written = match axcenity_project::add_game_menu(&folder) {
            Ok(written) => written,
            Err(err) => {
                self.output.error(format!(
                    "Could not add the game menu's files: {}",
                    files::chain(&err)
                ));
                return;
            }
        };
        for &path in &written {
            let Ok(source) = std::fs::read_to_string(folder.join(path)) else {
                continue;
            };
            if path.starts_with("scripts/") {
                self.add_script(path, source);
            } else if path.ends_with(".css") {
                if let Some(project) = &mut self.project {
                    project
                        .stylesheet_texts
                        .insert(path.to_owned(), source.clone());
                }
                self.refresh_stylesheet(path, &source);
            }
        }
        let ids = match self.instantiate_prefab(axcenity_project::GAME_MENU_PREFAB, workspace) {
            Ok(ids) if !ids.is_empty() => ids,
            Ok(_) => {
                self.output
                    .error("The game menu's prefab has nothing in it.");
                return;
            }
            Err(err) => {
                self.output
                    .error(format!("Could not place the game menu: {err}"));
                return;
            }
        };
        // Taken out again, so placing it is one undo step that puts it back.
        for &id in &ids {
            let _ = self.world.set_parent(id, None);
        }
        self.place_new(workspace, ids, "Insert Game Menu".to_owned());
        let kept = if written.len() < axcenity_project::game_menu_files().len() - 1 {
            " Files the project had already were kept."
        } else {
            ""
        };
        self.output.info(format!(
            "Inserted the game menu: Menu (Escape, or Start on a controller) opens it in the \
             game. Change what's on it in scripts/MenuSettings.module.lua and its colours in \
             menu.css.{kept}"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{copy_of_example, play_for};
    use super::*;
    use crate::output::OutputKind;

    #[test]
    fn the_game_menu_goes_into_any_project_and_opens_on_menu() {
        let folder = copy_of_example("character", "game-menu-kit");
        let mut app = EditorApp::new(Some(&folder));
        app.insert_game_menu();
        let workspace = app.world.workspace();
        let menu = app.world.find_first_child(workspace, "GameMenu").unwrap();
        assert!(app.world.find_first_child(menu, "Pause").is_some());
        assert!(folder.join("scripts/GameMenu.client.lua").is_file());
        assert!(folder.join("menu.css").is_file());
        assert_eq!(app.history.undo_label(), Some("Insert Game Menu"));
        // A second click finds it rather than adding another.
        app.insert_game_menu();
        let menus = app
            .world
            .get(workspace)
            .unwrap()
            .children()
            .iter()
            .filter(|&&id| app.world.get(id).is_some_and(|i| i.name() == "GameMenu"))
            .count();
        assert_eq!(menus, 1);

        app.play();
        play_for(&mut app, 0.3);
        let visible = |app: &EditorApp| {
            let world = app.play.as_ref().unwrap().world();
            let menu = world
                .find_first_child(world.workspace(), "GameMenu")
                .unwrap();
            let pause = world.find_first_child(menu, "Pause").unwrap();
            world.get(pause).unwrap().property("Visible").cloned()
        };
        assert_eq!(visible(&app), Some(Value::Bool(false)));
        for pressed in [true, false] {
            let event =
                axcenity_core::input::InputEvent::new(axcenity_core::input::InputKind::Key {
                    key: axcenity_core::KeyCode::Escape,
                    pressed,
                });
            app.play_frame(1.0 / 60.0, &[event], None, None);
        }
        play_for(&mut app, 0.1);
        assert_eq!(visible(&app), Some(Value::Bool(true)));
        let errors: Vec<_> = app
            .output
            .lines()
            .iter()
            .filter(|line| line.kind == OutputKind::Error || line.kind == OutputKind::Warning)
            .map(|line| line.text.clone())
            .collect();
        assert!(errors.is_empty(), "{errors:#?}");
        app.stop();
        let _ = std::fs::remove_dir_all(folder);
    }
}
