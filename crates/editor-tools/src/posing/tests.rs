use std::path::Path;
use std::sync::Arc;

use axcenity_assets::{Assets, Model};
use axcenity_core::{ClassName, Value, Vector3};
use axcenity_render::Camera;

use super::*;

fn noodle() -> Arc<Model> {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/animation");
    Assets::new(example)
        .model_blocking("assets/models/noodle.fbx")
        .unwrap()
}

/// A MeshPart twice the noodle's size, turned and moved.
fn part(world: &mut World, model: &Model) -> InstanceId {
    let part = world.create(ClassName::MeshPart).unwrap();
    let [x, y, z] = model.size.map(|length| length * 2.0);
    for (name, value) in [
        ("Size", Value::Vector3(Vector3::new(x, y, z))),
        ("Position", Value::Vector3(Vector3::new(4.0, 1.5, 0.0))),
        ("Orientation", Value::Vector3(Vector3::new(0.0, 90.0, 0.0))),
    ] {
        world.set_property(part, name, value).unwrap();
    }
    part
}

#[test]
fn turning_a_bone_in_the_world_turns_its_joint_that_way() {
    let model = noodle();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let (mid, top) = (rig.bone("Mid").unwrap(), rig.bone("Top").unwrap());
    let joints = skeleton.joints();
    let turn = Quat::from_rotation_x(0.5);
    let turned = skeleton.turned(mid, turn).unwrap();
    let mut after = pose.clone();
    after[mid] = turned;
    let moved = Skeleton::on(&world, part, rig, &after, &[])
        .unwrap()
        .joints();
    // Mid stays put; Top swings around Mid by the same turn in the world.
    assert!(moved[mid].abs_diff_eq(joints[mid], 1e-4));
    let expected = joints[mid] + turn * (joints[top] - joints[mid]);
    assert!(
        moved[top].abs_diff_eq(expected, 1e-3),
        "{:?} vs {expected:?}",
        moved[top]
    );
}

#[test]
fn moving_the_root_moves_its_joint_by_as_much_in_the_world() {
    let model = noodle();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let root = rig.bone("Root").unwrap();
    assert!(skeleton.is_root(root));
    assert!(!skeleton.is_root(rig.bone("Mid").unwrap()));
    let by = Vec3::new(0.0, 0.5, 0.25);
    let mut after = pose.clone();
    after[root] = skeleton.moved(root, by).unwrap();
    let moved = Skeleton::on(&world, part, rig, &after, &[])
        .unwrap()
        .joints();
    assert!(moved[root].abs_diff_eq(skeleton.joints()[root] + by, 1e-3));
}

/// A camera `back` model heights in front of `joint` (and `off` to the
/// side and up).
fn camera_at(model: &Model, joint: Vec3, off: Vec3) -> Camera {
    let height = model.size.iter().copied().fold(0.0, f32::max) * 2.0;
    Camera {
        position: joint + (Vec3::Z * 3.0 + off) * height,
        look_at: joint,
        fov_y_degrees: 50.0,
    }
}

/// One frame of a preview filling a 640×480 window, seen through
/// `camera`: what posing found, and the screen it drew through.
#[allow(clippy::too_many_arguments)] // Each is a different input to the frame.
fn frame(
    ctx: &egui::Context,
    camera: Camera,
    poser: &mut Poser,
    skeleton: &Skeleton,
    settings: &PoseSettings,
    events: Vec<egui::Event>,
    modifiers: egui::Modifiers,
) -> (Interaction, Screen) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(640.0, 480.0),
        )),
        events: std::iter::once(egui::Event::ModifiersChanged(modifiers))
            .chain(events)
            .collect(),
        ..Default::default()
    };
    let mut out = None;
    let _ = crate::theme::run(ctx, input, |ui| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let size = ui.available_size();
                let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
                let screen = Screen::new(camera, rect);
                let done = poser.interact(ui, &response, &screen, skeleton, settings);
                out = Some((done, screen));
            });
    });
    out.expect("drawn")
}

/// Grabs the selected bone's `handle` and moves the mouse each of
/// `moves` points from where it grabbed, forward along the handle as
/// drawn there, with those keys held, then lets go.
/// Returns the bone's transform after each move.
fn drag_handle(
    camera: Camera,
    poser: &mut Poser,
    skeleton: &Skeleton,
    settings: &PoseSettings,
    handle: Handle,
    moves: &[(f32, egui::Modifiers)],
) -> Vec<BoneTransform> {
    let selected = poser.selected.expect("a bone is selected");
    drag_handle_posing(camera, poser, skeleton, settings, handle, moves)
        .into_iter()
        .map(|bones| {
            bones
                .into_iter()
                .find(|(bone, _)| *bone == selected)
                .expect("the dragged bone is posed")
                .1
        })
        .collect()
}

/// [`drag_handle`], returning every bone each move posed.
fn drag_handle_posing(
    camera: Camera,
    poser: &mut Poser,
    skeleton: &Skeleton,
    settings: &PoseSettings,
    handle: Handle,
    moves: &[(f32, egui::Modifiers)],
) -> Vec<Vec<(usize, BoneTransform)>> {
    let ctx = theme::test_context();
    let none = egui::Modifiers::NONE;
    let away = vec![egui::Event::PointerMoved(egui::pos2(2.0, 2.0))];
    let (done, _) = frame(&ctx, camera, poser, skeleton, settings, away, none);
    let shape = done
        .shapes
        .iter()
        .find(|shape| shape.handle == handle)
        .expect("the handle shows");
    let lines = shape.lines();
    let [a, b] = lines[lines.len() / 2];
    let grab = a.lerp(b, 0.5);
    let forward = (b - a).normalized();
    let at = |pos| vec![egui::Event::PointerMoved(pos)];
    frame(&ctx, camera, poser, skeleton, settings, at(grab), none);
    let press = |pressed| egui::Event::PointerButton {
        pos: grab,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: none,
    };
    frame(
        &ctx,
        camera,
        poser,
        skeleton,
        settings,
        vec![press(true)],
        none,
    );
    assert!(poser.drag.is_some(), "{handle:?} was grabbed");
    let mut posed = Vec::new();
    for &(by, modifiers) in moves {
        let (done, _) = frame(
            &ctx,
            camera,
            poser,
            skeleton,
            settings,
            at(grab + forward * by),
            modifiers,
        );
        match done.event {
            Some(BoneEvent::Pose(bones)) => posed.push(bones),
            other => panic!("the bone wasn't posed: {other:?}"),
        }
    }
    frame(
        &ctx,
        camera,
        poser,
        skeleton,
        settings,
        vec![press(false)],
        none,
    );
    posed
}

const CTRL: egui::Modifiers = egui::Modifiers::COMMAND;
const NONE: egui::Modifiers = egui::Modifiers::NONE;

/// How far `bone`'s joint is moved in the world with `transform`.
fn joint_moved(skeleton: &Skeleton, bone: usize, transform: BoneTransform) -> Vec3 {
    let mut pose = skeleton.pose.to_vec();
    pose[bone] = transform;
    let moved = Skeleton {
        pose: &pose,
        ..*skeleton
    }
    .joints();
    moved[bone] - skeleton.joints()[bone]
}

