//! A tool, not a test, for the terrain tools' engine check (check branch
//! only, never merged): makes a project with a river dug by the River tool
//! into a valley that ends in a lake, and a level pad and a ramp made by
//! the Grade tool on a hill and a tunnel mouth cut by the Tunnel Mouth tool, clicked as a person clicks them, to look at in
//! the real renderer with the player's `shoot_project`. It also writes
//! `views.txt` beside the project: the cameras for `AXCENITY_SHOT_VIEWS`,
//! placed from the ground's real heights.
//!
//! `AXCENITY_TERRAIN_CHECK=<parent folder> cargo test -p axcenity-editor
//! --bin axcenity-editor -- --ignored make_terrain_check_project`

use super::*;

/// The ground before any tool, relative to the terrain's middle: a valley
/// falling to +Z round x = -60 into a lake, rolling ground, and a hill
/// round (170, -60) for the pad and the ramp, and a steep ridge round
/// (195, 165) for the tunnel mouth.
fn valley(x: f32, z: f32) -> f32 {
    let lake = 9.0 * (-((z - 205.0) / 50.0).powi(2) - ((x + 60.0) / 120.0).powi(2)).exp();
    let hill = 16.0 * (-((x - 170.0).powi(2) + (z + 30.0).powi(2)) / 75.0f32.powi(2)).exp();
    let ridge = 30.0 * (-((x - 195.0) / 32.0).powi(2) - ((z - 165.0) / 60.0).powi(2)).exp();
    22.0 - 0.07 * z + (0.0016 * (x + 60.0).powi(2)).min(24.0) - lake
        + hill
        + ridge
        + 1.2 * (x / 13.0 + z / 29.0).sin()
        + 0.8 * (z / 17.0 - x / 37.0).cos()
}

