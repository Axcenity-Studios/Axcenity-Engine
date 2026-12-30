//! Insert > Win or Lose (the game jobs walk, 2026-12-30: a fight or a coin
//! hunt couldn't end without a script). The Screen, its Label and Play
//! again button and the `GameResult` that decides come in one undo step
//! (see `axcenity_gameplay::game_result`), winning the way the game
//! already suggests.

use super::*;
use axcenity_locale::tr;

/// How a new Win or Lose wins in `world`: by knocking out the enemies
/// when there are Enemy Fighters, by a Counter's goal when there's a
/// Counter, else by touching a part (the Properties then ask which).
pub(super) fn win_when_for(world: &World) -> &'static str {
    let enemy = world.all_of(ClassName::Fighter).any(|fighter| {
        matches!(
            world.get(fighter).and_then(|f| f.property("ControlledBy")),
            Some(Value::EnumItem(item)) if item.item == "Computer"
        )
    });
    if enemy {
        "KnockOutEnemies"
    } else if world.all_of(ClassName::Counter).next().is_some() {
        "CounterGoal"
    } else {
        "TouchPart"
    }
}

impl EditorApp {
    /// Inserts Win or Lose, as one undo step, and selects its settings.
    pub(super) fn insert_game_result(&mut self) {
        let win_when = win_when_for(&self.world);
        let screen = tree::game_result(&mut self.world, win_when);
        if !self.place_screen(screen, "Insert Win or Lose") {
            return;
        }
        self.history.seal();
        self.output.info(match win_when {
            "KnockOutEnemies" => tr(
                "Win or Lose: a player wins by knocking out the enemies, and loses when their \
                 health runs out. Then Play again starts the game over.",
            ),
            "CounterGoal" => tr(
                "Win or Lose: a player wins by reaching the Counter's goal, and loses when their \
                 health runs out. Then Play again starts the game over.",
            ),
            _ => tr(
                "Win or Lose: a player wins by touching a part, and loses when their health \
                 runs out. Pick the part (a finish line) in Properties.",
            ),
        });
        if let Some(settings) = self.world.find_first_child(screen, "GameResult") {
            self.select_from_viewport(Some(settings));
        }
    }
}
