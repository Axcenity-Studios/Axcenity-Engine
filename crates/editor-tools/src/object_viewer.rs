//! The Object Viewer (cohesion pass CW5.1): one object, or one model file,
//! alone in a world of its own, to look at from every side. It orbits,
//! pans and zooms, frames and resets, and has lighting presets, a floor and
//! a sky to turn off. It draws on the shared preview [`Canvas`], and only
//! when what it shows changes: a still view costs nothing.

use axcenity_assets::{Assets, Model};
use axcenity_core::{ClassName, Color3, InstanceId, Value, Vector3, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{Camera, DrawList, TextureRenderer};
use axcenity_scene::part_box_edges;
use eframe::egui;
use eframe::egui_wgpu::RenderState;

use crate::orbit::Orbit;
use crate::preview::{Canvas, add_floor};
use crate::theme;

/// The camera's field of view, degrees.
const FOV: f32 = 45.0;
/// How it starts looking: turned round (degrees) and looking down (degrees).
const START_YAW: f32 = 35.0;
const START_PITCH: f32 = 20.0;

/// How the viewer lights what it shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lighting {
    /// A soft, even grey: shapes and materials, nothing else.
    #[default]
    Studio,
    /// Midday sun and a blue sky.
    Day,
    /// Low, warm sun.
    Sunset,
    /// Moonlight.
    Night,
}

impl Lighting {
    pub const ALL: [Lighting; 4] = [
        Lighting::Studio,
        Lighting::Day,
        Lighting::Sunset,
        Lighting::Night,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Lighting::Studio => "Studio",
            Lighting::Day => "Day",
            Lighting::Sunset => "Sunset",
            Lighting::Night => "Night",
        }
    }

    /// Lighting's properties for this preset: the time of day and the sky.
    fn properties(self) -> [(&'static str, Value); 4] {
        let color = |r, g, b| Value::Color3(Color3::new(r, g, b));
        match self {
            Lighting::Studio => [
                ("ClockTime", Value::Number(13.0)),
                ("SkyTopColor", color(0.42, 0.44, 0.48)),
                ("SkyHorizonColor", color(0.62, 0.63, 0.66)),
                ("EnvironmentIntensity", Value::Number(0.9)),
            ],
            Lighting::Day => [
                ("ClockTime", Value::Number(13.0)),
                ("SkyTopColor", color(0.25, 0.5, 0.9)),
                ("SkyHorizonColor", color(0.63, 0.8, 0.95)),
                ("EnvironmentIntensity", Value::Number(0.6)),
            ],
            Lighting::Sunset => [
                ("ClockTime", Value::Number(18.2)),
                ("SkyTopColor", color(0.3, 0.32, 0.6)),
                ("SkyHorizonColor", color(0.95, 0.55, 0.3)),
                ("EnvironmentIntensity", Value::Number(0.5)),
            ],
            Lighting::Night => [
                ("ClockTime", Value::Number(0.0)),
                ("SkyTopColor", color(0.02, 0.03, 0.08)),
                ("SkyHorizonColor", color(0.08, 0.1, 0.18)),
                ("EnvironmentIntensity", Value::Number(0.35)),
            ],
        }
    }
}

/// The camera, kept to tell when the view needs drawing again.
type View = Orbit;

fn start_view((yaw, pitch): (f32, f32)) -> View {
    Orbit::new(yaw, pitch).with_fov(FOV)
}

/// How much room [`ObjectViewer::frame`] leaves round the object: a
/// tenth of the view.
const FRAME_MARGIN: f32 = 1.1;
/// How much of the view what was drawn fills after
/// [`ObjectViewer::set_drawn_fit`].
const DRAWN_FILL: f32 = 0.86;

/// Where a square picture showed the object: its top left and bottom
/// right, as shares of the picture's width and height.
pub type DrawnBox = ([f32; 2], [f32; 2]);
/// Where pictures from the first view, then from each view come in on the
/// last, showed the object: in perspective, what's drawn deeper than the
/// middle of its box comes out smaller than aimed for, so a sparse object
/// takes a step or two to fill the view.
pub type DrawnFit = Vec<DrawnBox>;

