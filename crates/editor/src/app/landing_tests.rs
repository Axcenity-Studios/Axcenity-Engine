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

/// What `id` takes up: its own box and the boxes of the parts in it.
fn boxes(world: &World, id: InstanceId) -> Vec<crate::snapping::Obb> {
    let mut ids = world.descendants(id);
    ids.push(id);
    ids.into_iter()
        .filter_map(|id| {
            let part = world.get(id)?;
            // What nothing can find (a character's clothes) its bones place.
            if part.property("CanQuery").and_then(Value::as_bool) == Some(false) {
                return None;
            }
            crate::gizmo::Pose::of(part).map(crate::snapping::Obb::of)
        })
        .collect()
}

/// The first-game walk (2026-12-30): with the enemy selected, search
/// "lava" + Enter put the Damage Zone inside the enemy. A piece of play
/// never goes inside a selected Model, and no part goes inside a
/// character; a Folder still takes them, and a plain Model a part.
#[test]
fn pieces_of_play_never_go_inside_the_selected_enemy() {
    let mut app = new_project("inside");
    app.insert(Insertable::EnemyFighter, None);
    let enemy = app.selected.unwrap();
    for what in [
        Insertable::DamageZone,
        Insertable::Coin,
        Insertable::Checkpoint,
        Insertable::Part(PartType::Block),
    ] {
        app.selected = Some(enemy);
        app.act(Action::Insert {
            what,
            near: Some(enemy),
        });
        let new = app.selected.unwrap();
        assert_ne!(new, enemy, "{what:?} made");
        assert_eq!(
            app.world.get(new).unwrap().parent(),
            Some(app.world.workspace()),
            "{what:?} stands in the world"
        );
    }
    app.insert(Insertable::Folder, None);
    let folder = app.selected.unwrap();
    app.act(Action::Insert {
        what: Insertable::Coin,
        near: Some(folder),
    });
    let coin = app.selected.unwrap();
    assert_eq!(app.world.get(coin).unwrap().parent(), Some(folder));
}

/// The first-game walk (2026-12-30): the first coin sat half inside the
/// template's block, the enemy stood in the row of coins and the lava
/// lay under them. Each new piece stands clear of what's already there.
#[test]
fn new_pieces_of_play_stand_clear_of_each_other() {
    let mut app = new_project("clear");
    let ground = app
        .world
        .descendants(app.world.workspace())
        .into_iter()
        .filter(|&id| {
            app.world
                .get(id)
                .and_then(|part| part.property("Size")?.as_vector3())
                .is_some_and(|size| size.x >= 32.0 && size.z >= 32.0)
        })
        .collect::<Vec<_>>();
    let mut placed: Vec<InstanceId> = Vec::new();
    let mut put = |app: &mut EditorApp, what: Insertable, near: Option<InstanceId>| {
        app.act(Action::Insert { what, near });
        let new = app.selected.unwrap();
        let workspace = app.world.get(app.world.workspace()).unwrap();
        let others: Vec<_> = workspace
            .children()
            .to_vec()
            .into_iter()
            .filter(|id| *id != new && !ground.contains(id))
            .flat_map(|id| boxes(&app.world, id))
            .collect();
        for mine in boxes(&app.world, new) {
            assert!(
                !others
                    .iter()
                    .any(|other| crate::snapping::overlap(&mine, other, -0.01)),
                "{what:?} at {:?} is in something: {:?}",
                mine.center,
                others
                    .iter()
                    .filter(|other| crate::snapping::overlap(&mine, other, -0.01))
                    .collect::<Vec<_>>()
            );
        }
        placed.push(new);
        new
    };
    let mut coin = put(&mut app, Insertable::Coin, None);
    for _ in 0..4 {
        app.selected = Some(coin);
        coin = put(&mut app, Insertable::Coin, None);
    }
    // As a beginner does it: each with the last thing still selected.
    put(&mut app, Insertable::EnemyFighter, None);
    put(&mut app, Insertable::DamageZone, None);
    assert_eq!(placed.len(), 7);
}

/// The first-game walk (2026-12-30): with two players in Play, both stood
/// in one spot on a new project's SpawnPoint and the status bar said "The
/// server moved your character back. (Player2)" dozens of times.
#[test]
fn two_players_in_play_start_apart_and_are_never_moved_back() {
    let mut app = new_project("two-players");
    app.play_settings.clients = 2;
    app.play();
    assert!(app.playing());
    for _ in 0..240 {
        app.play_frame(1.0 / 60.0, &[], None, None);
    }
    let play = app.play.as_ref().unwrap();
    let world = play.server().world();
    let feet: Vec<Vector3> = ["Player", "Player2"]
        .iter()
        .map(|name| {
            let character = world
                .find_first_child(world.workspace(), name)
                .unwrap_or_else(|| panic!("{name}'s character"));
            let root = world
                .find_first_child(character, "HumanoidRootPart")
                .unwrap();
            world
                .get(root)
                .unwrap()
                .property("Position")
                .and_then(Value::as_vector3)
                .unwrap()
        })
        .collect();
    let apart = (feet[0].x - feet[1].x).hypot(feet[0].z - feet[1].z);
    let moved_back = app
        .output
        .lines()
        .iter()
        .filter(|line| line.text.contains("moved your character back"))
        .count();
    assert!(
        apart >= 2.9 && moved_back == 0,
        "{feet:?} are {apart} apart; moved back {moved_back} times"
    );
    app.stop();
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

/// The first-game walk (2026-12-30): game-screens.css opened in a tab with
/// the first coin, and health-bar.css with the first hurt. The files are
/// made, but no code tab opens that nobody asked for.
#[test]
fn the_game_pieces_stylesheets_open_no_tabs() {
    let mut app = new_project("no-css-tabs");
    for what in [
        Insertable::Coin,
        Insertable::DamageZone,
        Insertable::TitleScreen,
    ] {
        app.selected = None;
        app.act(Action::Insert { what, near: None });
    }
    let folder = app.project.as_ref().unwrap().folder.clone();
    for file in ["game-screens.css", "health-bar.css"] {
        assert!(folder.join(file).is_file(), "{file} is made");
    }
    let open: Vec<&str> = app.tabs.iter().map(|tab| tab.path.as_str()).collect();
    assert!(open.is_empty(), "{open:?}");
}
