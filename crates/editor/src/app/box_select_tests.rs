//! Box selection over everything that can be put in a scene
//! (`docs/editor/selection.md`, Box selection). Paul (2026-12-25): a box
//! didn't pick up roads or joints. Each kind gets a box round it here, so
//! none is left out again.

use std::sync::Arc;

use axcenity_core::{ClassName, TerrainData, Value, Vector3};
use axcenity_editor_tools::tree::Insertable;
use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::tests::inserted;
use super::*;
use crate::viewport::OverlayToggles;

/// The Scene View the boxes are dragged over.
fn view() -> egui::Rect {
    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))
}

/// What a box over the whole view picks, with the Constraints and
/// Emitters overlays on when `overlays`.
fn boxed_all(app: &EditorApp, overlays: bool) -> Vec<InstanceId> {
    let rect = view();
    app.viewport
        .box_pick(&app.world, rect, rect.min, rect.max, shown(overlays))
}

fn shown(overlays: bool) -> OverlayToggles {
    OverlayToggles {
        constraints: overlays,
        emitters: overlays,
        ..Default::default()
    }
}

/// True when `boxed` has `id`, something `id` is inside that stands for
/// it (its part, Model or generator), or something inside it (a vehicle's
/// parts, a Tool's handle).
fn picks(app: &EditorApp, boxed: &[InstanceId], id: InstanceId) -> bool {
    boxed.iter().any(|&picked| {
        picked == id
            || app.world.is_descendant_of(id, picked)
            || app.world.is_descendant_of(picked, id)
    })
}

/// An anchored block named `name` at `position`, `size` big.
fn block(app: &mut EditorApp, name: &str, position: Vector3, size: Vector3) -> InstanceId {
    let workspace = app.world.workspace();
    let part = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(part, name).unwrap();
    for (key, value) in [
        ("Position", Value::Vector3(position)),
        ("Size", Value::Vector3(size)),
        ("Anchored", Value::Bool(true)),
    ] {
        app.world.set_property(part, key, value).unwrap();
    }
    app.world.set_parent(part, Some(workspace)).unwrap();
    part
}

/// An Attachment `offset` from the middle of `part`.
fn attachment(app: &mut EditorApp, part: InstanceId, offset: Vector3) -> InstanceId {
    let id = app.world.create(ClassName::Attachment).unwrap();
    app.world
        .set_property(id, "Position", Value::Vector3(offset))
        .unwrap();
    app.world.set_parent(id, Some(part)).unwrap();
    id
}

/// A `class` joint in the Workspace between two attachments.
fn joint(app: &mut EditorApp, class: ClassName, ends: [InstanceId; 2]) -> InstanceId {
    let workspace = app.world.workspace();
    let id = app.world.create(class).unwrap();
    for (name, end) in ["Attachment0", "Attachment1"].into_iter().zip(ends) {
        app.world
            .set_property(id, name, Value::Instance(Some(end)))
            .unwrap();
    }
    app.world.set_parent(id, Some(workspace)).unwrap();
    id
}

/// The point on the view where `at` is drawn.
fn on_view(app: &EditorApp, at: Vec3) -> egui::Pos2 {
    app.viewport
        .editing_screen(view())
        .point(at)
        .expect("in front of the camera")
}

/// A small box on the view round `at`, 40 points across.
fn box_round(app: &EditorApp, at: Vec3, overlays: bool) -> Vec<InstanceId> {
    let middle = on_view(app, at);
    let reach = egui::vec2(20.0, 20.0);
    app.viewport.box_pick(
        &app.world,
        view(),
        middle - reach,
        middle + reach,
        shown(overlays),
    )
}

fn ground_y(app: &EditorApp, terrain: InstanceId) -> f32 {
    let data = app.world.terrain(terrain).unwrap();
    let placement = axcenity_terrain::Placement::of(app.world.get(terrain).unwrap()).unwrap();
    placement.ground_y(data, 0.0, 0.0).unwrap()
}

