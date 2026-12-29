//! Tracks every PNG or JPEG in a folder and writes what was found as JSON,
//! in the same shape as `scripts/face-capture/reference.py` writes Google's
//! own results, so `scripts/face-capture/compare.py` can set them side by
//! side.
//!
//! `cargo run --release -p axcenity-facecap --example facecap-track -- <models dir> <pictures dir> <out.json> [--follow]`
//!
//! Without `--follow` the face finder runs on every picture (as Google's
//! runner does for single pictures); with it the face is followed from one
//! picture to the next, as live capture does.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

use axcenity_facecap::{BLENDSHAPE_NAMES, Picture, Tracker, TrackerOptions, models};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [models_dir, pictures, out, ..] = args.as_slice() else {
        eprintln!("usage: facecap-track <models dir> <pictures dir> <out.json> [--follow]");
        std::process::exit(2);
    };
    let follow = args.iter().any(|a| a == "--follow");
    let models_dir = PathBuf::from(models_dir);
    if let Err(e) = models::install(&models_dir) {
        eprintln!("{e}");
        std::process::exit(1);
    }
    let options = TrackerOptions {
        detect_every_picture: !follow,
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
