//! Hand combat C2: two default characters with Fighters, in the player's
//! frame order with physics, Animators and the combat step. The blows are
//! judged on the real starter clips (`HumanoidAnimations.glb`, CC0).

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use super::*;

const FRAME: f64 = 1.0 / 60.0;

/// A new Ground project's files (for the default humanoid's model, clips
/// and state machine) with a world of only a floor and two default
/// characters, "Attacker" facing -Z and "Target" 3 units ahead of it.
struct Game {
    parent: std::path::PathBuf,
    world: World,
    scripts: ScriptRuntime,
    assets: Assets,
    characters: Controllers,
    physics: Physics,
    animators: Animators,
    printed: Vec<String>,
}

impl Game {
    /// `gap`: units from the Attacker to the Target; `facing_back`: the
    /// Target turned to face the Attacker.
    fn new(name: &str, gap: f32, facing_back: bool) -> Self {
        let parent = std::env::temp_dir().join(format!(
            "axcenity-player-combat-{name}-{}",
            axcenity_platform::process_id()
        ));
        let _ = std::fs::remove_dir_all(&parent);
        std::fs::create_dir_all(&parent).unwrap();
        let folder = axcenity_project::create_project_from(
            &parent,
            "Combat Test",
            axcenity_project::Template::Ground,
        )
        .unwrap();
        let mut world = World::new();
        let workspace = world.workspace();
        let floor = world.create(ClassName::Part).unwrap();
        world.set_name(floor, "Floor").unwrap();
        for (property, value) in [
            ("Size", Value::Vector3(Vector3::new(80.0, 1.0, 80.0))),
            ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 0.0))),
            ("Anchored", Value::Bool(true)),
        ] {
            world.set_property(floor, property, value).unwrap();
        }
        world.set_parent(floor, Some(workspace)).unwrap();
        for (name, z) in [("Attacker", 0.0), ("Target", -gap)] {
            let model = axcenity_project::default_character(&mut world, Vector3::new(0.0, 0.0, z));
            world.set_name(model, name).unwrap();
            world.set_parent(model, Some(workspace)).unwrap();
            let fighter = world.create(ClassName::Fighter).unwrap();
            world.set_name(fighter, "Fighter").unwrap();
            world
                .set_property(fighter, "PlayerControlled", Value::Bool(false))
                .unwrap();
            world.set_parent(fighter, Some(model)).unwrap();
            if name == "Target" && facing_back {
                turn_around(&mut world, model);
            }
        }
        let assets = Assets::new(&folder);
        let mut scripts = axcenity_sim::script_runtime();
        scripts.set_assets(assets.clone());
        Self {
            parent,
            world,
            scripts,
            physics: Physics::with_assets(assets.clone()),
            animators: Animators::new(),
            assets,
            characters: Controllers::default(),
            printed: Vec::new(),
        }
    }

    fn run(&mut self, source: &str) {
        let script = self.world.create(ClassName::Script).unwrap();
        let service = self.world.server_script_service();
        self.world.set_parent(script, Some(service)).unwrap();
        self.scripts
            .start_script(&mut self.world, script, "scripts/Test.server.lua", source);
        self.take_printed();
    }

    /// The player's frame, from the controllers to the Animators.
    fn frame(&mut self) {
        self.characters.step(
            &mut self.world,
            &self.assets,
            MoveInput::default(),
            FRAME as f32,
        );
        axcenity_gameplay::step_humanoids(
            &mut self.scripts,
            &mut self.world,
            &self.characters,
            FRAME,
        );
        self.scripts.step(&mut self.world, FRAME);
        self.characters.keep_kinematic(&mut self.world);
        self.physics.step(&mut self.world, FRAME);
        axcenity_gameplay::step_combat(
            &mut self.scripts,
            &mut self.world,
            &mut self.characters,
            Some(&mut self.animators),
            FRAME,
        );
        axcenity_gameplay::step_health(&mut self.scripts, &mut self.world, FRAME);
        self.animators.update(&mut self.world, &self.assets, FRAME);
        self.take_printed();
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.frame();
        }
    }

    fn take_printed(&mut self) {
        for line in self.scripts.take_output() {
            assert!(
                !matches!(line.kind, OutputKind::Error),
                "script error: {}",
                line.text
            );
            self.printed.push(line.text.replace('\t', " "));
        }
    }

    fn character(&self, name: &str) -> InstanceId {
        self.world
            .find_first_child(self.world.workspace(), name)
            .unwrap()
    }

    fn health(&self, name: &str) -> f64 {
        let health = self
            .world
            .find_first_child(self.character(name), "Health")
            .unwrap();
        self.world
            .get(health)
            .unwrap()
            .property("Health")
            .and_then(Value::as_number)
            .unwrap()
    }

    fn fighter_state(&self, name: &str) -> String {
        let fighter = self
            .world
            .find_first_child(self.character(name), "Fighter")
            .unwrap();
        self.world
            .get(fighter)
            .unwrap()
            .property("State")
            .and_then(Value::as_str)
            .unwrap()
            .to_owned()
    }

    fn root(&self, name: &str) -> Vector3 {
        let root = self
            .world
            .find_first_child(self.character(name), "HumanoidRootPart")
            .unwrap();
        self.world
            .get(root)
            .unwrap()
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap()
    }

    /// The tracks playing on `name`'s Animator: each one's name and
    /// `LowerBodyWeight`.
    fn playing(&self, name: &str) -> Vec<(String, f64)> {
        let body = self
            .world
            .find_first_child(self.character(name), "Body")
            .unwrap();
        let animator = self.world.find_first_child(body, "Animator").unwrap();
        self.world
            .animator(animator)
            .unwrap()
            .tracks
            .iter()
            .filter_map(|&track| {
                let state = self.world.animation_track(track).filter(|t| t.playing)?;
                Some((
                    self.world.get(track).unwrap().name().to_owned(),
                    state.lower_body,
                ))
            })
            .collect()
    }

    fn printed_starting(&self, start: &str) -> Vec<String> {
        self.printed
            .iter()
            .filter(|line| line.starts_with(start))
            .cloned()
            .collect()
    }
}

impl Game {
    /// A `Hits` Folder in SoundService with a Sound for each set, whose
    /// SoundId is `hits/<set>.ogg`.
    fn own_hit_sounds(&mut self) {
        let service = self.world.sound_service();
        let folder = self.world.create(ClassName::Folder).unwrap();
        self.world.set_name(folder, "Hits").unwrap();
        self.world.set_parent(folder, Some(service)).unwrap();
        for set in ["Light", "Body", "Heavy", "Fall"] {
            let sound = self.world.create(ClassName::Sound).unwrap();
            self.world.set_name(sound, set).unwrap();
            self.world
                .set_property(
                    sound,
                    "SoundId",
                    Value::String(format!("hits/{}.ogg", set.to_lowercase())),
                )
                .unwrap();
            self.world.set_parent(sound, Some(folder)).unwrap();
        }
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.parent);
    }
}

/// Turns a character half round about its root part, to face +Z.
fn turn_around(world: &mut World, model: InstanceId) {
    let root = world.find_first_child(model, "HumanoidRootPart").unwrap();
    let centre = world
        .get(root)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap();
    let parts: Vec<InstanceId> = world
        .descendants_iter(model)
        .filter(|&id| world.get(id).is_some_and(|i| i.class().is_base_part()))
        .collect();
    for part in parts {
        let get = |world: &World, name: &str| {
            world
                .get(part)
                .unwrap()
                .property(name)
                .and_then(Value::as_vector3)
                .unwrap_or_default()
        };
        let p = get(world, "Position");
        let o = get(world, "Orientation");
        let moved = Vector3::new(2.0 * centre.x - p.x, p.y, 2.0 * centre.z - p.z);
        world
            .set_property(part, "Position", Value::Vector3(moved))
            .unwrap();
        world
            .set_property(
                part,
                "Orientation",
                Value::Vector3(Vector3::new(o.x, o.y + 180.0, o.z)),
            )
            .unwrap();
    }
}

const WATCH: &str = r#"
local attacker = workspace.Attacker.Fighter
local target = workspace.Target.Fighter
attacker.AttackStarted:Connect(function(name) print("started", name) end)
attacker.Hit:Connect(function(model, damage, weight) print("hit", model.Name, damage, weight) end)
attacker.Blocked:Connect(function(model, broke) print("blocked", model.Name, broke) end)
attacker.Parried:Connect(function(model) print("parried", model.Name) end)
"#;

