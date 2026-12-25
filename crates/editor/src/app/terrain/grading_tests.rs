use super::*;

fn app_with_terrain(name: &str) -> (EditorApp, InstanceId, std::path::PathBuf) {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-grade-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Grade Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 128.0,
        length: 128.0,
        height: 32.0,
        samples: 65,
    });
    let terrain = app.terrain.target.expect("the new terrain is the target");
    app.terrain.pick(Some(TerrainTool::Grade));
    (app, terrain, parent)
}

fn at(point: Vec3, pressed: bool, down: bool, released: bool) -> TerrainPointer {
    TerrainPointer {
        point: Some(point),
        pressed,
        down,
        released,
        seconds: 1.0 / 60.0,
        ..Default::default()
    }
}

/// A click at `point`: pressed, then let go on the same spot.
fn click(app: &mut EditorApp, point: Vec3) {
    app.terrain_pointer(at(point, true, true, false));
    app.terrain_pointer(at(point, false, false, true));
}

fn hover(app: &mut EditorApp, point: Vec3) {
    app.terrain_pointer(at(point, false, false, false));
}

fn ground(app: &EditorApp, terrain: InstanceId, x: f32, z: f32) -> f32 {
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    placement
        .ground_y(app.world.terrain(terrain).unwrap(), x, z)
        .unwrap()
}

