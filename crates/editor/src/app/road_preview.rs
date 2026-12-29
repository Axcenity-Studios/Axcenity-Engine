//! The Roads panel's 3D picture of the next road (Paul 2026-12-25): a short,
//! gently bending stretch of it, made with the options the panel shows
//! now, in a view of its own that can be dragged round. It's made again a
//! moment after an option changes (not at every step of a slider), and the
//! view keeps its angle.
//!
//! The stretch is laid by the same generator as a road in the scene, in a
//! world of its own, so what it shows is what will be drawn. Its built-in
//! materials are written into a folder of the preview's own
//! (`.axcenity/road-preview` in the project), so looking at a kind adds
//! nothing to the project.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_editor_tools::object_viewer::ObjectViewer;
use axcenity_locale::tr;
use axcenity_procedural::Generators;
use axcenity_render::TextureRenderer;
use eframe::egui;
use eframe::egui_wgpu::RenderState;

use super::project_materials;
use super::road_panel::RoadOptions;
use crate::theme;

/// How long after the last change the picture is made again.
const SETTLE: Duration = Duration::from_millis(250);

/// The picture's height for each point of its width, and its least and
/// most height, points.
const HEIGHT_PER_WIDTH: f32 = 0.55;
const LEAST_HEIGHT: f32 = 120.0;
const MOST_HEIGHT: f32 = 200.0;

/// The preview's own folder in a project.
const FOLDER: &str = ".axcenity/road-preview";

/// The picture (see the module docs).
pub(crate) struct RoadPreview {
    viewer: ObjectViewer,
    /// Its own world: a Spline holding the road's points and TerrainPath.
    world: World,
    spline: Option<InstanceId>,
    path: Option<InstanceId>,
    generators: Generators,
    /// The folder its materials are written into, and its assets there.
    folder: Option<PathBuf>,
    assets: Assets,
    /// The material files already looked for there.
    written: HashSet<String>,
    /// The options it shows, and when they last differed from the panel's.
    shown: Option<RoadOptions>,
    changed: Option<Instant>,
    renderer: Option<Receiver<TextureRenderer>>,
    has_renderer: bool,
}

impl Default for RoadPreview {
    fn default() -> Self {
        Self {
            viewer: ObjectViewer::default(),
            world: World::new(),
            spline: None,
            path: None,
            generators: Generators::default(),
            folder: None,
            assets: Assets::new(Path::new("no project")),
            written: HashSet::new(),
            shown: None,
            changed: None,
            renderer: None,
            has_renderer: false,
        }
    }
}

/// How long the stretch is for a road `overall` wide (both sidewalks and
/// verges): long enough to see it bend and to have a streetlight or two.
fn stretch_length(overall: f32) -> f32 {
    (overall * 4.0).clamp(60.0, 140.0)
}

/// The stretch's points: an arc, `length` long, bowing a little.
fn stretch_points(length: f32) -> [Vector3; 3] {
    let half = length / 2.0;
    [
        Vector3::new(-half, 0.0, 0.0),
        Vector3::new(0.0, 0.0, length * 0.12),
        Vector3::new(half, 0.0, 0.0),
    ]
}