#[test]
fn a_box_picks_a_road_as_a_click_does() {
    let mut app = EditorApp::new(None);
    let workspace = app.world.workspace();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    app.world
        .set_property(
            terrain,
            "Size",
            Value::Vector3(Vector3::new(256.0, 100.0, 256.0)),
        )
        .unwrap();
    app.world
        .set_terrain(terrain, Arc::new(TerrainData::flat(129, 129, 0.0).unwrap()));
    app.history.seal();
    let points = [
        Vec3::new(-40.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(40.0, 0.0, 10.0),
    ];
    let road = app.draw_road(PathPreset::Street, &points).unwrap();
    app.generate_frame();
    let pieces = app.world.descendants(road);
    assert!(!pieces.is_empty(), "the street was laid");
    let ground = ground_y(&app, terrain);
    app.viewport.look_at(
        Vec3::new(0.0, ground + 60.0, 60.0),
        Vec3::new(0.0, ground, 0.0),
    );
    app.select_many(Vec::new());

    // The whole road, as clicking one of its pieces selects it; the
    // ground under it isn't picked.
    let boxed = boxed_all(&app, false);
    assert!(boxed.contains(&road), "{boxed:?}");
    assert!(!boxed.contains(&terrain));
    assert!(pieces.iter().all(|piece| !boxed.contains(piece)));
    // A box over one end of it isn't enough: a road is taken only when
    // the box holds all of its line, so a box round things beside a road
    // doesn't take it (the layout thread's walk, 2026-12-29). The flat
    // ground is at its middle, 50 down.
    let end = Vec3::new(-30.0, ground_y(&app, terrain), 0.0);
    assert!(!box_round(&app, end, false).contains(&road));
}

#[test]
fn a_box_picks_joints_gears_and_movers_by_the_middle_of_what_they_join() {
    let mut app = EditorApp::new(None);
    let left = block(
        &mut app,
        "Left",
        Vector3::new(-6.0, 2.0, 0.0),
        Vector3::new(2.0, 4.0, 2.0),
    );
    let right = block(
        &mut app,
        "Right",
        Vector3::new(6.0, 2.0, 0.0),
        Vector3::new(2.0, 4.0, 2.0),
    );
    let a0 = attachment(&mut app, left, Vector3::new(1.0, 0.0, 0.0));
    let a1 = attachment(&mut app, right, Vector3::new(-1.0, 0.0, 0.0));
    let hinge = joint(&mut app, ClassName::HingeConstraint, [a0, a1]);
    let b0 = attachment(&mut app, left, Vector3::new(1.0, 1.5, 0.0));
    let b1 = attachment(&mut app, right, Vector3::new(-1.0, 1.5, 0.0));
    let slide = joint(&mut app, ClassName::PrismaticConstraint, [b0, b1]);
    let workspace = app.world.workspace();
    let gear = app.world.create(ClassName::GearConstraint).unwrap();
    for (name, coupled) in [("Joint0", hinge), ("Joint1", slide)] {
        app.world
            .set_property(gear, name, Value::Instance(Some(coupled)))
            .unwrap();
    }
    app.world.set_parent(gear, Some(workspace)).unwrap();
    let push = app.world.create(ClassName::VectorForce).unwrap();
    app.world
        .set_property(push, "Attachment0", Value::Instance(Some(a1)))
        .unwrap();
    app.world.set_parent(push, Some(right)).unwrap();
    app.viewport
        .look_at(Vec3::new(0.0, 3.0, 40.0), Vec3::new(0.0, 3.0, 0.0));

    // A box in the gap between the two blocks picks the hinge (its middle,
    // between its attachments) and not the blocks.
    let between = box_round(&app, Vec3::new(0.0, 2.0, 0.0), false);
    assert!(between.contains(&hinge), "{between:?}");
    assert!(!between.contains(&left) && !between.contains(&right));
    // The gear stands halfway between the joints it couples.
    let gear_box = box_round(&app, Vec3::new(0.0, 2.75, 0.0), false);
    assert!(gear_box.contains(&gear), "{gear_box:?}");
    // A box over everything has them all, the mover too; the Attachments
    // only with the Constraints overlay showing them.
    let all = boxed_all(&app, false);
    for id in [left, right, hinge, slide, gear, push] {
        assert!(all.contains(&id), "{id:?} in {all:?}");
    }
    assert!(!all.contains(&a0));
    let with_overlay = boxed_all(&app, true);
    for id in [a0, a1, b0, b1] {
        assert!(with_overlay.contains(&id));
    }
}

#[test]
fn a_box_picks_a_free_sound_by_its_icon_while_emitters_show() {
    let mut app = EditorApp::new(None);
    let host = block(
        &mut app,
        "Speaker",
        Vector3::new(0.0, 1.0, 0.0),
        Vector3::new(1.0, 1.0, 1.0),
    );
    let attachment = attachment(&mut app, host, Vector3::new(0.0, 0.0, 0.0));
    let sound = app.world.create(ClassName::Sound).unwrap();
    app.world
        .set_property(sound, "Spatial", Value::Bool(true))
        .unwrap();
    app.world.set_parent(sound, Some(attachment)).unwrap();
    app.viewport
        .look_at(Vec3::new(0.0, 6.0, 20.0), Vec3::new(0.0, 1.0, 0.0));
    let with_overlay = boxed_all(&app, true);
    assert!(with_overlay.contains(&sound), "{with_overlay:?}");
    assert!(!boxed_all(&app, false).contains(&sound));
}

/// Every object a menu offers (`places.rs` has the same list).
fn every_insertable() -> Vec<Insertable> {
    [
        &Insertable::PARTS[..],
        &[Insertable::MeshPart],
        &Insertable::GROUPS,
        &Insertable::CONSTRAINTS,
        &Insertable::LIGHTS,
        &Insertable::PROBES,
        &Insertable::SKY,
        &Insertable::LENS,
        &Insertable::VOLUMES,
        &Insertable::EFFECTS,
        &Insertable::BREAKING,
        &Insertable::ANIMATION,
        &Insertable::AUDIO,
        &Insertable::SOUND_EFFECTS,
        &Insertable::HUMANOIDS,
        &Insertable::CHARACTERS,
        &Insertable::HEALTH,
        &Insertable::INTERACTION,
        &Insertable::SEATS,
        &Insertable::SPAWNING,
        &Insertable::TOOLS,
        &Insertable::VEHICLES,
        &Insertable::NATURE,
        &Insertable::AGENTS,
        &Insertable::SPLINES,
        &Insertable::CHECKPOINTS,
        &Insertable::CAMERAS,
        &Insertable::UI,
        &Insertable::VALUES,
        &Insertable::MESSENGERS,
        &[Insertable::RemoteEvent],
    ]
    .concat()
}

/// What has no place in the scene to draw a box round, with why.
fn placeless(what: Insertable) -> bool {
    matches!(
        what,
        // Empty groups: a box picks what's put in them.
        Insertable::Model | Insertable::Folder
        // A Gear with no joints selected stands nowhere until its joints
        // are set in Properties.
        | Insertable::Gear
        // Plays the whole world's cutscene; has no place of its own.
        | Insertable::Sequence
        // What a character's Model holds, put in one by itself: a box
        // picks the character.
        | Insertable::Humanoid
        | Insertable::Health
        | Insertable::Ability
        | Insertable::Effect
        | Insertable::Inventory
        | Insertable::ItemContainer
        | Insertable::Fighter
        // The screen's UI, drawn over the game, not in the world.
        | Insertable::HealthBar
        // How InteractPrompts look on screen: a style, not a thing.
        | Insertable::PromptStyle
        // A line stands where its stops are, and a new one has none yet.
        | Insertable::TransitLine
    ) || Insertable::UI.contains(&what)
}

#[test]
fn a_box_round_everything_picks_each_kind_of_object_put_in_the_scene() {
    let mut missed = Vec::new();
    for what in every_insertable() {
        let mut app = EditorApp::new(None);
        // A floor to put things on and in, in the middle of the view.
        let floor = block(
            &mut app,
            "Floor",
            Vector3::new(0.0, -0.5, 0.0),
            Vector3::new(16.0, 1.0, 16.0),
        );
        app.viewport
            .look_at(Vec3::new(0.0, 30.0, 40.0), Vec3::new(0.0, 0.0, 0.0));
        app.snap.move_on = false;
        app.select_many(vec![floor]);
        let id = inserted(&mut app, what, Some(floor));
        app.generate_frame();
        // A Camera goes where the view is: step back to see it.
        app.viewport
            .look_at(Vec3::new(0.0, 60.0, 80.0), Vec3::new(0.0, 0.0, 0.0));
        // A Tree grows and a Sketch is drawn before there's anything
        // (a placed tree is a MeshPart, as Insert > Mesh Part).
        if id == floor {
            continue;
        }
        // Only what's in the Workspace is in the scene: effects of the
        // whole sky, UI on the screen, values and messengers aren't.
        if !app.world.is_descendant_of(id, app.world.workspace()) || placeless(what) {
            continue;
        }
        // The floor would stand for what's put in it; lock it, so only a
        // marker or the thing's own body can be picked.
        let inside_floor = app.world.is_descendant_of(id, floor);
        if !inside_floor {
            app.world
                .set_property(floor, "Locked", Value::Bool(true))
                .unwrap();
        }
        let boxed = boxed_all(&app, true);
        if !picks(&app, &boxed, id) {
            let class = app.world.get(id).map(|i| i.class());
            missed.push(format!("{what:?} ({class:?})"));
        }
    }
    assert!(missed.is_empty(), "a box missed: {missed:#?}");
}

#[test]
fn a_box_picks_a_floor_plans_walls_and_rooms_as_clicks_do() {
    use crate::viewport::floor_plan::PlanAction;
    use axcenity_render::glam::Vec2;
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(20.0, 0.0),
            Vec2::new(20.0, 20.0),
            Vec2::new(0.0, 20.0),
        ],
        closed: true,
    });
    app.generate_frame();
    app.viewport
        .look_at(Vec3::new(10.0, 50.0, 60.0), Vec3::new(10.0, 0.0, 10.0));
    let boxed = boxed_all(&app, false);
    let items: Vec<InstanceId> = app
        .world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| {
            let class = app.world.get(id).unwrap().class();
            class == ClassName::PlanWall || class == ClassName::PlanRoom
        })
        .collect();
    assert_eq!(items.len(), 5, "four walls and the room");
    for item in items {
        assert!(boxed.contains(&item), "{item:?} in {boxed:?}");
    }
}