#[test]
#[ignore = "tool: makes a project to look at the terrain tools in"]
fn make_terrain_check_project() {
    let Some(parent) = std::env::var_os("AXCENITY_TERRAIN_CHECK") else {
        eprintln!("skipped: set AXCENITY_TERRAIN_CHECK to a parent folder");
        return;
    };
    let parent = std::path::PathBuf::from(parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Terrain Check").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 512.0,
        length: 512.0,
        height: 96.0,
        samples: 513,
    });
    let terrain = app.terrain.target.expect("the new terrain is the target");
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let p = placement.position;
    {
        let data = app.world.terrain_mut(terrain).unwrap();
        let (size_x, size_z) = data.size();
        let heights = data.heights_mut_in(axcenity_core::SampleRect::new(0, 0, size_x, size_z));
        for z in 0..size_z {
            for x in 0..size_x {
                let (wx, wz) = (x as f32 - 256.0, z as f32 - 256.0);
                heights[z * size_x + x] = placement
                    .height_of(p.y + bay(wx, wz, valley(wx, wz)))
                    .clamp(0.0, 1.0);
            }
        }
    }
    app.terrain_action(TerrainAction::AddLayer(crate::terrain_studio::SAND));
    // The sand's own rule (all ground under its height) broken up, as a
    // person would, so the lake floor isn't one even sheet of it.
    let sand = *axcenity_terrain::materials::layers(&app.world, terrain)
        .last()
        .unwrap();
    app.world
        .set_property(sand, "RuleNoise", Value::Number(0.7))
        .unwrap();
    // Mud and gravel in patches over the low ground, so the lake's floor
    // is sand, mud and gravel by turns.
    let sand_top = app
        .world
        .get(sand)
        .and_then(|layer| layer.property("MaxHeight"))
        .and_then(Value::as_number)
        .unwrap();
    for (preset, strength, scale) in [
        (crate::terrain_studio::MUD, 0.8, 14.0),
        (crate::terrain_studio::GRAVEL, 0.45, 9.0),
    ] {
        app.terrain_action(TerrainAction::AddLayer(preset));
        let layer = *axcenity_terrain::materials::layers(&app.world, terrain)
            .last()
            .unwrap();
        for (name, value) in [
            ("RuleStrength", strength),
            ("RuleNoise", 1.0),
            ("NoiseScale", scale),
            ("MaxHeight", sand_top),
            ("MaxSlope", 20.0),
        ] {
            app.world
                .set_property(layer, name, Value::Number(value))
                .unwrap();
        }
    }
    // Every layer wet by the water beside it, the sea's too (PR 1719).
    for layer in axcenity_terrain::materials::layers(&app.world, terrain) {
        app.world
            .set_property(layer, "ShoreWetness", Value::Number(1.2))
            .unwrap();
    }
    let flood = p.y + 4.0;
    app.world
        .set_property(terrain, "Water", Value::Bool(true))
        .unwrap();
    app.world
        .set_property(terrain, "WaterLevel", Value::Number(f64::from(flood)))
        .unwrap();
    // The terrain's water is a lake and its river, not a sea: calm and
    // clear, as a person sets a lake (the sea is the water box below).
    for (name, value) in [("WaveHeight", 0.05), ("WaterClarity", 7.0)] {
        app.world
            .set_property(terrain, name, Value::Number(value))
            .unwrap();
    }
    let at = |app: &EditorApp, x: f32, z: f32| {
        let data = app.world.terrain(terrain).unwrap();
        Vec3::new(
            p.x + x,
            placement.ground_y(data, p.x + x, p.z + z).unwrap(),
            p.z + z,
        )
    };
    let pointer = |point: Vec3, pressed: bool, released: bool| TerrainPointer {
        point: Some(point),
        pressed,
        down: pressed,
        released,
        seconds: 1.0 / 60.0,
        ..Default::default()
    };
    let click = |app: &mut EditorApp, x: f32, z: f32| {
        let point = at(app, x, z);
        app.terrain_pointer(pointer(point, true, false));
        app.terrain_pointer(pointer(point, false, true));
    };
    // The river, clicked along the valley, double-clicked in the lake.
    app.terrain.pick(Some(TerrainTool::River));
    for (x, z) in [
        (-90.0, -244.0),
        (-36.0, -156.0),
        (-112.0, -60.0),
        (-16.0, 36.0),
        (-84.0, 124.0),
    ] {
        click(&mut app, x, z);
    }
    let end = at(&app, -58.0, 212.0);
    app.terrain_pointer(pointer(end, false, false));
    eprintln!(
        "river: {:?}",
        app.river_view.shown(&app.terrain).map(|g| g.label.clone())
    );
    click(&mut app, -58.0, 212.0);
    click(&mut app, -58.0, 212.0);
    assert_eq!(app.history.undo_label(), Some("Dig River"));
    // A level pad on the hill and a ramp up its side.
    app.terrain.pick(Some(TerrainTool::Grade));
    app.terrain.grade.shape = crate::terrain_studio::GradeShape::Pad;
    click(&mut app, 140.0, -70.0);
    click(&mut app, 196.0, -20.0);
    app.terrain.grade.shape = crate::terrain_studio::GradeShape::Ramp;
    app.terrain.grade.width = 10.0;
    click(&mut app, 110.0, 70.0);
    click(&mut app, 200.0, 20.0);
    // A tunnel mouth clicked at the foot of the ridge's west side.
    app.terrain.pick(Some(TerrainTool::Mouth));
    let mouth = at(&app, 150.0, 165.0);
    app.terrain_pointer(pointer(mouth, false, false));
    eprintln!(
        "mouth: {:?}",
        app.mouth_view.shown(&app.terrain).map(|g| g.label.clone())
    );
    click(&mut app, 150.0, 165.0);
    assert_eq!(app.history.undo_label(), Some("Cut Tunnel Mouth"));
    // A sea in the north-east corner made from a water box, not the
    // terrain's own water, lying against the land (PR 1719: it wets the
    // coast as the terrain's water does).
    let sea_top = p.y + SEA_TOP;
    let sea = app.world.create(ClassName::WaterVolume).unwrap();
    app.world
        .set_parent(sea, Some(app.world.workspace()))
        .unwrap();
    let _ = app.world.set_name(sea, "Sea");
    for (name, value) in [
        (
            "Position",
            Value::Vector3(Vector3::new(p.x + 250.0, sea_top - 15.0, p.z - 250.0)),
        ),
        ("Size", Value::Vector3(Vector3::new(260.0, 30.0, 260.0))),
    ] {
        app.world.set_property(sea, name, value).unwrap();
    }
    for line in app.output.lines() {
        eprintln!("output: {}", line.text);
    }
    assert!(app.save(), "saved");
    // Cameras from the ground's real heights.
    let g = |app: &EditorApp, x: f32, z: f32| at(app, x, z).y;
    let view = |name: &str, eye: (f32, f32, f32), look: (f32, f32, f32)| {
        format!(
            "{name}:{:.1},{:.1},{:.1}:{:.1},{:.1},{:.1}",
            p.x + eye.0,
            eye.1,
            p.z + eye.2,
            p.x + look.0,
            look.1,
            p.z + look.2
        )
    };
    let views = [
        view(
            "river-above",
            (-60.0, g(&app, -60.0, -20.0) + 260.0, -150.0),
            (-60.0, g(&app, -60.0, -20.0), -10.0),
        ),
        view(
            "bend-eye",
            (-12.0, g(&app, -12.0, -150.0) + 5.0, -150.0),
            (-50.0, g(&app, -50.0, -156.0), -160.0),
        ),
        view(
            "bend-high",
            (10.0, g(&app, -36.0, -156.0) + 30.0, -130.0),
            (-40.0, g(&app, -40.0, -156.0), -160.0),
        ),
        view(
            "waterline",
            (-100.0, g(&app, -100.0, -66.0) + 3.0, -40.0),
            (-110.0, g(&app, -110.0, -66.0), -80.0),
        ),
        view(
            "lake",
            (-10.0, g(&app, -10.0, 150.0) + 14.0, 150.0),
            (-58.0, flood, 210.0),
        ),
        view(
            "source",
            (-60.0, g(&app, -60.0, -256.0) + 10.0, -256.0),
            (-88.0, g(&app, -88.0, -226.0), -220.0),
        ),
        view(
            "pad",
            (168.0, g(&app, 168.0, -45.0) + 40.0, -140.0),
            (168.0, g(&app, 168.0, -45.0), -45.0),
        ),
        view(
            "ramp",
            (177.0, g(&app, 177.0, 84.0) + 12.0, 84.0),
            (152.0, g(&app, 152.0, 46.0), 46.0),
        ),
        view(
            "mouth",
            (126.0, g(&app, 150.0, 165.0) + 6.0, 178.0),
            (168.0, g(&app, 150.0, 165.0) + 5.0, 165.0),
        ),
        view(
            "sea",
            (150.0, g(&app, 150.0, -150.0) + 10.0, -150.0),
            (225.0, sea_top, -225.0),
        ),
        view(
            "mouth-high",
            (118.0, g(&app, 150.0, 165.0) + 40.0, 212.0),
            (165.0, g(&app, 150.0, 165.0) + 5.0, 165.0),
        ),
    ];
    std::fs::write(parent.join("views.txt"), views.join(";")).unwrap();
    eprintln!("made {} and views.txt", folder.display());
}

