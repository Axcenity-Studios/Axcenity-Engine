//! Floor plan windows that open (like doors, `floor_plan_door_tests`): a
//! casement or awning swings its sashes out, a double-hung window slides
//! its lower sash up and a sliding one slides a sash across, each with a
//! prompt that says "Window"; fixed glass and circles stay shut with none.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use glam::Vec3;

use crate::floor_plan_tests::{assets, floor_plan, opening, square, v3_of};
use crate::{DOOR_PROMPT, DOOR_SECONDS, Generators};

/// A square house 20 across with a 4-wide, 4-tall window 10 along its
/// first wall (at z 0, the house on its +z side), of `kind`.
fn house(generators: &mut Generators, kind: &str, more: &[(&str, Value)]) -> (World, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let window = opening(&mut world, plan, walls[0], "Window");
    let kind = enum_item("PlanWindowType", kind);
    for (name, value) in [
        ("WindowType", kind),
        ("Offset", Value::Number(10.0)),
        ("Sill", Value::Number(3.0)),
    ]
    .iter()
    .chain(more)
    {
        world.set_property(window, name, value.clone()).unwrap();
    }
    assert!(generators.update(&mut world, &assets()).is_empty());
    (world, window)
}

fn enum_item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// Steps `seconds`, a frame at a time.
fn run(generators: &mut Generators, world: &mut World, seconds: f64) {
    for _ in 0..(seconds * 60.0).round() as usize {
        assert!(generators.update(world, &assets()).is_empty());
        generators.swing_doors(world, 1.0 / 60.0);
    }
}

/// Where each of `window`'s parts named Sash (or Glass) is, in order.
fn sashes(world: &World, window: InstanceId) -> Vec<Vec3> {
    world
        .get(window)
        .unwrap()
        .children()
        .iter()
        .map(|&id| world.get(id).unwrap())
        .filter(|part| matches!(part.name(), "Sash" | "Glass"))
        .map(|part| v3_of(part, "Position"))
        .collect()
}

fn prompt(world: &World, window: InstanceId) -> Option<InstanceId> {
    world
        .descendants_iter(window)
        .find(|&id| world.get(id).unwrap().name() == DOOR_PROMPT)
}

fn text(world: &World, prompt: InstanceId, name: &str) -> String {
    world
        .get(prompt)
        .unwrap()
        .property(name)
        .and_then(Value::as_str)
        .unwrap()
        .to_owned()
}

/// Opens `window` fully, returning its sashes shut and open.
fn opened(kind: &str) -> (Vec<Vec3>, Vec<Vec3>, World, InstanceId) {
    let mut generators = Generators::default();
    let (mut world, window) = house(&mut generators, kind, &[]);
    let parts = world.get(window).unwrap().children().to_vec();
    let shut = sashes(&world, window);
    world
        .set_property(window, "IsOpen", Value::Bool(true))
        .unwrap();
    run(&mut generators, &mut world, DOOR_SECONDS + 0.1);
    // Moved in place: the same parts, not made again.
    assert_eq!(world.get(window).unwrap().children(), &parts[..]);
    (shut, sashes(&world, window), world, window)
}

#[test]
fn a_window_that_opens_has_a_prompt_that_says_open_window_then_close() {
    let mut generators = Generators::default();
    let (mut world, window) = house(&mut generators, "Casement", &[]);
    let prompt = prompt(&world, window).expect("a prompt");
    assert_eq!(
        world.get(prompt).unwrap().class(),
        ClassName::ProximityPrompt
    );
    assert_eq!(text(&world, prompt, "ObjectText"), "Window");
    assert_eq!(text(&world, prompt, "ActionText"), "Open");
    world
        .set_property(window, "IsOpen", Value::Bool(true))
        .unwrap();
    run(&mut generators, &mut world, 0.05);
    assert_eq!(text(&world, prompt, "ActionText"), "Close");
}

#[test]
fn fixed_and_circle_windows_stay_shut_without_a_prompt() {
    for (kind, more) in [
        ("Fixed", vec![]),
        (
            "Casement",
            vec![("Top", enum_item("PlanOpeningTop", "Circle"))],
        ),
    ] {
        let mut generators = Generators::default();
        let (mut world, window) = house(&mut generators, kind, &more);
        assert!(prompt(&world, window).is_none(), "{kind} {more:?}");
        let shut = sashes(&world, window);
        world
            .set_property(window, "IsOpen", Value::Bool(true))
            .unwrap();
        run(&mut generators, &mut world, DOOR_SECONDS + 0.1);
        assert_eq!(sashes(&world, window), shut, "{kind} {more:?}");
    }
}

#[test]
fn a_casement_swings_its_sash_out_of_the_house() {
    let (shut, open, ..) = opened("Casement");
    let middle = |at: &[Vec3]| at.iter().sum::<Vec3>() / at.len() as f32;
    // The house is on +z: out is -z.
    assert!(
        middle(&open).z < middle(&shut).z - 1.0,
        "{:?} -> {:?}",
        middle(&shut),
        middle(&open)
    );
}

#[test]
fn an_awning_swings_its_bottom_out_less_far_than_a_casement() {
    let (shut, open, ..) = opened("Awning");
    let lowest = |at: &[Vec3]| at.iter().copied().fold(Vec3::INFINITY, Vec3::min);
    let (shut, open) = (lowest(&shut), lowest(&open));
    // Its bottom swings out and up, not past level with its hinge.
    assert!(open.z < shut.z - 0.5, "{shut:?} -> {open:?}");
    assert!(open.y > shut.y + 0.2, "{shut:?} -> {open:?}");
}

