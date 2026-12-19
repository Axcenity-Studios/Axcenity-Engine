//! Firearm physics: the shot's push, the slide's cycle, the hands' answer
//! and the bullet's flight against published figures.

use crate::firearm::{Action, Firearm, Flight, Shooter, cartridge, downrange, g1_drag, simulate};

fn service_9mm() -> Firearm {
    let mut gun = Firearm::new(
        *cartridge("9x19mm").unwrap(),
        0.905,
        0.114,
        Action::ShortRecoil,
    );
    gun.bore_height = 0.019;
    gun.slide_mass = 0.31;
    gun.barrel_mass = 0.10;
    gun.travel = 0.036;
    gun
}

fn revolver_357() -> Firearm {
    let mut gun = Firearm::new(
        *cartridge(".357 Magnum").unwrap(),
        1.37,
        0.152,
        Action::Fixed,
    );
    gun.bore_height = 0.030;
    gun
}

#[test]
fn the_push_is_the_bullets_and_the_gass_momentum() {
    let gun = service_9mm();
    let recoil = gun.recoil();
    let c = gun.cartridge;
    let v = gun.muzzle_velocity();
    let expected = c.bullet_mass * v + c.charge_mass * 1.5 * v;
    assert!((recoil.impulse - expected).abs() < 1e-12);
    // A 115 gr 9 mm from a 4.5 in barrel: about 2.9 N·s, free recoil
    // around 4.5 J in a 0.9 kg gun (published calculators: 4-5 J).
    assert!((2.7..3.1).contains(&recoil.impulse), "{}", recoil.impulse);
    assert!(
        (3.8..5.5).contains(&recoil.free_energy),
        "{}",
        recoil.free_energy
    );
    assert!(
        (480.0..560.0).contains(&recoil.muzzle_energy),
        "{}",
        recoil.muzzle_energy
    );
}

#[test]
fn a_longer_barrel_shoots_a_little_faster() {
    let c = cartridge(".45 ACP").unwrap();
    let five = c.velocity_from(0.127);
    let four = c.velocity_from(0.1016);
    assert!((five - 254.5).abs() < 1.0);
    // 30-50 ft/s an inch.
    let per_inch = (five - four) / 0.3048;
    assert!((25.0..55.0).contains(&per_inch), "{per_inch}");
}

#[test]
fn the_hands_take_all_of_the_push_in_the_end() {
    // Whatever the action, the shooter ends up absorbing the whole impulse:
    // the frame's motion is that of a damped spring kicked by it.
    for gun in [service_9mm(), revolver_357()] {
        let r = simulate(&gun, &Shooter::TWO_HANDS);
        assert!(r.kick > 0.0 && r.flip > 0.0);
        let (pitch, back, _) = r.at(0.59);
        assert!(pitch.abs() < 0.01 && back.abs() < 0.002, "{pitch} {back}");
    }
}

#[test]
fn a_service_pistol_flips_about_seven_degrees_and_settles_quickly() {
    let r = simulate(&service_9mm(), &Shooter::TWO_HANDS);
    let flip = r.flip.to_degrees();
    assert!((5.0..10.0).contains(&flip), "flip {flip}");
    assert!(
        (0.04..0.1).contains(&r.flip_time),
        "peak at {}",
        r.flip_time
    );
    // Back on the sights in about a third of a second, as a fast pair is.
    assert!(r.settle_time < 0.35, "settles at {}", r.settle_time);
    // The slide unlocks, bottoms within about 10 ms and is home within
    // 20 to 60 ms, as high-speed measurements of pistol slides find (a
    // .32 blowback's slide is back in 6 ms and home in 31).
    assert!(r.unlock_time > 0.0 && r.unlock_time < r.slide_back_time);
    assert!(r.slide_back_time < 0.012, "back at {}", r.slide_back_time);
    assert!(
        (0.02..0.06).contains(&r.slide_home_time),
        "home at {}",
        r.slide_home_time
    );
    assert!((4.0..12.0).contains(&r.slide_speed), "{}", r.slide_speed);
}

#[test]
fn one_hand_flips_more_than_two() {
    let two = simulate(&service_9mm(), &Shooter::TWO_HANDS);
    let one = simulate(&service_9mm(), &Shooter::ONE_HAND);
    assert!(one.flip > 1.4 * two.flip, "{} vs {}", one.flip, two.flip);
}

