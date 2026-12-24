//! TrafficSignal: its cycle and its cross street's never both go, its
//! heads hang at the clearance asked for, its lamps light in turn, flash,
//! go dark or show what a script sets, without making it again, and every
//! mount and turn head is made.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};

use crate::Generators;
use crate::signals::{Head, Lamp, Light, Mode, State, Timing, TurnHead, flash_on};

fn enum_value(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.into(),
        item: item.into(),
    })
}

fn signal(world: &mut World, settings: &[(&str, Value)]) -> InstanceId {
    let id = world.create(ClassName::TrafficSignal).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    for (name, value) in settings {
        world.set_property(id, name, value.clone()).unwrap();
    }
    id
}

fn timing(offset: f64) -> Timing {
    Timing {
        mode: Mode::Cycle,
        light: Light::Green,
        green: 25.0,
        yellow: 4.0,
        red: 31.0,
        offset,
    }
}

/// The lamp parts lit, by name.
fn lit(world: &World, id: InstanceId) -> Vec<String> {
    let mut names: Vec<String> = world
        .get(id)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&child| world.get(child))
        .filter(|part| {
            part.property("MeshId")
                .and_then(Value::as_str)
                .is_some_and(|mesh| mesh.ends_with("-lit.glb"))
        })
        .map(|part| part.name().to_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_cycle_and_its_cross_street_never_both_go() {
    let (main, cross) = (timing(0.0), timing(30.0));
    let goes = |state: State| matches!(state, State::Steady(Light::Green | Light::Yellow));
    let mut all_red = 0;
    for tenth in 0..1200 {
        let now = 1_766_000_000.0 + tenth as f64 / 10.0;
        let (a, b) = (main.state(now), cross.state(now));
        assert!(!(goes(a) && goes(b)), "both go at {now}: {a:?} {b:?}");
        if !goes(a) && !goes(b) {
            all_red += 1;
        }
    }
    // A second of all red each way, each cycle of 60.
    assert_eq!(all_red, 40);
    assert_eq!(main.state(0.0), State::Steady(Light::Green));
    assert_eq!(main.state(26.0), State::Steady(Light::Yellow));
    assert_eq!(main.state(29.5), State::Steady(Light::Red));
    assert_eq!(main.state(60.0), State::Steady(Light::Green));
}

#[test]
fn turn_heads_show_arrows() {
    let fya = Head::Turn(TurnHead::FlashingYellowArrow);
    assert_eq!(
        fya.showing(State::Steady(Light::Green)),
        Some((Lamp::FlashingYellowArrow, true))
    );
    assert_eq!(
        fya.showing(State::Steady(Light::Yellow)),
        Some((Lamp::YellowArrow, false))
    );
    assert_eq!(
        fya.showing(State::Steady(Light::GreenArrow)),
        Some((Lamp::GreenArrow, false))
    );
    assert_eq!(
        Head::Through.showing(State::Steady(Light::GreenArrow)),
        Some((Lamp::Red, false))
    );
    assert_eq!(
        Head::Turn(TurnHead::Arrows).showing(State::Steady(Light::Red)),
        Some((Lamp::RedArrow, false))
    );
    assert_eq!(Head::Through.showing(State::Dark), None);
    assert_eq!(fya.lamps().len(), 4);
}

#[test]
fn a_mast_arm_signal_hangs_its_heads_at_the_clearance() {
    let mut world = World::new();
    let id = signal(
        &mut world,
        &[("Position", Value::Vector3(Vector3::new(5.0, 0.0, 2.0)))],
    );
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let children: Vec<InstanceId> = world.get(id).unwrap().children().to_vec();
    // The signal, and three lamps in each of two heads over the road and
    // one on the pole.
    assert_eq!(children.len(), 1 + 9);
    let part = |child: InstanceId| world.get(child).unwrap();
    let v = |child: InstanceId, name| {
        crate::v3(part(child).property(name).unwrap().as_vector3().unwrap())
    };
    let body = children[0];
    assert_eq!(part(body).name(), "Signal");
    let (middle, size) = (v(body, "Position"), v(body, "Size"));
    // Its foundation is in the ground at its foot; its arm reaches 26
    // units along +X.
    assert!(middle.y - size.y / 2.0 < 0.0);
    let reach = middle.x + size.x / 2.0 - 5.0;
    assert!((reach - 26.0).abs() < 0.3, "reach {reach}");
    let mut overhead = 0;
    for &lamp in &children[1..] {
        let at = v(lamp, "Position");
        assert!(at.z < 2.0, "lamps face -Z");
        if at.x > 7.0 {
            overhead += 1;
            // The green lamp, lowest of each head, is over the clearance.
            assert!(at.y > 14.4, "{} at {at}", part(lamp).name());
        }
    }
    assert_eq!(overhead, 6);
}

#[test]
fn its_lamps_light_in_turn_without_making_it_again() {
    let mut world = World::new();
    let id = signal(&mut world, &[]);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let made: Vec<InstanceId> = world.get(id).unwrap().children().to_vec();
    let start = 1_766_000_000.0 - 1_766_000_000.0_f64.rem_euclid(60.0);
    generators.run_signals(&mut world, start + 1.0, true);
    assert_eq!(lit(&world, id), vec!["GreenLamp"; 3]);
    generators.run_signals(&mut world, start + 27.0, true);
    assert_eq!(lit(&world, id), vec!["YellowLamp"; 3]);
    assert_eq!(
        world.get(id).unwrap().property("Light"),
        Some(&enum_value("TrafficSignalLight", "Yellow")),
        "a cycling signal says what it shows, in a game"
    );
    // A script takes over: it shows what it's told.
    world
        .set_property(id, "Mode", enum_value("TrafficSignalMode", "Manual"))
        .unwrap();
    world
        .set_property(id, "Light", enum_value("TrafficSignalLight", "Red"))
        .unwrap();
    generators.update(&mut world, &assets);
    assert_eq!(
        world.get(id).unwrap().children().to_vec(),
        made,
        "not made again"
    );
    generators.run_signals(&mut world, start + 27.0, true);
    assert_eq!(lit(&world, id), vec!["RedLamp"; 3]);
    // Flashing red: lit half of each second.
    world
        .set_property(id, "Mode", enum_value("TrafficSignalMode", "FlashingRed"))
        .unwrap();
    let on = start + 40.25;
    assert!(flash_on(on) && !flash_on(on + 0.5));
    generators.run_signals(&mut world, on, true);
    assert_eq!(lit(&world, id), vec!["RedLamp"; 3]);
    generators.run_signals(&mut world, on + 0.5, true);
    assert!(lit(&world, id).is_empty());
    world
        .set_property(id, "Mode", enum_value("TrafficSignalMode", "Dark"))
        .unwrap();
    generators.run_signals(&mut world, on, true);
    assert!(lit(&world, id).is_empty());
    // While editing, Light is left as it's set.
    world
        .set_property(id, "Mode", enum_value("TrafficSignalMode", "Cycle"))
        .unwrap();
    generators.run_signals(&mut world, start + 1.0, false);
    assert_eq!(lit(&world, id), vec!["GreenLamp"; 3]);
    assert_eq!(
        world.get(id).unwrap().property("Light"),
        Some(&enum_value("TrafficSignalLight", "Red"))
    );
}

#[test]
fn every_mount_and_turn_head_is_made() {
    for mount in ["MastArm", "Pedestal", "SpanWire"] {
        for turn in ["None", "Arrows", "FlashingYellowArrow"] {
            for pole_head in [true, false] {
                let mut world = World::new();
                let id = signal(
                    &mut world,
                    &[
                        ("Mount", enum_value("TrafficSignalMount", mount)),
                        ("TurnHead", enum_value("TrafficSignalTurnHead", turn)),
                        ("PoleHead", Value::Bool(pole_head)),
                        ("PreemptionDetector", Value::Bool(true)),
                        ("Backplates", Value::Bool(!pole_head)),
                    ],
                );
                let assets = Assets::new(std::env::temp_dir());
                let mut generators = Generators::default();
                let problems = generators.update(&mut world, &assets);
                assert!(problems.is_empty(), "{mount} {turn}: {problems:?}");
                let lamps = world.get(id).unwrap().children().len() - 1;
                let turn_lamps = match turn {
                    "None" => 0,
                    "Arrows" => 3,
                    _ => 4,
                };
                let want = match mount {
                    "Pedestal" => 3,
                    _ => 6 + turn_lamps + if pole_head { 3 } else { 0 },
                };
                assert_eq!(lamps, want, "{mount} {turn} {pole_head}");
                generators.run_signals(&mut world, 0.2, false);
                let heads = match mount {
                    "Pedestal" => 1,
                    _ => 2 + usize::from(turn != "None") + usize::from(pole_head),
                };
                assert_eq!(
                    lit(&world, id).len(),
                    heads,
                    "{mount} {turn}: one lamp a head"
                );
            }
        }
    }
}
