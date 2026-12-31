//! The Place panel: its pieces, search and groups, Recent, and placing an
//! armed piece where the mouse points.

use axcenity_core::{ClassName, InstanceId, Value};
use axcenity_procedural::street_kit::KIT;
use axcenity_render::glam::{DVec3, Vec3};

use super::*;

fn names(sections: &[(String, Vec<Item>)]) -> Vec<&'static str> {
    sections
        .iter()
        .flat_map(|(_, items)| items.iter().map(|item| item.piece))
        .collect()
}

#[test]
fn every_street_piece_is_listed_once_in_its_section_in_kit_order() {
    let browser = PlaceBrowser::default();
    // The street pieces, after the other groups.
    let shown: Vec<(String, Vec<Item>)> = browser
        .shown()
        .into_iter()
        .filter(|(_, items)| {
            items
                .iter()
                .all(|item| KIT.iter().any(|piece| piece.name == item.piece))
        })
        .collect();
    let listed = names(&shown);
    // Roads' pieces first, then Trains', then Buses', each in the kit's
    // order.
    let of = |groups: &[&str]| -> Vec<&str> {
        KIT.iter()
            .filter(|piece| groups.contains(&piece.group))
            .map(|piece| piece.name)
            .collect()
    };
    let (trains, buses) = (["Railroad crossing"], ["Transit stop"]);
    let roads: Vec<&str> = KIT
        .iter()
        .map(|piece| piece.group)
        .filter(|group| !trains.contains(group) && !buses.contains(group))
        .collect();
    let kit: Vec<&str> = [of(&roads), of(&trains), of(&buses)].concat();
    assert_eq!(listed, kit);
    assert_eq!(listed.len(), KIT.len());
    // Each section is one run, in the kit's order of groups.
    let sections: Vec<&str> = shown.iter().map(|(name, _)| name.as_str()).collect();
    let mut groups = roads.clone();
    groups.dedup();
    assert_eq!(Category::Roads.sections(), groups);
    assert_eq!(Category::Trains.sections(), trains);
    assert_eq!(Category::Buses.sections(), buses);
    groups.extend(trains);
    groups.extend(buses);
    assert_eq!(sections, groups);
    // Every piece has a name of its own, not the fallback.
    for item in items() {
        assert_ne!(item.name(), "Street piece", "{} has no name", item.piece);
    }
}

#[test]
fn a_search_finds_pieces_by_any_word_of_their_name_section_or_what_they_are() {
    let mut browser = PlaceBrowser {
        search: "HYDRANT".to_owned(),
        ..PlaceBrowser::default()
    };
    // Its section's name finds the whole section, whatever the case.
    assert_eq!(
        names(&browser.shown()),
        [
            "FireHydrant",
            "HydrantMarker",
            "ValveLid",
            "CurbPaintFireLane",
            "CurbPaintNoParking"
        ],
    );
    browser.search = "blue marker".to_owned();
    assert_eq!(names(&browser.shown()), ["HydrantMarker"], "every word");
    browser.search = "parking meter".to_owned();
    assert_eq!(
        names(&browser.shown()),
        ["ParkingMeter", "DoubleParkingMeter"]
    );
    // A section's name finds all of it.
    browser.search = "railroad".to_owned();
    assert_eq!(names(&browser.shown()).len(), 4);
    browser.search = "nothing like this".to_owned();
    assert!(browser.shown().is_empty());
    // A search looks everywhere, whatever shelf is picked.
    browser.shelf = Shelf::Section("Parking");
    browser.search = "mailbox".to_owned();
    assert_eq!(
        names(&browser.shown()),
        ["RuralMailbox", "GalvanizedRuralMailbox"]
    );
    browser.search.clear();
    assert!(
        browser
            .shown()
            .iter()
            .all(|(_, items)| items.iter().all(|item| item.section == "Parking"))
    );
}

#[test]
fn recent_keeps_the_last_pieces_used_first_once_each() {
    let ctx = egui::Context::default();
    let mut browser = PlaceBrowser {
        shelf: Shelf::Recent,
        ..PlaceBrowser::default()
    };
    assert!(browser.shown().is_empty(), "nothing used yet");
    browser.used(&ctx, "FireHydrant");
    browser.used(&ctx, "BusShelter");
    browser.used(&ctx, "FireHydrant");
    assert_eq!(names(&browser.shown()), ["FireHydrant", "BusShelter"]);
    for piece in KIT.iter().map(|piece| piece.name) {
        browser.used(&ctx, piece);
    }
    assert_eq!(browser.recent.len(), RECENT);
    // Read back in a new session's panel.
    let mut again = PlaceBrowser::default();
    again.read_recent(&ctx);
    assert_eq!(again.recent, browser.recent);
}

#[test]
fn the_grid_has_two_columns_in_a_narrow_panel_and_more_as_it_widens() {
    assert_eq!(columns(244.0, 6.0), 2);
    assert_eq!(columns(120.0, 6.0), 2, "never fewer than two");
    assert_eq!(columns(370.0, 6.0), 3);
    assert_eq!(columns(600.0, 6.0), 5);
}

#[test]
fn a_piece_faces_the_way_it_is_turned_toward() {
    for toward in [
        DVec3::new(0.0, 0.0, -1.0),
        DVec3::new(1.0, 5.0, 0.0),
        DVec3::new(-3.0, 0.0, 4.0),
    ] {
        let yaw = yaw_facing(toward);
        let turn = axcenity_procedural::rotation_from_orientation(Vec3::new(0.0, yaw as f32, 0.0));
        let front = turn * Vec3::NEG_Z;
        let want = toward.with_y(0.0).normalize().as_vec3();
        assert!(front.abs_diff_eq(want, 1e-4), "{toward}: {front} vs {want}");
    }
}

/// An app with a flat floor to place on and the mouse pointing down at
/// `at` on it.
fn app_pointing_at(at: Vec3) -> EditorApp {
    with_floor_pointing_at(EditorApp::new(None), at)
}

/// `app` with a wide floor at y = 0, the mouse over `at` on it.
fn with_floor_pointing_at(mut app: EditorApp, at: Vec3) -> EditorApp {
    let floor = app.world.create(ClassName::Part).unwrap();
    for (name, value) in [
        (
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(2000.0, 1.0, 2000.0)),
        ),
        (
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(0.0, -0.5, 0.0)),
        ),
        ("Anchored", Value::Bool(true)),
    ] {
        app.world.set_property(floor, name, value).unwrap();
    }
    let workspace = app.world.workspace();
    app.world.set_name(floor, "Floor").unwrap();
    app.world.set_parent(floor, Some(workspace)).unwrap();
    point_at(&mut app, at);
    app
}

