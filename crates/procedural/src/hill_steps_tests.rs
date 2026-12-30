//! Steps up a steep park path (`hill_steps`).

use axcenity_core::{ClassName, InstanceId, World};
use glam::DVec3;

use crate::hill_steps::{self, RISER, STEEPEST_WALK};
use crate::paths::{PathPreset, PathSettings};

/// A path through `points` along Z, with `preset`'s settings.
fn path(preset: PathPreset) -> PathSettings {
    let mut world = World::new();
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    let id: InstanceId = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(id, Some(spline)).unwrap();
    for (name, value) in preset.properties() {
        world.set_property(id, name, value).unwrap();
    }
    PathSettings::of(world.get(id).unwrap()).unwrap()
}

/// A line along Z every 0.25: level at 0 to z 0, climbing `rise` over
/// `run`, then level again for 10.
fn hill(rise: f64, run: f64) -> Vec<DVec3> {
    (0..=((20.0 + run) / 0.25) as usize)
        .map(|i| {
            let z = i as f64 * 0.25 - 10.0;
            DVec3::new(0.0, (z / run).clamp(0.0, 1.0) * rise, z)
        })
        .collect()
}

#[test]
fn a_steep_footpath_climbs_in_even_steps_about_150_mm_high() {
    let footpath = path(PathPreset::Footpath);
    let flights = hill_steps::flights(&footpath, &hill(3.0, 10.0));
    assert_eq!(flights.len(), 1, "{flights:?}");
    let flight = &flights[0];
    assert_eq!(flight.count, (3.0 / RISER).round() as usize);
    assert!((flight.bottom - 0.0).abs() < 0.2 && (flight.top - 3.0).abs() < 0.2);
    assert!(
        (flight.riser() - RISER).abs() < RISER * 0.25,
        "{}",
        flight.riser()
    );
    // Up the hill (from z 0 to 10, 10 to 20 along the line), starting
    // near its foot and ending near its head.
    assert!(flight.low < flight.high);
    assert!(flight.low > 7.5 && flight.high < 22.5, "{flight:?}");
    // Walked down the other way, the same flight read from its head.
    let mut down = hill(3.0, 10.0);
    down.reverse();
    let back = hill_steps::flights(&footpath, &down).remove(0);
    assert!(back.low > back.high && back.count == flight.count);
}

#[test]
fn each_tread_lies_half_cut_into_a_hill_steepest_in_its_middle() {
    // Up 6 over 30, easing in and out (smoothstep), as a real hillside.
    let line: Vec<DVec3> = (0..=200)
        .map(|i| {
            let z = i as f64 * 0.25 - 10.0;
            let t = (z / 30.0).clamp(0.0, 1.0);
            DVec3::new(0.0, 6.0 * t * t * (3.0 - 2.0 * t), z)
        })
        .collect();
    let ground = |along: f64| {
        let t = ((along - 10.0) / 30.0).clamp(0.0, 1.0);
        6.0 * t * t * (3.0 - 2.0 * t)
    };
    let flight = hill_steps::flights(&path(PathPreset::Footpath), &line).remove(0);
    for k in 0..flight.count {
        let (front, top) = flight.nosing(k);
        let back = flight.back(k);
        assert!(back > front, "step {k}: {flight:?}");
        // The ground under the tread's middle is within half a riser or
        // so of its top: not left standing proud, nor buried.
        let under = ground((front + back) / 2.0);
        assert!(
            (top - under).abs() < flight.riser() * 0.75,
            "step {k}: top {top}, ground {under}: {flight:?}"
        );
    }
}

#[test]
fn a_gentle_path_a_street_and_a_path_with_steps_off_lay_none() {
    let footpath = path(PathPreset::Footpath);
    // 1 in 10: walked.
    assert!(hill_steps::flights(&footpath, &hill(1.0, 10.0)).is_empty());
    const { assert!(STEEPEST_WALK > 0.1) };
    // A street as steep is a street.
    assert!(hill_steps::flights(&path(PathPreset::Street), &hill(3.0, 10.0)).is_empty());
    let mut off = footpath.clone();
    off.hill_steps = false;
    assert!(hill_steps::flights(&off, &hill(3.0, 10.0)).is_empty());
}

#[test]
fn a_path_saved_before_steps_came_keeps_its_slope_and_new_footpaths_lay_them() {
    // A footpath's settings with HillSteps left at the class's own
    // value, as one saved before the property was there loads.
    let mut world = World::new();
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    let id = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(id, Some(spline)).unwrap();
    for (name, value) in PathPreset::Footpath.properties() {
        if name != "HillSteps" {
            world.set_property(id, name, value).unwrap();
        }
    }
    let saved = PathSettings::of(world.get(id).unwrap()).unwrap();
    assert!(!saved.hill_steps);
    assert!(hill_steps::flights(&saved, &hill(3.0, 10.0)).is_empty());
    // Footpaths, trails and concrete paths drawn now lay them; others don't.
    for preset in [
        PathPreset::Footpath,
        PathPreset::Trail,
        PathPreset::ConcretePath,
    ] {
        assert!(path(preset).hill_steps, "{preset:?}");
    }
    for preset in [
        PathPreset::Street,
        PathPreset::Boardwalk,
        PathPreset::GravelRoad,
    ] {
        assert!(!path(preset).hill_steps, "{preset:?}");
    }
}

#[test]
fn steps_are_only_seen_and_an_unseen_slab_along_their_fronts_is_walked_on() {
    let line = hill(3.0, 10.0);
    let footpath = path(PathPreset::Footpath);
    let pieces = hill_steps::pieces(&footpath, &line);
    let names: Vec<_> = pieces.iter().map(|p| p.name).collect();
    assert_eq!(
        names,
        ["StepTimbers", "StepTreads", hill_steps::RAMP_NAME],
        "{names:?}"
    );
    for piece in &pieces {
        assert_eq!(piece.collides, piece.name == hill_steps::RAMP_NAME);
    }
    // The slab's top meets each step's front edge.
    let flight = hill_steps::flights(&footpath, &line).remove(0);
    let ramp = &pieces[2].body;
    for k in 0..flight.count {
        let (along, top) = flight.nosing(k);
        let highest = ramp
            .positions
            .iter()
            .filter(|p| (f64::from(p[2]) - (along - 10.0)).abs() < 0.01)
            .map(|p| f64::from(p[1]))
            .fold(f64::MIN, f64::max);
        assert!((highest - top).abs() < 0.01, "step {k}: {highest} {top}");
    }
    // A concrete path's are cast steps.
    let concrete = hill_steps::pieces(&path(PathPreset::ConcretePath), &line);
    let names: Vec<_> = concrete.iter().map(|p| p.name).collect();
    assert_eq!(names, ["Steps", hill_steps::RAMP_NAME]);
}
