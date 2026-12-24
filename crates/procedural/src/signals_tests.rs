//! TrafficSignal: its cycle and its cross street's never both go, its
//! heads hang at the clearance asked for, its lamps light in turn, flash,
//! go dark or show what a script sets, without making it again, and every
//! mount and turn head is made. PedestrianSignal: it walks, flashes and
//! counts down with its signal. SignalCabinet: every kind stands where it
//! should, its door in front. WorkZoneDevice: every device at its real
//! height with its lamps, which flash on the signals' clock.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};

use crate::Generators;
use crate::signals::{Head, Lamp, Light, Mode, State, Timing, TurnHead, flash_on};
use crate::signs::INCH;
use glam::Vec3;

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
fn a_street_name_sign_hangs_under_the_arm_by_the_pole_and_the_heads_go_past_it() {
    let mut world = World::new();
    let plain = signal(&mut world, &[]);
    let named = signal(
        &mut world,
        &[("StreetName", Value::String("Oak Avenue".into()))],
    );
    // A name too long for a short arm.
    let short = signal(
        &mut world,
        &[
            (
                "StreetName",
                Value::String("Martin Luther King Jr Boulevard".into()),
            ),
            ("Reach", Value::Number(8.0)),
        ],
    );
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let v = |id: InstanceId, name: &str| {
        crate::v3(
            world
                .get(id)
                .unwrap()
                .property(name)
                .unwrap()
                .as_vector3()
                .unwrap(),
        )
    };
    // The heads' lamps out along the arm.
    let lamps_x = |id: InstanceId| -> Vec<f32> {
        world.get(id).unwrap().children()[1..]
            .iter()
            .map(|&c| v(c, "Position").x)
            .filter(|&x| x > 3.0)
            .collect()
    };
    // The sign's face, where it is in the world (a model's points are
    // round its middle in a unit box, scaled by its part's Size).
    let sheeting = |id: InstanceId| -> Vec<Vec3> {
        let body = world.get(id).unwrap().children()[0];
        let mesh = world.get(body).unwrap().property("MeshId").unwrap();
        let model = assets.model_blocking(mesh.as_str().unwrap()).unwrap();
        let (at, size) = (v(body, "Position"), v(body, "Size"));
        model
            .primitives
            .iter()
            .filter(|p| p.material.name == "RoadSignSheeting")
            .flat_map(|p| p.positions.clone())
            .map(|p| Vec3::from(p) * size + at)
            .collect()
    };
    assert!(sheeting(plain).is_empty());
    assert!(sheeting(short).is_empty());
    let face = sheeting(named);
    let (low, high) = face
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.x), h.max(p.x)));
    let (bottom, top) = face
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
    // 18 in high, at least 4 ft long, beginning by the pole, over the
    // heads' bottoms.
    assert!((top - bottom - 18.0 * INCH).abs() < 0.05, "{bottom} {top}");
    assert!(high - low >= 48.0 * INCH - 0.05, "{low} {high}");
    assert!(low > 0.8 && low < 2.0, "{low}");
    assert!(bottom > 14.4, "{bottom}");
    // Every head hangs past the sign.
    for x in lamps_x(named) {
        assert!(x > high + 1.0, "a head at {x} by the sign ending at {high}");
    }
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

#[test]
fn a_pedestrian_signal_walks_flashes_and_counts_down_with_its_signal() {
    use crate::signals::pedestrian::{Shown, WalkLight, WalkMode, WalkTiming};
    let walk = WalkTiming {
        mode: WalkMode::Follow,
        light: WalkLight::DontWalk,
        walk: 7.0,
    };
    let signal = timing(0.0);
    let at = |now: f64| walk.shown(Some(&signal), now);
    assert_eq!(at(1.0).walk, Some(WalkLight::Walk));
    // The hand flashes from 7 s, counting the seconds to the yellow.
    assert_eq!(
        at(7.5),
        Shown {
            walk: Some(WalkLight::FlashingDontWalk),
            countdown: Some(18)
        }
    );
    assert_eq!(at(24.2).countdown, Some(1));
    assert_eq!(at(26.0).walk, Some(WalkLight::DontWalk));
    assert_eq!(at(40.0).walk, Some(WalkLight::DontWalk));
    assert_eq!(walk.shown(None, 1.0).walk, Some(WalkLight::DontWalk));
    let flashing = Timing {
        mode: Mode::FlashingRed,
        ..signal
    };
    assert_eq!(walk.shown(Some(&flashing), 1.0).walk, None);
}