fn point_at(app: &mut EditorApp, at: Vec3) {
    app.viewport.pointer_ray = Some(axcenity_scene::Ray {
        origin: at + Vec3::Y * 50.0,
        direction: Vec3::NEG_Y,
    });
}

fn fixtures(app: &EditorApp) -> Vec<InstanceId> {
    app.world
        .descendants(app.world.workspace())
        .into_iter()
        .filter(|&id| {
            app.world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::StreetFixture)
        })
        .collect()
}

#[test]
fn an_armed_piece_has_a_ghost_under_the_mouse_and_a_click_places_it_there() {
    let ctx = egui::Context::default();
    let mut app = app_pointing_at(Vec3::new(10.0, 0.0, 20.0));
    app.arm_piece("FireHydrant");
    assert!(
        app.tool_armed(),
        "Esc puts it down before clearing the selection"
    );
    app.update_place_ghost();
    let ghost = app.viewport.ghost.ghost().expect("a ghost under the mouse");
    assert!(ghost.verdict.fits());
    assert!(!ghost.pieces.is_empty(), "drawn as it will look");
    assert_eq!(ghost.label.as_ref().unwrap().1, "Fire hydrant");
    let pose = app.placing.as_ref().unwrap().at.clone().unwrap();
    assert!(pose.foot.abs_diff_eq(DVec3::new(10.0, 0.0, 20.0), 1e-4));

    app.place_armed_piece(&ctx);
    let placed = fixtures(&app);
    assert_eq!(placed.len(), 1);
    assert_eq!(app.history.undo_label(), Some("Insert Fire hydrant"));
    assert_eq!(app.place.recent, ["FireHydrant"]);
    assert!(app.placing.is_some(), "it stays armed for the next");
    // Its foot is where the mouse was (its box's middle above it).
    let position = app
        .world
        .get(placed[0])
        .and_then(|i| i.property("Position"))
        .and_then(Value::as_vector3)
        .unwrap();
    assert!((position.x - 10.0).abs() < 0.5 && (position.z - 20.0).abs() < 0.5);

    // On the same spot again, it would go into the one placed: red, with
    // its name, and a click places nothing.
    app.update_place_ghost();
    let ghost = app.viewport.ghost.ghost().unwrap();
    assert_eq!(ghost.verdict.reason(), Some("Overlaps Fire hydrant"));
    app.place_armed_piece(&ctx);
    assert_eq!(fixtures(&app).len(), 1);

    // , and . turn it a step at a time, not the selection.
    let selected = app.selection.clone();
    crate::app::tests::press(&mut app, egui::Modifiers::NONE, egui::Key::Period);
    assert_eq!(app.placing.as_ref().unwrap().turn, TURN_STEP);
    crate::app::tests::press(&mut app, egui::Modifiers::NONE, egui::Key::Comma);
    crate::app::tests::press(&mut app, egui::Modifiers::NONE, egui::Key::Period);
    assert_eq!(app.placing.as_ref().unwrap().turn, TURN_STEP);
    assert_eq!(app.selection, selected);
    point_at(&mut app, Vec3::new(30.0, 0.0, 20.0));
    app.update_place_ghost();
    let turned = app.placing.as_ref().unwrap().at.clone().unwrap();
    assert!(turned.verdict.fits());
    assert_eq!(turned.yaw % TURN_STEP, 0.0);

    // Off the ground, no ghost and no place.
    app.viewport.pointer_ray = Some(axcenity_scene::Ray {
        origin: Vec3::new(0.0, 50.0, 0.0),
        direction: Vec3::Y,
    });
    app.update_place_ghost();
    assert!(app.viewport.ghost.ghost().is_none());

    app.put_piece_down();
    assert!(app.placing.is_none());
    assert!(!app.tool_armed());
}

#[test]
fn a_pole_placed_with_a_pole_selected_is_strung_back_to_it() {
    let ctx = egui::Context::default();
    let mut app = app_pointing_at(Vec3::new(0.0, 0.0, 0.0));
    app.arm_piece("WoodUtilityPole");
    app.update_place_ghost();
    app.place_armed_piece(&ctx);
    let first = app.selected.expect("the pole placed is selected");
    // The next click, a span on, strings it back to the first.
    point_at(&mut app, Vec3::new(100.0, 0.0, 0.0));
    app.update_place_ghost();
    let pose = app.placing.as_ref().unwrap().at.clone().unwrap();
    assert_eq!(pose.lines_to, Some(first));
    let ghost = app.viewport.ghost.ghost().unwrap();
    assert_eq!(ghost.lines.len(), 1, "a line back to the first pole");
    app.place_armed_piece(&ctx);
    let second = app.selected.unwrap();
    assert_ne!(second, first);
    assert_eq!(
        app.world.get(second).and_then(|i| i.property("LinesTo")),
        Some(&Value::Instance(Some(first)))
    );
    // Its line runs along its Z, as a pole strung on does.
    let orientation = app
        .world
        .get(second)
        .and_then(|i| i.property("Orientation"))
        .and_then(Value::as_vector3)
        .unwrap();
    let turn = axcenity_procedural::rotation_from_orientation(Vec3::new(0.0, orientation.y, 0.0));
    assert!((turn * Vec3::Z).x.abs() > 0.99, "{orientation:?}");

    // Too far for one span, a new line starts; a hydrant has no lines.
    point_at(&mut app, Vec3::new(100.0, 0.0, 400.0));
    app.update_place_ghost();
    assert_eq!(
        app.placing.as_ref().unwrap().at.as_ref().unwrap().lines_to,
        None
    );
    app.arm_piece("FireHydrant");
    point_at(&mut app, Vec3::new(130.0, 0.0, 0.0));
    app.update_place_ghost();
    assert_eq!(
        app.placing.as_ref().unwrap().at.as_ref().unwrap().lines_to,
        None
    );
}

#[test]
fn clicking_the_armed_piece_again_puts_it_down() {
    let mut app = EditorApp::new(None);
    app.arm_piece("BusShelter");
    assert_eq!(app.armed_piece(), Some("BusShelter"));
    app.arm_piece("BikeRack");
    assert_eq!(app.placing.as_ref().map(|p| p.piece), Some("BikeRack"));
    app.arm_piece("BikeRack");
    assert!(app.placing.is_none());
    // Another tool that takes the left button puts it down too.
    app.arm_piece("BikeRack");
    app.put_left_button_tools_away();
    assert!(app.placing.is_none());
}