#[test]
fn a_magnum_revolver_kicks_harder_than_a_9mm_and_a_higher_bore_turns_more() {
    let nine = simulate(&service_9mm(), &Shooter::TWO_HANDS);
    let magnum = simulate(&revolver_357(), &Shooter::TWO_HANDS);
    assert!(magnum.flip > nine.flip);
    let mut low = revolver_357();
    low.bore_height = 0.015;
    assert!(simulate(&low, &Shooter::TWO_HANDS).flip < magnum.flip);
}

#[test]
fn a_slide_spreads_the_push_so_the_hands_feel_less_peak_force() {
    let locked = service_9mm();
    let mut fixed = service_9mm();
    fixed.action = Action::Fixed;
    let a = simulate(&locked, &Shooter::TWO_HANDS);
    let b = simulate(&fixed, &Shooter::TWO_HANDS);
    assert!(
        a.peak_force < 0.5 * b.peak_force,
        "{} vs {}",
        a.peak_force,
        b.peak_force
    );
}

#[test]
fn the_g1_table_and_a_9mm_bullets_drop() {
    assert!((g1_drag(1.0) - 0.4805).abs() < 1e-9);
    assert!((g1_drag(1.0125) - 0.49705).abs() < 1e-6);
    // 115 gr 9 mm at 1180 ft/s: about 1060 ft/s at 50 yd (published
    // tables), there in about 0.14 s, so it has fallen a little under
    // g t²/2 ≈ 3.8 in below the bore line.
    let c = cartridge("9x19mm").unwrap();
    let (drop, time, speed, _) = downrange(c, 360.0, 45.72);
    let fps = speed / 0.3048;
    assert!((1000.0..1100.0).contains(&fps), "{fps} ft/s");
    let inches = drop / 0.0254;
    assert!((3.0..4.0).contains(&inches), "{inches} in");
    assert!((0.13..0.15).contains(&time), "{time}");
}

#[test]
fn a_bullet_shot_up_comes_down() {
    let c = *cartridge(".45 ACP").unwrap();
    let mut f = Flight::new(c, [0.0; 3], [0.0, 1.0, 0.0], 250.0);
    let mut top: f64 = 0.0;
    while f.time < 60.0 && f.position[1] >= 0.0 {
        f.step(0.001);
        top = top.max(f.position[1]);
    }
    // Drag keeps it far under the vacuum height (v²/2g ≈ 3.2 km).
    assert!(top > 300.0 && top < 2500.0, "{top}");
}

// ---------------------------------------------------------------- FirearmService

use axcenity_core::sound::SoundAction;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_script::{OutputKind, ScriptRuntime};

use crate::{script_runtime, shot_layer_weights};

const FRAME: f64 = 1.0 / 60.0;

fn lines(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text.replace('\t', " "),
            _ => format!("error: {}", line.text),
        })
        .collect()
}

fn run_client(world: &mut World, source: &str) -> (Vec<String>, Vec<SoundAction>) {
    let mut runtime = script_runtime();
    let local = world.create(ClassName::LocalScript).unwrap();
    world
        .set_parent(local, Some(world.starter_player_scripts()))
        .unwrap();
    runtime.start_script(world, local, "scripts/gun.client.lua", source);
    runtime.step(world, FRAME);
    (lines(&mut runtime), runtime.take_sound_actions())
}

fn wall(world: &mut World, z: f32) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    for (key, value) in [
        ("Position", Value::Vector3(Vector3::new(0.0, 0.0, z))),
        ("Size", Value::Vector3(Vector3::new(40.0, 40.0, 1.0))),
        ("Anchored", Value::Bool(true)),
    ] {
        world.set_property(id, key, value).unwrap();
    }
    id
}

const GLOCK_SIZE: &str = r#"{ Cartridge = "9x19mm", Mass = 0.905, Barrel = 0.114,
    BoreHeight = 0.019, Action = "ShortRecoil", SlideMass = 0.31, BarrelMass = 0.1, Travel = 0.036 }"#;

