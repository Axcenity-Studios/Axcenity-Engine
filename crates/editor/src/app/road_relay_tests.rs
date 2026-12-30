//! The roads near a moved one lay their ground again only near where it
//! changed (`road_ground::relay_places`): there it comes out as laying
//! them all along would leave it, and their other junctions stay as they
//! were. And while it's put back and the roads are made, the moved road
//! stays outlined and the others keep their pieces.

use axcenity_core::spline::made_children;
use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::road_ground::{laid_ground_in, put_ground_back_near};
use super::roads_tests::{ground_at, sloped_ground};
use super::*;
use crate::viewport::SplineAction;

/// A Street along Z at X = -40 crossing two Roads laid along the slope
/// (along X), 25 units apart, and a second Street at X = 85 crossing them
/// too, away from it. The first Street's middle point, its point between
/// the two crossings.
struct Town {
    app: EditorApp,
    terrain: InstanceId,
    street: InstanceId,
    roads: [InstanceId; 2],
    far: InstanceId,
    middle: InstanceId,
}

fn town() -> Town {
    let (mut app, terrain) = sloped_ground();
    let draw = |app: &mut EditorApp, preset, points: &[(f32, f32)]| {
        let line: Vec<Vec3> = points
            .iter()
            .map(|&(x, z)| Vec3::new(x, ground_at(app, terrain, x, z), z))
            .collect();
        app.draw_road(preset, &line).expect("a road")
    };
    let street = draw(
        &mut app,
        PathPreset::Street,
        &[(-40.0, -100.0), (-40.0, -8.0), (-40.0, 100.0)],
    );
    let roads = [
        draw(
            &mut app,
            PathPreset::Road,
            &[(-110.0, -20.0), (0.0, -20.0), (110.0, -20.0)],
        ),
        draw(
            &mut app,
            PathPreset::Road,
            &[(-110.0, 5.0), (0.0, 5.0), (110.0, 5.0)],
        ),
    ];
    let far = draw(
        &mut app,
        PathPreset::Street,
        &[(85.0, -100.0), (85.0, 0.0), (85.0, 100.0)],
    );
    app.history.seal();
    app.finish_roads();
    let spline = app.world.get(street).unwrap().parent().unwrap();
    let middle = crate::splines::points(&app.world, spline)[1];
    Town {
        app,
        terrain,
        street,
        roads,
        far,
        middle,
    }
}

/// Where world X and Z are on `terrain`'s samples, and back.
fn sample_of(world: &World, terrain: InstanceId, i: usize) -> (f32, f32) {
    let data = world.terrain(terrain).unwrap();
    let placement = axcenity_terrain::Placement::of(world.get(terrain).unwrap()).unwrap();
    let (width, _) = data.size();
    let at = placement.to_world_xz(
        data,
        axcenity_render::glam::Vec2::new((i % width) as f32, (i / width) as f32),
    );
    (at.x, at.y)
}

/// The samples of `terrain` that differ between `a` and `b`, in any of
/// what Apply lays (heights, paint, mown grass, holes), and whether the
/// plants differ.
fn differing(a: &World, b: &World, terrain: InstanceId) -> (Vec<usize>, bool) {
    let (a, b) = (a.terrain(terrain).unwrap(), b.terrain(terrain).unwrap());
    let samples = (0..a.heights().len())
        .filter(|&i| {
            a.heights()[i] != b.heights()[i]
                || a.paint().get(i) != b.paint().get(i)
                || a.mown().get(i) != b.mown().get(i)
                || a.holes().get(i) != b.holes().get(i)
        })
        .collect();
    (samples, a.foliage() != b.foliage())
}