/// How many `step`s `distance` is, and how far that is from whole.
fn steps(distance: f32, step: f32) -> (f32, f32) {
    let steps = distance / step;
    (steps, (steps - steps.round()).abs())
}

#[test]
fn move_snap_moves_the_root_in_steps_and_ctrl_lets_it_go_free_while_held() {
    let model = noodle();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let root = rig.bone("Root").unwrap();
    let camera = camera_at(&model, skeleton.joints()[root], Vec3::new(0.3, 0.4, 0.0));
    let mut poser = Poser {
        selected: Some(root),
        tool: Tool::Move,
        ..Poser::default()
    };
    let settings = PoseSettings::default();
    assert_eq!(settings.snap.move_step, 0.05, "it starts at 0.05 units");
    let posed = drag_handle(
        camera,
        &mut poser,
        &skeleton,
        &settings,
        Handle::Move(gizmo::Axis::X),
        &[(23.0, NONE), (61.0, NONE), (61.0, CTRL), (61.0, NONE)],
    );
    let moved: Vec<Vec3> = posed
        .into_iter()
        .map(|transform| joint_moved(&skeleton, root, transform))
        .collect();
    for (i, by) in moved.iter().enumerate() {
        assert!(by.y.abs() < 1e-4 && by.z.abs() < 1e-4, "only along X: {by}");
        assert!(by.x > 0.0, "move {i} goes right: {by}");
    }
    let (count, off) = steps(moved[0].x, 0.05);
    assert!(
        off < 1e-2 && count >= 1.0,
        "a whole number of steps: {count}"
    );
    assert!(steps(moved[1].x, 0.05).1 < 1e-2);
    // Ctrl: free, off the steps; letting go snaps back to the step.
    let (_, free_off) = steps(moved[2].x, 0.05);
    assert!(free_off > 0.02, "free with Ctrl: {}", moved[2].x);
    assert!((moved[3].x - moved[1].x).abs() < 1e-4, "snapped again");
    assert!((moved[3].x - (moved[2].x / 0.05).round() * 0.05).abs() < 1e-4);
}

#[test]
fn ctrl_flips_snapping_for_turns_and_moves_whether_it_is_off_or_on() {
    let model = noodle();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let top = rig.bone("Top").unwrap();
    let root = rig.bone("Root").unwrap();
    let joints = skeleton.joints();
    let camera = camera_at(&model, joints[top], Vec3::ZERO);
    // How far each drag turns Top with its Z ring (facing the camera),
    // in degrees, with and without Ctrl.
    let turns = |settings: &PoseSettings| -> Vec<f32> {
        let mut poser = Poser {
            selected: Some(top),
            ..Poser::default()
        };
        let along = 50.0;
        drag_handle(
            camera,
            &mut poser,
            &skeleton,
            settings,
            Handle::Rotate(gizmo::Axis::Z),
            &[(along, NONE), (along, CTRL), (along, NONE)],
        )
        .into_iter()
        .map(|t| t.rotation.angle_between(pose[top].rotation).to_degrees())
        .collect()
    };
    let mut fifteen = PoseSettings::default();
    fifteen.snap.rotate_step = 15.0;
    let snapped = turns(&fifteen);
    assert!(
        steps(snapped[0], 15.0).1 < 1e-2 && snapped[0] > 1.0,
        "{snapped:?}"
    );
    assert!(
        steps(snapped[1], 15.0).1 > 0.05,
        "Ctrl turns freely: {snapped:?}"
    );
    assert_eq!(snapped[0], snapped[2], "letting go snaps again");

    let mut off = fifteen;
    off.snap.rotate_on = false;
    let free = turns(&off);
    assert!(steps(free[0], 15.0).1 > 0.05, "Off turns freely: {free:?}");
    assert!((free[0] - snapped[1]).abs() < 1e-2, "as freely as Ctrl did");
    assert!(
        (free[1] - snapped[0]).abs() < 1e-2,
        "Ctrl snaps to the step Off kept"
    );
    assert!((free[2] - free[0]).abs() < 1e-3);

    // Moves too: Off with Ctrl moves in the kept 0.05-unit steps.
    let mut poser = Poser {
        selected: Some(root),
        tool: Tool::Move,
        ..Poser::default()
    };
    let mut no_move_snap = PoseSettings::default();
    no_move_snap.snap.move_on = false;
    let camera = camera_at(&model, joints[root], Vec3::new(0.3, 0.4, 0.0));
    let right = 61.0;
    let moved: Vec<f32> = drag_handle(
        camera,
        &mut poser,
        &skeleton,
        &no_move_snap,
        Handle::Move(gizmo::Axis::X),
        &[(right, NONE), (right, CTRL)],
    )
    .into_iter()
    .map(|t| joint_moved(&skeleton, root, t).x)
    .collect();
    assert!(steps(moved[0], 0.05).1 > 0.02, "free when Off: {moved:?}");
    assert!(
        steps(moved[1], 0.05).1 < 1e-2,
        "stepped with Ctrl: {moved:?}"
    );
}

#[test]
fn world_and_local_turn_the_gizmo_without_moving_the_bone() {
    let model = noodle();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let top = rig.bone("Top").unwrap();
    let camera = camera_at(&model, skeleton.joints()[top], Vec3::new(0.8, 0.6, 0.0));
    let mut poser = Poser {
        selected: Some(top),
        ..Poser::default()
    };
    let mut settings = PoseSettings::default();
    settings.snap.rotate_on = false;
    let bone_turn = skeleton.gizmo_pose(top).unwrap().rotation;
    assert!(
        bone_turn.angle_between(Quat::IDENTITY) > 0.1,
        "Top is turned in the world"
    );

    // Switching moves only the gizmo: same place, the bone's own turn,
    // and nothing is posed.
    let (_, _, _, world_frame) = poser.gizmo_frame(&skeleton, &settings).unwrap();
    settings.axes = Axes::Local;
    let (_, _, _, local_frame) = poser.gizmo_frame(&skeleton, &settings).unwrap();
    assert!(world_frame.position.abs_diff_eq(local_frame.position, 1e-5));
    assert!(world_frame.rotation.angle_between(Quat::IDENTITY) < 1e-5);
    assert!(local_frame.rotation.angle_between(bone_turn) < 1e-5);
    let ctx = theme::test_context();
    for axes in [Axes::World, Axes::Local, Axes::World] {
        settings.axes = axes;
        let still = vec![egui::Event::PointerMoved(egui::pos2(2.0, 2.0))];
        let (done, _) = frame(&ctx, camera, &mut poser, &skeleton, &settings, still, NONE);
        assert_eq!(done.event, None, "switching to {axes:?} poses nothing");
    }

    // Dragging the X ring turns Top around the world's X, or its own.
    let turn_axis = |settings: &PoseSettings, poser: &mut Poser| {
        let posed = drag_handle(
            camera,
            poser,
            &skeleton,
            settings,
            Handle::Rotate(gizmo::Axis::X),
            &[(30.0, NONE)],
        );
        let mut after = pose.clone();
        after[top] = posed[0];
        let turned = Skeleton {
            pose: &after,
            ..skeleton
        }
        .gizmo_pose(top)
        .unwrap()
        .rotation;
        let (axis, angle) = (turned * bone_turn.inverse()).to_axis_angle();
        assert!(angle > 0.05, "it turned");
        // Turning around the joint leaves the joint where it was.
        let joint = Skeleton {
            pose: &after,
            ..skeleton
        }
        .joints()[top];
        assert!(joint.abs_diff_eq(skeleton.joints()[top], 1e-4));
        axis
    };
    settings.axes = Axes::World;
    let around = turn_axis(&settings, &mut poser);
    assert!(around.dot(Vec3::X).abs() > 0.999, "the world's X: {around}");
    settings.axes = Axes::Local;
    let around = turn_axis(&settings, &mut poser);
    let own_x = bone_turn * Vec3::X;
    assert!(
        around.dot(own_x).abs() > 0.999,
        "Top's own X: {around} vs {own_x}"
    );
}

