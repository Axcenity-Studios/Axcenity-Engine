//! A hand test of the Lines panel on a computer with a graphics card:
//! three railways with stations, then World ▸ Vehicle ▸ Transit Line, a
//! click on each station in the Scene view, Esc, Loop (the railways don't
//! join up, so the panel says so), Turn back again and Ctrl+Z. Saves a
//! picture at each step and `lines-result.txt` with what the line ended
//! up as:
//!
//! `AXCENITY_SNAPSHOTS=<folder> TOUR_ONLY=lines cargo test -p axcenity-editor --bin axcenity-editor guide_steps -- --ignored`

use super::*;
use Mark::*;
use axcenity_core::{ClassName, EnumItem, Value, Vector3};
use axcenity_procedural::PathPreset;
use axcenity_procedural::transit::{self, Mode};
use axcenity_render::glam::Vec3;
use std::fmt::Write as _;

/// A railway: its points (units), its station's name and how far along
/// its platforms are.
type Railway = (&'static [(f32, f32)], &'static str, f64);

/// The railways, joined end to end.
const RAILWAYS: [Railway; 3] = [
    (
        &[(-600.0, 0.0), (-375.0, 0.0), (-150.0, 0.0)],
        "Elm Park",
        0.4,
    ),
    (
        &[(-150.0, 0.0), (150.0, 60.0), (400.0, 200.0)],
        "Mill Street",
        0.55,
    ),
    (
        &[(400.0, 200.0), (600.0, 350.0), (750.0, 550.0)],
        "Harbor Point",
        0.6,
    ),
];

fn railway(app: &mut EditorApp, points: &[(f32, f32)], station: &str, at: f64) {
    let world = &mut app.world;
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world
        .set_name(spline, format!("{station} railway"))
        .unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        world
            .set_property(point, "Position", Value::Vector3(Vector3::new(x, 0.0, z)))
            .unwrap();
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in PathPreset::DoubleTrack.properties() {
        world.set_property(path, name, value).unwrap();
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
        .set_property(path, "StationName", Value::String(station.to_owned()))
        .unwrap();
}

/// What the edited line is now, in words.
fn line_state(app: &EditorApp, step: &str, report: &mut String) {
    let Some(line) = app.edited_line() else {
        let _ = writeln!(report, "{step}: no line selected");
        return;
    };
    let found = transit::line_route(&app.world, line);
    let names: Vec<&str> = found.stops.iter().map(|s| s.name.as_str()).collect();
    let legs = found.route.as_ref().map_or(0, |r| r.legs.len());
    let problems: Vec<&str> = found.problems.iter().map(|p| p.text.as_str()).collect();
    let _ = writeln!(
        report,
        "{step}: stops {names:?}, legs {legs}, adding {}, problems {problems:?}",
        app.transit.adding
    );
}

pub(super) fn lines(flow: &FlowFn) {
    let setup = |app: &mut EditorApp| {
        let workspace = app.world.workspace();
        let ground = app.world.create(ClassName::Part).unwrap();
        for (name, value) in [
            ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 200.0))),
            ("Size", Value::Vector3(Vector3::new(2400.0, 1.0, 1600.0))),
            ("Anchored", Value::Bool(true)),
        ] {
            app.world.set_property(ground, name, value).unwrap();
        }
        app.world.set_name(ground, "Ground").unwrap();
        app.world.set_parent(ground, Some(workspace)).unwrap();
        for (points, station, at) in RAILWAYS {
            railway(app, points, station, at);
        }
        app.viewport
            .look_at(Vec3::new(80.0, 760.0, 1050.0), Vec3::new(80.0, 0.0, 220.0));
    };
    let nothing = Box::new(|_: &mut EditorApp| {});
    flow("lines", "hand", Some("part"), &setup, nothing, &|f| {
        let mut report = String::new();
        // The railways are made over the first frames.
        f.draw(20);
        f.rest();
        f.shot("railways", &[]);

        // World ▸ Vehicle ▸ Transit Line, as a person finds it.
        let mut menu = f.click_in("World", super::flows::ribbon_tabs());
        f.draw(2);
        menu = menu && f.click_in("Vehicle", super::flows::ribbon());
        f.draw(2);
        f.shot("insert-menu", &[Text("Transit Line")]);
        if !(menu && f.click("Transit Line")) {
            let _ = writeln!(
                report,
                "the Transit Line menu item wasn't found; inserted directly"
            );
            f.app.insert_transit_line(Mode::Metro);
        }
        f.draw(4);
        f.rest();
        f.shot("new-line", &[Text("Add stops")]);
        line_state(&f.app, "new line", &mut report);

        // A click on each station's ring, in order along the railways.
        let mut stations = f
            .app
            .transit
            .view
            .as_ref()
            .map(|view| view.stations.clone())
            .unwrap_or_default();
        stations.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
        let _ = writeln!(report, "stations ringed: {}", stations.len());
        for (k, station) in stations.iter().enumerate() {
            let screen = f.app.viewport.editing_screen(f.app.viewport.last_rect());
            let Some(at) = screen.point(station.at) else {
                let _ = writeln!(report, "{} is off screen", station.name);
                continue;
            };
            f.input(vec![egui::Event::PointerMoved(at)]);
            f.draw(2);
            f.shot(&format!("hover-{}", k + 1), &[]);
            f.click_at(at);
            f.draw(3);
            line_state(
                &f.app,
                &format!("after clicking {}", station.name),
                &mut report,
            );
        }
        f.rest();
        f.shot("stops-added", &[]);

        // Esc puts Add stops away; the route stays drawn.
        f.key(egui::Key::Escape);
        f.draw(3);
        f.shot("route", &[]);
        line_state(&f.app, "after Esc", &mut report);

        // Loop: the railways don't come round, so the panel says why.
        if f.click("Loop") {
            f.draw(3);
            f.rest();
            f.shot("loop", &[]);
            line_state(&f.app, "Loop", &mut report);
            f.click("Turn back at each end");
            f.draw(3);
        }

        // Ctrl+Z takes back one step at a time.
        f.keys(egui::Key::Z, egui::Modifiers::COMMAND);
        f.draw(3);
        line_state(&f.app, "after one undo", &mut report);
        f.keys(egui::Key::Z, egui::Modifiers::COMMAND);
        f.draw(3);
        f.rest();
        f.shot("undone", &[]);
        line_state(&f.app, "after two undos", &mut report);
        std::fs::write(f.out.join("lines-result.txt"), &report).unwrap();
        eprint!("{report}");
    });
}
