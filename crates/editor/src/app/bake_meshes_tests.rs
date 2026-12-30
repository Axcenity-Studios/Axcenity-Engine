//! Bake as Meshes: a floor plan's building baked and each level merged into
//! one MeshPart, as one undo step, with moving or scripted parts kept.

use axcenity_core::{ClassName, InstanceId, Value};

use super::tests::copy_of_example;
use super::*;

/// The ground floor plan of the open world's first building.
fn building(app: &EditorApp) -> InstanceId {
    app.world
        .descendants(app.world.workspace())
        .into_iter()
        .find(|&id| {
            let instance = app.world.get(id).unwrap();
            instance.class() == ClassName::FloorPlan
                && instance
                    .parent()
                    .and_then(|p| app.world.get(p))
                    .map(|p| p.class())
                    != Some(ClassName::FloorPlan)
        })
        .expect("the sample has a floor plan")
}

/// Parts (any kind) in `root`, and how many of them are MeshParts.
fn parts_in(app: &EditorApp, root: InstanceId) -> (usize, usize) {
    let parts: Vec<ClassName> = app
        .world
        .descendants(root)
        .into_iter()
        .filter_map(|id| app.world.get(id).map(|i| i.class()))
        .filter(|class| class.is_base_part())
        .collect();
    let meshes = parts.iter().filter(|&&c| c == ClassName::MeshPart).count();
    (parts.len(), meshes)
}

