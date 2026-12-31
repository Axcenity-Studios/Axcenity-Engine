//! Getting into and out of every vehicle Insert ▸ Vehicle makes, in Play
//! with the keyboard, as a player does: walk up beside a door, press
//! Interact (E) when the prompt shows, drive off, stop, get out onto clear
//! ground. From either side, on flat ground, on a slope across the car and
//! with a wall close beside it.

use axcenity_core::input::{InputEvent, InputKind};
use axcenity_core::{KeyCode, Value, Vector3};

use super::tests::copy_of_example;
use super::*;

const FRAME: f64 = 1.0 / 60.0;

fn key(key: KeyCode, pressed: bool) -> InputEvent {
    InputEvent::new(InputKind::Key { key, pressed })
}

fn play(app: &mut EditorApp, events: &[InputEvent], frames: usize) {
    app.play_frame(FRAME, events, None, None);
    for _ in 1..frames {
        app.play_frame(FRAME, &[], None, None);
    }
}

fn game(app: &EditorApp) -> &World {
    app.play.as_ref().unwrap().world()
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ground {
    Flat,
    /// Sloping up across the car, toward its right.
    Slope,
    /// A wall along the car's side the player doesn't come from, and
    /// once they're in, another close along the side they came from.
    Wall,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Driver,
    Passenger,
}

/// What happened on one walk: where it went wrong, if it did.
fn walk_in_drive_and_get_out(
    test: &str,
    kind: &str,
    side: Side,
    ground: Ground,
) -> Result<(), String> {
    let folder = copy_of_example("vehicle", test);
    // Each copy holds the vehicle's model files: tens of megabytes.
    struct Remove(std::path::PathBuf);
    impl Drop for Remove {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _remove = Remove(folder.clone());
    let mut app = EditorApp::new(Some(&folder));
    for name in ["Car", "AutoCar", "Ramp", "Platform"] {
        if let Some(id) = app.world.find_first_child(app.world.workspace(), name) {
            app.world.destroy(id).unwrap();
        }
    }
    // The character stands at x 0, z 8, the camera behind it looking
    // toward -Z, so D walks it toward +X and A toward -X.
    let character = app
        .world
        .find_first_child(app.world.workspace(), "Character")
        .unwrap();
    let body = app.world.find_first_child(character, "Body").unwrap();
    let controller = app
        .world
        .find_first_child(character, "ThirdPersonController")
        .unwrap();
    let start = vector(&app.world, body, "Position");
    // The car's driver sits on its left (-X): from the driver's side the
    // car is to the character's right, so it walks right (D) to it.
    let (toward, sign) = match side {
        Side::Driver => (KeyCode::D, 1.0),
        Side::Passenger => (KeyCode::A, -1.0),
    };
    let model = if kind == "Car" {
        let at = Vector3::new(0.0, 0.0, 0.0);
        let car = axcenity_editor_tools::tree::vehicle(&mut app.world, at);
        app.world
            .set_parent(car, Some(app.world.workspace()))
            .unwrap();
        car
    } else {
        assert!(
            app.insert_vehicle_at(kind, None, Vector3::new(0.0, 0.0, 0.0), 0.0),
            "{kind} inserted"
        );
        app.selected.unwrap()
    };
    // Where its driver's seat is, and how wide it is, then move it so the
    // door is 3 units beside the character.
    let seats = app.world.all_below(model, ClassName::is_seat);
    let driver = seats
        .iter()
        .copied()
        .find(|&s| app.world.get(s).unwrap().class() == ClassName::VehicleSeat)
        .unwrap();
    let seat_at = vector(&app.world, driver, "Position");
    let half = app
        .world
        .descendants_iter(model)
        .filter_map(|id| {
            let i = app.world.get(id)?;
            let p = i.property("Position")?.as_vector3()?;
            let s = i.property("Size")?.as_vector3()?;
            Some(p.x.abs() + s.x / 2.0)
        })
        .fold(0.0f32, f32::max);
    let shift = Vector3::new(sign * (half + 3.0), 0.0, start.z - seat_at.z);
    // Parts only: an Attachment's and a VehicleWheel's Position are their
    // part's own.
    let parts = |world: &World, under: InstanceId| -> Vec<InstanceId> {
        world
            .descendants_iter(under)
            .filter(|&id| world.get(id).is_some_and(|i| i.class().is_base_part()))
            .collect()
    };
    for id in parts(&app.world, model) {
        if let Some(p) = app
            .world
            .get(id)
            .and_then(|i| i.property("Position"))
            .and_then(Value::as_vector3)
        {
            let moved = Vector3::new(p.x + shift.x, p.y + shift.y, p.z + shift.z);
            let _ = app
                .world
                .set_property(id, "Position", Value::Vector3(moved));
        }
    }
    let middle_x = shift.x;
    match ground {
        Ground::Flat => {}
        Ground::Slope => {
            // An anchored slab tilted 6° about Z under the car and the
            // character, rising toward +X.
            let slab = app.world.create(ClassName::Part).unwrap();
            app.world.set_name(slab, "Slope").unwrap();
            app.world
                .set_parent(slab, Some(app.world.workspace()))
                .unwrap();
            for (name, value) in [
                ("Size", Value::Vector3(Vector3::new(80.0, 1.0, 60.0))),
                (
                    "Position",
                    Value::Vector3(Vector3::new(middle_x / 2.0, 0.0, start.z)),
                ),
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 6.0))),
                ("Anchored", Value::Bool(true)),
            ] {
                app.world.set_property(slab, name, value).unwrap();
            }
            // Lift everything onto it.
            let lift = |x: f32| 0.5 + (x - middle_x / 2.0) * 6f32.to_radians().tan() + 0.2;
            let mut lifted = parts(&app.world, model);
            lifted.extend(parts(&app.world, character));
            for id in lifted {
                if let Some(p) = app
                    .world
                    .get(id)
                    .and_then(|i| i.property("Position"))
                    .and_then(Value::as_vector3)
                {
                    let base = if app.world.is_descendant_of(id, model) {
                        middle_x
                    } else {
                        start.x
                    };
                    let moved = Vector3::new(p.x, p.y + lift(base), p.z);
                    let _ = app
                        .world
                        .set_property(id, "Position", Value::Vector3(moved));
                }
            }
        }
        Ground::Wall => {
            // A wall along the far side, a hand's width off it.
            let wall = app.world.create(ClassName::Part).unwrap();
            app.world.set_name(wall, "Wall").unwrap();
            app.world
                .set_parent(wall, Some(app.world.workspace()))
                .unwrap();
            let x = middle_x + sign * (half + 1.2 + 0.5);
            for (name, value) in [
                ("Size", Value::Vector3(Vector3::new(1.0, 12.0, 60.0))),
                ("Position", Value::Vector3(Vector3::new(x, 6.0, start.z))),
                ("Anchored", Value::Bool(true)),
            ] {
                app.world.set_property(wall, name, value).unwrap();
            }
        }
    }

    app.play();
    assert!(app.playing());
    play(&mut app, &[], 45);
    let occupied = |app: &EditorApp| {
        seats.iter().copied().find(|&s| {
            game(app).get(s).unwrap().property("Occupant")
                == Some(&Value::Instance(Some(controller)))
        })
    };
    // Walk toward the door until a prompt of this vehicle shows.
    app.play_frame(FRAME, &[key(toward, true)], None, None);
    let mut shown = false;
    let mut last = vector(game(&app), body, "Position");
    let mut still = 0;
    for _ in 0..240 {
        app.play_frame(FRAME, &[], None, None);
        let prompts = app.play.as_ref().unwrap().prompts();
        shown = prompts
            .iter()
            .any(|p| game(&app).is_descendant_of(p.prompt, model));
        if shown || occupied(&app).is_some() {
            break;
        }
        let now = vector(game(&app), body, "Position");
        if (now.x - last.x).abs() < 1e-3 {
            still += 1;
            if still > 20 {
                break;
            }
        } else {
            still = 0;
        }
        last = now;
    }
    app.play_frame(FRAME, &[key(toward, false)], None, None);
    let at = vector(game(&app), body, "Position");
    if occupied(&app).is_none() {
        if !shown {
            return Err(format!("no prompt showed: stuck at {at:?}"));
        }
        play(&mut app, &[key(KeyCode::E, true)], 1);
        play(&mut app, &[key(KeyCode::E, false)], 30);
    }
    let Some(seat) = occupied(&app) else {
        return Err(format!(
            "E with the prompt showing didn't seat them, at {at:?}"
        ));
    };
    let driving = seat == driver;
    play(&mut app, &[], 30);
    if driving {
        let chassis = game(&app)
            .descendants_iter(model)
            .find(|&id| {
                game(&app).get(id).is_some_and(|i| {
                    i.class().is_base_part() && i.property("Anchored") == Some(&Value::Bool(false))
                })
            })
            .unwrap();
        // How far it gets from where it stood at any frame: where it
        // ends after braking and backing up says less (a heavier car
        // comes back nearer its start).
        let from = vector(game(&app), chassis, "Position");
        let mut farthest = 0.0_f32;
        let mut to = from;
        for frame in 0..270 {
            let events = match frame {
                0 => vec![key(KeyCode::W, true)],
                90 => vec![key(KeyCode::W, false), key(KeyCode::S, true)],
                240 => vec![key(KeyCode::S, false)],
                _ => vec![],
            };
            play(&mut app, &events, 1);
            to = vector(game(&app), chassis, "Position");
            farthest = farthest.max((to.z - from.z).abs());
        }
        if farthest < 3.0 {
            return Err(format!(
                "W didn't drive it: {farthest:.2} units at most from {from:?}, ending at {to:?}"
            ));
        }
    }
    if ground == Ground::Wall {
        // Now a wall close along the side it got in from too, a hand's
        // width off the body, so the way out it came in is blocked.
        let world = app.play.as_mut().unwrap().world_mut();
        let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
        let mut middle_z = 0.0;
        for id in parts(world, model) {
            let i = world.get(id).unwrap();
            let p = i.property("Position").and_then(Value::as_vector3).unwrap();
            let size = i.property("Size").and_then(Value::as_vector3).unwrap();
            if i.property("CanCollide") == Some(&Value::Bool(false)) {
                continue;
            }
            low = low.min(p.x - size.x / 2.0);
            high = high.max(p.x + size.x / 2.0);
            middle_z = p.z;
        }
        let x = if sign > 0.0 { low - 1.0 } else { high + 1.0 };
        let wall = world.create(ClassName::Part).unwrap();
        world.set_name(wall, "NearWall").unwrap();
        world.set_parent(wall, Some(world.workspace())).unwrap();
        for (name, value) in [
            ("Size", Value::Vector3(Vector3::new(1.0, 12.0, 60.0))),
            ("Position", Value::Vector3(Vector3::new(x, 6.0, middle_z))),
            ("Anchored", Value::Bool(true)),
        ] {
            world.set_property(wall, name, value).unwrap();
        }
        play(&mut app, &[], 2);
    }
    play(&mut app, &[key(KeyCode::E, true)], 1);
    play(&mut app, &[key(KeyCode::E, false)], 60);
    if occupied(&app).is_some() {
        return Err("E didn't get out".to_owned());
    }
    // Out on clear ground: not inside anything solid, and walking moves.
    let out = vector(game(&app), body, "Position");
    let world = game(&app);
    let skip: Vec<InstanceId> = world.descendants_iter(character).collect();
    let assets = &app.assets;
    let points: Vec<Vector3> = [-1.5f32, 0.0, 1.5]
        .iter()
        .map(|dy| Vector3::new(out.x, out.y + dy, out.z))
        .collect();
    let inside = axcenity_physics::inside_solids(world, assets, &points, &skip);
    if inside.iter().any(|&b| b) {
        return Err(format!("got out inside something at {out:?}: {inside:?}"));
    }
    // It can walk away, one way or another (out behind the car, forward
    // walks into it).
    let mut walked_off = false;
    for way in [KeyCode::W, KeyCode::S, KeyCode::A, KeyCode::D] {
        let from = vector(game(&app), body, "Position");
        play(&mut app, &[key(way, true)], 30);
        play(&mut app, &[key(way, false)], 1);
        let to = vector(game(&app), body, "Position");
        if (to.x - from.x).hypot(to.z - from.z) > 2.0 {
            walked_off = true;
            break;
        }
    }
    if !walked_off {
        return Err(format!("stuck after getting out at {out:?}"));
    }
    Ok(())
}

#[test]
fn every_vehicle_is_got_into_driven_and_left_from_either_side_on_any_ground() {
    // The red Car Insert ▸ Vehicle makes, and every built-in one.
    let kinds: Vec<&str> = std::iter::once("Car")
        .chain(
            axcenity_procedural::vehicles::KINDS
                .iter()
                .map(|kind| kind.name),
        )
        .collect();
    let mut failed = Vec::new();
    for kind in kinds {
        for side in [Side::Driver, Side::Passenger] {
            for ground in [Ground::Flat, Ground::Slope, Ground::Wall] {
                let folder = format!("entry-{kind}-{side:?}-{ground:?}");
                let result = walk_in_drive_and_get_out(&folder, kind, side, ground);
                if let Err(why) = result {
                    failed.push(format!("{kind} {side:?} {ground:?}: {why}"));
                }
            }
        }
    }
    assert!(failed.is_empty(), "\n{}", failed.join("\n"));
}