#[test]
fn shift_turns_a_bone_a_quarter_as_fast_and_letting_go_does_not_jump() {
    let model = noodle();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let top = rig.bone("Top").unwrap();
    let camera = camera_at(&model, skeleton.joints()[top], Vec3::ZERO);
    let mut poser = Poser {
        selected: Some(top),
        ..Poser::default()
    };
    let mut settings = PoseSettings::default();
    settings.snap.rotate_on = false;
    let shift = egui::Modifiers::SHIFT;
    let angles: Vec<f32> = drag_handle(
        camera,
        &mut poser,
        &skeleton,
        &settings,
        Handle::Rotate(gizmo::Axis::Z),
        &[(40.0, NONE), (80.0, shift), (80.0, NONE), (120.0, NONE)],
    )
    .into_iter()
    .map(|t| t.rotation.angle_between(pose[top].rotation))
    .collect();
    // Straight along the ring's edge the bone turns by how far round the
    // mouse has gone.
    let round = |points: f32| (points * gizmo::TURN_PER_POINT).atan();
    let normal = angles[0];
    assert!((normal - round(40.0)).abs() < 1e-3, "{angles:?}");
    let fine = normal + (round(80.0) - round(40.0)) * gizmo::FINE_TURN;
    assert!((angles[1] - fine).abs() < 1e-3, "a quarter: {angles:?}");
    assert!((angles[2] - angles[1]).abs() < 1e-4, "no jump: {angles:?}");
    let full = angles[2] + round(120.0) - round(80.0);
    assert!((angles[3] - full).abs() < 1e-3, "full speed: {angles:?}");
}

#[test]
fn the_tree_leaves_out_unnamed_bones() {
    let model = noodle();
    let rig = model.rig.as_ref().unwrap();
    let rows: Vec<(&str, usize)> = bone_rows(rig)
        .into_iter()
        .map(|(bone, depth)| (rig.bones[bone].name.as_str(), depth))
        .collect();
    assert_eq!(rows, [("Root", 0), ("Mid", 1), ("Top", 2), ("Hat", 3)]);
}

/// The names of the shown rows of `model`'s tree.
fn shown(folds: &mut Folds, model: &str, rig: &Rig, keys: &[usize]) -> Vec<String> {
    folds
        .rows(model, rig, keys)
        .into_iter()
        .map(|row| rig.bones[row.bone].name.clone())
        .collect()
}

#[test]
fn a_full_rigs_bone_tree_folds_unfolds_and_collapses_to_its_root() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/events");
    let walking = "assets/models/Walking/Walking.glb";
    let model = Assets::new(example).model_blocking(walking).unwrap();
    let rig = model.rig.as_deref().unwrap();
    let all = bone_rows(rig);
    assert!(all.len() > 40, "a full rig has many bones");
    let no_keys = vec![0; rig.bones.len()];
    let mut folds = Folds::default();

    // It opens with three levels showing: the armature, Root, Hips… but
    // not what's under them.
    let rows = folds.rows(walking, rig, &no_keys);
    assert!(rows.iter().all(|row| row.depth < OPEN_LEVELS));
    assert!(rows.len() < all.len());
    // Three bones down the middle: Root, Hips and Spine.
    let spine = rig.bone("Root").unwrap();
    let spine1 = rig.bone("Hips").unwrap();
    let spine2 = rig.bone("Spine").unwrap();
    let row_of = |rows: &[TreeRow], bone| rows.iter().find(|row| row.bone == bone).cloned();
    assert_eq!(row_of(&rows, spine).unwrap().folded, Some(false));
    assert_eq!(row_of(&rows, spine1).unwrap().folded, Some(true));
    assert!(row_of(&rows, spine2).is_none());

    // Unfolding Hips shows Spine (folded, as it's below the third
    // level); folding Root hides both.
    folds.toggle(walking, rig, spine1);
    let rows = folds.rows(walking, rig, &no_keys);
    assert_eq!(row_of(&rows, spine2).unwrap().folded, Some(true));
    folds.toggle(walking, rig, spine);
    let rows = folds.rows(walking, rig, &no_keys);
    assert!(row_of(&rows, spine1).is_none() && row_of(&rows, spine2).is_none());
    // A folded bone shows a dot when a bone under it has keys.
    let mut keys = no_keys.clone();
    keys[rig.bone("Head").unwrap()] = 3;
    assert!(
        row_of(&folds.rows(walking, rig, &keys), spine)
            .unwrap()
            .hidden_keys
    );
    // Unfolding Root again brings Hips back as it was: unfolded.
    folds.toggle(walking, rig, spine);
    let rows = folds.rows(walking, rig, &no_keys);
    assert_eq!(row_of(&rows, spine1).unwrap().folded, Some(false));

    // Collapse all leaves only the root; Expand all shows every bone.
    folds.collapse_all(walking, rig);
    assert_eq!(shown(&mut folds, walking, rig, &no_keys), ["AxcenityHuman"]);
    folds.expand_all(walking, rig);
    assert_eq!(folds.rows(walking, rig, &no_keys).len(), all.len());

    // Each model keeps its own folds.
    let noodle = noodle();
    let noodle_rig = noodle.rig.as_deref().unwrap();
    folds.collapse_all("assets/models/noodle.fbx", noodle_rig);
    assert_eq!(folds.rows(walking, rig, &no_keys).len(), all.len());
    assert_eq!(
        shown(&mut folds, "assets/models/noodle.fbx", noodle_rig, &[0; 8]),
        ["Root"]
    );
}

fn humanoid() -> Arc<Model> {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/events");
    Assets::new(example)
        .model_blocking("assets/models/Walking/Walking.glb")
        .unwrap()
}

/// How far each named bone's joint is from its named parent's, in the
/// rig's file space (0 for a root, which moves freely).
fn bone_lengths(rig: &Rig, pose: &[BoneTransform]) -> Vec<f32> {
    let joints = ik::joint_positions(rig, pose);
    named_parents(rig)
        .iter()
        .enumerate()
        .map(|(bone, parent)| match parent {
            Some(p) if !super::is_root(rig, bone) => joints[*p].distance(joints[bone]),
            _ => 0.0,
        })
        .collect()
}

