//! A first week of making a game without writing code, walked in the
//! drawn editor (coordinator 2026-12-30: the first jobs place things and
//! hardly touch making a game): a door that opens as you walk up, ten
//! coins and their count, a place to start again after a fall, background
//! music, a computer opponent to fight, a title with a Start button, day
//! into night, sharing a build, a moving platform and a floor that hurts.
//! Each walks what a beginner would try (the mode the job sounds like, then
//! the search), as far as it goes, and says where it stops.
//!
//! `AXCENITY_WALK=<folder> cargo test -p axcenity-editor --bin axcenity-editor game_jobs_survey -- --ignored --test-threads 1`

use super::*;
use axcenity_render::glam::Vec3;

/// Every text drawn now inside `band`, top to bottom (what a menu or the
/// search offers).
fn texts_in(walk: &Walk, band: egui::Rect) -> Vec<String> {
    let mut texts: Vec<(f32, f32, String)> = walk
        .recorder
        .texts()
        .iter()
        .filter(|t| band.contains(t.rect.center()))
        .map(|t| {
            let plain: String = t
                .text
                .chars()
                .filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c))
                .collect();
            (t.rect.top(), t.rect.left(), plain.trim().to_owned())
        })
        .filter(|(_, _, t)| !t.is_empty())
        .collect();
    texts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    texts.dedup_by(|a, b| a.2 == b.2);
    texts.into_iter().map(|(_, _, t)| t).collect()
}

/// The middle of the window under the title bar, where the search's
/// results and most menus open.
fn middle() -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(380.0, 30.0), egui::pos2(1540.0, 900.0))
}

/// The Properties panel's texts now.
fn properties(walk: &Walk) -> Vec<String> {
    match rect_of(walk.app, Pane::Properties) {
        Some(rect) => texts_in(walk, rect),
        None => Vec::new(),
    }
}

/// The Scene view's texts now (what the game shows during Play).
fn scene_texts(walk: &Walk) -> Vec<String> {
    match rect_of(walk.app, Pane::Scene) {
        Some(rect) => texts_in(walk, rect),
        None => Vec::new(),
    }
}

/// The game's world during Play.
fn game(app: &EditorApp) -> Option<&World> {
    app.play.as_ref().map(|play| play.world())
}

/// The first player's character in the game's world.
fn character(app: &EditorApp) -> Option<InstanceId> {
    let world = game(app)?;
    let player = world.get(world.players())?.children().first().copied()?;
    world.get(player)?.property("Character")?.as_instance()
}

/// Where a model's root part (else its first part) is.
fn root_of(world: &World, model: InstanceId) -> Option<Vec3> {
    let root = world
        .find_first_child(model, "HumanoidRootPart")
        .or_else(|| {
            world.descendants(model).into_iter().find(|&d| {
                world
                    .get(d)
                    .is_some_and(|i| i.property("Position").is_some())
            })
        })?;
    let at = world.get(root)?.property("Position")?.as_vector3()?;
    Some(Vec3::new(at.x, at.y, at.z))
}

/// Carries the player's character so its root stands at `to` (standing in
/// for walking there: the walk can't steer).
fn carry(app: &mut EditorApp, to: Vec3) {
    let Some(model) = character(app) else {
        return;
    };
    let Some(play) = app.play.as_mut() else {
        return;
    };
    let world = play.world_mut();
    let Some(from) = root_of(world, model) else {
        return;
    };
    let by = to - from;
    for id in world.descendants(model) {
        let Some(at) = world
            .get(id)
            .and_then(|i| i.property("Position"))
            .and_then(Value::as_vector3)
        else {
            continue;
        };
        let moved = Vector3::new(at.x + by.x, at.y + by.y, at.z + by.z);
        let _ = world.set_property(id, "Position", Value::Vector3(moved));
    }
}

/// The Health of `model`'s Health, if it has one.
fn health_of(world: &World, model: InstanceId) -> Option<f64> {
    let health = world
        .descendants(model)
        .into_iter()
        .find(|&d| world.get(d).is_some_and(|i| i.class() == ClassName::Health))?;
    world.get(health)?.property("Health")?.as_number()
}

/// Presses Play and lets the game start.
fn play(walk: &mut Walk) -> bool {
    walk.click_text(tr("Play"), top());
    walk.idle(20);
    walk.app.playing()
}

