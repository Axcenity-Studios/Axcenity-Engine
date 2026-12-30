//! The first Damage Zone or Enemy Fighter brings a health bar (the game
//! jobs plan, 2026-12-30): a game that can hurt the player is no game while
//! the player can't see their health. It's a HUD bar bound to nothing,
//! which shows each player their own Health during Play
//! (`axcenity_gameplay::health::follow_local_player`), at the top left
//! under the Menu button, as its own undo step after the insert, so Undo
//! takes away just the bar. Saved projects are left as they are: only a
//! new insert adds one.

use axcenity_locale::tr;

use super::*;

/// What the undo step that adds the bar is called.
const LABEL: &str = "Add a health bar";

impl EditorApp {
    /// After `what` went in: when it can hurt the player and it's the
    /// first such thing in the world, and there's no bar showing the
    /// player's own health yet, adds one.
    pub(super) fn bring_a_health_bar(&mut self, what: Insertable, hurting_before: usize) {
        if !matches!(what, Insertable::DamageZone | Insertable::EnemyFighter)
            || hurting_before > 0
            || hurting(&self.world) == 0
            || players_bar(&self.world)
        {
            return;
        }
        let made = tree::health_bar(&mut self.world, None);
        let workspace = self.world.workspace();
        let name = tree::unique_name(&self.world, workspace, "HealthHud");
        self.world.set_name(made.hud, &name).expect("just made");
        let index = self.world.get(workspace).map_or(0, |w| w.children().len());
        let place = Place {
            parent: workspace,
            index,
        };
        if history::put(&mut self.world, made.hud, Some(place)).is_err() {
            return;
        }
        let moves = vec![Move {
            id: made.hud,
            before: None,
            after: Some(place),
        }];
        let texts = self
            .class_styles(tree::HEALTH_BAR_CLASS, tree::HEALTH_BAR_CSS, "health bar's")
            .into_iter()
            .collect();
        self.history
            .record_files_and_tree(&mut self.world, LABEL.to_owned(), texts, moves);
        self.history.seal();
        let said = tr(
            "Added a health bar at the top left: during Play it shows each player their own health.",
        );
        self.output.info(said);
        // The one offer slot may be taken (an Enemy Fighter offers to let
        // players fight): then the toast says how to undo it.
        if self.toasts.offer.is_none() {
            self.toasts.offer = Some(crate::toast::Offer {
                action: crate::toast::OfferAction::UndoHealthBar { hud: made.hud },
                text: said.to_owned(),
                button: tr("Undo").to_owned(),
                decline: Some(tr("Keep it").to_owned()),
            });
        } else {
            self.toasts.success(tr(
                "Added a health bar at the top left. Undo (Ctrl+Z) takes it away.",
            ));
        }
    }

    /// The offer's Undo: takes the bar away, when its step is still the
    /// last one (else Undo would take something newer).
    pub(super) fn undo_health_bar(&mut self, hud: InstanceId) {
        self.toasts.offer = None;
        if self.playing() {
            return;
        }
        let in_game = self.world.is_descendant_of(hud, self.world.root());
        if in_game && self.history.undo_label() == Some(LABEL) {
            self.undo();
        }
    }
}

/// How many things in the world can hurt a player: Damage Zones and
/// Enemy Fighters (Fighters the computer controls).
pub(super) fn hurting(world: &World) -> usize {
    let zones = world.all_of(ClassName::DamageZone).count();
    let enemies = world
        .all_of(ClassName::Fighter)
        .filter(|&fighter| {
            matches!(
                world.get(fighter).and_then(|f| f.property("ControlledBy")),
                Some(Value::EnumItem(item)) if item.item == "Computer"
            )
        })
        .count();
    zones + enemies
}

/// Whether a Screen already has a health bar showing the player their own
/// health: one bound to nothing.
fn players_bar(world: &World) -> bool {
    axcenity_gameplay::health::unbound_bars(world)
        .into_iter()
        .any(|bar| {
            let mut at = world.get(bar).and_then(|b| b.parent());
            while let Some(id) = at {
                let Some(instance) = world.get(id) else {
                    return false;
                };
                if instance.class() == ClassName::ScreenGui {
                    return true;
                }
                at = instance.parent();
            }
            false
        })
}
