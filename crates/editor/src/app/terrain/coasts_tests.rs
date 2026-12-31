use super::*;

/// A terrain 256 units square falling 1 in 20 along +X, with the Coast
/// tool picked; with `sea`, its Water on at the height the ground has at
/// x = 0, so the water's edge runs along Z there.
fn app_with_shore(name: &str, sea: bool) -> (EditorApp, InstanceId, std::path::PathBuf) {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-coast-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Coast Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 256.0,
        length: 256.0,
        height: 64.0,
        samples: 129,
    });
    let terrain = app.terrain.target.expect("the new terrain is the target");
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let data = app.world.terrain_mut(terrain).unwrap();
    let (size_x, size_z) = data.size();
    let heights = data.heights_mut_in(axcenity_core::SampleRect::new(0, 0, size_x, size_z));
    for z in 0..size_z {
        for x in 0..size_x {
            let world_x = x as f32 * 2.0 - 128.0;
            heights[z * size_x + x] =
                placement.height_of(placement.position.y + 30.0 - world_x * 0.05);
        }
    }
    if sea {
        let level = f64::from(placement.position.y + 30.0);
        app.world
            .set_property(terrain, "Water", Value::Bool(true))
            .unwrap();
        app.world
            .set_property(terrain, "WaterLevel", Value::Number(level))
            .unwrap();
    }
    app.terrain.pick(Some(TerrainTool::Coast));
    (app, terrain, parent)
}

fn ground_point(app: &EditorApp, terrain: InstanceId, x: f32, z: f32) -> Vec3 {
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let data = app.world.terrain(terrain).unwrap();
    let (x, z) = (placement.position.x + x, placement.position.z + z);
    Vec3::new(x, placement.ground_y(data, x, z).unwrap(), z)
}

fn pointer(point: Vec3, pressed: bool) -> TerrainPointer {
    TerrainPointer {
        point: Some(point),
        pressed,
        down: pressed,
        seconds: 1.0 / 60.0,
        ..Default::default()
    }
}

/// Clicks along the water's edge (x = 0) from z = -80 to 80.
fn click_along(app: &mut EditorApp, terrain: InstanceId) -> Vec3 {
    for z in [-80.0, 0.0] {
        let point = ground_point(app, terrain, 0.0, z);
        app.terrain_pointer(pointer(point, true));
        app.terrain_pointer(pointer(point, false));
    }
    let end = ground_point(app, terrain, 0.0, 80.0);
    app.terrain_pointer(pointer(end, false));
    end
}