fn assert_lengths_kept(rig: &Rig, before: &[BoneTransform], after: &[BoneTransform]) {
    let (before, after) = (bone_lengths(rig, before), bone_lengths(rig, after));
    for (bone, (a, b)) in before.iter().zip(&after).enumerate() {
        assert!(
            (a - b).abs() <= a * 1e-4 + 1e-5,
            "{}: {a} became {b}",
            rig.bones[bone].name
        );
    }
}

/// `pose` with `bones` posed.
fn with(pose: &[BoneTransform], bones: &[(usize, BoneTransform)]) -> Vec<BoneTransform> {
    let mut pose = pose.to_vec();
    for (bone, transform) in bones {
        pose[*bone] = *transform;
    }
    pose
}

#[test]
fn dragging_a_hand_moves_it_to_the_mouse_turning_the_arms_two_bones() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let bone = |name: &str| rig.bone(name).unwrap();
    let (hand, forearm, arm) = (bone("LeftHand"), bone("LeftLowerArm"), bone("LeftUpperArm"));
    // The rest pose's arm is straight, so the hand can only go further
    // off; bend the elbow first.
    let mut pose = rig.rest_pose();
    pose[forearm].rotation *= Quat::from_rotation_z(1.0);
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let joint = skeleton.joints()[hand];
    let camera = camera_at(&model, joint, Vec3::new(0.3, 0.2, 0.0));
    let mut poser = Poser {
        selected: Some(hand),
        tool: Tool::Move,
        ..Poser::default()
    };
    let mut settings = PoseSettings::default();
    settings.snap.move_on = false;
    assert_eq!(
        settings.chain, 2,
        "the parent and grandparent to start with"
    );

    // Grab the hand's joint itself and drag it up and to the side.
    let ctx = theme::test_context();
    let (_, screen) = frame(&ctx, camera, &mut poser, &skeleton, &settings, vec![], NONE);
    let grab = screen.point(joint).unwrap();
    let at = |pos| vec![egui::Event::PointerMoved(pos)];
    let press = |pressed| egui::Event::PointerButton {
        pos: grab,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: NONE,
    };
    frame(
        &ctx,
        camera,
        &mut poser,
        &skeleton,
        &settings,
        at(grab),
        NONE,
    );
    frame(
        &ctx,
        camera,
        &mut poser,
        &skeleton,
        &settings,
        vec![press(true)],
        NONE,
    );
    assert!(
        matches!(
            poser.drag,
            Some(Dragging {
                grip: Grip::Free { .. },
                ..
            })
        ),
        "the joint itself was grabbed"
    );
    // Toward the shoulder, and a little across, so the hand can get
    // there.
    let joints = skeleton.joints();
    let shoulder = screen.point(joints[arm]).unwrap();
    let inward = (shoulder - grab).normalized();
    let to = grab + inward * 14.0 + egui::vec2(-inward.y, inward.x) * 6.0;
    let target = on_plane(screen.ray(to), joint, screen.ray(grab).direction).unwrap();
    let reach = joints[arm].distance(joints[forearm]) + joints[forearm].distance(joint);
    assert!(joints[arm].distance(target) < reach * 0.98, "in reach");
    let (done, screen) = frame(&ctx, camera, &mut poser, &skeleton, &settings, at(to), NONE);
    let Some(BoneEvent::Pose(bones)) = done.event else {
        panic!("nothing was posed: {:?}", done.event);
    };
    let after = with(&pose, &bones);
    let moved = Skeleton {
        pose: &after,
        ..skeleton
    };
    let shown = screen.point(moved.joints()[hand]).unwrap();
    assert!(
        shown.distance(to) < 0.5,
        "the hand is under the mouse: {shown:?} vs {to:?}"
    );
    let turned: Vec<usize> = bones
        .iter()
        .filter(|(b, t)| differs(t, &pose[*b]))
        .map(|(b, _)| *b)
        .collect();
    let mut expected = vec![arm, forearm];
    expected.sort();
    assert_eq!(
        turned, expected,
        "the forearm and upper arm turned, nothing else"
    );
    assert_lengths_kept(rig, &pose, &after);
    frame(
        &ctx,
        camera,
        &mut poser,
        &skeleton,
        &settings,
        vec![press(false)],
        NONE,
    );
    assert!(poser.drag.is_none());
}

#[test]
fn chain_one_to_four_turns_that_many_bones_above_the_hand() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let bone = |name: &str| rig.bone(name).unwrap();
    let hand = bone("LeftHand");
    let above = ["LeftLowerArm", "LeftUpperArm", "LeftShoulder", "UpperChest"].map(bone);
    let target = skeleton.joints()[hand] + Vec3::new(0.1, 0.15, 0.1) * model.size[1];
    for chain in CHAIN_LENGTHS {
        let posed = skeleton.pose_with(Posing::Reach(hand, target), chain, &Pins::new());
        let mut expected = above[..chain].to_vec();
        expected.sort();
        assert_eq!(posed.changed, expected, "a chain of {chain}");
        assert_lengths_kept(rig, &pose, &posed.pose);
    }
}

#[test]
fn with_both_feet_pinned_moving_the_hips_down_bends_the_knees_forward_and_the_feet_stay() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let bone = |name: &str| rig.bone(name).unwrap();
    let hips = bone("Hips");
    let legs = [
        (bone("LeftUpperLeg"), bone("LeftLowerLeg"), bone("LeftFoot")),
        (
            bone("RightUpperLeg"),
            bone("RightLowerLeg"),
            bone("RightFoot"),
        ),
    ];
    let mut poser = Poser {
        selected: Some(hips),
        tool: Tool::Move,
        ..Poser::default()
    };
    poser.for_clip("assets/animations/Walking/Crouch.anim.json");
    for (_, _, foot) in legs {
        poser.pin(&skeleton, foot);
    }
    let joints = skeleton.joints();
    let leg = joints[legs[0].0].distance(joints[legs[0].2]);
    let forward = skeleton.to_world().transform_vector3(Vec3::Z).normalize();
    // How far forward the knee sits off the line from hip to foot.
    let knee_out = |joints: &[Vec3], (hip, knee, foot): (usize, usize, usize)| {
        let line = (joints[foot] - joints[hip]).normalize();
        let off = joints[knee] - joints[hip];
        (off - line * off.dot(line)).dot(forward)
    };
    let settings = PoseSettings::default();
    let down = Posing::Reach(hips, joints[hips] - Vec3::Y * leg * 0.15);
    let posed = poser.pose(&skeleton, down, &settings);
    assert_eq!(posed.slipped, Vec::<usize>::new());
    let after = Skeleton {
        pose: &posed.pose,
        ..skeleton
    }
    .joints();
    assert!(after[hips].abs_diff_eq(joints[hips] - Vec3::Y * leg * 0.15, 1e-4));
    for leg_bones in legs {
        let (_, _, foot) = leg_bones;
        assert!(
            after[foot].distance(joints[foot]) < leg * 1e-3,
            "{} stays: {} moved",
            rig.bones[foot].name,
            after[foot].distance(joints[foot])
        );
        let (was, now) = (knee_out(&joints, leg_bones), knee_out(&after, leg_bones));
        assert!(
            now > was && now > leg * 0.05,
            "the knee bends forward: {was} to {now}"
        );
    }
    assert_lengths_kept(rig, &pose, &posed.pose);
    // The answer is the same every time, and the pins stay put.
    assert_eq!(poser.pose(&skeleton, down, &settings), posed);
    let pins: Vec<usize> = poser.pins().keys().copied().collect();
    assert_eq!(pins, [legs[0].2, legs[1].2]);

    // Lifting the hips out of the legs' reach can't keep the feet: it
    // says so rather than moving them quietly.
    let up = Posing::Reach(hips, joints[hips] + Vec3::Y * leg * 2.0);
    let posed = poser.pose(&skeleton, up, &settings);
    assert_eq!(posed.slipped, [legs[0].2, legs[1].2]);
    let message = slipped_message(rig, &posed.slipped);
    assert!(message.contains("LeftFoot") && message.contains("RightFoot"));
}

