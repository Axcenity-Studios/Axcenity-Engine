//! Pictures of 3D assets for the Assets panel's tiles: each model, prefab,
//! built-in prop and model folder drawn as it looks, not as an icon.
//!
//! A picture is drawn offscreen by the scene renderer on a thread of its
//! own, on the editor's GPU, one at a time, so the panel never waits: a
//! tile shows its icon until its picture is there. Only tiles on screen
//! ask, the newest first, and one scrolled away before its turn is
//! dropped from the queue. Each asset is read with assets of its own (its
//! source's folder), made fresh every few pictures so the models read for
//! them don't pile up in memory. The thread ends when it has had nothing
//! to do for a while, and its renderer with it.
//!
//! Pictures are cached as PNGs in the project's `.axcenity/previews/`
//! (per computer, never in Git or a built game), named by a hash of the
//! file's folder, path, size and time it was changed, the picture's
//! version and the engine's, so a changed file is drawn again and a
//! reopened project shows its pictures at once.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Value};
use axcenity_editor_tools::object_viewer::{DrawnBox, DrawnFit, ObjectViewer};
use axcenity_locale::tr;
use axcenity_render::{TextureRenderer, wgpu};
use eframe::egui;

use super::AssetKind;
use super::look::{self, Found};
use crate::props::PROPS;

/// The picture's side in pixels: a large tile's picture on a
/// high-density display.
pub const PICTURE_PIXELS: u32 = 192;
/// Where the pictures are cached, in the project's folder.
pub const PREVIEWS_FOLDER: &str = ".axcenity/previews";
/// Bump to draw every picture again (the framing or lighting changed).
const PICTURE_VERSION: u32 = 4;
/// How far (out of 255, in any channel) a pixel must be from the empty
/// backdrop's to count as drawn, when the picture is fitted to what's
/// drawn (`drawn_bounds`).
const DRAWN_BY: u8 = 18;
/// At most this many steps in on what's drawn (`DrawnFit`).
const FIT_STEPS: usize = 3;
/// The thread stops after this long with nothing to draw.
const IDLE: Duration = Duration::from_secs(20);
/// A queued picture not asked for again in this long (its tile scrolled
/// away) is dropped from the queue.
const WANTED_FOR: Duration = Duration::from_secs(2);
/// The thread's assets are made again after this many pictures.
const FRESH_ASSETS_EVERY: usize = 12;

/// The GPU the editor draws with.
#[derive(Clone)]
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// Which picture: the asset's source folder (empty for a built-in prop)
/// and its path there (a prop's name).
pub type Key = (PathBuf, String);

#[derive(Clone)]
struct Job {
    key: Key,
    kind: AssetKind,
}

#[derive(Default)]
struct Queue {
    /// Newest last: the thread takes from the end.
    jobs: Vec<Job>,
    running: bool,
}

type Shared = Arc<(Mutex<Queue>, Condvar)>;
/// A picture, and where the first view showed what it's of
/// (`ObjectViewer::set_drawn_fit`), when it moved in on it.
type Picture = (egui::ColorImage, Option<DrawnFit>);
/// A finished job: its picture, or why it couldn't be drawn.
type Done = (Key, Result<Picture, String>);

#[derive(Default)]
pub struct Pictures {
    cache: Option<PathBuf>,
    /// Finished: the picture, or why there's none (the tile shows its
    /// icon with a warning, so a broken model doesn't look like one still
    /// on its way).
    done: HashMap<Key, Result<(egui::TextureHandle, Option<DrawnFit>), String>>,
    /// Queued or being drawn, with when a tile last asked.
    asked: HashMap<Key, Instant>,
    shared: Shared,
    channel: Option<(Sender<Done>, Receiver<Done>)>,
}

impl Pictures {
    /// Forgets every picture, for a newly opened (or closed) project,
    /// whose folder keeps the cache.
    pub fn open(&mut self, folder: Option<&Path>) {
        self.cache = folder.map(|folder| folder.join(PREVIEWS_FOLDER));
        self.done.clear();
        self.asked.clear();
        if let Ok(mut queue) = self.shared.0.lock() {
            queue.jobs.clear();
        }
    }

