//! The enemy card at the top of Properties (the first-game walk's
//! stumble 13: the enemy had no enemy settings).

use super::tests::{copy_of_example, drawn_texts, inserted, part};
use super::*;

fn number(world: &World, id: InstanceId, name: &str) -> f64 {
    world
        .get(id)
        .and_then(|instance| instance.property(name))
        .and_then(Value::as_number)
        .unwrap()
}

fn card_texts(app: &mut EditorApp) -> Vec<String> {
    let ctx = crate::theme::test_context();
    let mut output = None;
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(420.0, 2000.0),
            )),
            ..Default::default()
        };
        output = Some(crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.properties_pane(ui));
        }));
    }
    drawn_texts(&output.unwrap())
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

#[test]
fn an_enemy_shows_how_hard_it_hits_how_well_it_fights_its_speed_and_health() {
    let folder = copy_of_example("seat", "enemy-card");
    let mut app = EditorApp::new(Some(&folder));
    let enemy = inserted(&mut app, Insertable::EnemyFighter, None);
    let picked = app.picked_enemy().expect("the new enemy is selected");
    assert_eq!(picked.character, enemy);
    let texts = card_texts(&mut app);
    for row in ["Enemy", "How hard it hits", "How well it fights (Medium)"] {
        assert!(
            texts.iter().any(|text| text == row),
            "{row} is on the card: {texts:?}"
        );
    }
    if picked.controller.is_some() {
        assert!(texts.iter().any(|text| text == "How fast it moves"));
    }
    if picked.health.is_some() {
        assert!(texts.iter().any(|text| text == "Health"));
    }

    // Each sets its own piece, one undo step each.
    app.set_enemy(picked, enemy_card::Setting::Hits, [2.0, 0.5, 16.0, 100.0]);
    app.history.seal();
    assert_eq!(number(&app.world, picked.fighter, "DamageScale"), 2.0);
    app.set_enemy(picked, enemy_card::Setting::Skill, [2.0, 0.9, 16.0, 100.0]);
    app.history.seal();
    assert_eq!(number(&app.world, picked.fighter, "Skill"), 0.9);
    assert!(
        card_texts(&mut app)
            .iter()
            .any(|t| t == "How well it fights (Hard)")
    );
    if let Some(controller) = picked.controller {
        let walk = number(&app.world, controller, "WalkSpeed");
        app.set_enemy(picked, enemy_card::Setting::Speed, [2.0, 0.9, 12.0, 100.0]);
        app.history.seal();
        assert_eq!(number(&app.world, controller, "WalkSpeed"), 12.0);
        app.undo();
        assert_eq!(number(&app.world, controller, "WalkSpeed"), walk);
    }
    if let Some(health) = picked.health {
        let full = number(&app.world, health, "MaxHealth");
        app.set_enemy(picked, enemy_card::Setting::Health, [2.0, 0.9, 16.0, 250.0]);
        app.history.seal();
        assert_eq!(number(&app.world, health, "MaxHealth"), 250.0);
        assert_eq!(
            number(&app.world, health, "Health"),
            250.0,
            "it starts full"
        );
        app.undo();
        assert_eq!(number(&app.world, health, "MaxHealth"), full);
    }
    app.undo();
    assert_eq!(number(&app.world, picked.fighter, "Skill"), 0.5);

    // A player's own character isn't an enemy.
    let player = part(&app, "Character");
    app.selection = vec![player];
    app.selected = Some(player);
    assert_eq!(app.picked_enemy(), None);
    assert!(!card_texts(&mut app).iter().any(|t| t == "How hard it hits"));
}