#[test]
fn pins_belong_to_one_clip() {
    let model = noodle();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let (hat, top) = (rig.bone("Hat").unwrap(), rig.bone("Top").unwrap());
    let mut poser = Poser::default();
    poser.for_clip("Wave.anim.json");
    poser.pin(&skeleton, hat);
    poser.for_clip("Bow.anim.json");
    assert!(poser.pins().is_empty(), "another clip has none");
    poser.pin(&skeleton, top);
    poser.for_clip("Wave.anim.json");
    assert_eq!(poser.pins().keys().copied().collect::<Vec<_>>(), [hat]);
    poser.unpin(hat);
    assert!(poser.pins().is_empty());
    poser.for_clip("Bow.anim.json");
    assert_eq!(poser.pins().keys().copied().collect::<Vec<_>>(), [top]);
}

fn finger(rig: &Rig, digit: axcenity_anim::Digit, segment: axcenity_anim::Segment) -> usize {
    HumanoidMap::detect(&rig.bones)
        .get(HumanBone::Finger(axcenity_anim::Side::Left, digit, segment))
        .expect("the finger bone")
}

#[test]
fn a_humanoids_bones_group_by_region_and_unmatched_bones_go_with_the_bone_above() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let regions = regions(rig).expect("a humanoid groups by region");
    let map = HumanoidMap::detect(&rig.bones);
    let region_of = |role| regions[map.get(role).unwrap()];
    assert_eq!(region_of(HumanBone::Hips), Some(Region::Body));
    assert_eq!(region_of(HumanBone::Chest), Some(Region::Spine));
    assert_eq!(region_of(HumanBone::Head), Some(Region::Head));
    let left = axcenity_anim::Side::Left;
    assert_eq!(region_of(HumanBone::LeftLowerArm), Some(Region::Arm(left)));
    assert_eq!(region_of(HumanBone::LeftHand), Some(Region::Hand(left)));
    assert_eq!(
        region_of(HumanBone::RightFoot),
        Some(Region::Leg(axcenity_anim::Side::Right))
    );
    // Every named bone has a region; a bone no role names (a finger's
    // tip, say) has the one of the bone above it.
    for (bone, info) in rig.bones.iter().enumerate() {
        assert_eq!(
            regions[bone].is_some(),
            !info.name.is_empty(),
            "{}",
            info.name
        );
        if !info.name.is_empty()
            && map.roles().all(|(_, b)| b != bone)
            && let Some(parent) = info.parent.filter(|&p| !rig.bones[p].name.is_empty())
        {
            assert_eq!(regions[bone], regions[parent], "{}", info.name);
        }
    }
    let hand = region_bones(rig, Region::Hand(left));
    assert!(hand.len() >= 16, "the hand and its fingers: {}", hand.len());
    // In body order: the hand, then the thumb to the little finger.
    assert_eq!(hand[0], map.get(HumanBone::LeftHand).unwrap());
    let thumb = finger(
        rig,
        axcenity_anim::Digit::Thumb,
        axcenity_anim::Segment::Proximal,
    );
    let little = finger(
        rig,
        axcenity_anim::Digit::Little,
        axcenity_anim::Segment::Distal,
    );
    let place = |bone| hand.iter().position(|&b| b == bone).unwrap();
    assert!(place(thumb) < place(little));
    assert_eq!(short_name("LeftIndexProximal"), "IndexProximal");
    assert_eq!(short_name("Leftover"), "Leftover");
    // A rig that isn't a humanoid isn't grouped.
    assert!(super::regions(noodle().rig.as_ref().unwrap()).is_none());
}

#[test]
fn the_drawer_lists_a_humanoid_by_region_folded_and_shows_a_regions_bones_when_unfolded() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let keys = vec![0; rig.bones.len()];
    let mut folds = Folds::default();
    let rows = folds.drawer_rows("walker", rig, &keys);
    let headers: Vec<&str> = rows
        .iter()
        .map(|row| match row {
            RegionRow::Header { region, .. } => region.label(),
            RegionRow::Bone(_) => panic!("everything starts folded: {row:?}"),
        })
        .collect();
    assert_eq!(
        headers,
        [
            "Body",
            "Spine",
            "Head",
            "Left arm",
            "Left hand",
            "Right arm",
            "Right hand",
            "Left leg",
            "Right leg"
        ]
    );
    let left_hand = Region::Hand(axcenity_anim::Side::Left);
    folds.open_region("walker", left_hand);
    let shown: Vec<usize> = folds
        .drawer_rows("walker", rig, &keys)
        .into_iter()
        .filter_map(|row| match row {
            RegionRow::Bone(row) => Some(row.bone),
            RegionRow::Header { .. } => None,
        })
        .collect();
    assert_eq!(shown, region_bones(rig, left_hand));
    folds.toggle_region("walker", left_hand);
    assert_eq!(folds.drawer_rows("walker", rig, &keys).len(), 9);
}

#[test]
fn shift_click_adds_and_removes_bones_and_isolate_shows_only_the_selection_and_below() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let map = HumanoidMap::detect(&rig.bones);
    let hand = map.get(HumanBone::LeftHand).unwrap();
    let head = map.get(HumanBone::Head).unwrap();
    let hips = map.get(HumanBone::Hips).unwrap();
    let mut poser = Poser::default();
    poser.click(hand, false);
    poser.click(head, true);
    assert_eq!(
        poser.selection(),
        [head, hand],
        "the gizmo moves to the new one"
    );
    poser.click(hand, true);
    assert_eq!(
        poser.selection(),
        [head],
        "clicking a selected bone again takes it out"
    );
    poser.click(hips, false);
    assert_eq!(poser.selection(), [hips], "a plain click selects only it");

    poser.click(hand, false);
    poser.isolate = true;
    let visible = poser.visible(rig);
    let index = finger(
        rig,
        axcenity_anim::Digit::Index,
        axcenity_anim::Segment::Distal,
    );
    assert!(visible[hand] && visible[index], "the hand and its fingers");
    assert!(!visible[head] && !visible[hips], "nothing else");
    poser.isolate = false;
    assert!(poser.visible(rig).iter().all(|&shown| shown));
}