    /// Drops the picture of `path` (in any source), so it's drawn again,
    /// after the file changed.
    pub fn forget(&mut self, path: &str) {
        self.done.retain(|(_, shown), _| shown != path);
    }

    /// Turns finished pictures into textures and drops queued ones no
    /// tile asked for lately. Call once a frame.
    pub fn poll(&mut self, ctx: &egui::Context) {
        if let Some((_, results)) = &self.channel {
            for (key, image) in results.try_iter() {
                self.asked.remove(&key);
                let handle = image.map(|(image, fit)| {
                    let texture = ctx.load_texture(
                        format!("asset picture {}", key.1),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    (texture, fit)
                });
                self.done.insert(key, handle);
            }
        }
        let now = Instant::now();
        let stale: HashSet<Key> = self
            .asked
            .iter()
            .filter(|(_, at)| now.duration_since(**at) > WANTED_FOR)
            .map(|(key, _)| key.clone())
            .collect();
        if stale.is_empty() {
            return;
        }
        if let Ok(mut queue) = self.shared.0.lock() {
            queue.jobs.retain(|job| !stale.contains(&job.key));
        }
        for key in &stale {
            self.asked.remove(key);
        }
    }

    /// Where the first view showed the asset at `path` in `root`, once its
    /// picture is drawn and came in on what's drawn: the live views start
    /// from it, so a grass clump fills them as it fills its tile.
    pub fn fit(&self, root: &Path, path: &str) -> Option<DrawnFit> {
        let key = (root.to_owned(), path.to_owned());
        self.done.get(&key)?.as_ref().ok()?.1.clone()
    }

    /// Why the asset at `path` in `root` has no picture, once its turn
    /// came and it couldn't be drawn (a model that doesn't load).
    pub fn failed(&self, root: &Path, path: &str) -> Option<&str> {
        let key = (root.to_owned(), path.to_owned());
        self.done.get(&key)?.as_ref().err().map(String::as_str)
    }

    /// The picture of the asset of `kind` at `path` in `root`, asking for
    /// it the first time (and again while its tile is on screen). `None`
    /// until it's there, with no GPU, or if it can't be drawn.
    pub fn get(
        &mut self,
        ctx: &egui::Context,
        gpu: Option<&Gpu>,
        root: &Path,
        path: &str,
        kind: AssetKind,
    ) -> Option<egui::TextureHandle> {
        let key = (root.to_owned(), path.to_owned());
        if let Some(done) = self.done.get(&key) {
            return done.as_ref().ok().map(|(texture, _)| texture.clone());
        }
        if let Some(at) = self.asked.get_mut(&key) {
            *at = Instant::now();
            return None;
        }
        let gpu = gpu?;
        let cache = self.cache.clone()?;
        let (done, _) = self.channel.get_or_insert_with(mpsc::channel);
        let done = done.clone();
        let (lock, wake) = &*self.shared;
        let Ok(mut queue) = lock.lock() else {
            return None;
        };
        queue.jobs.push(Job {
            key: key.clone(),
            kind,
        });
        if !queue.running {
            let shared = Arc::clone(&self.shared);
            let (gpu, ctx) = (gpu.clone(), ctx.clone());
            let started = std::thread::Builder::new()
                .name("asset pictures".to_owned())
                .spawn(move || draw_pictures(&shared, &gpu, &cache, &done, &ctx));
            queue.running = started.is_ok();
        }
        wake.notify_one();
        drop(queue);
        self.asked.insert(key, Instant::now());
        None
    }
}

/// The thread: takes the newest job, reads its cached picture or draws
/// and caches it, until it has had nothing to do for [`IDLE`].
fn draw_pictures(
    shared: &Shared,
    gpu: &Gpu,
    cache: &Path,
    done: &Sender<Done>,
    ctx: &egui::Context,
) {
    let (lock, wake) = &**shared;
    let mut painter: Option<Painter> = None;
    loop {
        let job = {
            let Ok(mut queue) = lock.lock() else {
                return;
            };
            if queue.jobs.is_empty() {
                let Ok((waited, _)) =
                    wake.wait_timeout_while(queue, IDLE, |queue| queue.jobs.is_empty())
                else {
                    return;
                };
                queue = waited;
                if queue.jobs.is_empty() {
                    queue.running = false;
                    return;
                }
            }
            queue.jobs.pop()
        };
        let Some(job) = job else {
            continue;
        };
        let file = cache_file(cache, &job.key);
        let image = match file.as_deref().and_then(read_picture) {
            Some(picture) => Ok(picture),
            None => {
                let painter = painter.get_or_insert_with(|| Painter::new(gpu));
                let pixels = painter.paint(&job);
                // Only pictures are cached: a model that failed is tried
                // again next time the project opens (its textures may be
                // back by then).
                if let (Ok((pixels, fit)), Some(file)) = (&pixels, &file) {
                    write_fit(file, fit.as_deref());
                    write_png(file, pixels);
                }
                pixels.map(|(pixels, fit)| {
                    let side = PICTURE_PIXELS as usize;
                    let image = egui::ColorImage::from_rgba_unmultiplied([side, side], &pixels);
                    (image, fit)
                })
            }
        };
        if done.send((job.key, image)).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

/// Where the picture of `key` is cached: `None` for a file that's gone.
fn cache_file(cache: &Path, (root, path): &Key) -> Option<PathBuf> {
    let what = if let Some(piece) = path.strip_prefix(look::STREET_PIECE) {
        // A street kit piece: what it's made of, so a piece made
        // differently in a newer engine is drawn again.
        let fixture = axcenity_procedural::street_kit::make(piece)?;
        // The cobra-head on its plate is framed at its foot.
        let foot = if piece == "StreetLightCobraHeadPlate" {
            ", at its foot"
        } else {
            ""
        };
        format!(
            "street piece, from the front{foot}\n{piece}\n{}",
            piece_summary(&fixture)
        )
    } else if let Some(name) = path.strip_prefix(look::VEHICLE) {
        // A built-in vehicle: its model files, so one made differently in
        // a newer engine is drawn again.
        let vehicle = axcenity_procedural::vehicles::make(name)?;
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for file in axcenity_procedural::vehicles::place::plain_files(&vehicle) {
            file.hash(&mut hasher);
        }
        format!("vehicle, from the front\n{name}\n{:x}", hasher.finish())
    } else if let Some(name) = path.strip_prefix(look::DEBRIS) {
        // A Rocks and wood kind: its recipe, as the picture makes it.
        let kind = axcenity_procedural::debris::Kind::ALL
            .into_iter()
            .find(|kind| kind.name() == name)?;
        let recipe = axcenity_procedural::debris::DebrisRecipe::new(
            kind,
            axcenity_procedural::debris::Environment::Forest,
        );
        format!(
            "debris, with its maps, bright\n{name}\n{}",
            recipe.to_json()
        )
    } else if path.starts_with(look::GARDEN) {
        // A built-in garden plant: its model's bytes (or a topiary's
        // recipe), so one baked or grown again is drawn again.
        let key = crate::app::garden_plant_key(path)?;
        format!("garden plant, bright\n{path}\n{key}")
    } else if root.as_os_str().is_empty() {
        // A built-in prop: its parts are the picture.
        let prop = PROPS.iter().find(|prop| prop.name == path)?;
        format!("prop\n{}\n{}", prop.name, prop.prefab)
    } else {
        // One object of a file (`file.glb#Object`) changes with its file.
        let relative = axcenity_assets::safe_path(super::objects::file_of(path))?;
        let meta = std::fs::metadata(root.join(relative)).ok()?;
        let changed = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_nanos());
        format!("{}\n{path}\n{}\n{changed}", root.display(), meta.len())
    };
    let keyed = format!("{PICTURE_VERSION}\n{}\n{what}", env!("CARGO_PKG_VERSION"));
    Some(cache.join(format!("{:016x}.png", fnv1a(keyed.as_bytes()))))
}

/// What a street kit piece is made of, in short: each part's name, look
/// and triangles (how many, and where their corners are on the whole), so
/// a piece built differently has another picture.
fn piece_summary(fixture: &axcenity_procedural::street_kit::Fixture) -> String {
    let mut summary = String::new();
    for part in &fixture.parts {
        let corners = part.body.positions.iter().fold([0.0_f64; 3], |sum, p| {
            [0, 1, 2].map(|axis| sum[axis] + f64::from(p[axis]))
        });
        summary.push_str(&format!(
            "{} {:?} {:?} {} {} {:?} {:?}\n",
            part.name,
            part.material,
            part.color,
            part.body.positions.len(),
            part.body.indices.len(),
            corners.map(|sum| (sum * 1000.0).round()),
            part.finish.as_ref().map(|finish| format!("{finish:?}")),
        ));
    }
    summary.push_str(&format!("{:?}", fixture.lights));
    summary
}

/// A 64-bit FNV-1a hash: stable across builds, unlike the standard
/// library's hasher, so the cache keeps its names.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// A cached picture and its fit (`write_fit`).
fn read_picture(file: &Path) -> Option<Picture> {
    let image = read_png(file)?;
    let fit = std::fs::read_to_string(file.with_extension("fit"))
        .ok()
        .map(|text| {
            text.lines()
                .filter_map(|line| {
                    let numbers: Vec<f32> = line
                        .split_whitespace()
                        .filter_map(|number| number.parse().ok())
                        .collect();
                    match numbers[..] {
                        [a, b, c, d] => Some(([a, b], [c, d])),
                        _ => None,
                    }
                })
                .collect::<DrawnFit>()
        })
        .filter(|fit| !fit.is_empty());
    Some((image, fit))
}

/// Keeps `fit` beside the picture cached as `file`, a step a line (or
/// removes an old one), written before the picture, so a picture read back
/// has its fit.
fn write_fit(file: &Path, fit: Option<&[DrawnBox]>) {
    let beside = file.with_extension("fit");
    match fit {
        Some(steps) => {
            if let Some(dir) = beside.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let text: String = steps
                .iter()
                .map(|([a, b], [c, d])| format!("{a} {b} {c} {d}\n"))
                .collect();
            let _ = std::fs::write(&beside, text);
        }
        None => {
            let _ = std::fs::remove_file(&beside);
        }
    }
}

/// Where `pixels` (a square picture, RGBA rows) differ from `backdrop` (the
/// same view with nothing in it): the top left and bottom right of what's
/// drawn, as shares of the picture's side. `None` if nothing is.
fn drawn_bounds(pixels: &[u8], backdrop: &[u8], side: usize) -> Option<DrawnBox> {
    let (mut low, mut high) = ([side, side], [0, 0]);
    for (index, (pixel, empty)) in pixels
        .chunks_exact(4)
        .zip(backdrop.chunks_exact(4))
        .enumerate()
    {
        let drawn = pixel[..3]
            .iter()
            .zip(&empty[..3])
            .any(|(a, b)| a.abs_diff(*b) > DRAWN_BY);
        if drawn {
            let (x, y) = (index % side, index / side);
            low = [low[0].min(x), low[1].min(y)];
            high = [high[0].max(x + 1), high[1].max(y + 1)];
        }
    }
    let share = |n: usize| n as f32 / side as f32;
    (high[0] > low[0]).then(|| {
        (
            [share(low[0]), share(low[1])],
            [share(high[0]), share(high[1])],
        )
    })
}

fn read_png(file: &Path) -> Option<egui::ColorImage> {
    let bytes = std::fs::read(file).ok()?;
    let image = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        image.as_raw(),
    ))
}

