//! Every road kind laid over uneven, grassy ground (Paul, 2026-12-29:
//! roads "removing grass and fusing into the terrain, not sure if this is
//! all road types"): as a line, a curve and two joined pieces, none lets
//! the ground through its surface or leaves a gap along it, and none
//! clears painted grass past its own strip.

use std::sync::Arc;

use axcenity_core::{FoliageInstance, FoliagePlant, FoliageSource, TerrainData};
use axcenity_procedural::{PathPreset, PathSettings};
use axcenity_render::glam::{Vec2, Vec3};

use super::*;
use crate::viewport::road::RoadAction;

const SAMPLES: usize = 129;

/// Rolling ground, about ±3 over 20 units, on a 256-unit terrain, with a
/// tuft of grass painted every two samples.
fn uneven_grass() -> (EditorApp, InstanceId) {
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
        Value::Vector3(Vector3::new(256.0, 100.0, 256.0)),
    );
    let mut data = TerrainData::flat(SAMPLES, SAMPLES, 0.0).unwrap();
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..SAMPLES {
        for x in 0..SAMPLES {
            let (wx, wz) = (x as f32 * 2.0 - 128.0, z as f32 * 2.0 - 128.0);
            let y = 20.0 + 3.0 * (wx / 19.0).sin() + 2.0 * (wz / 13.0).cos();
            heights[z * SAMPLES + x] = y / 100.0;
        }
    }
    for z in (0..SAMPLES).step_by(2) {
        for x in (0..SAMPLES).step_by(2) {
            data.foliage_mut().push(FoliageInstance {
                source: FoliageSource::Plant(FoliagePlant::Grass),
                x: x as f32,
                z: z as f32,
                yaw: 0.0,
                scale: 1.0,
                collide: false,
                lean: 0.0,
                sink: 0.0,
                shadow: false,
            });
        }
    }
    app.world.set_terrain(terrain, Arc::new(data));
    let layer = app.world.create(ClassName::TerrainLayer).unwrap();
    app.world.set_name(layer, "Grass".to_owned()).unwrap();
    app.world.set_parent(layer, Some(terrain)).unwrap();
    let grass = app.world.create(ClassName::GrassLayer).unwrap();
    app.world.set_parent(grass, Some(terrain)).unwrap();
    let _ = app
        .world
        .set_property(grass, "Layer", Value::String("Grass".to_owned()));
    app.history.seal();
    (app, terrain)
}

fn ground(app: &EditorApp, terrain: InstanceId, x: f32, z: f32) -> f32 {
    let data = app.world.terrain(terrain).unwrap();
    let placement = axcenity_terrain::Placement::of(app.world.get(terrain).unwrap()).unwrap();
    placement.ground_y(data, x, z).unwrap()
}

#[derive(Clone, Copy, Debug)]
enum Shape {
    Line,
    Curve,
    Joined,
}

/// Lays a `kind` road of `shape` with the Draw Road tool, as a user does:
/// two legs laid as they're drawn, the joined one as a second drawing
/// carrying the first on from its end.
fn lay(app: &mut EditorApp, terrain: InstanceId, kind: PathPreset, shape: Shape) -> InstanceId {
    let at = |app: &EditorApp, x: f32, z: f32| Vec3::new(x, ground(app, terrain, x, z), z);
    app.toggle_road_tool(kind);
    let line: Vec<Vec3> = match shape {
        Shape::Line => vec![
            at(app, -60.0, -70.0),
            at(app, -20.0, 0.0),
            at(app, 20.0, 70.0),
        ],
        Shape::Curve => (0..=6)
            .map(|i| {
                let a = i as f32 / 6.0 * std::f32::consts::PI;
                at(app, -60.0 * a.cos(), 60.0 * a.sin() - 20.0)
            })
            .collect(),
        Shape::Joined => vec![at(app, -70.0, -40.0), at(app, -10.0, -10.0)],
    };
    for n in 2..=line.len() {
        app.road_action(RoadAction::Lay(line[..n].to_vec()));
    }
    app.road_action(RoadAction::Finish(line.clone()));
    if let Shape::Joined = shape {
        // A second drawing on from its end, at a slight angle.
        let end = *line.last().unwrap();
        let more = vec![end, at(app, 50.0, 10.0), at(app, 90.0, 60.0)];
        app.road_action(RoadAction::Lay(more[..2].to_vec()));
        app.road_action(RoadAction::Finish(more));
    }
    app.road_tool = None;
    app.generate_frame();
    app.world.all_below(app.world.workspace(), |class| {
        class == ClassName::TerrainPath
    })[0]
}

