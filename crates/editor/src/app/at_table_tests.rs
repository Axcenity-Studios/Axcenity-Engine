//! A chair dropped beside a table turns to it and tucks in; a setting on
//! a table faces out over its nearest edge; a runner lies down its middle
//! (`back_to_wall/at_table.rs`).

use axcenity_core::{ClassName, InstanceId};
use axcenity_render::glam::Vec3;

use super::assets::bounds;
use super::back_to_wall_tests::{AT, child, drop_at, floor_and_wall, middle, opened, part};
use super::*;

/// A table 2.4 across X and 4.3 along Z, its top 2.15 up, its middle 4
/// units along -X from `AT`, on four legs. Returns its top.
fn table(app: &mut EditorApp) -> InstanceId {
    let at = AT - Vec3::X * 4.0;
    let top = part(app, "Top", at + Vec3::Y * 2.075, Vec3::new(2.4, 0.15, 4.3));
    for (x, z) in [(-1.0, -1.9), (1.0, -1.9), (-1.0, 1.9), (1.0, 1.9)] {
        part(
            app,
            "Leg",
            at + Vec3::new(x, 1.0, z),
            Vec3::new(0.2, 2.0, 0.2),
        );
    }
    top
}

/// `parts` (name, middle, size) as a Model saved as a prefab and taken out
/// of the world again. Returns its path.
fn prefab(app: &mut EditorApp, name: &str, parts: &[(&str, Vec3, Vec3)]) -> String {
    let workspace = app.world.workspace();
    let model = app.world.create(ClassName::Model).unwrap();
    app.world.set_name(model, name).unwrap();
    app.world.set_parent(model, Some(workspace)).unwrap();
    let far = Vec3::new(-300.0, 0.0, -300.0);
    for &(part_name, at, size) in parts {
        let id = part(app, part_name, far + at, size);
        app.world.set_parent(id, Some(model)).unwrap();
    }
    app.selection = vec![model];
    app.save_prefab();
    let path = app.world.get(model).unwrap().prefab().unwrap().path.clone();
    app.world.set_parent(model, None).unwrap();
    app.history.seal();
    path
}

/// A dining chair 1.3 across, 2.75 tall, its back on its back (+Z) side.
fn chair(app: &mut EditorApp) -> String {
    prefab(
        app,
        "Chair",
        &[
            ("Seat", Vec3::new(0.0, 0.65, 0.0), Vec3::new(1.3, 1.3, 1.3)),
            (
                "Back",
                Vec3::new(0.0, 1.375, 0.55),
                Vec3::new(1.3, 2.75, 0.2),
            ),
        ],
    )
}

#[test]
fn a_chair_dropped_beside_a_table_turns_to_it_and_tucks_in() {
    let mut app = opened("at-table-chair");
    let (floor, _) = floor_and_wall(&mut app);
    table(&mut app);
    let path = chair(&mut app);
    // A little off the table's +X side (its edge at x -2.8), facing -Z.
    let chair = drop_at(
        &mut app,
        &path,
        AT + Vec3::new(-1.0, 0.0, 1.0),
        Vec3::Y,
        floor,
    );
    let (min, max) = bounds(&app.world, &[chair]).unwrap();
    assert!(
        (min.x - (AT.x - 2.8 - super::back_to_wall::at_table::TUCK)).abs() < 0.01,
        "its front tucked in under the edge: {min}"
    );
    assert!((min.y - AT.y).abs() < 0.01, "on the floor: {min}");
    assert!(
        ((min.z + max.z) / 2.0 - (AT.z + 1.0)).abs() < 0.01,
        "where it was let go along the side: {min} {max}"
    );
    let back = middle(&app, child(&app, chair, "Back"));
    let seat = middle(&app, child(&app, chair, "Seat"));
    assert!(
        back.x > seat.x + 0.4,
        "its back away from the table: {back} {seat}"
    );
}

#[test]
fn a_chair_at_the_end_of_a_table_goes_to_its_middle() {
    let mut app = opened("at-table-end");
    let (floor, _) = floor_and_wall(&mut app);
    table(&mut app);
    let path = chair(&mut app);
    // Off the -Z end (its edge at z -2.15), to one side of its middle.
    let chair = drop_at(
        &mut app,
        &path,
        AT + Vec3::new(-3.0, 0.0, -4.0),
        Vec3::Y,
        floor,
    );
    let (min, max) = bounds(&app.world, &[chair]).unwrap();
    assert!(
        (max.z - (AT.z - 2.15 + super::back_to_wall::at_table::TUCK)).abs() < 0.01,
        "tucked in under the end: {max}"
    );
    assert!(
        ((min.x + max.x) / 2.0 - (AT.x - 4.0)).abs() < 0.01,
        "at the end's middle: {min} {max}"
    );
    let back = middle(&app, child(&app, chair, "Back"));
    let seat = middle(&app, child(&app, chair, "Seat"));
    assert!(
        back.z < seat.z - 0.4,
        "its back away from the table: {back} {seat}"
    );
}

