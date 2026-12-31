use super::*;
use crate::app::terrain::water_looks::looks::{default_water_look, pond_look, water_look};

/// A terrain 256 units square falling 1 in 20 along +X, with the River
/// tool picked.
fn app_with_slope(name: &str) -> (EditorApp, InstanceId, std::path::PathBuf) {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-river-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "River Test").unwrap();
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
            let world_x = placement.position.x + x as f32 * 2.0 - 128.0;
            heights[z * size_x + x] =
                placement.height_of(placement.position.y + 30.0 - world_x * 0.05);
        }
    }
    app.terrain.pick(Some(TerrainTool::River));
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

fn water_cells(app: &EditorApp, terrain: InstanceId) -> usize {
    let data = app.world.terrain(terrain).unwrap();
    data.water()
        .iter()
        .filter(|&&level| level != axcenity_core::NO_WATER)
        .count()
}

#[test]
fn clicks_then_a_double_click_dig_a_river_shown_first_and_undone_as_one_step() {
    let (mut app, terrain, folder) = app_with_slope("dig");
    let before = ground_point(&app, terrain, 30.0, -5.0).y;
    for (x, z) in [(-90.0, 10.0), (-20.0, -10.0)] {
        let point = ground_point(&app, terrain, x, z);
        app.terrain_pointer(pointer(point, true));
        app.terrain_pointer(pointer(point, false));
    }
    assert_eq!(app.terrain.river.points.len(), 2);
    let end = ground_point(&app, terrain, 80.0, 0.0);
    app.terrain_pointer(pointer(end, false));
    let ghost = app
        .river_view
        .shown(&app.terrain)
        .expect("a preview before it's dug")
        .clone();
    assert!(ghost.fits, "{}", ghost.label);
    assert!(
        ghost.label.contains("falls") && ghost.label.contains("wide"),
        "{}",
        ghost.label
    );
    assert!(!ghost.label.contains("units³"), "the earth is in the panel");
    assert!(app.terrain.river.earth.is_some_and(|(dug, _)| dug > 0.0));
    // The dashed line, where the banks meet the land, is outside them.
    assert!(!ghost.reach.is_empty());
    assert!(!ghost.outline.is_empty() && !ghost.convex);
    assert_eq!(water_cells(&app, terrain), 0, "nothing dug yet");
    // A third point, then the double-click's second click on it.
    app.terrain_pointer(pointer(end, true));
    app.terrain_pointer(pointer(end, true));
    assert!(
        app.terrain.river.points.is_empty(),
        "ready for the next river"
    );
    assert_eq!(app.terrain.tool, Some(TerrainTool::River), "still armed");
    assert!(water_cells(&app, terrain) > 100);
    let dug = ground_point(&app, terrain, 30.0, -5.0).y;
    // (A stream 8 units across: its middle about 1.7 under the water,
    // which is half a unit under the banks.)
    assert!(dug < before - 1.2, "the bed is dug in: {before} -> {dug}");
    assert_eq!(app.history.undo_label(), Some("Dig River"));
    // Its water took a pond's look, as the look was the default.
    assert_eq!(water_look(&app, terrain), pond_look());
    // And its banks were planted (`water_edge`), in the same step.
    let rules = |app: &EditorApp| {
        app.world
            .descendants(terrain)
            .into_iter()
            .filter(|&id| app.world.get(id).unwrap().class() == ClassName::ScatterRule)
            .count()
    };
    assert_eq!(rules(&app), 3);
    app.undo();
    assert_eq!(rules(&app), 0);
    assert_eq!(water_cells(&app, terrain), 0);
    assert!((ground_point(&app, terrain, 30.0, -5.0).y - before).abs() < 1e-3);
    assert_eq!(
        water_look(&app, terrain),
        default_water_look(),
        "undone with it"
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn into_the_terrains_flood_it_spreads_and_its_edge_takes_a_sand_layer() {
    let (mut app, terrain, folder) = app_with_slope("mouth");
    // Water on, standing over the low end (ground falls past 30 - 0.05x).
    let level = Placement::of(app.world.get(terrain).unwrap())
        .unwrap()
        .position
        .y
        + 27.0;
    app.world
        .set_property(terrain, "Water", Value::Bool(true))
        .unwrap();
    app.world
        .set_property(terrain, "WaterLevel", Value::Number(f64::from(level)))
        .unwrap();
    let start = ground_point(&app, terrain, -100.0, 0.0);
    let end = ground_point(&app, terrain, 110.0, 0.0);
    app.terrain.river.points.push(start);
    let made = app.river_on(terrain, Some(end));
    assert_eq!(made.flood, Some(level));
    // No layer is named for sand yet, and the Bank Mud lays itself along
    // the water by its rule, so Automatic paints nothing.
    assert_eq!(made.edge, None);
    let layers = axcenity_terrain::materials::layers(&app.world, terrain);
    app.world.set_name(layers[1], "River Sand").unwrap();
    let made = app.river_on(terrain, Some(end));
    assert_eq!(made.edge, Some(1));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn backspace_takes_back_a_point_and_esc_lets_go_before_putting_the_tool_down() {
    let (mut app, terrain, folder) = app_with_slope("keys");
    for x in [-60.0, 0.0] {
        let point = ground_point(&app, terrain, x, 0.0);
        app.terrain_pointer(pointer(point, true));
    }
    app.terrain.river.points.pop();
    assert_eq!(app.terrain.river.points.len(), 1);
    assert!(app.cancel_river(), "Esc had points to let go of");
    assert!(app.river_view.shown(&app.terrain).is_none());
    assert!(
        !app.cancel_river(),
        "nothing left: the next Esc puts the tool down"
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_river_off_the_terrain_shows_red_and_digs_nothing() {
    let (mut app, terrain, folder) = app_with_slope("off");
    // Clicked past the terrain's edge (the mouse is over the ground's
    // plane there, not the ground).
    let off = ground_point(&app, terrain, 100.0, 0.0) + Vec3::new(400.0, 0.0, 0.0);
    app.terrain.river.points.push(off);
    app.terrain_pointer(pointer(off + Vec3::new(60.0, 0.0, 0.0), false));
    let ghost = app.river_view.shown(&app.terrain).unwrap().clone();
    assert!(!ghost.fits, "{}", ghost.label);
    app.finish_river(terrain);
    assert_eq!(water_cells(&app, terrain), 0);
    assert_ne!(app.history.undo_label(), Some("Dig River"));
    std::fs::remove_dir_all(folder).unwrap();
}

/// A river drawn all inside a lake shows red with why, and adds no step
/// (2026-12-30 beginner's walk: it added a "Dig River" step that changed
/// nothing).
#[test]
fn a_river_inside_a_lake_shows_red_and_adds_no_step() {
    let (mut app, terrain, folder) = app_with_slope("in-lake");
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    // A lake 3 units deep over the middle, 60 units each way.
    let level = placement.height_of(placement.position.y + 33.0);
    let data = app.world.terrain_mut(terrain).unwrap();
    let (size_x, size_z) = data.size();
    let grounds = data.heights().to_vec();
    let water = data.water_mut_in(axcenity_core::SampleRect::new(0, 0, size_x, size_z));
    for z in 49..80 {
        for x in 49..80 {
            if grounds[z * size_x + x] < level {
                water[z * size_x + x] = level;
            }
        }
    }
    let before = app.history.undo_label().map(str::to_owned);
    for x in [-10.0, 10.0] {
        let point = ground_point(&app, terrain, x, 0.0);
        app.terrain_pointer(pointer(point, true));
        app.terrain_pointer(pointer(point, false));
    }
    let ghost = app.river_view.shown(&app.terrain).unwrap().clone();
    assert!(!ghost.fits, "{}", ghost.label);
    assert!(ghost.label.contains("in water already"), "{}", ghost.label);
    app.finish_river(terrain);
    assert_eq!(app.history.undo_label().map(str::to_owned), before);
    std::fs::remove_dir_all(folder).unwrap();
}

/// The Water step's Fill the low ground floods about a fifth of a terrain
/// whose level (0) is under all its ground, and Remove all painted water
/// takes a river's water away (its bed stays): each one undo step.
#[test]
fn fill_the_low_ground_and_remove_painted_water_are_one_step_each() {
    let (mut app, terrain, folder) = app_with_slope("fill");
    let before = app.history.undo_label().map(str::to_owned);
    // First a preview: the flood shows, but no undo step yet, and Cancel
    // puts it back (coordinator 2026-12-29).
    app.terrain_action(TerrainAction::FillLowGround(terrain));
    let previewed = flood_of(&app.world, terrain).expect("the preview shows the flood");
    assert_eq!(app.history.undo_label().map(str::to_owned), before);
    app.terrain_action(TerrainAction::CancelFill);
    assert_eq!(flood_of(&app.world, terrain), None);
    // Fill it keeps it, as one step.
    app.terrain_action(TerrainAction::FillLowGround(terrain));
    app.terrain_action(TerrainAction::KeepFill);
    let level = flood_of(&app.world, terrain).expect("the flood is on");
    assert_eq!(level, previewed);
    let cover = crate::terrain_studio::water_cover(&app.world, terrain, Some(level));
    assert!((0.15..0.3).contains(&cover.flooded), "{cover:?}");
    assert!(
        app.history
            .undo_label()
            .is_some_and(|label| label.starts_with("Fill the Low Ground")),
        "{:?}",
        app.history.undo_label()
    );
    app.undo();
    assert_eq!(flood_of(&app.world, terrain), None);
    // A river, then its water taken away.
    for (x, z) in [(-90.0, 10.0), (-20.0, -10.0), (60.0, 0.0)] {
        let point = ground_point(&app, terrain, x, z);
        app.terrain_pointer(pointer(point, true));
        app.terrain_pointer(pointer(point, false));
    }
    // The double-click's second click on the last point digs it.
    let end = ground_point(&app, terrain, 60.0, 0.0);
    app.terrain_pointer(pointer(end, true));
    let cells = water_cells(&app, terrain);
    assert!(cells > 100, "{cells}");
    let dug = ground_point(&app, terrain, 30.0, -5.0).y;
    app.terrain_action(TerrainAction::ClearPaintedWater(terrain));
    assert_eq!(water_cells(&app, terrain), 0);
    assert!((ground_point(&app, terrain, 30.0, -5.0).y - dug).abs() < 1e-3);
    assert_eq!(app.history.undo_label(), Some("Remove Painted Water"));
    app.undo();
    assert_eq!(water_cells(&app, terrain), cells);
    std::fs::remove_dir_all(folder).unwrap();
}

/// A new terrain's flat plain with a hill raised on it: Fill the low ground
/// puts the plain under shallow water, the hill an island, rather than
/// turning the flood on at the plain's own height, where it covered nothing
/// (2026-12-29 beginner's pass).
#[test]
fn filling_a_plain_with_a_hill_on_it_puts_the_plain_under_water() {
    let (mut app, terrain, folder) = app_with_slope("fill-plain");
    let data = app.world.terrain_mut(terrain).unwrap();
    let (size_x, size_z) = data.size();
    let heights = data.heights_mut_in(axcenity_core::SampleRect::new(0, 0, size_x, size_z));
    for z in 0..size_z {
        for x in 0..size_x {
            let (dx, dz) = (x as f32 - 64.0, z as f32 - 64.0);
            heights[z * size_x + x] = (0.3 - (dx * dx + dz * dz).sqrt() / 60.0).max(0.0);
        }
    }
    app.terrain_action(TerrainAction::FillLowGround(terrain));
    app.terrain_action(TerrainAction::KeepFill);
    let level = flood_of(&app.world, terrain).expect("the flood is on");
    let cover = crate::terrain_studio::water_cover(&app.world, terrain, Some(level));
    assert!(cover.flooded > 0.3 && cover.flooded < 1.0, "{cover:?}");
    std::fs::remove_dir_all(folder).unwrap();
}

/// Fill the low ground's preview counts what it would put under water that
/// was made: a part standing on the plain, not one on the hill (2026-12-30
/// beginner's walk: it drowned a lake, a river, a path and a lawn).
#[test]
fn fill_the_low_grounds_preview_says_what_it_would_drown() {
    let (mut app, terrain, folder) = app_with_slope("fill-drowns");
    let data = app.world.terrain_mut(terrain).unwrap();
    let (size_x, size_z) = data.size();
    let heights = data.heights_mut_in(axcenity_core::SampleRect::new(0, 0, size_x, size_z));
    for z in 0..size_z {
        for x in 0..size_x {
            let (dx, dz) = (x as f32 - 64.0, z as f32 - 64.0);
            heights[z * size_x + x] = (0.3 - (dx * dx + dz * dz).sqrt() / 60.0).max(0.0);
        }
    }
    let workspace = app.world.workspace();
    for (x, z) in [(-100.0, -100.0), (0.0, 0.0)] {
        let point = ground_point(&app, terrain, x, z);
        let part = app.world.create(ClassName::Part).unwrap();
        app.world.set_parent(part, Some(workspace)).unwrap();
        app.world
            .set_property(
                part,
                "Position",
                Value::Vector3(axcenity_core::Vector3::new(point.x, point.y + 1.0, point.z)),
            )
            .unwrap();
    }
    app.terrain_action(TerrainAction::FillLowGround(terrain));
    let preview = app.terrain.fill_preview.expect("a preview");
    assert_eq!(
        preview.drowns.pieces, 1,
        "the part on the plain, not the hill's"
    );
    assert_eq!(preview.drowns.water, 0);
    std::fs::remove_dir_all(folder).unwrap();
}

/// On a plain with small bumps, Fill the low ground doesn't stop in among
/// them, a film of water with the bumps out of it (it drew as a wide white
/// rim with dark blots in it, 2026-12-29): it goes over the plain.
#[test]
fn filling_a_bumpy_plain_puts_it_under_water_not_a_film_over_it() {
    let (mut app, terrain, folder) = app_with_slope("fill-bumps");
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let data = app.world.terrain_mut(terrain).unwrap();
    let (size_x, size_z) = data.size();
    let heights = data.heights_mut_in(axcenity_core::SampleRect::new(0, 0, size_x, size_z));
    // Bumps about a fifth of a unit high, and a hill.
    let bump = 0.2 / placement.size.y;
    for z in 0..size_z {
        for x in 0..size_x {
            let (dx, dz) = (x as f32 - 64.0, z as f32 - 64.0);
            let hill = (0.3 - (dx * dx + dz * dz).sqrt() / 60.0).max(0.0);
            let bumps = bump * (x as f32 * 0.7).sin() * (z as f32 * 0.5).cos();
            heights[z * size_x + x] = 0.1 + hill + bumps;
        }
    }
    let plain = placement.world_y(0.1);
    app.terrain_action(TerrainAction::FillLowGround(terrain));
    app.terrain_action(TerrainAction::KeepFill);
    let level = flood_of(&app.world, terrain).expect("the flood is on");
    assert!(level > plain + 0.2 + 0.4, "{level} over a plain at {plain}");
    let cover = crate::terrain_studio::water_cover(&app.world, terrain, Some(level));
    assert!(cover.flooded > 0.3 && cover.flooded < 1.0, "{cover:?}");
    std::fs::remove_dir_all(folder).unwrap();
}

/// Fill the low ground's preview goes back once the Water step isn't
/// shown: another step, a tool picked or the studio put away, and isn't
/// saved.
#[test]
fn fill_the_low_grounds_preview_goes_back_when_the_water_step_is_left() {
    let (mut app, terrain, folder) = app_with_slope("fill-leave");
    app.terrain.pick(None);
    app.show_terrain_studio();
    app.terrain.target = Some(terrain);
    app.terrain
        .switch_tab(crate::terrain_studio::StudioTab::Water);
    app.terrain_action(TerrainAction::FillLowGround(terrain));
    app.settle_fill_preview();
    assert!(
        flood_of(&app.world, terrain).is_some(),
        "shown on the Water step"
    );
    app.terrain
        .switch_tab(crate::terrain_studio::StudioTab::Land);
    app.settle_fill_preview();
    assert_eq!(flood_of(&app.world, terrain), None);
    assert_eq!(app.terrain.fill_preview, None);
    // Saving while it waits saves the terrain as it was.
    app.terrain
        .switch_tab(crate::terrain_studio::StudioTab::Water);
    app.terrain_action(TerrainAction::FillLowGround(terrain));
    assert!(app.save());
    assert_eq!(flood_of(&app.world, terrain), None);
    std::fs::remove_dir_all(folder).unwrap();
}

/// A river drawn inside a lake the Lake brush dug (its water just under
/// the plain, its bed lower) is all in water already too: red, and no
/// undo step (2026-12-31: it painted water over the lake's own).
#[test]
fn a_river_inside_a_dug_lake_shows_red_and_adds_no_step() {
    let (mut app, terrain, folder) = app_with_slope("in-dug-lake");
    // Flat, as a new terrain is.
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let data = app.world.terrain_mut(terrain).unwrap();
    let (size_x, size_z) = data.size();
    let flat = placement.height_of(placement.position.y + 30.0);
    data.heights_mut_in(axcenity_core::SampleRect::new(0, 0, size_x, size_z))
        .fill(flat);
    app.terrain.pick(Some(TerrainTool::Water));
    assert!(app.terrain.water_dig);
    app.terrain.brush.radius = 8.0;
    let stroke = |app: &mut EditorApp, from: Vec2, to: Vec2| {
        let steps = 8;
        for i in 0..=steps {
            let at = from.lerp(to, i as f32 / steps as f32);
            let point = ground_point(app, terrain, at.x, at.y);
            app.terrain_pointer(TerrainPointer {
                point: Some(point),
                pressed: i == 0,
                down: i < steps,
                released: i == steps,
                seconds: 1.0 / 60.0,
                ..Default::default()
            });
        }
    };
    // As a person paints one: two strokes, then over it twice more.
    stroke(&mut app, Vec2::new(-10.0, 0.0), Vec2::new(6.0, 0.0));
    stroke(&mut app, Vec2::new(-10.0, 8.0), Vec2::new(6.0, 8.0));
    stroke(&mut app, Vec2::new(-14.0, 4.0), Vec2::new(2.0, 4.0));
    stroke(&mut app, Vec2::new(-4.0, 12.0), Vec2::new(-18.0, 14.0));
    // Shift takes a bite out of its far side.
    for i in 0..=8 {
        let t = i as f32 / 8.0;
        let point = ground_point(&app, terrain, -16.0 + 8.0 * t, -6.0 - 2.0 * t);
        app.terrain_pointer(TerrainPointer {
            point: Some(point),
            pressed: i == 0,
            down: i < 8,
            released: i == 8,
            seconds: 1.0 / 60.0,
            modifiers: egui::Modifiers::SHIFT,
            ..Default::default()
        });
    }
    assert_eq!(app.history.undo_label(), Some("Remove Terrain Water"));
    // A river out of it first.
    app.terrain.pick(Some(TerrainTool::River));
    for (x, z) in [(13.0, 4.0), (30.0, 10.0), (48.0, 22.0), (68.0, 26.0)] {
        let point = ground_point(&app, terrain, x, z);
        app.terrain_pointer(pointer(point, true));
        app.terrain_pointer(pointer(point, false));
    }
    app.finish_river(terrain);
    assert_eq!(app.history.undo_label(), Some("Dig River"));
    let water_before = app.world.terrain(terrain).unwrap().water().to_vec();
    let before = app.history.undo_labels().len();
    for x in [-6.0, 2.0] {
        let point = ground_point(&app, terrain, x, 4.0);
        app.terrain_pointer(pointer(point, true));
        app.terrain_pointer(pointer(point, false));
    }
    let ghost = app.river_view.shown(&app.terrain).unwrap().clone();
    app.finish_river(terrain);
    let data = app.world.terrain(terrain).unwrap();
    let changed: Vec<(usize, f32, f32)> = water_before
        .iter()
        .zip(data.water())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, (a, b))| (i, *a, *b))
        .take(12)
        .collect();
    assert!(!ghost.fits, "{} {changed:?}", ghost.label);
    assert_eq!(app.history.undo_labels().len(), before);
    std::fs::remove_dir_all(folder).unwrap();
}
