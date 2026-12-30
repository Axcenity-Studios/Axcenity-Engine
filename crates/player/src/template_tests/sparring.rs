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

/// Moves `them` to stand `gap` units in front of `me`, the way it faces.
fn stand_in_front(world: &mut World, me: InstanceId, them: InstanceId, gap: f32) {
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
            mine.x + ahead.x * gap - theirs.x,
            mine.y - theirs.y,
            mine.z + ahead.z * gap - theirs.z,
        ),
    );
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
    stand_in_front(&mut app.sim.world, me, them, 3.5);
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

/// What `character` wears now: the `Data` of each look (HumanoidDescription)
/// inside it.
fn worn(world: &World, character: InstanceId) -> String {
    world
        .descendants(character)
        .into_iter()
        .filter_map(|id| world.get(id))
        .filter(|held| held.class() == ClassName::HumanoidDescription)
        .filter_map(|look| look.property("Data").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The two fighters wear the World's two looks (a blue T-shirt for the
/// player, red for the opponent), and the controls on the HUD fade once
/// the player has thrown a few blows.
#[test]
fn the_fighters_wear_their_corners_colours_and_the_controls_fade() {
    let folder = built_game(COMBAT, "combat-looks");
    let saves = temp("combat-looks", "saves");
    let (mut app, _) = App::open_game(&folder, &saves, 1.0, Start::Alone);
    let mut problems = Vec::new();
    for _ in 0..30 {
        problems.extend(app.game_frame(&[], MoveInput::default()));
    }
    let world = &app.sim.world;
    let me = character_of(world, player(world, "Player")).expect("the player spawned");
    let them = opponent(world).expect("an opponent stepped in");
    let (mine, theirs) = (worn(world, me), worn(world, them));
    for (look, tint) in [(&mine, "#4f86ff"), (&theirs, "#ff3b30")] {
        assert!(
            look.contains("makehuman/male-casualsuit06-tshirt") && look.contains(tint),
            "{look}"
        );
    }
    let controls = at_path(world, world.workspace(), "Hud.Controls");
    let shown = |world: &World, name: &str| {
        world
            .get(controls)
            .unwrap()
            .property(name)
            .and_then(Value::as_number)
            .unwrap()
    };
    // The panel as it's drawn: its widest dark rectangle's alpha (a
    // style's background-color once kept it dark through the fade).
    let panel = |app: &App| {
        axcenity_ui::build_ui_draw_data(&app.sim.world, VIEW.0, VIEW.1, &app.stylesheets)
            .iter()
            .filter_map(|item| match item {
                axcenity_render::UiDrawItem::Rectangle(r) if r.size[0] > 900.0 => Some(r.color[3]),
                _ => None,
            })
            .fold(0.0_f32, f32::max)
    };
    assert_eq!(shown(world, "TextTransparency"), 0.0);
    assert!(panel(&app) > 0.7, "the panel is drawn dark");
    // A jab, cross and hook (each blow of the combo counts), then the
    // fade (1.5 s). Two blows in, it's still shown.
    let presses = [0, 18, 39];
    for frame in 0..(39 + 120) {
        let events = if presses.contains(&frame) {
            vec![click(true)]
        } else if presses.contains(&(frame - 1)) {
            vec![click(false)]
        } else {
            Vec::new()
        };
        problems.extend(app.game_frame(&events, MoveInput::default()));
        if frame == 30 {
            assert_eq!(shown(&app.sim.world, "TextTransparency"), 0.0);
        }
    }
    let world = &app.sim.world;
    assert_eq!(shown(world, "TextTransparency"), 1.0);
    assert_eq!(shown(world, "BackgroundTransparency"), 1.0);
    assert!(panel(&app) < 0.01, "the panel faded with its text");
    assert!(problems.is_empty(), "{problems:#?}");
    let _ = fs::remove_dir_all(&folder);
    let _ = fs::remove_dir_all(&saves);
}

/// Draws the sample as a player sees it, for checking its HUD and the
/// fight by eye: the round's start, a blow landing on the player, the
/// player's guard taking one, and the knockout with the score, each from
/// the game's own camera and the fights from the side too, at 1280 ×
/// 720. The pictures go to `AXCENITY_SHOTS` (default
/// `target/combat-sample-shots`):
/// `cargo test -p axcenity-player write_combat_sample_shots -- --ignored`.
#[test]
#[ignore = "draws the sample's pictures; run by hand after changing its look"]
fn write_combat_sample_shots() {
    use axcenity_render::{Camera, GraphicsSettings, Quality, TextureRenderer};
    let (device, queue) = super::super::tests::test_gpu().expect("a GPU to draw with");
    let out = std::env::var_os("AXCENITY_SHOTS").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/combat-sample-shots"),
        PathBuf::from,
    );
    fs::create_dir_all(&out).unwrap();
    let folder = built_game(COMBAT, "combat-shots");
    let saves = temp("combat-shots", "saves");
    let (mut app, _) = App::open_game(&folder, &saves, 1.0, Start::Alone);
    let mut renderer = TextureRenderer::new(&device, &queue, VIEW.0, VIEW.1);
    // Needs a real GPU: the cloud's software one was still on the first
    // picture after 8 minutes and 9 GB (2026-12-29).
    renderer.set_graphics(&GraphicsSettings::preset(Quality::Medium));
    let mut terrain = axcenity_scene::TerrainCache::new();
    let mut shoot = |app: &App, name: &str, side: bool| {
        let camera = if side {
            let world = &app.sim.world;
            let me = character_of(world, player(world, "Player")).unwrap();
            let them = opponent(world).unwrap();
            let (a, b) = (character_at(world, me), character_at(world, them));
            let middle =
                axcenity_render::glam::Vec3::new((a.x + b.x) / 2.0, 2.6, (a.z + b.z) / 2.0);
            Camera {
                position: middle + axcenity_render::glam::Vec3::new(11.0, 1.6, 1.5),
                look_at: middle,
                fov_y_degrees: 40.0,
            }
        } else {
            // The game's camera, unless it's pulled in against the player
            // (it backs off from what's behind them, a fallen opponent
            // included): then from over the player's shoulder.
            let shown = app.shown_camera();
            let world = &app.sim.world;
            let me = character_of(world, player(world, "Player")).unwrap();
            let a = character_at(world, me);
            let a = axcenity_render::glam::Vec3::new(a.x, a.y, a.z);
            match opponent(world) {
                Some(them) if shown.position.distance(a) < 3.0 => {
                    let b = character_at(world, them);
                    let b = axcenity_render::glam::Vec3::new(b.x, a.y, b.z);
                    let toward = (b - a).normalize_or_zero();
                    Camera {
                        position: a - toward * 6.0 + axcenity_render::glam::Vec3::Y * 2.5,
                        look_at: (a + b) / 2.0 - axcenity_render::glam::Vec3::Y,
                        fov_y_degrees: shown.fov_y_degrees,
                    }
                }
                _ => shown,
            }
        };
        let (list, _) = axcenity_scene::build_draw_list_with_ui_interaction(
            &app.sim.world,
            &app.sim.assets,
            camera,
            VIEW,
            &app.stylesheets,
            axcenity_scene::UiFrame {
                interaction: &mut Default::default(),
                input: Default::default(),
                seconds: 0.0,
                seen_from: None,
            },
            app.sim.animators.poses(),
            &mut terrain,
        );
        renderer.render(&list).unwrap();
        super::super::tests::write_png(
            &out.join(format!("{name}.png")),
            &renderer.read_pixels(),
            VIEW,
        );
        eprintln!("wrote {name}.png");
    };
    let frame = |app: &mut App, events: &[InputEvent]| {
        let problems = app.game_frame(events, MoveInput::default());
        assert!(problems.is_empty(), "{problems:#?}");
    };
    // The round's start: the opponent on its way over.
    for _ in 0..80 {
        frame(&mut app, &[]);
    }
    shoot(&app, "1-round-start", false);
    // A blow landing on the player.
    let me = {
        let world = &app.sim.world;
        character_of(world, player(world, "Player")).unwrap()
    };
    let full = health(&app.sim.world, me);
    for _ in 0..900 {
        frame(&mut app, &[]);
        if health(&app.sim.world, me) < full {
            break;
        }
    }
    shoot(&app, "2-hit", false);
    shoot(&app, "2-hit-side", true);
    // The player's guard up (F held) as the opponent swings: once its
    // blow is over and the player is back up (a Charge knocks down).
    let theirs = |app: &App| {
        let world = &app.sim.world;
        let fighter = world
            .find_first_child(opponent(world).unwrap(), "Fighter")
            .unwrap();
        world
            .get(fighter)
            .unwrap()
            .property("State")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    for _ in 0..900 {
        frame(&mut app, &[]);
        if theirs(&app) != "Attacking" {
            break;
        }
    }
    for _ in 0..150 {
        frame(&mut app, &[]);
    }
    // Held past the parry window, then the next blow it meets.
    frame(&mut app, &[key(KeyCode::F, true)]);
    for _ in 0..60 {
        frame(&mut app, &[]);
    }
    let mut was = theirs(&app);
    let mut guarded = false;
    for _ in 0..900 {
        frame(&mut app, &[]);
        let now = theirs(&app);
        let started = now == "Attacking" && was != "Attacking";
        was = now;
        if started {
            for _ in 0..6 {
                frame(&mut app, &[]);
            }
            guarded = true;
            break;
        }
    }
    assert!(guarded, "the opponent swung at the guard");
    shoot(&app, "3-guard", false);
    shoot(&app, "3-guard-side", true);
    frame(&mut app, &[key(KeyCode::F, false)]);
    // The knockout: brought to its last point and held still in front of
    // the player (as the sparring test does), a jab, and the score.
    let them = opponent(&app.sim.world).unwrap();
    {
        let world = &mut app.sim.world;
        let their_health = world.find_first_child(them, "Health").unwrap();
        world
            .set_property(their_health, "Health", Value::Number(1.0))
            .unwrap();
        let fighter = world.find_first_child(them, "Fighter").unwrap();
        world
            .set_property(fighter, "Enabled", Value::Bool(false))
            .unwrap();
    }
    for _ in 0..90 {
        frame(&mut app, &[]);
    }
    stand_in_front(&mut app.sim.world, me, them, 3.5);
    for frame_number in 0..900 {
        let events = match frame_number % 30 {
            0 => vec![click(true)],
            1 => vec![click(false)],
            _ => Vec::new(),
        };
        frame(&mut app, &events);
        if number_attribute(&app.sim.world, "Won") == 1.0 {
            break;
        }
    }
    assert_eq!(number_attribute(&app.sim.world, "Won"), 1.0, "knocked out");
    for _ in 0..50 {
        frame(&mut app, &[]);
    }
    shoot(&app, "4-knockout", false);
    shoot(&app, "4-knockout-side", true);
    let _ = fs::remove_dir_all(&folder);
    let _ = fs::remove_dir_all(&saves);
}

mod clip;
mod computer;
mod footwork;
mod strips;
