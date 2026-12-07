//! The Animation panel's preview: one model, posed, on a checkered floor,
//! seen through its own camera and drawn by its own renderer, so it never
//! touches the world being edited or Play.

use std::sync::Arc;

use axcenity_assets::{Assets, BoneTransform, Model, Posed, Rig};
use axcenity_core::{ClassName, Color3, InstanceId, Value, Vector3, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{Camera, DrawList, TextureRenderer, wgpu};
use axcenity_scene::Poses;
use eframe::egui;
use eframe::egui_wgpu::RenderState;

use crate::orbit::{Orbit, view_menu};
use crate::posing::{BoneEvent, PoseSettings, Poser, Skeleton};
use crate::screen::Screen;
use crate::theme;

/// Floor tiles along each side.
const TILES: i32 = 12;

/// The preview's texture, registered with egui.
struct Target {
    renderer: TextureRenderer,
    texture_id: egui::TextureId,
}

/// Somewhere a preview draws its own scene: a texture as big as the
/// rectangle it's shown in, made the first time.
#[derive(Default)]
pub struct Canvas {
    target: Option<Target>,
}

impl Canvas {
    /// The size in physical pixels a `rect` of points needs.
    pub fn pixels(ui: &egui::Ui, rect: egui::Rect) -> (u32, u32) {
        let pixels = rect.size() * ui.ctx().pixels_per_point();
        (
            (pixels.x.round() as u32).max(1),
            (pixels.y.round() as u32).max(1),
        )
    }

    /// Uses `renderer`, made on another thread (its pipelines take a while
    /// to build), from now on: the first [`paint`](Self::paint) then has
    /// nothing to wait for. It's resized to the rectangle when it paints.
    pub fn adopt(&mut self, renderer: TextureRenderer, render_state: &RenderState) {
        let texture_id = render_state.renderer.write().register_native_texture(
            &render_state.device,
            renderer.view(),
            wgpu::FilterMode::Linear,
        );
        if let Some(old) = self.target.take() {
            render_state.renderer.write().free_texture(&old.texture_id);
        }
        self.target = Some(Target {
            renderer,
            texture_id,
        });
    }

    /// Renders `list` and shows it in `rect`.
    pub fn paint(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        render_state: &RenderState,
        list: &DrawList,
    ) {
        let (width, height) = Self::pixels(ui, rect);
        let target = self.target.get_or_insert_with(|| {
            let renderer =
                TextureRenderer::new(&render_state.device, &render_state.queue, width, height);
            let texture_id = render_state.renderer.write().register_native_texture(
                &render_state.device,
                renderer.view(),
                wgpu::FilterMode::Linear,
            );
            Target {
                renderer,
                texture_id,
            }
        });
        if target.renderer.size() != (width, height) {
            target.renderer.resize(width, height);
            render_state
                .renderer
                .write()
                .update_egui_texture_from_wgpu_texture(
                    &render_state.device,
                    target.renderer.view(),
                    wgpu::FilterMode::Linear,
                    target.texture_id,
                );
        }
        if let Err(error) = target.renderer.render(list) {
            log::error!("could not render the animation preview: {error:#}");
        }
        // The viewport reports shader errors, and the Material tab its own.
        target.renderer.take_shader_errors();
        let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter_at(rect)
            .image(target.texture_id, rect, whole, egui::Color32::WHITE);
    }

    /// What the last frame cost, once one is drawn (the Effect tab's cost
    /// readout; GPU passes are timed only on a device with timestamps).
    pub fn stats(&self) -> Option<axcenity_render::RenderStats> {
        self.target.as_ref().map(|target| target.renderer.stats())
    }

    /// Whether its renderer can run compute shaders (GPU particles), once
    /// it's made.
    pub fn compute_shaders(&self) -> Option<bool> {
        self.target
            .as_ref()
            .map(|target| target.renderer.capabilities().compute_shaders)
    }

    /// Shows the picture drawn last in `rect` again, without drawing:
    /// false if there's none of that size.
    pub fn show_last(&self, ui: &egui::Ui, rect: egui::Rect) -> bool {
        let Some(target) = &self.target else {
            return false;
        };
        if target.renderer.size() != Self::pixels(ui, rect) {
            return false;
        }
        let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter_at(rect)
            .image(target.texture_id, rect, whole, egui::Color32::WHITE);
        true
    }
}

/// Lays a checkered floor of `TILES` × `TILES` tiles, `tile` units across,
/// with its top at `top` and centred on `center`, into `world`'s Workspace.
pub fn add_floor(world: &mut World, center: Vec3, top: f32, tile: f32) {
    let workspace = world.workspace();
    for x in -TILES / 2..TILES / 2 {
        for z in -TILES / 2..TILES / 2 {
            let light = (x + z).rem_euclid(2) == 0;
            let color = if light {
                Color3::new(0.42, 0.44, 0.48)
            } else {
                Color3::new(0.3, 0.32, 0.36)
            };
            let id = world.create(ClassName::Part).expect("not a service");
            let properties = [
                ("Anchored", Value::Bool(true)),
                ("Color", Value::Color3(color)),
                (
                    "Size",
                    Value::Vector3(Vector3::new(tile, tile * 0.05, tile)),
                ),
                (
                    "Position",
                    Value::Vector3(Vector3::new(
                        center.x + (x as f32 + 0.5) * tile,
                        top - tile * 0.025,
                        center.z + (z as f32 + 0.5) * tile,
                    )),
                ),
            ];
            for (name, value) in properties {
                world
                    .set_property(id, name, value)
                    .expect("Parts have these");
            }
            world
                .set_parent(id, Some(workspace))
                .expect("Parts go in the World");
        }
    }
}

/// The model's skeleton as the preview shows it, to pose it.
pub struct Bones<'a> {
    pub poser: &'a mut Poser,
    pub settings: &'a PoseSettings,
    pub rig: &'a Rig,
    pub pose: &'a [BoneTransform],
    /// One per bone: moved by the take, so it can't be keyed.
    pub locked: &'a [bool],
}