/// Writes the picture whole or not at all; a cache that can't be written
/// only means drawing it again next time.
fn write_png(file: &Path, pixels: &[u8]) {
    let Some(dir) = file.parent() else {
        return;
    };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, PICTURE_PIXELS, PICTURE_PIXELS);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let written = encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(pixels));
    if written.is_err() {
        return;
    }
    let partial = file.with_extension("png.partial");
    if std::fs::write(&partial, bytes).is_ok() {
        let _ = std::fs::rename(&partial, file);
    }
}

/// Draws pictures: a renderer the picture's size, and assets for each
/// source folder.
struct Painter {
    renderer: TextureRenderer,
    assets: HashMap<PathBuf, Assets>,
    drawn: usize,
    /// The first view with nothing in it, to tell what a picture draws.
    backdrop: Option<Vec<u8>>,
}

impl Painter {
    fn new(gpu: &Gpu) -> Self {
        Self {
            renderer: TextureRenderer::new(&gpu.device, &gpu.queue, PICTURE_PIXELS, PICTURE_PIXELS),
            assets: HashMap::new(),
            drawn: 0,
            backdrop: None,
        }
    }

    /// The picture of `job` (rows of RGBA) and its fit, or why it can't be
    /// drawn.
    fn paint(&mut self, job: &Job) -> Result<(Vec<u8>, Option<DrawnFit>), String> {
        self.drawn += 1;
        if self.drawn.is_multiple_of(FRESH_ASSETS_EVERY) {
            self.assets.clear();
        }
        let root = &job.key.0;
        let assets = self
            .assets
            .entry(root.clone())
            .or_insert_with(|| {
                if root.as_os_str().is_empty() {
                    Assets::new(Path::new("no project"))
                } else {
                    Assets::new(root)
                }
            })
            .clone();
        let subject = match look::subject(job.kind, &job.key.1, &assets, true) {
            Found::Ready(subject) => subject,
            // Its loader's own words say why (a texture it names is
            // missing), when it left any.
            Found::Failed(why) => return Err(assets.take_errors().pop().unwrap_or(why)),
            Found::Loading => return Err(tr("The model didn't load.").to_owned()),
        };
        self.paint_subject(&subject, &assets)
            .inspect_err(|why| log::warn!("could not draw a picture of {}: {why}", job.key.1))
    }