#[test]
fn a_chair_beside_a_sideboard_is_left_as_it_is() {
    let mut app = opened("at-table-sideboard");
    let (floor, _) = floor_and_wall(&mut app);
    // Solid to the floor, at a table's height.
    part(
        &mut app,
        "Sideboard",
        AT + Vec3::new(-4.0, 1.2, 0.0),
        Vec3::new(1.6, 2.4, 4.3),
    );
    let path = chair(&mut app);
    let chair = drop_at(
        &mut app,
        &path,
        AT + Vec3::new(-1.0, 0.0, 1.0),
        Vec3::Y,
        floor,
    );
    let at = middle(&app, chair);
    assert!(
        (at.x - (AT.x - 1.0)).abs() < 0.01,
        "where it was let go: {at}"
    );
    let back = middle(&app, child(&app, chair, "Back"));
    let seat = middle(&app, child(&app, chair, "Seat"));
    assert!(back.z > seat.z + 0.4, "not turned: {back} {seat}");
}

#[test]
fn a_setting_near_a_tables_edge_faces_out_over_it_and_a_runner_lies_down_its_middle() {
    let mut app = opened("at-table-setting");
    floor_and_wall(&mut app);
    let top = table(&mut app);
    let setting = prefab(
        &mut app,
        "Setting",
        &[
            (
                "Plate",
                Vec3::new(0.0, 0.025, 0.0),
                Vec3::new(1.0, 0.05, 0.8),
            ),
            (
                "Knife",
                Vec3::new(0.0, 0.03, -0.35),
                Vec3::new(0.6, 0.06, 0.1),
            ),
        ],
    );
    // Near the +X edge (x -2.8), its front (-Z) along the table.
    let surface = AT + Vec3::new(-3.4, 2.15, 1.0);
    let dropped = drop_at(&mut app, &setting, surface, Vec3::Y, top);
    let (min, max) = bounds(&app.world, &[dropped]).unwrap();
    assert!(
        (max.x - (AT.x - 2.8 - super::back_to_wall::at_table::INSET)).abs() < 0.01,
        "just in from the edge: {max}"
    );
    assert!((min.y - (AT.y + 2.15)).abs() < 0.01, "on the top: {min}");
    let knife = middle(&app, child(&app, dropped, "Knife"));
    let plate = middle(&app, child(&app, dropped, "Plate"));
    assert!(
        knife.x > plate.x + 0.2,
        "its front out over the edge: {knife} {plate}"
    );
    // Crosswise, off the middle: it lies along the table, down its middle.
    let runner = prefab(
        &mut app,
        "Runner",
        &[(
            "Cloth",
            Vec3::new(0.0, 0.02, 0.0),
            Vec3::new(4.0, 0.04, 0.8),
        )],
    );
    let laid = drop_at(
        &mut app,
        &runner,
        AT + Vec3::new(-3.7, 2.15, 0.0),
        Vec3::Y,
        top,
    );
    let (min, max) = bounds(&app.world, &[laid]).unwrap();
    assert!(
        ((max.z - min.z) - 4.0).abs() < 0.01,
        "along the table: {min} {max}"
    );
    assert!(
        ((min.x + max.x) / 2.0 - (AT.x - 4.0)).abs() < 0.01,
        "down its middle: {min} {max}"
    );
}

#[test]
fn a_setting_on_a_runner_goes_by_the_table_and_a_bowl_in_the_middle_stays() {
    let mut app = opened("at-table-runner");
    floor_and_wall(&mut app);
    table(&mut app);
    // A runner down the table's middle, a little over its top.
    let runner = part(
        &mut app,
        "Runner",
        AT + Vec3::new(-4.0, 2.17, 0.0),
        Vec3::new(0.8, 0.04, 4.3),
    );
    let setting = prefab(
        &mut app,
        "Setting",
        &[
            (
                "Plate",
                Vec3::new(0.0, 0.025, 0.0),
                Vec3::new(1.0, 0.05, 0.8),
            ),
            (
                "Knife",
                Vec3::new(0.0, 0.03, -0.35),
                Vec3::new(0.6, 0.06, 0.1),
            ),
        ],
    );
    // On the runner near the table's -Z end (its edge at z -2.15).
    let surface = AT + Vec3::new(-4.0, 2.19, -1.6);
    let dropped = drop_at(&mut app, &setting, surface, Vec3::Y, runner);
    let (min, _) = bounds(&app.world, &[dropped]).unwrap();
    assert!(
        (min.z - (AT.z - 2.15 + super::back_to_wall::at_table::INSET)).abs() < 0.01,
        "just in from the end: {min}"
    );
    let knife = middle(&app, child(&app, dropped, "Knife"));
    let plate = middle(&app, child(&app, dropped, "Plate"));
    assert!(
        knife.z < plate.z - 0.2,
        "its front out over the end: {knife} {plate}"
    );
    // A bowl near the middle, on the table's top beside the runner, stays
    // where it's put.
    let bowl = prefab(
        &mut app,
        "Bowl",
        &[("Bowl", Vec3::new(0.0, 0.2, 0.0), Vec3::new(1.0, 0.4, 1.0))],
    );
    let top = child(&app, app.world.workspace(), "Top");
    let put = drop_at(
        &mut app,
        &bowl,
        AT + Vec3::new(-3.5, 2.15, 0.5),
        Vec3::Y,
        top,
    );
    let at = middle(&app, put);
    assert!(
        (at.x - (AT.x - 3.5)).abs() < 0.01 && (at.z - (AT.z + 0.5)).abs() < 0.01,
        "where it was put: {at}"
    );
}