/// The ten jobs, each in a new project (File > New Project, Ground), as far as each
/// goes; where one can't go on, its result says so.
#[test]
#[ignore]
fn game_jobs_walk() {
    let Some(dir) = std::env::var_os("AXCENITY_WALK").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("AXCENITY_WALK_ONLY").ok();
    let wanted = |job: &str| {
        only.as_deref()
            .is_none_or(|o| o.split(',').any(|j| j == job))
    };
    let low = || axcenity_render::GraphicsSettings::preset(axcenity_render::Quality::Low);
    // What File > New Project makes: the Ground template, its game menu
    // kit and all.
    let open = |job: &str| {
        let parent = std::env::temp_dir().join(format!("axcenity-game-walk-{job}"));
        let _ = std::fs::remove_dir_all(&parent);
        std::fs::create_dir_all(&parent).unwrap();
        let folder = axcenity_project::create_project_from(
            &parent,
            "My Game",
            axcenity_project::Template::Ground,
        )
        .unwrap();
        let mut app = EditorApp::new(Some(&folder));
        app.graphics = low();
        app
    };

    if wanted("g1-door") {
        // A door that opens as you walk up to it: a house's front door.
        let mut app = open("g1-door");
        let mut walk = Walk::new(&mut app, &dir, "g1-door");
        walk.click_text("Ctrl+K", top());
        walk.type_text("door");
        walk.shoot("search door");
        let offered = texts_in(&walk, middle());
        walk.key(egui::Key::Escape, "Escape");
        walk.click_text(tr("Quick Building"), top());
        walk.click_text(tr("Brick Cottage"), None);
        walk.idle(10);
        walk.shoot("house");
        let doors: Vec<InstanceId> = walk
            .app
            .world
            .all_of(ClassName::PlanOpening)
            .filter(|&d| {
                walk.app
                    .world
                    .get(d)
                    .and_then(|i| i.property("Interactive"))
                    .and_then(Value::as_bool)
                    == Some(true)
            })
            .collect();
        let played = play(&mut walk);
        // The prompt of the first door the game made.
        let prompt = game(walk.app).and_then(|world| {
            world
                .all_of(ClassName::ProximityPrompt)
                .find(|&p| world.get(p).is_some_and(|i| i.name() == "DoorPrompt"))
                .and_then(|p| world.get(p)?.parent())
                .and_then(|part| world.get(part)?.property("Position")?.as_vector3())
        });
        let mut opened = None;
        let mut shown_near = Vec::new();
        if let Some(at) = prompt {
            let eye = walk.app.viewport.camera_view().0;
            let out = Vec3::new(eye.x - at.x, 0.0, eye.z - at.z).normalize_or_zero() * 4.0;
            carry(walk.app, Vec3::new(at.x, at.y, at.z) + out + Vec3::Y * 3.0);
            walk.idle(15);
            walk.shoot("walked up to the door");
            shown_near = scene_texts(&walk);
            walk.idle(20);
            walk.shoot("waited by the door");
            let open_now = |app: &EditorApp| {
                game(app).map(|world| {
                    world
                        .all_of(ClassName::PlanOpening)
                        .filter(|&d| {
                            world
                                .get(d)
                                .and_then(|i| i.property("IsOpen"))
                                .and_then(Value::as_bool)
                                == Some(true)
                        })
                        .count()
                })
            };
            let by_walking = open_now(walk.app);
            walk.key(egui::Key::E, "E");
            walk.idle(20);
            walk.shoot("pressed E");
            opened = Some(
                serde_json::json!({"open by walking up": by_walking, "open after E": open_now(walk.app)}),
            );
        }
        let result = serde_json::json!({
            "search offers": offered,
            "interactive doors": doors.len(),
            "played": played,
            "door prompt found": prompt.is_some(),
            "shown near the door": shown_near,
            "opened": opened,
        });
        walk.finish(result);
    }
    if wanted("g2-coins") {
        // Ten coins to collect, and the count on screen.
        let mut app = open("g2-coins");
        let mut walk = Walk::new(&mut app, &dir, "g2-coins");
        let mut offered = serde_json::Map::new();
        for word in ["coin", "collect", "pick up", "pickup", "counter", "score"] {
            walk.click_text("Ctrl+K", top());
            walk.type_text(word);
            walk.shoot(&format!("search {word}"));
            offered.insert(
                word.to_owned(),
                serde_json::json!(texts_in(&walk, middle())),
            );
            walk.key(egui::Key::Escape, "Escape");
        }
        walk.click_text(tr("Characters"), rail());
        walk.click_text(tr("Character"), top());
        walk.idle(3);
        walk.shoot("character menu");
        let menu = texts_in(&walk, below_ribbon().unwrap());
        walk.click_text(tr("Item Container"), None);
        walk.idle(5);
        walk.shoot("item container");
        let result = serde_json::json!({
            "search offers": offered,
            "character menu": menu,
            "item container properties": properties(&walk),
        });
        walk.finish(result);
    }
    if wanted("g3-respawn") {
        // A place the player starts again after falling off.
        let mut app = open("g3-respawn");
        let mut walk = Walk::new(&mut app, &dir, "g3-respawn");
        walk.click_text(tr("Characters"), rail());
        walk.click_text(tr("Spawn"), top());
        walk.idle(3);
        walk.shoot("spawn menu");
        let menu = texts_in(&walk, below_ribbon().unwrap());
        walk.click_text(tr("Spawn"), below_ribbon());
        walk.idle(5);
        walk.shoot("spawn placed");
        let pad = walk.app.world.all_of(ClassName::SpawnLocation).next();
        let pad_at = pad.and_then(|p| position_of(walk.app, p));
        let props = properties(&walk);
        let played = play(&mut walk);
        let first = character(walk.app);
        let start = first.and_then(|c| game(walk.app).and_then(|w| root_of(w, c)));
        walk.shoot("playing");
        let mut respawned = None;
        if first.is_some() {
            let at = start.unwrap_or(Vec3::ZERO);
            carry(walk.app, Vec3::new(at.x, -700.0, at.z));
            let clock = std::time::Instant::now();
            for _ in 0..40 {
                walk.idle(5);
                let now = character(walk.app);
                if now.is_some() && now != first {
                    let back = game(walk.app).and_then(|w| root_of(w, now?));
                    respawned = Some(serde_json::json!({
                        "after seconds": clock.elapsed().as_secs_f32(),
                        "at": back.map(|v| [v.x, v.y, v.z]),
                    }));
                    break;
                }
            }
            walk.idle(10);
            walk.shoot("after the fall");
        }
        let result = serde_json::json!({
            "spawn menu": menu,
            "pad at": pad_at.map(|v| [v.x, v.y, v.z]),
            "pad properties": props,
            "played": played,
            "started at": start.map(|v| [v.x, v.y, v.z]),
            "respawned": respawned,
        });
        walk.finish(result);
    }
    if wanted("g4-music") {
        // Music that plays all through the game.
        let mut app = open("g4-music");
        let mut walk = Walk::new(&mut app, &dir, "g4-music");
        walk.click_text("Ctrl+K", top());
        walk.type_text("music");
        walk.shoot("search music");
        let offered = texts_in(&walk, middle());
        walk.key(egui::Key::Escape, "Escape");
        walk.click_text(tr("World"), rail());
        walk.click_text(tr("Sound"), top());
        walk.idle(3);
        walk.shoot("sound menu");
        let menu = texts_in(&walk, below_ribbon().unwrap());
        walk.key(egui::Key::Escape, "Escape");
        walk.click_text("Ctrl+K", top());
        walk.type_text("Insert Sound");
        walk.key(egui::Key::Enter, "Enter");
        walk.idle(5);
        walk.shoot("sound inserted");
        let sound = walk.app.world.all_of(ClassName::Sound).next();
        let props = properties(&walk);
        // Its sound: what the Sound Id box offers.
        let rows = rect_of(walk.app, Pane::Properties);
        walk.click_text(tr("None"), rows);
        walk.idle(5);
        walk.shoot("sound id");
        let picker = texts_in(
            &walk,
            egui::Rect::from_min_max(egui::pos2(380.0, 30.0), SIZE.to_pos2()),
        );
        walk.key(egui::Key::Escape, "Escape");
        let result = serde_json::json!({
            "search offers": offered,
            "sound menu": menu,
            "sound inserted": sound.is_some(),
            "sound properties": props,
            "sound id offers": picker,
        });
        walk.finish(result);
    }
    if wanted("g5-fight") {
        // A computer opponent to fight, and a win or a loss.
        let mut app = open("g5-fight");
        let mut walk = Walk::new(&mut app, &dir, "g5-fight");
        walk.click_text(tr("Characters"), rail());
        walk.click_text(tr("Character"), top());
        walk.idle(3);
        walk.click_text(tr("Enemy Fighter"), below_ribbon());
        walk.idle(8);
        walk.shoot("enemy placed");
        let props = properties(&walk);
        // It lands on the spawn pad: dragged 25 units off it.
        let placed = walk.app.selection.first().copied();
        let placed_at = placed.and_then(|e| root_of(&walk.app.world, e));
        if let Some(at) = placed_at {
            let from = walk.screen_of(at);
            let to = walk.world_point(at.x, at.z - 25.0);
            walk.drag(
                from,
                to,
                egui::Modifiers::NONE,
                "drag the enemy off the spawn",
            );
        }
        let moved_to = placed.and_then(|e| root_of(&walk.app.world, e));
        walk.idle(5);
        walk.shoot("enemy moved off the spawn");
        let played = play(&mut walk);
        let enemy = game(walk.app).and_then(|world| {
            world
                .all_of(ClassName::Fighter)
                .filter_map(|f| world.get(f)?.parent())
                .find(|&m| Some(m) != character(walk.app))
        });
        let mut health = Vec::new();
        for round in 0..8 {
            walk.idle(20);
            let (Some(world), Some(me)) = (game(walk.app), character(walk.app)) else {
                break;
            };
            health.push(serde_json::json!({
                "round": round,
                "mine": health_of(world, me),
                "enemy's": enemy.and_then(|e| health_of(world, e)),
                "enemy at": enemy.and_then(|e| root_of(world, e)).map(|v| [v.x, v.y, v.z]),
                "enemy is in the world": enemy.is_some_and(|e| world.get(e).is_some_and(|i| i.parent().is_some())),
                "me at": root_of(world, me).map(|v| [v.x, v.y, v.z]),
                "I have a Fighter": world.descendants(me).into_iter().any(|d| world.get(d).is_some_and(|i| i.class() == ClassName::Fighter)),
            }));
            if round == 2 {
                walk.shoot("fighting");
            }
        }
        // Left click attacks, when the player has a Fighter.
        let middle_of_scene = walk.scene_point(0.5, 0.5);
        for _ in 0..4 {
            walk.click(middle_of_scene, "left click (attack)");
        }
        walk.idle(30);
        walk.shoot("after a while");
        let result = serde_json::json!({
            "enemy properties": props,
            "enemy placed at": placed_at.map(|v| [v.x, v.y, v.z]),
            "enemy dragged to": moved_to.map(|v| [v.x, v.y, v.z]),
            "played": played,
            "enemy found": enemy.is_some(),
            "health": health,
            "shown": scene_texts(&walk),
        });
        walk.finish(result);
    }
    if wanted("g6-title") {
        // A title and a Start button before the game.
        let mut app = open("g6-title");
        let mut walk = Walk::new(&mut app, &dir, "g6-title");
        walk.click_text(tr("Interface"), rail());
        walk.shoot("interface");
        let ribbon = texts_in(&walk, top().unwrap());
        walk.click_text(tr("Game Menu"), top());
        walk.idle(8);
        walk.shoot("game menu");
        let props = properties(&walk);
        // What the Screen and Elements menus offer for a title screen.
        let mut menus = serde_json::Map::new();
        for menu in ["Screen", "Elements", "Controls"] {
            if walk.click_text(tr(menu), top()) {
                walk.idle(3);
                walk.shoot(&format!("{menu} menu"));
                menus.insert(
                    menu.to_owned(),
                    serde_json::json!(texts_in(
                        &walk,
                        egui::Rect::from_min_max(egui::pos2(0.0, 120.0), egui::pos2(700.0, 1050.0))
                    )),
                );
                walk.key(egui::Key::Escape, "Escape");
            }
        }
        let played = play(&mut walk);
        walk.shoot("playing");
        let shown = scene_texts(&walk);
        let mut started = None;
        for start in ["Start", "Play", "Start Game", "New Game"] {
            if shown.iter().any(|t| t == start) {
                let scene = rect_of(walk.app, Pane::Scene);
                walk.click_text(start, scene);
                walk.idle(10);
                walk.shoot("started");
                started = Some(scene_texts(&walk));
                break;
            }
        }
        let result = serde_json::json!({
            "interface ribbon": ribbon,
            "game menu properties": props,
            "menus": menus,
            "played": played,
            "shown at the start": shown,
            "after Start": started,
        });
        walk.finish(result);
    }
    if wanted("g7-night") {
        // The day turns into night while you play.
        let mut app = open("g7-night");
        let mut walk = Walk::new(&mut app, &dir, "g7-night");
        let before = properties(&walk);
        // Its switch, just right of its name.
        let label = walk.recorder.find_in(
            tr("Day and night cycle"),
            rect_of(walk.app, Pane::Properties),
        );
        if let Some(label) = label {
            walk.click(
                egui::pos2(label.right() + 16.0, label.center().y),
                "Day and night cycle switch",
            );
        }
        walk.idle(5);
        walk.shoot("cycle on");
        let after = properties(&walk);
        let clock = |app: &EditorApp| {
            game(app).and_then(|world| {
                let lighting = world.find_first_child(world.root(), "Lighting")?;
                world.get(lighting)?.property("ClockTime")?.as_number()
            })
        };
        let played = play(&mut walk);
        let started = clock(walk.app);
        let wall = std::time::Instant::now();
        walk.idle(120);
        let later = clock(walk.app);
        walk.shoot("a while later");
        let result = serde_json::json!({
            "properties before": before,
            "properties after": after,
            "played": played,
            "clock at start": started,
            "clock later": later,
            "seconds between": wall.elapsed().as_secs_f32(),
        });
        walk.finish(result);
    }
    if wanted("g8-share") {
        // A build to send a friend.
        let mut app = open("g8-share");
        let mut walk = Walk::new(&mut app, &dir, "g8-share");
        let mut offered = serde_json::Map::new();
        for word in ["share", "publish"] {
            walk.click_text("Ctrl+K", top());
            walk.type_text(word);
            walk.shoot(&format!("search {word}"));
            offered.insert(
                word.to_owned(),
                serde_json::json!(texts_in(&walk, middle())),
            );
            walk.key(egui::Key::Escape, "Escape");
        }
        walk.click_text(tr("File"), top());
        walk.idle(3);
        walk.click_text(tr("Build Game"), None);
        walk.idle(3);
        walk.shoot("build game menu");
        let menu = texts_in(
            &walk,
            egui::Rect::from_min_max(egui::pos2(0.0, 25.0), SIZE.to_pos2()),
        );
        walk.key(egui::Key::Escape, "Escape");
        walk.key(egui::Key::Escape, "Escape");
        walk.click_text("Ctrl+K", top());
        walk.type_text("Build Game for This OS");
        walk.key(egui::Key::Enter, "Enter");
        walk.idle(8);
        walk.shoot("build window");
        let result = serde_json::json!({
            "search offers": offered,
            "build menu": menu,
            "window": texts_in(&walk, egui::Rect::from_min_max(egui::pos2(80.0, 140.0), egui::pos2(1510.0, 1050.0))),
        });
        walk.finish(result);
    }
    if wanted("g9-platform") {
        // A platform that moves to and fro across a gap.
        let mut app = open("g9-platform");
        let mut walk = Walk::new(&mut app, &dir, "g9-platform");
        let mut offered = serde_json::Map::new();
        for word in ["moving platform", "platform", "follower", "path", "mover"] {
            walk.click_text("Ctrl+K", top());
            walk.type_text(word);
            walk.shoot(&format!("search {word}"));
            offered.insert(
                word.to_owned(),
                serde_json::json!(texts_in(&walk, middle())),
            );
            walk.key(egui::Key::Escape, "Escape");
        }
        walk.click_text(tr("World"), rail());
        walk.click_text(tr("Splines"), top());
        walk.idle(3);
        walk.shoot("splines menu");
        let splines = texts_in(&walk, below_ribbon().unwrap());
        walk.key(egui::Key::Escape, "Escape");
        // A block for the platform (new, so selected), and a Mechanism
        // in it.
        walk.click_text(tr("Build"), rail());
        walk.click_text(tr("Block"), top());
        walk.idle(5);
        let block = walk.app.selection.first().copied();
        // A path for it first.
        walk.click_text("Ctrl+K", top());
        walk.type_text("Insert Spline");
        walk.key(egui::Key::Enter, "Enter");
        walk.idle(5);
        walk.shoot("spline");
        let spline_props = properties(&walk);
        let spline_count = walk.app.world.all_of(ClassName::Spline).count();
        // Back to the block, and its follower.
        if let Some(at) = block.and_then(|b| position_of(walk.app, b)) {
            let on = walk.screen_of(at);
            walk.click(on, "the block");
        }
        walk.click_text("Ctrl+K", top());
        walk.type_text("Spline Follower");
        walk.key(egui::Key::Enter, "Enter");
        walk.idle(5);
        walk.shoot("spline follower");
        let follower = properties(&walk);
        // Its Spline box: open it and pick the spline.
        let rows = rect_of(walk.app, Pane::Properties);
        let label = walk.recorder.find_in("Spline", rows);
        let mut picked = Vec::new();
        if let (Some(label), Some(rows)) = (label, rows) {
            walk.click(
                egui::pos2(rows.right() - 80.0, label.center().y),
                "Spline box",
            );
            walk.idle(3);
            walk.shoot("spline box open");
            picked = texts_in(
                &walk,
                egui::Rect::from_min_max(egui::pos2(rows.left(), label.bottom()), SIZE.to_pos2()),
            );
            let option = walk
                .recorder
                .texts()
                .iter()
                .filter(|t| {
                    t.rect.top() > label.bottom()
                        && t.text.trim().starts_with("Spline")
                        && t.text.trim() != "Spline Follower"
                })
                .map(|t| t.rect.center())
                .min_by(|a, b| a.y.total_cmp(&b.y));
            if let Some(option) = option {
                walk.click(option, "the spline");
            }
        }
        let set_to = walk
            .app
            .world
            .all_of(ClassName::SplineFollower)
            .next()
            .and_then(|f| walk.app.world.get(f)?.property("Spline").cloned())
            .map(|v| format!("{v:?}"));
        let block_at = |app: &EditorApp| {
            let world = game(app)?;
            let at = world.get(block?)?.property("Position")?.as_vector3()?;
            Some([at.x, at.y, at.z])
        };
        let anchored = |app: &EditorApp| app.world.get(block?)?.property("Anchored")?.as_bool();
        let was_anchored = anchored(walk.app);
        let mut runs = Vec::new();
        for run in 0..2 {
            let played = play(&mut walk);
            let mut seen = Vec::new();
            for _ in 0..4 {
                walk.idle(10);
                seen.push(block_at(walk.app));
            }
            walk.shoot(if run == 0 {
                "playing"
            } else {
                "playing anchored"
            });
            runs.push(serde_json::json!({"played": played, "anchored": anchored(walk.app), "block": seen}));
            walk.click_text(tr("Stop"), top());
            walk.idle(5);
            if run == 0 {
                // Anchored, as the docs say a follower's part should be:
                // the block selected, its Anchored switch.
                if let Some(at) = block.and_then(|b| position_of(walk.app, b)) {
                    let on = walk.screen_of(at);
                    walk.click(on, "the block");
                }
                walk.click_text("Ctrl+K", top());
                walk.type_text("Anchor");
                walk.key(egui::Key::Enter, "Enter");
                walk.idle(3);
            }
        }
        // Else a Mechanism in it, set to slide.
        if let Some(at) = block.and_then(|b| position_of(walk.app, b)) {
            let on = walk.screen_of(at);
            walk.click(on, "the block");
        }
        walk.click_text(tr("Characters"), rail());
        walk.click_text(tr("Interact"), top());
        walk.idle(3);
        walk.click_text(tr("Mechanism"), below_ribbon());
        walk.idle(5);
        walk.shoot("mechanism");
        let result = serde_json::json!({
            "search offers": offered,
            "splines menu": splines,
            "spline properties": spline_props,
            "splines": spline_count,
            "spline box offers": picked,
            "follower's spline": set_to,
            "follower properties": follower,
            "anchored at first": was_anchored,
            "runs": runs,
            "mechanism properties": properties(&walk),
        });
        walk.finish(result);
    }
    if wanted("g10-lava") {
        // A floor that hurts, and you see your health go down.
        let mut app = open("g10-lava");
        let mut walk = Walk::new(&mut app, &dir, "g10-lava");
        walk.click_text(tr("Characters"), rail());
        walk.click_text(tr("Character"), top());
        walk.idle(3);
        walk.click_text(tr("Damage Zone"), below_ribbon());
        walk.idle(5);
        walk.shoot("damage zone");
        let zone = walk.app.world.all_of(ClassName::DamageZone).next();
        let zone_at = zone.and_then(|z| position_of(walk.app, z));
        let props = properties(&walk);
        let played = play(&mut walk);
        let me = character(walk.app);
        let before = me.and_then(|c| game(walk.app).and_then(|w| health_of(w, c)));
        let mut after = None;
        if let Some(at) = zone_at {
            carry(walk.app, at + Vec3::Y * 3.0);
            walk.idle(30);
            walk.shoot("standing in it");
            after = character(walk.app).and_then(|c| game(walk.app).and_then(|w| health_of(w, c)));
        }
        let result = serde_json::json!({
            "zone at": zone_at.map(|v| [v.x, v.y, v.z]),
            "zone properties": props,
            "played": played,
            "health before": before,
            "health after": after,
            "same character": character(walk.app) == me,
            "shown": scene_texts(&walk),
        });
        walk.finish(result);
    }
}

