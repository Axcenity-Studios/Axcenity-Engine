//! A Lattice's points edited in the view: Edit Points turns it on in
//! Object mode, a drag moves the picked points as one undo step, Shift
//! picks more, and leaving Object mode ends it.

use axcenity_mesh_edit::{Modifier, ModifierKind, Purpose, lattice_index, mesh_bounds};
use axcenity_render::glam::Vec3;

use super::lattice::Mouse;
use super::tests::{button, click, cube_doc, frames, screen, studio_with};
use super::*;

/// The cube in a Studio with an unmoved 2×2×2 Lattice on it.
fn latticed() -> ModelStudio {
    let mut doc = cube_doc();
    doc.set_modifiers(
        "Add Lattice",
        vec![Modifier::new(ModifierKind::Lattice {
            size: [2, 2, 2],
            moves: vec![[0.0; 3]; 8],
        })],
    );
    doc.end_modifier_edit();
    studio_with(doc)
}

fn moves(studio: &ModelStudio) -> Vec<[f32; 3]> {
    match &studio.doc.as_ref().unwrap().model.objects[0].modifiers[0].kind {
        ModifierKind::Lattice { moves, .. } => moves.clone(),
        _ => panic!("a Lattice"),
    }
}

fn press(at: egui::Pos2, shift: bool) -> Mouse {
    Mouse {
        at: Some(at),
        pressed: true,
        down: true,
        shift,
    }
}

fn hold(at: egui::Pos2) -> Mouse {
    Mouse {
        at: Some(at),
        pressed: false,
        down: true,
        shift: false,
    }
}

fn let_go(at: egui::Pos2) -> Mouse {
    Mouse {
        at: Some(at),
        pressed: false,
        down: false,
        shift: false,
    }
}

/// Where the cube's corner at `corner` (0 low, 1 high on each axis) is.
fn corner(studio: &ModelStudio, [i, j, k]: [usize; 3]) -> Vec3 {
    let mesh = studio.doc.as_ref().unwrap().mesh().unwrap();
    let (min, max) = mesh_bounds(mesh);
    Vec3::new([min.x, max.x][i], [min.y, max.y][j], [min.z, max.z][k])
}

#[test]
fn edit_points_turns_on_in_object_mode_and_says_what_to_do() {
    let ctx = crate::theme::test_context();
    let mut studio = latticed();
    studio.doc.as_mut().unwrap().toggle_mode();
    assert_eq!(studio.doc.as_ref().unwrap().mode, Mode::Edit);
    let shown = frames(&ctx, &mut studio, Vec::new());
    let at = *button(&shown, "Edit Points").expect("on the Lattice's card");
    let shown = frames(&ctx, &mut studio, click(at));
    assert_eq!(studio.lattice.editing, Some((0, 0)));
    assert_eq!(studio.doc.as_ref().unwrap().mode, Mode::Object);
    assert!(
        shown
            .iter()
            .any(|(text, _)| text.starts_with("Click a lattice point")),
        "the view's hint says how"
    );
    // Again: off.
    let at = *button(&shown, "Edit Points").unwrap();
    frames(&ctx, &mut studio, click(at));
    assert_eq!(studio.lattice.editing, None);
}

#[test]
fn dragging_a_point_reshapes_the_model_as_one_undo_step() {
    let mut studio = latticed();
    studio.lattice.toggle(0, 0);
    let screen = screen();
    let top = corner(&studio, [1, 1, 1]);
    let from = screen.point(top).unwrap();
    let steps = studio.doc.as_ref().unwrap().undo.len();
    assert!(studio.lattice_mouse(&screen, press(from, false)).is_some());
    for k in 1..=10 {
        let at = from + egui::vec2(0.0, -6.0 * k as f32);
        studio.lattice_mouse(&screen, hold(at));
    }
    studio.lattice_mouse(&screen, let_go(from + egui::vec2(0.0, -60.0)));
    assert!(!studio.lattice.dragging());
    let doc = studio.doc.as_ref().unwrap();
    assert_eq!(doc.undo.len(), steps + 1, "one step for the whole drag");
    assert_eq!(doc.undo_label(), Some("Move Lattice Points"));
    let moved = moves(&studio);
    let point = lattice_index([2, 2, 2], [1, 1, 1]);
    assert!(moved[point][1] > 0.2, "dragged up: {:?}", moved[point]);
    for (k, step) in moved.iter().enumerate() {
        assert_eq!(*step == [0.0; 3], k != point, "only the picked one moved");
    }
    // The model drawn follows: its top corner is pulled up, its foot isn't.
    let drawn = doc.model.objects[0].evaluated(Purpose::Viewport).unwrap();
    let (min, max) = mesh_bounds(&drawn);
    assert!(max.y > top.y + 0.2);
    assert_eq!(min, corner(&studio, [0, 0, 0]));

    assert!(studio.undo());
    assert!(moves(&studio).iter().all(|step| *step == [0.0; 3]));
}