#[test]
fn a_double_hung_window_slides_its_lower_sash_up_and_a_sliding_one_slides_across() {
    let (shut, open, ..) = opened("DoubleHung");
    let moved: Vec<Vec3> = shut.iter().zip(&open).map(|(a, b)| *b - *a).collect();
    // The top sash stays; the bottom one goes up, and nothing goes out.
    assert!(moved.iter().any(|m| m.length() < 1e-4), "{moved:?}");
    assert!(moved.iter().any(|m| m.y > 1.0), "{moved:?}");
    assert!(moved.iter().all(|m| m.x.abs() < 1e-4 && m.z.abs() < 1e-4));

    let (shut, open, ..) = opened("Sliding");
    let moved: Vec<Vec3> = shut.iter().zip(&open).map(|(a, b)| *b - *a).collect();
    assert!(moved.iter().any(|m| m.length() < 1e-4), "{moved:?}");
    assert!(moved.iter().any(|m| m.x.abs() > 1.0), "{moved:?}");
    assert!(moved.iter().all(|m| m.y.abs() < 1e-4 && m.z.abs() < 1e-4));
}

#[test]
fn an_open_window_lets_light_and_sound_through() {
    let (.., world, window) = opened("Sliding");
    let plan =
        crate::floor_plan::Plan::of(&world, crate::floor_plan::plan_of(&world, window).unwrap())
            .unwrap();
    let opening = plan.openings.iter().find(|o| o.id == window).unwrap();
    assert!(crate::floor_plan::aperture(opening) > 0.3);
}

/// `window`'s parts named one of `names`: where each is and whether it
/// collides.
fn named(world: &World, window: InstanceId, names: &[&str]) -> Vec<(String, Vec3, bool)> {
    world
        .get(window)
        .unwrap()
        .children()
        .iter()
        .map(|&id| world.get(id).unwrap())
        .filter(|part| names.contains(&part.name()))
        .map(|part| {
            let collides = part.property("CanCollide") != Some(&Value::Bool(false));
            (part.name().to_owned(), v3_of(part, "Position"), collides)
        })
        .collect()
}

#[test]
fn curtains_hang_inside_in_folds_and_a_blind_in_the_frame_and_neither_collides() {
    let mut generators = Generators::default();
    let dressing = |item: &str| [("Dressing", enum_item("PlanWindowDressing", item))];
    let (world, window) = house(&mut generators, "DoubleHung", &dressing("Curtains"));
    let curtains = named(&world, window, &["Curtain", "CurtainRod"]);
    let folds = curtains
        .iter()
        .filter(|(name, ..)| name == "Curtain")
        .count();
    assert!(folds >= 6, "two curtains in folds: {curtains:?}");
    // Inside the house (+z), clear of the stool, either side of the
    // window's middle and over its top.
    for (name, at, collides) in &curtains {
        assert!(at.z > 0.9, "{name} {at}");
        assert!(!collides, "{name}");
    }
    assert!(curtains.iter().any(|(_, at, _)| at.x < 9.0));
    assert!(curtains.iter().any(|(_, at, _)| at.x > 11.0));
    let rod = curtains
        .iter()
        .find(|(name, ..)| name == "CurtainRod")
        .unwrap();
    assert!(rod.1.y > 3.0 + 4.0, "the rod over the hole: {rod:?}");
    // Something stays open between them: no fold over the middle.
    assert!(
        curtains
            .iter()
            .all(|(name, at, _)| name != "Curtain" || (at.x - 10.0).abs() > 0.5),
        "{curtains:?}"
    );

    let (world, window) = house(&mut generators, "DoubleHung", &dressing("Blinds"));
    let blind = named(&world, window, &["Blind", "BlindBox", "BlindBar"]);
    assert_eq!(blind.len(), 3, "{blind:?}");
    for (name, at, collides) in &blind {
        assert!(at.z > 0.0 && at.z < 0.75, "inside the frame: {name} {at}");
        assert!((at.x - 10.0).abs() < 0.01, "{name} {at}");
        assert!(at.y > 3.0 && at.y < 7.0, "{name} {at}");
        assert!(!collides, "{name}");
    }

    let (world, window) = house(&mut generators, "DoubleHung", &[]);
    assert!(
        named(
            &world,
            window,
            &["Curtain", "CurtainRod", "Blind", "BlindBox"]
        )
        .is_empty()
    );
}

#[test]
fn mixed_windows_each_get_their_own_and_keep_it() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let mixed = enum_item("PlanWindowDressing", "Mixed");
    let mut windows = Vec::new();
    for wall in &walls {
        for offset in [4.0, 10.0, 16.0] {
            let window = opening(&mut world, plan, *wall, "Window");
            for (name, value) in [
                ("Offset", Value::Number(offset)),
                ("Width", Value::Number(3.0)),
                ("Dressing", mixed.clone()),
            ] {
                world.set_property(window, name, value).unwrap();
            }
            windows.push(window);
        }
    }
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets()).is_empty());
    let what = |world: &World| -> Vec<(usize, usize)> {
        windows
            .iter()
            .map(|&window| {
                (
                    named(world, window, &["Curtain"]).len(),
                    named(world, window, &["Blind"]).len(),
                )
            })
            .collect()
    };
    let first = what(&world);
    let curtained = first.iter().filter(|(c, _)| *c > 0).count();
    let blinded = first.iter().filter(|(_, b)| *b > 0).count();
    let bare = first.iter().filter(|(c, b)| *c == 0 && *b == 0).count();
    assert!(curtained > 0 && blinded > 0 && bare > 0, "{first:?}");
    // The same each time the house is made: once more, from nothing.
    let mut fresh = Generators::default();
    assert!(fresh.update(&mut world, &assets()).is_empty());
    assert_eq!(what(&world), first);
}
