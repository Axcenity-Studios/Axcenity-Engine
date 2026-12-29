//! A hand test of a bus line on a computer with a graphics card: a street
//! with a block at its far end, then the Lines panel's New bus line, a
//! click beside the street for each of two stops (each makes its other
//! side across the street too), Esc, and Run (F8): it waits for the first
//! bus to stand at a stop with its doors open and takes pictures of it
//! from the pavement (its headsign, its open doors). Then Play: the
//! player's character is put in the aisle of a bus standing at a stop,
//! rides it to the next stop, and a picture is taken there. Writes
//! `line-buses-result.txt` with what each step found:
//!
//! `AXCENITY_SNAPSHOTS=<folder> TOUR_ONLY=line_buses cargo test -p axcenity-editor --bin axcenity-editor guide_steps -- --ignored`

use super::*;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_procedural::PathPreset;
use axcenity_procedural::transit;
use axcenity_render::glam::Vec3;
use std::fmt::Write as _;

/// A street through `points` (units), flat.
fn street(world: &mut World, name: &str, points: &[(f32, f32)]) {
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_name(spline, name).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    for &(x, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        world
            .set_property(point, "Position", Value::Vector3(Vector3::new(x, 0.0, z)))
            .unwrap();
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (key, value) in PathPreset::Street.properties() {
        world.set_property(path, key, value).unwrap();
    }
    world
        .set_property(path, "FollowGround", Value::Bool(false))
        .unwrap();
}

/// The ground, a street along X and a block at its far end to drive round.
fn scene(world: &mut World) {
    let ground = world.create(ClassName::Part).unwrap();
    for (key, value) in [
        ("Position", Value::Vector3(Vector3::new(700.0, -0.5, 150.0))),
        ("Size", Value::Vector3(Vector3::new(1800.0, 1.0, 900.0))),
        ("Anchored", Value::Bool(true)),
    ] {
        world.set_property(ground, key, value).unwrap();
    }
    world.set_name(ground, "Ground").unwrap();
    world.set_parent(ground, Some(world.workspace())).unwrap();
    street(world, "High Street", &[(0.0, 0.0), (1400.0, 0.0)]);
    street(world, "Mill Row", &[(1400.0, 0.0), (1400.0, 300.0)]);
    street(world, "Back Lane", &[(1400.0, 300.0), (1100.0, 300.0)]);
    street(world, "Kiln Street", &[(1100.0, 300.0), (1100.0, 12.0)]);
}

/// Where the clicks go: beside High Street, on the +Z pavement.
const STOPS: [(f32, &str); 2] = [(300.0, "Mill Lane"), (900.0, "Quarry Road")];

/// The bus line made, and its buses in `world`.
fn buses(world: &World) -> Vec<InstanceId> {
    crate::app::transit_lines::lines(world)
        .into_iter()
        .flat_map(|line| axcenity_core::spline::made_children(world, line))
        .filter(|&id| world.get(id).is_some_and(|i| i.name().starts_with("Bus ")))
        .collect()
}

fn doors_open(world: &World, bus: InstanceId) -> bool {
    world.get(bus).and_then(|b| b.attribute("DoorsOpen")) == Some(&Value::String("Both".into()))
}

fn body_at(world: &World, bus: InstanceId) -> Option<Vec3> {
    let body = world.find_first_child(bus, "Body")?;
    let at = world.get(body)?.property("Position")?.as_vector3()?;
    Some(Vec3::new(at.x, at.y, at.z))
}

/// Waits in real time, a frame each tenth of a second, until `done` or
/// `most` seconds have gone; the seconds it took, or `None`.
fn wait_for(f: &mut Flow, most: f64, done: impl Fn(&EditorApp) -> bool) -> Option<f64> {
    let started = std::time::Instant::now();
    while started.elapsed().as_secs_f64() < most {
        if done(&f.app) {
            return Some(started.elapsed().as_secs_f64());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        f.input(Vec::new());
    }
    None
}

/// The game's world while it runs.
fn game(app: &EditorApp) -> Option<&World> {
    app.play.as_ref().map(|play| play.server().world())
}

/// A bus in the game standing at a stop with its doors open, and where.
fn standing_bus(app: &EditorApp) -> Option<(InstanceId, Vec3)> {
    let world = game(app)?;
    buses(world)
        .into_iter()
        .find(|&bus| doors_open(world, bus))
        .and_then(|bus| Some((bus, body_at(world, bus)?)))
}

pub(super) fn line_buses(flow: &FlowFn) {
    let setup = |app: &mut EditorApp| {
        scene(&mut app.world);
        app.viewport
            .look_at(Vec3::new(600.0, 520.0, 520.0), Vec3::new(600.0, 0.0, 40.0));
        app.layout.open(crate::layout::Pane::Lines);
    };
    let nothing = Box::new(|_: &mut EditorApp| {});
    flow("line_buses", "hand", Some("part"), &setup, nothing, &|f| {
        let mut report = String::new();
        // The streets are made over the first frames.
        f.draw(20);
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            f.input(Vec::new());
        }
        f.draw(4);
        f.rest();
        f.shot("streets", &[]);

        // New bus line, as a person finds it in the Lines panel.
        if !f.click("New bus line") {
            let _ = writeln!(report, "New bus line wasn't found; made directly");
            f.app.insert_transit_line(transit::Mode::Bus);
        }
        f.draw(4);
        f.rest();
        f.shot("new-bus-line", &[]);
        let line = f.app.edited_line();
        let _ = writeln!(
            report,
            "new line selected: {}, adding {}",
            line.is_some(),
            f.app.transit.adding
        );

        // A click beside the street for each stop.
        for (k, (x, name)) in STOPS.iter().enumerate() {
            let screen = f.app.viewport.editing_screen(f.app.viewport.last_rect());
            let Some(at) = screen.point(Vec3::new(*x, 0.0, 22.0)) else {
                let _ = writeln!(report, "{name} is off screen");
                continue;
            };
            f.input(vec![egui::Event::PointerMoved(at)]);
            f.draw(2);
            f.shot(&format!("hover-{}", k + 1), &[]);
            f.click_at(at);
            f.draw(3);
        }
        f.key(egui::Key::Escape);
        f.draw(3);
        let Some(line) = line else {
            std::fs::write(f.out.join("line-buses-result.txt"), &report).unwrap();
            return;
        };
        // Their names, as typed in the panel.
        let stops = transit::stops_of(&f.app.world, line);
        let calls = transit::bus_calls(&f.app.world, &stops);
        for (call, (_, name)) in calls.iter().zip(STOPS) {
            let _ =
                f.app
                    .world
                    .set_property(stops[call[0]], "StopName", Value::String(name.into()));
        }
        let _ = f.app.world.set_property(line, "Every", Value::Number(3.0));
        f.draw(6);
        f.rest();
        f.shot("bus-line-drawn", &[]);
        let found = transit::line_route(&f.app.world, line);
        let problems: Vec<&str> = found.problems.iter().map(|p| p.text.as_str()).collect();
        let turns: Vec<usize> = found
            .route
            .as_ref()
            .map(|r| r.legs.iter().map(|l| l.turns.len()).collect())
            .unwrap_or_default();
        let _ = writeln!(
            report,
            "stops {} in {} calls, problems {problems:?}, legs {}, turns on the spot per leg {turns:?}",
            stops.len(),
            calls.len(),
            found.route.as_ref().map_or(0, |r| r.legs.len()),
        );

        // Run: wait for a bus at a stop with its doors open, then
        // pictures from the pavement.
        f.key(egui::Key::F8);
        let waited = wait_for(f, 400.0, |app| {
            standing_bus(app).is_some_and(|(bus, _)| {
                game(app).is_some_and(|w| {
                    w.get(bus).and_then(|b| b.attribute("Kneel")) == Some(&Value::Bool(true))
                })
            })
        });
        match waited.and_then(|_| standing_bus(&f.app)) {
            Some((bus, at)) => {
                // Two seconds on, the doors are wide open.
                wait_for(f, 2.5, |_| false);
                let world = game(&f.app).unwrap();
                let shows: Vec<String> = ["HeadsignFront", "HeadsignSide"]
                    .iter()
                    .filter_map(|name| {
                        let part = world.find_first_child(bus, name)?;
                        Some(format!(
                            "{name}: {:?}",
                            world.get(part)?.property("MeshId")?
                        ))
                    })
                    .collect();
                let _ = writeln!(
                    report,
                    "a bus at a stop with its doors open after {:.0} s, at {at}; {shows:?}",
                    waited.unwrap_or(0.0)
                );
                // Its front is the way it's going: ahead along the street.
                let ahead = if at.z > 0.0 { 1.0 } else { -1.0 };
                let kerb = 6.0 * ahead;
                let u = |m: f32| m / 0.35;
                f.app.viewport.look_at(
                    at + Vec3::new(u(13.0) * ahead, u(1.7) - at.y, u(kerb)),
                    at + Vec3::new(u(5.0) * ahead, u(2.2) - at.y, 0.0),
                );
                f.draw(3);
                f.rest();
                f.shot("bus-at-stop-front", &[]);
                f.app.viewport.look_at(
                    at + Vec3::new(0.0, u(1.7) - at.y, u(9.0) * ahead),
                    at + Vec3::new(0.0, u(1.6) - at.y, 0.0),
                );
                f.draw(3);
                f.rest();
                f.shot("bus-at-stop-doors", &[]);
            }
            None => {
                let _ = writeln!(
                    report,
                    "MISSING: no bus stood at a stop with its doors open in 400 s"
                );
            }
        }
        f.click_in("Stop", top());
        f.draw(6);

        // Play: ride a bus from one stop to the next.
        f.click_in("Play", top());
        f.draw(6);
        let waited = wait_for(f, 400.0, |app| standing_bus(app).is_some());
        let ridden = waited.and_then(|_| standing_bus(&f.app));
        let rider = f.app.play.as_ref().and_then(|play| {
            let world = play.server().world();
            let player = world.get(world.players())?.children().first().copied()?;
            world.get(player)?.property("Character")?.as_instance()
        });
        match (ridden, rider) {
            (Some((bus, at)), Some(character)) => {
                // Into the aisle a metre and a half ahead of the bus's
                // middle (on the low floor between the doors: the front
                // headsign is on its middle line), the feet a little over
                // the floor 0.35 m (1 unit) up.
                let world = f.app.play.as_mut().unwrap().world_mut();
                let parts = axcenity_character::body_parts(world, character);
                let at_of = |world: &axcenity_core::World, id| {
                    world
                        .get(id)
                        .and_then(|p: &axcenity_core::Instance| {
                            p.property("Position")?.as_vector3()
                        })
                        .unwrap_or_default()
                };
                let first = at_of(world, parts[0]);
                let feet = parts
                    .iter()
                    .filter_map(|&part| {
                        let p = world.get(part)?;
                        let y = p.property("Position")?.as_vector3()?.y;
                        Some(y - p.property("Size")?.as_vector3()?.y / 2.0)
                    })
                    .fold(f32::INFINITY, f32::min);
                let front = world
                    .find_first_child(bus, "HeadsignFront")
                    .map_or(Vector3::new(at.x, at.y, at.z), |sign| at_of(world, sign));
                let ahead = Vec3::new(front.x - at.x, 0.0, front.z - at.z).normalize_or_zero()
                    * (1.5 / 0.35);
                let by = Vector3::new(
                    at.x + ahead.x - first.x,
                    1.2 - feet,
                    at.z + ahead.z - first.z,
                );
                for part in parts {
                    if let Some(p) = world
                        .get(part)
                        .and_then(|p| p.property("Position")?.as_vector3())
                    {
                        let _ = world.set_property(
                            part,
                            "Position",
                            Value::Vector3(Vector3::new(p.x + by.x, p.y + by.y, p.z + by.z)),
                        );
                    }
                }
                // Off, to the next stop, and its doors open again.
                let left = wait_for(f, 60.0, |app| {
                    game(app).is_some_and(|w| !doors_open(w, bus))
                });
                let next = left.and(wait_for(f, 300.0, |app| {
                    game(app).is_some_and(|w| doors_open(w, bus))
                }));
                let world = game(&f.app).unwrap();
                let now = body_at(world, bus).unwrap_or_default();
                let parts = axcenity_character::body_parts(world, character);
                let rider_at = world
                    .get(parts[0])
                    .and_then(|p| p.property("Position")?.as_vector3())
                    .map(|v| Vec3::new(v.x, v.y, v.z))
                    .unwrap_or_default();
                let _ = writeln!(
                    report,
                    "riding: next stop reached {}, the bus went {:.0} units, the rider is {:.1} units from its middle (flat {:.1})",
                    next.is_some(),
                    (now - at).length(),
                    (rider_at - now).length(),
                    (rider_at - now).with_y(0.0).length(),
                );
                f.draw(3);
                f.rest();
                f.shot("riding-next-stop", &[]);
            }
            _ => {
                let _ = writeln!(
                    report,
                    "MISSING: no bus at a stop ({}) or no character ({})",
                    ridden.is_some(),
                    rider.is_some()
                );
            }
        }
        f.click_in("Stop", top());
        f.draw(6);
        std::fs::write(f.out.join("line-buses-result.txt"), &report).unwrap();
        eprint!("{report}");
    });
}
