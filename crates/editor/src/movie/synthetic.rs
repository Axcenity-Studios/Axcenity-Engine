//! `axcenity-editor --synthetic`: a seeded batch of rendered samples for
//! computer vision (engineering toolkit M8b). Each sample is the project's
//! world under a random environment preset, time of day and date, seen
//! from a random camera (one of the world's Cameras, or a free one in a
//! box looking at a point), written as a picture with the ground-truth
//! passes beside it ([`ground_truth`](super::ground_truth)). The same
//! seed gives the same set.
//!
//! ```text
//! axcenity-editor --synthetic <project folder> --config <file>.json [--out <folder>]
//! ```
//!
//! The config, every field optional but a camera source:
//!
//! ```json
//! {
//!   "samples": 100, "seed": 7, "size": [1280, 720], "quality": "High",
//!   "ray_tracing": false, "warm_up": 8, "passes": "depth,normals,ids",
//!   "out": "synthetic",
//!   "presets": ["Clear Day", "Overcast"], "clock_time": [7, 18],
//!   "dates": ["2026-03-20", "2026-06-21"],
//!   "cameras": ["Workspace/Front"], "camera_tag": "Synthetic",
//!   "volume": { "min": [-20, 2, -20], "max": [20, 8, 20],
//!               "look_at": [0, 3, 0], "look_jitter": 2, "fov": [40, 70] }
//! }
//! ```
//!
//! Each sample is a one-frame [`MovieJob`], so it draws exactly what Render
//! Movie would: warm-up frames, particles, weather and a Camera's lens.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use axcenity_anim::sequence::{CameraCut, SequenceFile, Transition, binding_path};
use axcenity_assets::Assets;
use axcenity_core::{ClassName, Value, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{Camera, Quality};
use serde::Deserialize;

use super::ground_truth::Passes;
use super::job::{MovieJob, MovieSource, Progress};
use super::{Format, MovieSettings, Resolution};

/// The flag that starts it, first on the command line.
pub const FLAG: &str = "--synthetic";

pub const USAGE: &str =
    "usage: axcenity-editor --synthetic <project folder> --config <file>.json [--out <folder>]";

/// Frames a second of each one-frame sample (only its length matters).
const FPS: u32 = 30;

/// What a batch renders.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub samples: u32,
    pub seed: u64,
    pub size: [u32; 2],
    /// Low, Medium, High or Ultra.
    pub quality: String,
    pub ray_tracing: bool,
    pub warm_up: u32,
    /// As `--passes`: `depth,normals,ids`, with `exr` for float files.
    pub passes: String,
    /// The folder written, from the project folder, unless `--out` says.
    pub out: String,
    /// Environment presets to pick from; none keeps the world's own.
    pub presets: Vec<String>,
    /// Lighting ClockTime picked between these hours; none keeps it.
    pub clock_time: Option<[f64; 2]>,
    /// Lighting Dates (`YYYY-MM-DD`) to pick from; none keeps it.
    pub dates: Vec<String>,
    /// Cameras to look through, by path (`Workspace/Front`).
    pub cameras: Vec<String>,
    /// And every Camera with this tag.
    pub camera_tag: Option<String>,
    /// Free cameras inside a box.
    pub volume: Option<Volume>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            samples: 10,
            seed: 1,
            size: [1280, 720],
            quality: "High".to_owned(),
            ray_tracing: false,
            warm_up: 8,
            passes: "depth,normals,ids".to_owned(),
            out: "synthetic".to_owned(),
            presets: Vec::new(),
            clock_time: None,
            dates: Vec::new(),
            cameras: Vec::new(),
            camera_tag: None,
            volume: None,
        }
    }
}

/// A box free cameras stand in, looking at a point.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Volume {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub look_at: [f32; 3],
    /// How far from `look_at` each camera may look, in units.
    pub look_jitter: f32,
    /// The vertical field of view picked between these degrees.
    pub fov: [f32; 2],
}

impl Default for Volume {
    fn default() -> Self {
        Volume {
            min: [-10.0, 2.0, -10.0],
            max: [10.0, 6.0, 10.0],
            look_at: [0.0, 2.0, 0.0],
            look_jitter: 0.0,
            fov: [45.0, 60.0],
        }
    }
}

