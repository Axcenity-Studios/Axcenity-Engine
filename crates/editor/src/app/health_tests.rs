//! Phase 43 in the editor: Insert > Health, Damage Zone and UI > Health
//! bar, and the bars following Health in Play with no script.

use axcenity_core::Value;
use axcenity_render::glam::Vec3;

use super::tests::{copy_of_example, inserted, part, play_for};
use super::*;

const FRAME: f64 = 1.0 / 60.0;

fn number(world: &World, id: InstanceId, name: &str) -> f64 {
    world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_number)
        .unwrap()
}

fn child(world: &World, parent: InstanceId, name: &str) -> InstanceId {
    world.find_first_child(parent, name).unwrap()
}

#[test]
fn inserted_health_bars_follow_the_nearest_health_with_no_script() {
    // seat has a character but no Health and no stylesheet.
    let folder = copy_of_example("seat", "insert-health-bar");
    let mut app = EditorApp::new(Some(&folder));
    app.viewport
        .look_at(Vec3::new(0.0, 10.0, 20.0), Vec3::new(0.0, 0.0, 0.0));
    app.snap.move_on = false;
    let character = part(&app, "Character");
    let body = child(&app.world, character, "Body");

    // A Health goes into the Model of the selected part.
    let health = inserted(&mut app, Insertable::Health, Some(body));
    assert_eq!(app.world.get(health).unwrap().parent(), Some(character));
    // A zone, with nothing selected: it lands clear of the character, so
    // it's moved round it.
    app.selected = None;
    let zone = inserted(&mut app, Insertable::DamageZone, None);
    assert_eq!(app.world.get(zone).unwrap().class(), ClassName::DamageZone);
    let around = app
        .world
        .get(body)
        .unwrap()
        .property("Position")
        .cloned()
        .unwrap();
    app.world.set_property(zone, "Position", around).unwrap();
    // The first Damage Zone brings the player's own bar, as its own step;
    // Undo takes just the bar away.
    assert_eq!(app.history.undo_label(), Some("Add a health bar"));
    let brought = part(&app, "HealthHud");
    let binding = child(
        &app.world,
        child(&app.world, brought, "HealthBar"),
        "Health",
    );
    assert_eq!(
        app.world.get(binding).unwrap().property("Value"),
        Some(&Value::Instance(None)),
        "bound to nothing: the player's own"
    );
    app.undo();
    assert!(!app.world.is_descendant_of(brought, app.world.root()));
    assert!(app.world.is_descendant_of(zone, app.world.root()));

    app.selected = None;
    app.act(Action::Insert {
        what: Insertable::HealthBar,
        near: None,
    });
    assert_eq!(app.history.undo_label(), Some("Insert Health bar"));
    let billboard = child(&app.world, body, "HealthBillboard");
    let hud = part(&app, "HealthHud");
    let bars = [
        child(&app.world, billboard, "HealthBar"),
        child(&app.world, hud, "HealthBar"),
    ];
    for id in bars {
        let bar = app.world.get(id).unwrap();
        assert_eq!(bar.class(), ClassName::ProgressBar);
        assert_eq!(
            bar.property("Class").and_then(Value::as_str),
            Some("health-bar")
        );
        let binding = app.world.get(child(&app.world, id, "Health")).unwrap();
        assert_eq!(binding.class(), ClassName::ObjectValue);
        assert_eq!(
            binding.property("Value"),
            Some(&Value::Instance(Some(health)))
        );
    }
    // Styled by a new stylesheet, which the same undo step removes.
    let css = std::fs::read_to_string(folder.join("health-bar.css")).unwrap();
    assert!(css.contains(".health-bar::fill"), "{css}");

    // In Play the zone burns the character and both bars follow, with no
    // script.
    app.play();
    for _ in 0..60 {
        app.play_frame(FRAME, &[], None, None);
    }
    let game = app.play.as_ref().unwrap().world();
    let now = number(game, health, "Health");
    assert!(now < 95.0, "{now}");
    for bar in bars {
        assert_eq!(number(game, bar, "Value"), now);
        assert_eq!(number(game, bar, "MaxValue"), 100.0);
    }
    app.stop();

    // Undo takes the bars and the stylesheet away together.
    app.undo();
    assert!(
        app.world
            .find_first_child(app.world.workspace(), "HealthHud")
            .is_none()
    );
    assert!(
        app.world
            .find_first_child(body, "HealthBillboard")
            .is_none()
    );
    assert!(!folder.join("health-bar.css").exists());
}

