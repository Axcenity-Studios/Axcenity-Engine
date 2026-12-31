//! The banks the first water on a terrain plants.

use super::*;
use crate::terrain_studio::BankPlanting;

/// A project with a flat terrain 128 by 64 units (2 units a sample) and
/// the Lake brush picked.
fn app_with_lake_brush(name: &str) -> (EditorApp, InstanceId, std::path::PathBuf) {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-banks-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Banks Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 128.0,
        length: 64.0,
        height: 32.0,
        samples: 65,
    });
    let terrain = app.terrain.target.expect("the new terrain is the target");
    app.terrain.pick(Some(TerrainTool::Water));
    app.terrain.brush.radius = 10.0;
    // Poured at a set depth over the stroke's start, not dug: these
    // check the banks and waterline of the water as it was painted.
    app.terrain.water_dig = false;
    app.terrain.water_depth = 1.0;
    (app, terrain, parent)
}

/// One Lake brush click `x` units along from the terrain's middle.
fn paint_a_pond(app: &mut EditorApp, terrain: InstanceId, x: f32) {
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let data = app.world.terrain(terrain).unwrap();
    let (x, z) = (placement.position.x + x, placement.position.z);
    let start = Vec3::new(x, placement.ground_y(data, x, z).unwrap(), z);
    let at = |pressed, released| TerrainPointer {
        point: Some(start),
        pressed,
        down: pressed,
        released,
        seconds: 1.0 / 60.0,
        ..Default::default()
    };
    app.terrain_pointer(at(true, false));
    app.terrain_pointer(at(false, true));
}

/// The names of `terrain`'s scatter rules.
fn rules(app: &EditorApp, terrain: InstanceId) -> Vec<String> {
    let instance = app.world.get(terrain).unwrap();
    instance
        .children()
        .iter()
        .filter_map(|&id| app.world.get(id))
        .filter(|child| child.class() == ClassName::ScatterRule)
        .map(|rule| rule.name().to_owned())
        .collect()
}