/// A jab from rest turns to the character ahead, steps in, lands with the
/// left fist inside its window and deals its damage once.
#[test]
fn a_jab_lands_on_the_character_ahead_once_and_hurts_it() {
    let mut game = Game::new("jab", 4.0, false);
    game.frames(20);
    let before = game.health("Target");
    game.run(&format!("{WATCH}\nattacker:Attack()"));
    game.frames(3);
    assert_eq!(game.fighter_state("Attacker"), "Attacking");
    game.frames(90);
    assert_eq!(game.printed_starting("started"), ["started Jab"]);
    assert_eq!(game.printed_starting("hit"), ["hit Target 6 Light"]);
    assert_eq!(game.health("Target"), before - 6.0);
    assert_eq!(game.fighter_state("Attacker"), "Ready");
    assert_eq!(game.animators.take_errors(), Vec::<String>::new());
}

/// A blow that takes the other's Health to 0 fires the attacker's
/// `KnockedOut` with the one knocked out, once, after its `Hit`; a blow
/// that doesn't, and damage from anything else, never fires it (a game's
/// win or lose message listens for it).
#[test]
fn a_knockout_blow_fires_knocked_out_on_the_winner() {
    let mut game = Game::new("knocked-out", 4.0, false);
    game.frames(20);
    let watch = format!(
        "{WATCH}\nattacker.KnockedOut:Connect(function(model) print(\"knocked out\", model.Name) end)\n\
         target.KnockedOut:Connect(function(model) print(\"knocked out by target\", model.Name) end)"
    );
    game.run(&format!("{watch}\nattacker:Attack()"));
    game.frames(90);
    assert_eq!(game.printed_starting("hit"), ["hit Target 6 Light"]);
    assert_eq!(game.printed_starting("knocked out"), Vec::<String>::new());
    // Left with less than a jab, the next one knocks it out.
    let health = game
        .world
        .find_first_child(game.character("Target"), "Health")
        .unwrap();
    game.world
        .set_property(health, "Health", Value::Number(4.0))
        .unwrap();
    game.printed.clear();
    game.run("workspace.Attacker.Fighter:Attack()");
    game.frames(90);
    assert_eq!(game.health("Target"), 0.0);
    let order: Vec<&str> = game
        .printed
        .iter()
        .map(String::as_str)
        .filter(|line| line.starts_with("hit") || line.starts_with("knocked"))
        .collect();
    assert_eq!(order, ["hit Target 6 Light", "knocked out Target"]);
}

/// Pressing during each attack chains the combo: jab, cross, hook, each
/// landing once with its own damage and weight.
#[test]
fn presses_during_the_combo_chain_jab_cross_and_hook() {
    let mut game = Game::new("combo", 4.0, false);
    game.frames(20);
    let before = game.health("Target");
    game.run(&format!(
        "{WATCH}\nattacker:Attack()\ntask.delay(0.3, function() attacker:Attack() end)\ntask.delay(0.75, function() attacker:Attack() end)"
    ));
    game.frames(200);
    assert_eq!(
        game.printed_starting("started"),
        ["started Jab", "started Cross", "started Hook"]
    );
    let hits = game.printed_starting("hit");
    assert!(!hits.is_empty(), "{:?}", game.printed);
    let dealt = before - game.health("Target");
    assert_eq!(
        hits,
        [
            "hit Target 6 Light",
            "hit Target 9 Medium",
            "hit Target 14 Heavy"
        ]
    );
    assert_eq!(dealt, 29.0);
}

/// A fighter in its stance struck by the combo reacts as a boxer
/// (`hit_reactions.py`): the jab and cross straight on, the hook (the
/// attacker's right hand, round onto its left) on its left; never the
/// library's `HitReact`, which dropped its guard.
#[test]
fn a_boxer_struck_keeps_its_guard_and_gives_way_the_way_the_blow_goes() {
    let mut game = Game::new("boxer", 4.0, true);
    game.frames(40);
    game.run(&format!(
        "{WATCH}\nattacker:Attack()\ntask.delay(0.3, function() attacker:Attack() end)\ntask.delay(0.75, function() attacker:Attack() end)"
    ));
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..200 {
        game.frames(1);
        for (name, _) in game.playing("Target") {
            if (name.starts_with("Boxing") || name.starts_with("Hit")) && seen.last() != Some(&name)
            {
                seen.push(name);
            }
        }
    }
    assert_eq!(game.printed_starting("hit").len(), 3, "{:?}", game.printed);
    assert!(
        seen.iter().all(|name| !name.starts_with("Hit")),
        "the library's reaction played: {seen:?}"
    );
    assert_eq!(
        seen.first().map(String::as_str),
        Some("BoxingHitHead"),
        "{seen:?}"
    );
    assert_eq!(
        seen.last().map(String::as_str),
        Some("BoxingHitLeft"),
        "{seen:?}"
    );
}

/// A boxer squared up to someone ahead and struck from behind gives way
/// forward (`BoxingHitBack`), its guard still up.
#[test]
fn a_boxer_struck_from_behind_gives_way_forward() {
    // The Target faces away from the Attacker, squared up to a third
    // fighter ahead of it, nearer than the Attacker.
    let mut game = Game::new("boxer-back", 3.0, false);
    game.run(
        "local third = workspace.Attacker:Clone()\n\
         third.Name = \"Third\"\n\
         third:PivotTo(workspace.Attacker:GetPivot() + Vector3.new(0, 0, -5.5))\n\
         third.Parent = workspace",
    );
    game.frames(40);
    game.run(&format!("{WATCH}\nattacker:Attack()"));
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..90 {
        game.frames(1);
        for (name, _) in game.playing("Target") {
            if (name.starts_with("Boxing") || name.starts_with("Hit")) && seen.last() != Some(&name)
            {
                seen.push(name);
            }
        }
    }
    assert_eq!(game.printed_starting("hit").len(), 1, "{:?}", game.printed);
    assert!(seen.iter().any(|name| name == "BoxingHitBack"), "{seen:?}");
    assert!(
        seen.iter().all(|name| !name.starts_with("Hit")),
        "the library's reaction played: {seen:?}"
    );
}

/// A guard raised well before the blow blocks it (no damage); one raised
/// just as it comes parries it, and the attacker reels.
#[test]
fn a_raised_guard_blocks_and_a_last_moment_one_parries() {
    let mut game = Game::new("block", 4.0, true);
    game.frames(20);
    let before = game.health("Target");
    game.run(&format!("{WATCH}\ntarget:Block(true)"));
    game.frames(30);
    assert_eq!(game.fighter_state("Target"), "Blocking");
    game.run("workspace.Attacker.Fighter:Attack()");
    game.frames(90);
    assert_eq!(
        game.printed_starting("blocked"),
        ["blocked Target false"],
        "{:?}",
        game.printed
    );
    assert_eq!(game.health("Target"), before);

    let mut game = Game::new("parry", 4.0, true);
    game.frames(20);
    game.run(&format!("{WATCH}\nattacker:Attack()\ntarget:Block(true)"));
    game.frames(10);
    assert_eq!(game.printed_starting("parried"), ["parried Target"]);
    assert_eq!(game.fighter_state("Attacker"), "Stunned");
}

/// Out of reach, an attack swings at nothing: no one is hurt, and the
/// lunge goes no further than the attack's own.
#[test]
fn an_attack_out_of_reach_swings_at_nothing() {
    let mut game = Game::new("reach", 20.0, false);
    game.frames(20);
    let start = game.root("Attacker");
    game.run(&format!("{WATCH}\nattacker:Attack()"));
    game.frames(90);
    assert_eq!(game.printed_starting("hit"), Vec::<String>::new());
    let moved = game.root("Attacker");
    let travelled = ((moved.x - start.x).powi(2) + (moved.z - start.z).powi(2)).sqrt();
    assert!(travelled < 0.5, "it stayed put: {travelled}");
}

