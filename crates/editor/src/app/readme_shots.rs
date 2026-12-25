//! The README's real pictures (`scripts/readme/README.md`): the editor
//! with a real project open, and that project's game drawn by the Render
//! Movie job (ray traced where the card has it), from a plan file. Ignored,
//! since it needs a GPU and only saves pictures; run it on a desktop card,
//! one shot per process:
//!
//! ```text
//! AXCENITY_README_PLAN=scripts/readme/plan.json AXCENITY_RAY_TRACING=1 README_ONLY=<name> \
//!   cargo test -p axcenity-editor --bin axcenity-editor readme_ -- --ignored --test-threads 1
//! ```
//!
//! `README_ONLY=<names, comma-separated>` draws only those shots. In the
//! plan, `${NAME}` is the environment variable NAME (the plan the README's
//! pictures came from uses `AXCENITY_README_SHOTS` and `AXCENITY_PROJECTS`):
//!
//! ```json
//! { "out": "<folder>",
//!   "editor": [ { "name": "editor", "project": "<folder>", "size": [1600, 900],
//!                 "eye": [x, y, z], "target": [x, y, z], "select": "Truck",
//!                 "panel": "terrain", "theme": "light", "play": false } ],
//!   "game": [ { "name": "hero", "project": "<folder>", "size": [2560, 1440],
//!               "eye": [x, y, z], "target": [x, y, z], "fov": 50 },
//!             { "name": "tour", "project": "<folder>", "size": [1280, 720],
//!               "sequence": "assets/sequences/Tour.sequence.json",
//!               "from": 4.0, "to": 10.0, "fps": 20 } ],
//!   "warm_up": 120 }
//! ```
//!
//! An editor shot draws until nothing has loaded for 40 frames, then saves
//! `<name>.png` and `<name>.json` (where each panel's tab and the search
//! box were drawn, for numbered callouts); with `"play": true` it presses
//! Play first and draws `play_frames` more (300). A game shot draws a still
//! from `eye`, the frame of a sequence at `at`, or with `to` a folder
//! `<name>/` of the frames from `from`, at Ultra with every ray traced
//! effect and TAA. The projects are opened where they are and nothing is
//! saved to them.

use std::time::{Duration, Instant};

use axcenity_render::glam::Vec3;
use axcenity_render::{Camera, GraphicsSettings, Quality};
use serde_json::Value;

use super::*;
use crate::layout::Pane;
use crate::movie::job::{MovieJob, MovieSource, Progress};
use crate::movie::{Aspect, Format, MovieSettings, Resolution};

fn plan() -> Option<Value> {
    let path = std::env::var("AXCENITY_README_PLAN").ok()?;
    let mut text = std::fs::read_to_string(&path).expect("the plan file");
    // `${NAME}` is the environment variable NAME, so the plan names no
    // one's folders.
    while let Some(start) = text.find("${") {
        let end = start + text[start..].find('}').expect("a closing }");
        let name = &text[start + 2..end];
        let value = std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
        text.replace_range(start..=end, &value);
    }
    Some(serde_json::from_str(&text).expect("the plan is JSON"))
}

fn wanted(name: &str) -> bool {
    let only = std::env::var("README_ONLY").unwrap_or_default();
    only.is_empty() || only.split(',').any(|only| only.trim() == name)
}

fn vector(value: &Value) -> Vec3 {
    let n = |i: usize| value[i].as_f64().expect("a number") as f32;
    Vec3::new(n(0), n(1), n(2))
}

fn size_of(shot: &Value, default: (u32, u32)) -> (u32, u32) {
    match shot["size"].as_array() {
        Some(size) => (
            size[0].as_u64().unwrap() as u32,
            size[1].as_u64().unwrap() as u32,
        ),
        None => default,
    }
}

/// The labels whose places an editor shot records, for the README's
/// numbered callouts.
const LABELS: [&str; 10] = [
    "File",
    "Ctrl+K",
    "Create",
    "Scene View",
    "Explorer",
    "Properties",
    "Console",
    "Assets",
    "Terrain Studio",
    "Play",
];