/// A street piece (Insert > Street, a StreetFixture generator); a placed
/// tree, rock or wear decal is a MeshPart or a ProjectedDecal (with props
/// in a Model), which the Insert menu sweep has (`insert_tree`,
/// `insert_debris` and `insert_wear_decal` need a project to save into).
#[test]
fn a_box_picks_a_street_piece() {
    let mut app = EditorApp::new(None);
    let floor = block(
        &mut app,
        "Floor",
        Vector3::new(0.0, -0.5, 0.0),
        Vector3::new(16.0, 1.0, 16.0),
    );
    app.viewport
        .look_at(Vec3::new(0.0, 30.0, 40.0), Vec3::new(0.0, 0.0, 0.0));
    app.insert_street_piece("WoodUtilityPole", None);
    app.generate_frame();
    let pole = app.selected.expect("inserting selects it");
    assert_ne!(pole, floor);
    app.world
        .set_property(floor, "Locked", Value::Bool(true))
        .unwrap();
    let boxed = boxed_all(&app, false);
    assert!(picks(&app, &boxed, pole), "{boxed:?}");
}

/// Paul (2026-12-25): choose what the box picks up. A kind switched off is
/// left out; Wholly inside needs all of a thing in the box; and with
/// "Clicks skip the kinds that are off" a click goes through to what's
/// behind.
#[test]
fn the_filter_chooses_what_a_box_and_a_click_pick_up() {
    use crate::viewport::box_filter::BoxKind;
    let mut app = EditorApp::new(None);
    let near = block(
        &mut app,
        "Near",
        Vector3::new(0.0, 1.0, 0.0),
        Vector3::new(2.0, 2.0, 2.0),
    );
    let long = block(
        &mut app,
        "Long",
        Vector3::new(0.0, 1.0, -10.0),
        Vector3::new(400.0, 2.0, 2.0),
    );
    let a0 = attachment(&mut app, near, Vector3::new(1.0, 0.0, 0.0));
    let a1 = attachment(&mut app, long, Vector3::new(0.0, 0.0, 1.0));
    let hinge = joint(&mut app, ClassName::HingeConstraint, [a0, a1]);
    app.viewport
        .look_at(Vec3::new(0.0, 10.0, 30.0), Vec3::new(0.0, 1.0, -5.0));

    let all = boxed_all(&app, false);
    assert!(all.contains(&near) && all.contains(&long) && all.contains(&hinge));
    // Joints off: the hinge is left out.
    app.viewport.box_filter.set(BoxKind::Joints, false);
    let parts_only = boxed_all(&app, false);
    assert!(parts_only.contains(&near) && !parts_only.contains(&hinge));
    // Wholly inside: the long block reaches past the view's sides.
    app.viewport.box_filter.whole = true;
    let whole = boxed_all(&app, false);
    assert!(whole.contains(&near) && !whole.contains(&long), "{whole:?}");
    app.viewport.box_filter.all();
    app.viewport.box_filter.whole = false;

    // Parts off and clicks following the filter: nothing in front to pick.
    app.viewport.box_filter.set(BoxKind::Parts, false);
    assert!(!app.viewport.box_filter.skips_click(&app.world, near));
    app.viewport.box_filter.clicks = true;
    assert!(app.viewport.box_filter.skips_click(&app.world, near));
    assert!(!app.viewport.box_filter.skips_click(&app.world, hinge));
}

