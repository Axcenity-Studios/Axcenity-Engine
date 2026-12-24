//! Drawings to trace over: a DXF floor plan imported under a level at its
//! real size, its lines shown and given to the wall tools to snap to, a
//! hidden layer left out, one undo step, and a broken file refused with
//! nothing changed.

use axcenity_core::units::UNITS_PER_METRE;
use axcenity_core::{ClassName, InstanceId, Value};
use axcenity_render::glam::Vec2;

use super::floor_plan_underlay::{DRAWINGS_FOLDER, UnderlaySettings};
use super::tests::copy_of_example;
use super::*;

/// One DXF group: its code and value lines.
fn group(out: &mut String, code: i32, value: impl std::fmt::Display) {
    out.push_str(&format!("{code}\n{value}\n"));
}

/// A plain-text DXF in millimetres: a 6 m by 4 m outline on WALLS and a
/// table on FURNITURE, as LINEs.
fn drawing() -> String {
    let mut out = String::new();
    for (code, value) in [(0, "SECTION"), (2, "HEADER"), (9, "$INSUNITS")] {
        group(&mut out, code, value);
    }
    group(&mut out, 70, 4);
    for (code, value) in [(0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")] {
        group(&mut out, code, value);
    }
    let mut line = |layer: &str, a: (f64, f64), b: (f64, f64)| {
        group(&mut out, 0, "LINE");
        group(&mut out, 8, layer);
        for (code, value) in [
            (10, a.0),
            (20, a.1),
            (30, 0.0),
            (11, b.0),
            (21, b.1),
            (31, 0.0),
        ] {
            group(&mut out, code, value);
        }
    };
    let corners = [(0.0, 0.0), (6000.0, 0.0), (6000.0, 4000.0), (0.0, 4000.0)];
    for i in 0..4 {
        line("WALLS", corners[i], corners[(i + 1) % 4]);
    }
    line("FURNITURE", (2500.0, 1500.0), (3500.0, 1500.0));
    group(&mut out, 0, "ENDSEC");
    group(&mut out, 0, "EOF");
    out
}

fn ground_floor(app: &EditorApp) -> InstanceId {
    app.world
        .descendants(app.world.workspace())
        .into_iter()
        .find(|&id| app.world.get(id).unwrap().class() == ClassName::FloorPlan)
        .expect("the sample has a floor plan")
}

fn underlays_of(app: &EditorApp, plan: InstanceId) -> Vec<InstanceId> {
    app.world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| app.world.get(id).unwrap().class() == ClassName::PlanUnderlay)
        .collect()
}

#[test]
fn a_dxf_plan_lies_under_the_level_at_its_real_size_and_its_lines_snap() {
    let folder = copy_of_example("floor-plans", "underlay-import");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let plan = ground_floor(&app);
    let source = std::env::temp_dir().join(format!("axcenity-underlay-{}", std::process::id()));
    std::fs::create_dir_all(&source).unwrap();
    let file = source.join("Ground Floor.dxf");
    std::fs::write(&file, drawing()).unwrap();

    let id = app.import_underlay(plan, &file).expect("imported");
    assert_eq!(app.world.get(id).unwrap().parent(), Some(plan));
    let settings = UnderlaySettings::of(&app.world, id).unwrap();
    assert!(
        settings.file.starts_with(DRAWINGS_FOLDER),
        "{}",
        settings.file
    );
    assert!(
        folder.join(&settings.file).is_file(),
        "copied into the project"
    );
    let mm = 0.001 * UNITS_PER_METRE as f32;
    assert!(
        (settings.scale - mm).abs() < 1e-6,
        "millimetres: {}",
        settings.scale
    );

    // 6 m across on the plan, centred on its origin, top of the page away
    // from +Y.
    let a = settings.to_plan([0.0, 0.0]);
    let b = settings.to_plan([6000.0, 4000.0]);
    assert!(((b.x - a.x) - 6.0 * UNITS_PER_METRE as f32).abs() < 1e-3);
    assert!(b.y < a.y, "up the page is away from +Y");
    assert!(
        ((a + b) / 2.0).length() < 1e-3,
        "centred: {:?}",
        (a + b) / 2.0
    );

    // Shown, and given to the wall tools while the level is edited.
    app.selected = Some(plan);
    app.selection = vec![plan];
    app.underlay_frame();
    assert_eq!(app.viewport.underlays.len(), 1);
    assert_eq!(app.viewport.underlays[0].lines.len(), 5);
    assert_eq!(app.viewport.plan.underlay_lines.len(), 5);
    let corner = settings.to_plan([6000.0, 0.0]);
    assert!(
        app.viewport
            .plan
            .underlay_lines
            .iter()
            .any(|line| line.iter().any(|p| p.distance(corner) < 1e-3)),
        "the outline's corner is a snap point"
    );

    // A hidden layer is neither drawn nor snapped to.
    app.change(
        id,
        Field::Property("HiddenLayers"),
        "Hide layer".to_owned(),
        vec![Edit::Property(
            "HiddenLayers",
            Value::String("FURNITURE".into()),
        )],
    );
    app.underlay_frame();
    assert_eq!(app.viewport.underlays[0].lines.len(), 4);
    assert_eq!(app.viewport.plan.underlay_lines.len(), 4);

    // Snap off: drawn, but the tools get nothing.
    app.change(
        id,
        Field::Property("Snap"),
        "Snap off".to_owned(),
        vec![Edit::Property("Snap", Value::Bool(false))],
    );
    app.underlay_frame();
    assert_eq!(app.viewport.underlays[0].lines.len(), 4);
    assert!(app.viewport.plan.underlay_lines.is_empty());

    // Undone back to before the import: gone, and nothing drawn.
    app.undo();
    app.undo();
    app.undo();
    assert!(underlays_of(&app, plan).is_empty());
    app.underlay_frame();
    assert!(app.viewport.underlays.is_empty());
    assert!(app.viewport.plan.underlay_lines.is_empty());
}