#[test]
fn clicks_then_a_double_click_shape_a_beach_shown_first_and_undone_as_one_step() {
    let (mut app, terrain, folder) = app_with_shore("beach", true);
    let before = app.world.terrain(terrain).unwrap().clone();
    let layer_names = |app: &EditorApp| -> Vec<String> {
        materials::layers(&app.world, terrain)
            .into_iter()
            .map(|layer| app.world.get(layer).unwrap().name().to_owned())
            .collect()
    };
    let layers_before = layer_names(&app);
    assert!(!layers_before.iter().any(|name| name == "Beach Sand"));
    let end = click_along(&mut app, terrain);
    let ghost = app
        .coast_view
        .shown(&app.terrain)
        .expect("a preview")
        .clone();
    assert!(ghost.fits, "{}", ghost.label);
    assert!(ghost.label.starts_with("Beach"), "{}", ghost.label);
    assert!(!ghost.outline.is_empty());
    assert!(app.terrain.coast.earth.is_some());
    assert_eq!(
        app.world.terrain(terrain).unwrap().heights(),
        before.heights()
    );
    app.terrain_pointer(pointer(end, true));
    app.terrain_pointer(pointer(end, true));
    assert_eq!(app.history.undo_label(), Some("Shape Beach"));
    assert_eq!(app.terrain.tool, Some(TerrainTool::Coast), "still armed");
    assert!(app.terrain.coast.points.is_empty());
    // The land side (-X) rises evenly from the water most of the way up,
    // then to a low dune at its width.
    let water = Placement::of(app.world.get(terrain).unwrap())
        .unwrap()
        .position
        .y
        + 30.0;
    let slope = ground_point(&app, terrain, -14.0, 0.0).y;
    let even = water + 2.5 * (14.0 / 30.0) / 0.7;
    assert!((slope - even).abs() < 0.2, "{slope}, not {even}");
    let top = ground_point(&app, terrain, -30.0, 0.0).y;
    assert!(top > water + 2.9, "a dune: {top} over {water}");
    let edge = ground_point(&app, terrain, 0.0, 0.0).y;
    assert!((edge - water).abs() < 0.2, "{edge} at {water}");
    // With no beach sand of its own, the terrain got a pale Beach Sand
    // layer, painted along the beach, in the same step.
    let names = layer_names(&app);
    let slot = names.iter().position(|name| name == "Beach Sand");
    let slot = slot.unwrap_or_else(|| panic!("a Beach Sand layer in {names:?}"));
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let data = app.world.terrain(terrain).unwrap();
    let grid = placement.to_grid(data, placement.position.x - 6.0, placement.position.z);
    let sand = data.paint()[grid.y as usize * data.size().0 + grid.x as usize][slot];
    assert!(sand > 200, "sand on the beach: {sand}");
    app.undo();
    assert_eq!(
        app.world.terrain(terrain).unwrap().heights(),
        before.heights()
    );
    assert_eq!(layer_names(&app), layers_before, "the layer goes with it");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_shingle_beach_paints_with_the_terrains_gravel() {
    let (mut app, terrain, folder) = app_with_shore("shingle", true);
    app.terrain.coast.beach = crate::terrain_studio::BeachGround::Shingle;
    let before = materials::layers(&app.world, terrain).len();
    let end = click_along(&mut app, terrain);
    app.terrain_pointer(pointer(end, true));
    app.terrain_pointer(pointer(end, true));
    let layers = materials::layers(&app.world, terrain);
    assert_eq!(layers.len(), before + 1);
    assert_eq!(app.world.get(layers[before]).unwrap().name(), "Shingle");
    // Shaped again, it paints the same layer instead of adding another.
    click_along(&mut app, terrain);
    app.terrain_pointer(pointer(end, true));
    app.terrain_pointer(pointer(end, true));
    assert_eq!(materials::layers(&app.world, terrain).len(), before + 1);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_quay_is_shaped_with_enter_and_named_for_what_it_is() {
    let (mut app, terrain, folder) = app_with_shore("quay", true);
    app.terrain.coast.shore = axcenity_terrain::coast::Shore::Quay;
    click_along(&mut app, terrain);
    let label = app.coast_view.shown(&app.terrain).unwrap().label.clone();
    assert!(label.starts_with("Quay"), "{label}");
    app.finish_coast(terrain);
    assert_eq!(app.history.undo_label(), Some("Shape Quay"));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn with_no_sea_it_makes_one_on_the_lower_side_shown_dashed_first_and_undone_as_one_step() {
    let (mut app, terrain, folder) = app_with_shore("dry", false);
    let before = app.world.terrain(terrain).unwrap().clone();
    let end = click_along(&mut app, terrain);
    let ghost = app.coast_view.shown(&app.terrain).unwrap().clone();
    assert!(ghost.fits, "{}", ghost.label);
    assert!(ghost.label.starts_with("New sea"), "{}", ghost.label);
    assert!(!ghost.reach.is_empty(), "the sea's side dashed");
    assert!(!ghost.outline.is_empty(), "the beach's band");
    assert_eq!(
        app.world.terrain(terrain).unwrap().heights(),
        before.heights(),
        "nothing changes before the double-click"
    );
    app.terrain_pointer(pointer(end, true));
    app.terrain_pointer(pointer(end, true));
    assert_eq!(app.history.undo_label(), Some("Shape Beach"));
    // The ground falls toward +X, so the sea is there: under the new
    // water out past the beach, the land side (-X) a beach up from it.
    let instance = app.world.get(terrain).unwrap();
    assert_eq!(instance.property("Water"), Some(&Value::Bool(true)));
    let water = instance
        .property("WaterLevel")
        .and_then(Value::as_number)
        .unwrap() as f32;
    let placement = Placement::of(instance).unwrap();
    let line_ground = placement.position.y + 30.0;
    assert!(
        (water - (line_ground - axcenity_terrain::sea::BELOW_LAND)).abs() < 0.1,
        "{water}"
    );
    let out = ground_point(&app, terrain, 80.0, 0.0).y;
    assert!(out < water - 6.0, "{out} under {water}");
    let inland = ground_point(&app, terrain, -14.0, 0.0).y;
    assert!(inland > water + 0.5, "{inland} over {water}");
    assert!(!no_sea(&app.world, terrain));
    // One undo puts the ground and the flood back.
    app.undo();
    assert_eq!(
        app.world.terrain(terrain).unwrap().heights(),
        before.heights()
    );
    assert!(no_sea(&app.world, terrain));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn on_a_new_flat_terrain_the_sea_goes_by_the_nearer_edge_or_the_other_side_when_swapped() {
    let parent =
        std::env::temp_dir().join(format!("axcenity-editor-coast-flat-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Coast Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 256.0,
        length: 256.0,
        height: 64.0,
        samples: 129,
    });
    let terrain = app.terrain.target.unwrap();
    // A new terrain's flood is on, under all of its ground: no sea yet.
    assert!(no_sea(&app.world, terrain));
    app.terrain.pick(Some(TerrainTool::Coast));
    let click = |app: &mut EditorApp, x: f32, z: f32, twice: bool| {
        let point = ground_point(app, terrain, x, z);
        app.terrain_pointer(pointer(point, true));
        app.terrain_pointer(pointer(point, twice));
    };
    click(&mut app, 70.0, -60.0, false);
    click(&mut app, 70.0, 60.0, false);
    let near = app.new_sea_on(terrain, None).unwrap();
    assert!(near.share < 0.4, "the strip by +X: {}", near.share);
    app.terrain.coast.swap_sea = true;
    let far = app.new_sea_on(terrain, None).unwrap();
    assert!(far.share > 0.6, "{}", far.share);
    app.terrain.coast.swap_sea = false;
    click(&mut app, 70.0, 60.0, true);
    assert_eq!(app.history.undo_label(), Some("Shape Beach"));
    assert!(ground_point(&app, terrain, 110.0, 0.0).y < near.water - 4.0);
    assert!(ground_point(&app, terrain, -60.0, 0.0).y > near.water);
    std::fs::remove_dir_all(parent).unwrap();
}

#[test]
fn along_high_ground_it_shows_red_with_why() {
    let (mut app, terrain, folder) = app_with_shore("high", true);
    for z in [-80.0, 80.0] {
        let point = ground_point(&app, terrain, -100.0, z);
        app.terrain_pointer(pointer(point, z < 0.0));
    }
    let ghost = app.coast_view.shown(&app.terrain).unwrap().clone();
    assert!(!ghost.fits, "{}", ghost.label);
    assert!(ghost.label.contains("water's edge"), "{}", ghost.label);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_cliff_builds_its_face_from_blocks_in_the_same_step_and_again_replaces_them() {
    let (mut app, terrain, folder) = app_with_shore("cliff-rocks", true);
    app.terrain.coast.shore = axcenity_terrain::coast::Shore::Cliff;
    app.terrain.coast.height = 16.0;
    let before = app.world.terrain(terrain).unwrap().clone();
    let rock_models = |app: &EditorApp| -> Vec<InstanceId> {
        let workspace = app.world.workspace();
        app.world
            .get(workspace)
            .unwrap()
            .children()
            .iter()
            .copied()
            .filter(|&id| app.world.get(id).unwrap().name() == super::coast_rocks::CLIFF_ROCKS)
            .collect()
    };
    click_along(&mut app, terrain);
    app.finish_coast(terrain);
    assert_eq!(app.history.undo_label(), Some("Shape Cliff"));
    let models = rock_models(&app);
    assert_eq!(models.len(), 1);
    let children = app.world.get(models[0]).unwrap().children().to_vec();
    let of = |class: ClassName| -> Vec<InstanceId> {
        children
            .iter()
            .copied()
            .filter(|&id| app.world.get(id).unwrap().class() == class)
            .collect()
    };
    let named = |name: &str| -> Vec<InstanceId> {
        of(ClassName::MeshPart)
            .into_iter()
            .filter(|&id| app.world.get(id).unwrap().name() == name)
            .collect()
    };
    let rocks = named("Cliff Face");
    // Grass and shrubs along the soil's edge, built-in plants.
    let plants = named("Cliff Plant");
    assert!(plants.len() >= 10, "{} plants", plants.len());
    // No stains down the surface: they read as slots.
    let streaks = of(ClassName::ProjectedDecal);
    assert!(streaks.is_empty());
    // The face drawn as one surface, not solid (so grass grows up to its
    // edge), beside see-through parts it collides as.
    let property = |id: InstanceId, name: &str| app.world.get(id).unwrap().property(name).cloned();
    assert!(
        rocks
            .iter()
            .any(|&id| property(id, "CanCollide") == Some(Value::Bool(false)))
    );
    assert!(
        rocks
            .iter()
            .any(|&id| property(id, "Transparency") == Some(Value::Number(1.0)))
    );
    // Its plants drawn no farther than the ground's grass, as there are
    // thousands of them.
    assert!(plants.iter().all(|&id| matches!(
        property(id, "DrawDistance"),
        Some(Value::Number(d)) if (200.0..=300.0).contains(&d)
    )));
    // Its turf lip beside it, not solid either and not bedded into the
    // ground as the rock is (it took the ground's look in streaks).
    let turf = named("Cliff Turf");
    assert!(!turf.is_empty());
    for &id in &turf {
        assert_eq!(property(id, "CanCollide"), Some(Value::Bool(false)));
        assert_eq!(property(id, "TerrainBlend"), Some(Value::Number(0.0)));
    }
    assert_eq!(
        rocks.len() + turf.len() + plants.len() + streaks.len(),
        children.len()
    );
    // A model or two a stretch of it, each holding many blocks.
    assert!(rocks.len() >= 2, "{} models", rocks.len());
    assert!(
        app.output
            .lines()
            .iter()
            .any(|line| line.text.contains("rock blocks")),
        "said how many blocks"
    );
    let project = app.project.as_ref().unwrap().folder.clone();
    for &plant in &plants {
        let Some(Value::String(mesh)) = app.world.get(plant).unwrap().property("MeshId") else {
            panic!("a MeshId");
        };
        assert!(project.join(mesh).is_file(), "{mesh}");
    }
    for &rock in &rocks {
        let part = app.world.get(rock).unwrap();
        let Some(Value::String(mesh)) = part.property("MeshId") else {
            panic!("a MeshId");
        };
        assert!(mesh.starts_with("assets/debris/Cliff"), "{mesh}");
        assert!(project.join(mesh).is_file(), "{mesh}");
        // On the cliff (its face runs out a little past the old
        // waterline at x = 0), not out at sea.
        let at = part
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        let x = at.x
            - Placement::of(app.world.get(terrain).unwrap())
                .unwrap()
                .position
                .x;
        // (A top block reaches back into the land behind its edge.)
        assert!(x < 25.0 && x > -40.0, "{x}");
    }
    // Shaped again, the new rocks take the old ones' place.
    click_along(&mut app, terrain);
    app.finish_coast(terrain);
    let models = rock_models(&app);
    assert_eq!(models.len(), 1);
    // (About as many models: the soil laid over the first rocks shifts
    // where the new ones' tops are found, and so where the turf, plants
    // and stains go.)
    let faces = |model: InstanceId| {
        app.world
            .get(model)
            .unwrap()
            .children()
            .iter()
            .filter(|&&id| app.world.get(id).unwrap().name() == "Cliff Face")
            .count()
    };
    let again = faces(models[0]);
    assert!(
        again.abs_diff(rocks.len()) * 3 <= rocks.len(),
        "{again} and {}",
        rocks.len()
    );
    // Each shaping undoes with its rocks.
    app.undo();
    assert_eq!(rock_models(&app).len(), 1);
    app.undo();
    assert!(rock_models(&app).is_empty());
    assert_eq!(
        app.world.terrain(terrain).unwrap().heights(),
        before.heights()
    );
    // Off, a cliff stands none.
    app.terrain.coast.rocks = false;
    click_along(&mut app, terrain);
    app.finish_coast(terrain);
    assert_eq!(app.history.undo_label(), Some("Shape Cliff"));
    assert!(rock_models(&app).is_empty());
    std::fs::remove_dir_all(folder).unwrap();
}

/// Clicks along the water's edge (x = 0) at each of `zs`, then a second
/// click on the last.
fn click_at(app: &mut EditorApp, terrain: InstanceId, zs: &[f32]) {
    for &z in zs {
        let point = ground_point(app, terrain, 0.0, z);
        app.terrain_pointer(pointer(point, true));
        app.terrain_pointer(pointer(point, false));
    }
    let end = ground_point(app, terrain, 0.0, *zs.last().unwrap());
    app.terrain_pointer(pointer(end, false));
}

#[test]
fn a_coast_shaped_beside_an_earlier_cliff_leaves_the_land_its_blocks_stand_on() {
    let (mut app, terrain, folder) = app_with_shore("cliff-beside", true);
    app.terrain.coast.shore = axcenity_terrain::coast::Shore::Cliff;
    app.terrain.coast.height = 16.0;
    click_at(&mut app, terrain, &[-90.0, -50.0, -10.0]);
    app.finish_coast(terrain);
    assert_eq!(app.history.undo_label(), Some("Shape Cliff"));
    // Its line and reach kept on its blocks' model.
    let kept = app.kept_cliffs(&[Vec2::new(1e4, 0.0), Vec2::new(1e4, 1.0)], 1.0);
    assert_eq!(kept.len(), 1);
    assert!(kept[0].curve.len() >= 2 && kept[0].reach > 10.0, "{kept:?}");
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let first = app.world.terrain(terrain).unwrap().clone();
    // Another cliff on from its end, turning out round a headland.
    click_at(&mut app, terrain, &[-14.0, 20.0, 60.0]);
    app.finish_coast(terrain);
    assert_eq!(app.history.undo_label(), Some("Shape Cliff"));
    let data = app.world.terrain(terrain).unwrap();
    let (size_x, size_z) = data.size();
    let mut inside = 0;
    for z in 0..size_z {
        for x in 0..size_x {
            let at = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            let near = axcenity_terrain::coast::distance_beside(&kept[0].curve, at)
                .is_some_and(|d| d <= kept[0].reach);
            if near {
                inside += 1;
                let i = z * size_x + x;
                assert_eq!(data.heights()[i], first.heights()[i], "{at}");
            }
        }
    }
    assert!(inside > 100);
    // Both cliffs' blocks stand.
    let models = app
        .world
        .get(app.world.workspace())
        .unwrap()
        .children()
        .iter()
        .filter(|&&id| app.world.get(id).unwrap().name() == super::coast_rocks::CLIFF_ROCKS)
        .count();
    assert_eq!(models, 2);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_coast_gives_default_water_a_coastal_seas_colour_but_keeps_a_set_one() {
    let sea = axcenity_core::water::presets::water_preset("Coastal Sea").unwrap();
    let (mut app, terrain, folder) = app_with_shore("coastal-look", true);
    let waves = app
        .world
        .get(terrain)
        .unwrap()
        .property("WaveHeight")
        .cloned();
    let end = click_along(&mut app, terrain);
    app.terrain_pointer(pointer(end, true));
    app.terrain_pointer(pointer(end, true));
    let property = |app: &EditorApp, name| app.world.get(terrain).unwrap().property(name).cloned();
    assert_eq!(
        property(&app, "DepthTint"),
        Some(Value::Number(sea.depth_tint))
    );
    let [r, g, b] = sea.color;
    assert_eq!(
        property(&app, "WaterColor"),
        Some(Value::Color3(Color3::new(r, g, b)))
    );
    assert_eq!(property(&app, "WaveHeight"), waves, "its waves stay");
    // In the same step as the shaping.
    app.undo();
    assert_eq!(property(&app, "DepthTint"), Some(Value::Number(0.0)));
    std::fs::remove_dir_all(folder).unwrap();

    // A look set by hand is kept.
    let (mut app, terrain, folder) = app_with_shore("coastal-kept", true);
    app.world
        .set_property(
            terrain,
            "WaterColor",
            Value::Color3(Color3::new(0.1, 0.1, 0.1)),
        )
        .unwrap();
    let end = click_along(&mut app, terrain);
    app.terrain_pointer(pointer(end, true));
    app.terrain_pointer(pointer(end, true));
    assert_eq!(property(&app, "DepthTint"), Some(Value::Number(0.0)));
    assert_eq!(
        property(&app, "WaterColor"),
        Some(Value::Color3(Color3::new(0.1, 0.1, 0.1)))
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_sea_look_offered_over_a_lakes_pond_look_is_one_undo_step() {
    use axcenity_core::water::presets::water_preset;
    let (pond, sea) = (
        water_preset("Pond").unwrap(),
        water_preset("Coastal Sea").unwrap(),
    );
    let (mut app, terrain, folder) = app_with_shore("sea-look", true);
    for (property, value) in pond.look() {
        app.world.set_property(terrain, property, value).unwrap();
    }
    app.terrain_action(TerrainAction::WaterLook(terrain, "Coastal Sea"));
    assert!(sea.look_matches(app.world.get(terrain).unwrap()));
    assert_eq!(
        app.history.undo_label(),
        Some("Give the Water the Coastal Sea Look")
    );
    app.undo();
    assert!(pond.look_matches(app.world.get(terrain).unwrap()));
    std::fs::remove_dir_all(folder).unwrap();
}
