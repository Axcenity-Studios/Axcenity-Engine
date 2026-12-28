//! A hand test of a transit line's station signs on a computer with a
//! graphics card: two railways with stations and two lines (Copper and
//! Teal) calling at both, then pictures of Elm Park's pylon and arrival
//! board while editing, a click on the pylon (which selects the line that
//! made it), Run (F8, so the fly camera stays the view) and the board
//! again counting down, then Stop. Trains come every 2 minutes, so while
//! it runs it waits for a platform's announcement and takes its picture
//! with the caption. Writes `line-signs-result.txt` with what each board's
//! screen showed while editing, running and after, and what was announced:
//!
//! `AXCENITY_SNAPSHOTS=<folder> TOUR_ONLY=line_signs cargo test -p axcenity-editor --bin axcenity-editor guide_steps -- --ignored`
//!
//! Its voice lines are made first, in a process of their own so the voice's
//! memory is given back before the editor starts (`line_signs_voice_lines`,
//! with `AXCENITY_VOICES_TEST_DIR` naming the editor's Voices folder and
//! `AXCENITY_VOICE_LINES` the folder they go in). The hand test, given the
//! same `AXCENITY_VOICE_LINES`, puts them in its project before Run and
//! copies them, with the chimes, into `voice-lines/` beside the pictures;
//! without them the platforms chime and caption only.

use super::*;
use axcenity_core::{ClassName, Color3, EnumItem, InstanceId, Value, Vector3, World};
use axcenity_procedural::PathPreset;
use axcenity_procedural::transit::announce::{self, Chime};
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
        ("Every", Value::Number(2.0)),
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

/// The captions of the Sounds called `name` playing in `world`.
fn playing(world: &World, name: &str) -> Vec<String> {
    world
        .all_below(world.workspace(), |c| c == ClassName::Sound)
        .into_iter()
        .filter_map(|id| {
            let sound = world.get(id)?;
            let on = matches!(sound.property("Playing"), Some(Value::Bool(true)));
            (sound.name() == name && on).then(|| match sound.property("Caption") {
                Some(Value::String(text)) => text.clone(),
                _ => String::new(),
            })
        })
        .collect()
}

/// Waits in real time, a frame each tenth of a second, until `done` or
/// `most` seconds have gone; the seconds it took, or `None`.
fn wait_for(f: &mut Flow, most: f64, done: impl Fn(&EditorApp) -> bool) -> Option<f64> {
    let started = std::time::Instant::now();
    while started.elapsed().as_secs_f64() < most {
        if done(&f.app) {
            return Some(started.elapsed().as_secs_f64());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        f.input(Vec::new());
    }
    None
}

/// Puts the voice lines made by `line_signs_voice_lines` (in
/// `AXCENITY_VOICE_LINES`) in the project, and copies them, with the
/// chimes, into `voice-lines/`.
fn voice_lines(f: &mut Flow, report: &mut String) {
    let into = f.out.join("voice-lines");
    std::fs::create_dir_all(&into).unwrap();
    for (chime, name) in [(Chime::Attention, "attention"), (Chime::Doors, "doors")] {
        std::fs::write(
            into.join(format!("chime-{name}.wav")),
            announce::chime_wav(chime),
        )
        .unwrap();
    }
    let made = std::env::var_os("AXCENITY_VOICE_LINES").map(std::path::PathBuf::from);
    let Some(folder) = f.app.project.as_ref().map(|p| p.folder.clone()) else {
        return;
    };
    let mut list = String::new();
    let mut count = 0;
    let words = announce::all_words(&f.app.world);
    for words in &words {
        let file = announce::voice_file(words);
        let Some(from) = made.as_ref().map(|m| m.join(&file)).filter(|p| p.is_file()) else {
            continue;
        };
        let to = folder.join(&file);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(&from, &to).unwrap();
        let name = to.file_name().unwrap();
        std::fs::copy(&from, into.join(name)).unwrap();
        let _ = writeln!(list, "{}\t{words}", name.to_string_lossy());
        count += 1;
    }
    std::fs::write(into.join("lines.txt"), list).unwrap();
    let _ = writeln!(
        report,
        "voice lines: {count} of {} announcements",
        words.len()
    );
}

/// The hand test's voice lines, made in a process of their own before it:
/// every announcement its lines make, read by the installed voice into
/// `AXCENITY_VOICE_LINES`. Does nothing without that folder.
#[test]
#[ignore]
fn line_signs_voice_lines() {
    let Some(out) = std::env::var_os("AXCENITY_VOICE_LINES").map(std::path::PathBuf::from) else {
        return;
    };
    let layout =
        crate::voices::default_layout().expect("AXCENITY_VOICES_TEST_DIR names the Voices folder");
    let voice = crate::app::transit_voices::announcer(&axcenity_voice::installed(&layout))
        .expect("a voice is installed");
    let mut app = EditorApp::new(None);
    scene(&mut app.world);
    let speaker = axcenity_voice::Speaker::new(layout);
    let all = announce::all_words(&app.world);
    let started = std::time::Instant::now();
    for (index, words) in all.iter().enumerate() {
        let path = out.join(announce::voice_file(words));
        if path.is_file() {
            continue;
        }
        let made = speaker
            .say(axcenity_voice::Line::from_marked(words, "", voice.clone()))
            .recv()
            .expect("the voice answers")
            .unwrap_or_else(|why| panic!("the voice couldn't read {words:?}: {why}"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &made.wav).unwrap();
        eprintln!(
            "voice line {} of {} ({:.1} s, took {:.1} s): {words}",
            index + 1,
            all.len(),
            made.seconds,
            made.took
        );
    }
    eprintln!(
        "voice lines done: {} in {:.0} s",
        all.len(),
        started.elapsed().as_secs_f64()
    );
}

/// Where Elm Park's pylon stands, and a board on its far platform.
const PYLON: Vec3 = Vec3::new(53.0, 5.0, 20.5);
const BOARD: Vec3 = Vec3::new(183.0, 11.4, -19.0);

/// The railways, stations and lines of the hand test.
fn scene(world: &mut World) {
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
}

pub(super) fn line_signs(flow: &FlowFn) {
    let setup = |app: &mut EditorApp| {
        scene(&mut app.world);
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
        voice_lines(f, &mut report);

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

        // A train every 2 minutes: wait for a platform's announcement where
        // the camera hears it, then its picture once the voice has begun.
        let heard = wait_for(f, 300.0, |app| {
            app.play
                .as_ref()
                .is_some_and(|play| !play.captions().is_empty())
        });
        match heard {
            Some(secs) => {
                let _ = writeln!(report, "first announcement heard after {secs:.0} s");
                wait_for(f, announce::VOICE_AFTER + 0.6, |_| false);
                f.draw(2);
                f.rest();
                f.shot("announcement", &[]);
                let world = f.app.play.as_ref().map(|play| play.server().world());
                let _ = writeln!(
                    report,
                    "announcement captions {:?}, chimes playing {:?}, voices playing {:?}",
                    f.app
                        .play
                        .as_ref()
                        .map(|play| play.captions())
                        .unwrap_or_default(),
                    world
                        .map(|w| playing(w, "PlatformSpeaker"))
                        .unwrap_or_default(),
                    world
                        .map(|w| playing(w, "PlatformVoice"))
                        .unwrap_or_default(),
                );
            }
            None => {
                let _ = writeln!(report, "MISSING: no announcement heard in 300 s");
            }
        }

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