#[test]
#[ignore = "tool: the README's pictures, on a desktop GPU"]
fn readme_editor_shots() {
    let Some(plan) = plan() else {
        eprintln!("skipped: set AXCENITY_README_PLAN");
        return;
    };
    let out = PathBuf::from(plan["out"].as_str().expect("out"));
    std::fs::create_dir_all(&out).unwrap();
    for shot in plan["editor"].as_array().into_iter().flatten() {
        let name = shot["name"].as_str().expect("name");
        if !wanted(name) {
            continue;
        }
        let started = Instant::now();
        let folder = PathBuf::from(shot["project"].as_str().expect("project"));
        let mut app = EditorApp::new(Some(&folder));
        // Ultra, ray traced where the device has ray queries (the
        // viewport turns the effects off on a device without them).
        let mut graphics = GraphicsSettings::preset(Quality::Ultra);
        if std::env::var("AXCENITY_RAY_TRACING").is_ok_and(|on| on == "1") {
            graphics = graphics.ray_traced();
        }
        app.graphics = graphics;
        let mut appearance = crate::theme::Appearance::default();
        if shot["theme"].as_str() == Some("light") {
            appearance.theme = crate::theme::ThemeChoice::Light;
        }
        let (width, height) = size_of(shot, (1600, 900));
        let mut recorder =
            crate::snapshot::Recorder::new_full(egui::vec2(width as f32, height as f32))
                .expect("a graphics adapter");
        let mut set_up = false;
        let mut settled = 0;
        let mut frames = 0;
        // One frame of the whole editor, with no input.
        let draw = |recorder: &mut crate::snapshot::Recorder, app: &mut EditorApp| {
            recorder.frame(Vec::new(), &mut |ui: &mut egui::Ui, rs: &_| {
                let ctx = &ui.ctx().clone();
                crate::theme::apply(ctx, &appearance);
                app.frame(ui, Some(rs));
            });
        };
        // The project opens over a few frames, then its models and
        // textures load in the background: draw until nothing has been
        // loading for 40 frames (TAA and the probes settle too).
        while settled < 40 && frames < 6000 {
            draw(&mut recorder, &mut app);
            frames += 1;
            if !set_up && app.project.is_some() {
                set_up = true;
                if let (Some(eye), Some(target)) = (shot.get("eye"), shot.get("target")) {
                    app.viewport.look_at(vector(eye), vector(target));
                }
                if let Some(select) = shot["select"].as_str() {
                    let root = app.world.workspace();
                    let id = app.world.find_first_descendant(root, select).expect(select);
                    // As a click in the viewport: the Explorer opens its branch.
                    app.select_from_viewport(Some(id));
                }
                if shot["panel"].as_str() == Some("terrain") {
                    app.layout.open(Pane::Terrain);
                }
            }
            let idle = app.assets.texture_progress().is_none() && app.assets.progress() == (0, 0);
            settled = if set_up && idle { settled + 1 } else { 0 };
            std::thread::sleep(Duration::from_millis(20));
        }
        if shot["play"].as_bool() == Some(true) {
            app.play();
            let more = shot["play_frames"].as_u64().unwrap_or(300);
            for _ in 0..more {
                draw(&mut recorder, &mut app);
                std::thread::sleep(Duration::from_millis(16));
            }
        }
        // The opening lines name the folder, which means nothing to a reader.
        app.output.clear();
        for _ in 0..4 {
            draw(&mut recorder, &mut app);
        }
        recorder.save(&out.join(format!("{name}.png")), &[]);
        let places: serde_json::Map<String, Value> = LABELS
            .iter()
            .filter_map(|label| {
                let rect = recorder.find(label)?;
                Some((
                    label.to_string(),
                    serde_json::json!([rect.min.x, rect.min.y, rect.max.x, rect.max.y]),
                ))
            })
            .collect();
        let json = serde_json::json!({ "size": [width, height], "labels": places });
        std::fs::write(out.join(format!("{name}.json")), json.to_string()).unwrap();
        println!(
            "{name}: {frames} frames, {:.0} s",
            started.elapsed().as_secs_f64()
        );
    }
}

