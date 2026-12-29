//! A hand test of the Lines panel on a computer with a graphics card:
//! three railways with stations, then World ▸ Vehicle ▸ Transit Line, a
//! click on each station in the Scene view, Esc, Loop (the railways don't
//! join up, so the panel says so), Turn back again, Ctrl+Z four times,
//! then the Transit panel's step 2 on bare track (a blue platform where a
//! new Station fits, a click making it, an orange one just past its end
//! saying why not), Esc, and a second Esc (which clears the selection). Saves a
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

/// Bare track nearer the camera, for the Transit panel's new stations.
const BARE: &[(f32, f32)] = &[(-600.0, 520.0), (500.0, 520.0)];

fn railway(app: &mut EditorApp, points: &[(f32, f32)], station: &str, at: f64) {
    let path = railway_path(app, points, station);
    let world = &mut app.world;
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

/// A Double Track railway through `points`, its Spline named after
/// `station`.
fn railway_path(app: &mut EditorApp, points: &[(f32, f32)], station: &str) -> InstanceId {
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
    path
}

/// Points at the bare track `x` units along, waits a few frames for the
/// ghost, and saves a picture `name`; where it pointed, if on screen.
fn hover(f: &mut Flow<'_>, x: f32, name: &str, marks: &[Mark]) -> Option<egui::Pos2> {
    let screen = f.app.viewport.editing_screen(f.app.viewport.last_rect());
    let at = screen.point(Vec3::new(x, 0.0, BARE[0].1))?;
    for _ in 0..3 {
        f.input(vec![egui::Event::PointerMoved(at)]);
        f.draw(1);
    }
    f.shot(name, marks);
    Some(at)
}

/// What the line is now, in words.
fn line_state(app: &EditorApp, step: &str, report: &mut String) {
    let Some(&line) = crate::app::transit_lines::lines(&app.world).first() else {
        let _ = writeln!(report, "{step}: no line");
        return;
    };
    let selected = app.edited_line() == Some(line);
    let ends = app
        .world
        .get(line)
        .and_then(|i| i.property("Ends"))
        .map(|v| format!("{v:?}"))
        .unwrap_or_default();
    let found = transit::line_route(&app.world, line);
    let names: Vec<&str> = found.stops.iter().map(|s| s.name.as_str()).collect();
    let legs = found.route.as_ref().map_or(0, |r| r.legs.len());
    let problems: Vec<&str> = found.problems.iter().map(|p| p.text.as_str()).collect();
    let _ = writeln!(
        report,
        "{step}: selected {selected}, stops {names:?}, legs {legs}, ends {ends}, adding {}, problems {problems:?}",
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
        // Bare track, no platforms: clicks on it make Stations.
        let bare = railway_path(app, BARE, "Bare");
        let none = Value::EnumItem(EnumItem {
            enum_name: "TerrainPathPlatforms".to_owned(),
            item: "None".to_owned(),
        });
        app.world.set_property(bare, "Platforms", none).unwrap();
        app.viewport
            .look_at(Vec3::new(80.0, 760.0, 1050.0), Vec3::new(80.0, 0.0, 220.0));
    };
    let nothing = Box::new(|_: &mut EditorApp| {});
    flow("lines", "hand", Some("part"), &setup, nothing, &|f| {
        let mut report = String::new();
        // The railways are made over the first frames, on other threads.
        f.draw(20);
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            f.input(Vec::new());
        }
        f.draw(4);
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
        f.shot("new-line", &[Text("Done adding")]);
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

        // Esc puts Add stops away; the line stays selected and drawn.
        // A point in the Lines panel to scroll it with, found while its
        // top shows.
        let panel = f.rec.find("Done adding").map(|r| r.center());
        f.key(egui::Key::Escape);
        f.draw(3);
        f.rest();
        f.shot("route", &[]);
        line_state(&f.app, "after Esc", &mut report);

        // Loop: the railways don't come round, so the panel says why, at
        // its top and beside Loop.
        // Loop is under the Transit panel's More options.
        if f.click("More options") {
            f.draw(3);
        }
        if let Some(at) = panel {
            f.scroll_until("Loop", at, 6);
        }
        if f.click("Loop") {
            f.draw(3);
            f.rest();
            f.shot("loop-beside", &[Text("No railway joins")]);
            if let Some(at) = panel {
                f.scroll_at(at, -3000.0);
            }
            f.rest();
            f.shot("loop-top", &[Text("No railway joins")]);
            line_state(&f.app, "Loop", &mut report);
            if let Some(at) = panel {
                f.scroll_until("Turn back at each end", at, 6);
            }
            f.click("Turn back at each end");
            f.draw(3);
            f.rest();
            f.shot("turn-back", &[]);
            line_state(&f.app, "Turn back", &mut report);
            if let Some(at) = panel {
                f.scroll_at(at, -3000.0);
            }
        }

        // Ctrl+Z takes back one step at a time: Turn back, Loop, then the
        // last two stops.
        for k in 1..=4 {
            f.keys(egui::Key::Z, egui::Modifiers::COMMAND);
            f.draw(3);
            line_state(&f.app, &format!("after undo {k}"), &mut report);
        }
        f.rest();
        f.shot("undone", &[]);

        // The Transit panel's step 2 on bare track: a blue platform where
        // a new station fits, a click makes it, an orange one just past
        // its end says why not.
        f.draw(3);
        if !(f.click("Add more stations") || f.click("Add stations")) {
            let _ = writeln!(report, "Add stations wasn't found; turned on directly");
            f.app.transit.adding = true;
        }
        f.draw(3);
        if let Some(at) = hover(
            f,
            250.0,
            "new-station-ghost",
            &[Text("Click to add station")],
        ) {
            f.click_at(at);
            f.draw(3);
        } else {
            let _ = writeln!(report, "the bare track is off screen");
        }
        line_state(&f.app, "after a click on bare track", &mut report);
        let stations = f
            .app
            .world
            .all_below(f.app.world.workspace(), |c| c == ClassName::Station)
            .len();
        let _ = writeln!(report, "Stations made: {stations}");
        hover(f, 250.0 + 260.0, "too-near", &[Text("Too near")]);
        f.rest();
        f.shot("transit-panel", &[Text("Watch it run")]);
        f.key(egui::Key::Escape);
        f.draw(3);
        line_state(&f.app, "after Esc (adding done)", &mut report);

        // With Add stops away, Esc clears the selection.
        f.key(egui::Key::Escape);
        f.draw(3);
        f.shot("deselected", &[]);
        line_state(&f.app, "after a second Esc", &mut report);
        std::fs::write(f.out.join("lines-result.txt"), &report).unwrap();
        eprint!("{report}");
    });
}