#[test]
fn a_broken_drawing_is_refused_with_a_reason_and_changes_nothing() {
    let folder = copy_of_example("floor-plans", "underlay-broken");
    let mut app = EditorApp::new(Some(&folder));
    let plan = ground_floor(&app);
    let source = std::env::temp_dir().join(format!("axcenity-underlay-bad-{}", std::process::id()));
    std::fs::create_dir_all(&source).unwrap();
    let file = source.join("Broken.dxf");
    let mut text = drawing();
    text.truncate(text.len() / 3);
    text.push_str("0\nLINE\n10\nnot a number\n");
    std::fs::write(&file, text).unwrap();

    assert!(app.import_underlay(plan, &file).is_none());
    assert!(underlays_of(&app, plan).is_empty());
    assert!(!folder.join(DRAWINGS_FOLDER).exists(), "nothing copied");
    let said = app
        .output
        .lines()
        .iter()
        .map(|l| l.text.clone())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        said.contains("Couldn't import the drawing `Broken.dxf`"),
        "{said}"
    );

    // An underlay whose file went missing draws nothing and says so once.
    let id = app.world.create(ClassName::PlanUnderlay).unwrap();
    app.world
        .set_property(id, "File", Value::String("assets/drawings/gone.dxf".into()))
        .unwrap();
    app.world.set_parent(id, Some(plan)).unwrap();
    app.underlay_frame();
    app.underlays.key = None;
    app.underlay_frame();
    assert!(app.viewport.underlays.is_empty());
    let said = app
        .output
        .lines()
        .iter()
        .filter(|l| l.text.contains("gone.dxf"))
        .count();
    assert_eq!(said, 1, "said once");
}

