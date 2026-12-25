use super::*;

/// A terrain 256 units square, flat for x > 0 and a hill rising 0.8 a
/// unit towards -X, with the Tunnel Mouth tool picked.
fn app_with_hill(name: &str) -> (EditorApp, InstanceId, std::path::PathBuf) {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-mouth-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Mouth Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 256.0,
        length: 256.0,
        height: 96.0,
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
                placement.height_of(placement.position.y + 10.0 + (-world_x).max(0.0) * 0.8);
        }
    }
    app.terrain.pick(Some(TerrainTool::Mouth));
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

#[test]
fn a_click_at_the_foot_of_a_slope_cuts_a_mouth_shown_first_and_undone_as_one_step() {
    let (mut app, terrain, folder) = app_with_hill("cut");
    // On the slope a little way up: the face goes on into the hill.
    let click = ground_point(&app, terrain, -4.0, 0.0);
    app.terrain_pointer(pointer(click, false));
    let ghost = app
        .mouth_view
        .shown(&app.terrain)
        .expect("a preview")
        .clone();
    assert!(ghost.fits, "{}", ghost.label);
    assert!(
        ghost.label.contains("wide") && ghost.label.contains("face"),
        "{}",
        ghost.label
    );
    assert!(!ghost.outline.is_empty() && !ghost.convex);
    assert!(app.terrain.mouth.earth.is_some_and(|dug| dug > 0.0));
    // Its face is uphill (-X), where the hill stands over the opening.
    let face = ghost.points[1];
    assert!(face.x < click.x - 5.0, "face at {face}, click at {click}");
    let before = app.world.terrain(terrain).unwrap().clone();
    assert!(!before.has_holes());
    app.terrain_pointer(pointer(click, true));
    let data = app.world.terrain(terrain).unwrap();
    assert!(data.has_holes(), "the opening is holed");
    assert_eq!(app.history.undo_label(), Some("Cut Tunnel Mouth"));
    assert_eq!(app.terrain.tool, Some(TerrainTool::Mouth), "still armed");
    // A lined bore behind the opening, so it isn't a hole to the sky.
    let bore = |world: &axcenity_core::World| {
        world
            .descendants_iter(world.workspace())
            .find(|&id| world.get(id).is_some_and(|i| i.name() == "Tunnel Mouth"))
    };
    let model = bore(&app.world).expect("the bore's model");
    let names: Vec<String> = app
        .world
        .get(model)
        .unwrap()
        .children()
        .iter()
        .map(|&id| app.world.get(id).unwrap().name().to_owned())
        .collect();
    for wanted in ["TunnelLining", "TunnelFloor", "TunnelEnd", "TunnelPortal"] {
        assert!(names.iter().any(|n| n == wanted), "{wanted} in {names:?}");
    }
    app.undo();
    let data = app.world.terrain(terrain).unwrap();
    assert!(!data.has_holes());
    assert_eq!(data.heights(), before.heights());
    assert!(
        bore(&app.world).is_none(),
        "the bore goes with the same undo"
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn on_flat_ground_it_shows_red_and_cuts_nothing() {
    let (mut app, terrain, folder) = app_with_hill("flat");
    let click = ground_point(&app, terrain, 60.0, 0.0);
    app.terrain_pointer(pointer(click, false));
    let ghost = app.mouth_view.shown(&app.terrain).unwrap().clone();
    assert!(!ghost.fits);
    assert!(ghost.label.contains("slope"), "{}", ghost.label);
    app.terrain_pointer(pointer(click, true));
    assert!(!app.world.terrain(terrain).unwrap().has_holes());
    assert_ne!(app.history.undo_label(), Some("Cut Tunnel Mouth"));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_bore_lines_the_opening_and_its_portal_covers_every_holed_cell() {
    let (app, terrain, folder) = app_with_hill("bore");
    let click = ground_point(&app, terrain, -4.0, 0.0);
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let data = app.world.terrain(terrain).unwrap();
    let face = mouth_from(&app.terrain.mouth, click, data, &placement).unwrap();
    let cut = mouth::plan(data, &placement, &face, OPENING_CLEAR);
    let mut data = axcenity_core::TerrainData::clone(data);
    mouth::write(&mut data, &cut);
    let data = &data;
    let pieces = bore_pieces(&face, &cut, data, &placement);
    let blocks: Vec<_> = pieces.iter().filter(|p| p.name != "TunnelWing").collect();
    // Facing +X out of the hill: turned 90°, running into -X.
    assert!(
        blocks.iter().all(|p| (p.turn - 90.0).abs() < 1e-6),
        "{pieces:?}"
    );
    // A wing each side, turned to face in toward the opening (+Z toward
    // it), its top the portal's at the portal and its outer end where the
    // cutting's side meets the ground behind the face.
    let crown = blocks
        .iter()
        .filter(|p| p.name == "TunnelPortal")
        .map(|p| p.middle.y + p.size.y / 2.0)
        .fold(f64::NEG_INFINITY, f64::max);
    let behind = blocks
        .iter()
        .filter(|p| p.name == "TunnelPortal")
        .map(|p| p.middle.x - p.size.z / 2.0)
        .fold(f64::INFINITY, f64::min)
        - 0.5;
    let wings: Vec<_> = pieces.iter().filter(|p| p.name == "TunnelWing").collect();
    let ground = |x: f64, z: f64| placement.ground_y(data, x as f32, z as f32).unwrap() as f64;
    for sign in [1.0, -1.0] {
        let side: Vec<_> = wings
            .iter()
            .filter(|p| (p.middle.z - face.at.z).signum() == sign)
            .collect();
        assert!(!side.is_empty(), "{pieces:?}");
        let toward = if sign > 0.0 { 180.0 } else { 0.0 };
        for wing in &side {
            assert!(
                (wing.turn.rem_euclid(360.0) - toward).abs() < 1e-6,
                "{wing:?}"
            );
        }
        let top = side
            .iter()
            .map(|p| p.middle.y + p.size.y / 2.0)
            .fold(f64::NEG_INFINITY, f64::max);
        assert!((top - crown).abs() < 1e-6, "{side:?}");
        // Its outer tip goes down into the ground, behind it and in front:
        // it neither hangs over the ground nor stands out of the slope.
        let tip = side
            .iter()
            .map(|p| (p.middle.z - face.at.z).abs() + p.size.z / 2.0)
            .fold(0.0, f64::max);
        let low = side
            .iter()
            .map(|p| match p.shape {
                PartType::Wedge => p.middle.y - p.size.y / 2.0,
                _ => p.middle.y + p.size.y / 2.0,
            })
            .fold(f64::INFINITY, f64::min);
        let z = face.at.z + sign * tip;
        let lowest = ground(behind, z).min(ground(face.at.x + 1.0, z));
        assert!(low <= lowest - 0.4, "top {low} at the tip, ground {lowest}");
    }
    let end = pieces.iter().find(|p| p.name == "TunnelEnd").unwrap();
    assert!((end.middle.x - (face.at.x - BORE_DEPTH - 0.25)).abs() < 1e-6);
    // Seen from the front, nothing but lining or portal round the opening:
    // every holed cell's middle is behind some piece from the floor's
    // bury to over the ground there.
    let inside = |p: &BorePiece, x: f64, z: f64, y: f64| {
        // Turned 90°: the box's Z runs along X, its X along Z.
        (x - p.middle.x).abs() <= p.size.z / 2.0 + 1e-6
            && (z - p.middle.z).abs() <= p.size.x / 2.0 + 1e-6
            && (y - p.middle.y).abs() <= p.size.y / 2.0 + 1e-6
    };
    for &(cx, cz) in &cut.holed {
        let at = placement.to_world_xz(data, Vec2::new(cx as f32 + 0.5, cz as f32 + 0.5));
        let ground = placement.world_y(data.height(cx as isize, cz as isize)) as f64;
        let (x, z) = (at.x as f64, at.y as f64);
        let opening = (z - face.at.z).abs() < face.width / 2.0 - 1e-3;
        for y in [face.at.y + face.height + 0.5, ground] {
            assert!(
                blocks.iter().any(|p| inside(p, x, z, y)),
                "cell ({cx}, {cz}) open at y {y}"
            );
        }
        if !opening {
            assert!(blocks.iter().any(|p| inside(p, x, z, face.at.y + 1.0)));
        }
    }
    std::fs::remove_dir_all(folder).unwrap();
}