/// A box with Ctrl on a plain drag takes what it reaches out of the
/// selection; with Shift it adds.
#[test]
fn a_ctrl_box_takes_away_and_a_shift_box_adds() {
    use crate::viewport::{BoxMode, BoxSelected};
    let mut app = EditorApp::new(None);
    let a = block(
        &mut app,
        "A",
        Vector3::new(0.0, 0.0, 0.0),
        Vector3::new(1.0, 1.0, 1.0),
    );
    let b = block(
        &mut app,
        "B",
        Vector3::new(4.0, 0.0, 0.0),
        Vector3::new(1.0, 1.0, 1.0),
    );
    let c = block(
        &mut app,
        "C",
        Vector3::new(8.0, 0.0, 0.0),
        Vector3::new(1.0, 1.0, 1.0),
    );
    app.select_many(vec![a, b]);
    app.select_boxed(BoxSelected {
        ids: vec![c],
        plants: Vec::new(),
        grass: Vec::new(),
        pieces: Vec::new(),
        mode: BoxMode::Add,
    });
    assert_eq!(app.selection, vec![a, b, c]);
    app.select_boxed(BoxSelected {
        ids: vec![b, c],
        plants: Vec::new(),
        grass: Vec::new(),
        pieces: Vec::new(),
        mode: BoxMode::Remove,
    });
    assert_eq!(app.selection, vec![a]);
    app.select_boxed(BoxSelected {
        ids: vec![c],
        plants: Vec::new(),
        grass: Vec::new(),
        pieces: Vec::new(),
        mode: BoxMode::Replace,
    });
    assert_eq!(app.selection, vec![c]);
}