#[test]
fn a_piece_dropped_in_the_scene_stands_where_it_was_let_go() {
    let ctx = egui::Context::default();
    let mut app = app_pointing_at(Vec3::ZERO);
    app.drop_piece(&ctx, "LitterBin", Vec3::new(-5.0, 0.0, 8.0));
    let placed = fixtures(&app);
    assert_eq!(placed.len(), 1);
    assert_eq!(app.history.undo_label(), Some("Insert Litter bin"));
    assert_eq!(app.place.recent, ["LitterBin"]);
}

#[test]
fn street_kit_opens_the_place_panel_on_the_street_pieces() {
    let mut app = EditorApp::new(None);
    assert!(!app.layout.is_open(Pane::Place), "it starts closed");
    app.place.search = "bus".to_owned();
    app.open_place(Some(Shelf::Category(Category::Roads)));
    assert!(app.layout.is_open(Pane::Place));
    assert_eq!(app.place.shelf, Shelf::Category(Category::Roads));
    assert!(app.place.search.is_empty());
}

#[test]
fn the_building_tiles_come_first_by_section_each_once() {
    use super::super::place_building::tiles;
    let shown = PlaceBrowser::default().shown();
    let building: Vec<&str> = shown
        .iter()
        .take_while(|(_, items)| items[0].category == Category::Building)
        .map(|(section, _)| section.as_str())
        .collect();
    let sections = [
        "Doors",
        "Windows",
        "Bay windows",
        "Balconies",
        "Openings",
        "Stairs and ramps",
        "Porches",
        "Railings and fences",
        "Structure",
        "Roof pieces",
        "Wall fixtures",
        "Lights",
    ];
    assert_eq!(building, sections);
    assert_eq!(Category::Building.sections(), sections);
    assert_eq!(Category::ALL[0], Category::Building);
    // Every door, window and opening preset, stair shape, porch and
    // fixture, and each tool that places one thing; never a drawing tool.
    let count = |section: &str| tiles().iter().filter(|t| t.section == section).count();
    use axcenity_procedural::floor_plan::{CeilingKind, FixtureKind, OpeningKind, Preset};
    assert_eq!(count("Doors"), Preset::of_kind(OpeningKind::Door).count());
    assert_eq!(
        count("Windows"),
        Preset::of_kind(OpeningKind::Window).count()
    );
    assert_eq!(
        count("Openings"),
        Preset::of_kind(OpeningKind::Opening).count()
    );
    assert_eq!(count("Stairs and ramps"), 7);
    assert_eq!(count("Porches"), 4);
    let lamps = FixtureKind::ALL.iter().filter(|k| k.is_lamp()).count();
    assert_eq!(count("Wall fixtures"), FixtureKind::ALL.len() - lamps);
    assert_eq!(count("Lights"), lamps + CeilingKind::ALL.len());
    assert_eq!(
        count("Bay windows"),
        axcenity_procedural::floor_plan::BayShape::ALL.len()
    );
    assert_eq!(
        count("Balconies"),
        axcenity_procedural::floor_plan::BalconyKind::ALL.len()
    );
    for tile in tiles() {
        assert!(
            !matches!(
                tile.pick.tool(),
                PlanTool::Select | PlanTool::Wall | PlanTool::Room | PlanTool::Roof
            ),
            "{} picks a drawing tool",
            tile.name
        );
        assert!(!tile.about.is_empty(), "{} says what it is", tile.name);
    }
    // A tool button elsewhere opens the section of its choices.
    use super::super::place_building::section_of;
    assert_eq!(section_of(PlanTool::Door), Some("Doors"));
    assert_eq!(section_of(PlanTool::Stairs), Some("Stairs and ramps"));
    assert_eq!(section_of(PlanTool::Fence), Some("Railings and fences"));
    assert_eq!(section_of(PlanTool::Fixture), Some("Wall fixtures"));
    assert_eq!(section_of(PlanTool::CeilingLight), Some("Lights"));
    assert_eq!(section_of(PlanTool::Wall), None);
    // Door on the Floor Plan panel's pill opens the panel on Doors; Wall
    // leaves it as it was.
    let mut app = EditorApp::new(None);
    app.show_pieces_for(PlanTool::Wall);
    assert!(!app.layout.is_open(Pane::Place));
    app.show_pieces_for(PlanTool::Door);
    assert!(app.layout.is_open(Pane::Place));
    assert_eq!(app.place.shelf, Shelf::Section("Doors"));
    let mut ids: Vec<&str> = tiles().iter().map(|t| t.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), tiles().len(), "every id is its own");
    // A search finds them too.
    let browser = PlaceBrowser {
        search: "garage".to_owned(),
        ..PlaceBrowser::default()
    };
    assert!(names(&browser.shown()).contains(&"plan:Garage Door"));
}

#[test]
fn a_building_tile_picks_its_floor_plan_tool_with_its_choice() {
    use super::super::place_building::{PlanPick, tiles};
    let ctx = egui::Context::default();
    let tile = |name: &str| *tiles().iter().find(|t| t.name == name).unwrap();
    let mut app = EditorApp::new(None);
    assert!(app.floor_plan_editing().is_none());
    // A door: a plan is inserted, the Door tool picked with that door.
    let garage = tile("Garage Door");
    app.arm_plan(garage.pick);
    assert!(app.floor_plan_editing().is_some(), "a plan to put it in");
    assert_eq!(app.viewport.plan.tool, PlanTool::Door);
    assert_eq!(
        app.viewport
            .plan
            .preset(axcenity_procedural::floor_plan::OpeningKind::Door)
            .name,
        "Garage Door"
    );
    assert!(app.plan_armed(garage.pick));
    assert_eq!(app.armed_piece(), Some("plan:Garage Door"));
    // Another door of the same tool: only it is lit.
    let french = tile("French Doors");
    app.arm_plan(french.pick);
    assert!(app.plan_armed(french.pick) && !app.plan_armed(garage.pick));
    // Stairs turning left.
    let stairs = tile("U-shaped stairs, turning left");
    app.arm_plan(stairs.pick);
    assert_eq!(app.viewport.plan.tool, PlanTool::Stairs);
    assert_eq!(
        app.viewport.plan.stair_shape,
        axcenity_procedural::floor_plan::StairShape::U
    );
    assert!(app.viewport.plan.stair_turn_left);
    assert!(!app.plan_armed(tile("U-shaped stairs").pick));
    // A porch, a fixture and a plain tool.
    let deck = tile("Deck");
    app.arm_plan(deck.pick);
    assert_eq!(app.viewport.plan.tool, PlanTool::Porch);
    assert!(matches!(deck.pick, PlanPick::Porch(1)));
    assert_eq!(app.viewport.plan.porch_kind, 1);
    let tap = tile("Hose Tap");
    app.arm_plan(tap.pick);
    assert_eq!(app.viewport.plan.tool, PlanTool::Fixture);
    assert_eq!(app.viewport.plan.fixture_kind, 1);
    let chimney = tile("Chimney");
    app.arm_plan(chimney.pick);
    assert_eq!(app.viewport.plan.tool, PlanTool::Chimney);
    // Clicked again, it's put down.
    app.arm_plan(chimney.pick);
    assert_eq!(app.viewport.plan.tool, PlanTool::Select);
    assert_eq!(app.armed_piece(), None);
    // A street piece puts a Floor Plan tool down, and a tile a piece.
    app.arm_plan(garage.pick);
    app.arm_piece("FireHydrant");
    assert_eq!(app.viewport.plan.tool, PlanTool::Select);
    app.arm_plan(garage.pick);
    assert!(app.placing.is_none());
    assert_eq!(app.viewport.plan.tool, PlanTool::Door);
    // Recent keeps a tile like a piece.
    app.place.used(&ctx, garage.id);
    let recent = PlaceBrowser {
        shelf: Shelf::Recent,
        ..std::mem::take(&mut app.place)
    };
    assert_eq!(names(&recent.shown()), ["plan:Garage Door"]);
}