#[test]
#[ignore = "tool: the README's pictures, on a desktop GPU"]
fn readme_game_shots() {
    let Some(plan) = plan() else {
        eprintln!("skipped: set AXCENITY_README_PLAN");
        return;
    };
    let out = PathBuf::from(plan["out"].as_str().expect("out"));
    std::fs::create_dir_all(&out).unwrap();
    let warm_up = plan["warm_up"].as_u64().unwrap_or(120) as u32;
    let (device, queue, adapter) = crate::movie::cli::device(true).expect("a graphics adapter");
    println!("drawing on {adapter}");
    for shot in plan["game"].as_array().into_iter().flatten() {
        let name = shot["name"].as_str().expect("name");
        if !wanted(name) {
            continue;
        }
        let started = Instant::now();
        let folder = PathBuf::from(shot["project"].as_str().expect("project"));
        let project = axcenity_project::load(&folder).expect("the project");
        let assets = Assets::new(&folder);
        // A sequence of the project's own (the frame at `at`, or the
        // frames from `from` to `to`), or a still view from `eye`.
        let (sequence, range) = match shot["sequence"].as_str() {
            Some(path) => {
                let sequence =
                    axcenity_anim::sequence::load_sequence(&assets, path).expect("the sequence");
                let from = shot["from"].as_f64().or(shot["at"].as_f64()).unwrap_or(0.0);
                (sequence, (from, shot["to"].as_f64()))
            }
            None => (axcenity_anim::sequence::SequenceFile::new(1.0), (0.0, None)),
        };
        let camera = match (shot.get("eye"), shot.get("target")) {
            (Some(eye), Some(target)) => Camera {
                position: vector(eye),
                look_at: vector(target),
                fov_y_degrees: shot["fov"].as_f64().unwrap_or(50.0) as f32,
            },
            _ => Camera {
                position: Vec3::new(0.0, 12.0, 36.0),
                look_at: Vec3::new(0.0, 4.0, 0.0),
                fov_y_degrees: 50.0,
            },
        };
        let fps = shot["fps"].as_u64().unwrap_or(30) as u32;
        let frames_folder = out.join(name);
        let settings = MovieSettings {
            // A still is one frame long.
            range: Some((range.0, range.1.unwrap_or(range.0 + 1.0 / f64::from(fps)))),
            resolution: Resolution::Custom,
            aspect: Aspect::Wide,
            custom: size_of(shot, (2560, 1440)),
            fps,
            quality: Quality::Ultra,
            ray_tracing: true,
            motion_blur: None,
            warm_up,
            letterbox: false,
            game_ui: false,
            sketch: false,
            paper: Default::default(),
            format: Format::Png,
            output: frames_folder.clone(),
            // Ray traced noise settles under TAA (not the preset's MSAA).
            anti_aliasing: Some(axcenity_render::AntiAliasing::Taa),
            passes: Default::default(),
        };
        let source = MovieSource {
            world: project.world,
            sequence,
            assets,
            stylesheets: Vec::new(),
            camera,
        };
        let mut job = MovieJob::start(&device, &queue, source, &settings, None).expect("the job");
        for note in &job.graphics().notes {
            println!("{name}: graphics: {note}");
        }
        let size = job.size();
        let mut still = Vec::new();
        loop {
            match job.step().expect("a frame") {
                Progress::Loading => std::thread::sleep(Duration::from_millis(5)),
                Progress::Warming { .. } => {}
                Progress::Frame { .. } => still = job.last_frame().to_vec(),
                Progress::Finished(finished) => {
                    for missing in &finished.missing {
                        eprintln!("{name}: the sequence binds `{missing}`, which wasn't found");
                    }
                    break;
                }
            }
        }
        if range.1.is_none() {
            // A still: the frame on its own, and no folder.
            crate::snapshot::save_png(&out.join(format!("{name}.png")), size, &still);
            let _ = std::fs::remove_dir_all(&frames_folder);
        }
        println!(
            "{name}: {} × {}, {:.0} s",
            size.0,
            size.1,
            started.elapsed().as_secs_f64()
        );
    }
}