/// Where a sample is seen from.
#[derive(Clone, Debug)]
pub enum View {
    /// Through one of the world's Cameras, by path.
    Camera(String),
    /// A free camera.
    Free(Camera),
}

// The render Camera has no `PartialEq` of its own.
impl PartialEq for View {
    fn eq(&self, other: &View) -> bool {
        match (self, other) {
            (View::Camera(a), View::Camera(b)) => a == b,
            (View::Free(a), View::Free(b)) => {
                (a.position, a.look_at, a.fov_y_degrees) == (b.position, b.look_at, b.fov_y_degrees)
            }
            _ => false,
        }
    }
}

/// One sample's picks.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    /// From 0.
    pub index: u32,
    pub preset: Option<String>,
    pub clock_time: Option<f64>,
    pub date: Option<String>,
    pub view: View,
}

/// SplitMix64: a small, fast generator whose stream is fixed by its seed
/// on every machine (no dependency, no platform's own random numbers).
struct Random(u64);

impl Random {
    /// Sample `index` of a batch seeded `seed` gets a stream of its own, so
    /// changing the count doesn't change the samples before.
    fn for_sample(seed: u64, index: u32) -> Self {
        let mut random = Random(seed ^ u64::from(index).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        random.next();
        random
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// 0 to 1, not 1.
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            return None;
        }
        let at = ((self.unit() * items.len() as f64) as usize).min(items.len() - 1);
        items.get(at)
    }
}

/// Every sample's picks, with `cameras` the paths of the Cameras to look
/// through. An error when there's nothing to look from.
pub fn plan(config: &Config, cameras: &[String]) -> Result<Vec<Sample>, String> {
    if cameras.is_empty() && config.volume.is_none() {
        return Err(
            "the config names no cameras: give \"cameras\", a \"camera_tag\" some Cameras \
             have, or a \"volume\""
                .to_owned(),
        );
    }
    Ok((0..config.samples)
        .map(|index| {
            let mut random = Random::for_sample(config.seed, index);
            let preset = random.pick(&config.presets).cloned();
            let clock_time = config.clock_time.map(|[from, to]| random.between(from, to));
            let date = random.pick(&config.dates).cloned();
            // Half and half when there are both.
            let free = match (&config.volume, cameras.is_empty()) {
                (Some(volume), true) => Some(volume),
                (Some(volume), false) if random.unit() < 0.5 => Some(volume),
                _ => None,
            };
            let view = match free {
                Some(volume) => View::Free(free_camera(volume, &mut random)),
                None => View::Camera(random.pick(cameras).cloned().unwrap_or_default()),
            };
            Sample {
                index,
                preset,
                clock_time,
                date,
                view,
            }
        })
        .collect())
}

fn free_camera(volume: &Volume, random: &mut Random) -> Camera {
    let mut within = |low: f32, high: f32| random.between(f64::from(low), f64::from(high)) as f32;
    let position = Vec3::new(
        within(volume.min[0], volume.max[0]),
        within(volume.min[1], volume.max[1]),
        within(volume.min[2], volume.max[2]),
    );
    let jitter = volume.look_jitter;
    let look_at = Vec3::from(volume.look_at)
        + Vec3::new(
            within(-jitter, jitter),
            within(-jitter, jitter),
            within(-jitter, jitter),
        );
    let fov_y_degrees = within(volume.fov[0], volume.fov[1]);
    Camera {
        position,
        look_at,
        fov_y_degrees,
    }
}

/// The paths of the Cameras a config looks through: those it names, then
/// those with its tag, each once.
pub fn camera_paths(world: &World, config: &Config) -> Vec<String> {
    let mut paths = config.cameras.clone();
    if let Some(tag) = &config.camera_tag {
        for camera in world.all_below(world.root(), |class| class == ClassName::Camera) {
            let tagged = world
                .get(camera)
                .is_some_and(|instance| instance.tags().iter().any(|own| own == tag));
            // A Camera the config names already isn't listed twice.
            let named = config
                .cameras
                .iter()
                .any(|path| axcenity_anim::sequence::resolve_binding(world, path) == Some(camera));
            if let Some(path) = tagged.then(|| binding_path(world, camera)).flatten()
                && !named
                && !paths.contains(&path)
            {
                paths.push(path);
            }
        }
    }
    paths
}