#[test]
fn a_pedestrian_signal_follows_the_signal_it_names() {
    let mut world = World::new();
    let traffic = signal(&mut world, &[]);
    let id = world.create(ClassName::PedestrianSignal).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    world
        .set_property(id, "Signal", Value::Instance(Some(traffic)))
        .unwrap();
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let names: Vec<String> = world
        .get(id)
        .unwrap()
        .children()
        .iter()
        .map(|&c| world.get(c).unwrap().name().to_owned())
        .collect();
    assert_eq!(
        names,
        ["Signal", "SymbolLamp", "CountdownLamp", "PushButton"]
    );
    // Every part has depth: the renderer squashes a part flat in any
    // direction to nothing.
    for &part in world.get(id).unwrap().children() {
        let Some(Value::Vector3(size)) = world.get(part).unwrap().property("Size") else {
            panic!("a part without a size");
        };
        assert!(size.x > 0.0 && size.y > 0.0 && size.z > 0.0, "{size:?}");
    }
    let mesh = |world: &World, name: &str| {
        let part = world
            .get(id)
            .unwrap()
            .children()
            .iter()
            .copied()
            .find(|&c| world.get(c).unwrap().name() == name)
            .unwrap();
        world
            .get(part)
            .unwrap()
            .property("MeshId")
            .and_then(Value::as_str)
            .unwrap()
            .to_owned()
    };
    let start = 1_766_000_000.0 - 1_766_000_000.0_f64.rem_euclid(60.0);
    generators.run_signals(&mut world, start + 2.0, true);
    assert!(mesh(&world, "SymbolLamp").ends_with("over-walk.glb"));
    assert!(mesh(&world, "CountdownLamp").ends_with("countdown-dark.glb"));
    generators.run_signals(&mut world, start + 10.2, true);
    assert!(mesh(&world, "SymbolLamp").ends_with("over-hand.glb"));
    assert!(mesh(&world, "CountdownLamp").ends_with("countdown-15.glb"));
    assert_eq!(
        world.get(id).unwrap().property("Light"),
        Some(&enum_value("PedestrianSignalLight", "FlashingDontWalk"))
    );
    // The flash's off half: the hand dark, the countdown still counting.
    generators.run_signals(&mut world, start + 10.7, true);
    assert!(mesh(&world, "SymbolLamp").ends_with("over-dark.glb"));
    assert!(mesh(&world, "CountdownLamp").ends_with("countdown-15.glb"));
    generators.run_signals(&mut world, start + 40.0, true);
    assert!(mesh(&world, "SymbolLamp").ends_with("over-hand.glb"));
    // Naming another signal doesn't make it again.
    let made = world.get(id).unwrap().children().to_vec();
    world
        .set_property(id, "Signal", Value::Instance(None))
        .unwrap();
    generators.update(&mut world, &assets);
    assert_eq!(world.get(id).unwrap().children().to_vec(), made);
    // The push button has a prompt for players.
    let button = made[3];
    let prompt = world.get(button).unwrap().children()[0];
    assert_eq!(
        world.get(prompt).unwrap().class(),
        ClassName::ProximityPrompt
    );
    // On a pole, without a countdown or a button.
    world
        .set_property(id, "Mount", enum_value("PedestrianSignalMount", "Pole"))
        .unwrap();
    world
        .set_property(id, "Countdown", Value::Bool(false))
        .unwrap();
    world
        .set_property(id, "Button", Value::Bool(false))
        .unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    assert_eq!(world.get(id).unwrap().children().len(), 2);
}

