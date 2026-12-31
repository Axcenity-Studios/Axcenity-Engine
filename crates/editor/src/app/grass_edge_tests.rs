//! A lawn right up to what's laid on it (2026-12-29): beside a path's
//! slab, a floor plan's floor and a porch the grass grows to the very
//! edge, and never comes up through any of them. The renderer is given,
//! beside each sample, how far it is from the nearest part
//! (`GrassGround::edge`), and reads it between the samples; these read it
//! the same way.

use std::sync::Arc;

use axcenity_core::{TerrainData, Vector3};
use axcenity_procedural::PathPreset;
use axcenity_procedural::obstacles::Obstacle;
use axcenity_render::GrassGround;
use axcenity_render::glam::{Vec2, Vec3};

use super::*;
use crate::viewport::floor_plan::PlanAction;
use crate::viewport::road::RoadAction;

/// Samples a side of the terrain: 2 units apart over 128, far coarser
/// than the edges are checked to.
const SAMPLES: usize = 65;

/// How far (units) from an edge the checks start: a blade's foot may be
/// this near it, and the lawn may stop this short of it (1.75 cm).
const SLACK: f32 = 0.05;

/// How far a blade's foot keeps out from an edge. Must match
/// `GRASS_EDGE_FOOT` in grass.wgsl.
const FOOT: f32 = 0.01;

/// Flat ground at Y 0, 128 units across round the origin, all grass.
fn flat_lawn() -> (EditorApp, InstanceId) {
    let mut app = EditorApp::new(None);
    let workspace = app.world.workspace();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    let _ = app
        .world
        .set_property(terrain, "Position", Value::Vector3(Vector3::default()));
    let _ = app.world.set_property(
        terrain,
        "Size",
        Value::Vector3(Vector3::new(128.0, 40.0, 128.0)),
    );
    let data = TerrainData::flat(SAMPLES, SAMPLES, 0.0).unwrap();
    app.world.set_terrain(terrain, Arc::new(data));
    let grass = app.world.create(ClassName::GrassLayer).unwrap();
    app.world.set_parent(grass, Some(terrain)).unwrap();
    app.history.seal();
    (app, terrain)
}

fn ground_y(app: &EditorApp, terrain: InstanceId) -> f32 {
    let data = app.world.terrain(terrain).unwrap();
    let placement = axcenity_terrain::Placement::of(app.world.get(terrain).unwrap()).unwrap();
    placement.ground_y(data, 0.0, 0.0).unwrap()
}

/// The lawn's ground as the renderer is given it this frame.
fn lawn(app: &mut EditorApp) -> GrassGround {
    app.generate_frame();
    let camera = axcenity_render::Camera {
        position: Vec3::new(0.0, 60.0, 0.0),
        look_at: Vec3::new(0.0, 0.0, 1.0),
        fov_y_degrees: 70.0,
    };
    let list = axcenity_scene::build_draw_list(&app.world, &app.assets, camera);
    let field = list.grass.first().expect("the terrain's grass is drawn");
    field.ground.as_ref().clone()
}

/// How far world `at` is from the nearest part, read between the samples
/// as `grass_edge_in` in grass_field.wgsl does.
fn edge_at(ground: &GrassGround, at: Vec2) -> f32 {
    if ground.edge.is_empty() {
        return f32::INFINITY;
    }
    let split = ground.edge_split.max(1) as usize;
    let nx = (ground.samples_x as usize - 1) * split + 1;
    let nz = (ground.samples_z as usize - 1) * split + 1;
    let grid = Vec2::new(
        (at.x - ground.origin[0]) / ground.cell[0],
        (at.y - ground.origin[1]) / ground.cell[1],
    ) * split as f32;
    let cell = grid
        .floor()
        .clamp(Vec2::ZERO, Vec2::new(nx as f32 - 2.0, nz as f32 - 2.0));
    let f = (grid - cell).clamp(Vec2::ZERO, Vec2::ONE);
    let (i, j) = (cell.x as usize, cell.y as usize);
    let e = |x: usize, z: usize| ground.edge[z * nx + x];
    let near = e(i, j) + (e(i + 1, j) - e(i, j)) * f.x;
    let far = e(i, j + 1) + (e(i + 1, j + 1) - e(i, j + 1)) * f.x;
    near + (far - near) * f.y
}

