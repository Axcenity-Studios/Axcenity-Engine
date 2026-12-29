//! Tracks every PNG or JPEG in a folder and writes what was found as JSON,
//! in the same shape as `scripts/face-capture/reference.py` writes Google's
//! own results, so `scripts/face-capture/compare.py` can set them side by
//! side.
//!
//! `cargo run --release -p axcenity-facecap --example facecap-track -- <models dir> <pictures dir> <out.json> [--follow]`
//!
//! Without `--follow` the face finder runs on every picture (as Google's
//! runner does for single pictures); with it the face is followed from one
//! picture to the next, as live capture does. `--steady <share>` sets how
//! far the face moves before the crop follows (0 follows every move).
//!
//! `--solve <seconds>` (with `--follow`, pictures taken at 30 a second)
//! also solves the engine's face controls, calibrated to the median of the
//! first `<seconds>` as neutral, and writes them under "controls"
//! (`--no-smoothing` to see them unsmoothed).
//! `--calibration <prompts.json>` instead calibrates from pictures in the
//! same folder (`{"Neutral": "n.png", "Smile": "s.png", ...}`) and solves
//! every picture on its own, unsmoothed: for checks against known faces.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

use axcenity_facecap::calibrate::{Calibration, Prompt, Signals, TurnDrift};
use axcenity_facecap::filter::Smoothing;
use axcenity_facecap::{
    BLENDSHAPE_NAMES, Picture, Solver, SolverOptions, Tracker, TrackerOptions, models,
};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [models_dir, pictures, out, ..] = args.as_slice() else {
        eprintln!("usage: facecap-track <models dir> <pictures dir> <out.json> [--follow]");
        std::process::exit(2);
    };
    let follow = args.iter().any(|a| a == "--follow");
    let value_after = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(|v| v.parse::<f32>().expect("a number"))
    };
    let steady = value_after("--steady");
    let solve_after = value_after("--solve");
    let prompts_file = args
        .iter()
        .position(|a| a == "--calibration")
        .and_then(|i| args.get(i + 1));
    let models_dir = PathBuf::from(models_dir);
    if let Err(e) = models::install(&models_dir) {
        eprintln!("{e}");
        std::process::exit(1);
    }
    let options = TrackerOptions {
        detect_every_picture: !follow,
        steady: steady.unwrap_or(TrackerOptions::default().steady),
        ..TrackerOptions::default()
    };
    let mut tracker = Tracker::open(&models_dir, options).expect("face models");
    let mut files: Vec<PathBuf> = std::fs::read_dir(pictures)
        .expect("pictures folder")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
        })
        .collect();
    files.sort();
    let mut results = BTreeMap::new();
    let mut times = Vec::new();
    let mut faces = Vec::new();
    for file in &files {
        let image = image::open(file).expect("picture").to_rgb8();
        let (w, h) = image.dimensions();
        let picture = Picture::new(w, h, image.as_raw()).expect("rgb picture");
        let start = Instant::now();
        let face = tracker.track(&picture).expect("tracking");
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        // What the face finder alone saw, to check it on its own.
        let found = if follow {
            None
        } else {
            tracker
                .find_faces(&picture)
                .expect("face finder")
                .into_iter()
                .next()
        };
        faces.push((name.clone(), face.clone()));
        let value = face.map(|face| {
            let (wf, hf) = (w as f32, h as f32);
            serde_json::json!({
                "w": w,
                "h": h,
                // Google's runner gives x and y 0 to 1 across the picture,
                // and z on x's scale.
                "landmarks": face.points.iter().map(|p| [p.x / wf, p.y / hf, p.z / wf]).collect::<Vec<_>>(),
                "blendshapes": BLENDSHAPE_NAMES.iter().zip(&face.weights).map(|(n, w)| (n.to_string(), *w)).collect::<BTreeMap<_, _>>(),
                "presence": face.presence,
                "found": found.as_ref().map(|d| serde_json::json!({
                    "center": [d.center.x, d.center.y],
                    "size": [d.size.x, d.size.y],
                    "kp": d.keypoints.iter().map(|k| [k.x, k.y]).collect::<Vec<_>>(),
                    "score": d.score,
                })),
                "head": face.head.map(|h| {
                    let (y, x, z) = h.rotation.to_euler(glam::EulerRot::YXZ);
                    serde_json::json!({ "yaw": y.to_degrees(), "pitch": x.to_degrees(), "roll": z.to_degrees(), "scale": h.scale })
                }),
            })
        });
        results.insert(name, value.unwrap_or(serde_json::Value::Null));
    }
    const DT: f32 = 1.0 / 30.0;
    let solver = if let Some(file) = prompts_file {
        let prompts: BTreeMap<String, serde_json::Value> =
            serde_json::from_str(&std::fs::read_to_string(file).expect("prompts file"))
                .expect("prompts JSON");
        let signals_of = |picture: &str| {
            faces
                .iter()
                .find(|(name, _)| name == picture)
                .and_then(|(_, f)| f.as_ref().and_then(Signals::of))
                .unwrap_or_else(|| panic!("no face in {picture}"))
        };
        let (neutral, _, head) = signals_of(prompts["Neutral"].as_str().expect("a picture"));
        let mut calibration = Calibration::from_neutral(neutral, head);
        for (prompt, pictures) in &prompts {
            let prompt: Prompt =
                serde_json::from_value(serde_json::json!(prompt)).expect("a prompt's name");
            match (prompt, pictures) {
                (Prompt::Neutral, _) => {}
                // Head turning: a list of pictures of a still face.
                (Prompt::TurnHead, serde_json::Value::Array(list)) => {
                    let frames: Vec<_> = list
                        .iter()
                        .filter_map(|p| p.as_str())
                        .map(|p| {
                            let (s, _, h) = signals_of(p);
                            (s, h)
                        })
                        .collect();
                    calibration.turn = TurnDrift::fit(&frames, head);
                    println!("head turn drift learned: {}", calibration.turn.is_some());
                }
                (_, serde_json::Value::String(picture)) => {
                    calibration.prompts.insert(prompt, signals_of(picture).0);
                }
                _ => panic!("{prompt:?} takes one picture"),
            }
        }
        let off = Smoothing::OFF;
        let options = SolverOptions {
            eyes: off,
            brows: off,
            mouth: off,
            gaze: off,
            head: off,
            hold_seconds: 0.0,
            ..SolverOptions::default()
        };
        Some(Solver::new(calibration, options))
    } else if let Some(seconds) = solve_after {
        let neutral: Vec<_> = faces
            .iter()
            .take((seconds / DT) as usize)
            .filter_map(|(_, f)| f.as_ref().and_then(Signals::of))
            .collect();
        let signals: Vec<Signals> = neutral.iter().map(|(s, _, _)| s.clone()).collect();
        let head = neutral
            .get(neutral.len() / 2)
            .map(|n| n.2)
            .unwrap_or_default();
        let calibration =
            Calibration::from_neutral(Signals::median(&signals).expect("a neutral face"), head);
        let mut options = SolverOptions::default();
        if args.iter().any(|a| a == "--no-smoothing") {
            let off = Smoothing::OFF;
            (options.eyes, options.brows, options.mouth) = (off, off, off);
            (options.gaze, options.head) = (off, off);
        }
        Some(Solver::new(calibration, options))
    } else {
        None
    };
    if let Some(mut solver) = solver {
        for (name, face) in &faces {
            let solved = solver.solve(face.as_ref(), DT);
            if let Some(serde_json::Value::Object(entry)) = results.get_mut(name) {
                let (y, x, z) = solved.head.to_euler(glam::EulerRot::YXZ);
                entry.insert(
                    "controls".into(),
                    serde_json::json!(solved.controls.iter().copied().collect::<BTreeMap<_, _>>()),
                );
                entry.insert(
                    "gaze".into(),
                    serde_json::json!(solved.gaze.map(|g| [g.x, g.y])),
                );
                entry.insert(
                    "head_relative".into(),
                    serde_json::json!([y.to_degrees(), x.to_degrees(), z.to_degrees()]),
                );
                entry.insert("lips_sealed".into(), solved.lips_sealed.into());
                if let Some((signals, _, _)) = face.as_ref().and_then(Signals::of) {
                    let named: BTreeMap<String, f32> = signals
                        .0
                        .iter()
                        .enumerate()
                        .map(|(i, v)| (Signals::name(i), *v))
                        .collect();
                    entry.insert("signals".into(), serde_json::json!(named));
                }
            }
        }
    }
    std::fs::write(out, serde_json::to_string(&results).unwrap()).expect("write results");
    times.sort_by(f64::total_cmp);
    let found = results.values().filter(|v| !v.is_null()).count();
    if let Some(median) = times.get(times.len() / 2) {
        println!(
            "{found} faces in {} pictures, {median:.1} ms median per picture",
            files.len()
        );
    }
}