#[test]
fn shift_picks_more_points_and_they_move_together() {
    let mut studio = latticed();
    studio.lattice.toggle(0, 0);
    let screen = screen();
    let a = screen.point(corner(&studio, [1, 1, 1])).unwrap();
    let b = screen.point(corner(&studio, [0, 1, 1])).unwrap();
    studio.lattice_mouse(&screen, press(a, false));
    studio.lattice_mouse(&screen, let_go(a));
    studio.lattice_mouse(&screen, press(b, true));
    assert_eq!(studio.lattice.picked.len(), 2);
    studio.lattice_mouse(&screen, hold(b + egui::vec2(0.0, -40.0)));
    studio.lattice_mouse(&screen, let_go(b + egui::vec2(0.0, -40.0)));
    let moved = moves(&studio);
    let one = moved[lattice_index([2, 2, 2], [1, 1, 1])];
    let two = moved[lattice_index([2, 2, 2], [0, 1, 1])];
    assert!(one[1] > 0.1);
    let gap = Vec3::from(one).distance(Vec3::from(two));
    assert!(gap < 1e-4, "the same move for both: {one:?} {two:?}");
    // A click on nothing lets them go.
    studio.lattice_mouse(&screen, press(egui::pos2(5.0, 5.0), false));
    assert!(studio.lattice.picked.is_empty());
}

#[test]
fn leaving_object_mode_ends_editing_points() {
    let mut studio = latticed();
    studio.lattice.toggle(0, 0);
    studio.doc.as_mut().unwrap().toggle_mode();
    let screen = screen();
    let at = screen.point(corner(&studio, [1, 1, 1])).unwrap();
    assert!(studio.lattice_mouse(&screen, press(at, false)).is_none());
    assert_eq!(studio.lattice.editing, None);
    assert!(moves(&studio).iter().all(|step| *step == [0.0; 3]));
}

/// Pictures (with `AXCENITY_SNAPSHOTS`): a square column twisted, then
/// bent; a ball with its lattice's top point pulled up, being edited.
#[test]
fn the_tab_draws_bent_twisted_and_latticed_shapes() {
    use axcenity_mesh_edit::{Axis, ModelDoc, PrimitiveSettings, PrimitiveShape};
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let shoot = |studio: &mut ModelStudio, name: &str| {
        crate::snapshot::snapshot_rendered(
            &folder.join(name),
            egui::vec2(1000.0, 700.0),
            vec![Vec::new(); 3],
            |ui, render| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let _ = studio.show(ui, Some(render), &[], Snap::default(), true);
                });
            },
        );
    };

    let mut column = PrimitiveSettings::of(PrimitiveShape::Cylinder);
    column.segments = 4;
    column.rings = 32;
    column.height = 4.0;
    let mut doc = StudioDoc::new(String::new(), ModelDoc::primitive(&column), false);
    doc.set_modifiers(
        "Add Twist",
        vec![
            Modifier::new(ModifierKind::Twist {
                axis: Axis::Y,
                angle: 180.0,
            }),
            Modifier::new(ModifierKind::Bend {
                axis: Axis::Y,
                toward: Axis::X,
                angle: 120.0,
            }),
        ],
    );
    let mut studio = studio_with(doc);
    studio.view.look_from(0.0, 15.0, 1.0);
    shoot(&mut studio, "model-studio-twist-bend.png");

    let mut ball = PrimitiveSettings::of(PrimitiveShape::UvSphere);
    ball.segments = 32;
    ball.rings = 20;
    let mut doc = StudioDoc::new(String::new(), ModelDoc::primitive(&ball), false);
    let mut moves = vec![[0.0; 3]; 27];
    let top = lattice_index([3, 3, 3], [1, 2, 1]);
    moves[top] = [0.0, 1.2, 0.0];
    moves[lattice_index([3, 3, 3], [2, 0, 2])] = [0.5, -0.3, 0.5];
    doc.set_modifiers(
        "Add Lattice",
        vec![Modifier::new(ModifierKind::Lattice {
            size: [3, 3, 3],
            moves,
        })],
    );
    let mut studio = studio_with(doc);
    studio.lattice.toggle(0, 0);
    studio.lattice.picked.insert(top);
    studio.view.look_from(35.0, 20.0, 0.8);
    shoot(&mut studio, "model-studio-lattice.png");
}