impl RoadPreview {
    /// Lays the stretch with `options`, in the world it keeps, so the
    /// generator forgets the pieces it made last time.
    fn lay(&mut self, options: &RoadOptions) -> Vec<String> {
        let spline = match self.spline {
            Some(spline) => spline,
            None => {
                let workspace = self.world.workspace();
                let spline = self.world.create(ClassName::Spline).expect("not a service");
                let _ = self.world.set_name(spline, "Road");
                let _ = self.world.set_parent(spline, Some(workspace));
                for _ in 0..3 {
                    let point = self
                        .world
                        .create(ClassName::SplinePoint)
                        .expect("not a service");
                    let _ = self.world.set_parent(point, Some(spline));
                }
                let path = self
                    .world
                    .create(ClassName::TerrainPath)
                    .expect("not a service");
                let _ = self.world.set_parent(path, Some(spline));
                self.spline = Some(spline);
                self.path = Some(path);
                spline
            }
        };
        let points: Vec<InstanceId> = self
            .world
            .get(spline)
            .map(|spline| spline.children().to_vec())
            .unwrap_or_default()
            .into_iter()
            .filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|instance| instance.class() == ClassName::SplinePoint)
            })
            .collect();
        let at = stretch_points(stretch_length(options.overall_width()));
        for (&point, at) in points.iter().zip(at) {
            let _ = self
                .world
                .set_property(point, "Position", Value::Vector3(at));
        }
        if let Some(path) = self.path {
            for (name, value) in options.properties() {
                let _ = self.world.set_property(path, name, value);
            }
            // As the editor sets it on a road it draws (`set_up_path`).
            let variant = super::roads::surface_material(options.surface).unwrap_or_default();
            let _ = self.world.set_property(
                path,
                "SurfaceMaterialVariant",
                Value::String(variant.to_owned()),
            );
        }
        self.generators.update(&mut self.world, &self.assets)
    }

    /// Writes into its folder each built-in material the stretch's pieces
    /// name that isn't there yet.
    fn write_materials(&mut self) {
        let Some(folder) = self.folder.clone() else {
            return;
        };
        let Some(spline) = self.spline else {
            return;
        };
        let files: Vec<String> = self
            .world
            .descendants(spline)
            .into_iter()
            .filter_map(|id| {
                self.world
                    .get(id)?
                    .property("MaterialVariant")
                    .and_then(Value::as_str)
                    .filter(|file| !file.is_empty())
                    .map(str::to_owned)
            })
            .collect();
        for file in files {
            if !self.written.insert(file.clone()) || folder.join(&file).exists() {
                continue;
            }
            if let Some(Ok(paths)) = project_materials::write_built_in(&folder, &file) {
                for path in &paths {
                    self.assets.forget(path);
                }
            }
        }
    }

    /// Makes the stretch again with `options` and shows it, keeping the
    /// view's angle.
    fn make(&mut self, options: &RoadOptions) {
        let problems = self.lay(options);
        for problem in problems {
            log::debug!("road preview: {problem}");
        }
        self.write_materials();
        if let Some(spline) = self.spline {
            self.viewer.show_instance_again(&self.world, spline);
        }
        self.shown = Some(options.clone());
        self.changed = None;
    }

    /// Uses `project` (its folder, or none) for its materials, starting
    /// afresh when it's another one.
    fn use_project(&mut self, ctx: &egui::Context, project: Option<&Path>) {
        let folder = project.map(|project| project.join(FOLDER));
        if folder == self.folder && self.shown.is_some() {
            return;
        }
        let root = folder
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("axcenity-road-preview"));
        if std::fs::create_dir_all(&root).is_err() {
            log::debug!("road preview: couldn't make {}", root.display());
        }
        self.assets = Assets::new(&root);
        let ctx = ctx.clone();
        self.assets
            .load_textures_in_background(move || ctx.request_repaint());
        self.folder = Some(root);
        self.written.clear();
        self.shown = None;
        self.world = World::new();
        self.spline = None;
        self.path = None;
        self.generators = Generators::default();
    }

    /// The picture of a road with `options`, the panel's width, in
    /// `project`: made the first time it's drawn and again a moment after
    /// the options change. Dragging turns it round; a double-click shows
    /// all of it.
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
        options: &RoadOptions,
        project: Option<&Path>,
    ) {
        // To the panel's visible edge, as its full-width rows are (inside its
        // scroll area there's more room than shows).
        let width = ui
            .available_width()
            .min(ui.clip_rect().right() - 2.0 - ui.cursor().left())
            .max(1.0);
        let size = egui::vec2(
            width,
            (width * HEIGHT_PER_WIDTH).clamp(LEAST_HEIGHT, MOST_HEIGHT),
        );
        let Some(render_state) = render_state else {
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
            return;
        };
        let ctx = ui.ctx().clone();
        self.make_renderer(&ctx, render_state);
        self.use_project(&ctx, project);
        if self.shown.as_ref() != Some(options) {
            let since = *self.changed.get_or_insert_with(Instant::now);
            if self.shown.is_none() || since.elapsed() >= SETTLE {
                self.make(options);
            } else {
                ctx.request_repaint_after(SETTLE.saturating_sub(since.elapsed()));
            }
        }
        if !self.has_renderer || self.viewer.is_empty() {
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
            let spinner = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(24.0));
            ui.put(spinner, egui::Spinner::new());
            return;
        }
        // The view only looks (the panel's wheel scrolls the panel); a
        // drag over it turns it.
        let view = self
            .viewer
            .view(ui, Some(render_state), &self.assets, size, false);
        let response = ui.interact(
            view.rect,
            ui.id().with("road preview"),
            egui::Sense::click_and_drag(),
        );
        if response.dragged_by(egui::PointerButton::Primary) {
            self.viewer.orbit(response.drag_delta());
        }
        if response.double_clicked() {
            self.viewer.frame();
        }
        if response.hovered() {
            ui.painter_at(view.rect).text(
                view.rect.left_bottom() + egui::vec2(8.0, -6.0),
                egui::Align2::LEFT_BOTTOM,
                tr("Drag to turn it round. Double-click to see all of it."),
                egui::FontId::proportional(theme::type_scale::SMALL),
                ui.visuals().weak_text_color(),
            );
        }
        response.on_hover_cursor(egui::CursorIcon::Grab);
    }

    /// Starts making its renderer on a thread the first time, and takes it
    /// once it's made.
    fn make_renderer(&mut self, ctx: &egui::Context, render_state: &RenderState) {
        if self.renderer.is_none() && !self.has_renderer {
            let (send, receive) = mpsc::channel();
            let (device, queue) = (render_state.device.clone(), render_state.queue.clone());
            let ctx = ctx.clone();
            let started = std::thread::Builder::new()
                .name("road preview renderer".to_owned())
                .spawn(move || {
                    let _ = send.send(TextureRenderer::new(&device, &queue, 256, 256));
                    ctx.request_repaint();
                });
            if started.is_ok() {
                self.renderer = Some(receive);
            }
        }
        if let Some(receive) = &self.renderer
            && let Ok(renderer) = receive.try_recv()
        {
            self.viewer.adopt(renderer, render_state);
            self.has_renderer = true;
            self.renderer = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use axcenity_procedural::PathPreset;

    use super::*;

    /// A preview laid in a folder of its own under the system's temporary
    /// one (never in a sample project).
    fn preview(name: &str) -> (RoadPreview, PathBuf) {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-road-preview-test-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut preview = RoadPreview {
            folder: Some(folder.clone()),
            assets: Assets::new(&folder),
            ..RoadPreview::default()
        };
        preview.written.clear();
        (preview, folder)
    }

    fn pieces(preview: &RoadPreview) -> Vec<String> {
        let path = preview.path.unwrap();
        preview
            .world
            .get(path)
            .unwrap()
            .children()
            .iter()
            .map(|&id| preview.world.get(id).unwrap().name().to_owned())
            .collect()
    }

    #[test]
    fn the_picture_is_the_next_road_made_again_as_its_options_change() {
        let (mut preview, folder) = preview("options");
        let street = RoadOptions::of(PathPreset::Street);
        let started = Instant::now();
        preview.make(&street);
        eprintln!("a street's picture took {:?}", started.elapsed());
        let made = pieces(&preview);
        for name in ["Surface", "Curbs", "Sidewalks"] {
            assert!(made.iter().any(|n| n == name), "{name} in {made:?}");
        }
        assert!(!preview.viewer.is_empty());
        // Its materials are in the preview's own folder.
        let asphalt = preview
            .world
            .descendants(preview.spline.unwrap())
            .into_iter()
            .filter_map(|id| {
                preview
                    .world
                    .get(id)?
                    .property("MaterialVariant")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .find(|file| file.contains("Asphalt"))
            .expect("the street's asphalt names its material");
        assert!(folder.join(&asphalt).is_file(), "{asphalt}");
        // Without curbs or sidewalks, they go.
        let mut plain = street.clone();
        plain.curbs = false;
        plain.sidewalk = 0.0;
        preview.make(&plain);
        let made = pieces(&preview);
        assert!(made.iter().any(|n| n == "Surface"), "{made:?}");
        assert!(
            !made.iter().any(|n| n == "Curbs" || n == "Sidewalks"),
            "{made:?}"
        );
        // Another kind: a trail shows too, with no terrain under it.
        preview.make(&RoadOptions::of(PathPreset::Trail));
        assert!(!pieces(&preview).is_empty());
        assert!(!preview.viewer.is_empty());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_stretch_is_long_enough_to_bend_and_no_longer_than_it_needs() {
        assert_eq!(stretch_length(8.0), 60.0);
        assert_eq!(stretch_length(30.0), 120.0);
        assert_eq!(stretch_length(80.0), 140.0);
        let [a, b, c] = stretch_points(100.0);
        assert_eq!(c.x - a.x, 100.0);
        assert!(b.z > 0.0 && a.z == 0.0 && c.z == 0.0);
    }
}