#[test]
fn the_parts_group_lists_the_ribbons_six_shapes() {
    let parts: Vec<Item> = items()
        .filter(|item| item.category == Category::Parts)
        .collect();
    assert_eq!(Category::ALL[1], Category::Parts);
    assert_eq!(Category::Parts.sections(), ["Shapes"]);
    let shapes: Vec<Insertable> = parts
        .iter()
        .map(|item| Insertable::Part(item.part.unwrap()))
        .collect();
    assert_eq!(shapes, Insertable::PARTS);
    for item in &parts {
        assert_eq!(item.label, Insertable::Part(item.part.unwrap()).label());
    }
}

#[test]
fn an_armed_part_stands_on_the_ground_square_to_the_grid_and_a_click_inserts_it() {
    let ctx = egui::Context::default();
    let mut app = app_pointing_at(Vec3::new(10.3, 0.0, 19.8));
    app.arm_piece("part:Wedge");
    assert_eq!(app.armed_piece(), Some("part:Wedge"));
    app.update_place_ghost();
    let ghost = app.viewport.ghost.ghost().expect("a ghost under the mouse");
    assert!(ghost.verdict.fits());
    assert!(!ghost.pieces.is_empty());
    let pose = app.placing.as_ref().unwrap().at.clone().unwrap();
    assert_eq!(pose.yaw, 0.0, "square to the world, not to the camera");
    // Turned a step with `.`, then placed.
    app.placing.as_mut().unwrap().turn = TURN_STEP * 6.0;
    app.update_place_ghost();
    app.place_armed_piece(&ctx);
    assert_eq!(app.history.undo_label(), Some("Insert Wedge"));
    let [part] = app.selection[..] else {
        panic!("the new part is selected");
    };
    let get = |name| app.world.get(part).unwrap().property(name).cloned();
    assert_eq!(
        get("Shape"),
        Some(Value::PartType(axcenity_core::PartType::Wedge))
    );
    assert_eq!(get("BlueprintTexture"), Some(Value::Bool(true)));
    let Some(Value::Vector3(at)) = get("Position") else {
        panic!("a position");
    };
    let size = super::super::place_parts::part_size(axcenity_core::PartType::Wedge);
    let snapped = |v: f32| app.snap.units(v);
    assert_eq!((at.x, at.z), (snapped(10.3), snapped(19.8)));
    assert!(
        (at.y - size.y / 2.0).abs() < 1e-3,
        "standing on the floor: {at:?}"
    );
    let Some(Value::Vector3(turn)) = get("Orientation") else {
        panic!("an orientation");
    };
    assert_eq!(turn.y, 90.0);
    assert_eq!(app.place.recent, ["part:Wedge"]);
    assert!(app.placing.is_some(), "it stays armed for the next");
    // Dropped from the panel, square to the world.
    app.drop_piece(&ctx, "part:Sphere", Vec3::new(-4.0, 0.0, 3.0));
    assert_eq!(app.history.undo_label(), Some("Insert Sphere"));
}

#[test]
fn a_lights_tile_picks_the_lighting_tool_for_its_kind() {
    let lights: Vec<Item> = items()
        .filter(|item| item.category == Category::Lights && item.light.is_some())
        .collect();
    // The real lamps first, then the plain lights.
    let browser = PlaceBrowser {
        shelf: Shelf::Category(Category::Lights),
        ..PlaceBrowser::default()
    };
    let shown = browser.shown();
    assert_eq!(
        shown
            .iter()
            .map(|(section, _)| section.as_str())
            .collect::<Vec<_>>(),
        ["Lamps", "Plain lights"]
    );
    assert_eq!(shown[0].1[0].piece, "StreetLightLantern");
    // The side list opens Lights for a section of it.
    assert_eq!(Shelf::Section("Lamps").category(), Some(Category::Lights));
    assert_eq!(Shelf::All.category(), None);
    assert!(shown[0].1.iter().all(|item| item.is_lamp()));
    assert_eq!(shown[1].1[2].name(), "Panel Light");
    // All and a search list a lamp once, in Roads.
    let all = PlaceBrowser::default().shown();
    let lanterns = all
        .iter()
        .flat_map(|(_, items)| items)
        .filter(|item| item.piece == "StreetLightLantern")
        .count();
    assert_eq!(lanterns, 1);
    let search = PlaceBrowser {
        search: "rect".to_owned(),
        ..PlaceBrowser::default()
    };
    assert!(
        search
            .shown()
            .iter()
            .flat_map(|(_, items)| items)
            .any(|item| item.piece == "light:Rect"),
        "a search for Rect still finds the Panel Light"
    );
    assert_eq!(Category::ALL[2], Category::Lights);
    assert_eq!(
        lights
            .iter()
            .map(|item| item.light.unwrap())
            .collect::<Vec<_>>(),
        [
            ClassName::PointLight,
            ClassName::SpotLight,
            ClassName::RectLight
        ]
    );
    let mut app = EditorApp::new(None);
    app.arm_piece("FireHydrant");
    app.arm_light(ClassName::SpotLight);
    assert_eq!(app.tool, Tool::Lighting);
    assert_eq!(app.build.light, ClassName::SpotLight);
    assert!(app.placing.is_none(), "the street piece is put down");
    assert_eq!(app.armed_piece(), Some("light:Spot"));
    // Another kind, then the same again: back to Select.
    app.arm_light(ClassName::RectLight);
    assert_eq!(app.armed_piece(), Some("light:Rect"));
    app.arm_light(ClassName::RectLight);
    assert_eq!(app.tool, Tool::Select);
    assert_eq!(app.armed_piece(), None);
    // A street piece puts the Lighting tool down.
    app.arm_light(ClassName::PointLight);
    app.arm_piece("FireHydrant");
    assert_eq!(app.tool, Tool::Select);
}

