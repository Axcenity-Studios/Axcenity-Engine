//! Where a new piece lands in a project made by File > New Project.

use super::*;

/// A new Ground-template project open in the editor.
fn new_project(test: &str) -> EditorApp {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-landing-{test}-{}",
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
    EditorApp::new(Some(&folder))
}

/// The new project's spawn pad: its middle and half its size.
fn pad(app: &EditorApp) -> (Vector3, Vector3) {
    let id = app
        .world
        .find_first_child(app.world.workspace(), "SpawnPoint")
        .unwrap();
    let pad = app.world.get(id).unwrap();
    let vector = |name| pad.property(name).and_then(Value::as_vector3).unwrap();
    let size = vector("Size");
    (
        vector("Position"),
        Vector3::new(size.x / 2.0, size.y / 2.0, size.z / 2.0),
    )
}

/// Whether a box with its middle at `at` and size `size` is over the pad.
fn over(pad: (Vector3, Vector3), at: Vector3, size: Vector3) -> bool {
    let (middle, half) = pad;
    (at.x - middle.x).abs() < half.x + size.x / 2.0
        && (at.z - middle.z).abs() < half.z + size.z / 2.0
}

#[test]
fn new_pieces_step_off_the_spawn_pad_onto_the_ground() {
    // The camera starts aimed at the pad in the middle of a new project.
    for what in [
        Insertable::SpawnLocation,
        Insertable::DamageZone,
        Insertable::Part(PartType::Block),
    ] {
        let mut app = new_project("pieces");
        let pad = pad(&app);
        app.insert(what, None);
        let part = app.world.get(app.selected.unwrap()).unwrap();
        let vector = |name| part.property(name).and_then(Value::as_vector3).unwrap();
        let (at, size) = (vector("Position"), vector("Size"));
        assert!(!over(pad, at, size), "{what:?} at {at:?} is on the pad");
        // A Damage Zone leaves room to step off the pad first (one touching
        // it hurt a player stepping off).
        if what == Insertable::DamageZone {
            let room = 2.0 * crate::spawning::BESIDE_ROOM - 0.01;
            let roomy = Vector3::new(size.x + room, size.y, size.z + room);
            assert!(!over(pad, at, roomy), "{what:?} at {at:?} touches the pad");
        }
        // On the ground plate (its top is at 0), close by.
        assert!((at.y - size.y / 2.0).abs() < 1e-3, "{what:?} at {at:?}");
        assert!(at.x.abs() < 20.0 && at.z.abs() < 20.0, "{what:?} at {at:?}");
    }
}

#[test]
fn a_new_enemy_stands_beside_the_spawn_pad_not_on_it() {
    let mut app = new_project("enemy");
    let pad = pad(&app);
    app.insert(Insertable::EnemyFighter, None);
    let feet = app.character_position();
    let feet = Vector3::new(feet.x, feet.y, feet.z);
    assert!(!over(pad, feet, Vector3::new(2.0, 0.0, 2.0)), "{feet:?}");
    assert!(feet.y.abs() < 1e-3, "on the ground: {feet:?}");
}

#[test]
fn a_block_from_the_menus_stays_put_but_one_in_a_model_moves_with_it() {
    let mut app = new_project("anchored");
    app.insert(Insertable::Part(PartType::Block), None);
    let block = app.selected.unwrap();
    let anchored = |app: &EditorApp, id| app.world.get(id).unwrap().property("Anchored").cloned();
    assert_eq!(anchored(&app, block), Some(Value::Bool(true)));
    app.insert(Insertable::Model, None);
    let model = app.selected.unwrap();
    app.insert(Insertable::Part(PartType::Block), Some(model));
    let inside = app.selected.unwrap();
    assert_eq!(app.world.get(inside).unwrap().parent(), Some(model));
    assert_eq!(anchored(&app, inside), Some(Value::Bool(false)));
}