#[test]
fn turning_one_of_several_selected_fingers_turns_each_of_them_the_same_way() {
    use axcenity_anim::{Digit, Segment};
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let index = finger(rig, Digit::Index, Segment::Proximal);
    let middle = finger(rig, Digit::Middle, Segment::Proximal);
    let ring = finger(rig, Digit::Ring, Segment::Proximal);
    let camera = camera_at(&model, skeleton.joints()[index], Vec3::ZERO);
    let mut poser = Poser::default();
    poser.select_all(&[index, middle, ring]);
    let mut settings = PoseSettings::default();
    settings.snap.rotate_on = false;
    let posed = drag_handle_posing(
        camera,
        &mut poser,
        &skeleton,
        &settings,
        Handle::Rotate(gizmo::Axis::Z),
        &[(60.0, NONE)],
    );
    let bones: BTreeMap<usize, BoneTransform> = posed[0].iter().copied().collect();
    let delta = pose[index].rotation.inverse() * bones[&index].rotation;
    assert!(delta.angle_between(Quat::IDENTITY) > 0.1, "it turned");
    for finger in [middle, ring] {
        let turned = bones.get(&finger).expect("turned with it");
        let expected = pose[finger].rotation * delta;
        assert!(
            turned.rotation.angle_between(expected) < 1e-4,
            "the same turn about its own joint"
        );
        assert_eq!(turned.translation, pose[finger].translation);
    }
}

#[test]
fn a_humanoid_has_hips_chest_head_hand_foot_elbow_and_knee_controls_and_the_noodle_has_none() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let bone = |name: &str| rig.bone(name).unwrap();
    let found: Vec<(ControlKind, usize)> = controls(rig)
        .into_iter()
        .map(|control| (control.kind, control.bone))
        .collect();
    use axcenity_anim::Side::{Left, Right};
    assert_eq!(
        found,
        vec![
            (ControlKind::Hips, bone("Hips")),
            (ControlKind::Chest, bone("UpperChest")),
            (ControlKind::Head, bone("Head")),
            (ControlKind::Hand(Left), bone("LeftHand")),
            (ControlKind::Hand(Right), bone("RightHand")),
            (ControlKind::Foot(Left), bone("LeftFoot")),
            (ControlKind::Foot(Right), bone("RightFoot")),
            (ControlKind::Elbow(Left), bone("LeftLowerArm")),
            (ControlKind::Elbow(Right), bone("RightLowerArm")),
            (ControlKind::Knee(Left), bone("LeftLowerLeg")),
            (ControlKind::Knee(Right), bone("RightLowerLeg")),
        ]
    );
    let noodle = noodle();
    assert!(controls(noodle.rig.as_ref().unwrap()).is_empty());
}

/// Presses at `from`, moves to each of `to`, and lets go, a frame each;
/// what each move posed.
#[allow(clippy::too_many_arguments)] // Each is a different input.
fn drag_from(
    ctx: &egui::Context,
    camera: Camera,
    poser: &mut Poser,
    skeleton: &Skeleton,
    settings: &PoseSettings,
    from: egui::Pos2,
    to: &[egui::Pos2],
) -> Vec<Option<BoneEvent>> {
    let at = |pos| vec![egui::Event::PointerMoved(pos)];
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: NONE,
    };
    frame(ctx, camera, poser, skeleton, settings, at(from), NONE);
    frame(
        ctx,
        camera,
        poser,
        skeleton,
        settings,
        vec![press(from, true)],
        NONE,
    );
    let mut events = Vec::new();
    for &pos in to {
        let (done, _) = frame(ctx, camera, poser, skeleton, settings, at(pos), NONE);
        events.push(done.event);
    }
    let last = to.last().copied().unwrap_or(from);
    frame(
        ctx,
        camera,
        poser,
        skeleton,
        settings,
        vec![press(last, false)],
        NONE,
    );
    events
}

#[test]
fn dragging_the_left_hand_control_picks_the_hand_and_bends_only_the_arm_whatever_was_selected() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let bone = |name: &str| rig.bone(name).unwrap();
    let (hand, forearm, arm) = (bone("LeftHand"), bone("LeftLowerArm"), bone("LeftUpperArm"));
    let mut pose = rig.rest_pose();
    pose[forearm].rotation *= Quat::from_rotation_z(1.0);
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let joint = skeleton.joints()[hand];
    let camera = camera_at(&model, joint, Vec3::new(0.3, 0.2, 0.0));
    // The right foot selected (its gizmo well away), with Rotate and a
    // long chain: the hand's control still drags the hand with its own
    // two bones.
    let mut poser = Poser {
        selected: Some(bone("RightFoot")),
        tool: Tool::Rotate,
        ..Poser::default()
    };
    let mut settings = PoseSettings::default();
    settings.snap.move_on = false;
    settings.chain = 4;
    let ctx = theme::test_context();
    let (done, screen) = frame(&ctx, camera, &mut poser, &skeleton, &settings, vec![], NONE);
    assert!(
        done.controls
            .iter()
            .any(|placed| placed.control.bone == hand),
        "the hand's control shows"
    );
    let grab = screen.point(joint).unwrap();
    let shoulder = screen.point(skeleton.joints()[arm]).unwrap();
    let inward = (shoulder - grab).normalized();
    let to = grab + inward * 14.0 + egui::vec2(-inward.y, inward.x) * 6.0;
    let events = drag_from(&ctx, camera, &mut poser, &skeleton, &settings, grab, &[to]);
    assert_eq!(
        poser.selected,
        Some(hand),
        "grabbing the control picks the hand"
    );
    assert_eq!(poser.tool, Tool::Move);
    let Some(Some(BoneEvent::Pose(bones))) = events.last() else {
        panic!("nothing was posed: {events:?}");
    };
    let after = with(&pose, bones);
    let turned: Vec<usize> = bones
        .iter()
        .filter(|(b, t)| differs(t, &pose[*b]))
        .map(|(b, _)| *b)
        .collect();
    let mut expected = vec![arm, forearm];
    expected.sort();
    assert_eq!(turned, expected, "two bones, not the chain of 4");
    let moved = Skeleton {
        pose: &after,
        ..skeleton
    };
    let shown = screen.point(moved.joints()[hand]).unwrap();
    assert!(
        shown.distance(to) < 0.5,
        "the hand follows the mouse: {shown:?} vs {to:?}"
    );
    assert_lengths_kept(rig, &pose, &after);
}

/// A point on `kind`'s ring on `screen`, as far from every hand and foot
/// handle as the ring gets.
fn on_ring(interaction: &Interaction, screen: &Screen, kind: ControlKind) -> egui::Pos2 {
    let ring = interaction
        .controls
        .iter()
        .find(|placed| placed.control.kind == kind)
        .expect("the ring shows");
    let handles: Vec<egui::Pos2> = interaction
        .controls
        .iter()
        .filter(|placed| !placed.control.kind.is_ring())
        .filter_map(|placed| screen.point(placed.joint))
        .collect();
    controls::ring_lines(ring, screen)
        .into_iter()
        .map(|[a, b]| a.lerp(b, 0.5))
        .max_by(|a, b| {
            let clear = |p: &egui::Pos2| {
                handles
                    .iter()
                    .map(|h| h.distance(*p))
                    .fold(f32::INFINITY, f32::min)
            };
            clear(a).total_cmp(&clear(b))
        })
        .unwrap()
}

