//! Pictures for the Floor Plan panel's Style menu: the building being
//! edited, drawn in each style before one is picked, so the menu shows
//! what a style does to this house rather than only its name. A plan with
//! no walls yet shows a small sample house instead.
//!
//! Each picture is made from a copy: the building's plans (with
//! everything their items made left out) go into a world of their own on
//! a lawn, the style is set on them as Style would, the generators make
//! their parts, and the game's draw list of that world is drawn offscreen
//! on a thread ([`StylePictures`]), one style a frame, so the editor never
//! waits. The pictures are made again when the building changes while the
//! menu is open.
//!
//! A style draws with the editor's own materials (roof coverings, wall
//! finishes, the architectural materials), which setting it writes into
//! the project. The pictures don't write anything, and don't use the
//! editor's own `Assets` (whose errors go to the Console): their own
//! [`PreviewAssets`] read the project's files and hold the editor's
//! materials the project hasn't got yet in memory. They're lit by plain
//! daylight, whatever the place's own lighting.

use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use axcenity_core::{ClassName, Color3, InstanceId, Material, Value, Vector2, Vector3, World};
use axcenity_procedural::floor_plan::{Plan, STYLES, Style};
use axcenity_render::glam::{Vec2, Vec3};
use axcenity_render::{Camera, DrawList, GraphicsSettings, TextureRenderer, wgpu};

use super::*;
use crate::widgets::Tip;

/// The pictures' size in pixels, drawn at half that in the menu.
pub(crate) const WIDTH: u32 = 400;
pub(crate) const HEIGHT: u32 = 250;

/// The GPU the editor draws with, kept for the pictures' renderer.
#[derive(Clone)]
pub(super) struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

pub(super) fn gpu_id() -> egui::Id {
    egui::Id::new("style pictures gpu")
}

/// Keeps the editor's GPU where the Style menu can find it. Called once a
/// frame.
pub(crate) fn keep_gpu(ctx: &egui::Context, render_state: Option<&eframe::egui_wgpu::RenderState>) {
    let Some(render_state) = render_state else {
        return;
    };
    if ctx.data(|d| d.get_temp::<Gpu>(gpu_id()).is_none()) {
        let gpu = Gpu {
            device: render_state.device.clone(),
            queue: render_state.queue.clone(),
        };
        ctx.data_mut(|d| d.insert_temp(gpu_id(), gpu));
    }
}

/// A style's picture: being drawn, drawn, or not drawable here.
#[derive(Clone)]
pub(crate) enum Picture {
    Waiting,
    Ready(egui::TextureHandle),
    Failed,
}

/// The pictures of one building, and the thread drawing the next.
pub(crate) struct StylePictures {
    /// Of the building they show ([`building_key`]).
    key: u64,
    pictures: Vec<Picture>,
    /// The style being drawn, and the [`key`](Self::key) of the building
    /// it shows.
    drawing: Option<(usize, u64)>,
    /// The thread drawing them, once started.
    painter: Option<Painter>,
    /// What they're drawn with, made once.
    assets: Option<PreviewAssets>,
}

/// What the pictures are drawn with: the project's files (its folder, if
/// there's one), and in memory the editor's own materials a style uses
/// that the project hasn't got yet.
pub(crate) struct PreviewAssets {
    assets: axcenity_assets::Assets,
    pub(super) folder: Option<PathBuf>,
    /// The material files already looked at.
    seen: HashSet<String>,
}

impl PreviewAssets {
    pub(crate) fn new(folder: Option<PathBuf>) -> PreviewAssets {
        // With no project, a folder that isn't there: nothing is read
        // from it, and the editor's materials still come from memory.
        let assets = axcenity_assets::Assets::new(
            folder
                .clone()
                .unwrap_or_else(|| std::env::temp_dir().join("axcenity-style-pictures-none")),
        );
        PreviewAssets {
            assets,
            folder,
            seen: HashSet::new(),
        }
    }