#[test]
fn two_clicks_make_a_ramp_shown_first_and_undone_as_one_step() {
    let (mut app, terrain, folder) = app_with_terrain("ramp");
    app.terrain.grade.width = 8.0;
    // The ground is flat at 0; the ramp climbs from 0 to 6.
    click(&mut app, Vec3::new(-30.0, 0.0, 0.0));
    assert!(app.terrain.grade.start.is_some(), "the first point is down");
    hover(&mut app, Vec3::new(30.0, 6.0, 0.0));
    let ghost = app
        .grade_view
        .shown(&app.terrain)
        .expect("a preview before the click")
        .clone();
    assert!(ghost.fits, "{}", ghost.label);
    assert!(!ghost.outline.is_empty() && !ghost.reach.is_empty());
    assert!(ghost.label.contains("% up"), "{}", ghost.label);
    // Nothing has changed yet.
    assert!(ground(&app, terrain, 30.0, 0.0).abs() < 1e-3);
    click(&mut app, Vec3::new(30.0, 6.0, 0.0));
    assert!(app.terrain.grade.start.is_none(), "ready for the next ramp");
    assert_eq!(
        app.terrain.tool,
        Some(TerrainTool::Grade),
        "the tool stays armed"
    );
    assert!((ground(&app, terrain, 0.0, 0.0) - 3.0).abs() < 0.1);
    assert!((ground(&app, terrain, 30.0, 0.0) - 6.0).abs() < 0.1);
    assert_eq!(app.history.undo_label(), Some("Grade Ramp"));
    app.undo();
    assert!(ground(&app, terrain, 0.0, 0.0).abs() < 1e-3);
    assert!(ground(&app, terrain, 30.0, 0.0).abs() < 1e-3);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_drag_makes_a_level_pad_at_its_height() {
    let (mut app, terrain, folder) = app_with_terrain("pad");
    app.terrain.grade.shape = GradeShape::Pad;
    app.terrain.grade.pad_from_click = false;
    app.terrain.grade.pad_height = 4.0;
    let (a, b) = (Vec3::new(-10.0, 0.0, -8.0), Vec3::new(10.0, 0.0, 8.0));
    app.terrain_pointer(at(a, true, true, false));
    app.terrain_pointer(at(b, false, true, false));
    app.terrain_pointer(at(b, false, false, true));
    for (x, z) in [(0.0, 0.0), (-8.0, -6.0), (8.0, 6.0)] {
        assert!((ground(&app, terrain, x, z) - 4.0).abs() < 0.05);
    }
    // The fill's sides come down at 1 in 2: 4 units up, gone by 9 out.
    assert!(ground(&app, terrain, 0.0, 8.0 + 4.0) > 1.0);
    assert!(ground(&app, terrain, 0.0, 8.0 + 10.0).abs() < 0.05);
    assert_eq!(app.history.undo_label(), Some("Grade Level Pad"));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_pad_is_halfway_between_its_corners_ground_unless_typed() {
    let mut tool = GradeTool {
        shape: GradeShape::Pad,
        start: Some(Vec3::new(0.0, 2.0, 0.0)),
        ..GradeTool::default()
    };
    let height = |tool: &GradeTool| match tool.grade_to(Vec3::new(10.0, 6.0, 10.0)) {
        Ok(Grade {
            footprint: Footprint::Boxes { height, .. },
            ..
        }) => height,
        other => panic!("{other:?}"),
    };
    assert_eq!(height(&tool), 4.0);
    tool.pad_from_click = false;
    tool.pad_height = 9.0;
    assert_eq!(height(&tool), 9.0);
}

#[test]
fn the_dashed_line_is_where_the_new_slopes_meet_the_land() {
    let (mut app, _terrain, folder) = app_with_terrain("reach");
    app.terrain.grade.shape = GradeShape::Pad;
    app.terrain.grade.pad_from_click = false;
    app.terrain.grade.pad_height = 3.0;
    // A pad 3 up on flat ground: its fill comes down at 1 in 2, so it
    // meets the ground about 6 out (a little more for the rounded toe),
    // not the whole way the sides could reach.
    click(&mut app, Vec3::new(-10.0, 0.0, -10.0));
    hover(&mut app, Vec3::new(10.0, 0.0, 10.0));
    let ghost = app.grade_view.shown(&app.terrain).unwrap().clone();
    assert!(!ghost.reach.is_empty());
    for point in &ghost.reach {
        let past = (Vec2::new(point.x.abs(), point.z.abs()) - 10.0)
            .max(Vec2::ZERO)
            .length();
        assert!((4.5..=8.5).contains(&past), "{point:?} is {past} out");
    }
    let (dug, built) = app.terrain.grade.earth.expect("the panel's amounts");
    assert!(dug < 1.0 && built > 1000.0, "{dug} {built}");
    assert!(!ghost.label.contains("units³"), "{}", ghost.label);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn esc_lets_go_of_the_first_point_before_it_puts_the_tool_down() {
    let (mut app, _terrain, folder) = app_with_terrain("esc");
    click(&mut app, Vec3::new(-10.0, 0.0, 0.0));
    assert!(app.cancel_grade(), "Esc had a first point to let go of");
    assert!(app.terrain.grade.start.is_none());
    assert!(app.grade_view.shown(&app.terrain).is_none());
    assert!(
        !app.cancel_grade(),
        "nothing left: the next Esc puts the tool down"
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_ramp_too_short_or_too_high_shows_red_and_says_why() {
    let (mut app, terrain, folder) = app_with_terrain("red");
    click(&mut app, Vec3::new(0.0, 0.0, 0.0));
    hover(&mut app, Vec3::new(0.3, 0.0, 0.0));
    let ghost = app.grade_view.shown(&app.terrain).unwrap().clone();
    assert!(
        !ghost.fits && ghost.label.starts_with("Too short"),
        "{}",
        ghost.label
    );
    // The terrain is 32 high from Y = 0 at its flat ground... its range
    // runs from its bottom; a ramp to 500 is far past its top.
    hover(&mut app, Vec3::new(40.0, 500.0, 0.0));
    let ghost = app.grade_view.shown(&app.terrain).unwrap().clone();
    assert!(!ghost.fits, "{}", ghost.label);
    assert!(ghost.label.contains("top or bottom"), "{}", ghost.label);
    let _ = terrain;
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn labels_round_lengths_and_earth_to_what_reads_easily() {
    use axcenity_core::units::LengthUnit;
    use axcenity_editor_kit::lengths;
    lengths::showing(LengthUnit::Units, || {
        assert_eq!(length_label(248.209), "248.2");
        assert_eq!(volume_label(24122.44), "24122 units³");
        assert_eq!(volume_label(0.25), "0.3 units³");
    });
    lengths::showing(LengthUnit::Metres, || {
        // 100 units are 35 m.
        assert_eq!(length_label(100.13), "35 m");
    });
}