#[test]
fn ground_laid_again_near_a_moved_street_is_what_laying_its_crossing_roads_all_along_lays() {
    let mut town = town();
    let world = &mut town.app.world;
    let was = laid_ground_in(world, &[town.street]);
    let y = ground_at(&town.app, town.terrain, -25.0, -8.0);
    let world = &mut town.app.world;
    world
        .set_property(
            town.middle,
            "Position",
            Value::Vector3(Vector3::new(-25.0, y, -8.0)),
        )
        .unwrap();
    let before = world.clone();
    let (mut near, mut all) = (world.clone(), world.clone());
    let mut moved = |_: &World, _: Vec<String>| {};
    put_ground_back_near(&mut near, &was, &mut moved, &|| false, true);
    put_ground_back_near(&mut all, &was, &mut moved, &|| false, false);
    // Near the moved Street, to the sample, and its plants.
    let (differ, plants) = differing(&near, &all, town.terrain);
    let x_of = |i: usize| sample_of(&near, town.terrain, i).0;
    assert!(!plants, "the plants came out alike");
    let close: Vec<_> = differ
        .iter()
        .filter(|&&i| (x_of(i) + 32.0).abs() < 50.0)
        .collect();
    assert!(
        close.is_empty(),
        "{} samples near the moved Street differ from laying the Roads all along, the first at {:?}",
        close.len(),
        close.first().map(|&&i| sample_of(&near, town.terrain, i)),
    );
    // Away from it (the far Street's crossings, the Roads' ends on the
    // slope), laying them all along changed the ground: by more than a
    // unit where the Road laid last had its way at a junction. Laid near
    // the change, it stays as it was.
    let most = |i: usize, a: &World, b: &World| {
        let (a, b) = (
            a.terrain(town.terrain).unwrap(),
            b.terrain(town.terrain).unwrap(),
        );
        (a.heights()[i] - b.heights()[i]).abs() * 100.0
    };
    let far_change = differ
        .iter()
        .map(|&i| most(i, &all, &before))
        .fold(0.0, f32::max);
    assert!(
        far_change > 1.0,
        "laying them all along changed the far crossings by {far_change}"
    );
    let (changed, _) = differing(&near, &before, town.terrain);
    let reach = changed
        .iter()
        .map(|&i| x_of(i))
        .fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
    assert!(
        reach.0 > -100.0 && reach.1 < 60.0,
        "only the ground near the moved Street changed (not at the far Street's crossings or the Roads' west ends), from X {} to {}",
        reach.0,
        reach.1
    );
}

#[test]
fn while_a_moved_streets_ground_and_roads_come_its_outline_shows_and_the_others_keep_their_pieces()
{
    let mut town = town();
    let app = &mut town.app;
    app.lay_roads_in_tests = true;
    let roads = [town.street, town.roads[0], town.roads[1], town.far];
    let pieces_of = |app: &EditorApp| roads.map(|road| made_children(&app.world, road));
    let first = pieces_of(app);
    assert!(
        first.iter().all(|pieces| !pieces.is_empty()),
        "every road made"
    );
    let y = ground_at(app, town.terrain, -25.0, -8.0);
    app.select_from_viewport(Some(town.middle));
    app.spline_action(SplineAction::Pick(town.middle));
    app.spline_action(SplineAction::Move {
        point: town.middle,
        to: Vec3::new(-25.0, y, -8.0),
    });
    app.generate_frame();
    app.spline_action(SplineAction::Moved(town.middle));
    let mut frames = 0;
    let mut street_new = false;
    loop {
        app.ground_frame(&egui::Context::default());
        app.generate_frame();
        app.update_roads_being_made();
        let now = pieces_of(app);
        for (road, pieces) in roads.iter().zip(&now) {
            assert!(
                !pieces.is_empty(),
                "frame {frames}: road {road:?} kept its pieces"
            );
        }
        let outlined = app
            .viewport
            .roads_being_made
            .iter()
            .any(|made| made.path == town.street);
        street_new |= now[0] != first[0];
        assert!(
            outlined || street_new,
            "frame {frames}: the moved Street shows outlined until its new pieces are in"
        );
        let busy = app.ground_job.is_some() || !app.generators.roads_being_made().is_empty();
        if !busy {
            break;
        }
        frames += 1;
        assert!(frames < 2000, "the roads were made");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(street_new, "the moved Street was made again");
}