    /// Gives each material file `world` names that the project hasn't got
    /// but the editor brings (as a style sets it) from memory.
    fn bring(&mut self, world: &World) {
        for id in world.descendants_iter(world.root()) {
            let Some(instance) = world.get(id) else {
                continue;
            };
            for (_, value) in instance.properties() {
                let Value::String(path) = value else {
                    continue;
                };
                if !path.ends_with(".material.json") || !self.seen.insert(path.clone()) {
                    continue;
                }
                let on_disk = self
                    .folder
                    .as_ref()
                    .is_some_and(|folder| folder.join(path).exists());
                if on_disk {
                    continue;
                }
                let Some((material, file)) = built_in_materials::editor_material(path) else {
                    continue;
                };
                for (map, bytes) in [&material.color, &material.normal, &material.rough_ao_metal] {
                    match axcenity_assets::decode_texture(bytes, map) {
                        Ok(image) => self.assets.put_texture(map, image),
                        Err(error) => log::warn!("couldn't read {map}: {error}"),
                    }
                }
                self.assets.put_material_file(path, Some(file));
            }
        }
    }

    /// What the pictures read their files from.
    #[cfg(test)]
    pub(crate) fn assets(&self) -> &axcenity_assets::Assets {
        &self.assets
    }

    /// `world` (a [`styled_copy`]) made by a `Generators` of its own and
    /// drawn from `camera` in plain daylight, and what couldn't be loaded
    /// for it. The generators are kept until the list is built: their
    /// swept pieces (mouldings, gutters, fascia) are `:runtime/` models
    /// they own, so dropping them first left those pieces out and gave a
    /// "Could not load the model `:runtime/swept…`" error for each one.
    pub(crate) fn picture_list(
        &mut self,
        world: &mut World,
        camera: Camera,
    ) -> (DrawList, Vec<String>) {
        self.bring(world);
        let mut generators = axcenity_procedural::Generators::default();
        let _ = generators.update(world, &self.assets);
        // What the generators made can name files too.
        self.bring(world);
        let mut list = axcenity_scene::build_draw_list(world, &self.assets, camera);
        drop(generators);
        daylight(&mut list);
        (list, self.assets.take_errors())
    }
}

/// Plain daylight: a white sun over the camera's left shoulder, low
/// enough to reach under a porch, and a blue sky that lights the house
/// only a little, no fog, so every style's colours show as they are.
fn daylight(list: &mut DrawList) {
    list.time = 0.0;
    list.fog = Default::default();
    // A clear blue sky behind, but lighting the house only a little, so
    // its walls keep their own colours: the rest of its light is white.
    list.sky.top_color = [0.32, 0.54, 0.86];
    list.sky.horizon_color = [0.7, 0.8, 0.9];
    list.sky.ground_color = [0.34, 0.32, 0.29];
    let sky_light = list.sky.environment_intensity;
    list.sky.environment_intensity = sky_light * 0.35;
    list.ambient.color = [1.0, 1.0, 1.0];
    list.ambient.intensity += sky_light * 0.5;
    list.sky.image = None;
    list.sky.atmosphere = None;
    list.sky.daylight = 1.0;
    list.sky.stars = 0.0;
    list.sun.direction = Vec3::new(-0.5, 0.75, 1.0).normalize();
    list.sun.color = [1.0, 1.0, 1.0];
}

/// A thread with one offscreen renderer of its own, which draws each
/// draw list it's sent and sends back the pixels, so the renderer's
/// pipelines are built once, not for every picture.
pub(super) struct Painter {
    pub(super) lists: Sender<DrawList>,
    pub(super) pixels: Receiver<Result<Vec<u8>, String>>,
}