/// A heavy attack from rest is the shoulder charge: it knocks the other
/// down (its controller reads Down), the Knockback clip plays over its
/// state machine, and the fight owns both poses while it lasts.
#[test]
fn the_heavy_charge_knocks_the_other_down_and_they_get_up() {
    let mut game = Game::new("charge", 5.0, false);
    game.own_hit_sounds();
    game.frames(20);
    let before = game.health("Target");
    game.run(&format!("{WATCH}\nattacker:HeavyAttack()"));
    game.frames(60);
    assert_eq!(game.printed_starting("started"), ["started Charge"]);
    assert_eq!(game.printed_starting("hit"), ["hit Target 12 Knockdown"]);
    assert_eq!(game.health("Target"), before - 12.0);
    let target = game.character("Target");
    // Knocked back away from the blow: the controller's interrupt.
    assert!(game.root("Target").z < -5.5, "{:?}", game.root("Target"));
    let controller = game
        .world
        .find_first_child(target, "ThirdPersonController")
        .unwrap();
    let movement = game.characters.movement(controller).unwrap();
    assert_eq!(movement.kind, axcenity_core::locomotion::MoveKind::Down);
    let body = game.world.find_first_child(target, "Body").unwrap();
    let animator = game.world.find_first_child(body, "Animator").unwrap();
    let playing: Vec<String> = game
        .world
        .animator(animator)
        .unwrap()
        .tracks
        .iter()
        .filter(|&&track| game.world.animation_track(track).is_some_and(|t| t.playing))
        .map(|&track| game.world.get(track).unwrap().name().to_owned())
        .collect();
    assert_eq!(playing, ["KnockedDown"]);
    let weight = game.world.animator(animator).unwrap().combat_weight;
    assert!(weight > 0.9, "{weight}");
    // Up again, and the fight lets go of the pose.
    game.frames(300);
    assert_eq!(game.fighter_state("Target"), "Ready");
    let weight = game.world.animator(animator).unwrap().combat_weight;
    assert!(weight < 0.1, "{weight}");
    // A heavy thud as it landed, then the body meeting the ground.
    let heard: Vec<String> = game
        .scripts
        .take_sound_actions()
        .into_iter()
        .filter_map(|action| match action {
            axcenity_core::sound::SoundAction::PlayAt { sound_id, .. } => Some(
                sound_id
                    .trim_start_matches("hits/")
                    .trim_end_matches(".ogg")
                    .to_owned(),
            ),
            _ => None,
        })
        .collect();
    assert_eq!(heard, ["heavy", "fall"]);
    assert_eq!(game.animators.take_errors(), Vec::<String>::new());
}

/// A boxer charged down lies, then gets up (more than a second, the head
/// rising steadily), its stance taking over as it straightens; it used to be stood up by its stance in about 0.2 s,
/// the body tipping up stiff (the sample's film, 2026-12-29).
#[test]
fn a_knocked_down_boxer_takes_its_time_getting_up() {
    let mut game = Game::new("get-up", 4.0, true);
    game.frames(40);
    game.run(&format!("{WATCH}\nattacker:HeavyAttack()"));
    let target = game.character("Target");
    let body = game.world.find_first_child(target, "Body").unwrap();
    let upm = axcenity_core::units::UNITS_PER_METRE as f32;
    // The top of the head, metres up from the root's height at the start.
    let floor = game.root("Target").y;
    let head = |game: &Game| {
        game.animators
            .body_capsules(&game.world, &game.assets, body)
            .and_then(|capsules| capsules.into_iter().find(|c| c.bone == "Head"))
            .map(|c| (c.a.y.max(c.b.y) + c.radius - floor) / upm)
    };
    let mut heads = Vec::new();
    let mut ready_at = None;
    for frame in 0..420 {
        game.frames(1);
        heads.push(head(&game).expect("the head is posed"));
        if frame > 30 && ready_at.is_none() && game.fighter_state("Target") == "Ready" {
            ready_at = Some(frame);
        }
    }
    assert_eq!(game.printed_starting("hit").len(), 1, "{:?}", game.printed);
    let standing = heads[0];
    let lowest = heads.iter().copied().fold(f32::MAX, f32::min);
    let down_at = heads.iter().position(|&h| h < lowest + 0.1).unwrap();
    let up_at = down_at
        + heads[down_at..]
            .iter()
            .position(|&h| h > standing * 0.9)
            .unwrap();
    // From the floor to standing: more than a second.
    let seconds = (up_at - down_at) as f32 * FRAME as f32;
    assert!(
        seconds > 1.0,
        "up {seconds:.2} s after it lay down: {heads:.2?}"
    );
    // Up steadily: never more than 6 cm a frame (3.6 m/s).
    for pair in heads[down_at..].windows(2) {
        assert!(
            (pair[1] - pair[0]).abs() < 0.06,
            "the head jumped: {heads:.2?}"
        );
    }
    // It fights again only once it's well on its way up (its stance
    // takes over as the legs straighten, the guard coming up).
    let ready_at = ready_at.expect("it fights again");
    assert!(
        ready_at > down_at + 60 && heads[ready_at] > standing * 0.5,
        "ready at frame {ready_at} with the head at {:.2} m, up at {up_at}",
        heads[ready_at]
    );
}

/// A Fighter whose FallWhenKnockedOut is on, knocked out, falls as a
/// ragdoll: through the default character's Avatar (its RagdollOnDeath
/// off), and put down by the Fighter in a character with no Avatar. Off
/// (a script's Fighter), it stays standing as before; and a character with
/// no Avatar that a script already put down (its controller dead) is left
/// to that.
#[test]
fn a_knocked_out_fighter_falls_only_when_asked_and_not_over_a_scripts_own() {
    // (name, FallWhenKnockedOut, the Avatar kept, a script puts it down)
    for (name, on, avatar, scripted) in [
        ("avatar", true, true, false),
        ("bare", true, false, false),
        ("off", false, true, false),
        ("off-bare", false, false, false),
        ("scripted", true, false, true),
    ] {
        let mut game = Game::new(&format!("knockout-{name}"), 4.0, false);
        let target = game.character("Target");
        let world = &mut game.world;
        let fighter = world.find_first_child(target, "Fighter").unwrap();
        world
            .set_property(fighter, "FallWhenKnockedOut", Value::Bool(on))
            .unwrap();
        let children = |world: &World, class: fn(ClassName) -> bool| -> Vec<InstanceId> {
            world
                .descendants_iter(target)
                .filter(|&id| world.get(id).is_some_and(|i| class(i.class())))
                .collect()
        };
        let avatars = children(world, |c| c == ClassName::Humanoid);
        assert_eq!(avatars.len(), 1, "the default character has an Avatar");
        if !avatar {
            world.destroy(avatars[0]).unwrap();
        }
        game.frames(20);
        let controller = children(&game.world, ClassName::is_character_controller)[0];
        let movement = |world: &World| world.get(controller).unwrap().property("Movement").cloned();
        let dead = Some(Value::String(axcenity_character::DEAD.to_owned()));
        if scripted {
            game.world
                .set_property(controller, "Movement", dead.clone().unwrap())
                .unwrap();
        }
        let health = children(&game.world, |c| c == ClassName::Health)[0];
        game.world
            .set_property(health, "Health", Value::Number(0.0))
            .unwrap();
        game.frames(30);
        let ragdolls = children(&game.world, |c| c == ClassName::Ragdoll);
        let fallen = ragdolls
            .iter()
            .any(|&r| game.world.get(r).unwrap().property("Enabled") == Some(&Value::Bool(true)));
        assert_eq!(fallen, on && !scripted, "{name}: ragdolls {ragdolls:?}");
        assert_eq!(
            movement(&game.world) == dead,
            avatar || on || scripted,
            "{name}: the controller stops"
        );
        if !on {
            assert!(ragdolls.is_empty(), "{name}: nothing is built");
        }
    }
}

/// A jab thrown while walking plays over the upper body only: the legs
/// keep walking and the fighter keeps going. Standing, the jab's own
/// footwork plays.
#[test]
fn a_jab_thrown_while_walking_leaves_the_legs_walking() {
    let mut game = Game::new("walking", 12.0, false);
    game.frames(20);
    game.run(
        "workspace.Attacker.Fighter.AutoTarget = false\nworkspace.Attacker.Humanoid:Move(Vector3.new(1, 0, 0))",
    );
    game.frames(40);
    let start = game.root("Attacker");
    game.run(&format!("{WATCH}\nattacker:Attack()"));
    game.frames(15);
    assert_eq!(game.fighter_state("Attacker"), "Attacking");
    let playing = game.playing("Attacker");
    assert_eq!(playing.len(), 1, "{playing:?}");
    assert!(playing[0].1 < 0.05, "the legs are the walk's: {playing:?}");
    // A quarter of a second at the default character's walk (5 units a
    // second) times the jab's 0.65 is about 0.8 units.
    let walked = game.root("Attacker").x - start.x;
    assert!(walked > 0.75, "it kept walking: {walked}");
    // Stopped, the next jab is the whole body's.
    game.run("workspace.Attacker.Humanoid:Move(Vector3.new(0, 0, 0))");
    game.frames(90);
    game.run("workspace.Attacker.Fighter:Attack()");
    game.frames(15);
    let playing = game.playing("Attacker");
    assert!(!playing.is_empty());
    assert!(
        playing.iter().all(|(_, legs)| *legs > 0.95),
        "standing, the clip moves the legs: {playing:?}"
    );
    assert_eq!(game.animators.take_errors(), Vec::<String>::new());
}

