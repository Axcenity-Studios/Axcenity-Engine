//! The Hand Combat sample (`crates/samples/projects/combat`): open it,
//! press Play and fight the sparring partner.

use axcenity_core::ClassName;

use super::*;

const COMBAT: Game = Game::Sample("combat");

/// The Health of `character`.
fn health(world: &World, character: InstanceId) -> f64 {
    let health = world.find_first_child(character, "Health").unwrap();
    world
        .get(health)
        .unwrap()
        .property("Health")
        .and_then(Value::as_number)
        .unwrap()
}

fn opponent(world: &World) -> Option<InstanceId> {
    world.find_first_child(world.workspace(), "Opponent")
}

fn number_attribute(world: &World, name: &str) -> f64 {
    world
        .get(world.workspace())
        .unwrap()
        .attribute(name)
        .and_then(Value::as_number)
        .unwrap_or_default()
}

fn text(world: &World, path: &str) -> String {
    let label = at_path(world, world.workspace(), path);
    world
        .get(label)
        .unwrap()
        .property("Text")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The sparring partner walks up and fights; the player's clicks punch it;
/// a knockout wins the round and a new one steps in; the HUD shows it all.
#[test]
fn the_combat_samples_opponent_walks_up_and_fights_and_a_knockout_wins_the_round() {
    let folder = built_game(COMBAT, "combat-sample");
    let saves = temp("combat-sample", "saves");
    let (mut app, _) = App::open_game(&folder, &saves, 1.0, Start::Alone);
    let mut problems = Vec::new();
    for _ in 0..30 {
        problems.extend(app.game_frame(&[], MoveInput::default()));
    }
    let world = &app.sim.world;
    let me = character_of(world, player(world, "Player")).expect("the player spawned");
    assert!(
        world.find_first_child(me, "Fighter").is_some(),
        "the player's character fights"
    );
    let them = opponent(world).expect("an opponent stepped in");
    let fighter = world.find_first_child(them, "Fighter").unwrap();
    assert_eq!(
        world.get(fighter).unwrap().property("PlayerControlled"),
        Some(&Value::Bool(false))
    );
    let gap = |world: &World| {
        let (a, b) = (character_at(world, me), character_at(world, them));
        (a.x - b.x).hypot(a.z - b.z)
    };
    let apart = gap(world);
    // It walks up and fights: the player is hurt before long.
    let full = health(world, me);
    let mut closest = apart;
    for _ in 0..600 {
        problems.extend(app.game_frame(&[], MoveInput::default()));
        closest = closest.min(gap(&app.sim.world));
        if health(&app.sim.world, me) < full {
            break;
        }
    }
    assert!(closest < 5.5, "it walked up: {apart:.1} -> {closest:.1}");
    assert!(health(&app.sim.world, me) < full, "and it hit the player");
    assert!(
        text(&app.sim.world, "Hud.Health").starts_with("You "),
        "{}",
        text(&app.sim.world, "Hud.Health")
    );
    // The player's jabs: it's brought to its last point and held still in
    // front of them (its own blows can turn the player about), then a
    // jab knocks it out.
    let world = &mut app.sim.world;
    let their_health = world.find_first_child(them, "Health").unwrap();
    world
        .set_property(their_health, "Health", Value::Number(1.0))
        .unwrap();
    world
        .set_property(fighter, "Enabled", Value::Bool(false))
        .unwrap();
    for _ in 0..90 {
        problems.extend(app.game_frame(&[], MoveInput::default()));
    }
    let world = &mut app.sim.world;
    let root = world.find_first_child(me, "HumanoidRootPart").unwrap();
    let turn = world
        .get(root)
        .unwrap()
        .property("Orientation")
        .and_then(Value::as_vector3)
        .unwrap()
        .y
        .to_radians();
    let ahead = Vector3::new(-turn.sin(), 0.0, -turn.cos());
    let (mine, theirs) = (character_at(world, me), character_at(world, them));
    move_character(
        world,
        them,
        Vector3::new(
            mine.x + ahead.x * 3.5 - theirs.x,
            mine.y - theirs.y,
            mine.z + ahead.z * 3.5 - theirs.z,
        ),
    );
    let mut out = false;
    for frame in 0..600 {
        let events = match frame % 40 {
            0 => vec![click(true)],
            1 => vec![click(false)],
            _ => Vec::new(),
        };
        problems.extend(app.game_frame(&events, MoveInput::default()));
        if number_attribute(&app.sim.world, "Won") == 1.0 {
            out = true;
            break;
        }
    }
    assert!(out, "a jab knocked it out");
    assert!(
        text(&app.sim.world, "Hud.Score").contains("won 1"),
        "{}",
        text(&app.sim.world, "Hud.Score")
    );
    // A new one steps in.
    let mut next = None;
    for _ in 0..400 {
        problems.extend(app.game_frame(&[], MoveInput::default()));
        next = opponent(&app.sim.world).filter(|&id| id != them);
        if next.is_some() {
            break;
        }
    }
    let next = next.expect("a new opponent stepped in");
    assert_eq!(health(&app.sim.world, next), full);
    assert!(
        app.sim
            .world
            .get(next)
            .is_some_and(|model| model.class() == ClassName::Model)
    );
    assert!(problems.is_empty(), "{problems:#?}");
    let _ = fs::remove_dir_all(&folder);
    let _ = fs::remove_dir_all(&saves);
}
