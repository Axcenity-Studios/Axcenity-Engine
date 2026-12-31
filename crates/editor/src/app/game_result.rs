//! Insert > Win or Lose (the game jobs walk, 2026-12-30: a fight or a coin
//! hunt couldn't end without a script). The Screen, its Label and Play
//! again button and the `GameResult` that decides come in one undo step
//! (see `axcenity_gameplay::game_result`), winning the way the game
//! already suggests.

use super::*;
use axcenity_locale::tr;

/// Whether `world` has an Enemy Fighter (a Fighter the computer controls).
fn has_enemies(world: &World) -> bool {
    world.all_of(ClassName::Fighter).any(|fighter| {
        matches!(
            world.get(fighter).and_then(|f| f.property("ControlledBy")),
            Some(Value::EnumItem(item)) if item.item == "Computer"
        )
    })
}

/// How a new Win or Lose wins in `world`: by a Counter's goal when there's
/// a Counter (the coins: what a coin game is about, even with enemies in
/// it; the first-game walk, 2026-12-30), else by knocking out the enemies
/// when there are Enemy Fighters, else by touching a part (the
/// Properties then ask which).
pub(super) fn win_when_for(world: &World) -> &'static str {
    if world.all_of(ClassName::Counter).next().is_some() {
        "CounterGoal"
    } else if has_enemies(world) {
        "KnockOutEnemies"
    } else {
        "TouchPart"
    }
}

/// `item` of the enum GameWinWhen, as a property value.
fn win_when_value(item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: "GameWinWhen".to_owned(),
        item: item.to_owned(),
    })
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
                "Win or Lose: a player wins by collecting the coins (the Counter's goal), and \
                 loses when their health runs out. Then Play again starts the game over.",
            ),
            _ => tr(
                "Win or Lose: a player wins by touching a part, and loses when their health \
                 runs out. Pick the part (a finish line) in Properties.",
            ),
        });
        let settings = self.world.find_first_child(screen, "GameResult");
        // Coins and enemies both: say which wins, with the other one click
        // away.
        if let Some(settings) = settings
            && win_when == "CounterGoal"
            && has_enemies(&self.world)
        {
            self.toasts.offer = Some(crate::toast::Offer {
                action: crate::toast::OfferAction::WinByEnemies { result: settings },
                text: tr("Players win by collecting the coins.").to_owned(),
                button: tr("Win by beating the enemies").to_owned(),
                decline: Some(tr("Keep the coins").to_owned()),
            });
        }
        if let Some(settings) = settings {
            self.select_from_viewport(Some(settings));
        }
    }

    /// The offer's "Win by beating the enemies": `result` wins by knocking
    /// out the enemies instead, as one undo step.
    pub(super) fn win_by_enemies(&mut self, result: InstanceId) {
        self.toasts.offer = None;
        if !self.world.contains(result) {
            return;
        }
        self.apply(
            result,
            Edit::Property("WinWhen", win_when_value("KnockOutEnemies")),
        );
        self.toasts.success(tr(
            "Players win by knocking out the enemies. Win or Lose's You Win When changes it back.",
        ));
    }
}