/// With `AXCENITY_SNAPSHOTS`, the Building group wide and narrow, a door
/// picked, saved to look at (`place-panel-building*.png`).
#[test]
fn the_building_tiles_snapshots() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from) else {
        return;
    };
    // Each with a tile picked, its styles under its row.
    for (name, size, picked) in [
        (
            "place-panel-building.png",
            egui::vec2(560.0, 3400.0),
            "Panel Door",
        ),
        (
            "place-panel-building-narrow.png",
            egui::vec2(270.0, 4000.0),
            "Casement",
        ),
        (
            "place-panel-building-stairs.png",
            egui::vec2(420.0, 2600.0),
            "U-shaped stairs",
        ),
        (
            "place-panel-parts.png",
            egui::vec2(560.0, 600.0),
            "Panel Door",
        ),
        (
            "place-panel-lights.png",
            egui::vec2(560.0, 500.0),
            "Panel Door",
        ),
        (
            "place-panel-vehicles.png",
            egui::vec2(560.0, 500.0),
            "Panel Door",
        ),
    ] {
        let mut app = EditorApp::new(None);
        let shelf = if name.contains("parts") {
            Category::Parts
        } else if name.contains("lights") {
            Category::Lights
        } else if name.contains("vehicles") {
            Category::Vehicles
        } else {
            Category::Building
        };
        app.open_place(Some(Shelf::Category(shelf)));
        let door = super::super::place_building::tiles()
            .iter()
            .find(|t| t.name == picked)
            .unwrap();
        app.arm_plan(door.pick);
        // A style picked: the tile shows it.
        app.new_looks.door = Some(super::super::door_styles::Pick::Style(
            axcenity_procedural::floor_plan::DoorStyle::Craftsman,
        ));
        app.new_looks.grille = Some(axcenity_procedural::floor_plan::Grille::Prairie);
        crate::snapshot::snapshot(&folder.join(name), size, vec![Vec::new(); 3], |ui| {
            ui.ctx().set_pixels_per_point(2.0);
            let palette = theme::palette(ui.ctx());
            let frame = egui::Frame::new()
                .fill(palette.panel)
                .inner_margin(egui::Margin::symmetric(8, 6));
            egui::CentralPanel::default()
                .frame(frame)
                .show(ui, |ui| app.place_pane(ui));
        });
    }
}