/// Insert > Fighter makes one whose character falls when knocked out
/// (`FallWhenKnockedOut`), where a script's `Instance.new("Fighter")` has
/// it off so a game handling its own knockouts plays as before.
#[test]
fn an_inserted_fighter_falls_when_knocked_out() {
    let folder = copy_of_example("seat", "insert-fighter");
    let mut app = EditorApp::new(Some(&folder));
    let character = part(&app, "Character");
    let fighter = inserted(&mut app, Insertable::Fighter, Some(character));
    let fighter = app.world.get(fighter).unwrap();
    assert_eq!(fighter.class(), ClassName::Fighter);
    assert_eq!(fighter.parent(), Some(character));
    assert_eq!(
        fighter.property("FallWhenKnockedOut"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        ClassName::Fighter
            .default_properties()
            .iter()
            .find(|(name, _)| *name == "FallWhenKnockedOut")
            .map(|(_, value)| value.clone()),
        Some(Value::Bool(false)),
        "off for a Fighter made any other way"
    );
}

/// Insert > Enemy Fighter makes a character whose Fighter the computer
/// controls: it falls when knocked out, plants its feet, and isn't taken
/// as the player's character when Play starts.
#[test]
fn an_inserted_enemy_fighter_fights_for_the_computer() {
    let folder = copy_of_example("seat", "insert-enemy-fighter");
    let mut app = EditorApp::new(Some(&folder));
    let player = part(&app, "Character");
    let enemy = inserted(&mut app, Insertable::EnemyFighter, None);
    let model = app.world.get(enemy).unwrap();
    assert_eq!(model.class(), ClassName::Model);
    assert_eq!(model.name(), "Enemy");
    let fighter = app.world.find_first_child(enemy, "Fighter").unwrap();
    let fighter = app.world.get(fighter).unwrap();
    assert!(matches!(
        fighter.property("ControlledBy"),
        Some(Value::EnumItem(item)) if item.item == "Computer"
    ));
    assert_eq!(
        fighter.property("FallWhenKnockedOut"),
        Some(&Value::Bool(true))
    );
    let controller = app
        .world
        .find_first_child(enemy, "ThirdPersonController")
        .unwrap();
    assert_eq!(
        app.world.get(controller).unwrap().property("FootPlacement"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        axcenity_character::player_character(&app.world),
        Some(player),
        "the player's character is still the player's"
    );
    app.world.destroy(player).unwrap();
    assert_eq!(
        axcenity_character::player_character(&app.world),
        None,
        "nor is the enemy on its own"
    );
}

/// In a new project (File > New Project, Ground), an Enemy Fighter
/// inserted where the editor puts it (the camera as a new project opens)
/// stands through Play and isn't knocked out, and one moved off the spawn
/// pad, still on the ground, does too. The game-jobs walk saw one fall
/// forever (2026-12-30): it had been dragged to z -20.9, past the edge of
/// the template's 40 by 40 ground, where nothing holds it up.
#[test]
fn an_enemy_fighter_in_a_new_project_stands_on_the_ground_in_play() {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-enemy-new-project-{}",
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
    let placed = inserted(&mut app, Insertable::EnemyFighter, None);
    let moved = inserted(&mut app, Insertable::EnemyFighter, None);
    let root_of = |world: &World, model: InstanceId| {
        let root = child(world, model, "HumanoidRootPart");
        world
            .get(root)
            .unwrap()
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap()
    };
    // The second one 15 units off the spawn pad, on the ground.
    for part in app.world.descendants(moved) {
        if let Some(at) = app
            .world
            .get(part)
            .and_then(|p| p.property("Position"))
            .and_then(Value::as_vector3)
        {
            let to = axcenity_core::Vector3::new(at.x - 12.0, at.y, at.z - 9.0);
            app.world
                .set_property(part, "Position", Value::Vector3(to))
                .unwrap();
        }
    }
    let starts = [root_of(&app.world, placed), root_of(&app.world, moved)];
    app.play();
    play_for(&mut app, 4.0);
    let game = shown(&app.world, &app.play);
    for (model, start) in [placed, moved].into_iter().zip(starts) {
        let at = root_of(game, model);
        assert!(at.y > start.y - 1.0, "it fell from {start:?} to {at:?}");
        let health = game
            .descendants(model)
            .into_iter()
            .find(|&d| game.get(d).is_some_and(|i| i.class() == ClassName::Health))
            .unwrap();
        // The two may trade blows, but nothing knocks them out.
        assert!(number(game, health, "Health") > 50.0);
    }
    let _ = std::fs::remove_dir_all(&parent);
}

/// The first Damage Zone in a new game brings a health bar at the top left
/// bound to nothing, which in Play shows the player's own Health; the
/// toast's Undo takes it away. A second zone brings none, nor does one
/// when the game already has such a bar.
#[test]
fn the_first_damage_zone_brings_the_players_health_bar() {
    let parent = std::env::temp_dir().join(format!("axcenity-zone-bar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder =
        axcenity_project::create_project_from(&parent, "Lava", axcenity_project::Template::Ground)
            .unwrap();
    let mut app = EditorApp::new(Some(&folder));
    let zone = inserted(&mut app, Insertable::DamageZone, None);
    assert_eq!(app.selected, Some(zone), "the zone stays selected");
    let hud = part(&app, "HealthHud");
    assert!(matches!(
        app.toasts.offer.as_ref().map(|offer| offer.action),
        Some(crate::toast::OfferAction::UndoHealthBar { .. })
    ));
    assert!(folder.join("health-bar.css").exists());
    let bar = child(&app.world, hud, "HealthBar");

    // In Play it follows the player's character into the zone, and the
    // offer about it leaves the game's view.
    app.play();
    assert!(app.toasts.offer.is_none(), "no toast over the game");
    for _ in 0..30 {
        app.play_frame(FRAME, &[], None, None);
    }
    let game = app.play.as_ref().unwrap().world();
    let player = game.all_of(ClassName::Player).next().expect("a player");
    let character = game
        .get(player)
        .unwrap()
        .property("Character")
        .and_then(Value::as_instance)
        .expect("a character");
    let health = game
        .get(character)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&c| game.get(c).unwrap().class() == ClassName::Health)
        .expect("the character's Health");
    assert_eq!(number(game, bar, "Value"), number(game, health, "Health"));
    assert_eq!(
        number(game, bar, "MaxValue"),
        number(game, health, "MaxHealth")
    );
    app.stop();

    // A second zone brings no second bar.
    inserted(&mut app, Insertable::DamageZone, None);
    assert_eq!(
        app.history.undo_label().map(|l| l.starts_with("Insert")),
        Some(true)
    );
    app.undo();
    // The toast's Undo takes the bar (its step is last again).
    app.undo_health_bar(hud);
    assert!(!app.world.is_descendant_of(hud, app.world.root()));
    assert!(app.world.is_descendant_of(zone, app.world.root()));
    assert!(!folder.join("health-bar.css").exists());
}