/// A GrassLayer's blades' height (`BladeHeight`) when it's left as it is.
const BLADE_HEIGHT: f32 = 1.4;

/// Everything colliding that keeps grass off the ground at `y` (the floor
/// plan's parts, a porch's, a path's slab, a window's sill over the
/// blades): what comes down to a blade's height over it.
fn on_the_ground(app: &EditorApp, y: f32) -> Vec<Obstacle> {
    app.world
        .descendants(app.world.workspace())
        .into_iter()
        .filter_map(|part| {
            let part = app.world.get(part)?;
            // A door's casing doesn't collide (its hull filled the
            // doorway), but it stands on the floor like any trim, and the
            // grass stops at its pieces as at a colliding part's.
            if part.name() == "Casing" && part.property("Anchored") == Some(&Value::Bool(true)) {
                return Obstacle::part_box(part);
            }
            Obstacle::of(part)
        })
        .filter(|o| o.covers((o.min + o.max) / 2.0, (y - 0.25, y + BLADE_HEIGHT), 0.0))
        .collect()
}

/// The faults round a box seen from above from `min` to `max` (world X,
/// Z) laid on the lawn, with `laid` all that lies on the ground: spots
/// under the box more than [`SLACK`] in from its edges (up to a unit in)
/// where a blade's foot could be, and spots from [`SLACK`] to 0.3 out
/// from everything laid, a sample (2 units) or more from the box's
/// corners, where the lawn doesn't grow. Every 0.25 units along each side.
fn faults(ground: &GrassGround, min: Vec2, max: Vec2, laid: &[Obstacle]) -> Vec<String> {
    let mut faults = Vec::new();
    let sides = [
        (
            Vec2::new(min.x, min.y),
            Vec2::new(max.x, min.y),
            Vec2::NEG_Y,
        ),
        (Vec2::new(max.x, min.y), Vec2::new(max.x, max.y), Vec2::X),
        (Vec2::new(max.x, max.y), Vec2::new(min.x, max.y), Vec2::Y),
        (
            Vec2::new(min.x, max.y),
            Vec2::new(min.x, min.y),
            Vec2::NEG_X,
        ),
    ];
    let out_from_all = |at: Vec2| {
        laid.iter()
            .map(|o| o.distance_from_above(at))
            .fold(f32::INFINITY, f32::min)
    };
    for (a, b, out) in sides {
        let length = a.distance(b);
        let steps = (length / 0.25).floor() as usize;
        for s in 0..=steps {
            let along = s as f32 * 0.25;
            let on = a + (b - a) / length * along;
            for k in 0..=10 {
                let by = SLACK + (1.0 - SLACK) * k as f32 / 10.0;
                let edge = edge_at(ground, on - out * by);
                // At a corner it's on the side beside it.
                let in_from_ends = along.min(length - along);
                if in_from_ends > SLACK && edge >= FOOT {
                    faults.push(format!("{by:.2} under it at {on}: edge {edge:.3}"));
                }
            }
            if along < 2.0 || length - along < 2.0 {
                continue;
            }
            for k in 0..=5 {
                let spot = on + out * (SLACK + (0.3 - SLACK) * k as f32 / 5.0);
                let by = out_from_all(spot);
                let edge = edge_at(ground, spot);
                if by > SLACK && edge < FOOT {
                    faults.push(format!("{by:.2} out from it at {on}: edge {edge:.3}"));
                }
            }
        }
    }
    faults
}

/// What's painted is left as painted round anything laid on it: the
/// terrain's lawn runs on up to it, with no strip of bare soil.
fn painted_everywhere(ground: &GrassGround) -> bool {
    ground.samples.iter().all(|s| s[1] == 1.0)
}