#[test]
fn clicking_the_chest_ring_picks_the_chest_to_turn() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let chest = rig.bone("UpperChest").unwrap();
    let camera = camera_at(&model, skeleton.joints()[chest], Vec3::new(0.4, 1.5, 0.0));
    let mut poser = Poser {
        tool: Tool::Move,
        ..Poser::default()
    };
    let settings = PoseSettings::default();
    let ctx = theme::test_context();
    let (done, screen) = frame(&ctx, camera, &mut poser, &skeleton, &settings, vec![], NONE);
    let point = on_ring(&done, &screen, ControlKind::Chest);
    let events = drag_from(&ctx, camera, &mut poser, &skeleton, &settings, point, &[]);
    assert!(events.is_empty());
    assert_eq!(poser.selected, Some(chest));
    assert_eq!(poser.tool, Tool::Rotate, "the chest is picked to turn");
    assert!(poser.drag.is_none(), "the chest ring doesn't drag");
}

#[test]
fn plant_feet_then_dragging_the_hips_ring_down_bends_the_knees_and_the_feet_stay() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let bone = |name: &str| rig.bone(name).unwrap();
    let (hips, feet) = (bone("Hips"), [bone("LeftFoot"), bone("RightFoot")]);
    let camera = camera_at(&model, skeleton.joints()[hips], Vec3::new(0.4, 1.5, 0.0));
    let mut poser = Poser::default();
    poser.for_clip("assets/animations/Crouch.anim.json");
    let mut settings = PoseSettings::default();
    settings.snap.move_on = false;
    // Plant feet (the button) pins both feet on the next frame.
    poser.plant = Some(true);
    let ctx = theme::test_context();
    let (done, screen) = frame(&ctx, camera, &mut poser, &skeleton, &settings, vec![], NONE);
    assert!(feet.iter().all(|foot| poser.pins().contains_key(foot)));
    let point = on_ring(&done, &screen, ControlKind::Hips);
    let down = screen
        .point(skeleton.joints()[hips] - Vec3::Y * model.size[1] * 0.1)
        .unwrap();
    let by = down - screen.point(skeleton.joints()[hips]).unwrap();
    let events = drag_from(
        &ctx,
        camera,
        &mut poser,
        &skeleton,
        &settings,
        point,
        &[point + by],
    );
    assert_eq!(poser.selected, Some(hips));
    let Some(Some(BoneEvent::Pose(bones))) = events.last() else {
        panic!("nothing was posed: {events:?}");
    };
    let after = with(&pose, bones);
    let moved = Skeleton {
        pose: &after,
        ..skeleton
    };
    let (was, now) = (skeleton.joints(), moved.joints());
    assert!(
        now[hips].y < was[hips].y - model.size[1] * 0.05,
        "the hips went down"
    );
    for foot in feet {
        assert!(
            now[foot].distance(was[foot]) < model.size[1] * 1e-3,
            "{} stayed",
            rig.bones[foot].name
        );
    }
    let knees = [bone("LeftLowerLeg"), bone("RightLowerLeg")];
    assert!(
        knees
            .iter()
            .all(|knee| bones.iter().any(|(b, _)| b == knee)),
        "the knees bent"
    );
    assert_lengths_kept(rig, &pose, &after);
}

#[test]
fn a_click_on_the_hand_control_picks_the_hand_and_poses_nothing() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let hand = rig.bone("LeftHand").unwrap();
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let joint = skeleton.joints()[hand];
    let camera = camera_at(&model, joint, Vec3::new(0.3, 0.2, 0.0));
    let mut poser = Poser::default();
    let mut settings = PoseSettings::default();
    settings.snap.move_on = false;
    let ctx = theme::test_context();
    let (_, screen) = frame(&ctx, camera, &mut poser, &skeleton, &settings, vec![], NONE);
    let grab = screen.point(joint).unwrap();
    // A hand's tremble between press and release is a click, not a drag.
    let events = drag_from(
        &ctx,
        camera,
        &mut poser,
        &skeleton,
        &settings,
        grab,
        &[grab + egui::vec2(1.0, 1.0)],
    );
    assert_eq!(poser.selected, Some(hand), "the click picks the hand");
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Some(BoneEvent::Pose(_)))),
        "a click keys nothing: {events:?}"
    );
}

#[test]
fn a_skeleton_shown_on_a_reshaped_body_is_drawn_and_reached_where_it_is_shown() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let hand = rig.bone("LeftHand").unwrap();
    let pose = rig.rest_pose();
    let plain = || Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let joints = plain().joints();
    // Body sliders put every joint a little higher than the clip does.
    let lift = Vec3::new(0.0, 0.05, 0.0) * model.size[1];
    let shown: Vec<Vec3> = joints.iter().map(|&joint| joint + lift).collect();
    let skeleton = plain().showing(Some(&shown));
    assert_eq!(skeleton.joints(), shown, "drawn where the mesh is");
    let by = Vec3::new(0.08, 0.1, 0.05) * model.size[1];
    let posed = skeleton.pose_with(Posing::Reach(hand, shown[hand] + by), 2, &Pins::new());
    let moved = Skeleton {
        pose: &posed.pose,
        ..plain()
    };
    let reached = moved.joints()[hand];
    assert!(
        reached.distance(joints[hand] + by) < 0.02 * model.size[1],
        "the hand moves by as much as the mouse did on the shown body, \
         not to the shown spot in the clip's pose: {reached:?}"
    );
    // Sliders that make the body 1.35 times as big: the shown hand still
    // goes where the mouse does, not 1.35 times as far.
    let scale = 1.35;
    let big: Vec<Vec3> = joints.iter().map(|&joint| joint * scale).collect();
    let skeleton = plain().showing(Some(&big));
    let posed = skeleton.pose_with(Posing::Reach(hand, big[hand] + by), 2, &Pins::new());
    let moved = Skeleton {
        pose: &posed.pose,
        ..plain()
    };
    let shown_now = moved.joints()[hand] * scale;
    assert!(
        shown_now.distance(big[hand] + by) < 0.02 * model.size[1],
        "on a bigger body the hand follows the mouse 1:1: {shown_now:?} vs {:?}",
        big[hand] + by
    );
    // A skeleton shown for another rig is ignored.
    assert_eq!(
        plain().showing(Some(&shown[..3])).joints(),
        joints,
        "wrong length: not shown"
    );
}

