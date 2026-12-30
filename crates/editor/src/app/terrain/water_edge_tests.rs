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