#[test]
fn the_sample_house_bakes_as_a_few_meshes_in_one_undo_step() {
    let folder = copy_of_example("floor-plans", "bake-as-meshes");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let plan = building(&app);
    let name = app.world.get(plan).unwrap().name().to_owned();

    // Before: Bake as parts, for the numbers to compare with.
    app.bake_floor_plan(plan);
    let model = app.selected.unwrap();
    let (baked_parts, _) = parts_in(&app, model);
    let merged = app.merge_building(&folder, model).unwrap();
    eprintln!("{name}: {merged:?}");
    app.undo();
    app.generate_frame();
    let plan = building(&app);

    app.bake_floor_plan_as_meshes(plan);
    assert_eq!(
        app.history.undo_label(),
        Some(format!("Bake {name} as Meshes").as_str())
    );
    let model = app.selected.unwrap();
    let (parts, meshes) = parts_in(&app, model);
    eprintln!(
        "{name}: baked as parts {baked_parts}; as meshes {parts} objects ({meshes} MeshParts)"
    );
    assert!(
        baked_parts > 100,
        "the sample house is a real house: {baked_parts}"
    );
    assert!(parts < 40, "{parts} objects after merging");
    assert!(meshes >= 2, "each level has its own mesh: {meshes}");

    // Every merged mesh's model is saved in the project and collides as
    // its parts did.
    for id in app.world.descendants(model) {
        let instance = app.world.get(id).unwrap();
        let Some(Value::String(mesh)) = instance.property("MeshId") else {
            continue;
        };
        if !mesh.ends_with(".group.glb") {
            continue;
        }
        assert!(folder.join(mesh).exists(), "{mesh}");
        if instance.property("CanCollide").and_then(Value::as_bool) == Some(true) {
            let loaded = app.assets.model_blocking(mesh).unwrap();
            assert!(!loaded.collision.is_empty(), "{mesh} keeps its collision");
        }
    }

    // One undo brings the floor plan back.
    app.undo();
    assert!(app.world.get(model).and_then(|m| m.parent()).is_none());
    assert_eq!(building(&app), plan);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn parts_holding_a_prompt_or_not_anchored_stay_as_they_are() {
    let folder = copy_of_example("floor-plans", "bake-as-meshes-kept");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let plan = building(&app);
    app.bake_floor_plan(plan);
    let model = app.selected.unwrap();
    let parts: Vec<InstanceId> = app
        .world
        .get(model)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| app.world.get(id).unwrap().class().is_base_part())
        .collect();
    let (door, loose) = (parts[0], parts[1]);
    let prompt = app.world.create(ClassName::ProximityPrompt).unwrap();
    app.world.set_parent(prompt, Some(door)).unwrap();
    app.world
        .set_property(loose, "Anchored", Value::Bool(false))
        .unwrap();

    let merged = app.merge_building(&folder, model).unwrap();
    assert!(merged.kept >= 2, "{merged:?}");
    assert!(merged.meshes >= 1, "{merged:?}");
    for kept in [door, loose] {
        assert_eq!(app.world.get(kept).and_then(|p| p.parent()), Some(model));
    }
    assert_eq!(app.world.get(prompt).and_then(|p| p.parent()), Some(door));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_merged_house_is_walked_and_collided_with_as_its_parts_were() {
    use axcenity_core::Vector3;
    use axcenity_nav::{NavMesh, NavSettings};
    let folder = copy_of_example("floor-plans", "bake-as-meshes-nav");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let plan = building(&app);
    app.bake_floor_plan(plan);
    let model = app.selected.unwrap();
    let before = NavMesh::build(&app.world, &app.assets, NavSettings::default());
    let middles: Vec<Vector3> = (0..before.cells().len())
        .map(|i| {
            let c = before.corners(i);
            let sum = c.iter().fold(Vector3::new(0.0, 0.0, 0.0), |a, b| {
                Vector3::new(a.x + b.x, a.y + b.y, a.z + b.z)
            });
            Vector3::new(sum.x / 4.0, sum.y / 4.0 + 0.1, sum.z / 4.0)
        })
        .collect();

    app.merge_building(&folder, model).unwrap();
    let after = NavMesh::build(&app.world, &app.assets, NavSettings::default());
    // The house's own cells: its floors, stairs and landings, above the
    // ground around it (0.9 under the plan's ground).
    let house: Vec<Vector3> = middles.iter().copied().filter(|p| p.y > -0.5).collect();
    let lost = house.iter().filter(|&&p| !after.is_walkable(p)).count();
    let outside = middles.len() - house.len();
    let lost_outside = middles
        .iter()
        .filter(|p| p.y <= -0.5 && !after.is_walkable(**p))
        .count();
    eprintln!(
        "walkable cells: {} as parts, {} as meshes; of the house's {}, {lost} no longer walkable; outside, {lost_outside} of {outside}",
        before.cells().len(),
        after.cells().len(),
        house.len(),
    );
    assert!(house.len() > 1000, "{} cells in the house", house.len());
    // Hulls of the parts' corners rather than their boxes move an edge cell
    // here and there; nothing more.
    assert!(
        lost * 100 <= house.len() * 3,
        "{lost} of {} cells lost",
        house.len()
    );
    assert!(
        lost_outside * 100 <= outside,
        "{lost_outside} of {outside} cells lost outside"
    );
    let grown = after.cells().len().abs_diff(before.cells().len());
    assert!(
        grown * 100 <= before.cells().len(),
        "{} cells as parts, {} as meshes",
        before.cells().len(),
        after.cells().len()
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_merged_house_can_still_be_made_breakable() {
    let folder = copy_of_example("floor-plans", "bake-as-meshes-break");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let plan = building(&app);
    app.bake_floor_plan_as_meshes(plan);
    let model = app.selected.unwrap();
    let meshes: Vec<InstanceId> = app
        .world
        .descendants(model)
        .into_iter()
        .filter(|&id| app.world.get(id).unwrap().class() == ClassName::MeshPart)
        .collect();
    app.make_breakable(vec![model]);
    for mesh in meshes {
        let fractured = app
            .world
            .get(mesh)
            .unwrap()
            .children()
            .iter()
            .any(|&c| app.world.get(c).unwrap().class() == ClassName::Fracture);
        assert!(fractured, "each merged mesh gets a Fracture");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

/// Writes the 20-house street for the timed check on a real GPU (the
/// architecture plan's phase F): `<AXCENITY_STREET_OUT>/street-parts`, the
/// sample house baked as parts 20 times on a 5 × 4 grid, and
/// `street-meshes`, the same baked as meshes. Run each with the player's
/// `--bench 600` and compare their frame times.
#[test]
#[ignore = "writes two projects for a timed run on a GPU"]
fn writes_the_twenty_house_street_for_a_timed_run() {
    use axcenity_core::Vector3;
    let out = std::path::PathBuf::from(
        std::env::var("AXCENITY_STREET_OUT").expect("AXCENITY_STREET_OUT names a folder"),
    );
    for (kind, meshes) in [("street-parts", false), ("street-meshes", true)] {
        let scratch = copy_of_example("floor-plans", kind);
        let folder = out.join(kind);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&out).unwrap();
        let copied = std::process::Command::new("cp")
            .arg("-r")
            .arg(&scratch)
            .arg(&folder)
            .status()
            .unwrap();
        assert!(
            copied.success(),
            "copied the sample to {}",
            folder.display()
        );
        let mut app = EditorApp::new(Some(&folder));
        app.generate_frame();
        let plan = building(&app);
        if meshes {
            app.bake_floor_plan_as_meshes(plan);
        } else {
            app.bake_floor_plan(plan);
        }
        let house = app.selected.unwrap();
        let workspace = app.world.workspace();
        if let Some(ground) = app
            .world
            .get(workspace)
            .unwrap()
            .children()
            .iter()
            .copied()
            .find(|&id| app.world.get(id).unwrap().name() == "Ground")
        {
            app.world
                .set_property(
                    ground,
                    "Size",
                    Value::Vector3(Vector3::new(400.0, 1.0, 400.0)),
                )
                .unwrap();
        }
        for k in 1..20 {
            let (x, z) = ((k % 5) as f32 * 60.0 - 120.0, (k / 5) as f32 * 60.0 - 90.0);
            let copy = app.world.duplicate(house).unwrap();
            app.world.set_parent(copy, Some(workspace)).unwrap();
            for id in std::iter::once(copy).chain(app.world.descendants(copy)) {
                if let Some(Value::Vector3(p)) = app.world.get(id).unwrap().property("Position") {
                    let moved = Vector3::new(p.x + x, p.y, p.z + z);
                    app.world
                        .set_property(id, "Position", Value::Vector3(moved))
                        .unwrap();
                }
            }
        }
        assert!(app.save(), "{kind} saved");
        let (parts, _) = parts_in(&app, workspace);
        eprintln!("{kind}: {parts} parts in {}", folder.display());
    }
}

#[test]
fn a_breakable_house_bakes_with_its_pieces_saved_and_its_doors_in_their_own_groups() {
    use axcenity_core::breakable::BREAKS_WITH;

    let folder = copy_of_example("floor-plans", "bake-breakable");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let plan = building(&app);
    app.world
        .set_property(plan, "Breakable", Value::Bool(true))
        .unwrap();
    app.generate_frame();

    app.bake_floor_plan_as_meshes(plan);
    let model = app.selected.unwrap();
    let fractures: Vec<InstanceId> = app
        .world
        .descendants(model)
        .into_iter()
        .filter(|&id| app.world.get(id).unwrap().class() == ClassName::Fracture)
        .collect();
    assert!(fractures.len() > 10, "{} Fractures", fractures.len());
    let mut groups = std::collections::BTreeMap::<String, Vec<InstanceId>>::new();
    for &fracture in &fractures {
        let instance = app.world.get(fracture).unwrap();
        // Its part stays as it was (merging keeps what holds anything): a
        // Part, or a MeshPart for swept trim such as a handrail, in the
        // building's own Model.
        let part = app.world.get(instance.parent().unwrap()).unwrap();
        assert!(
            matches!(part.class(), ClassName::Part | ClassName::MeshPart),
            "{}: {:?}",
            part.name(),
            part.class()
        );
        // Its pieces are saved in the project and load as models.
        let Some(Value::String(file)) = instance.property("PiecesId") else {
            panic!("no pieces");
        };
        assert!(
            file.starts_with("assets/models/breakable-") && file.ends_with(".pieces.glb"),
            "{file}"
        );
        assert!(folder.join(file).is_file(), "{file}");
        assert!(
            app.assets
                .model_blocking(&format!("{file}#Piece1"))
                .is_some(),
            "{file}"
        );
        if let Some(Value::String(group)) = instance.attribute(BREAKS_WITH) {
            groups
                .entry(group.clone())
                .or_default()
                .push(part.parent().unwrap());
        }
    }
    // Every door's leaf has a group of its own, all in one Model.
    assert!(!groups.is_empty(), "the house has doors");
    let doors: std::collections::BTreeSet<_> = groups
        .keys()
        .map(|group| group.split('/').next().unwrap().to_owned())
        .collect();
    eprintln!("{} groups from {} doors", groups.len(), doors.len());
    for (group, holders) in &groups {
        assert!(group.contains('/'), "{group}");
        let first = holders[0];
        assert!(holders.iter().all(|&h| h == first), "{group}");
    }
}

#[test]
fn a_baked_houses_railing_guards_stay_parts_that_stop_characters() {
    use axcenity_physics::{QueryParams, raycast};
    let folder = copy_of_example("floor-plans", "bake-as-meshes-guards");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let plan = building(&app);
    app.bake_floor_plan(plan);
    let model = app.selected.unwrap();
    app.merge_building(&folder, model).unwrap();
    let guards: Vec<InstanceId> = app
        .world
        .descendants(model)
        .into_iter()
        .filter(|&id| app.world.get(id).unwrap().name() == "RailGuard")
        .collect();
    assert!(!guards.is_empty(), "the house's railings keep their guards");
    for guard in guards {
        let instance = app.world.get(guard).unwrap();
        assert_eq!(instance.class(), ClassName::Part, "not merged into a mesh");
        assert_eq!(
            instance.attribute(axcenity_core::STOPS_CHARACTERS),
            Some(&Value::Bool(true))
        );
        // Across its middle, at it alone: a character's step meets it, a
        // shot doesn't.
        let v = |name| instance.property(name).unwrap().as_vector3().unwrap();
        let (at, size, turn) = (v("Position"), v("Size"), v("Orientation"));
        let yaw = turn.y.to_radians();
        let across = axcenity_core::Vector3::new(yaw.sin(), 0.0, yaw.cos());
        let reach = size.z + 2.0;
        let from = axcenity_core::Vector3::new(
            at.x - across.x * reach / 2.0,
            at.y,
            at.z - across.z * reach / 2.0,
        );
        let way = axcenity_core::Vector3::new(across.x * reach, 0.0, across.z * reach);
        let only = |characters: bool| QueryParams {
            filter: vec![guard],
            include: true,
            respect_can_collide: true,
            respect_can_query: !characters,
            characters,
            ..QueryParams::default()
        };
        let hit = raycast(&app.world, &app.assets, from, way, &only(true));
        assert!(hit.is_some(), "a character's step meets it");
        let hit = raycast(&app.world, &app.assets, from, way, &only(false));
        assert!(hit.is_none(), "a shot passes");
    }
    let _ = std::fs::remove_dir_all(&folder);
}