    /// The picture of `subject`, read with `assets`: drawn from the Object
    /// Viewer's first view, then, when it fills little of the picture (a
    /// box mostly empty, such as grass cards'), again from closer in on
    /// what was drawn.
    fn paint_subject(
        &mut self,
        subject: &look::Subject,
        assets: &Assets,
    ) -> Result<(Vec<u8>, Option<DrawnFit>), String> {
        let mut viewer = ObjectViewer::default();
        if !subject.show_in(&mut viewer) {
            return Err(tr("It has no part to look at.").to_owned());
        }
        viewer.set_floor(false);
        viewer.set_sky(false);
        if let Some(view) = subject.picture_view() {
            // Framed on the part that tells it apart, so not moved in on
            // what's drawn (that starts again from the whole box).
            match view.turn {
                Some((yaw, pitch)) => viewer.frame_box_from(view.low, view.high, yaw, pitch),
                None => viewer.frame_box(view.low, view.high),
            }
            return Ok((self.draw(&viewer.draw_list(assets))?, None));
        }
        // A prefab's models: read now, so the picture has them (a frame
        // draws nothing for a model on its way).
        for id in viewer.subject().descendants(viewer.subject().workspace()) {
            if let Some(instance) = viewer.subject().get(id)
                && instance.class() == ClassName::MeshPart
                && let Some(Value::String(mesh_id)) = instance.property("MeshId")
                && !mesh_id.is_empty()
            {
                let _ = assets.model_blocking(mesh_id);
            }
        }
        let list = viewer.draw_list(assets);
        let first = self.draw(&list)?;
        if self.backdrop.is_none() {
            let mut empty = list.clone();
            empty.items.clear();
            self.backdrop = Some(self.draw(&empty)?);
        }
        let side = PICTURE_PIXELS as usize;
        let backdrop = self.backdrop.clone().unwrap_or_default();
        let mut pixels = first;
        let mut fit = DrawnFit::new();
        // A step, then up to two more while what's drawn deeper than the
        // box's middle still comes out small (see `DrawnFit`).
        for _ in 0..FIT_STEPS {
            let Some(found) = drawn_bounds(&pixels, &backdrop, side) else {
                break;
            };
            let before = viewer.camera().position;
            fit.push(found);
            viewer.set_drawn_fit(Some(fit.clone()));
            if viewer.camera().position == before {
                // It fills the picture already.
                fit.pop();
                break;
            }
            pixels = self.draw(&viewer.draw_list(assets))?;
        }
        Ok((pixels, (!fit.is_empty()).then_some(fit)))
    }