/// The road's line as it's built, a unit apart.
fn built_line(app: &EditorApp, path: InstanceId) -> Vec<Vec3> {
    axcenity_procedural::paths::road_line(&app.world, path, 1.0).unwrap()
}

/// Spots across the road's surface, every unit along it (not within 3 of
/// its ends), where a ray down meets the ground before the road: the
/// ground poking through, or a gap in it.
fn ground_through(app: &EditorApp, path: InstanceId, terrain: InstanceId, half: f32) -> usize {
    let line = built_line(app, path);
    let n = line.len();
    let mut through = 0;
    for i in 3..n.saturating_sub(3) {
        let (a, b) = (line[i - 1], line[i + 1]);
        let way = Vec2::new(b.x - a.x, b.z - a.z).normalize_or_zero();
        let side = Vec3::new(-way.y, 0.0, way.x);
        for across in [-0.7, -0.35, 0.0, 0.35, 0.7] {
            let spot = line[i] + side * (half * across);
            let ray = axcenity_scene::Ray {
                origin: Vec3::new(spot.x, spot.y + 50.0, spot.z),
                direction: Vec3::NEG_Y,
            };
            if axcenity_scene::pick_hit(&app.world, ray, None).is_none_or(|hit| hit.part == terrain)
            {
                through += 1;
            }
        }
    }
    through
}

/// Grass tufts and samples of paint or mown grass more than `reach` from
/// the road's line that changed from `was`: none may.
fn changed_beyond(
    app: &EditorApp,
    terrain: InstanceId,
    was: &TerrainData,
    line: &[Vec3],
    reach: f32,
) -> (usize, usize) {
    let data = app.world.terrain(terrain).unwrap();
    let placement = axcenity_terrain::Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let beyond = |at: Vec2| {
        line.iter()
            .all(|p| Vec2::new(p.x - at.x, p.z - at.y).length() > reach)
    };
    let grass = |data: &TerrainData| {
        data.foliage()
            .iter()
            .filter(|tuft| beyond(placement.to_world_xz(data, Vec2::new(tuft.x, tuft.z))))
            .count()
    };
    let tufts = grass(was).abs_diff(grass(data));
    let (width, depth) = data.size();
    let mut samples = 0;
    for z in 0..depth {
        for x in 0..width {
            if !beyond(placement.to_world_xz(data, Vec2::new(x as f32, z as f32))) {
                continue;
            }
            let i = data.index(x, z);
            let mown = |d: &TerrainData| d.mown().get(i).copied().unwrap_or(0);
            if data.paint()[i] != was.paint()[i] || mown(data) != mown(was) {
                samples += 1;
            }
        }
    }
    (tufts, samples)
}

/// How much grass grows at each of the grass layer's samples, as the
/// renderer is given it (none under a part), by the samples' world X and
/// Z.
fn grass_grows(app: &EditorApp) -> Vec<(Vec2, f32, f32)> {
    let camera = axcenity_render::Camera {
        position: Vec3::new(0.0, 80.0, 0.0),
        look_at: Vec3::new(0.0, 0.0, 1.0),
        fov_y_degrees: 70.0,
    };
    let list = axcenity_scene::build_draw_list(&app.world, &app.assets, camera);
    let field = list.grass.first().expect("the terrain's grass is drawn");
    let ground = &field.ground;
    let (nx, nz) = (ground.samples_x as usize, ground.samples_z as usize);
    (0..nz)
        .flat_map(|z| (0..nx).map(move |x| (x, z)))
        .map(|(x, z)| {
            let at = Vec2::new(
                ground.origin[0] + x as f32 * ground.cell[0],
                ground.origin[1] + z as f32 * ground.cell[1],
            );
            let [y, grows] = ground.samples[z * nx + x];
            // Under a part (its edge below 0) none grows, whatever's painted.
            let split = ground.edge_split as usize;
            let spot = z * split * ((nx - 1) * split + 1) + x * split;
            let under = ground.edge.get(spot).is_some_and(|&edge| edge <= 0.0);
            (at, y, if under { 0.0 } else { grows })
        })
        .collect()
}