/// A house plan as an architect's DXF: 12 m by 9 m in millimetres, walls
/// as pairs of lines 200 mm apart on WALLS, door swings as arcs on DOORS,
/// furniture on FURNITURE and room names (left out) on TEXT.
fn house_drawing() -> String {
    let mut out = String::new();
    for (code, value) in [(0, "SECTION"), (2, "HEADER"), (9, "$INSUNITS")] {
        group(&mut out, code, value);
    }
    group(&mut out, 70, 4);
    for (code, value) in [(0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")] {
        group(&mut out, code, value);
    }
    let line = |out: &mut String, layer: &str, a: (f64, f64), b: (f64, f64)| {
        group(out, 0, "LINE");
        group(out, 8, layer);
        for (code, value) in [
            (10, a.0),
            (20, a.1),
            (30, 0.0),
            (11, b.0),
            (21, b.1),
            (31, 0.0),
        ] {
            group(out, code, value);
        }
    };
    let rect = |out: &mut String, layer: &str, (x0, y0): (f64, f64), (x1, y1): (f64, f64)| {
        line(out, layer, (x0, y0), (x1, y0));
        line(out, layer, (x1, y0), (x1, y1));
        line(out, layer, (x1, y1), (x0, y1));
        line(out, layer, (x0, y1), (x0, y0));
    };
    // Outside walls' faces, and the inside walls as pairs of lines.
    rect(&mut out, "WALLS", (0.0, 0.0), (12000.0, 9000.0));
    rect(&mut out, "WALLS", (200.0, 200.0), (11800.0, 8800.0));
    for (a, b) in [
        ((7000.0, 200.0), (7000.0, 8800.0)),
        ((7200.0, 200.0), (7200.0, 8800.0)),
        ((7200.0, 4400.0), (11800.0, 4400.0)),
        ((7200.0, 4600.0), (11800.0, 4600.0)),
    ] {
        line(&mut out, "WALLS", a, b);
    }
    // Door swings.
    for (center, start, end) in [
        ((1500.0, 200.0), 0.0, 90.0),
        ((7200.0, 2000.0), 0.0, 90.0),
        ((9000.0, 4600.0), 90.0, 180.0),
    ] {
        group(&mut out, 0, "ARC");
        group(&mut out, 8, "DOORS");
        for (code, value) in [
            (10, center.0),
            (20, center.1),
            (30, 0.0),
            (40, 900.0),
            (50, start),
            (51, end),
        ] {
            group(&mut out, code, value);
        }
    }
    // A table and chairs, a bed.
    group(&mut out, 0, "CIRCLE");
    group(&mut out, 8, "FURNITURE");
    for (code, value) in [(10, 3500.0), (20, 4500.0), (30, 0.0), (40, 700.0)] {
        group(&mut out, code, value);
    }
    rect(&mut out, "FURNITURE", (8800.0, 5600.0), (10800.0, 8200.0));
    rect(&mut out, "FURNITURE", (8800.0, 7600.0), (10800.0, 8200.0));
    group(&mut out, 0, "TEXT");
    group(&mut out, 8, "TEXT");
    for (code, value) in [(10, 2000.0), (20, 7000.0), (30, 0.0), (40, 250.0)] {
        group(&mut out, code, value);
    }
    group(&mut out, 1, "LIVING");
    group(&mut out, 0, "ENDSEC");
    group(&mut out, 0, "EOF");
    out
}

/// With `AXCENITY_SNAPSHOTS`, the Floor Plan panel's Underlay row and the
/// drawing seen from above with the walls traced so far over it
/// (`floor-plan-underlay.png`).
#[test]
fn snapshot_of_walls_traced_over_a_drawing() {
    let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let folder = copy_of_example("floor-plans", "underlay-picture");
    let mut app = EditorApp::new(Some(&folder));
    let plan = super::tests::inserted(&mut app, Insertable::FloorPlan, None);
    let source = std::env::temp_dir().join(format!("axcenity-underlay-pic-{}", std::process::id()));
    std::fs::create_dir_all(&source).unwrap();
    let file = source.join("Ground Floor.dxf");
    std::fs::write(&file, house_drawing()).unwrap();
    let id = app.import_underlay(plan, &file).unwrap();
    let settings = UnderlaySettings::of(&app.world, id).unwrap();
    // The outside walls traced along their middles, one inside wall to go.
    let mid = |x: f64, y: f64| settings.to_plan([x, y]);
    app.plan_action(crate::viewport::floor_plan::PlanAction::AddWalls {
        plan,
        corners: vec![
            mid(100.0, 100.0),
            mid(11900.0, 100.0),
            mid(11900.0, 8900.0),
            mid(100.0, 8900.0),
        ],
        closed: true,
    });
    app.plan_action(crate::viewport::floor_plan::PlanAction::AddWalls {
        plan,
        corners: vec![mid(7100.0, 100.0), mid(7100.0, 8900.0)],
        closed: false,
    });
    app.selected = Some(plan);
    app.selection = vec![plan];
    app.underlay_frame();
    let sheet = super::plan_sheet::Sheet::of(&app.world, plan).unwrap();
    let drawing = app.underlay_drawing(&settings.file).unwrap();
    let segments = super::floor_plan_underlay::plan_segments(&drawing, &settings);

    crate::snapshot::snapshot(
        &std::path::PathBuf::from(snapshots).join("floor-plan-underlay.png"),
        egui::vec2(980.0, 520.0),
        vec![Vec::new(); 3],
        |ui| {
            egui::Panel::right("panel")
                .default_size(360.0)
                .show(ui, |ui| {
                    ui.heading("Floor Plan");
                    app.underlay_section(ui, plan);
                });
            egui::CentralPanel::default().show(ui, |ui| {
                let rect = ui.available_rect_before_wrap();
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(38, 42, 48));
                let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
                for (_, [a, b]) in &segments {
                    low = low.min(a.min(*b));
                    high = high.max(a.max(*b));
                }
                let inner = rect.shrink(30.0);
                let scale =
                    (inner.width() / (high.x - low.x)).min(inner.height() / (high.y - low.y));
                let middle = (low + high) / 2.0;
                let at =
                    |p: Vec2| inner.center() + egui::vec2(p.x - middle.x, p.y - middle.y) * scale;
                for (layer, [a, b]) in &segments {
                    let [r, g, b2] = drawing.layers[*layer].color.unwrap_or([220, 220, 220]);
                    let pale = |c: u8| ((u16::from(c) + 2 * 235) / 3) as u8;
                    let color =
                        egui::Color32::from_rgba_unmultiplied(pale(r), pale(g), pale(b2), 150);
                    painter.line_segment([at(*a), at(*b)], egui::Stroke::new(1.0, color));
                }
                for (_, corners) in &sheet.walls {
                    let points: Vec<egui::Pos2> = corners.iter().map(|&p| at(p)).collect();
                    painter.add(egui::Shape::convex_polygon(
                        points,
                        egui::Color32::from_rgb(232, 226, 214),
                        egui::Stroke::new(1.0, egui::Color32::from_rgb(120, 110, 100)),
                    ));
                }
            });
        },
    );
}
