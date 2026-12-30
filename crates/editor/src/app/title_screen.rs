//! Insert > Title Screen (the game jobs walk, 2026-12-30: a title with a
//! Start button needed a script). The Screen, its Labels and Start button
//! and the `TitleScreen` that shows them during Play, with
//! `title-screen.css` that centres the title, come in one undo
//! step (see `axcenity_gameplay::title_screen`).

use super::*;
use axcenity_locale::tr;

impl EditorApp {
    /// Inserts a title screen named for the game, as one undo step, and
    /// selects its settings, so the title is the next thing to type.
    pub(super) fn insert_title_screen(&mut self) {
        let name = self
            .project
            .as_ref()
            .map_or_else(|| "My Game".to_owned(), |project| project.name.clone());
        let screen = tree::title_screen(&mut self.world, &name);
        if !self.place_screen(screen, "Insert Title Screen") {
            return;
        }
        self.history.seal();
        self.output.info(tr(
            "The title screen shows as the game starts: players can't move or be hurt until \
             they press Start. Type the game's title in Properties.",
        ));
        if let Some(settings) = self.world.find_first_child(screen, "TitleScreen") {
            self.select_from_viewport(Some(settings));
        }
    }

    /// Puts a new Screen (a title screen, Win or Lose) at the end of the
    /// Workspace, with `title-screen.css` that centres its big words, as one
    /// undo step named `label`. `false` when it couldn't go in.
    pub(super) fn place_screen(&mut self, screen: InstanceId, label: &str) -> bool {
        let workspace = self.world.workspace();
        let wanted = self
            .world
            .get(screen)
            .map(|s| s.name().to_owned())
            .unwrap_or_default();
        let unique = tree::unique_name(&self.world, workspace, &wanted);
        self.world.set_name(screen, &unique).expect("just made");
        let index = self.world.get(workspace).map_or(0, |w| w.children().len());
        let place = Place {
            parent: workspace,
            index,
        };
        if let Err(err) = history::put(&mut self.world, screen, Some(place)) {
            self.output.error(format!("Could not do that: {err}"));
            return false;
        }
        let moves = vec![Move {
            id: screen,
            before: None,
            after: Some(place),
        }];
        // Labels start their text at the left: `title-screen.css` centres
        // the big words (made once, so a changed one is kept).
        let texts = self
            .class_styles(
                tree::TITLE_SCREEN_CLASS,
                tree::TITLE_SCREEN_CSS,
                "title screen's",
            )
            .into_iter()
            .collect();
        self.history
            .record_files_and_tree(&mut self.world, label.to_owned(), texts, moves);
        true
    }
}