#[test]
fn scripts_simulate_a_gun_and_its_recoil_adds_up_and_settles() {
    let mut world = World::new();
    let source = format!(
        r#"
local Firearms = game:GetService("FirearmService")
local c = Firearms:GetCartridge(".45 acp")
print(c.Name, #Firearms:GetCartridges() >= 9)
local spec = {GLOCK_SIZE}
local stats = Firearms:Simulate(spec)
print(stats.Flip > 5 and stats.Flip < 10, stats.SlideHomeTime > stats.SlideBackTime, stats.Supersonic)
local recoil = Firearms:CreateRecoil(spec)
print(typeof(recoil), recoil.Moving)
recoil:Fire()
recoil:Step(stats.FlipTime)
local one = recoil.Pitch
print(math.abs(one - stats.Flip) < 0.2, recoil.Back > 0, recoil.Slide == 0)
recoil:Fire()
recoil:Step(0.01)
print(recoil.Slide > 0, recoil.Pitch > one * 0.5)
for _ = 1, 60 do recoil:Step(1 / 60) end
print(recoil.Moving, math.abs(recoil.Pitch) < 0.01)
print(pcall(function() Firearms:Simulate({{ Cartridge = "9mm Nope", Mass = 1, Barrel = 0.1 }}) end))
"#
    );
    let (out, _) = run_client(&mut world, &source);
    assert_eq!(out[0], ".45 ACP true");
    assert_eq!(out[1], "true true true");
    assert_eq!(out[2], "Recoil false");
    assert_eq!(out[3], "true true true");
    assert_eq!(out[4], "true true");
    assert_eq!(out[5], "false true");
    assert!(
        out[6].starts_with("false") && out[6].contains("no cartridge named"),
        "{}",
        out[6]
    );
}

#[test]
fn a_cast_bullet_hits_a_wall_with_its_flight_time_and_energy() {
    let mut world = World::new();
    // 50 m off: 50 * 5 / 1.75 units.
    let target = wall(&mut world, -142.857);
    let source = r#"
local Firearms = game:GetService("FirearmService")
local hit = Firearms:Cast(Vector3.new(0, 0, 0), Vector3.new(0, 0, -1), ".45 ACP")
print(hit.Instance.Name, string.format("%.3f %.0f %.0f %.1f", hit.Time, hit.Speed, hit.Energy, hit.Travelled))
print(hit.Position.Y < 0)
print(Firearms:Cast(Vector3.new(0, 0, 0), Vector3.new(0, 0, 1), ".45 ACP"))
"#;
    let (out, _) = run_client(&mut world, source);
    let name = world.get(target).unwrap().name().to_owned();
    let parts: Vec<&str> = out[0].split(' ').collect();
    assert_eq!(parts[0], name);
    let time: f64 = parts[1].parse().unwrap();
    let speed: f64 = parts[2].parse().unwrap();
    // 230 gr at 835 ft/s: about 0.2 s to 50 m, a little slower there.
    assert!((0.19..0.22).contains(&time), "{time}");
    assert!((230.0..255.0).contains(&speed), "{speed}");
    assert_eq!(out[1], "true");
    assert_eq!(out[2], "nil");
}

#[test]
fn a_shot_plays_its_layers_blended_by_distance() {
    assert_eq!(shot_layer_weights(5.0), [1.0, 0.0, 0.0]);
    let [near, mid, far] = shot_layer_weights(27.5);
    assert!((near * near + mid * mid - 1.0).abs() < 1e-9 && far == 0.0);
    assert_eq!(shot_layer_weights(500.0)[2], 1.0);

    let mut world = World::new();
    let folder = world.create(ClassName::Folder).unwrap();
    world.set_parent(folder, Some(world.workspace())).unwrap();
    world.set_name(folder, "Shots").unwrap();
    for name in ["shot_fp_01", "shot_near_01", "shot_near_02", "shot_far_01"] {
        let sound = world.create(ClassName::Sound).unwrap();
        world.set_parent(sound, Some(folder)).unwrap();
        world.set_name(sound, name).unwrap();
        world
            .set_property(
                sound,
                "SoundId",
                Value::String(format!("sounds/{name}.ogg")),
            )
            .unwrap();
    }
    let source = r#"
local Firearms = game:GetService("FirearmService")
local shots = workspace.Shots
Firearms:PlayShot(shots, workspace.CurrentCamera.CFrame.Position + Vector3.new(0.5, -0.4, -1), true)
Firearms:PlayShot(shots, workspace.CurrentCamera.CFrame.Position + Vector3.new(0, 0, -10), false)
Firearms:PlayShot(shots, workspace.CurrentCamera.CFrame.Position + Vector3.new(0, 0, -1000), false)
"#;
    let (out, actions) = run_client(&mut world, source);
    assert!(out.is_empty(), "{out:?}");
    let ids: Vec<(String, f64)> = actions
        .iter()
        .filter_map(|a| match a {
            SoundAction::PlayAt {
                sound_id, volume, ..
            } if *volume > 1e-3 => Some((sound_id.clone(), *volume)),
            _ => None,
        })
        .collect();
    // Own shot: the first-person layer alone, from the gun. 3.5 m: near.
    // 350 m: far.
    assert_eq!(ids[0].0, "sounds/shot_fp_01.ogg");
    let at: Vec<_> = actions
        .iter()
        .filter_map(|a| match a {
            SoundAction::PlayAt { position, .. } => Some(*position),
            _ => None,
        })
        .collect();
    // The own shot (0.5, -0.4, -1 from the camera) against the near shot
    // (0, 0, -10 from it).
    let (dx, dy, dz) = (at[0].x - at[1].x, at[0].y - at[1].y, at[0].z - at[1].z);
    assert!(
        (dx - 0.5).abs() < 1e-3 && (dy + 0.4).abs() < 1e-3 && (dz - 9.0).abs() < 1e-3,
        "{at:?}"
    );
    assert!(ids[1].0.starts_with("sounds/shot_near_0"), "{ids:?}");
    // The missing mid layer is covered by its neighbour; at 350 m only far.
    assert_eq!(ids.last().unwrap().0, "sounds/shot_far_01.ogg");
    let speeds: Vec<f64> = actions
        .iter()
        .filter_map(|a| match a {
            SoundAction::PlayAt { speed, .. } => Some(*speed),
            _ => None,
        })
        .collect();
    assert!(
        speeds.iter().all(|s| (0.97..=1.03).contains(s)),
        "{speeds:?}"
    );
}

/// A Fracture in `part` in `mode`, its pieces "generated".
fn breakable(world: &mut World, part: InstanceId, mode: &str) -> InstanceId {
    let fracture = world.create(ClassName::Fracture).unwrap();
    world.set_parent(fracture, Some(part)).unwrap();
    for (key, value) in [
        (
            "PiecesId",
            Value::String("assets/models/Wall.fracture.glb".into()),
        ),
        (
            "DamageMode",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "FractureDamageMode".into(),
                item: mode.into(),
            }),
        ),
    ] {
        world.set_property(fracture, key, value).unwrap();
    }
    fracture
}