/// A blow sounds and shows as a real one does: a dull thud where it lands
/// (the light set for a jab), and the face of the one struck
/// winces, then lets go. The attacker's face sets while it punches.
#[test]
fn a_jab_thuds_where_it_lands_and_the_one_struck_winces() {
    let mut game = Game::new("feel", 4.0, false);
    game.own_hit_sounds();
    let faces: Vec<InstanceId> = ["Attacker", "Target"]
        .into_iter()
        .map(|name| {
            let body = game
                .world
                .find_first_child(game.character(name), "Body")
                .unwrap();
            let face = game.world.create(ClassName::FaceControls).unwrap();
            game.world.set_parent(face, Some(body)).unwrap();
            face
        })
        .collect();
    let showing = |game: &Game, face: InstanceId, name: &str| {
        game.world
            .face(face)
            .and_then(|state| state.expressions.iter().find(|p| p.name == name).cloned())
            .filter(|play| play.target_presence > 0.0)
            .map(|play| play.target_intensity)
    };
    game.frames(20);
    let _ = game.scripts.take_sound_actions();
    game.run(&format!("{WATCH}\nattacker:Attack()"));
    game.frames(5);
    assert!(
        showing(&game, faces[0], "Determined").is_some(),
        "the attacker's face sets"
    );
    let mut thuds = Vec::new();
    let mut winced = None;
    for _ in 0..30 {
        game.frame();
        thuds.extend(game.scripts.take_sound_actions().into_iter().filter_map(
            |action| match action {
                axcenity_core::sound::SoundAction::PlayAt {
                    sound_id, position, ..
                } => Some((sound_id, position)),
                _ => None,
            },
        ));
        winced = winced.or(showing(&game, faces[1], "Pain"));
    }
    assert_eq!(game.printed_starting("hit"), ["hit Target 6 Light"]);
    assert_eq!(thuds.len(), 1, "{thuds:?}");
    assert_eq!(thuds[0].0, "hits/light.ogg", "{thuds:?}");
    // Where the fist met the other body: between the two, at chest or
    // head height.
    assert!(thuds[0].1.z < -0.5 && thuds[0].1.y > 2.5, "{thuds:?}");
    let winced = winced.expect("the one struck winces");
    assert!(winced > 0.3 && winced < 0.6, "a jab's wince {winced}");
    game.frames(90);
    assert_eq!(showing(&game, faces[1], "Pain"), None, "and lets go");
    assert_eq!(showing(&game, faces[0], "Determined"), None);
}

/// Films a short exchange for review (not a check): a jab and a cross
/// that land, a blow on a raised guard, the other's jab back, and a
/// charge that knocks it down and it gets up. Writes `frame_NNNN.png` at
/// 30 frames a second into `AXCENITY_FILM_DIR`:
///
/// ```text
/// AXCENITY_FILM_DIR=/tmp/exchange cargo test -p axcenity-player --release -- --ignored film_a_short_exchange --nocapture
/// ```
#[test]
#[ignore = "films for review; needs a GPU and AXCENITY_FILM_DIR"]
fn film_a_short_exchange() {
    use axcenity_render::glam::Vec3;
    use axcenity_render::{Camera, GraphicsSettings, Quality, TextureRenderer};
    let Some(out) = std::env::var_os("AXCENITY_FILM_DIR").map(std::path::PathBuf::from) else {
        return;
    };
    let Some((device, queue)) = tests::test_gpu() else {
        eprintln!("no GPU");
        return;
    };
    std::fs::create_dir_all(&out).unwrap();
    let size: (u32, u32) = std::env::var("AXCENITY_FILM_SIZE")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((960, 540));
    let mut game = Game::new("film", 4.0, true);
    for name in ["Attacker", "Target"] {
        let body = game
            .world
            .find_first_child(game.character(name), "Body")
            .unwrap();
        let face = game.world.create(ClassName::FaceControls).unwrap();
        game.world.set_parent(face, Some(body)).unwrap();
    }
    game.frames(30);
    game.run(&format!(
        "{WATCH}\n\
         target.Hit:Connect(function(model, damage, weight) print('hit', model.Name, damage, weight) end)\n\
         attacker:Attack()\n\
         task.delay(0.35, function() attacker:Attack() end)\n\
         task.delay(1.3, function() target:Block(true) end)\n\
         task.delay(1.7, function() attacker:Attack() end)\n\
         task.delay(2.4, function() target:Block(false) end)\n\
         task.delay(2.6, function() target:Attack() end)\n\
         task.delay(3.6, function() attacker:HeavyAttack() end)"
    ));
    let mut renderer = TextureRenderer::new(&device, &queue, size.0, size.1);
    renderer.set_graphics(&GraphicsSettings::preset(
        match std::env::var("AXCENITY_FILM_QUALITY").as_deref() {
            Ok("Medium") => Quality::Medium,
            Ok("High") => Quality::High,
            _ => Quality::Low,
        },
    ));
    let mut cache = axcenity_scene::TerrainCache::new();
    let seconds = std::env::var("AXCENITY_FILM_SECONDS")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(6.5);
    let frames = (seconds / FRAME) as usize;
    for index in 0..frames {
        game.frame();
        if index % 2 != 0 {
            continue;
        }
        // From the side, a little above, keeping both in the picture.
        let a = game.root("Attacker");
        let b = game.root("Target");
        let middle = Vec3::new((a.x + b.x) / 2.0, 2.6, (a.z + b.z) / 2.0);
        let camera = Camera {
            position: middle + Vec3::new(11.0, 1.6, 1.5),
            look_at: middle,
            fov_y_degrees: 40.0,
        };
        let list = axcenity_scene::build_draw_list_posed(
            &game.world,
            &game.assets,
            camera,
            game.animators.poses(),
            &mut cache,
        );
        renderer.render(&list).unwrap();
        tests::write_png(
            &out.join(format!("frame_{:04}.png", index / 2)),
            &renderer.read_pixels(),
            size,
        );
    }
    for line in &game.printed {
        eprintln!("{line}");
    }
}

/// With no `Hits` Folder, a blow plays the built-in takes.
#[test]
fn without_sounds_of_its_own_a_blow_plays_the_built_in_thud() {
    let mut game = Game::new("built-in-thud", 4.0, false);
    game.frames(20);
    let _ = game.scripts.take_sound_actions();
    game.run(&format!("{WATCH}\nattacker:Attack()"));
    game.frames(40);
    let heard: Vec<String> = game
        .scripts
        .take_sound_actions()
        .into_iter()
        .filter_map(|action| match action {
            axcenity_core::sound::SoundAction::PlayAt { sound_id, .. } => Some(sound_id),
            _ => None,
        })
        .collect();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(heard[0].starts_with("builtin:hits/light_"), "{heard:?}");
}

/// Measures (prints) how far each planted foot slides during a jab, a
/// cross and a hook thrown from 4 units off: the lunge moves the body
/// while the clip's feet stand still. With the controller's FootPlacement
/// off, and on (the feet held, and stepping once they'd be carried too
/// far). Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn measure_feet_sliding_through_the_combo() {
    let throws = [("Jab", 4.0), ("Cross", 4.0), ("Hook", 4.0), ("Jab", 2.6)];
    for (placing, (attack, gap)) in [false, true]
        .into_iter()
        .flat_map(|placing| throws.map(|throw| (placing, throw)))
    {
        let mut game = Game::new(&format!("slide-{attack}-{gap}-{placing}"), gap, true);
        // The feet planted as the player plants them (`FootPlacement`).
        game.animators = Animators::with_ground(axcenity_character::foot_ground);
        game.frames(40);
        let attacker = game.character("Attacker");
        let body = game.world.find_first_child(attacker, "Body").unwrap();
        let upm = axcenity_core::units::UNITS_PER_METRE as f32;
        let feet = |game: &Game| {
            let capsules = game
                .animators
                .body_capsules(&game.world, &game.assets, body)
                .unwrap();
            ["LeftFoot", "RightFoot"].map(|bone| {
                let c = capsules.iter().find(|c| c.bone == bone).unwrap();
                if c.a.y < c.b.y { c.a } else { c.b }
            })
        };
        let floor = feet(&game)[0].y.min(feet(&game)[1].y);
        if placing {
            let controllers: Vec<_> = game
                .world
                .descendants_iter(attacker)
                .filter(|&id| {
                    game.world
                        .get(id)
                        .is_some_and(|i| i.property("FootPlacement").is_some())
                })
                .collect();
            for c in controllers {
                game.world
                    .set_property(c, "FootPlacement", Value::Bool(true))
                    .unwrap();
            }
        }
        game.run(&format!("{WATCH}\nattacker:Attack(\"{attack}\")"));
        let start = game.root("Attacker");
        let mut last = feet(&game);
        let mut slid = [0.0f32; 2];
        let mut lifted = [0.0f32; 2];
        for _ in 0..50 {
            game.frames(1);
            let now = feet(&game);
            for i in 0..2 {
                let up = (now[i].y - floor) / upm;
                lifted[i] = lifted[i].max(up);
                if up < 0.03 {
                    slid[i] += now[i].with_y(0.0).distance(last[i].with_y(0.0)) / upm;
                }
            }
            last = now;
        }
        let end = game.root("Attacker");
        let (dx, dz) = (end.x - start.x, end.z - start.z);
        println!(
            "FootPlacement {placing}: {attack} from {gap} units: body moved {:.2} m; feet slid on the floor L {:.2} m R {:.2} m; lifted L {:.2} R {:.2} m",
            (dx * dx + dz * dz).sqrt() / upm,
            slid[0],
            slid[1],
            lifted[0],
            lifted[1]
        );
    }
}

