//! A hand test of a transit line's station signs on a computer with a
//! graphics card: two railways with stations and two lines (Copper and
//! Teal) calling at both, then pictures of Elm Park's pylon and arrival
//! board while editing, a click on the pylon (which selects the line that
//! made it), Run (F8, so the fly camera stays the view) and the board
//! again counting down, then Stop. Writes `line-signs-result.txt` with
//! what each board's screen showed while editing, running and after:
//!
//! `AXCENITY_SNAPSHOTS=<folder> TOUR_ONLY=line_signs cargo test -p axcenity-editor --bin axcenity-editor guide_steps -- --ignored`

use super::*;
use axcenity_core::{ClassName, Color3, EnumItem, InstanceId, Value, Vector3, World};
use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;
use std::fmt::Write as _;

/// A railway along X from `a` to `b` units, its station `name` `at` along.
fn railway(world: &mut World, a: f32, b: f32, name: &str, at: f64) {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_name(spline, format!("{name} railway")).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for x in [a, b] {
        let point = world.create(ClassName::SplinePoint).unwrap();
        world
            .set_property(point, "Position", Value::Vector3(Vector3::new(x, 0.0, 0.0)))
            .unwrap();
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (key, value) in PathPreset::DoubleTrack.properties() {
        world.set_property(path, key, value).unwrap();
    }
    let both = Value::EnumItem(EnumItem {
        enum_name: "TerrainPathPlatforms".to_owned(),
        item: "Both".to_owned(),
    });
    world.set_property(path, "Platforms", both).unwrap();
    world
        .set_property(path, "PlatformAt", Value::Number(at))
        .unwrap();
    world
        .set_property(path, "StationName", Value::String(name.to_owned()))
        .unwrap();
}

/// A line calling at the stops at `xs` (just beside the platforms).
fn line(world: &mut World, name: &str, badge: &str, color: Color3, xs: &[f32]) {
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_name(line, name).unwrap();
    world.set_parent(line, Some(world.workspace())).unwrap();
    for (key, value) in [
        ("LineName", Value::String(name.to_owned())),
        ("Badge", Value::String(badge.to_owned())),
        ("LineColor", Value::Color3(color)),
    ] {
        world.set_property(line, key, value).unwrap();
    }
    for &x in xs {
        let stop = world.create(ClassName::TransitStop).unwrap();
        world.set_parent(stop, Some(line)).unwrap();
        world
            .set_property(stop, "Position", Value::Vector3(Vector3::new(x, 0.0, 20.0)))
            .unwrap();
    }
}

/// What each arrival board's screen shows in `world`: its model.
fn screens(world: &World) -> Vec<String> {
    world
        .all_below(world.workspace(), |c| c == ClassName::MeshPart)
        .into_iter()
        .filter_map(|id| {
            let part = world.get(id)?;
            (part.name() == "ArrivalBoardScreen").then(|| match part.property("MeshId") {
                Some(Value::String(mesh)) => mesh.clone(),
                _ => String::new(),
            })
        })
        .collect()
}

fn count(world: &World, name: &str) -> usize {
    world
        .all_below(world.workspace(), |c| c == ClassName::MeshPart)
        .into_iter()
        .filter(|&id| world.get(id).is_some_and(|p| p.name() == name))
        .count()
}

/// Where Elm Park's pylon stands, and a board on its far platform.
const PYLON: Vec3 = Vec3::new(53.0, 5.0, 20.5);
const BOARD: Vec3 = Vec3::new(183.0, 11.4, -19.0);

pub(super) fn line_signs(flow: &FlowFn) {
    let setup = |app: &mut EditorApp| {
        let world = &mut app.world;
        let workspace = world.workspace();
        let ground = world.create(ClassName::Part).unwrap();
        for (key, value) in [
            ("Position", Value::Vector3(Vector3::new(1000.0, -0.5, 0.0))),
            ("Size", Value::Vector3(Vector3::new(2400.0, 1.0, 800.0))),
            ("Anchored", Value::Bool(true)),
        ] {
            world.set_property(ground, key, value).unwrap();
        }
        world.set_name(ground, "Ground").unwrap();
        world.set_parent(ground, Some(workspace)).unwrap();
        railway(world, 0.0, 1000.0, "Elm Park", 0.2);
        railway(world, 1000.0, 2000.0, "Harbor Point", 0.8);
        line(
            world,
            "Copper Line",
            "C",
            Color3::new(0.72, 0.42, 0.2),
            &[210.0, 1790.0],
        );
        line(
            world,
            "Teal Line",
            "T",
            Color3::new(0.1, 0.5, 0.5),
            &[1790.0, 210.0],
        );
        app.viewport
            .look_at(Vec3::new(25.0, 4.9, 32.0), PYLON + Vec3::new(0.0, 1.0, 0.0));
    };
    let nothing = Box::new(|_: &mut EditorApp| {});
    flow("line_signs", "hand", Some("part"), &setup, nothing, &|f| {
        let mut report = String::new();
        // The railways and signs are made over the first frames.
        f.draw(20);
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            f.input(Vec::new());
        }
        f.draw(4);
        f.rest();
        f.shot("pylon", &[]);
        let _ = writeln!(
            report,
            "made: {} pylons, {} boards, {} screens",
            count(&f.app.world, "StationPylon"),
            count(&f.app.world, "ArrivalBoard"),
            count(&f.app.world, "ArrivalBoardScreen"),
        );

        // A click on the pylon selects the line that made it.
        let screen = f.app.viewport.editing_screen(f.app.viewport.last_rect());
        if let Some(at) = screen.point(PYLON) {
            f.click_at(at);
            f.draw(3);
            let picked: Vec<String> = f
                .app
                .selection
                .iter()
                .filter_map(|&id: &InstanceId| f.app.world.get(id).map(|i| i.name().to_owned()))
                .collect();
            let _ = writeln!(report, "clicking the pylon selects {picked:?}");
            f.rest();
            f.shot("pylon-picked", &[]);
            f.key(egui::Key::Escape);
            f.draw(2);
        } else {
            let _ = writeln!(report, "the pylon is off screen");
        }

        f.app.viewport.look_at(Vec3::new(170.0, 9.6, -14.0), BOARD);
        f.draw(4);
        f.rest();
        f.shot("board-editing", &[]);
        let editing = screens(&f.app.world);
        let _ = writeln!(report, "editing, screens show {editing:?}");

        // Run: the game goes, the fly camera stays where it is.
        f.key(egui::Key::F8);
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            f.input(Vec::new());
        }
        f.draw(4);
        f.rest();
        f.shot("board-running", &[]);
        let running = f
            .app
            .play
            .as_ref()
            .map(|play| screens(play.server().world()))
            .unwrap_or_default();
        let _ = writeln!(
            report,
            "running {}, screens show {running:?}",
            f.app.running()
        );
        let counting = running
            .iter()
            .filter(|m| m.starts_with(":runtime/transitscreen"))
            .count();
        let _ = writeln!(
            report,
            "screens counting down: {counting} of {}",
            running.len()
        );

        f.click_in("Stop", top());
        f.draw(6);
        f.rest();
        f.shot("board-stopped", &[]);
        let after = screens(&f.app.world);
        let _ = writeln!(
            report,
            "after Stop, screens as while editing: {}",
            after == editing
        );
        std::fs::write(f.out.join("line-signs-result.txt"), &report).unwrap();
        eprint!("{report}");
    });
}