const SHOOT: &str = r#"
local Firearms = game:GetService("FirearmService")
local hit = Firearms:Cast(Vector3.new(0, 0, 0), Vector3.new(0, 0, -1), "9x19mm")
print(string.format("%.0f", hit.Energy))
"#;

/// Runs `SHOOT` in a server Script; its output and the shatters queued.
fn shoot_on_server(world: &mut World) -> (Vec<String>, Vec<axcenity_script::Shatter>) {
    let mut runtime = script_runtime();
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(world, script, "scripts/gun.server.lua", SHOOT);
    runtime.step(world, FRAME);
    (lines(&mut runtime), runtime.take_shatters())
}

#[test]
fn a_bullet_breaks_the_breakable_part_it_hits_on_the_server() {
    let mut world = World::new();
    let target = wall(&mut world, -20.0);
    let fracture = breakable(&mut world, target, "Progressive");
    let (out, shatters) = shoot_on_server(&mut world);
    let energy: f32 = out[0].parse().unwrap();
    assert!((300.0..700.0).contains(&energy), "{energy}");
    assert_eq!(shatters.len(), 1);
    let shatter = shatters[0];
    assert_eq!(shatter.fracture, fracture);
    assert!(shatter.damage && shatter.blast.is_none());
    assert!(
        (shatter.force - energy * 0.5).abs() < 1.0,
        "{}",
        shatter.force
    );
    let point = shatter.point.unwrap();
    assert!((point.z + 19.5).abs() < 0.01, "{point:?}");

    // Glass shatters from the hit.
    let mut world = World::new();
    let target = wall(&mut world, -20.0);
    let fracture = breakable(&mut world, target, "Shatter");
    let (_, shatters) = shoot_on_server(&mut world);
    assert_eq!(shatters.len(), 1);
    assert_eq!(shatters[0].fracture, fracture);
    assert!(!shatters[0].damage && shatters[0].point.is_some());

    // A part with no Fracture, or none generated, is left alone.
    let mut world = World::new();
    let target = wall(&mut world, -20.0);
    let fracture = breakable(&mut world, target, "Progressive");
    world
        .set_property(fracture, "PiecesId", Value::String(String::new()))
        .unwrap();
    assert!(shoot_on_server(&mut world).1.is_empty());
}

#[test]
fn a_bullet_cast_on_a_client_breaks_nothing() {
    let mut world = World::new();
    let target = wall(&mut world, -20.0);
    breakable(&mut world, target, "Progressive");
    let mut runtime = script_runtime();
    let local = world.create(ClassName::LocalScript).unwrap();
    world
        .set_parent(local, Some(world.starter_player_scripts()))
        .unwrap();
    runtime.start_script(&mut world, local, "scripts/gun.client.lua", SHOOT);
    runtime.step(&mut world, FRAME);
    assert_eq!(lines(&mut runtime).len(), 1);
    assert!(runtime.take_shatters().is_empty());
}