#[test]
fn every_signal_cabinet_stands_on_its_ground_its_door_in_front() {
    use crate::signals::cabinet::{CabinetKind, CabinetSettings, cabinet_model};
    use crate::signs::INCH;
    for kind in [
        CabinetKind::BaseMounted,
        CabinetKind::Tall,
        CabinetKind::PoleMounted,
    ] {
        for (battery_backup, service_meter) in [(false, false), (true, true)] {
            let settings = CabinetSettings {
                kind,
                battery_backup,
                service_meter,
                paint: None,
            };
            let model = cabinet_model(&settings).unwrap();
            let (center, size) = (model.center, model.size);
            let (bottom, top) = (center[1] - size[1] / 2.0, center[1] + size[1] / 2.0);
            if kind == CabinetKind::PoleMounted && !service_meter {
                // Strapped 30 inches up, nothing on the ground.
                assert!((bottom - 30.0 * INCH).abs() < 0.05, "{kind:?} {bottom}");
            } else {
                // Its pad sunk 3 inches into the ground.
                assert!((bottom + 3.0 * INCH).abs() < 0.01, "{kind:?} {bottom}");
            }
            let tall = match kind {
                CabinetKind::BaseMounted => 56.0 + 4.0,
                CabinetKind::Tall => 66.0 + 4.0,
                CabinetKind::PoleMounted => 40.0 + 30.0,
            };
            assert!((top - (tall + 1.7) * INCH).abs() < 0.05, "{kind:?} {top}");
            // Its handle stands out in front of its door (-Z).
            let front = center[2] - size[2] / 2.0;
            let door = match kind {
                CabinetKind::PoleMounted => -(16.0 + 7.5) * INCH,
                _ => -13.0 * INCH,
            };
            assert!(front < door - 1.4 * INCH, "{kind:?} {front}");
            // The battery cabinet stands on its left (+X), the meter on
            // its right (-X).
            let wide = size[0] / INCH;
            let alone = kind.size().x + 2.0;
            if battery_backup {
                assert!(wide > alone + 30.0, "{kind:?} {wide}");
            } else {
                assert!(wide < alone + 9.0, "{kind:?} {wide}");
            }
        }
    }
}

#[test]
fn a_signal_cabinet_is_one_part_made_again_when_it_changes() {
    let mut world = World::new();
    let id = world.create(ClassName::SignalCabinet).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    world
        .set_property(id, "Position", Value::Vector3(Vector3::new(5.0, 2.0, 0.0)))
        .unwrap();
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let part = |world: &World| {
        let children = world.get(id).unwrap().children().to_vec();
        assert_eq!(children.len(), 1);
        let part = world.get(children[0]).unwrap();
        assert_eq!(part.name(), "Cabinet");
        (
            part.property("MeshId")
                .and_then(Value::as_str)
                .unwrap()
                .to_owned(),
            part.property("Position")
                .and_then(Value::as_vector3)
                .unwrap(),
            part.property("Size").and_then(Value::as_vector3).unwrap(),
        )
    };
    let (mesh, at, size) = part(&world);
    // Its foot at its Position, the pad just under the ground.
    assert!((at.y - size.y / 2.0 - 2.0 + 3.0 * crate::signs::INCH).abs() < 0.01);
    assert!((at.x - 5.0).abs() < 0.2, "{at:?}");
    world
        .set_property(id, "Kind", enum_value("SignalCabinetKind", "Tall"))
        .unwrap();
    world
        .set_property(id, "Painted", Value::Bool(true))
        .unwrap();
    generators.update(&mut world, &assets);
    let (again, _, tall) = part(&world);
    assert_ne!(mesh, again);
    assert!(tall.y > size.y && tall.x < size.x, "{tall:?} {size:?}");
    let model = assets.model_blocking(&again).unwrap();
    assert!(
        model
            .primitives
            .iter()
            .all(|p| p.material.name != "CabinetAluminium"),
        "painted, not bare"
    );
}