/// What was drawn last: if nothing in it changed, the last picture stands.
#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    view: View,
    size: (u32, u32),
    version: u64,
    /// The assets' generation: a model or texture that finished loading
    /// changes the picture.
    generation: u64,
}

/// How much a model made again must change in size (as a share) before
/// [`ObjectViewer::show_model_again`] frames it again.
const REFIT_CHANGE: f32 = 0.05;

/// One object on show (see the module docs).
#[derive(Default)]
pub struct ObjectViewer {
    canvas: Canvas,
    /// What it shows, as the user picked it: the object alone.
    subject: World,
    /// `subject` with the floor and lighting: what's drawn.
    shown: World,
    /// Its name, for the toolbar.
    title: String,
    /// What the first view showed of the object, as shares of a square
    /// picture's width and height (`set_drawn_fit`): the first view comes
    /// in on it.
    drawn_fit: Option<DrawnFit>,
    /// How much further back than a tile picture a live view stands once
    /// it has come in on what's drawn (`set_drawn_room`); 0 for none.
    drawn_room: f32,
    /// The object's box, its middle, and how far its corners reach.
    low: Vec3,
    high: Vec3,
    middle: Vec3,
    reach: f32,
    bottom: f32,
    view: View,
    pub lighting: Lighting,
    /// Off: no floor under the object.
    pub hide_floor: bool,
    /// Off: a plain backdrop instead of the sky.
    pub hide_sky: bool,
    /// Where the first view stands, yaw and pitch in degrees, when not
    /// the usual (`START_YAW`, `START_PITCH`): see [`Self::set_start_turn`].
    start: Option<(f32, f32)>,
    /// A lighter plain backdrop and brighter light ([`Self::set_bright`]).
    bright: bool,
    /// Counts changes to what's shown (object, lighting, floor, sky).
    version: u64,
    drawn: Option<Drawn>,
    /// How many times it has drawn, for tests.
    pub draws: usize,
}

impl ObjectViewer {
    /// Whether it shows anything.
    pub fn is_empty(&self) -> bool {
        self.title.is_empty()
    }

    /// The name of what it shows.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// What it shows, as copied in (its Workspace holds it).
    pub fn subject(&self) -> &World {
        &self.subject
    }

    /// Shows a copy of `id` from `world`, and everything inside it.
    /// Returns false (and shows nothing new) if it has no part to see.
    pub fn show_instance(&mut self, world: &World, id: InstanceId) -> bool {
        let mut subject = World::new();
        let Ok(copy) = subject.copy_from(world, id) else {
            return false;
        };
        let workspace = subject.workspace();
        if subject.set_parent(copy, Some(workspace)).is_err() {
            return false;
        }
        let title = world
            .get(id)
            .map_or_else(String::new, |instance| instance.name().to_owned());
        self.take(subject, title)
    }