/// A boxer that steps in to throw its jab steps back out once it's done,
/// to about where it stood; and the one its jab lands on gives ground with
/// a step back rather than standing where it was struck (2026-12-29,
/// beside real boxers).
#[test]
fn a_boxer_steps_in_to_jab_and_back_out_and_the_one_struck_gives_ground() {
    let upm = axcenity_core::units::UNITS_PER_METRE as f32;
    let mut game = Game::new("step-out", 4.0, false);
    game.frames(40);
    let gap = |game: &Game| {
        let (a, t) = (game.root("Attacker"), game.root("Target"));
        (a.x - t.x).hypot(a.z - t.z)
    };
    let (before, target_before) = (gap(&game), game.root("Target"));
    game.run(&format!("{WATCH}\nattacker:Attack()"));
    let mut nearest = before;
    for _ in 0..20 {
        game.frames(1);
        nearest = nearest.min(gap(&game));
    }
    assert!(
        before - nearest > 0.25 * upm,
        "it stepped in: {before} to {nearest}"
    );
    let target_now = game.root("Target");
    let gave = (target_now.z - target_before.z).abs();
    assert!(gave > 0.1 * upm, "the one struck stepped back: {gave}");
    game.frames(90);
    assert_eq!(game.fighter_state("Attacker"), "Ready");
    let after = gap(&game);
    assert!(
        after > nearest + 0.25 * upm,
        "it stepped back out: {nearest} to {after} (stood {before})"
    );
}

impl Game {
    /// Takes the eased stance out of the project's state machines, so a
    /// fighter keeps its stance between blows: a measure of how a blow
    /// lands isn't muddled by the stance easing in and out about it.
    fn without_the_easy_stance(&mut self) {
        let mut folders = vec![self.parent.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else if let Ok(text) = std::fs::read_to_string(&path)
                    && text.contains("\"FightStanceEasy\"")
                {
                    let text = text.replace("\"FightStanceEasy\"", "\"FightStanceEasyOff\"");
                    std::fs::write(&path, text).unwrap();
                }
            }
        }
    }

    /// Sets who fights with `name`'s Fighter, and how well.
    fn controlled_by(&mut self, name: &str, control: &str, skill: f64) {
        let fighter = self
            .world
            .find_first_child(self.character(name), "Fighter")
            .unwrap();
        self.world
            .set_property(
                fighter,
                "ControlledBy",
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "FighterControl".to_owned(),
                    item: control.to_owned(),
                }),
            )
            .unwrap();
        self.world
            .set_property(fighter, "Skill", Value::Number(skill))
            .unwrap();
    }

    fn gap(&self) -> f32 {
        let (a, t) = (self.root("Attacker"), self.root("Target"));
        (a.x - t.x).hypot(a.z - t.z)
    }
}

/// A Fighter the computer controls, with no script: it walks up to the
/// one standing still, keeps about a jab's reach away, attacks and hurts
/// it. The other, controlled by nothing, never swings back.
#[test]
fn a_computer_fighter_walks_up_circles_and_attacks_with_no_script() {
    let mut game = Game::new("computer", 12.0, true);
    game.controlled_by("Target", "Computer", 0.5);
    game.controlled_by("Attacker", "Nothing", 0.5);
    let start = game.gap();
    let mut nearest = start;
    let mut attacked = false;
    let mut moved_round = 0.0f32;
    let mut last = game.root("Target");
    for frame in 0..(60 * 9) {
        game.frames(1);
        nearest = nearest.min(game.gap());
        attacked |= game.fighter_state("Target") == "Attacking";
        assert_ne!(game.fighter_state("Attacker"), "Attacking");
        let now = game.root("Target");
        if frame > 60 * 4 {
            moved_round += (now.x - last.x).abs();
        }
        last = now;
    }
    assert!(nearest < 4.5, "it closed in from {start} to {nearest}");
    assert!(attacked, "it attacked");
    assert!(game.health("Attacker") < 100.0, "it landed a blow");
    assert!(moved_round > 1.0, "it circled: {moved_round} across");
    let gap = game.gap();
    assert!((2.0..6.0).contains(&gap), "it keeps its distance: {gap}");
}

/// A computer fighter that knocks its opponent down steps back with its
/// guard up and waits for them to stand, and a moment more, before it
/// fights on: it used to keep punching the air above them as they lay
/// (the Enemy Fighter film, 2026-12-29).
#[test]
fn a_computer_fighter_waits_guard_up_for_a_downed_opponent_to_stand() {
    let mut game = Game::new("wait-for-up", 4.0, true);
    game.controlled_by("Attacker", "Computer", 1.0);
    game.controlled_by("Target", "Nothing", 0.5);
    let health = game
        .world
        .find_first_child(game.character("Target"), "Health")
        .unwrap();
    game.world
        .set_property(health, "Health", Value::Number(100000.0))
        .unwrap();
    game.frames(20);
    game.run(&format!("{WATCH}\nattacker:HeavyAttack()"));
    let mut down = None;
    let mut up = None;
    let mut farthest = 0.0f32;
    let mut guarded = false;
    let mut next_attack = None;
    for frame in 0..(60 * 9) {
        game.frames(1);
        let theirs = game.fighter_state("Target");
        let mine = game.fighter_state("Attacker");
        if down.is_none() && theirs == "Stunned" && frame > 30 {
            down = Some(frame);
        }
        if let Some(fell) = down
            && up.is_none()
        {
            if theirs == "Ready" {
                up = Some(frame);
            } else if frame > fell + 40 {
                assert_ne!(
                    mine, "Attacking",
                    "it swung at them on the floor, frame {frame}"
                );
                guarded |= mine == "Blocking";
                farthest = farthest.max(game.gap());
            }
        }
        if let Some(up) = up
            && next_attack.is_none()
            && mine == "Attacking"
        {
            next_attack = Some(frame - up);
        }
    }
    assert_eq!(game.printed_starting("hit")[0], "hit Target 12 Knockdown");
    let up = up.expect("they got up");
    assert!(guarded, "its guard came up while they lay");
    assert!(
        farthest > 4.8,
        "it stood back: {farthest:.2} units at most (up at {up})"
    );
    let next = next_attack.expect("it fights on once they're up");
    assert!(
        next > 60,
        "it gave them a moment: it swung {next} frames after they were up"
    );
}

/// Between exchanges a computer fighter moves its feet: it circles, steps
/// in and steps back out, rather than standing to trade blows (it hardly
/// moved after the first exchange in the Enemy Fighter film, 2026-12-29).
#[test]
fn a_computer_fighter_moves_its_feet_between_exchanges() {
    let mut game = Game::new("ring-craft", 4.0, true);
    game.controlled_by("Target", "Computer", 1.0);
    game.controlled_by("Attacker", "Nothing", 0.5);
    let health = game
        .world
        .find_first_child(game.character("Attacker"), "Health")
        .unwrap();
    game.world
        .set_property(health, "Health", Value::Number(100000.0))
        .unwrap();
    game.frames(60 * 3);
    let mut last = game.root("Target");
    let (mut walked, mut nearest, mut farthest) = (0.0f32, f32::MAX, 0.0f32);
    let mut attacks = 0;
    let mut was = false;
    for _ in 0..(60 * 10) {
        game.frames(1);
        let now = game.root("Target");
        walked += (now.x - last.x).hypot(now.z - last.z);
        last = now;
        let attacking = game.fighter_state("Target") == "Attacking";
        attacks += usize::from(attacking && !was);
        was = attacking;
        if !attacking {
            nearest = nearest.min(game.gap());
            farthest = farthest.max(game.gap());
        }
    }
    let metres = walked / axcenity_core::units::UNITS_PER_METRE as f32;
    assert!(attacks >= 3, "it still fights: {attacks} attacks");
    assert!(metres > 4.0, "its feet moved {metres:.2} m in 10 s");
    assert!(
        farthest - nearest > 0.8,
        "in and out: {nearest:.2} to {farthest:.2} units"
    );
}