/// The panel drawn wide (groups down the side) and narrow (chips), each
/// with every tile's picture drawn: with `AXCENITY_SNAPSHOTS` naming a
/// folder, saved there to look at. Draws every piece on the GPU, so it's
/// slow on a software one (lavapipe): run it on its own.
#[test]
#[ignore]
fn place_panel_pictures() {
    let Some(dir) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from) else {
        eprintln!("set AXCENITY_SNAPSHOTS to a folder");
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    // Kept between runs, so a run stopped part way (the cloud's software
    // GPU runs short of memory) picks up from the pictures already cached.
    let project = std::env::temp_dir().join("axcenity-place-panel-pictures");
    if !project.join("world.json").exists() {
        let copy = crate::app::tests::copy_of_example("touched", "place-panel");
        let _ = std::fs::remove_dir_all(&project);
        std::fs::rename(&copy, &project).expect("the copy moves");
    }
    // The vehicles, the lamps and the street pieces by group (the
    // Building tiles are drawings of their own:
    // `the_building_tiles_snapshots`).
    for (name, shelf, width, height) in [
        ("vehicles", Category::Vehicles, 560.0, 500.0),
        ("lamps", Category::Lights, 560.0, 900.0),
        ("rocks", Category::Debris, 560.0, 1300.0),
        ("plants", Category::Plants, 560.0, 2700.0),
        ("wide", Category::Roads, 560.0, 3300.0),
        ("narrow", Category::Roads, 270.0, 4000.0),
        ("trains", Category::Trains, 560.0, 700.0),
        ("buses", Category::Buses, 560.0, 900.0),
    ] {
        // An app of its own for each: its pictures are textures of the
        // recorder's own context (the second reads them from the cache).
        let mut app = EditorApp::new(Some(&project));
        app.open_place(Some(Shelf::Category(shelf)));
        let mut recorder =
            crate::snapshot::Recorder::new(egui::vec2(width, height)).expect("a GPU");
        let waiting = std::cell::Cell::new(usize::MAX);
        let mut failed = Vec::new();
        let mut show = |ui: &mut egui::Ui, render_state: &eframe::egui_wgpu::RenderState| {
            ui.ctx().set_pixels_per_point(2.0);
            app.asset_browser.render_state = Some(render_state.clone());
            let palette = theme::palette(ui.ctx());
            let frame = egui::Frame::new()
                .fill(palette.panel)
                .inner_margin(egui::Margin::symmetric(8, 6));
            egui::CentralPanel::default()
                .frame(frame)
                .show(ui, |ui| app.place_pane(ui));
            failed = items()
                .filter(|item| {
                    item.category == shelf
                        && item.plan.is_none()
                        && item.part.is_none()
                        && item.light.is_none()
                        && super::super::place_plants::species_of(item.piece).is_none()
                })
                .filter_map(|item| {
                    let why = app.asset_browser.piece_picture_failed(item.piece)?;
                    Some(format!("{}: {why}", item.piece))
                })
                .collect();
            waiting.set(
                items()
                    .filter(|item| {
                        item.category == shelf
                            && item.plan.is_none()
                            && item.part.is_none()
                            && item.light.is_none()
                            && super::super::place_plants::species_of(item.piece).is_none()
                            && app.asset_browser.piece_picture_failed(item.piece).is_none()
                            && app
                                .asset_browser
                                .piece_picture(ui.ctx(), item.piece)
                                .is_none()
                    })
                    .count()
                    // A tree's is the Tree Studio gallery's.
                    + super::super::place_plants::species()
                        .iter()
                        .filter(|(_, species)| {
                            shelf == Category::Plants
                                && app
                                    .tree_studio
                                    .gallery
                                    .picture(&crate::tree_studio::Subject::Species(*species))
                                    .is_none()
                        })
                        .count(),
            );
        };
        let started = std::time::Instant::now();
        loop {
            recorder.frame(Vec::new(), &mut show);
            let waiting = waiting.get();
            if waiting == 0 {
                break;
            }
            assert!(
                started.elapsed().as_secs() < 3600,
                "{waiting} pictures still not drawn"
            );
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        recorder.idle(3, &mut show);
        recorder.save(&dir.join(format!("place-panel-{name}.png")), &[]);
        assert!(failed.is_empty(), "{failed:?}");
    }
}

#[test]
fn a_vehicles_tile_places_a_drivable_car_where_clicked_facing_the_camera() {
    let names: Vec<&str> = items()
        .filter(|item| item.category == Category::Vehicles)
        .map(|item| item.piece)
        .collect();
    assert_eq!(Category::ALL[3], Category::Vehicles);
    assert_eq!(
        names,
        axcenity_procedural::vehicles::KINDS
            .iter()
            .map(|kind| format!("vehicle:{}", kind.name))
            .collect::<Vec<_>>()
    );
    let folder = super::super::tests::copy_of_example("vehicle", "place-panel-vehicle");
    let foot = Vec3::new(30.0, 0.0, -40.0);
    let mut app = with_floor_pointing_at(EditorApp::new(Some(&folder)), foot);
    let ctx = egui::Context::default();
    app.arm_piece("vehicle:Sedan");
    assert_eq!(app.armed_piece(), Some("vehicle:Sedan"));
    app.update_place_ghost();
    let ghost = app.viewport.ghost.ghost().expect("a ghost under the mouse");
    assert!(ghost.verdict.fits());
    assert!(!ghost.pieces.is_empty(), "a box the size of its body");
    // Turned a quarter from facing the camera, then placed.
    app.placing.as_mut().unwrap().turn = 90.0;
    app.update_place_ghost();
    let pose = app.placing.as_ref().unwrap().at.clone().unwrap();
    app.place_armed_piece(&ctx);
    assert_eq!(app.history.undo_label(), Some("Insert Sedan"));
    let [car] = app.selection[..] else {
        panic!("the new car is selected");
    };
    assert_eq!(app.world.get(car).unwrap().class(), ClassName::Model);
    assert_eq!(app.place.recent, ["vehicle:Sedan"]);
    // Its body over the spot clicked, turned as the ghost was.
    let body = app.world.find_first_child(car, "Body").unwrap();
    let get = |name| match app.world.get(body).unwrap().property(name) {
        Some(Value::Vector3(v)) => *v,
        other => panic!("{name}: {other:?}"),
    };
    let kind = super::super::place_vehicles::vehicle_of("vehicle:Sedan").unwrap();
    let (middle, _) = super::super::place_vehicles::body_box(kind);
    let at = get("Position");
    let turn = axcenity_render::glam::DQuat::from_rotation_y(pose.yaw.to_radians());
    let want = pose.foot + turn * DVec3::new(middle.x.into(), middle.y.into(), middle.z.into());
    assert!(
        (at.x as f64 - want.x).abs() < 0.05 && (at.z as f64 - want.z).abs() < 0.05,
        "body at {at:?}, want {want:?}"
    );
    let yaw = axcenity_scene::rotation_from_orientation(get("Orientation"))
        .to_euler(axcenity_render::glam::EulerRot::YXZ)
        .0
        .to_degrees() as f64;
    assert!(
        ((yaw - pose.yaw).rem_euclid(360.0) + 0.5) % 360.0 < 1.0,
        "turned {yaw}, the ghost {}",
        pose.yaw
    );
    assert!(app.placing.is_some(), "it stays armed for the next");
}

#[test]
fn a_rocks_and_wood_tile_drops_the_next_piece_where_clicked() {
    use axcenity_procedural::debris::{Environment, Kind};
    let browser = PlaceBrowser {
        shelf: Shelf::Category(Category::Debris),
        ..PlaceBrowser::default()
    };
    let shown = browser.shown();
    assert_eq!(
        shown
            .iter()
            .map(|(section, items)| (section.as_str(), items.len()))
            .collect::<Vec<_>>(),
        [("Rocks", 7), ("Wood", 4)]
    );
    assert_eq!(
        super::super::place_debris::kind_of("debris:Boulder"),
        Some(Kind::Boulder)
    );
    let folder = super::super::tests::copy_of_example("touched", "place-panel-debris");
    let foot = Vec3::new(12.0, 0.0, 6.0);
    let mut app = with_floor_pointing_at(EditorApp::new(Some(&folder)), foot);
    app.debris_environment = Some(Environment::Desert);
    let ctx = egui::Context::default();
    app.arm_piece("debris:Rock");
    app.update_place_ghost();
    let ghost = app.viewport.ghost.ghost().expect("a ghost under the mouse");
    assert!(!ghost.pieces.is_empty(), "the rock itself, made in memory");
    app.place_armed_piece(&ctx);
    assert_eq!(app.history.undo_label(), Some("Insert Rock"));
    let [rock] = app.selection[..] else {
        panic!("the new rock is selected");
    };
    let get = |name| app.world.get(rock).unwrap().property(name).cloned();
    let Some(Value::String(mesh_id)) = get("MeshId") else {
        panic!("a model");
    };
    assert!(
        mesh_id.starts_with("assets/debris/") && mesh_id.contains("Desert"),
        "{mesh_id}: the desert's, written into the project"
    );
    assert!(folder.join(&mesh_id).exists());
    let (Some(Value::Vector3(at)), Some(Value::Vector3(size))) = (get("Position"), get("Size"))
    else {
        panic!("placed");
    };
    assert!((at.x - foot.x).abs() < 1e-3 && (at.z - foot.z).abs() < 1e-3);
    assert!(
        (at.y - size.y / 2.0).abs() < 1e-3,
        "lying on the floor: {at:?}"
    );
    assert!(app.placing.is_some(), "it stays armed for the next");
}

#[test]
fn a_plants_tile_stands_a_tree_of_its_species_where_clicked() {
    use axcenity_procedural::tree::Preset;
    let browser = PlaceBrowser {
        shelf: Shelf::Category(Category::Plants),
        ..PlaceBrowser::default()
    };
    let shown = browser.shown();
    assert_eq!(
        shown
            .iter()
            .map(|(section, _)| section.as_str())
            .collect::<Vec<_>>(),
        [
            "Trees",
            "Shrubs",
            "Palms and desert",
            "Garden plants",
            "Topiary",
            "Pots"
        ]
    );
    let listed: usize = shown.iter().map(|(_, items)| items.len()).sum();
    assert_eq!(
        listed,
        Preset::ALL.len() + super::super::place_plants::GARDEN_PLANTS.len(),
        "every species once, and the garden plants"
    );
    assert_eq!(
        super::super::place_plants::species_of("tree:Oak"),
        Some(Preset::Oak)
    );
    let folder = super::super::tests::copy_of_example("touched", "place-panel-tree");
    let foot = Vec3::new(-8.0, 0.0, 14.0);
    let mut app = with_floor_pointing_at(EditorApp::new(Some(&folder)), foot);
    let ctx = egui::Context::default();
    app.arm_piece("tree:Boxwood");
    app.update_place_ghost();
    let ghost = app
        .viewport
        .ghost
        .ghost()
        .expect("a stand-in under the mouse");
    assert!(!ghost.pieces.is_empty());
    app.place_armed_piece(&ctx);
    assert_eq!(app.history.undo_label(), Some("Insert Boxwood"));
    let [tree] = app.selection[..] else {
        panic!("the new tree is selected");
    };
    let get = |name| app.world.get(tree).unwrap().property(name).cloned();
    let Some(Value::String(mesh_id)) = get("MeshId") else {
        panic!("a model");
    };
    assert!(
        folder.join(&mesh_id).exists(),
        "{mesh_id} grown into the project"
    );
    let (Some(Value::Vector3(at)), Some(Value::Vector3(size))) = (get("Position"), get("Size"))
    else {
        panic!("placed");
    };
    assert!((at.x - foot.x).abs() < 1e-3 && (at.z - foot.z).abs() < 1e-3);
    assert!(
        (at.y - size.y / 2.0).abs() < 1e-3,
        "standing on the floor: {at:?}"
    );
}

/// A tree's tile says how tall it grows (trees are placed at their real
/// size), its ghost is that tall, and the ground under the mouse is found
/// through the crown of a tree already there (the beginner's walk: a click
/// by a tree planted the next on its crown).
#[test]
fn a_tree_is_planted_through_another_trees_crown_at_the_height_its_tile_says() {
    use super::super::place_plants::{TreeHeights, height_label, tree_height};
    use axcenity_procedural::tree::{Preset, TreeRecipe};
    let oak = tree_height(None, Preset::Oak);
    assert!(oak > 50.0, "an Oak at its real size: {oak} units");
    assert!(tree_height(None, Preset::Boxwood) < oak / 4.0);
    assert!(height_label(oak).ends_with('m'), "{}", height_label(oak));
    let folder = super::super::tests::copy_of_example("touched", "place-panel-crown");
    let foot = Vec3::new(-8.0, 0.0, 14.0);
    let mut app = with_floor_pointing_at(EditorApp::new(Some(&folder)), foot);
    let ctx = egui::Context::default();
    app.arm_piece("tree:Boxwood");
    app.update_place_ghost();
    app.place_armed_piece(&ctx);
    let [first] = app.selection[..] else {
        panic!("the first tree is placed");
    };
    // The same spot again, the mouse over the first one's crown.
    app.viewport.ghost.clear();
    app.update_place_ghost();
    assert!(
        app.viewport.ghost.ghost().is_some(),
        "a stand-in under the mouse"
    );
    let (_, _, tall) = app.placing.as_ref().unwrap().look.as_ref().unwrap();
    let tall = *tall;
    let boxwood = tree_height(Some(&folder), Preset::Boxwood);
    assert!(
        (tall - boxwood).abs() < boxwood * 0.15,
        "the ghost as tall as the tree: {tall} for {boxwood}"
    );
    app.place_armed_piece(&ctx);
    let [second] = app.selection[..] else {
        panic!("the second tree is placed");
    };
    assert_ne!(first, second);
    let get = |name| app.world.get(second).unwrap().property(name).cloned();
    let (Some(Value::Vector3(at)), Some(Value::Vector3(size))) = (get("Position"), get("Size"))
    else {
        panic!("placed");
    };
    assert!(
        (at.y - size.y / 2.0).abs() < 1e-3,
        "on the floor, not on the first one's crown: {at:?}"
    );
    // A recipe the project has (made shorter in Tree Studio) is what its
    // tile says.
    let mut recipe = TreeRecipe::preset(Preset::Oak);
    recipe.set_height(20.0);
    let trees = folder.join(crate::tree_studio::TREES_FOLDER);
    std::fs::create_dir_all(&trees).unwrap();
    std::fs::write(
        trees.join(format!("{}.axtree", Preset::Oak.file_stem())),
        recipe.to_json(),
    )
    .unwrap();
    let mut heights = TreeHeights::default();
    assert!((heights.of(Some(&folder), Preset::Oak) - 20.0).abs() < 0.01);
    assert!((heights.of(None, Preset::Oak) - oak).abs() < 0.01);
}

#[test]
fn a_garden_plants_tile_stands_the_plant_where_clicked() {
    let folder = super::super::tests::copy_of_example("touched", "place-panel-garden");
    let foot = Vec3::new(-8.0, 0.0, 14.0);
    let mut app = with_floor_pointing_at(EditorApp::new(Some(&folder)), foot);
    let ctx = egui::Context::default();
    app.arm_piece("garden:Lavender");
    app.update_place_ghost();
    let ghost = app
        .viewport
        .ghost
        .ghost()
        .expect("the plant under the mouse");
    assert!(!ghost.pieces.is_empty());
    app.place_armed_piece(&ctx);
    assert_eq!(app.history.undo_label(), Some("Insert Lavender"));
    let [plant] = app.selection[..] else {
        panic!("the new plant is selected");
    };
    let get = |name| app.world.get(plant).unwrap().property(name).cloned();
    assert_eq!(
        get("MeshId"),
        Some(Value::String("assets/plants/Lavender.glb".into()))
    );
    assert!(
        folder.join("assets/plants/Lavender.glb").exists(),
        "its model written into the project"
    );
    let (Some(Value::Vector3(at)), Some(Value::Vector3(size))) = (get("Position"), get("Size"))
    else {
        panic!("placed");
    };
    // About its real size (0.55 m wide, 0.55 m high with its spikes), its
    // middle over the foot, its foot on the floor.
    assert!(
        size.x > 1.2 && size.x < 2.6 && size.y > 1.2 && size.y < 2.0,
        "{size:?}"
    );
    assert!(
        (at.x - foot.x).abs() < 0.3 && (at.z - foot.z).abs() < 0.3,
        "{at:?}"
    );
    assert!(
        (at.y - size.y / 2.0).abs() < 0.15,
        "standing on the floor: {at:?}"
    );
}

#[test]
fn a_topiary_tile_grows_its_shape_into_the_project_once() {
    let folder = super::super::tests::copy_of_example("touched", "place-panel-topiary");
    let foot = Vec3::new(-8.0, 0.0, 14.0);
    let mut app = with_floor_pointing_at(EditorApp::new(Some(&folder)), foot);
    let ctx = egui::Context::default();
    app.arm_piece("garden:BoxBall");
    app.update_place_ghost();
    assert!(
        app.viewport.ghost.ghost().is_some(),
        "the ball under the mouse"
    );
    app.place_armed_piece(&ctx);
    assert_eq!(app.history.undo_label(), Some("Insert BoxBall"));
    let file = folder.join("assets/hedges/BoxBall.glb");
    assert!(file.exists(), "grown into the project");
    assert!(
        folder
            .join("assets/hedges/textures/hedge_boxwood.png")
            .exists(),
        "with the box leaves' maps beside it"
    );
    let written = std::fs::metadata(&file).unwrap().modified().unwrap();
    // A second one shares the first one's model.
    app.place_armed_piece(&ctx);
    assert_eq!(
        std::fs::metadata(&file).unwrap().modified().unwrap(),
        written
    );
    let [ball] = app.selection[..] else {
        panic!("the new ball is selected");
    };
    let get = |name| app.world.get(ball).unwrap().property(name).cloned();
    assert_eq!(
        get("MeshId"),
        Some(Value::String("assets/hedges/BoxBall.glb".into()))
    );
    let Some(Value::Vector3(at)) = get("Position") else {
        panic!("placed");
    };
    let Some(Value::Vector3(size)) = get("Size") else {
        panic!("sized");
    };
    assert!(
        (at.y - size.y / 2.0).abs() < 0.15,
        "standing on the floor: {at:?}"
    );
}

#[test]
fn a_potted_plant_stands_in_its_pot_and_moves_with_it() {
    let folder = super::super::tests::copy_of_example("touched", "place-panel-pot");
    let foot = Vec3::new(-8.0, 0.0, 14.0);
    let mut app = with_floor_pointing_at(EditorApp::new(Some(&folder)), foot);
    let ctx = egui::Context::default();
    app.arm_piece("garden:GeraniumPot");
    app.update_place_ghost();
    let ghost = app.viewport.ghost.ghost().expect("the pot under the mouse");
    assert!(!ghost.pieces.is_empty());
    app.place_armed_piece(&ctx);
    assert_eq!(app.history.undo_label(), Some("Insert GeraniumsInAPot"));
    let [group] = app.selection[..] else {
        panic!("the potted plant is selected");
    };
    assert_eq!(app.world.get(group).unwrap().class(), ClassName::Model);
    let children = app.world.get(group).unwrap().children().to_vec();
    let mesh = |id| match app.world.get(id).unwrap().property("MeshId") {
        Some(Value::String(mesh)) => mesh.clone(),
        _ => String::new(),
    };
    let meshes: Vec<String> = children.iter().map(|&id| mesh(id)).collect();
    assert_eq!(
        meshes,
        [
            "assets/plants/TerracottaPot.glb",
            "assets/plants/Geranium.glb"
        ]
    );
    for mesh in &meshes {
        assert!(
            folder.join(mesh).exists(),
            "{mesh} written into the project"
        );
    }
    let low = |id| {
        let instance = app.world.get(id).unwrap();
        let (Some(Value::Vector3(at)), Some(Value::Vector3(size))) =
            (instance.property("Position"), instance.property("Size"))
        else {
            panic!("placed");
        };
        at.y - size.y / 2.0
    };
    assert!(low(children[0]).abs() < 0.15, "the pot on the floor");
    // The geranium's foot on the pot's soil, 27 cm up.
    let soil = 0.27 / 0.35;
    assert!(
        (low(children[1]) - soil).abs() < 0.2,
        "the plant in the pot: {}",
        low(children[1])
    );
}

#[test]
fn every_garden_plant_reads_at_about_its_real_size() {
    for plant in &super::super::place_plants::GARDEN_PLANTS {
        let model = super::super::place_plants::garden_plant_model(plant.id).expect(plant.id);
        let [x, y, z] = model.size;
        assert!(!model.primitives.is_empty(), "{}: drawn", plant.id);
        let Some(cut) = plant.cut else {
            if plant.section == "Pots" {
                // A pot (or what grows in one): 30 to 50 cm across, 25 to
                // 60 cm high.
                for side in [x, z] {
                    assert!((0.8..1.6).contains(&side), "{}: {side} across", plant.id);
                }
                assert!((0.7..1.8).contains(&y), "{}: {y} high", plant.id);
                continue;
            }
            // Bed perennials: between 0.3 and 1.4 m across and up to 1 m high.
            for side in [x, z] {
                assert!((0.85..4.0).contains(&side), "{}: {side} across", plant.id);
            }
            assert!((1.0..2.9).contains(&y), "{}: {y} high", plant.id);
            continue;
        };
        // A topiary is as big as it's cut, its sprigs a few centimetres
        // past that.
        let units = |m: f32| m / 0.35;
        for side in [x, z] {
            let wide = units(cut.width);
            assert!(
                (wide * 0.9..wide + 0.4).contains(&side),
                "{}: {side} across, cut {wide}",
                plant.id
            );
        }
        let high = units(cut.height + cut.clear);
        assert!(
            (high * 0.9..high * 1.2).contains(&y),
            "{}: {y} high, cut {high}",
            plant.id
        );
    }
}

#[test]
fn the_side_list_lists_sections_only_for_a_group_of_more_than_one() {
    assert!(Category::Vehicles.listed_sections().is_empty());
    assert_eq!(
        Category::Plants.listed_sections(),
        [
            "Trees",
            "Shrubs",
            "Palms and desert",
            "Garden plants",
            "Topiary",
            "Pots"
        ]
    );
    assert_eq!(Category::Debris.listed_sections(), ["Rocks", "Wood"]);
}

#[test]
fn a_rocks_and_wood_badge_gives_each_kinds_size() {
    use axcenity_procedural::debris::Kind;
    let size = |kind| {
        axcenity_editor_kit::lengths::showing(axcenity_core::units::LengthUnit::Metres, || {
            super::super::place_debris::size_label(kind)
        })
    };
    assert_eq!(size(Kind::Boulder), "1.8 m");
    assert_eq!(size(Kind::Rock), "0.7 m");
    assert_eq!(size(Kind::Pebble), "0.1 m");
    // Shown in the world's units, a badge still says how big, in metres.
    let in_units =
        axcenity_editor_kit::lengths::showing(axcenity_core::units::LengthUnit::Units, || {
            super::super::place_debris::size_label(Kind::Boulder)
        });
    assert_eq!(in_units, "1.8 m");
}