/// Puts a sample's environment picks into `world`. Returns the preset's
/// error, if it couldn't be read.
pub fn dress(world: &mut World, assets: &Assets, sample: &Sample) -> Result<(), String> {
    if let Some(name) = &sample.preset {
        let preset = axcenity_anim::environment::find_preset(assets, name)?;
        axcenity_anim::environment::apply_preset(world, &preset, |_, _| false);
    }
    let lighting = world.lighting();
    if let Some(hours) = sample.clock_time {
        let _ = world.set_property(lighting, "ClockTime", Value::Number(hours));
    }
    if let Some(date) = &sample.date {
        let _ = world.set_property(lighting, "Date", Value::String(date.clone()));
    }
    Ok(())
}

/// What a sample's picks were, for its JSON.
pub fn sample_json(seed: u64, sample: &Sample) -> serde_json::Value {
    let view = match &sample.view {
        View::Camera(path) => serde_json::json!({ "camera": path }),
        View::Free(camera) => serde_json::json!({
            "position": camera.position.to_array(),
            "look_at": camera.look_at.to_array(),
            "fov_y_degrees": camera.fov_y_degrees,
        }),
    };
    serde_json::json!({
        "seed": seed,
        "index": sample.index,
        "preset": sample.preset,
        "clock_time": sample.clock_time,
        "date": sample.date,
        "view": view,
    })
}

/// The file stem of sample `index` (from 0): `sample_0001` for the first.
pub fn sample_stem(index: u32) -> String {
    format!("sample_{:04}", index + 1)
}

/// Renders the whole batch into `out`. Prints a line a sample; the number
/// of samples written.
pub fn run(project_folder: &Path, config: &Config, out: &Path) -> Result<u32, String> {
    let passes = Passes::parse(&config.passes)?;
    let quality = Quality::ALL
        .into_iter()
        .find(|quality| quality.label().eq_ignore_ascii_case(&config.quality))
        .ok_or_else(|| format!("\"quality\" can't be `{}`", config.quality))?;
    let project = axcenity_project::load(project_folder)
        .map_err(|err| format!("could not open {}: {err}", project_folder.display()))?;
    let assets = Assets::new(project_folder);
    let samples = plan(config, &camera_paths(&project.world, config))?;
    std::fs::create_dir_all(out)
        .map_err(|err| format!("could not make {}: {err}", out.display()))?;
    let (device, queue, adapter) = super::cli::device(config.ray_tracing)?;
    println!(
        "Rendering {} samples (seed {}) at {} × {} on {adapter}",
        samples.len(),
        config.seed,
        config.size[0],
        config.size[1]
    );
    let stylesheets: Vec<_> = project
        .stylesheets
        .iter()
        .map(|file| axcenity_ui::parse_stylesheet(&file.path, &file.source).0)
        .collect();
    let mut index = Vec::new();
    for sample in &samples {
        let stem = sample_stem(sample.index);
        let mut world = project.world.clone();
        dress(&mut world, &assets, sample)?;
        let mut sequence = SequenceFile::new(1.0 / f64::from(FPS));
        let camera = match &sample.view {
            View::Camera(path) => {
                sequence.camera_cuts.push(CameraCut {
                    id: "sample".to_owned(),
                    time: 0.0,
                    camera: path.clone(),
                    transition: Transition::Cut,
                });
                Camera {
                    position: Vec3::new(0.0, 12.0, 36.0),
                    look_at: Vec3::new(0.0, 4.0, 0.0),
                    fov_y_degrees: 50.0,
                }
            }
            View::Free(camera) => *camera,
        };
        // A hidden folder of its own, emptied into `out` after.
        let scratch = out.join(format!(".{stem}"));
        let settings = MovieSettings {
            range: Some((0.0, 1.0 / f64::from(FPS))),
            resolution: Resolution::Custom,
            custom: (config.size[0], config.size[1]),
            fps: FPS,
            quality,
            ray_tracing: config.ray_tracing,
            warm_up: config.warm_up,
            letterbox: false,
            game_ui: false,
            format: Format::Png,
            output: scratch.clone(),
            passes,
            ..MovieSettings::default()
        };
        let source = MovieSource {
            world,
            sequence,
            assets: assets.clone(),
            stylesheets: stylesheets.clone(),
            camera,
        };
        let mut job = MovieJob::start(&device, &queue, source, &settings, None)?;
        loop {
            match job.step()? {
                Progress::Loading => std::thread::sleep(Duration::from_millis(5)),
                Progress::Finished(_) => break,
                _ => {}
            }
        }
        gather(&scratch, out, &stem, &sample_json(config.seed, sample))?;
        println!("{stem}: {:?}", sample.view);
        index.push(serde_json::json!({ "stem": stem, "sample": sample_json(config.seed, sample) }));
    }
    let dataset = serde_json::json!({
        "seed": config.seed,
        "samples": index,
        "passes": config.passes,
        "size": config.size,
    });
    let text = serde_json::to_string_pretty(&dataset).map_err(|err| err.to_string())?;
    std::fs::write(out.join("dataset.json"), text)
        .map_err(|err| format!("could not write dataset.json: {err}"))?;
    Ok(samples.len() as u32)
}