    /// `list` drawn until its meshes and textures are on the GPU, then
    /// twice more so temporal anti-aliasing settles; its pixels.
    fn draw(&mut self, list: &axcenity_render::DrawList) -> Result<Vec<u8>, String> {
        let mut settled = 0;
        for _ in 0..30 {
            self.renderer
                .render(list)
                .map_err(|error| format!("{error:#}"))?;
            if self.renderer.pending_uploads() == 0 {
                settled += 1;
                if settled == 3 {
                    break;
                }
            }
        }
        self.renderer.take_shader_errors();
        Ok(self.renderer.read_pixels())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_file_has_a_new_picture_and_a_prop_its_own() {
        let folder = std::env::temp_dir().join(format!("asset-pictures-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("assets/models")).unwrap();
        let cache = folder.join(PREVIEWS_FOLDER);
        let key = (folder.clone(), "assets/models/a.glb".to_owned());
        assert_eq!(cache_file(&cache, &key), None, "no file, no picture");
        std::fs::write(folder.join("assets/models/a.glb"), b"one").unwrap();
        let first = cache_file(&cache, &key).unwrap();
        assert!(first.starts_with(&cache));
        assert_eq!(
            cache_file(&cache, &key),
            Some(first.clone()),
            "the same file"
        );
        std::fs::write(folder.join("assets/models/a.glb"), b"longer").unwrap();
        assert_ne!(cache_file(&cache, &key), Some(first), "changed");
        let tree = cache_file(&cache, &(PathBuf::new(), "Tree".to_owned())).unwrap();
        let crate_ = cache_file(&cache, &(PathBuf::new(), "Crate".to_owned())).unwrap();
        assert_ne!(tree, crate_);
        assert_eq!(
            cache_file(&cache, &(PathBuf::new(), "Nope".to_owned())),
            None
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn pictures_are_written_whole_and_read_back() {
        let folder = std::env::temp_dir().join(format!("asset-picture-png-{}", std::process::id()));
        let file = folder.join("x.png");
        let side = PICTURE_PIXELS as usize;
        let pixels: Vec<u8> = (0..side * side * 4).map(|i| (i % 251) as u8).collect();
        write_png(&file, &pixels);
        let image = read_png(&file).unwrap();
        assert_eq!(image.size, [side, side]);
        assert!(!file.with_extension("png.partial").exists());
        // Its fit is kept beside it, and goes when a picture has none.
        assert_eq!(read_picture(&file).unwrap().1, None);
        let steps = [([0.25, 0.5], [0.75, 1.0]), ([0.1, 0.1], [0.8, 0.9])];
        write_fit(&file, Some(&steps));
        assert_eq!(read_picture(&file).unwrap().1, Some(steps.to_vec()));
        write_fit(&file, None);
        assert_eq!(read_picture(&file).unwrap().1, None);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn what_differs_from_the_backdrop_is_what_was_drawn() {
        let side = 10;
        let backdrop = vec![40; side * side * 4];
        assert_eq!(drawn_bounds(&backdrop, &backdrop, side), None);
        let mut pixels = backdrop.clone();
        // A pixel a little off (noise, dithering) isn't drawn...
        pixels[0] = 40 + DRAWN_BY;
        // ...a blade from (3, 2) down to (5, 7) is.
        for (x, y) in [(3, 2), (4, 4), (5, 7)] {
            pixels[(y * side + x) * 4 + 1] = 200;
        }
        assert_eq!(
            drawn_bounds(&pixels, &backdrop, side),
            Some(([0.3, 0.2], [0.6, 0.8]))
        );
    }

    fn gpu() -> Option<Gpu> {
        let instance = axcenity_render::adapters::instance();
        let adapter =
            pollster::block_on(axcenity_render::adapters::adapter(&instance, None)).ok()?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).ok()?;
        Some(Gpu { device, queue })
    }

    /// How many of `pixels` (rows of RGBA) differ from the corner's: the
    /// asset, against the plain backdrop.
    fn drawn_pixels(pixels: &[u8]) -> usize {
        let corner = &pixels[..4];
        pixels
            .chunks(4)
            .filter(|pixel| pixel.iter().zip(corner).any(|(a, b)| a.abs_diff(*b) > 24))
            .count()
    }

    /// An object whose box is mostly empty (a small block beside a big
    /// invisible one, as a grass clump's blades are in its see-through
    /// cards) is drawn again from closer in, so it fills its picture, and
    /// the picture says where it was found, for the live views.
    #[test]
    fn a_sparse_object_is_drawn_again_closer_in_on_what_shows() {
        let Some(gpu) = gpu() else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let mut world = axcenity_core::World::new();
        let model = world.create(ClassName::Model).unwrap();
        let workspace = world.workspace();
        world.set_parent(model, Some(workspace)).unwrap();
        for (size, at, transparency) in [(1.0, 0.5, 0.0), (8.0, 4.0, 1.0)] {
            let part = world.create(ClassName::Part).unwrap();
            for (name, value) in [
                (
                    "Size",
                    Value::Vector3(axcenity_core::Vector3::new(size, size, size)),
                ),
                (
                    "Position",
                    Value::Vector3(axcenity_core::Vector3::new(0.0, at, 0.0)),
                ),
                ("Transparency", Value::Number(transparency)),
            ] {
                world.set_property(part, name, value).unwrap();
            }
            world.set_parent(part, Some(model)).unwrap();
        }
        let subject = look::Subject::Instances(Box::new(world), model);
        let assets = Assets::new(Path::new("no project"));
        let mut painter = Painter::new(&gpu);
        let (pixels, fit) = painter.paint_subject(&subject, &assets).unwrap();
        let fit = fit.expect("it came closer in");
        let (low, high) = fit[0];
        assert!(high[0] - low[0] < 0.5 && high[1] - low[1] < 0.5, "{fit:?}");
        // Drawn from closer, the block fills much of the picture.
        let side = PICTURE_PIXELS as usize;
        let backdrop = painter.backdrop.clone().unwrap();
        let (closer_low, closer_high) = drawn_bounds(&pixels, &backdrop, side).unwrap();
        let across = (closer_high[0] - closer_low[0]).max(closer_high[1] - closer_low[1]);
        assert!(across > 0.7, "fills {across} of the picture");
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) {
            write_png(&folder.join("asset-picture-sparse.png"), &pixels);
        }
    }

    /// A built-in prop, a model file and a prefab are each drawn as they
    /// look: something fills the middle of the picture, against a plain
    /// backdrop. With `AXCENITY_SNAPSHOTS` naming a folder, the pictures
    /// are saved there to look at.
    #[test]
    fn props_models_and_prefabs_are_drawn_as_they_look() {
        let Some(gpu) = gpu() else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects");
        let mut painter = Painter::new(&gpu);
        let snapshots = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from);
        let side = PICTURE_PIXELS as usize;
        for (name, root, path, kind) in [
            ("crate", PathBuf::new(), "Crate", AssetKind::Prop),
            ("tree-prop", PathBuf::new(), "Tree", AssetKind::Prop),
            (
                "rock",
                samples.join("roads"),
                "assets/models/rock.glb",
                AssetKind::Model,
            ),
            (
                "door",
                samples.join("object-scripts"),
                "assets/prefabs/Door.prefab.json",
                AssetKind::Prefab,
            ),
        ] {
            let job = Job {
                key: (root, path.to_owned()),
                kind,
            };
            let (pixels, _) = painter
                .paint(&job)
                .unwrap_or_else(|why| panic!("{name} drew: {why}"));
            assert_eq!(pixels.len(), side * side * 4);
            let drawn = drawn_pixels(&pixels);
            assert!(
                drawn > side * side / 20,
                "{name}: only {drawn} pixels show it"
            );
            let middle = (side / 2 * side + side / 2) * 4;
            assert_ne!(
                &pixels[middle..middle + 4],
                &pixels[..4],
                "{name} is in the middle"
            );
            if let Some(folder) = &snapshots {
                write_png(&folder.join(format!("asset-picture-{name}.png")), &pixels);
            }
        }
        let missing = Job {
            key: (samples.join("roads"), "assets/models/none.glb".to_owned()),
            kind: AssetKind::Model,
        };
        let why = painter
            .paint(&missing)
            .expect_err("a missing file draws nothing");
        assert!(!why.is_empty());
    }

    /// Asked for by a tile, a picture is drawn on the thread, cached in the
    /// project, and read from the cache the next time the project opens.
    #[test]
    fn a_picture_asked_for_arrives_and_is_cached() {
        let Some(gpu) = gpu() else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let folder =
            std::env::temp_dir().join(format!("asset-picture-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let ctx = egui::Context::default();
        let wait = |pictures: &mut Pictures| {
            let started = Instant::now();
            loop {
                pictures.poll(&ctx);
                if let Some(texture) =
                    pictures.get(&ctx, Some(&gpu), Path::new(""), "Crate", AssetKind::Prop)
                {
                    return texture;
                }
                assert!(started.elapsed() < Duration::from_secs(600), "it came");
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        let mut pictures = Pictures::default();
        pictures.open(Some(&folder));
        let texture = wait(&mut pictures);
        assert_eq!(texture.size(), [PICTURE_PIXELS as usize; 2]);
        // A model that can't be read says so, rather than waiting for ever
        // like one on its way, and leaves nothing in the cache.
        std::fs::create_dir_all(folder.join("assets/models")).unwrap();
        std::fs::write(folder.join("assets/models/broken.glb"), b"not a model").unwrap();
        let broken = "assets/models/broken.glb";
        let started = Instant::now();
        let why = loop {
            pictures.poll(&ctx);
            let picture = pictures.get(&ctx, Some(&gpu), &folder, broken, AssetKind::Model);
            assert!(picture.is_none());
            if let Some(why) = pictures.failed(&folder, broken) {
                break why.to_owned();
            }
            assert!(started.elapsed() < Duration::from_secs(600), "it failed");
            std::thread::sleep(Duration::from_millis(20));
        };
        assert!(!why.is_empty());
        let cached: Vec<_> = std::fs::read_dir(folder.join(PREVIEWS_FOLDER))
            .unwrap()
            .flatten()
            .filter(|file| file.path().extension().is_some_and(|it| it != "fit"))
            .collect();
        assert_eq!(cached.len(), 1, "one picture, written whole");
        // Opened again, it's read back (no GPU work needed, but a thread).
        let mut again = Pictures::default();
        again.open(Some(&folder));
        let _ = wait(&mut again);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn without_a_gpu_nothing_is_asked_for() {
        let ctx = egui::Context::default();
        let mut pictures = Pictures::default();
        pictures.open(Some(Path::new("/nowhere")));
        assert!(
            pictures
                .get(&ctx, None, Path::new(""), "Tree", AssetKind::Prop)
                .is_none()
        );
        assert!(pictures.asked.is_empty());
    }
}