/// A model on a floor, with an orbiting camera.
pub struct Preview {
    canvas: Canvas,
    /// The camera: it orbits, pans, zooms and frames (`orbit.rs`).
    pub orbit: Orbit,
    world: World,
    part: Option<InstanceId>,
    /// The model it shows (a `MeshId`), and that model's key.
    shown: Option<(String, u64)>,
    /// Half the model's height, the point the camera looks at first.
    middle: Vec3,
    height: f32,
}

/// How far the camera starts from the model, as a multiple of its height.
const START_ZOOM: f32 = 2.2;

impl Default for Preview {
    fn default() -> Self {
        Self {
            canvas: Canvas::default(),
            orbit: Orbit::new(35.0, 15.0),
            world: World::new(),
            part: None,
            shown: None,
            middle: Vec3::ZERO,
            height: 1.0,
        }
    }
}

impl Preview {
    /// Shows `mesh_id`'s model, standing on the floor, if it isn't already.
    pub fn set_model(&mut self, mesh_id: &str, model: &Model) {
        if self
            .shown
            .as_ref()
            .is_some_and(|(id, key)| id == mesh_id && *key == model.key())
        {
            return;
        }
        let size = Vec3::from(model.size).max(Vec3::splat(0.01));
        let height = size.y.max(size.x).max(size.z);
        let mut world = World::new();
        let workspace = world.workspace();
        add_floor(&mut world, Vec3::ZERO, 0.0, (height / 3.0).max(0.25));
        let part = world.create(ClassName::MeshPart).expect("not a service");
        for (name, value) in [
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(mesh_id.to_owned())),
            ("Size", Value::Vector3(Vector3::new(size.x, size.y, size.z))),
            (
                "Position",
                Value::Vector3(Vector3::new(0.0, size.y / 2.0, 0.0)),
            ),
        ] {
            world
                .set_property(part, name, value)
                .expect("MeshParts have these");
        }
        world
            .set_parent(part, Some(workspace))
            .expect("MeshParts go in the World");
        self.world = world;
        self.part = Some(part);
        // Another model starts framed; the same one (reloaded) keeps the
        // camera where it was.
        let same = self.shown.as_ref().is_some_and(|(id, _)| id == mesh_id);
        self.shown = Some((mesh_id.to_owned(), model.key()));
        self.middle = Vec3::new(0.0, size.y / 2.0, 0.0);
        self.height = height;
        if !same {
            self.orbit.fit(self.middle, height, START_ZOOM);
        }
    }

    /// Shows nothing (a message is drawn instead).
    pub fn clear(&mut self) {
        self.shown = None;
        self.part = None;
        self.world = World::new();
    }

    /// `rig` posed at `pose` on the model shown, as the preview draws it.
    pub fn skeleton<'a>(
        &self,
        rig: &'a Rig,
        pose: &'a [BoneTransform],
        locked: &'a [bool],
    ) -> Option<Skeleton<'a>> {
        Skeleton::on(&self.world, self.part?, rig, pose, locked)
    }

    /// Frames `selected` of `skeleton` and the bones under it (F), or with
    /// no bone selected the whole model.
    pub fn frame(&mut self, skeleton: Option<&Skeleton>, selected: Option<usize>) {
        match skeleton.zip(selected).and_then(|(s, bone)| s.focus(bone)) {
            Some((at, radius)) => self.orbit.frame(at, radius),
            None => self.orbit.fit(self.middle, self.height, START_ZOOM),
        }
    }

    pub fn has_model(&self) -> bool {
        self.part.is_some()
    }

    fn camera(&self) -> Camera {
        self.orbit.camera()
    }

    /// Draws the preview into `ui`'s space, `height` points tall, with
    /// `posed` as the model's pose (or still). Dragging turns the camera
    /// around the model, and the wheel zooms.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
        assets: &Assets,
        posed: Option<Arc<Posed>>,
        height: f32,
    ) {
        self.show_posing(ui, render_state, assets, posed, height, None);
    }

    /// [`show`](Self::show), with `bones` drawn over the model as joints to
    /// pick and a gizmo to turn the selected one. Returns what was done to
    /// them.
    pub fn show_posing(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
        assets: &Assets,
        posed: Option<Arc<Posed>>,
        height: f32,
        mut bones: Option<Bones>,
    ) -> Option<BoneEvent> {
        let size = egui::vec2(ui.available_width(), height);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let screen = Screen::new(self.camera(), rect);
        let skeleton = match &bones {
            Some(bones) if render_state.is_some() => {
                self.skeleton(bones.rig, bones.pose, bones.locked)
            }
            _ => None,
        };
        let interaction = match (&mut bones, &skeleton) {
            (Some(bones), Some(skeleton)) => {
                Some(
                    bones
                        .poser
                        .interact(ui, &response, &screen, skeleton, bones.settings),
                )
            }
            _ => None,
        };
        let captured = interaction.as_ref().is_some_and(|done| done.captured);
        self.orbit.handle(ui, &response, captured);
        let selected = bones.as_ref().and_then(|bones| bones.poser.selected);
        if response.hovered()
            && ui.input(|input| {
                crate::shortcuts::pressed(input, crate::shortcuts::Action::FrameCurves)
            })
        {
            self.frame(skeleton.as_ref(), selected);
        }
        let painter = ui.painter_at(rect);
        let Some(render_state) = render_state else {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "The preview needs the wgpu renderer.",
                egui::FontId::proportional(theme::type_scale::BODY),
                ui.visuals().weak_text_color(),
            );
            return None;
        };
        if !self.has_model() {
            painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Nothing to preview: pick a model with this skeleton below.",
                egui::FontId::proportional(theme::type_scale::BODY),
                ui.visuals().weak_text_color(),
            );
            return None;
        }
        let camera = self.camera();
        let mut poses = Poses::new();
        if let (Some(part), Some(posed)) = (self.part, posed) {
            poses.insert(part, posed);
        }
        let list = axcenity_scene::build_draw_list_posed(
            &self.world,
            assets,
            camera,
            &poses,
            &mut axcenity_scene::TerrainCache::new(),
        );
        self.canvas.paint(ui, rect, render_state, &list);
        if let (Some(bones), Some(skeleton), Some(done)) = (&bones, &skeleton, &interaction) {
            bones.poser.paint(&painter, &screen, skeleton, done);
        }
        if view_corner(ui, rect, &mut self.orbit) {
            self.frame(skeleton.as_ref(), selected);
        }
        if response.hovered() {
            let hint = if skeleton.is_some() {
                "Click a bone to pose it · right-click it to pin · drag to orbit · right-drag to pan · F to frame"
            } else {
                "Drag to orbit · right-drag to pan · scroll to zoom"
            };
            painter.text(
                rect.left_bottom() + egui::vec2(8.0, -6.0),
                egui::Align2::LEFT_BOTTOM,
                hint,
                egui::FontId::proportional(theme::type_scale::SMALL),
                egui::Color32::from_white_alpha(160),
            );
        }
        interaction.and_then(|done| done.event)
    }
}

/// The View menu in a preview's top-right corner. True if Frame was picked.
pub fn view_corner(ui: &mut egui::Ui, rect: egui::Rect, orbit: &mut Orbit) -> bool {
    let corner = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 84.0, rect.top() + 4.0),
        egui::vec2(80.0, 22.0),
    )
    .intersect(rect);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(corner)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    view_menu(&mut child, orbit)
}