#[test]
fn the_first_pond_plants_its_banks_in_the_same_undo_step() {
    let (mut app, terrain, folder) = app_with_lake_brush("first");
    assert_eq!(
        crate::terrain_studio::bank_planting(&app.world, terrain),
        BankPlanting::Adds
    );
    let steps = app.history.undo_labels().len();
    paint_a_pond(&mut app, terrain, 0.0);
    assert_eq!(app.history.undo_label(), Some("Paint Terrain Water"));
    assert_eq!(
        rules(&app, terrain),
        ["Bank Stones", "Bank Sedges", "Bank Reeds"]
    );
    // Painted water's own: a sea made later gets none of them.
    let instance = app.world.get(terrain).unwrap();
    for &rule in instance.children() {
        let rule = app.world.get(rule).unwrap();
        if rule.class() != ClassName::ScatterRule {
            continue;
        }
        assert_eq!(
            rule.property("PaintedWaterOnly"),
            Some(&Value::Bool(true))
        );
    }
    // Their models are written into the project.
    let project = app.project.as_ref().unwrap().folder.clone();
    assert!(project.join("assets/plants/Cattails.glb").exists());
    assert!(project.join("assets/plants/SedgeTuft.glb").exists());
    assert!(project.join("assets/debris/RiverbedStone.glb").exists());
    // They stand along the pond's edge and nowhere else: each within a
    // few units of the brush's circle (10 units round the middle).
    let data = app.world.terrain(terrain).unwrap();
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let cell = placement.cell_size(data).x;
    let (size_x, size_z) = data.size();
    let middle = Vec2::new((size_x - 1) as f32, (size_z - 1) as f32) / 2.0 * cell;
    let mut placed = 0;
    for plant in data.generated_foliage() {
        let from_middle = (Vec2::new(plant.x, plant.z) * cell - middle).length();
        assert!(
            (5.0..=15.0).contains(&from_middle),
            "a bank plant {from_middle} units from the pond's middle"
        );
        placed += 1;
    }
    assert!(placed > 10, "{placed} plants along the banks");
    // A second pond adds no more: the rules follow all the water.
    paint_a_pond(&mut app, terrain, 35.0);
    assert_eq!(app.history.undo_labels().len(), 2 + steps);
    assert_eq!(rules(&app, terrain).len(), 3);
    assert_eq!(
        crate::terrain_studio::bank_planting(&app.world, terrain),
        BankPlanting::Planted("Bank Stones".into())
    );
    // Undoing the first pond takes its plants with it, and redo brings
    // them back.
    app.undo();
    app.undo();
    assert!(!app.world.terrain(terrain).unwrap().has_water());
    assert!(rules(&app, terrain).is_empty());
    app.redo();
    assert_eq!(rules(&app, terrain).len(), 3);
    assert!(app.world.terrain(terrain).unwrap().has_water());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn unticked_or_by_a_sea_the_banks_stay_bare() {
    let (mut app, terrain, folder) = app_with_lake_brush("bare");
    app.terrain.plant_banks = false;
    paint_a_pond(&mut app, terrain, 0.0);
    assert!(app.world.terrain(terrain).unwrap().has_water());
    assert!(rules(&app, terrain).is_empty());
    app.undo();
    // A terrain whose water has the sea's look isn't planted: the rules
    // would line its beach too.
    app.terrain.plant_banks = true;
    let sea = axcenity_core::water::presets::water_preset("Coastal Sea").unwrap();
    for (name, value) in sea.look() {
        app.world.set_property(terrain, name, value).unwrap();
    }
    assert_eq!(
        crate::terrain_studio::bank_planting(&app.world, terrain),
        BankPlanting::Sea
    );
    paint_a_pond(&mut app, terrain, 0.0);
    assert!(rules(&app, terrain).is_empty());
    std::fs::remove_dir_all(folder).unwrap();
}

/// Makes `terrain` slope up along +X by 1 in 5, 16 units high at its
/// middle, so a pond painted there has a bank.
fn slope(app: &mut EditorApp, terrain: InstanceId) -> Vec<f32> {
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let data = app.world.terrain_mut(terrain).unwrap();
    let (size_x, size_z) = data.size();
    let rect = axcenity_core::SampleRect::new(0, 0, size_x, size_z);
    let heights: Vec<f32> = (0..size_z)
        .flat_map(|z| (0..size_x).map(move |x| (x, z)))
        .map(|(x, z)| {
            let at = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            placement.height_of(16.0 + (at.x - placement.position.x) / 5.0)
        })
        .collect();
    data.heights_mut_in(rect).copy_from_slice(&heights);
    heights
}

#[test]
fn a_new_ponds_waterline_wanders_in_the_same_undo_step() {
    let (mut app, terrain, folder) = app_with_lake_brush("waterline");
    app.terrain.plant_banks = false;
    let sloped = slope(&mut app, terrain);
    paint_a_pond(&mut app, terrain, 0.0);
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let data = app.world.terrain(terrain).unwrap();
    let level = data.water_at(32, 16).expect("the pond's middle has water");
    let after = data.heights().to_vec();
    let mut moved = 0;
    for (i, (was, now)) in sloped.iter().zip(&after).enumerate() {
        let by = (now - was) * placement.size.y;
        if by == 0.0 {
            continue;
        }
        moved += 1;
        // A lake's edge moves across the bank (1 in 5 here) by up to
        // LAKE_SHIFT, the ground by that times the slope, and only within
        // LAKE_FADE across the bank of the waterline.
        use axcenity_terrain::waterline::{LAKE_FADE, LAKE_SHIFT};
        assert!(by.abs() <= LAKE_SHIFT / 5.0 + 1e-3, "sample {i} moved {by}");
        let off = (was - level).abs() * placement.size.y;
        assert!(
            off < LAKE_FADE / 5.0 + 1e-3,
            "sample {i} {off} units off the water moved"
        );
    }
    assert!(moved > 4, "{moved} samples moved");
    assert_eq!(app.history.undo_label(), Some("Paint Terrain Water"));
    app.undo();
    let data = app.world.terrain(terrain).unwrap();
    assert_eq!(data.heights(), &sloped[..]);
    assert!(!data.has_water());
    app.redo();
    assert_eq!(app.world.terrain(terrain).unwrap().heights(), &after[..]);
    // Painting over the pond again adds no water, so its bank stays.
    paint_a_pond(&mut app, terrain, 0.0);
    assert_eq!(app.world.terrain(terrain).unwrap().heights(), &after[..]);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_part_at_a_new_ponds_waterline_keeps_its_ground() {
    let (mut app, terrain, folder) = app_with_lake_brush("waterline-part");
    app.terrain.plant_banks = false;
    let sloped = slope(&mut app, terrain);
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    // A slip 6 units wide down the bank, across the waterline (5 units
    // uphill of the middle), from Z -12 to 0: half the pond's bank.
    let slip = app.world.create(ClassName::Part).unwrap();
    let workspace = app.world.workspace();
    app.world.set_parent(slip, Some(workspace)).unwrap();
    let middle = placement.position;
    for (name, value) in [
        (
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(
                middle.x + 5.0,
                17.0,
                middle.z - 6.0,
            )),
        ),
        (
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(6.0, 1.0, 12.0)),
        ),
        ("Anchored", Value::Bool(true)),
    ] {
        app.world.set_property(slip, name, value).unwrap();
    }
    app.history.seal();
    paint_a_pond(&mut app, terrain, 0.0);
    let data = app.world.terrain(terrain).unwrap();
    let (size_x, _) = data.size();
    let mut moved = 0;
    for (i, (was, now)) in sloped.iter().zip(data.heights()).enumerate() {
        if was == now {
            continue;
        }
        moved += 1;
        let at = placement.to_world_xz(data, Vec2::new((i % size_x) as f32, (i / size_x) as f32))
            - Vec2::new(middle.x, middle.z);
        let margin = PART_MARGIN;
        let under = (2.0 - margin..=8.0 + margin).contains(&at.x)
            && (-12.0 - margin..=margin).contains(&at.y);
        assert!(!under, "the ground at {at} under the slip moved");
    }
    assert!(moved > 0, "the rest of the bank moved");
    std::fs::remove_dir_all(folder).unwrap();
}