impl Painter {
    pub(super) fn start(gpu: Gpu, graphics: GraphicsSettings) -> Option<Painter> {
        let (lists, take) = mpsc::channel::<DrawList>();
        let (send, pixels) = mpsc::channel();
        std::thread::Builder::new()
            .name("style pictures".to_owned())
            .spawn(move || {
                let mut renderer = TextureRenderer::with_graphics(
                    &gpu.device,
                    &gpu.queue,
                    (WIDTH, HEIGHT),
                    graphics,
                );
                while let Ok(list) = take.recv() {
                    if send.send(draw(&mut renderer, &list)).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Painter { lists, pixels })
    }
}

type Shared = Arc<Mutex<StylePictures>>;

fn pictures_id() -> egui::Id {
    egui::Id::new("style pictures")
}

impl EditorApp {
    /// The Style menu's pictures of the building `plan` is part of, one a
    /// style, started or carried on this frame. Without a GPU (tests, a
    /// headless run) every picture is `Failed` and the menu shows names.
    fn style_pictures(&mut self, ctx: &egui::Context, root: InstanceId) -> Vec<Picture> {
        let shared: Shared = ctx.data_mut(|d| {
            d.get_temp_mut_or_insert_with(pictures_id(), || {
                Arc::new(Mutex::new(StylePictures {
                    key: 0,
                    pictures: Vec::new(),
                    drawing: None,
                    painter: None,
                    assets: None,
                }))
            })
            .clone()
        });
        let Ok(mut state) = shared.lock() else {
            return vec![Picture::Failed; STYLES.len()];
        };
        let key = building_key(&self.world, root);
        if state.key != key || state.pictures.len() != STYLES.len() {
            state.key = key;
            state.pictures = vec![Picture::Waiting; STYLES.len()];
        }
        let gpu: Option<Gpu> = ctx.data(|d| d.get_temp(gpu_id()));
        let Some(gpu) = gpu else {
            return vec![Picture::Failed; STYLES.len()];
        };
        if state.painter.is_none() {
            state.painter = Painter::start(gpu, self.graphics.without_ray_traced_effects());
        }
        let state = &mut *state;
        let Some(painter) = &state.painter else {
            return vec![Picture::Failed; STYLES.len()];
        };
        // A picture done? (One from before the building changed is let go.)
        if let Some((index, drawn_key)) = state.drawing {
            match painter.pixels.try_recv() {
                // Of the building as it was: it's drawn again.
                Ok(_) if drawn_key != state.key => state.drawing = None,
                Ok(Ok(pixels)) => {
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [WIDTH as usize, HEIGHT as usize],
                        &pixels,
                    );
                    let texture = ctx.load_texture(
                        format!("style picture {}", STYLES[index].name),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    state.pictures[index] = Picture::Ready(texture);
                    state.drawing = None;
                }
                Ok(Err(error)) => {
                    log::warn!("couldn't draw a style's picture: {error}");
                    state.pictures[index] = Picture::Failed;
                    state.drawing = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    state.pictures[index] = Picture::Failed;
                    state.drawing = None;
                }
            }
        }
        // The next one waiting.
        if state.drawing.is_none()
            && let Some(index) = state
                .pictures
                .iter()
                .position(|p| matches!(p, Picture::Waiting))
        {
            let folder = self.project.as_ref().map(|p| p.folder.clone());
            if state.assets.as_ref().is_none_or(|a| a.folder != folder) {
                state.assets = Some(PreviewAssets::new(folder));
            }
            let assets = state.assets.as_mut().expect("just made");
            match styled_copy(&self.world, root, &STYLES[index]) {
                Some((mut world, camera)) => {
                    let (list, errors) = assets.picture_list(&mut world, camera);
                    for error in errors {
                        log::warn!("style picture of {}: {error}", STYLES[index].name);
                    }
                    if painter.lists.send(list).is_ok() {
                        state.drawing = Some((index, state.key));
                    } else {
                        state.pictures[index] = Picture::Failed;
                    }
                }
                None => state.pictures[index] = Picture::Failed,
            }
        }
        if state.drawing.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        state.pictures.clone()
    }

    /// What the Style menu shows for the building `plan` is part of: its
    /// pictures (drawn only while the menu is open), the style it has and
    /// whether it has walls of its own yet. Read before the panel's rows,
    /// which borrow the plan tools.
    pub(super) fn style_menu_state(&mut self, ctx: &egui::Context, plan: InstanceId) -> StyleMenu {
        let root = root_of(&self.world, plan);
        let open = ctx
            .data(|d| d.get_temp::<u64>(menu_drawn_id()))
            .is_some_and(|frame| frame + 1 >= ctx.cumulative_frame_nr());
        let pictures = if open {
            self.style_pictures(ctx, root)
        } else {
            vec![Picture::Waiting; STYLES.len()]
        };
        StyleMenu {
            pictures,
            current: current_style(&self.world, root),
            has_walls: Plan::of(&self.world, root).is_some_and(|p| !p.walls.is_empty()),
        }
    }
}

/// What the Style menu shows ([`EditorApp::style_menu_state`]).
pub(crate) struct StyleMenu {
    pub(crate) pictures: Vec<Picture>,
    pub(crate) current: Option<usize>,
    pub(crate) has_walls: bool,
}

fn menu_drawn_id() -> egui::Id {
    egui::Id::new("style menu drawn")
}

/// The Style menu: a card for each style, with its picture of this
/// building, its name and what it does; the style the building has is
/// marked. Returns the style picked.
pub(crate) fn style_menu(ui: &mut egui::Ui, menu: &StyleMenu) -> Option<usize> {
    let frame = ui.ctx().cumulative_frame_nr();
    ui.data_mut(|d| d.insert_temp(menu_drawn_id(), frame));
    let colors = theme::palette(ui.ctx());
    let mut picked = None;
    ui.set_max_width(WIDTH as f32 + 8.0);
    ui.label(
        egui::RichText::new(if menu.has_walls {
            "Your building in each style. Pick one to dress every level; undo puts it back."
        } else {
            "A sample house in each style (draw walls to see your own). Pick one to dress every level; undo puts it back."
        })
        .small()
        .color(colors.text_weak),
    );
    ui.add_space(4.0);
    egui::Grid::new("style cards")
        .num_columns(2)
        .spacing(egui::vec2(8.0, 8.0))
        .show(ui, |ui| {
            for (index, style) in STYLES.iter().enumerate() {
                let picture = menu.pictures.get(index).unwrap_or(&Picture::Failed);
                if style_card(ui, style, picture, menu.current == Some(index)) {
                    picked = Some(index);
                }
                if index % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    picked
}

/// The ground floor's plan of the building `plan` is a level of.
pub(super) fn root_of(world: &World, plan: InstanceId) -> InstanceId {
    let mut plan = plan;
    while let Some(below) = world
        .get(plan)
        .and_then(|i| i.parent())
        .filter(|&p| world.get(p).map(|p| p.class()) == Some(ClassName::FloorPlan))
    {
        plan = below;
    }
    plan
}

/// One style's card: its picture, its name and, on the one the building
/// has, "In use". True when clicked.
fn style_card(ui: &mut egui::Ui, style: &Style, picture: &Picture, in_use: bool) -> bool {
    let colors = theme::palette(ui.ctx());
    let size = egui::vec2(WIDTH as f32 / 2.0, HEIGHT as f32 / 2.0);
    let (rect, response) =
        ui.allocate_exact_size(size + egui::vec2(0.0, 22.0), egui::Sense::click());
    let image_rect = egui::Rect::from_min_size(rect.min, size);
    let painter = ui.painter_at(rect);
    painter.rect_filled(image_rect, 4.0, colors.inset);
    match picture {
        Picture::Ready(texture) => {
            painter.image(
                texture.id(),
                image_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        Picture::Waiting => {
            painter.text(
                image_rect.center(),
                egui::Align2::CENTER_CENTER,
                "Drawing…",
                egui::FontId::proportional(theme::type_scale::SMALL),
                colors.text_weak,
            );
        }
        Picture::Failed => {
            painter.text(
                image_rect.center(),
                egui::Align2::CENTER_CENTER,
                style.name,
                egui::FontId::proportional(theme::type_scale::BODY),
                colors.text_secondary,
            );
        }
    }
    let ring = if in_use {
        egui::Stroke::new(2.0, colors.accent)
    } else if response.hovered() {
        egui::Stroke::new(1.5, colors.accent.gamma_multiply(0.6))
    } else {
        egui::Stroke::new(1.0, colors.border)
    };
    painter.rect_stroke(image_rect, 4.0, ring, egui::StrokeKind::Inside);
    let name_at = egui::pos2(rect.min.x + 2.0, image_rect.max.y + 11.0);
    painter.text(
        name_at,
        egui::Align2::LEFT_CENTER,
        style.name,
        egui::FontId::proportional(theme::type_scale::SMALL),
        if in_use {
            colors.accent_text
        } else {
            colors.text
        },
    );
    if in_use {
        painter.text(
            egui::pos2(rect.max.x - 2.0, name_at.y),
            egui::Align2::RIGHT_CENTER,
            "In use",
            egui::FontId::proportional(theme::type_scale::CAPTION),
            colors.accent_text,
        );
    }
    let response = if in_use {
        response.tip(format!("{} Your building has this style now.", style.tip))
    } else {
        response.tip(style.tip)
    };
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// What the pictures depend on: each plan item's state in the building
/// (not the parts they made, which change as they're made).
fn building_key(world: &World, root: InstanceId) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    root.hash(&mut hasher);
    for id in std::iter::once(root).chain(world.descendants(root)) {
        if let Some(instance) = world.get(id)
            && (instance.class() == ClassName::FloorPlan
                || axcenity_core::spline::is_generator(instance.class()))
        {
            id.hash(&mut hasher);
            instance.revision().hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// The style `root`'s building has: the one whose every setting it
/// already has, on every plan, roof, window and room.
/// What `style` sets on `id`, a piece of a building in `world`: its
/// settings for the piece, but a level above (a FloorPlan inside one)
/// stands on the walls below, so it gets no plinth or footing of its own,
/// which was a band of brick, stone or concrete round the house at each
/// upper floor (2026-12-29).
pub(crate) fn settings_in_building(
    world: &World,
    id: InstanceId,
    style: &Style,
) -> Vec<(&'static str, Value)> {
    let Some(instance) = world.get(id) else {
        return Vec::new();
    };
    let mut settings = style.settings_of(instance);
    let level = instance.class() == ClassName::FloorPlan
        && instance
            .parent()
            .and_then(|parent| world.get(parent))
            .is_some_and(|parent| parent.class() == ClassName::FloorPlan);
    if level {
        for (name, value) in &mut settings {
            match *name {
                "PlinthHeight" => *value = Value::Number(0.0),
                "Foundation" => *value = Value::Bool(false),
                _ => {}
            }
        }
    }
    settings
}

pub(crate) fn current_style(world: &World, root: InstanceId) -> Option<usize> {
    let ids: Vec<InstanceId> = std::iter::once(root)
        .chain(world.descendants(root))
        .collect();
    STYLES.iter().position(|style| {
        ids.iter().all(|&id| {
            world.get(id).is_none_or(|instance| {
                settings_in_building(world, id, style)
                    .iter()
                    .all(|(name, value)| instance.property(name) == Some(value))
            })
        })
    })
}

/// A world holding `root`'s building (or the sample house, if it has no
/// walls yet) in `style`, standing on a lawn, ready for the generators,
/// and a camera on it from the front left. `None` if `root` isn't a plan.
pub(crate) fn styled_copy(
    world: &World,
    root: InstanceId,
    style: &Style,
) -> Option<(World, Camera)> {
    let mut copy = World::new();
    let workspace = copy.workspace();
    let plan = Plan::of(world, root)?;
    let sample = plan.walls.is_empty();
    let building = if sample {
        sample_house(&mut copy)
    } else {
        let building = copy.copy_from(world, root).ok()?;
        copy.set_parent(building, Some(workspace)).ok()?;
        // What the items made: the generators make it again, in the style.
        let made: Vec<InstanceId> = copy
            .descendants(building)
            .into_iter()
            .filter(|&id| {
                copy.get(id)
                    .is_some_and(|i| axcenity_core::spline::is_generator(i.class()))
            })
            .flat_map(|id| axcenity_core::spline::made_children(&copy, id))
            .collect();
        for id in made {
            let _ = copy.destroy(id);
        }
        building
    };
    for id in std::iter::once(building).chain(copy.descendants(building)) {
        for (name, value) in settings_in_building(&copy, id, style) {
            let _ = copy.set_property(id, name, value);
        }
    }
    if sample {
        porch_in_style(&mut copy, building);
    }
    let read = Plan::of(&copy, building)?;
    let (low, high, top) = extent(&copy, building);
    // A lawn under it, a little below its floors.
    let ground = read.settings.origin.y - super::floor_plans::GROUND_LIFT;
    let middle = (low + high) / 2.0;
    let span = (high - low).max(Vec2::splat(8.0));
    let lawn = copy.create(ClassName::Part).ok()?;
    let _ = copy.set_name(lawn, "Lawn");
    for (name, value) in [
        (
            "Position",
            Value::Vector3(Vector3::new(middle.x, ground - 0.5, middle.y)),
        ),
        (
            "Size",
            // Far past the horizon, so its edge never shows.
            Value::Vector3(Vector3::new(4000.0, 1.0, 4000.0)),
        ),
        ("Anchored", Value::Bool(true)),
        ("CastShadow", Value::Bool(false)),
        ("Material", Value::Material(Material::Fabric)),
        ("Color", Value::Color3(Color3::new(0.36, 0.5, 0.26))),
    ] {
        let _ = copy.set_property(lawn, name, value);
    }
    let _ = copy.set_parent(lawn, Some(workspace));
    // From the front left, at about the eaves' height so the porch roof
    // hides none of the door, the house filling the picture:
    // its walls' box across, its walls and a roof's rise up.
    let roof = span.min_element() * 0.3;
    let high_point = top - ground + roof;
    let centre = Vec3::new(middle.x, ground + high_point * 0.33, middle.y);
    let fov = 35.0_f32;
    let tan = (fov.to_radians() / 2.0).tan();
    let aspect = WIDTH as f32 / HEIGHT as f32;
    let distance = (span.length() / 2.0 * 1.3 / (tan * aspect)).max(high_point * 0.82 / tan);
    let direction = Vec3::new(-0.35, 0.12, 1.0).normalize();
    Some((
        copy,
        Camera {
            position: centre + direction * distance,
            look_at: centre,
            fov_y_degrees: fov,
        },
    ))
}

/// The sample house's porch in the style: posts in its trim, and a flat
/// canopy on a flat-roofed house.
fn porch_in_style(world: &mut World, building: InstanceId) {
    let Some(plan) = Plan::of(world, building) else {
        return;
    };
    let flat = world
        .descendants(building)
        .into_iter()
        .filter_map(|id| world.get(id))
        .filter(|i| i.class() == ClassName::PlanRoof)
        .any(|roof| {
            matches!(roof.property("Shape"), Some(Value::EnumItem(shape)) if shape.item == "Flat")
        });
    let trim = plan.settings.trim_variant.clone().unwrap_or_default();
    for porch in plan.porches {
        let _ = world.set_property(
            porch.id,
            "PostColor",
            Value::Color3(plan.settings.trim_color),
        );
        let _ = world.set_property(porch.id, "PostMaterialVariant", Value::String(trim.clone()));
        if flat {
            let _ = world.set_property(porch.id, "RoofPitch", Value::Number(0.0));
        }
    }
}

/// The box round `root`'s walls on the ground (world X and Z), and the
/// top of its highest level's walls, roofs left out (they're over it).
fn extent(world: &World, root: InstanceId) -> (Vec2, Vec2, f32) {
    let mut low = Vec2::splat(f32::INFINITY);
    let mut high = Vec2::splat(f32::NEG_INFINITY);
    let mut top = f32::NEG_INFINITY;
    for id in std::iter::once(root).chain(world.descendants(root)) {
        let Some(plan) = Plan::of(world, id) else {
            continue;
        };
        for wall in &plan.walls {
            for point in [wall.start, wall.end] {
                let at = plan.to_world(point, 0.0);
                low = low.min(Vec2::new(at.x, at.z));
                high = high.max(Vec2::new(at.x, at.z));
            }
            top = top.max(plan.settings.origin.y + wall.height + wall.rise.max(0.0));
        }
    }
    if !low.x.is_finite() {
        return (Vec2::ZERO, Vec2::ZERO, 10.0);
    }
    // Room for a roof over the top level.
    (low, high, top + (high - low).min_element() * 0.3)
}

/// A small house to show the styles on before there are walls: 24 by 16
/// units, an inside wall, a front door under a small porch, four
/// windows, a gable roof, so a picture shows everything a style changes.
pub(crate) fn sample_house(world: &mut World) -> InstanceId {
    let workspace = world.workspace();
    let plan = world
        .create(ClassName::FloorPlan)
        .expect("FloorPlan is creatable");
    let _ = world.set_name(plan, "Sample House");
    let _ = world.set_property(
        plan,
        "Position",
        Value::Vector3(Vector3::new(0.0, super::floor_plans::GROUND_LIFT, 0.0)),
    );
    let _ = world.set_parent(plan, Some(workspace));
    let item = |world: &mut World, class: ClassName, properties: Vec<(&str, Value)>| {
        let id = world.create(class).expect("plan items are creatable");
        for (name, value) in properties {
            let _ = world.set_property(id, name, value);
        }
        let _ = world.set_parent(id, Some(plan));
        id
    };
    let v2 = |x: f32, y: f32| Value::Vector2(Vector2::new(x, y));
    let corners = [(0.0, 0.0), (24.0, 0.0), (24.0, 16.0), (0.0, 16.0)];
    let mut walls = Vec::new();
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        walls.push(item(
            world,
            ClassName::PlanWall,
            vec![("Start", v2(a.0, a.1)), ("End", v2(b.0, b.1))],
        ));
    }
    item(
        world,
        ClassName::PlanWall,
        vec![("Start", v2(14.0, 0.0)), ("End", v2(14.0, 16.0))],
    );
    let opening = |world: &mut World, wall: InstanceId, kind: &str, offset: f64| {
        item(
            world,
            ClassName::PlanOpening,
            vec![
                ("Wall", Value::Instance(Some(wall))),
                (
                    "Kind",
                    Value::EnumItem(axcenity_core::EnumItem {
                        enum_name: "PlanOpeningKind".to_owned(),
                        item: kind.to_owned(),
                    }),
                ),
                ("Offset", Value::Number(offset)),
            ],
        );
    };
    // The front is the wall along Y = 16, seen from the camera's side,
    // running from X = 24 to 0: the door in the left-hand room, nearest
    // the camera (clear of the inside wall at X = 14), with a window
    // beside it and one in the other room.
    opening(world, walls[2], "Door", 19.0);
    // A narrower window beside the door, clear of the porch's post.
    item(
        world,
        ClassName::PlanOpening,
        vec![
            ("Wall", Value::Instance(Some(walls[2]))),
            (
                "Kind",
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "PlanOpeningKind".to_owned(),
                    item: "Window".to_owned(),
                }),
            ),
            ("Offset", Value::Number(12.5)),
            ("Width", Value::Number(3.5)),
        ],
    );
    opening(world, walls[2], "Window", 5.0);
    opening(world, walls[3], "Window", 8.0);
    opening(world, walls[0], "Window", 12.0);
    item(world, ClassName::PlanRoom, vec![("Point", v2(7.0, 8.0))]);
    item(world, ClassName::PlanRoom, vec![("Point", v2(19.0, 8.0))]);
    item(world, ClassName::PlanRoof, vec![]);
    // A porch over the front door, a little wider than it, out from the
    // front wall: two slim posts, either side of the door as the camera
    // sees it (a little left of it in the plan, since the camera looks in
    // from the left).
    item(
        world,
        ClassName::PlanPorch,
        vec![
            ("Start", v2(7.5, 16.0)),
            ("End", v2(1.0, 16.0)),
            ("Depth", Value::Number(4.0)),
            ("PostWidth", Value::Number(0.45)),
            ("PostSpacing", Value::Number(10.0)),
        ],
    );
    plan
}

/// `list` drawn by `renderer` until its meshes and textures have reached
/// the GPU and anti-aliasing settles: its pixels (RGBA rows). What the
/// renderer kept from the picture before is forgotten first: TAA blended
/// it in, so the Modern House's big windows showed faintly over the
/// Stone Lodge's porch drawn after it (2026-12-29).
pub(crate) fn draw(renderer: &mut TextureRenderer, list: &DrawList) -> Result<Vec<u8>, String> {
    renderer.forget_history();
    let mut settled = 0;
    for _ in 0..30 {
        renderer
            .render(list)
            .map_err(|error| format!("couldn't draw the house: {error:#}"))?;
        if renderer.pending_uploads() == 0 {
            settled += 1;
            if settled == 3 {
                break;
            }
        }
    }
    Ok(renderer.read_pixels())
}