/// What the search offers for each word a beginner would type.
#[test]
#[ignore]
fn game_jobs_survey() {
    let Some(dir) = std::env::var_os("AXCENITY_WALK").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let low = || axcenity_render::GraphicsSettings::preset(axcenity_render::Quality::Low);
    let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-game-survey")));
    app.graphics = low();
    let mut walk = Walk::new(&mut app, &dir, "survey");
    let mut found = serde_json::Map::new();
    for word in [
        "door",
        "coin",
        "collect",
        "score",
        "respawn",
        "spawn",
        "fall",
        "music",
        "sound",
        "enemy",
        "fight",
        "opponent",
        "title",
        "menu",
        "start button",
        "button",
        "night",
        "day",
        "share",
        "publish",
        "export",
        "build game",
        "moving platform",
        "platform",
        "move",
        "lava",
        "damage",
        "hurt",
        "win",
        "timer",
    ] {
        walk.click_text("Ctrl+K", top());
        walk.type_text(word);
        walk.idle(3);
        walk.shoot(&format!("search {word}"));
        found.insert(
            word.to_owned(),
            serde_json::json!(texts_in(&walk, middle())),
        );
        walk.key(egui::Key::Escape, "Escape");
    }
    // The modes and menus a job sounds like.
    for (mode, menus) in [
        ("Characters", &["Character", "Interact", "Spawn"][..]),
        ("Interface", &[][..]),
        ("Test", &[][..]),
        ("World", &["Lights"][..]),
    ] {
        walk.click_text(tr(mode), rail());
        walk.shoot(mode);
        found.insert(
            format!("mode {mode}"),
            serde_json::json!(texts_in(&walk, top().unwrap())),
        );
        for menu in menus {
            if walk.click_text(tr(menu), top()) {
                walk.idle(3);
                walk.shoot(&format!("{mode} {menu}"));
                found.insert(
                    format!("menu {menu}"),
                    serde_json::json!(texts_in(&walk, below_ribbon().unwrap())),
                );
                walk.key(egui::Key::Escape, "Escape");
            }
        }
    }
    for menu in ["File", "Edit", "View", "Debug", "Help"] {
        if walk.click_text(tr(menu), top()) {
            walk.idle(3);
            walk.shoot(&format!("menu {menu}"));
            found.insert(
                format!("top menu {menu}"),
                serde_json::json!(texts_in(
                    &walk,
                    egui::Rect::from_min_max(egui::pos2(0.0, 25.0), egui::pos2(700.0, SIZE.y))
                )),
            );
            walk.key(egui::Key::Escape, "Escape");
        }
    }
    walk.finish(serde_json::Value::Object(found));
}