    /// Shows the model file `mesh_id` as one MeshPart.
    pub fn show_model(&mut self, mesh_id: &str, model: &Model) -> bool {
        let mut subject = World::new();
        let size = Vec3::from(model.size).max(Vec3::splat(0.01));
        let part = subject.create(ClassName::MeshPart).expect("not a service");
        for (name, value) in [
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(mesh_id.to_owned())),
            ("Size", Value::Vector3(Vector3::new(size.x, size.y, size.z))),
            (
                "Position",
                Value::Vector3(Vector3::new(0.0, size.y / 2.0, 0.0)),
            ),
        ] {
            subject
                .set_property(part, name, value)
                .expect("MeshParts have these");
        }
        let workspace = subject.workspace();
        subject
            .set_parent(part, Some(workspace))
            .expect("MeshParts go in the World");
        let title = mesh_id.rsplit('/').next().unwrap_or(mesh_id).to_owned();
        self.take(subject, title)
    }

    /// Shows the model file `mesh_id` as [`show_model`](Self::show_model)
    /// does, but keeps the camera where it is when something is already on
    /// show: for a model made again as it's edited (the Tree Studio's
    /// preview), so the view doesn't jump at each change. When the model
    /// grew or shrank by more than a twentieth, it's framed again from the
    /// same angle, so a tree made taller doesn't grow out of the picture.
    pub fn show_model_again(&mut self, mesh_id: &str, model: &Model) -> bool {
        if self.is_empty() {
            return self.show_model(mesh_id, model);
        }
        let (view, reach) = (self.view, self.reach);
        let shown = self.show_model(mesh_id, model);
        self.view = view;
        if shown && (self.reach / reach - 1.0).abs() > REFIT_CHANGE {
            self.frame();
        }
        shown
    }

    /// Shows a copy of `id` from `world` as [`show_instance`](Self::show_instance)
    /// does, but keeps the camera where it is when something is already on
    /// show, as [`show_model_again`](Self::show_model_again) does: for an
    /// object made again as its settings change (the Roads panel's picture
    /// of the next road).
    pub fn show_instance_again(&mut self, world: &World, id: InstanceId) -> bool {
        if self.is_empty() {
            return self.show_instance(world, id);
        }
        let (view, reach) = (self.view, self.reach);
        let shown = self.show_instance(world, id);
        self.view = view;
        if shown && (self.reach / reach - 1.0).abs() > REFIT_CHANGE {
            self.frame();
        }
        shown
    }

    /// Shows `subject` (whose Workspace holds the object), framed.
    fn take(&mut self, subject: World, title: String) -> bool {
        let Some((low, high)) = parts_box(&subject) else {
            return false;
        };
        (self.low, self.high) = (low, high);
        self.middle = (low + high) / 2.0;
        self.reach = ((high - low).length() / 2.0).max(0.02);
        self.bottom = low.y;
        self.subject = subject;
        self.title = title;
        self.drawn_fit = None;
        self.reset();
        self.rebuild();
        true
    }

    /// Puts the whole object in view, keeping the way the camera looks.
    pub fn frame(&mut self) {
        self.view.fit_box(self.low, self.high, FRAME_MARGIN);
    }

    /// Puts the box from `low` to `high` (part of the object) in view,
    /// keeping the way the camera looks: a tile picture of what tells
    /// one thing from another, such as a utility pole's top.
    pub fn frame_box(&mut self, low: Vec3, high: Vec3) {
        self.view.fit_box(low, high, FRAME_MARGIN);
    }

    /// Puts the box from `low` to `high` in view seen from `yaw` and
    /// `pitch` (degrees, as [`Self::set_start_turn`]'s): curb paint seen
    /// straight on, so its words can be read.
    pub fn frame_box_from(&mut self, low: Vec3, high: Vec3, yaw: f32, pitch: f32) {
        self.view = start_view((yaw, pitch));
        self.view.fit_box(low, high, FRAME_MARGIN);
    }

    /// Where the first view stands: `yaw` degrees round from +Z (toward
    /// +X) and `pitch` degrees up, or `None` for the usual one, which
    /// looks at an object from its +Z side (a street piece's front faces
    /// -Z, so it's seen from the other side). Shows the first view again.
    pub fn set_start_turn(&mut self, turn: Option<(f32, f32)>) {
        if self.start != turn {
            self.start = turn;
            self.reset();
        }
    }

    /// The usual first view's turn, yaw and pitch in degrees.
    pub const START_TURN: (f32, f32) = (START_YAW, START_PITCH);

    /// A lighter plain backdrop (with the sky off) and brighter light, so
    /// a thin dark piece, such as a streetlight's pole, stands out in a
    /// small picture.
    pub fn set_bright(&mut self, on: bool) {
        if self.bright != on {
            self.bright = on;
            self.rebuild();
        }
    }

    /// Back to the first view: turned a little, looking down, framed
    /// (and moved in on what it showed, after [`Self::set_drawn_fit`]).
    pub fn reset(&mut self) {
        self.view = start_view(self.start.unwrap_or((START_YAW, START_PITCH)));
        self.frame();
        for &(low, high) in self.drawn_fit.iter().flatten() {
            self.view.fit_drawn(low, high, DRAWN_FILL);
        }
        if self.drawn_fit.is_some() && self.drawn_room > 1.0 {
            self.view.distance *= self.drawn_room;
        }
    }

    /// Stands a live view `room` times further back than a tile picture
    /// once it has come in on what's drawn ([`Self::set_drawn_fit`]): a
    /// tile is small, so its picture can fill it edge to edge, but a big
    /// view of a grass clump needs room round its base and blade tips.
    pub fn set_drawn_room(&mut self, room: f32) {
        if self.drawn_room != room {
            self.drawn_room = room;
            self.reset();
        }
    }

    /// Says where the first view showed the object (as a picture of it
    /// drawn from [`Self::reset`]'s view found it), so the first view moves
    /// in on what's drawn: an object whose box is mostly empty, such as a
    /// grass clump's see-through cards, fills the view. Puts the view back
    /// to the first one. Forgotten when another object is shown.
    pub fn set_drawn_fit(&mut self, fit: Option<DrawnFit>) {
        if self.drawn_fit != fit {
            self.drawn_fit = fit;
            self.reset();
        }
    }

    pub fn set_lighting(&mut self, lighting: Lighting) {
        if self.lighting != lighting {
            self.lighting = lighting;
            self.rebuild();
        }
    }

    pub fn set_floor(&mut self, on: bool) {
        if self.hide_floor == on {
            self.hide_floor = !on;
            self.rebuild();
        }
    }

    pub fn set_sky(&mut self, on: bool) {
        if self.hide_sky == on {
            self.hide_sky = !on;
            self.rebuild();
        }
    }

    /// Makes the drawn world from the subject and the settings.
    fn rebuild(&mut self) {
        let mut shown = self.subject.clone();
        if !self.hide_floor {
            let tile = (self.reach / 3.0).max(0.02);
            add_floor(
                &mut shown,
                Vec3::new(self.middle.x, 0.0, self.middle.z),
                self.bottom,
                tile,
            );
        }
        let lighting = shown.lighting();
        let mut properties = self.lighting.properties().to_vec();
        if self.hide_sky {
            let backdrop = Value::Color3(if self.bright {
                Color3::new(0.6, 0.62, 0.66)
            } else {
                Color3::new(0.16, 0.17, 0.19)
            });
            properties.push(("SkyTopColor", backdrop.clone()));
            properties.push(("SkyHorizonColor", backdrop));
        }
        if self.bright {
            properties.push(("EnvironmentIntensity", Value::Number(1.4)));
        }
        for (name, value) in properties {
            let _ = shown.set_property(lighting, name, value);
        }
        self.shown = shown;
        self.version += 1;
    }

    /// The camera, from the view.
    pub fn camera(&self) -> Camera {
        self.view.camera()
    }

    /// Turns the camera round the object by a drag of `delta` points.
    pub fn orbit(&mut self, delta: egui::Vec2) {
        self.view.turn(delta);
    }

    /// Slides the camera sideways and up by a drag of `delta` points in a
    /// view `height` points tall, so the object follows the mouse.
    pub fn pan(&mut self, delta: egui::Vec2, height: f32) {
        self.view.pan(delta, height);
    }

    /// Zooms by a wheel turn of `scroll` points (up comes closer).
    pub fn zoom(&mut self, scroll: f32) {
        self.view.zoom(scroll);
    }

    /// What it shows as the game would draw it, from its camera: for a
    /// picture drawn offscreen (the Assets panel's tiles).
    pub fn draw_list(&self, assets: &Assets) -> DrawList {
        axcenity_scene::build_draw_list(&self.shown, assets, self.camera())
    }

    /// Draws with `renderer` (made on another thread, so the first draw
    /// doesn't wait for its pipelines) from now on.
    pub fn adopt(&mut self, renderer: TextureRenderer, render_state: &RenderState) {
        self.canvas.adopt(renderer, render_state);
        self.drawn = None;
    }

    /// Draws the toolbar and the view into `ui`, filling it.
    pub fn ui(&mut self, ui: &mut egui::Ui, render_state: Option<&RenderState>, assets: &Assets) {
        self.toolbar(ui);
        let size = ui.available_size().max(egui::vec2(1.0, 1.0));
        self.view(ui, render_state, assets, size, true);
    }

    /// Draws the view alone into `ui`, `size` points: dragging turns and
    /// pans it, the wheel zooms and a double-click frames when `interact`
    /// (a tooltip's view only looks). Returns its response.
    pub fn view(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
        assets: &Assets,
        size: egui::Vec2,
        interact: bool,
    ) -> egui::Response {
        let sense = if interact {
            egui::Sense::click_and_drag()
        } else {
            egui::Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        if response.dragged_by(egui::PointerButton::Primary) {
            self.orbit(response.drag_delta());
        }
        if response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            self.pan(response.drag_delta(), rect.height());
        }
        if response.double_clicked() {
            self.frame();
        }
        if response.hovered() {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.zoom(scroll);
            }
        }
        let painter = ui.painter_at(rect);
        if self.is_empty() {
            painter.rect_filled(rect, 0.0, ui.visuals().extreme_bg_color);
            paint_hint(
                &painter,
                rect,
                "Right-click an object in the Explorer, or a model, prefab or material in Assets, \
                 and pick View to look at it here.",
                ui.visuals().weak_text_color(),
            );
            return response;
        }
        let Some(render_state) = render_state else {
            paint_hint(
                &painter,
                rect,
                "The Object Viewer needs the wgpu renderer.",
                ui.visuals().weak_text_color(),
            );
            return response;
        };
        let drawn = Drawn {
            view: self.view,
            size: Canvas::pixels(ui, rect),
            version: self.version,
            generation: assets.generation(),
        };
        // Textures still loading change the picture by themselves.
        let loading = assets.texture_progress().is_some();
        if loading || self.drawn.as_ref() != Some(&drawn) || !self.canvas.show_last(ui, rect) {
            let list = axcenity_scene::build_draw_list(&self.shown, assets, self.camera());
            self.canvas.paint(ui, rect, render_state, &list);
            self.draws += 1;
            self.drawn = Some(drawn);
            if loading {
                ui.ctx().request_repaint();
            }
        }
        if interact && response.hovered() {
            painter.text(
                rect.left_bottom() + egui::vec2(8.0, -6.0),
                egui::Align2::LEFT_BOTTOM,
                "Drag to turn · right-drag to pan · scroll to zoom · double-click to frame",
                egui::FontId::proportional(theme::type_scale::SMALL),
                egui::Color32::from_white_alpha(170),
            );
        }
        response
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        use crate::theme::icons;
        use crate::widgets;
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(&self.title).strong());
            if widgets::icon_button(
                ui,
                icons::CORNERS_OUT,
                "Frame: the whole object in view",
                false,
            )
            .clicked()
            {
                self.frame();
            }
            if widgets::icon_button(ui, icons::ARROW_COUNTER_CLOCKWISE, "Reset the view", false)
                .clicked()
            {
                self.reset();
            }
            let mut lighting = self.lighting;
            let name = lighting.name();
            widgets::menu_button(ui, Some(icons::SUN), name, |ui| {
                for preset in Lighting::ALL {
                    if ui
                        .selectable_label(lighting == preset, preset.name())
                        .clicked()
                    {
                        lighting = preset;
                        ui.close();
                    }
                }
            });
            self.set_lighting(lighting);
            let mut floor = !self.hide_floor;
            if ui.checkbox(&mut floor, "Floor").changed() {
                self.set_floor(floor);
            }
            let mut sky = !self.hide_sky;
            if ui.checkbox(&mut sky, "Sky").changed() {
                self.set_sky(sky);
            }
        });
    }
}

