//! The first Enemy Fighter offers to let the players fight too: an enemy
//! that fights is no game while the player can't fight back, and the
//! switch for that (StarterPlayer's `CharacterFighting`, "Players fight
//! hand to hand" in Player Setup) is one a beginner never finds
//! (the game-jobs walk, 2026-12-30). One click turns it on, as one undo
//! step.

use axcenity_locale::tr;

use super::*;

impl EditorApp {
    /// After an Enemy Fighter goes in: when it's the only one and the
    /// players can't fight yet, offers to let them.
    pub(super) fn offer_players_fight(&mut self) {
        if players_fight(&self.world) || self.toasts.offer.is_some() {
            return;
        }
        let enemies = self
            .world
            .all_of(ClassName::Fighter)
            .filter(|&fighter| {
                matches!(
                    self.world.get(fighter).and_then(|f| f.property("ControlledBy")),
                    Some(Value::EnumItem(item)) if item.item == "Computer"
                )
            })
            .count();
        if enemies > 1 {
            return;
        }
        self.toasts.offer = Some(crate::toast::Offer {
            action: crate::toast::OfferAction::PlayersFight,
            text: tr(
                "The enemy fights, but players can't fight back yet. Let every player punch with left click and guard with F?",
            )
            .to_owned(),
            button: tr("Let players fight too").to_owned(),
            decline: Some(tr("Not now").to_owned()),
        });
    }

    /// The offer's button: StarterPlayer's `CharacterFighting` on.
    pub(super) fn let_players_fight(&mut self) {
        self.toasts.offer = None;
        let starter = self.world.starter_player();
        self.apply(
            starter,
            Edit::Property("CharacterFighting", Value::Bool(true)),
        );
        self.toasts.success(tr(
            "Players fight hand to hand: left click punches, F guards. Player Setup's Characters section turns it off.",
        ));
    }
}

/// Whether each player's character gets a Fighter as it spawns.
fn players_fight(world: &World) -> bool {
    world
        .get(world.starter_player())
        .and_then(|starter| starter.property("CharacterFighting"))
        .and_then(Value::as_bool)
        == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::inserted;
    use crate::toast::{Clicks, OfferAction};

    fn offered(app: &EditorApp) -> Option<OfferAction> {
        app.toasts.offer.as_ref().map(|offer| offer.action)
    }

    /// In a new project the first Enemy Fighter offers to let players
    /// fight too; one click turns on StarterPlayer's `CharacterFighting`
    /// (one undo step), and once players fight it isn't offered again.
    #[test]
    fn the_first_enemy_fighter_offers_to_let_players_fight_too() {
        let parent = std::env::temp_dir().join(format!(
            "axcenity-editor-players-fight-{}",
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
        assert!(!players_fight(&app.world));
        inserted(&mut app, Insertable::EnemyFighter, None);
        assert_eq!(offered(&app), Some(OfferAction::PlayersFight));
        app.follow_offer(Clicks {
            accepted: true,
            ..Default::default()
        });
        assert_eq!(offered(&app), None);
        assert!(players_fight(&app.world));
        app.undo();
        assert!(!players_fight(&app.world), "one undo step");
        app.redo();
        assert!(players_fight(&app.world));
        // Players fight already: a second enemy offers nothing.
        inserted(&mut app, Insertable::EnemyFighter, None);
        assert_eq!(offered(&app), None);
        let _ = std::fs::remove_dir_all(&parent);
    }

    /// Turned down, it goes; a second enemy doesn't ask again.
    #[test]
    fn not_now_leaves_players_as_they_are() {
        let parent = std::env::temp_dir().join(format!(
            "axcenity-editor-players-fight-not-now-{}",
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
        inserted(&mut app, Insertable::EnemyFighter, None);
        app.follow_offer(Clicks {
            dismissed: true,
            ..Default::default()
        });
        assert_eq!(offered(&app), None);
        assert!(!players_fight(&app.world));
        inserted(&mut app, Insertable::EnemyFighter, None);
        assert_eq!(offered(&app), None);
        let _ = std::fs::remove_dir_all(&parent);
    }
}