/// Moves a one-frame movie's files out of `scratch` into `out` under
/// `stem`, the sample's picks added to its JSON, and takes `scratch` away.
pub fn gather(
    scratch: &Path,
    out: &Path,
    stem: &str,
    picks: &serde_json::Value,
) -> Result<(), String> {
    let moved = |from: &Path, to: PathBuf| {
        std::fs::rename(from, &to).map_err(|err| {
            format!(
                "could not move {} to {}: {err}",
                from.display(),
                to.display()
            )
        })
    };
    let entries = std::fs::read_dir(scratch)
        .map_err(|err| format!("could not read {}: {err}", scratch.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(pass) = name.strip_prefix("frame_0001") {
            if pass == ".json" {
                let text = std::fs::read_to_string(&path).map_err(|err| err.to_string())?;
                let mut json: serde_json::Value =
                    serde_json::from_str(&text).map_err(|err| err.to_string())?;
                json["sample"] = picks.clone();
                let text = serde_json::to_string_pretty(&json).map_err(|err| err.to_string())?;
                std::fs::write(out.join(format!("{stem}.json")), text)
                    .map_err(|err| format!("could not write {stem}.json: {err}"))?;
            } else {
                // `_depth.png`, `_normals.exr`, ...
                moved(&path, out.join(format!("{stem}{pass}")))?;
            }
        } else if name.ends_with(".png") {
            // The picture itself, `.sample_0001_0001.png`.
            moved(&path, out.join(format!("{stem}.png")))?;
        }
    }
    let _ = std::fs::remove_dir_all(scratch);
    Ok(())
}

/// What the command line asked for.
#[derive(Debug, PartialEq)]
pub struct Options {
    pub project: PathBuf,
    pub config: Config,
    pub out: PathBuf,
}

/// Reads `--synthetic`'s arguments (after the flag) and the config file.
pub fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Options, String> {
    let project = PathBuf::from(args.next().ok_or("the project folder is missing")?);
    let mut config_path = None;
    let mut out = None;
    while let Some(flag) = args.next() {
        let flag = flag.to_string_lossy().into_owned();
        let value = args.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--config" => config_path = Some(PathBuf::from(value)),
            "--out" => out = Some(PathBuf::from(value)),
            _ => return Err(format!("unknown option {flag}")),
        }
    }
    let config_path = config_path.ok_or("--config is missing")?;
    let text = std::fs::read_to_string(&config_path)
        .map_err(|err| format!("could not read {}: {err}", config_path.display()))?;
    let config = parse_config(&text)?;
    let out = out.unwrap_or_else(|| project.join(&config.out));
    Ok(Options {
        project,
        config,
        out,
    })
}

/// A config file's text; a wrong field is an error naming it.
pub fn parse_config(text: &str) -> Result<Config, String> {
    serde_json::from_str(text).map_err(|err| format!("the config can't be read: {err}"))
}

/// Runs `--synthetic` with the arguments after the flag; false if the
/// batch wasn't made.
pub fn run_from_command_line(args: impl Iterator<Item = OsString>) -> bool {
    let options = match parse(args) {
        Ok(options) => options,
        Err(why) => {
            eprintln!("axcenity-editor {FLAG}: {why}\n{USAGE}");
            return false;
        }
    };
    match run(&options.project, &options.config, &options.out) {
        Ok(count) => {
            println!("Wrote {count} samples to {}", options.out.display());
            true
        }
        Err(why) => {
            eprintln!("axcenity-editor {FLAG}: {why}");
            false
        }
    }
}

#[cfg(test)]
#[path = "synthetic_tests.rs"]
mod tests;