/// The box round every part in `world`'s Workspace, as its lowest and
/// highest corners; `None` with no part.
fn parts_box(world: &World) -> Option<(Vec3, Vec3)> {
    let mut low = Vec3::splat(f32::INFINITY);
    let mut high = Vec3::splat(f32::NEG_INFINITY);
    for id in world.descendants(world.workspace()) {
        for (a, b) in part_box_edges(world, id).into_iter().flatten() {
            low = low.min(a).min(b);
            high = high.max(a).max(b);
        }
    }
    (low.x <= high.x).then_some((low, high))
}

/// The hint laid out to fit `rect` (wrapped, with a margin each side).
fn hint_galley(
    painter: &egui::Painter,
    rect: egui::Rect,
    text: &str,
    color: egui::Color32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(
        text.to_owned(),
        egui::FontId::proportional(crate::theme::type_scale::BODY),
        color,
        (rect.width() - 24.0).max(40.0),
    );
    job.halign = egui::Align::Center;
    painter.layout_job(job)
}

/// `text` centred in `rect`, wrapped so it never runs past a narrow tab.
fn paint_hint(painter: &egui::Painter, rect: egui::Rect, text: &str, color: egui::Color32) {
    let galley = hint_galley(painter, rect, text, color);
    // A centred job lays its lines out around x = 0.
    let top = rect.center().y - galley.size().y / 2.0;
    painter.galley(egui::pos2(rect.center().x, top), galley, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_wraps_inside_a_narrow_tab() {
        let ctx = egui::Context::default();
        let _ = crate::theme::run(&ctx, Default::default(), |ui| {
            let painter = ui.painter().clone();
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(260.0, 600.0));
            let galley = hint_galley(
                &painter,
                rect,
                "Right-click an object in the Explorer, or a model, prefab or material in Assets, \
                 and pick View to look at it here.",
                egui::Color32::GRAY,
            );
            assert!(galley.size().x <= 236.0, "{}", galley.size().x);
            assert!(galley.rows.len() > 1, "wrapped");
        });
    }

    fn world_with_a_tower() -> (World, InstanceId) {
        let mut world = World::new();
        let model = world.create(ClassName::Model).unwrap();
        world.set_name(model, "Tower").unwrap();
        let workspace = world.workspace();
        world.set_parent(model, Some(workspace)).unwrap();
        for (y, height) in [(1.0, 2.0), (4.0, 4.0)] {
            let part = world.create(ClassName::Part).unwrap();
            world
                .set_property(part, "Size", Value::Vector3(Vector3::new(2.0, height, 2.0)))
                .unwrap();
            world
                .set_property(part, "Position", Value::Vector3(Vector3::new(10.0, y, 0.0)))
                .unwrap();
            world.set_parent(part, Some(model)).unwrap();
        }
        (world, model)
    }

    #[test]
    fn it_shows_a_copy_framed_and_never_touches_the_world() {
        let (world, model) = world_with_a_tower();
        let before = world.descendants(world.root()).len();
        let mut viewer = ObjectViewer::default();
        assert!(viewer.show_instance(&world, model));
        assert_eq!(world.descendants(world.root()).len(), before);
        assert_eq!(viewer.title(), "Tower");
        let camera = viewer.camera();
        // The box runs from y 0 to 6 at x 10: the camera looks at its middle.
        assert!(camera.look_at.distance(Vec3::new(10.0, 3.0, 0.0)) < 1e-4);
        // Something with no part has nothing to see.
        let folder = World::new().workspace();
        assert!(!viewer.show_instance(&World::new(), folder));
        assert_eq!(viewer.title(), "Tower", "the last object stays");
    }

    /// A model `height` units tall (the Tree Studio's tree, grown again).
    fn a_model_this_tall(height: f32) -> Model {
        let primitive = axcenity_assets::Primitive::new(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, height, 0.0],
                [0.0, 0.0, 1.0],
            ],
            vec![[0.0, 1.0, 0.0]; 4],
            Vec::new(),
            vec![0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3],
            axcenity_assets::ModelMaterial::default(),
        );
        let mut model = Model::from_primitives(vec![primitive]).unwrap();
        model.size = [1.0, height, 1.0];
        model
    }

    #[test]
    fn a_model_made_again_keeps_the_view_unless_its_size_changed() {
        let mut viewer = ObjectViewer::default();
        viewer.show_model_again("tree.glb", &a_model_this_tall(10.0));
        viewer.orbit(egui::vec2(40.0, 10.0));
        let turned = viewer.camera();
        // A change that keeps the size (a leaf colour) keeps the view.
        viewer.show_model_again("tree.glb", &a_model_this_tall(10.0));
        assert!(viewer.camera().position.distance(turned.position) < 1e-4);
        // A tree made three times taller is framed again, from the same
        // side, so it doesn't grow out of the picture.
        viewer.show_model_again("tree.glb", &a_model_this_tall(30.0));
        let refit = viewer.camera();
        assert!(refit.look_at.y > turned.look_at.y + 5.0, "{refit:?}");
        assert!(
            refit.position.distance(refit.look_at) > 2.0 * turned.position.distance(turned.look_at)
        );
        let way = |camera: Camera| (camera.position - camera.look_at).normalize();
        assert!(way(refit).dot(way(turned)) > 0.999, "the same angle");
    }

    #[test]
    fn orbit_pan_zoom_then_frame_and_reset_bring_it_back() {
        let (world, model) = world_with_a_tower();
        let mut viewer = ObjectViewer::default();
        viewer.show_instance(&world, model);
        let start = viewer.camera();
        viewer.orbit(egui::vec2(40.0, 10.0));
        viewer.pan(egui::vec2(30.0, 0.0), 400.0);
        viewer.zoom(120.0);
        let moved = viewer.camera();
        assert!(moved.look_at.distance(start.look_at) > 0.1, "panned");
        viewer.frame();
        let framed = viewer.camera();
        assert!(framed.look_at.distance(start.look_at) < 1e-4);
        // Framed from the new side, just as far as that side needs.
        let ratio =
            framed.position.distance(framed.look_at) / start.position.distance(start.look_at);
        assert!((0.7..1.4).contains(&ratio), "{ratio}");
        let way = |camera: Camera| (camera.position - camera.look_at).normalize();
        assert!(way(framed).dot(way(moved)) > 0.999, "the same angle");
        viewer.reset();
        assert!(viewer.camera().position.distance(start.position) < 1e-3);
    }

    #[test]
    fn a_live_view_stands_back_from_what_was_drawn_by_its_room() {
        let (world, model) = world_with_a_tower();
        let mut viewer = ObjectViewer::default();
        viewer.show_instance(&world, model);
        let reach = |viewer: &ObjectViewer| {
            let camera = viewer.camera();
            camera.position.distance(camera.look_at)
        };
        let boxed = reach(&viewer);
        viewer.set_drawn_room(1.2);
        assert!((reach(&viewer) - boxed).abs() < 1e-4, "no fit, no room");
        viewer.set_drawn_fit(Some(vec![([0.4, 0.4], [0.6, 0.6])]));
        let room = reach(&viewer);
        viewer.set_drawn_room(0.0);
        let tile = reach(&viewer);
        assert!(tile < boxed, "it came in on what was drawn");
        assert!((room / tile - 1.2).abs() < 1e-3, "{room} {tile}");
    }

    #[test]
    fn floor_sky_and_lighting_change_only_the_shown_world() {
        let (world, model) = world_with_a_tower();
        let mut viewer = ObjectViewer::default();
        viewer.show_instance(&world, model);
        let parts =
            |viewer: &ObjectViewer| viewer.shown.descendants(viewer.shown.workspace()).len();
        let with_floor = parts(&viewer);
        viewer.set_floor(false);
        assert!(parts(&viewer) < with_floor, "the floor's tiles go");
        let version = viewer.version;
        viewer.set_floor(false);
        assert_eq!(viewer.version, version, "no change, nothing to draw");
        viewer.set_lighting(Lighting::Night);
        let lighting = viewer.shown.lighting();
        assert_eq!(
            viewer.shown.get(lighting).unwrap().property("ClockTime"),
            Some(&Value::Number(0.0))
        );
        viewer.set_sky(false);
        assert_eq!(
            viewer.shown.get(lighting).unwrap().property("SkyTopColor"),
            Some(&Value::Color3(Color3::new(0.16, 0.17, 0.19)))
        );
        assert_eq!(
            viewer.subject.descendants(viewer.subject.workspace()).len(),
            3
        );
    }
}