/// The editor's whole frame, drawn with a GPU so the Scene View shows.
type Show<'a> = dyn FnMut(&mut egui::Ui, &eframe::egui_wgpu::RenderState) + 'a;

fn editor_frame(
    recorder: &mut crate::snapshot::Recorder,
    show: &mut Show,
    events: Vec<egui::Event>,
) {
    recorder.frame(events, &mut |ui, render_state| show(ui, render_state));
}

/// Opens `name` from the samples in the background, the way the start
/// screen or File > Open does. The left press that opened it is let go
/// in another window (the folder picker, say), so egui never sees it
/// come up and still thinks the left button is down.
fn open_losing_the_left_buttons_let_go(
    app: &std::cell::RefCell<EditorApp>,
    recorder: &mut crate::snapshot::Recorder,
    show: &mut Show,
    name: &str,
) {
    let at = egui::pos2(640.0, 360.0);
    editor_frame(recorder, show, vec![egui::Event::PointerMoved(at)]);
    let press = egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    };
    editor_frame(recorder, show, vec![press]);
    {
        let ctx = recorder.ctx().clone();
        app.borrow_mut()
            .begin_open(&ctx, &super::tests::example(name));
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(900);
    loop {
        // Until it's open and the Scene View's shaders are set up.
        let setting_up = recorder
            .texts()
            .iter()
            .any(|drawn| drawn.text.starts_with("Setting up the Scene View"));
        let waiting = setting_up || {
            let app = app.borrow();
            app.loading.is_some() || app.cover_until.is_some()
        };
        if !waiting {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "{name} never opened");
        editor_frame(recorder, show, Vec::new());
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(
        recorder.ctx().input(|input| input.pointer.primary_down()),
        "egui still thinks the left button is down"
    );
}

/// A right-drag over empty sky in the Scene View, from near its top left:
/// it looks around and never draws a box.
fn right_drag_draws_no_box(
    app: &std::cell::RefCell<EditorApp>,
    recorder: &mut crate::snapshot::Recorder,
    show: &mut Show,
) {
    let rect = app.borrow().viewport.last_rect();
    assert!(rect.is_positive(), "the Scene View is drawn");
    let start = rect.left_top() + egui::vec2(60.0, 60.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    editor_frame(recorder, show, vec![egui::Event::PointerMoved(start)]);
    editor_frame(recorder, show, vec![button(start, true)]);
    for step in [20.0, 60.0, 120.0] {
        let at = start + egui::vec2(step, step * 0.5);
        editor_frame(recorder, show, vec![egui::Event::PointerMoved(at)]);
        assert!(!app.borrow().viewport.boxing(), "a right-drag drew a box");
    }
    let end = start + egui::vec2(120.0, 60.0);
    editor_frame(recorder, show, vec![button(end, false)]);
    let after = end + egui::vec2(30.0, 30.0);
    editor_frame(recorder, show, vec![egui::Event::PointerMoved(after)]);
    assert!(
        !app.borrow().viewport.boxing(),
        "a box stayed after the right-drag"
    );
}

/// Paul (2026-12-29): "when I right click in the editor for the first time
/// when a project loads it starts in box select mode where I have to left
/// click to have it removed". After opening a project and after switching
/// to another, with Box Select off and on. Needs a GPU (lavapipe will do)
/// for the Scene View to draw.
#[test]
fn the_first_right_click_after_a_project_opens_or_another_one_does_draws_no_box() {
    for box_mode in [false, true] {
        let Some(mut recorder) = crate::snapshot::Recorder::new(view().size()) else {
            eprintln!("skipped: no graphics adapter");
            return;
        };
        let app = std::cell::RefCell::new(EditorApp::new(None));
        app.borrow_mut().viewport.box_mode = box_mode;
        let mut show = |ui: &mut egui::Ui, render_state: &eframe::egui_wgpu::RenderState| {
            app.borrow_mut().frame(ui, Some(render_state));
        };
        open_losing_the_left_buttons_let_go(&app, &mut recorder, &mut show, "touched");
        right_drag_draws_no_box(&app, &mut recorder, &mut show);
        // Switching to another project.
        open_losing_the_left_buttons_let_go(&app, &mut recorder, &mut show, "part");
        assert_eq!(app.borrow().title(), "Hello Part - Axcenity Editor");
        right_drag_draws_no_box(&app, &mut recorder, &mut show);
    }
}