/// Two computer fighters on their own fight each other; neither is taken
/// as the player's character.
#[test]
fn two_computer_fighters_fight_each_other_and_neither_is_the_players() {
    let mut game = Game::new("computers", 8.0, true);
    game.controlled_by("Target", "Computer", 1.0);
    game.controlled_by("Attacker", "Computer", 1.0);
    assert_eq!(axcenity_character::player_character(&game.world), None);
    game.frames(60 * 10);
    assert!(game.health("Attacker") < 100.0, "the Attacker was struck");
    assert!(game.health("Target") < 100.0, "the Target was struck");
}

/// A hard computer fighter throws more blows than an easy one in the
/// same time on their feet (a hard one knocks the other down more often,
/// and waits for them to get up).
#[test]
fn a_hard_computer_fighter_attacks_more_often_than_an_easy_one() {
    let attacks = |skill: f64| {
        let mut game = Game::new(&format!("skill-{skill}"), 4.0, true);
        game.controlled_by("Target", "Computer", skill);
        game.controlled_by("Attacker", "Nothing", 0.5);
        let health = game
            .world
            .find_first_child(game.character("Attacker"), "Health")
            .unwrap();
        game.world
            .set_property(health, "MaxHealth", Value::Number(10000.0))
            .unwrap();
        game.world
            .set_property(health, "Health", Value::Number(10000.0))
            .unwrap();
        let (mut count, mut standing) = (0, 0);
        let mut was = false;
        for _ in 0..(60 * 12) {
            game.frames(1);
            let now = game.fighter_state("Target") == "Attacking";
            count += usize::from(now && !was);
            was = now;
            standing += usize::from(game.fighter_state("Attacker") != "Stunned");
        }
        count as f32 / (standing as f32 / 60.0)
    };
    let (easy, hard) = (attacks(0.0), attacks(1.0));
    assert!(
        hard > easy,
        "a second standing: easy {easy:.2}, hard {hard:.2}"
    );
}

impl Game {
    /// The posed body capsules of `name` (as the last frame posed it).
    fn capsules(&self, name: &str) -> Vec<axcenity_anim::body_capsules::Capsule> {
        let body = self
            .world
            .find_first_child(self.character(name), "Body")
            .unwrap();
        self.animators
            .body_capsules(&self.world, &self.assets, body)
            .unwrap_or_default()
    }

    /// Stands `name` on a block `metres` high under its feet.
    fn raise_on_block(&mut self, name: &str, metres: f32) {
        let upm = axcenity_core::units::UNITS_PER_METRE as f32;
        let height = metres * upm;
        let at = self.root(name);
        let block = self.world.create(ClassName::Part).unwrap();
        for (property, value) in [
            // Long enough ahead that its lunge doesn't step off.
            ("Size", Value::Vector3(Vector3::new(2.5, height, 3.85))),
            (
                "Position",
                Value::Vector3(Vector3::new(at.x, height * 0.5, at.z - 0.675)),
            ),
            ("Anchored", Value::Bool(true)),
        ] {
            self.world.set_property(block, property, value).unwrap();
        }
        let workspace = self.world.workspace();
        self.world.set_parent(block, Some(workspace)).unwrap();
        self.run(&format!(
            "workspace.{name}:PivotTo(workspace.{name}:GetPivot() + Vector3.new(0, {height}, 0))"
        ));
    }
}

/// A jab thrown down at someone standing 30 cm lower (the attacker on a
/// block) goes at their head: the fist is lowered to it (the arm by the
/// PunchAim IKControl) and lands. Before, the clip's fist went where the
/// head of someone as tall as the attacker would be.
#[test]
fn a_jab_at_someone_shorter_is_lowered_to_their_head_and_lands() {
    let upm = axcenity_core::units::UNITS_PER_METRE as f32;
    // How near the jab's fist gets to the other's head, whether the arm
    // was aimed, and what landed.
    let jab = |raised: Option<f32>| {
        let mut game = Game::new(&format!("aim-{raised:?}"), 4.0, true);
        if let Some(metres) = raised {
            game.raise_on_block("Attacker", metres);
        }
        game.frames(40);
        game.run(&format!("{WATCH}\nattacker:Attack()"));
        let mut nearest = f32::INFINITY;
        let mut aimed = false;
        for _ in 0..60 {
            game.frames(1);
            let capsules = game.capsules("Target");
            let head = capsules
                .iter()
                .max_by(|a, b| a.a.y.max(a.b.y).total_cmp(&b.a.y.max(b.b.y)))
                .map(|c| (c.a + c.b) * 0.5)
                .unwrap();
            let fist = game
                .capsules("Attacker")
                .into_iter()
                .find(|c| c.bone.contains("LeftHand"))
                .unwrap();
            nearest = nearest.min(((fist.a + fist.b) * 0.5).distance(head));
            let body = game
                .world
                .find_first_child(game.character("Attacker"), "Body")
                .unwrap();
            aimed |= game
                .world
                .find_first_child(body, "PunchAim")
                .and_then(|aim| game.world.get(aim)?.property("Weight")?.as_number())
                .is_some_and(|weight| weight > 0.5);
        }
        game.frames(60);
        (nearest / upm, aimed, game.printed_starting("hit"))
    };
    let (level, aimed_level, _) = jab(None);
    assert!(!aimed_level, "at the same height the arm isn't moved");
    let (lower, aimed, hits) = jab(Some(0.3));
    assert!(aimed, "the arm was aimed down");
    assert_eq!(hits, ["hit Target 6 Light"]);
    assert!(
        lower < level + 0.05,
        "the fist met the head as near as on level ground: {lower:.2} m (level {level:.2} m)"
    );
}

/// Two fighters stepping in to jab each other at the same moment stop a
/// body apart: before, each stepped in to reach where the other stood, so
/// they ran into each other and their chests overlapped.
#[test]
fn two_fighters_stepping_in_at_once_stay_a_body_apart() {
    let upm = axcenity_core::units::UNITS_PER_METRE as f32;
    let nearest = |both: bool| {
        let mut game = Game::new(&format!("both-in-{both}"), 4.5, true);
        game.frames(40);
        let second = if both { "\ntarget:Attack()" } else { "" };
        game.run(&format!("{WATCH}\nattacker:Attack(){second}"));
        let mut nearest = f32::INFINITY;
        for _ in 0..90 {
            game.frames(1);
            nearest = nearest.min(game.gap());
        }
        nearest
    };
    let one = nearest(false);
    let nearest = nearest(true);
    assert!(
        nearest > one - 0.05 * upm,
        "they stayed as far apart as one stepping in alone: {:.2} m at the nearest ({:.2} m alone)",
        nearest / upm,
        one / upm
    );
}