/// The sea's top over the terrain's middle height.
const SEA_TOP: f32 = 12.0;

/// The north-east corner (a plateau at the terrain's top) sunk into a
/// bay for the sea (`height`, the valley's ground there): its shore about
/// 85 units from the corner.
fn bay(x: f32, z: f32, height: f32) -> f32 {
    let from_corner = ((x - 256.0).powi(2) + (z + 256.0).powi(2)).sqrt();
    let t = ((190.0 - from_corner) / 150.0).clamp(0.0, 1.0);
    let sunk = t * t * (3.0 - 2.0 * t);
    if sunk <= 0.0 {
        return height;
    }
    // The plateau's top cut down to 47 over its outer fifth, so the bay's
    // rim has no step.
    let height = height + (height.min(47.0) - height) * (sunk * 5.0).min(1.0);
    let sunk = height + (SEA_TOP - 9.0 - height) * sunk;
    // A beach rising 1 in 12 from the sea's edge 100 units from the
    // corner, then steeply up to the bay's sides, so the wet band on a
    // gentle shore can be seen (no lower than the bay's floor).
    let out = from_corner - 100.0;
    let beach = SEA_TOP + out / 12.0 + 0.02 * (out - 40.0).max(0.0).powi(2);
    sunk.min(beach.max(SEA_TOP - 9.0))
}