#[test]
fn in_play_the_viewport_bar_has_a_strip_of_its_own() {
    let mut app = new_project("bar");
    assert_eq!(
        app.play_bar_strip(1200.0),
        0.0,
        "over the scene while editing"
    );
    app.play();
    assert!(app.play_bar_strip(1200.0) > 0.0, "above the game in Play");
    app.stop();
    assert_eq!(app.play_bar_strip(1200.0), 0.0);
}

/// The worn items of the AvatarLook kept in `character`'s Avatar.
fn worn(world: &World, character: InstanceId) -> Vec<axcenity_avatar::WornItem> {
    let avatar = world.find_first_child(character, "Avatar").unwrap();
    let look = world
        .find_first_child(avatar, axcenity_project::KEPT_DESCRIPTION)
        .unwrap();
    let data = world
        .get(look)
        .unwrap()
        .property("Data")
        .and_then(Value::as_str)
        .unwrap();
    axcenity_avatar::Description::from_json(data).unwrap().items
}

fn wears(items: &[axcenity_avatar::WornItem], id: &str) -> bool {
    items.iter().any(|item| item.id == id)
}

/// On a team, a player looks like their team: no shirt of their own.
#[test]
fn players_on_a_team_keep_their_look() {
    use axcenity_avatar::looks::{DEFAULT_TOP, PLAIN_TOP};
    let mut app = new_project("team-looks");
    app.act(Action::Insert {
        what: Insertable::Team,
        near: None,
    });
    app.play_settings.clients = 2;
    app.play();
    for _ in 0..120 {
        app.play_frame(1.0 / 60.0, &[], None, None);
    }
    let world = app.play.as_ref().unwrap().server().world();
    let player2 = world.find_first_child(world.players(), "Player2").unwrap();
    assert!(
        matches!(
            world.get(player2).unwrap().property("Team"),
            Some(Value::Instance(Some(_)))
        ),
        "on the team"
    );
    let character = world
        .find_first_child(world.workspace(), "Player2")
        .unwrap();
    let items = worn(world, character);
    assert!(
        wears(&items, DEFAULT_TOP) && !wears(&items, PLAIN_TOP),
        "{items:?}"
    );
    app.stop();
}

/// The first-game walk (2026-12-30): both players and the enemy were the
/// same man in the same navy shirt. The enemy wears red, each player
/// after the first a colour of their own, and the first the navy shirt.
#[test]
fn the_enemy_and_each_player_after_the_first_wear_their_own_colour() {
    use axcenity_avatar::looks::{DEFAULT_TOP, PLAIN_TOP};
    let mut app = new_project("looks");
    app.act(Action::Insert {
        what: Insertable::EnemyFighter,
        near: None,
    });
    let enemy = app.selected.unwrap();
    let items = worn(&app.world, enemy);
    assert!(
        wears(&items, PLAIN_TOP) && !wears(&items, DEFAULT_TOP),
        "{items:?}"
    );
    app.selected = None;
    app.act(Action::Insert {
        what: Insertable::Character,
        near: None,
    });
    let character = app.selected.unwrap();
    assert!(wears(&worn(&app.world, character), DEFAULT_TOP));
    app.undo();

    app.play_settings.clients = 2;
    app.play();
    for _ in 0..120 {
        app.play_frame(1.0 / 60.0, &[], None, None);
    }
    let play = app.play.as_ref().unwrap();
    for world in [play.server().world(), play.device(1).unwrap().world()] {
        let of = |name: &str| {
            let character = world
                .find_first_child(world.workspace(), name)
                .unwrap_or_else(|| panic!("{name}'s character"));
            worn(world, character)
        };
        assert!(wears(&of("Player"), DEFAULT_TOP));
        let second = of("Player2");
        assert!(
            wears(&second, PLAIN_TOP) && !wears(&second, DEFAULT_TOP),
            "{second:?}"
        );
        // And it's shown: the plain shirt is a part of the body.
        let player2 = world
            .find_first_child(world.workspace(), "Player2")
            .unwrap();
        assert!(
            world.descendants(player2).into_iter().any(|id| world
                .get(id)
                .is_some_and(|part| part.name() == "CrudeMaleShirt")),
            "Player2 wears the plain shirt"
        );
    }
    app.stop();
}