/// A fighter circling round the one it's squared up to, close in, steps
/// sideways as a boxer does: its feet never cross (the left one stays on
/// its left), and one holds the floor while the other steps (2026-12-29: from behind, a player circling an Enemy Fighter crossed
/// its legs like a stumble, walking its forward walk sideways).
#[test]
fn circling_close_in_a_fighters_feet_never_cross() {
    let upm = axcenity_core::units::UNITS_PER_METRE as f32;
    let mut game = Game::new("circling", 3.5, true);
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    let attacker = game.character("Attacker");
    let controller = game
        .world
        .descendants_iter(attacker)
        .find(|&id| {
            game.world
                .get(id)
                .is_some_and(|i| i.property("FootPlacement").is_some())
        })
        .unwrap();
    game.world
        .set_property(controller, "FootPlacement", Value::Bool(true))
        .unwrap();
    game.frames(40);
    let body = game.world.find_first_child(attacker, "Body").unwrap();
    let feet = |game: &Game| {
        let capsules = game
            .animators
            .body_capsules(&game.world, &game.assets, body)
            .unwrap();
        ["LeftFoot", "RightFoot"].map(|bone| {
            let c = capsules.iter().find(|c| c.bone == bone).unwrap();
            if c.a.y < c.b.y { c.a } else { c.b }
        })
    };
    let mut last = feet(&game);
    let mut both_moving = 0;
    let mut narrowest = f32::INFINITY;
    let mut went = 0.0;
    let start = game.root("Attacker");
    for step in 0..150 {
        // Round the target, to its right then back to its left, half
        // pace, a little in or out to keep the gap.
        let (a, t) = (game.root("Attacker"), game.root("Target"));
        let out = axcenity_render::glam::Vec3::new(a.x - t.x, 0.0, a.z - t.z);
        let way = if step < 75 { 1.0 } else { -1.0 };
        let round = axcenity_render::glam::Vec3::Y
            .cross(out)
            .normalize_or_zero()
            * way
            * 0.5;
        let keep = out.normalize_or_zero() * ((3.5 - out.length()) * 0.4).clamp(-0.3, 0.3);
        let walk = round + keep;
        game.world
            .set_property(
                controller,
                "MoveDirection",
                Value::Vector3(Vector3::new(walk.x, 0.0, walk.z)),
            )
            .unwrap();
        game.frames(1);
        let now = feet(&game);
        // Across the body: from the right foot to the left one, along its
        // left (positive: not crossed).
        let turn = game
            .world
            .get(
                game.world
                    .find_first_child(attacker, "HumanoidRootPart")
                    .unwrap(),
            )
            .and_then(|r| r.property("Orientation"))
            .and_then(Value::as_vector3)
            .unwrap()
            .y
            .to_radians();
        let left = axcenity_render::glam::Vec3::new(-turn.cos(), 0.0, turn.sin());
        let apart = (now[0] - now[1]).with_y(0.0).dot(left) / upm;
        if step > 10 {
            narrowest = narrowest.min(apart);
        }
        // One foot holds the ground while the other steps: both moving at
        // once (more than 3 mm a frame) is the body sliding on its feet.
        let moved = [0, 1].map(|i| now[i].with_y(0.0).distance(last[i].with_y(0.0)) / upm);
        if step > 10 && moved.iter().all(|&m| m > 0.003) {
            both_moving += 1;
        }
        last = now;
        if step == 74 {
            let here = game.root("Attacker");
            went = (here.x - start.x).hypot(here.z - start.z) / upm;
        }
    }
    println!(
        "circling: went {went:.2} m one way; feet at their narrowest {narrowest:.2} m apart across; both feet moving in {both_moving} of 139 frames"
    );
    assert!(went > 0.5, "it circled: {went:.2} m");
    assert!(
        narrowest > 0.05,
        "the feet never crossed: {narrowest:.2} m at the narrowest"
    );
}