#[test]
fn brackets_step_up_and_down_the_tree_and_siblings_go_round() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let find = |name: &str| rig.bones.iter().position(|b| b.name == name).unwrap();
    let all = |_| true;
    let upper = find("LeftUpperArm");
    let lower = find("LeftLowerArm");
    assert_eq!(step_from(rig, lower, BoneStep::Parent, all), Some(upper));
    assert_eq!(step_from(rig, upper, BoneStep::Child, all), Some(lower));
    // A bone that can't be picked is stepped over, to the one above it.
    let shoulder = rig.bones[upper].parent.unwrap();
    let above_shoulder = rig.bones[shoulder].parent.unwrap();
    assert_eq!(
        step_from(rig, upper, BoneStep::Parent, |b| b != shoulder),
        Some(above_shoulder)
    );
    // The legs are siblings under the hips: Next goes round.
    let left = find("LeftUpperLeg");
    let next = step_from(rig, left, BoneStep::Next, all).unwrap();
    assert_eq!(rig.bones[next].parent, rig.bones[left].parent);
    let mut at = left;
    let mut seen = 0;
    loop {
        at = step_from(rig, at, BoneStep::Next, all).unwrap();
        seen += 1;
        if at == left || seen > 10 {
            break;
        }
    }
    assert_eq!(at, left, "Next comes back round");
    assert_eq!(
        step_from(rig, next, BoneStep::Previous, all),
        Some(left),
        "Previous undoes Next"
    );
    // The root has nothing above it.
    let root = (0..rig.bones.len())
        .find(|&b| rig.bones[b].parent.is_none())
        .unwrap();
    assert_eq!(step_from(rig, root, BoneStep::Parent, all), None);
}

/// ] over the preview picks the bone under the picked one, [ the one
/// above, as a Select.
#[test]
fn bracket_keys_over_the_preview_pick_the_child_and_the_parent() {
    let model = noodle();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let root = rig.bone("Root").unwrap();
    let mid = rig.bone("Mid").unwrap();
    let camera = camera_at(&model, skeleton.joints()[root], Vec3::ZERO);
    let settings = PoseSettings::default();
    let mut poser = Poser::default();
    poser.click(root, false);
    let ctx = theme::test_context();
    let none = egui::Modifiers::NONE;
    let key = |key| {
        vec![
            egui::Event::PointerMoved(egui::pos2(5.0, 5.0)),
            egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };
    let hover = vec![egui::Event::PointerMoved(egui::pos2(5.0, 5.0))];
    frame(&ctx, camera, &mut poser, &skeleton, &settings, hover, none);
    let (done, _) = frame(
        &ctx,
        camera,
        &mut poser,
        &skeleton,
        &settings,
        key(egui::Key::CloseBracket),
        none,
    );
    assert_eq!(poser.selected, Some(mid));
    assert_eq!(done.event, Some(BoneEvent::Select(mid)));
    frame(
        &ctx,
        camera,
        &mut poser,
        &skeleton,
        &settings,
        key(egui::Key::OpenBracket),
        none,
    );
    assert_eq!(poser.selected, Some(root));
}

/// Dragging the elbow knob round swings the arm: the elbow points another
/// way while the hand stays where it was, facing as it did.
#[test]
fn dragging_the_elbow_knob_swings_the_elbow_and_leaves_the_hand_alone() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let (upper, lower, hand) = controls::limb(rig, ControlKind::Elbow(axcenity_anim::Side::Left))
        .expect("a humanoid's left arm");
    // Bend the elbow a little first, so it has a way to point.
    let mut pose = rig.rest_pose();
    {
        let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
        let axis = (skeleton.joints()[hand] - skeleton.joints()[upper]).any_orthonormal_vector();
        pose[lower] = skeleton
            .turned(lower, Quat::from_axis_angle(axis, 0.6))
            .unwrap();
    }
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let before = skeleton.joints();
    let hand_turn = |pose: &[BoneTransform]| {
        let (_, turn, _) = rig.world(pose)[hand].to_scale_rotation_translation();
        turn
    };
    let mut settings = PoseSettings::default();
    settings.snap.rotate_on = false;
    let camera = camera_at(&model, before[lower], Vec3::new(0.2, 0.3, 0.0));
    let mut poser = Poser::default();
    let ctx = theme::test_context();
    let (done, screen) = frame(&ctx, camera, &mut poser, &skeleton, &settings, vec![], NONE);
    let knob = done
        .controls
        .iter()
        .find(|placed| placed.control.kind == ControlKind::Elbow(axcenity_anim::Side::Left))
        .expect("the elbow knob shows");
    assert_eq!(knob.anchor, Some(before[lower]));
    let grab = screen.point(knob.joint).unwrap();
    let elbow = screen.point(before[lower]).unwrap();
    // Round the elbow, a quarter turn on screen.
    let off = grab - elbow;
    let to: Vec<egui::Pos2> = (1..=6)
        .map(|step| {
            let a = step as f32 / 6.0 * std::f32::consts::FRAC_PI_2;
            elbow
                + egui::vec2(
                    off.x * a.cos() - off.y * a.sin(),
                    off.x * a.sin() + off.y * a.cos(),
                )
        })
        .collect();
    let events = drag_from(&ctx, camera, &mut poser, &skeleton, &settings, grab, &to);
    let bones = events
        .into_iter()
        .rev()
        .find_map(|event| match event {
            Some(BoneEvent::Pose(bones)) => Some(bones),
            _ => None,
        })
        .expect("the drag posed the arm");
    let mut after = pose.clone();
    for (bone, transform) in bones {
        after[bone] = transform;
    }
    let swung = Skeleton::on(&world, part, rig, &after, &[])
        .unwrap()
        .joints();
    assert!(
        swung[hand].distance(before[hand]) < 1e-3,
        "the hand stays: {:?} -> {:?}",
        before[hand],
        swung[hand]
    );
    assert!(
        swung[lower].distance(before[lower]) > 0.02,
        "the elbow swung: {:?} -> {:?}",
        before[lower],
        swung[lower]
    );
    assert!(
        hand_turn(&pose).angle_between(hand_turn(&after)) < 1e-3,
        "the hand faces as it did"
    );
}

/// Pin (the tool row's button) pins the picked joint where it is, and a
/// second click unpins it.
#[test]
fn the_pin_button_pins_and_unpins_the_picked_joint() {
    let model = humanoid();
    let rig = model.rig.as_ref().unwrap();
    let mut world = World::new();
    let part = part(&mut world, &model);
    let foot = rig.bone("LeftFoot").unwrap();
    let pose = rig.rest_pose();
    let skeleton = Skeleton::on(&world, part, rig, &pose, &[]).unwrap();
    let camera = camera_at(&model, skeleton.joints()[foot], Vec3::ZERO);
    let settings = PoseSettings::default();
    let mut poser = Poser::default();
    poser.click(foot, false);
    let ctx = theme::test_context();
    poser.pin_toggle = poser.selected;
    frame(&ctx, camera, &mut poser, &skeleton, &settings, vec![], NONE);
    let pinned = poser
        .pins()
        .get(&foot)
        .copied()
        .expect("the foot is pinned");
    assert!(pinned.abs_diff_eq(skeleton.file_joints()[foot], 1e-5));
    poser.pin_toggle = poser.selected;
    frame(&ctx, camera, &mut poser, &skeleton, &settings, vec![], NONE);
    assert!(poser.pins().is_empty());
}
