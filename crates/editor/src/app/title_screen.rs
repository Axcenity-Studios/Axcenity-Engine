//! Insert > Title Screen (the game jobs walk, 2026-12-30: a title with a
//! Start button needed a script). The Screen, its Labels and Start button
//! and the `TitleScreen` that shows them during Play come in one undo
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
        let workspace = self.world.workspace();
        self.place_new(workspace, vec![screen], "Insert Title Screen".to_owned());
        self.history.seal();
        self.output.info(tr(
            "The title screen shows as the game starts: players can't move or be hurt until \
             they press Start. Type the game's title in Properties.",
        ));
        if let Some(settings) = self.world.find_first_child(screen, "TitleScreen") {
            self.select_from_viewport(Some(settings));
        }
    }
}