/// Walking sideways as it throws, a fighter keeps its front on the one it
/// hits at: the walk used to turn the body the way it went between the
/// blows of a combo, so a hook swung wide of the target (2026-12-29).
#[test]
fn a_combo_thrown_while_walking_sideways_stays_on_the_target() {
    let mut game = Game::new("combo-walking", 3.2, true);
    game.frames(40);
    let attacker = game.character("Attacker");
    let controller = game
        .world
        .descendants_iter(attacker)
        .find(|&id| {
            game.world
                .get(id)
                .is_some_and(|i| i.property("MoveDirection").is_some())
        })
        .unwrap();
    game.world
        .set_property(
            controller,
            "MoveDirection",
            Value::Vector3(Vector3::new(0.6, 0.0, 0.0)),
        )
        .unwrap();
    game.run(&format!(
        "{WATCH}\nattacker:Attack() task.delay(0.32, function() attacker:Attack() end) task.delay(0.64, function() attacker:Attack() end)"
    ));
    let root = game
        .world
        .find_first_child(attacker, "HumanoidRootPart")
        .unwrap();
    let mut widest = 0.0f32;
    for _ in 0..90 {
        game.frames(1);
        if game.fighter_state("Attacker") != "Attacking" {
            continue;
        }
        let (a, t) = (game.root("Attacker"), game.root("Target"));
        let to = (t.x - a.x).atan2(t.z - a.z);
        let yaw = game
            .world
            .get(root)
            .and_then(|r| r.property("Orientation"))
            .and_then(Value::as_vector3)
            .unwrap()
            .y
            .to_radians();
        // Its front is -Z turned by `yaw`: (-sin, -cos).
        let ahead = (-yaw.sin()).atan2(-yaw.cos());
        let off = (to - ahead + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        widest = widest.max(off.abs().to_degrees());
    }
    assert!(
        widest < 20.0,
        "its front stayed on the target: {widest:.0} degrees off at the most"
    );
}

/// How the one struck moved, at the most over the 1.5 s after a blow
/// landed (`landing`), against where it stood as the blow arrived: the
/// head back along the blow and aside, from the hips (metres), the
/// hips-to-chest line leaning forward and the shoulders turned (degrees),
/// the fists back (metres), each foot's lift (a step, not a slide), the
/// body moved back and each foot moved by the end, and the reactions it
/// played.
#[derive(Debug)]
struct Landing {
    head_back: f32,
    head_aside: f32,
    lean: f32,
    shoulders: f32,
    fists_back: f32,
    lifted: [f32; 2],
    body_back: f32,
    feet_moved: [f32; 2],
    landed: Vec<String>,
    reacted: Vec<String>,
}

/// Throws `throw` (a script line, "" for none) at the Target, its feet
/// planted, standing `raised` metres up (its head past the shoulder's
/// reach, the punch goes to its body), with its guard up if `guard`.
fn landing(name: &str, throw: &str, raised: f32, guard: bool) -> Landing {
    use axcenity_render::glam::Vec3;
    let upm = axcenity_core::units::UNITS_PER_METRE as f32;
    let mut game = Game::new(&format!("lands-{}", name.replace(' ', "-")), 4.0, true);
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    if raised > 0.0 {
        game.raise_on_block("Target", raised);
    }
    game.without_the_easy_stance();
    // Its feet planted, as the sample's and an inserted Enemy Fighter's.
    let target = game.character("Target");
    let placing: Vec<_> = game
        .world
        .descendants_iter(target)
        .filter(|&id| {
            game.world
                .get(id)
                .is_some_and(|i| i.property("FootPlacement").is_some())
        })
        .collect();
    for c in placing {
        game.world
            .set_property(c, "FootPlacement", Value::Bool(true))
            .unwrap();
    }
    game.frames(40);
    if guard {
        game.run("workspace.Target.Fighter:Block(true)");
        game.frames(30);
    }
    let at = |game: &Game| {
        let c = game.capsules("Target");
        let mid = |bone: &str| {
            c.iter()
                .find(|c| c.bone == bone)
                .map(|c| (c.a + c.b) / 2.0)
                .unwrap()
        };
        let r = game.root("Target");
        let root = Vec3::new(r.x, r.y, r.z);
        (
            mid("Head") - mid("Hips"),
            mid("UpperChest") - mid("Hips"),
            mid("LeftUpperArm") - mid("RightUpperArm"),
            (mid("LeftHand") + mid("RightHand")) / 2.0 - root,
            root,
            [mid("LeftFoot"), mid("RightFoot")],
        )
    };
    game.run(&format!("{WATCH}\n{throw}"));
    let mut before = None;
    let mut waited = 0;
    let mut most = [0.0f32; 5];
    let mut lifted = [0.0f32; 2];
    let mut last = None;
    let mut reacted: Vec<String> = Vec::new();
    for _ in 0..90 {
        let was = at(&game);
        game.frames(1);
        waited += 1;
        let landed = game
            .printed
            .iter()
            .any(|l| l.starts_with("hit") || l.starts_with("blocked"));
        // With no blow, from about when a jab lands.
        if before.is_none() && !(landed || throw.is_empty() && waited > 12) {
            continue;
        }
        let b = *before.get_or_insert(was);
        for (n, _) in game.playing("Target") {
            if n != "FightStance" && n != "Guard" && !reacted.contains(&n) {
                reacted.push(n);
            }
        }
        let now = at(&game);
        // Along the blow: from the attacker to the target.
        let (a, t) = (game.root("Attacker"), game.root("Target"));
        let along = Vec3::new(t.x - a.x, 0.0, t.z - a.z).normalize_or(Vec3::NEG_Z);
        let aside = Vec3::Y.cross(along);
        let pitch = |v: Vec3| v.dot(-along).atan2(v.y).to_degrees();
        let yaw = |v: Vec3| v.z.atan2(v.x).to_degrees();
        let values = [
            (now.0 - b.0).dot(along) / upm,
            (now.0 - b.0).dot(aside).abs() / upm,
            pitch(now.1) - pitch(b.1),
            (yaw(now.2) - yaw(b.2) + 540.0).rem_euclid(360.0) - 180.0,
            (now.3 - b.3).dot(along) / upm,
        ];
        for (m, v) in most.iter_mut().zip(values) {
            if v.abs() > m.abs() {
                *m = v;
            }
        }
        for (up, (now, was)) in lifted.iter_mut().zip(now.5.iter().zip(b.5)) {
            *up = up.max((now.y - was.y) / upm);
        }
        last = Some((now, along));
    }
    let b = before.expect("it landed");
    let (end, along) = last.unwrap();
    Landing {
        head_back: most[0],
        head_aside: most[1],
        lean: most[2],
        shoulders: most[3],
        fists_back: most[4],
        lifted,
        body_back: (end.4 - b.4).dot(along) / upm,
        feet_moved: [0, 1].map(|i| end.5[i].with_y(0.0).distance(b.5[i].with_y(0.0)) / upm),
        landed: game
            .printed_starting("hit")
            .into_iter()
            .chain(game.printed_starting("blocked"))
            .collect(),
        reacted,
    }
}

/// The blows `landing` measures, with no blow first (the stance's own
/// sway, to measure against).
const BLOWS: [(&str, &str, f32, bool); 8] = [
    ("no blow", "", 0.0, false),
    ("jab", "attacker:Attack(\"Jab\")", 0.0, false),
    ("cross", "attacker:Attack(\"Cross\")", 0.0, false),
    ("hook", "attacker:Attack(\"Hook\")", 0.0, false),
    ("body jab", "attacker:Attack(\"Jab\")", 0.45, false),
    ("body cross", "attacker:Attack(\"Cross\")", 0.45, false),
    ("blocked jab", "attacker:Attack(\"Jab\")", 0.0, true),
    ("blocked hook", "attacker:Attack(\"Hook\")", 0.0, true),
];

/// Prints how the one struck moves for each of [`BLOWS`]: run with
/// `--ignored --nocapture`.
#[test]
#[ignore]
fn measure_how_each_blow_lands() {
    for (name, throw, raised, guard) in BLOWS {
        println!("{name:>12}: {:?}", landing(name, throw, raised, guard));
    }
}

/// Each kind of blow lands its own way on a boxer (2026-12-29: in the
/// films the one struck kept the same upright guard whatever hit it):
/// a jab snaps the head back past the stance's own sway, a hook turns the
/// head aside and the shoulders, a blow to the body folds it forward, one
/// on the guard drives the fists back toward the face without moving the
/// feet, and a cross costs a longer step back than a jab, the feet
/// stepping (lifted) rather than sliding.
#[test]
fn each_kind_of_blow_lands_its_own_way() {
    let [still, jab, cross, hook, body, _, blocked, _] =
        BLOWS.map(|(name, throw, raised, guard)| landing(name, throw, raised, guard));
    let says = |l: &Landing| format!("{l:?}");
    assert!(
        jab.reacted.contains(&"BoxingHitHead".to_owned()),
        "{}",
        says(&jab)
    );
    assert!(
        jab.head_back > still.head_back + 0.03,
        "a jab snaps the head back past the sway: {} vs {}",
        says(&jab),
        says(&still)
    );
    assert!(
        hook.reacted.contains(&"BoxingHitLeft".to_owned()),
        "{}",
        says(&hook)
    );
    assert!(
        hook.head_aside > still.head_aside + 0.05
            && hook.shoulders.abs() > still.shoulders.abs() + 8.0,
        "a hook turns the head and shoulders: {}",
        says(&hook)
    );
    assert!(
        body.reacted.contains(&"BoxingHitBody".to_owned()),
        "{}",
        says(&body)
    );
    assert!(
        body.lean > 8.0,
        "a body shot folds it forward: {}",
        says(&body)
    );
    assert_eq!(
        blocked.landed,
        ["blocked Target false"],
        "{}",
        says(&blocked)
    );
    assert!(
        blocked.reacted.contains(&"BoxingBlocked".to_owned()),
        "{}",
        says(&blocked)
    );
    assert!(
        blocked.fists_back > 0.09,
        "the guard is driven back: {}",
        says(&blocked)
    );
    assert!(
        blocked.feet_moved.iter().all(|&m| m < 0.02),
        "a blow on the guard doesn't move the feet: {}",
        says(&blocked)
    );
    assert!(
        cross.body_back > jab.body_back + 0.1,
        "a cross drives it further back than a jab: {} vs {}",
        says(&cross),
        says(&jab)
    );
    for landing in [&jab, &cross] {
        assert!(
            landing.lifted.iter().any(|&up| up > 0.015),
            "it stepped back, not slid: {}",
            says(landing)
        );
    }
}

/// How a punch is thrown from the hips: at the most over the punch, how
/// far the hips (the line across the upper legs) and the shoulders (across
/// the upper arms) turn from where they were, in degrees, and how far the
/// rear (right) heel lifts, in metres; standing, or stepping sideways
/// round the target (`walking`), its feet planted.
fn turn_into(punch: &str, walking: bool) -> [f32; 3] {
    use axcenity_render::glam::Vec3;
    let upm = axcenity_core::units::UNITS_PER_METRE as f32;
    let mut game = Game::new(&format!("turn-{punch}-{walking}"), 3.2, true);
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    // Its feet planted, as the sample's are.
    let attacker = game.character("Attacker");
    let controller = game
        .world
        .descendants_iter(attacker)
        .find(|&id| {
            game.world
                .get(id)
                .is_some_and(|i| i.property("MoveDirection").is_some())
        })
        .unwrap();
    game.world
        .set_property(controller, "FootPlacement", Value::Bool(true))
        .unwrap();
    game.frames(40);
    if walking {
        // Stepping sideways round the target as it throws.
        game.world
            .set_property(
                controller,
                "MoveDirection",
                Value::Vector3(Vector3::new(0.5, 0.0, 0.0)),
            )
            .unwrap();
        game.frames(20);
    }
    let at = |game: &Game| {
        let c = game.capsules("Attacker");
        let mid = |bone: &str| {
            c.iter()
                .find(|c| c.bone == bone)
                .map(|c| (c.a + c.b) / 2.0)
                .unwrap()
        };
        let heel = c
            .iter()
            .find(|c| c.bone == "RightFoot")
            .map(|c| if c.a.y < c.b.y { c.b } else { c.a })
            .unwrap();
        (
            mid("LeftUpperLeg") - mid("RightUpperLeg"),
            mid("LeftUpperArm") - mid("RightUpperArm"),
            heel,
        )
    };
    let before = at(&game);
    let yaw = |v: Vec3| v.z.atan2(v.x).to_degrees();
    let turn = |a: Vec3, b: Vec3| (yaw(a) - yaw(b) + 540.0).rem_euclid(360.0) - 180.0;
    game.run(&format!("{WATCH}\nattacker:Attack(\"{punch}\")"));
    let mut most = [0.0f32; 3];
    for _ in 0..40 {
        game.frames(1);
        let now = at(&game);
        let values = [
            turn(now.0, before.0),
            turn(now.1, before.1),
            (now.2.y - before.2.y) / upm,
        ];
        for (m, v) in most.iter_mut().zip(values) {
            if v.abs() > m.abs() {
                *m = v;
            }
        }
    }
    most
}

/// Prints [`turn_into`] for the jab, cross and hook, standing and
/// walking. Run with `--ignored --nocapture`.
#[test]
#[ignore]
fn measure_the_turn_into_each_punch() {
    for punch in ["Jab", "Cross", "Hook"] {
        for walking in [false, true] {
            let [hips, shoulders, heel] = turn_into(punch, walking);
            println!(
                "{punch:>6}{}: hips turn {hips:+.1} deg, shoulders {shoulders:+.1} deg, rear heel up {heel:+.3} m",
                if walking { " walking" } else { "" },
            );
        }
    }
}

/// A cross thrown on the move turns the hips and shoulders into it and
/// lifts the rear heel as one thrown standing does: the walk's legs used
/// to take the hips under it, turning them the other way (2026-12-29).
#[test]
fn a_cross_on_the_move_turns_from_the_hips_as_one_standing() {
    let standing = turn_into("Cross", false);
    let walking = turn_into("Cross", true);
    assert!(
        standing[0].abs() > 20.0 && standing[1].abs() > 45.0 && standing[2] > 0.05,
        "standing it turns into it: {standing:?}"
    );
    assert!(
        (walking[0] - standing[0]).abs() < 10.0 && walking[2] > 0.05,
        "on the move as standing: {walking:?} vs {standing:?}"
    );
}