#[test]
fn every_work_zone_device_stands_at_its_real_height_with_its_lamps() {
    use crate::signals::work_zone::{
        ArrowMode, Device, DeviceSettings, WarningLight, device_model,
    };
    use crate::signs::INCH;
    use crate::signs::faces::Kind;
    for device in Device::ALL {
        for light in [WarningLight::None, WarningLight::Flashing] {
            let settings = DeviceSettings {
                device,
                light,
                pass_left: false,
                road_closed: true,
                reflectivity: 1.0,
                arrow: ArrowMode::FlashingArrow,
                sign: Kind::RoadWorkAhead,
                message: String::new(),
                second_message: String::new(),
                speed_limit: 25,
                shown_speed: 0,
                limit_sign: false,
            };
            let (model, lamps) = device_model(&settings).unwrap();
            let (center, size) = (model.center, model.size);
            let bottom = (center[1] - size[1] / 2.0) / INCH;
            let top = (center[1] + size[1] / 2.0) / INCH;
            assert!(bottom.abs() < 0.05, "{device:?} stands at {bottom} in");
            // A handle or loop may stand a little over its height.
            let tall = device.height();
            // (A lamp's housing stands on top: measure without.)
            assert!(
                light != WarningLight::None || (top > tall - 0.5 && top < tall + 3.0),
                "{device:?} is {top} in, not {tall}"
            );
            let expected = match (device, light) {
                (Device::HazardBeacon, _) => 1,
                (_, WarningLight::None) => 0,
                (Device::Drum | Device::FoldingBarricade, _) => 1,
                (Device::TypeIIBarricade | Device::TypeIIIBarricade, _) => 2,
                _ => 0,
            };
            assert_eq!(lamps.len(), expected, "{device:?} {light:?}");
            // The lamps sit on the device, facing its front.
            for lamp in &lamps {
                assert!(lamp.at.y / INCH > tall * 0.5, "{device:?} {:?}", lamp.at);
            }
        }
    }
    // The barricade's sign is there only when asked.
    let sign = |road_closed: bool| {
        let settings = DeviceSettings {
            device: Device::TypeIIIBarricade,
            light: WarningLight::None,
            pass_left: false,
            road_closed,
            reflectivity: 1.0,
            arrow: ArrowMode::FlashingArrow,
            sign: Kind::RoadWorkAhead,
            message: String::new(),
            second_message: String::new(),
            speed_limit: 25,
            shown_speed: 0,
            limit_sign: false,
        };
        let (model, _) = device_model(&settings).unwrap();
        model
            .primitives
            .iter()
            .any(|p| p.material.name == "RoadSignSheeting")
    };
    assert!(sign(true));
    assert!(!sign(false));
}