/// The grass samples under the middle of the road's surface (within
/// `half` of its line, beside it rather than past its ends, where it lies
/// on the ground) that grass grows at, and those past `reach` it grew at
/// before the road that it doesn't now (but under the small things it
/// stands beside itself, `props`: poles, signs, lights, and where its Apply
/// sloped the ground).
fn grass_faults(
    line: &[Vec3],
    props: &[Vec2],
    before: &[(Vec2, f32, f32)],
    after: &[(Vec2, f32, f32)],
    half: f32,
    reach: f32,
) -> (usize, usize) {
    let last = line.len().saturating_sub(2);
    let nearest = |at: Vec2| {
        line.windows(2)
            .enumerate()
            .map(|(i, pair)| {
                let (a, b) = (
                    Vec2::new(pair[0].x, pair[0].z),
                    Vec2::new(pair[1].x, pair[1].z),
                );
                let way = b - a;
                let raw = (at - a).dot(way) / way.length_squared().max(1e-9);
                let t = raw.clamp(0.0, 1.0);
                let y = pair[0].y + (pair[1].y - pair[0].y) * t;
                let beside = !((i == 0 && raw < 0.0) || (i == last && raw > 1.0));
                ((a + way * t).distance(at), y, beside)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((f32::INFINITY, 0.0, false))
    };
    // Ground the road's Apply sloped (an embankment's or a cutting's
    // sides) may grow less by its slope, there and a sample or two round
    // it, where the slope is read.
    let changed: Vec<bool> = before
        .iter()
        .zip(after)
        .map(|(b, a)| (a.1 - b.1).abs() > 0.02)
        .collect();
    let n = SAMPLES as isize;
    let shaped = |i: usize| {
        let (x, z) = ((i % SAMPLES) as isize, (i / SAMPLES) as isize);
        (-2..=2).any(|dz| {
            (-2..=2).any(|dx| {
                let (x, z) = (x + dx, z + dz);
                x >= 0 && z >= 0 && x < n && z < n && changed[(z * n + x) as usize]
            })
        })
    };
    let (mut through, mut cleared) = (0, 0);
    for (i, (&(at, ground_y, was), &(_, _, now))) in before.iter().zip(after).enumerate() {
        let (away, road_y, beside) = nearest(at);
        if beside && away <= half && now > 0.0 && (road_y - ground_y).abs() < 1.5 {
            through += 1;
        }
        let by_a_prop = props.iter().any(|p| p.distance(at) < PROP_REACH);
        if away > reach && was > 0.0 && now <= 0.0 && !by_a_prop && !shaped(i) {
            cleared += 1;
        }
    }
    (through, cleared)
}

/// How far round a pole, sign or light the grass may go.
const PROP_REACH: f32 = 4.0;

/// Where the road's small colliding things stand (a box under 8 units
/// across): poles, signs and lights, which keep grass off their own feet.
fn props_of(app: &EditorApp, path: InstanceId) -> Vec<Vec2> {
    app.world
        .descendants(path)
        .into_iter()
        .filter_map(|id| axcenity_procedural::obstacles::Obstacle::of(app.world.get(id)?))
        .filter(|part| (part.max - part.min).max_element() < 8.0)
        .map(|part| (part.min + part.max) / 2.0)
        .collect()
}

/// Whether a road of `kind` lays pieces of its own (paint-only paths lay
/// none over terrain, so only their ground and grass are checked).
fn has_pieces(app: &EditorApp, path: InstanceId) -> bool {
    !app.world.descendants(path).is_empty()
}

#[test]
fn every_road_kind_lies_on_uneven_grassy_ground_as_a_line_a_curve_and_two_joined_pieces() {
    let mut faults: Vec<String> = Vec::new();
    for kind in PathPreset::ALL {
        for shape in [Shape::Line, Shape::Curve, Shape::Joined] {
            let (mut app, terrain) = uneven_grass();
            let was = app.world.terrain(terrain).unwrap().as_ref().clone();
            let grass_before = grass_grows(&app);
            let path = lay(&mut app, terrain, kind, shape);
            let settings = PathSettings::of(app.world.get(path).unwrap()).unwrap();
            let line = built_line(&app, path);
            if has_pieces(&app, path) {
                let through = ground_through(&app, path, terrain, settings.width / 2.0);
                if through > 0 {
                    faults.push(format!(
                        "{kind:?} {shape:?}: {through} spots of ground through it"
                    ));
                }
            }
            // Grass and paint may change only within its own strip,
            // shoulders and the falloff past them.
            let reach = settings
                .paint_reach()
                .max(settings.span() + settings.clear_margin + settings.clear_falloff)
                .max(settings.span() + settings.falloff)
                + 2.0;
            let (tufts, samples) = changed_beyond(&app, terrain, &was, &line, reach);
            let (through, cleared) = grass_faults(
                &line,
                &props_of(&app, path),
                &grass_before,
                &grass_grows(&app),
                settings.width / 4.0,
                reach,
            );
            if through > 0 || cleared > 0 {
                faults.push(format!(
                    "{kind:?} {shape:?}: grass grows at {through} spots on its surface and \
                     {cleared} spots of grass past its strip are gone"
                ));
            }
            if tufts > 0 || samples > 0 {
                faults.push(format!(
                    "{kind:?} {shape:?}: {tufts} tufts of grass and {samples} samples of paint \
                     changed past its strip"
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