/// The box seen from above of the parts named `named` lying on the ground
/// at `y`.
fn footprint(app: &EditorApp, y: f32, named: &str) -> (Vec2, Vec2) {
    let boxes: Vec<Obstacle> = app
        .world
        .descendants(app.world.workspace())
        .into_iter()
        .filter_map(|part| app.world.get(part))
        .filter(|part| part.name() == named)
        .filter_map(Obstacle::of)
        .filter(|o| o.covers((o.min + o.max) / 2.0, (y - 0.25, y + 0.5), 0.0))
        .collect();
    assert!(!boxes.is_empty(), "no {named} lies on the ground");
    boxes.iter().fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(min, max), o| (min.min(o.min), max.max(o.max)),
    )
}

#[test]
fn a_lawn_grows_up_to_a_paths_slab_and_never_through_it() {
    let (mut app, terrain) = flat_lawn();
    let y = ground_y(&app, terrain);
    let at = |x: f32, z: f32| Vec3::new(x, y, z);
    app.toggle_road_tool(PathPreset::ConcretePath);
    let line = vec![at(-30.0, 0.0), at(30.0, 0.0)];
    app.road_action(RoadAction::Lay(line.clone()));
    app.road_action(RoadAction::Finish(line));
    app.road_tool = None;
    let ground = lawn(&mut app);
    // Its slab, 6 units wide, along its middle (the box's ends are under
    // the slab).
    let laid = on_the_ground(&app, y);
    let faults = faults(&ground, Vec2::new(-20.0, -3.0), Vec2::new(20.0, 3.0), &laid);
    assert!(
        faults.is_empty(),
        "{} faults: {:#?}",
        faults.len(),
        &faults[..faults.len().min(20)]
    );
    assert!(painted_everywhere(&ground));
}

#[test]
fn a_lawn_grows_up_to_a_floor_plans_house_and_never_up_through_its_floor() {
    let (mut app, terrain) = flat_lawn();
    let y = ground_y(&app, terrain);
    let plan = super::plan_drawing_tests::two_rooms(&mut app);
    for (name, value) in [
        ("Position", Value::Vector3(Vector3::new(-15.0, y, -10.0))),
        ("Orientation", Value::Vector3(Vector3::default())),
    ] {
        app.world.set_property(plan, name, value).unwrap();
    }
    app.history.seal();
    let ground = lawn(&mut app);
    // Its walls, round the floors.
    let (min, max) = footprint(&app, y, "Wall");
    let faults = faults(&ground, min, max, &on_the_ground(&app, y));
    assert!(
        faults.is_empty(),
        "{} faults: {:#?}",
        faults.len(),
        &faults[..faults.len().min(20)]
    );
    assert!(painted_everywhere(&ground));
}

#[test]
fn a_lawn_grows_up_to_a_porchs_slab_and_never_through_it() {
    let (mut app, terrain) = flat_lawn();
    let y = ground_y(&app, terrain);
    let plan = super::plan_drawing_tests::two_rooms(&mut app);
    for (name, value) in [
        ("Position", Value::Vector3(Vector3::new(-15.0, y, -10.0))),
        ("Orientation", Value::Vector3(Vector3::default())),
    ] {
        app.world.set_property(plan, name, value).unwrap();
    }
    // A patio: the Porch tool's first card until 2026-12-31.
    use super::porch_options::PorchKind;
    app.viewport.plan.porch_kind = PorchKind::ALL
        .iter()
        .position(|&kind| kind == PorchKind::Patio)
        .unwrap();
    app.plan_action(PlanAction::AddPorch {
        plan,
        start: Vec2::new(4.0, 0.0),
        end: Vec2::new(16.0, 0.0),
    });
    app.history.seal();
    let ground = lawn(&mut app);
    let (min, max) = footprint(&app, y, "Patio");
    let faults = faults(&ground, min, max, &on_the_ground(&app, y));
    assert!(
        faults.is_empty(),
        "{} faults: {:#?}",
        faults.len(),
        &faults[..faults.len().min(20)]
    );
    assert!(painted_everywhere(&ground));
}