#[test]
fn an_arrow_board_lights_its_chevrons_one_after_another() {
    let mut world = World::new();
    let id = world.create(ClassName::WorkZoneDevice).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    world
        .set_property(id, "Device", enum_value("WorkZoneDeviceKind", "ArrowBoard"))
        .unwrap();
    world
        .set_property(
            id,
            "ArrowMode",
            enum_value("WorkZoneArrowMode", "SequentialChevron"),
        )
        .unwrap();
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let children = world.get(id).unwrap().children().to_vec();
    let names: Vec<&str> = children
        .iter()
        .map(|&c| world.get(c).unwrap().name())
        .collect();
    assert_eq!(names, ["Device", "ArrowLamps", "ArrowLamps", "ArrowLamps"]);
    // The panel's bottom is 7 feet up (MUTCD 6K.04): its lamps are above.
    for &group in &children[1..] {
        let at = world
            .get(group)
            .unwrap()
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        assert!(at.y * 0.35 > 2.13, "{at:?}");
    }
    let lit = |world: &World| -> Vec<bool> {
        children[1..]
            .iter()
            .map(|&c| {
                world
                    .get(c)
                    .unwrap()
                    .property("MeshId")
                    .and_then(Value::as_str)
                    .unwrap()
                    .ends_with("-lit.glb")
            })
            .collect()
    };
    // A 1.6 second cycle in four steps: one chevron, two, three, none.
    let start = 1_766_000_000.0;
    for (at, expected) in [
        (0.1, [true, false, false]),
        (0.5, [true, true, false]),
        (0.9, [true, true, true]),
        (1.3, [false, false, false]),
        (1.7, [true, false, false]),
    ] {
        generators.run_signals(&mut world, start + at, false);
        assert_eq!(lit(&world), expected, "at {at}");
    }
    assert!(generators.next_signal_change(&world, start + 0.5).unwrap() <= 0.4);
    // Each lamp model was made, lit and dark, and the lit one glows.
    let shown = world
        .get(children[1])
        .unwrap()
        .property("MeshId")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned();
    let model = assets.model_blocking(&shown).unwrap();
    assert!(model.primitives[0].material.emissive[0] > 1.0);
    // Caution: the four corners flash together, one group.
    world
        .set_property(id, "ArrowMode", enum_value("WorkZoneArrowMode", "Caution"))
        .unwrap();
    generators.update(&mut world, &assets);
    assert_eq!(world.get(id).unwrap().children().len(), 2);
    // Any other device: no arrow lamps left behind.
    world
        .set_property(id, "Device", enum_value("WorkZoneDeviceKind", "RollUpSign"))
        .unwrap();
    generators.update(&mut world, &assets);
    assert_eq!(world.get(id).unwrap().children().len(), 1);
    assert_eq!(generators.next_signal_change(&world, start), None);
}

#[test]
fn a_message_board_shows_its_two_messages_in_turn_and_a_speed_trailer_flashes_over_the_limit() {
    let mut world = World::new();
    let id = world.create(ClassName::WorkZoneDevice).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    world
        .set_property(
            id,
            "Device",
            enum_value("WorkZoneDeviceKind", "MessageBoard"),
        )
        .unwrap();
    world
        .set_property(
            id,
            "SecondMessage",
            Value::String("LEFT|LANE|CLOSED".into()),
        )
        .unwrap();
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let children = world.get(id).unwrap().children().to_vec();
    let names: Vec<&str> = children
        .iter()
        .map(|&c| world.get(c).unwrap().name())
        .collect();
    assert_eq!(names, ["Device", "Message"]);
    let mesh = |world: &World, part| {
        world
            .get(part)
            .unwrap()
            .property("MeshId")
            .and_then(Value::as_str)
            .unwrap()
            .to_owned()
    };
    let start = 1_766_000_000.0;
    generators.run_signals(&mut world, start + 1.0, false);
    let first = mesh(&world, children[1]);
    generators.run_signals(&mut world, start + 3.5, false);
    let second = mesh(&world, children[1]);
    assert_ne!(first, second);
    generators.run_signals(&mut world, start + 6.0, false);
    assert_eq!(mesh(&world, children[1]), first);
    assert!(generators.next_signal_change(&world, start + 1.0).unwrap() <= 2.5);
    // The message glows where its letters are, and nowhere else.
    let model = assets.model_blocking(&first).unwrap();
    let face = &model.primitives[0].material;
    assert_eq!(face.name, "LedFace");
    let glow = face.emissive_texture.as_ref().unwrap();
    let lit = glow.rgba().chunks(4).filter(|p| p[0] > 0).count();
    assert!(lit > 0 && lit < glow.rgba().len() / 4 / 4, "{lit}");
    // Its bottom is 7 feet up (MUTCD 6K.02).
    let at = world
        .get(children[1])
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap();
    // (The face is 27 LEDs of 18/7 inches tall: 0.88 m to its middle.)
    assert!(at.y * 0.35 - 0.88 > 2.13, "{at:?}");
    // One message: it stays.
    world
        .set_property(id, "SecondMessage", Value::String(String::new()))
        .unwrap();
    generators.update(&mut world, &assets);
    assert_eq!(generators.next_signal_change(&world, start), None);
    // A speed trailer: nothing shown at 0, steady under the limit,
    // flashing over it.
    world
        .set_property(
            id,
            "Device",
            enum_value("WorkZoneDeviceKind", "SpeedTrailer"),
        )
        .unwrap();
    generators.update(&mut world, &assets);
    assert_eq!(world.get(id).unwrap().children().len(), 1);
    world
        .set_property(id, "ShownSpeed", Value::Number(22.0))
        .unwrap();
    generators.update(&mut world, &assets);
    let names: Vec<String> = world
        .get(id)
        .unwrap()
        .children()
        .iter()
        .map(|&c| world.get(c).unwrap().name().to_owned())
        .collect();
    assert_eq!(names, ["Device", "SpeedDisplay"]);
    assert_eq!(generators.next_signal_change(&world, start), None);
    world
        .set_property(id, "ShownSpeed", Value::Number(38.0))
        .unwrap();
    generators.update(&mut world, &assets);
    assert!(generators.next_signal_change(&world, start + 0.2).unwrap() <= 0.5);
    // Its white SPEED panel is on it, and the SPEED LIMIT sign over it
    // only when asked.
    let signs = |world: &World| {
        let device = world.get(id).unwrap().children()[0];
        let model = assets.model_blocking(&mesh(world, device)).unwrap();
        model
            .primitives
            .iter()
            .filter(|p| p.material.name == "RoadSignSheeting")
            .count()
    };
    assert_eq!(signs(&world), 1);
    world
        .set_property(id, "LimitSign", Value::Bool(true))
        .unwrap();
    generators.update(&mut world, &assets);
    assert_eq!(signs(&world), 2);
}

#[test]
fn a_drums_warning_light_flashes_with_the_signals_clock() {
    let mut world = World::new();
    let id = world.create(ClassName::WorkZoneDevice).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    world
        .set_property(id, "Device", enum_value("WorkZoneDeviceKind", "Drum"))
        .unwrap();
    world
        .set_property(id, "WarningLight", enum_value("WorkZoneLight", "Flashing"))
        .unwrap();
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let children = world.get(id).unwrap().children().to_vec();
    let names: Vec<&str> = children
        .iter()
        .map(|&c| world.get(c).unwrap().name())
        .collect();
    assert_eq!(names, ["Device", "WarningLamp"]);
    let lamp = children[1];
    let mesh = |world: &World| {
        world
            .get(lamp)
            .unwrap()
            .property("MeshId")
            .and_then(Value::as_str)
            .unwrap()
            .to_owned()
    };
    let start = 1_766_000_000.0;
    generators.run_signals(&mut world, start + 0.2, false);
    assert!(mesh(&world).ends_with("-lit.glb"), "{}", mesh(&world));
    generators.run_signals(&mut world, start + 0.7, false);
    assert!(mesh(&world).ends_with("-dark.glb"), "{}", mesh(&world));
    assert!(generators.next_signal_change(&world, start + 0.7).unwrap() <= 0.5);
    // Steady: lit all the time, and nothing to wait for.
    world
        .set_property(id, "WarningLight", enum_value("WorkZoneLight", "Steady"))
        .unwrap();
    generators.update(&mut world, &assets);
    let lamp = world.get(id).unwrap().children()[1];
    generators.run_signals(&mut world, start + 0.7, false);
    let shown = world
        .get(lamp)
        .unwrap()
        .property("MeshId")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned();
    assert!(shown.ends_with("-lit.glb"), "{shown}");
    assert_eq!(generators.next_signal_change(&world, start + 0.7), None);
    // No lights: only the drum.
    world
        .set_property(id, "WarningLight", enum_value("WorkZoneLight", "None"))
        .unwrap();
    generators.update(&mut world, &assets);
    assert_eq!(world.get(id).unwrap().children().len(), 1);
}
