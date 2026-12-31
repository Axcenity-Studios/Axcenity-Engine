//! Looking at a 3D asset in the Assets panel without placing it: what a
//! model, prefab, built-in prop or material looks like on its own
//! ([`subject`]), and the live view of one ([`Look`]).
//!
//! The live view is the Object Viewer's ([`ObjectViewer`]) in two places:
//! the tooltip of a 3D tile, where it turns slowly by itself, and the
//! Quick Look window (Space over a tile, or Quick Look in its menu), where
//! it's dragged round, panned and zoomed (the tooltip's view is left
//! alone while the window is open, so it keeps its asset). Both show one asset at a time
//! with one renderer, made on a thread the first time so nothing waits
//! for its pipelines. The asset is read with assets of its own (its
//! source's folder: the project, the global assets or an asset library),
//! loading in the background, made again for each asset, so looking at
//! many big models doesn't keep them all in memory and never stalls a
//! frame: a model still loading shows a spinner.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

use axcenity_assets::{Assets, Model, Slot};
use axcenity_core::{ClassName, Color3, InstanceId, PartType, Value, Vector3, World};
use axcenity_editor_tools::object_viewer::{DrawnFit, ObjectViewer};
use axcenity_locale::{tr, tr_args};
use axcenity_render::TextureRenderer;
use axcenity_render::glam::Vec3;
use eframe::egui;
use eframe::egui_wgpu::RenderState;

use super::{AssetKind, PREFAB_SUFFIX};
use crate::props::PROPS;
use crate::theme::{self, icons};
use crate::widgets;

/// Whether a tile of `kind` has a 3D look: a picture of it drawn in 3D,
/// and a live view.
pub fn in_3d(kind: AssetKind) -> bool {
    matches!(
        kind,
        AssetKind::Prop | AssetKind::Model | AssetKind::Prefab | AssetKind::Material
    )
}

/// The path a street kit piece (`axcenity_procedural::street_kit::KIT`)
/// is shown by, after this: `street:FireHydrant`. It's a built-in piece,
/// as a built-in prop is (an empty source folder, [`AssetKind::Prop`]),
/// so its tile picture and live view come the same way (the Place panel,
/// `app/place_browser.rs`).
pub const STREET_PIECE: &str = "street:";

/// The path the street kit piece `name` is shown by ([`STREET_PIECE`]).
pub fn street_piece_path(name: &str) -> String {
    format!("{STREET_PIECE}{name}")
}

/// The path a built-in vehicle (`axcenity_procedural::vehicles::KINDS`)
/// is shown by, after this: `vehicle:Sedan`, also its id in the Place
/// panel.
pub const VEHICLE: &str = "vehicle:";

/// The path the Place panel's piece `piece` is shown by: a vehicle's id
/// is its path ([`VEHICLE`]), a street piece's is [`street_piece_path`].
pub fn piece_path(piece: &str) -> String {
    if piece.starts_with(VEHICLE) || piece.starts_with(DEBRIS) || piece.starts_with(GARDEN) {
        piece.to_owned()
    } else {
        street_piece_path(piece)
    }
}

/// Where the built-in vehicle `vehicle`'s model files are kept in memory
/// (never written to disk): its pictures and its ghost while placing
/// draw from them before a project has its own copy.
pub fn vehicle_in_memory(
    vehicle: &axcenity_procedural::vehicles::Vehicle,
    assets: &Assets,
) -> String {
    use axcenity_procedural::vehicles::place;
    let folder = format!(":runtime/place-vehicle/{}", vehicle.name);
    if !assets.has_model_file(&format!("{folder}/{}", place::BODY_FILE)) {
        // In memory there's no folder for the cabin's maps beside the
        // models: plain colours (as a transit line's bus).
        for (name, bytes) in place::plain_files(vehicle) {
            let path = format!("{folder}/{name}");
            if assets.insert_model_file(&path, bytes.clone()).is_err() {
                // Its script, beside the models.
                assets.insert_file(&path, bytes);
            }
        }
        place::put_line_maps(assets, &folder);
    }
    folder
}

/// The built-in vehicle `name` standing alone, its origin at the middle
/// of the world, its models kept in `assets` ([`vehicle_in_memory`]).
fn vehicle(name: &str, assets: &Assets) -> Found {
    use axcenity_procedural::vehicles;
    let Some(vehicle) = vehicles::make(name) else {
        return Found::Failed(tr_args(
            "There's no vehicle called {name}.",
            &[("name", &name)],
        ));
    };
    let folder = vehicle_in_memory(&vehicle, assets);
    let mut world = World::new();
    let id = vehicles::place::build(&mut world, &vehicle, &folder, Vector3::new(0.0, 0.0, 0.0));
    let workspace = world.workspace();
    let _ = world.set_parent(id, Some(workspace));
    // Made, as a street piece is: its front faces -Z, seen from there.
    let made = Box::new(axcenity_procedural::Generators::default());
    Found::Ready(Subject::Made(Box::new(world), id, made))
}

/// The path a Rocks and wood kind is shown by, after this:
/// `debris:Boulder`, also its id in the Place panel. Its picture is the
/// forest's first variant.
pub const DEBRIS: &str = "debris:";

/// The Rocks and wood piece `name` (a kind), as the forest's first variant
/// is made, its model only in memory.
fn debris_piece(name: &str, assets: &Assets) -> Found {
    use axcenity_procedural::debris::{self, Environment, Kind};
    let Some(kind) = Kind::ALL.into_iter().find(|kind| kind.name() == name) else {
        return Found::Failed(tr_args(
            "There's no rock or wood piece called {name}.",
            &[("name", &name)],
        ));
    };
    let recipe = debris::DebrisRecipe::new(kind, Environment::Forest);
    match crate::app::debris_model_in_memory(&recipe) {
        // Kept in `assets` under a model name of its own, so the part
        // showing it draws it.
        Ok(model) => {
            let path = format!("{DEBRIS_PICTURE}{name}.glb");
            let model = assets.insert(&path, model);
            Found::Ready(Subject::Model(path, model))
        }
        Err(err) => Found::Failed(err),
    }
}

/// Where a Rocks and wood picture's model is kept in memory.
const DEBRIS_PICTURE: &str = ":runtime/place-debris-picture/";

/// The path a built-in garden plant is shown by, after this:
/// `garden:Lavender`, also its id in the Place panel.
pub const GARDEN: &str = "garden:";

/// The built-in garden plant `path` names (`garden:Lavender`), its model
/// read from the editor's copy and kept only in memory.
fn garden_plant(path: &str, assets: &Assets) -> Found {
    let parts = match crate::app::garden_plant_parts(path) {
        Ok(parts) => parts,
        Err(err) => return Found::Failed(err),
    };
    let name = &path[GARDEN.len()..];
    if parts.len() == 1 {
        let (_, model) = parts.into_iter().next().expect("one");
        let shown = format!("{GARDEN_PICTURE}{name}.glb");
        let model = assets.insert(&shown, model);
        return Found::Ready(Subject::Model(shown, model));
    }
    // Potted: the pot and the plant standing in it, in a world of their
    // own.
    let mut world = World::new();
    let workspace = world.workspace();
    let Ok(holder) = world.create(ClassName::Model) else {
        return Found::Failed("no world".to_owned());
    };
    let _ = world.set_parent(holder, Some(workspace));
    for (k, (standing, model)) in parts.into_iter().enumerate() {
        let shown = format!("{GARDEN_PICTURE}{name}-{k}.glb");
        let model = assets.insert(&shown, model);
        let [x, y, z] = model.size;
        let [cx, cy, cz] = model.center;
        let Ok(id) = world.create(ClassName::MeshPart) else {
            continue;
        };
        for (property, value) in [
            ("MeshId", Value::String(shown)),
            ("Size", Value::Vector3(Vector3::new(x, y, z))),
            (
                "Position",
                Value::Vector3(Vector3::new(cx, cy + standing.lift, cz)),
            ),
            ("Anchored", Value::Bool(true)),
        ] {
            let _ = world.set_property(id, property, value);
        }
        let _ = world.set_parent(id, Some(holder));
    }
    Found::Ready(Subject::Instances(Box::new(world), holder))
}

/// Where a garden plant picture's model is kept in memory.
const GARDEN_PICTURE: &str = ":runtime/place-garden-picture/";

/// An asset alone in a world of its own.
pub enum Subject {
    /// Instances: the world, and the one holding them (in its Workspace).
    Instances(Box<World>, InstanceId),
    /// Instances a generator made (a street kit piece's pieces; a built-in
    /// vehicle's, with none), and the generators that made them: their
    /// models stay in the assets they were made with only while it's
    /// kept. Seen from the front (-Z) on a lighter backdrop.
    Made(
        Box<World>,
        InstanceId,
        // Only kept (never read): dropped, it takes its models with it.
        #[allow(dead_code)] Box<axcenity_procedural::Generators>,
    ),
    /// A model file (its `MeshId`), shown as one MeshPart.
    Model(String, Arc<Model>),
}

impl Subject {
    /// Puts it on show in `viewer`, framed. False if it has no part to see.
    pub fn show_in(&self, viewer: &mut ObjectViewer) -> bool {
        // Every piece is seen from its front three-quarter: its front faces
        // -Z (the way a dropped piece turns its back, +Z, to a wall), or the
        // way its top object's `FrontTurn` says. A street piece or a
        // vehicle against a lighter backdrop, so its thin dark poles stand
        // out.
        let street = matches!(self, Subject::Made(..));
        let (yaw, pitch) = ObjectViewer::START_TURN;
        viewer.set_start_turn(Some((yaw + 180.0 - self.front_turn(), pitch)));
        // A rock or log under brighter light too, so its shaded sides
        // don't go black at tile size.
        let debris = matches!(self, Subject::Model(path, _)
            if path.starts_with(DEBRIS_PICTURE) || path.starts_with(GARDEN_PICTURE));
        viewer.set_bright(street || debris);
        match self {
            Subject::Instances(world, id) | Subject::Made(world, id, _) => {
                viewer.show_instance(world, *id)
            }
            Subject::Model(path, model) => viewer.show_model(path, model),
        }
    }

    /// The degrees about Y its top object's `FrontTurn` turns its front to
    /// -Z by (0 without one).
    fn front_turn(&self) -> f32 {
        let Subject::Instances(world, holder) = self else {
            return 0.0;
        };
        world
            .get(*holder)
            .into_iter()
            .flat_map(|holder| holder.children().iter().copied())
            .chain([*holder])
            .find_map(|id| world.get(id)?.attribute("FrontTurn")?.as_number())
            .map_or(0.0, |degrees| degrees as f32)
    }

    /// The part of it a tile picture frames, and from where, when not
    /// all of it from the first view: the top of a utility pole, a
    /// streetlight or a tall sign (its crossarm, lamp or sign face), since
    /// whole they're thin sticks at tile size; curb paint's words, seen
    /// straight on. Its live view still shows all of it.
    pub fn picture_view(&self) -> Option<PictureView> {
        let Subject::Made(world, id, _) = self else {
            return None;
        };
        let Some(Value::String(piece)) = world.get(*id)?.property("Piece") else {
            return None;
        };
        let kit = axcenity_procedural::street_kit::KIT
            .iter()
            .find(|kit| kit.name == piece.as_str())?;
        let fixture = axcenity_procedural::street_kit::make(piece)?;
        let model = fixture.model()?;
        let (center, size) = (Vec3::from(model.center), Vec3::from(model.size));
        let (low, high) = (center - size / 2.0, center + size / 2.0);
        if piece.starts_with("CurbPaint") {
            // Its words, in the middle of its length, from the street.
            let half = (size.x / 2.0).min(1.6);
            return Some(PictureView {
                low: low.with_x(center.x - half),
                high: high.with_x(center.x + half),
                turn: Some((180.0, 6.0)),
            });
        }
        if piece.as_str() == "StreetLightCobraHeadPlate" {
            // Its foot (at the origin), so it shows the bare base plate
            // and its bolts the plain cobra-head has a cover over.
            let half = 1.6;
            return Some(PictureView {
                low: Vec3::new(-half, low.y, -half),
                high: Vec3::new(half, low.y + half * 2.0, half),
                turn: None,
            });
        }
        let tall = !fixture.points.is_empty()
            || kit.group == "Streetlights"
            || matches!(piece.as_str(), "LotLight" | "ArrivalSign" | "BusStopSign");
        if !tall {
            return None;
        }
        let side = (size.x.max(size.z) * 1.5).min(size.y);
        Some(PictureView {
            low: low.with_y(high.y - side),
            high,
            turn: None,
        })
    }
}

/// What a tile picture frames ([`Subject::picture_view`]): the box from
/// `low` to `high`, from the first view or from `turn` (yaw and pitch,
/// degrees, as `ObjectViewer::set_start_turn`'s).
pub struct PictureView {
    pub low: Vec3,
    pub high: Vec3,
    pub turn: Option<(f32, f32)>,
}

/// How far [`subject`] got.
pub enum Found {
    Ready(Subject),
    /// Its model is being read in the background: ask again.
    Loading,
    /// Why it can't be shown.
    Failed(String),
}

/// The asset of `kind` at `path` (a built-in prop's name) alone in a world
/// of its own, read with `assets`. A material is on a ball, where its
/// shading reads best. With `wait`, a model file is read here and now (on
/// a thread of its own); otherwise it's asked for in the background and
/// this says [`Found::Loading`] until it's there.
pub fn subject(kind: AssetKind, path: &str, assets: &Assets, wait: bool) -> Found {
    let name = path.rsplit('/').next().unwrap_or(path);
    match kind {
        AssetKind::Prop if path.starts_with(STREET_PIECE) => {
            street_piece(&path[STREET_PIECE.len()..], assets)
        }
        AssetKind::Prop if path.starts_with(VEHICLE) => vehicle(&path[VEHICLE.len()..], assets),
        AssetKind::Prop if path.starts_with(DEBRIS) => debris_piece(&path[DEBRIS.len()..], assets),
        AssetKind::Prop if path.starts_with(GARDEN) => garden_plant(path, assets),
        AssetKind::Prop => match PROPS.iter().find(|prop| prop.name == path) {
            Some(prop) => prefab(prop.prefab, prop.name),
            None => Found::Failed(tr_args(
                "There's no prop called {name}.",
                &[("name", &path)],
            )),
        },
        AssetKind::Prefab => match assets.read_file(path) {
            Ok(bytes) => prefab(
                &String::from_utf8_lossy(&bytes),
                name.trim_end_matches(PREFAB_SUFFIX),
            ),
            Err(err) => Found::Failed(err),
        },
        AssetKind::Material => {
            let mut world = World::new();
            let ball = world.create(ClassName::Part).expect("not a service");
            let _ = world.set_name(
                ball,
                name.trim_end_matches(axcenity_assets::MATERIAL_SUFFIX),
            );
            let _ = world.set_property(ball, "Shape", Value::PartType(PartType::Ball));
            let _ = world.set_property(ball, "Size", Value::Vector3(Vector3::new(4.0, 4.0, 4.0)));
            let _ = world.set_property(ball, "MaterialVariant", Value::String(path.to_owned()));
            let _ = world.set_property(ball, "Color", Value::Color3(Color3::new(1.0, 1.0, 1.0)));
            let workspace = world.workspace();
            let _ = world.set_parent(ball, Some(workspace));
            Found::Ready(Subject::Instances(Box::new(world), ball))
        }
        AssetKind::Model => {
            let model = if wait {
                assets
                    .model_blocking(path)
                    .map_or(Slot::Failed, Slot::Ready)
            } else {
                assets.model_slot(path)
            };
            match model {
                Slot::Ready(model) => Found::Ready(Subject::Model(path.to_owned(), model)),
                Slot::Loading => Found::Loading,
                Slot::Failed => Found::Failed(tr("The model didn't load.").to_owned()),
            }
        }
        _ => Found::Failed(tr("It has no 3D look.").to_owned()),
    }
}

/// The street kit piece `piece` standing alone at its real size, its foot
/// at the middle of the world, made by generators of its own with `assets`.
fn street_piece(piece: &str, assets: &Assets) -> Found {
    use axcenity_procedural::street_kit;
    let Some(model) = street_kit::make(piece).and_then(|fixture| fixture.model()) else {
        return Found::Failed(tr_args(
            "There's no street piece called {name}.",
            &[("name", &piece)],
        ));
    };
    let mut world = World::new();
    let id = world
        .create(ClassName::StreetFixture)
        .expect("not a service");
    let [x, y, z] = model.center;
    let [w, h, d] = model.size;
    for (property, value) in [
        ("Piece", Value::String(piece.to_owned())),
        ("Position", Value::Vector3(Vector3::new(x, y, z))),
        ("Size", Value::Vector3(Vector3::new(w, h, d))),
    ] {
        let _ = world.set_property(id, property, value);
    }
    let _ = world.set_name(id, piece);
    let workspace = world.workspace();
    let _ = world.set_parent(id, Some(workspace));
    let mut generators = Box::new(axcenity_procedural::Generators::default());
    let problems = generators.make_only(&mut world, assets, id);
    if axcenity_core::spline::made_children(&world, id).is_empty() {
        return Found::Failed(
            problems
                .into_iter()
                .next()
                .unwrap_or_else(|| tr("It has no part to look at.").to_owned()),
        );
    }
    Found::Ready(Subject::Made(Box::new(world), id, generators))
}

/// Prefab file `text`, its Instances in a Model named `name`.
fn prefab(text: &str, name: &str) -> Found {
    let mut world = World::new();
    let model = world.create(ClassName::Model).expect("not a service");
    let _ = world.set_name(model, name);
    let workspace = world.workspace();
    let _ = world.set_parent(model, Some(workspace));
    match axcenity_project::parse_prefab(text, &mut world, model) {
        Ok(_) => Found::Ready(Subject::Instances(Box::new(world), model)),
        Err(err) => Found::Failed(err.to_string()),
    }
}

/// Which asset a live view shows: its source's folder (empty for a
/// built-in prop), its path there, and its kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub root: PathBuf,
    pub path: String,
    pub kind: AssetKind,
    /// What its tile says.
    pub name: String,
}

enum State {
    Loading,
    Ready,
    Failed(String),
}

/// How fast the tooltip's view turns, in points of drag a second.
const TURN_SPEED: f32 = 70.0;
/// The tooltip's view, points.
pub const HOVER_SIDE: f32 = 220.0;

/// The live view (see the module docs).
pub struct Look {
    viewer: ObjectViewer,
    shown: Option<Shown>,
    state: State,
    /// The shown asset's own assets.
    assets: Assets,
    renderer: Option<Receiver<TextureRenderer>>,
    has_renderer: bool,
    /// What the Quick Look window shows, while it's open.
    quick: Option<Shown>,
    /// When the tooltip's view last turned, so it turns by time.
    turned: Option<Instant>,
    /// Where the shown asset's tile picture found it (`Pictures::fit`):
    /// the first view comes in on it as the picture did.
    fit: Option<DrawnFit>,
    /// The asset on show, kept while it is: a street piece's models are
    /// in [`Self::assets`] only while the generators that made them are.
    kept: Option<Subject>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            viewer: ObjectViewer::default(),
            shown: None,
            state: State::Loading,
            assets: Assets::default(),
            renderer: None,
            has_renderer: false,
            quick: None,
            turned: None,
            fit: None,
            kept: None,
        }
    }
}

/// How much further back than its tile picture a live view stands
/// (`ObjectViewer::set_drawn_room`): what's drawn fills about seven tenths
/// of it rather than nearly all.
const LIVE_ROOM: f32 = 1.2;

impl Look {
    /// Where the next asset [`Self::show`]n was found in its tile picture
    /// (`Pictures::fit`), so a grass clump fills the live view as it fills
    /// its tile. Set before each `show`; a fit that arrives while the
    /// asset is on show puts the view back to its first one, once.
    pub fn set_fit(&mut self, fit: Option<DrawnFit>) {
        if matches!(self.state, State::Ready) {
            self.viewer.set_drawn_fit(fit.clone());
        }
        self.fit = fit;
    }

    /// Shows `asset`, if it isn't already, and reads it on (a model
    /// that's loading). Starts making the renderer the first time.
    pub fn show(&mut self, ctx: &egui::Context, render_state: &RenderState, asset: &Shown) {
        if self.renderer.is_none() && !self.has_renderer {
            let (send, receive) = mpsc::channel();
            let (device, queue) = (render_state.device.clone(), render_state.queue.clone());
            let ctx = ctx.clone();
            let started = std::thread::Builder::new()
                .name("asset look renderer".to_owned())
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
        if self.shown.as_ref() != Some(asset) {
            self.kept = None;
            // Its source's assets, fresh, so the last asset's files go.
            self.assets = if asset.root.as_os_str().is_empty() {
                Assets::new(Path::new("no project"))
            } else {
                Assets::new(&asset.root)
            };
            let ctx = ctx.clone();
            self.assets
                .load_textures_in_background(move || ctx.request_repaint());
            self.shown = Some(asset.clone());
            self.state = State::Loading;
            self.viewer.set_floor(true);
            self.viewer.set_sky(false);
            self.viewer.set_drawn_room(LIVE_ROOM);
        }
        if matches!(self.state, State::Loading) {
            self.state = match subject(asset.kind, &asset.path, &self.assets, false) {
                Found::Ready(subject) => {
                    if subject.show_in(&mut self.viewer) {
                        self.viewer.set_drawn_fit(self.fit.clone());
                        self.kept = Some(subject);
                        State::Ready
                    } else {
                        State::Failed(tr("It has no part to look at.").to_owned())
                    }
                }
                Found::Loading => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                    State::Loading
                }
                Found::Failed(why) => State::Failed(why),
            };
        }
    }

    /// Whether its renderer is made, so a view can be drawn without
    /// waiting.
    pub fn ready_to_draw(&self) -> bool {
        self.has_renderer
    }

    /// The tooltip's view: `HOVER_SIDE` square, turning by itself.
    pub fn hover_view(&mut self, ui: &mut egui::Ui, render_state: &RenderState) {
        let now = Instant::now();
        let seconds = self
            .turned
            .map_or(0.0, |then| now.duration_since(then).as_secs_f32().min(0.1));
        self.turned = Some(now);
        if matches!(self.state, State::Ready) {
            self.viewer.orbit(egui::vec2(-seconds * TURN_SPEED, 0.0));
            ui.ctx().request_repaint();
        }
        self.body(ui, render_state, egui::Vec2::splat(HOVER_SIDE), false);
    }

    /// The view, or a spinner or why there's none, `size` points.
    fn body(
        &mut self,
        ui: &mut egui::Ui,
        render_state: &RenderState,
        size: egui::Vec2,
        interact: bool,
    ) {
        match &self.state {
            State::Ready => {
                self.viewer
                    .view(ui, Some(render_state), &self.assets, size, interact);
            }
            State::Loading => {
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
                let spinner = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(24.0));
                ui.put(spinner, egui::Spinner::new());
            }
            State::Failed(why) => {
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    why,
                    egui::FontId::proportional(theme::type_scale::SMALL),
                    ui.visuals().weak_text_color(),
                );
            }
        }
    }

    /// The Quick Look window, while open: the asset with the Object
    /// Viewer's toolbar (frame, reset, lighting, floor, sky). Space or
    /// Escape closes it, and so does its ×.
    pub fn quick_window(&mut self, ctx: &egui::Context, render_state: Option<&RenderState>) {
        let (Some(render_state), Some(shown)) = (render_state, self.quick.clone()) else {
            self.quick = None;
            return;
        };
        self.show(ctx, render_state, &shown);
        let mut open = true;
        let title = tr_args("Quick Look: {name}", &[("name", &shown.name)]);
        // The shared tool window: its × and Escape (while it's on top and
        // nothing is being typed) close it, like every other tool window.
        widgets::tool_window(icons::EYE, &title)
            .id("asset quick look")
            .size(egui::vec2(520.0, 440.0))
            .min_width(240.0)
            .show(ctx, &mut open, |ui| {
                ui.horizontal(|ui| {
                    ui.weak(&shown.path);
                });
                if matches!(self.state, State::Ready) {
                    self.viewer.ui(ui, Some(render_state), &self.assets);
                } else {
                    let size = ui.available_size().max(egui::vec2(1.0, 1.0));
                    self.body(ui, render_state, size, true);
                }
            });
        if !open {
            self.quick = None;
        }
    }

    /// Opens the Quick Look window on `asset`.
    pub fn open_quick(&mut self, asset: Shown) {
        self.quick = Some(asset);
    }

    /// Opens the Quick Look window on `asset`, or closes it if it's open
    /// on `asset` already (Space again).
    pub fn toggle_quick(&mut self, asset: Shown) {
        if self.quick.as_ref() == Some(&asset) {
            self.quick = None;
        } else {
            self.quick = Some(asset);
        }
    }

    /// Closes the Quick Look window.
    pub fn close_quick(&mut self) {
        self.quick = None;
    }

    /// What the Quick Look window shows, while it's open.
    pub fn quick_shown(&self) -> Option<&Shown> {
        self.quick.as_ref()
    }

    /// Whether the Quick Look window is open.
    pub fn quick_open(&self) -> bool {
        self.quick.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples(project: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../samples/projects")
            .join(project)
    }

    #[test]
    fn props_prefabs_materials_and_models_have_a_3d_look() {
        for kind in [
            AssetKind::Prop,
            AssetKind::Model,
            AssetKind::Prefab,
            AssetKind::Material,
        ] {
            assert!(in_3d(kind), "{kind:?}");
        }
        for kind in [AssetKind::Image, AssetKind::Audio, AssetKind::Animation] {
            assert!(!in_3d(kind), "{kind:?}");
        }
    }

    /// A 4 × 2 × 1 block in a holder of its own; its `FrontTurn`, if any.
    fn block_subject(front_turn: Option<f64>) -> Subject {
        let mut world = World::new();
        let workspace = world.workspace();
        let holder = world.create(ClassName::Model).unwrap();
        world.set_parent(holder, Some(workspace)).unwrap();
        let part = world.create(ClassName::Part).unwrap();
        world
            .set_property(
                part,
                "Size",
                Value::Vector3(axcenity_core::Vector3::new(4.0, 2.0, 1.0)),
            )
            .unwrap();
        world.set_parent(part, Some(holder)).unwrap();
        if let Some(turn) = front_turn {
            world
                .set_attribute(part, "FrontTurn", Some(Value::Number(turn)))
                .unwrap();
        }
        Subject::Instances(Box::new(world), holder)
    }

    #[test]
    fn a_piece_is_seen_from_its_front_three_quarter_as_its_front_turn_says() {
        let mut viewer = ObjectViewer::default();
        assert!(block_subject(None).show_in(&mut viewer));
        let eye = viewer.camera().position;
        assert!(
            eye.z < -1.0 && eye.y > 0.0,
            "from the -Z front, above: {eye}"
        );
        assert!(
            eye.x.abs() > 0.5,
            "from a three-quarter, not straight on: {eye}"
        );
        // Made facing +Z: FrontTurn 180 says so, and it's seen from there.
        let mut viewer = ObjectViewer::default();
        assert!(block_subject(Some(180.0)).show_in(&mut viewer));
        let eye = viewer.camera().position;
        assert!(eye.z > 1.0, "from its +Z front: {eye}");
    }

    #[test]
    fn each_3d_asset_is_alone_in_a_world_of_its_own() {
        let mut viewer = ObjectViewer::default();
        let none = Assets::new(Path::new("no project"));
        let Found::Ready(tree) = subject(AssetKind::Prop, "Tree", &none, true) else {
            panic!("the Tree prop");
        };
        assert!(tree.show_in(&mut viewer));
        assert_eq!(viewer.title(), "Tree");

        let roads = Assets::new(samples("roads"));
        // Without waiting, a model is asked for in the background.
        roads.load_textures_in_background(|| {});
        let mut found = subject(AssetKind::Model, "assets/models/rock.glb", &roads, false);
        let started = Instant::now();
        while matches!(found, Found::Loading) {
            assert!(started.elapsed().as_secs() < 60, "it loads");
            std::thread::sleep(std::time::Duration::from_millis(10));
            found = subject(AssetKind::Model, "assets/models/rock.glb", &roads, false);
        }
        let Found::Ready(rock) = found else {
            panic!("the rock model");
        };
        assert!(rock.show_in(&mut viewer));
        assert_eq!(viewer.title(), "rock.glb");

        let scripts = Assets::new(samples("object-scripts"));
        let Found::Ready(door) = subject(
            AssetKind::Prefab,
            "assets/prefabs/Door.prefab.json",
            &scripts,
            true,
        ) else {
            panic!("the Door prefab");
        };
        assert!(door.show_in(&mut viewer));
        assert_eq!(viewer.title(), "Door");

        let Found::Ready(ball) = subject(
            AssetKind::Material,
            "assets/materials/Stone.material.json",
            &scripts,
            true,
        ) else {
            panic!("a material is a ball even before its file is read");
        };
        assert!(ball.show_in(&mut viewer));
        assert!(matches!(
            subject(AssetKind::Model, "assets/models/none.glb", &roads, true),
            Found::Failed(_)
        ));
        assert!(matches!(
            subject(
                AssetKind::Prefab,
                "assets/prefabs/none.prefab.json",
                &scripts,
                true
            ),
            Found::Failed(_)
        ));
    }

    #[test]
    fn space_opens_quick_look_and_space_on_the_same_asset_closes_it() {
        let mut look = Look::default();
        let rock = Shown {
            root: samples("roads"),
            path: "assets/models/rock.glb".to_owned(),
            kind: AssetKind::Model,
            name: "rock".to_owned(),
        };
        let tree = Shown {
            root: samples("roads"),
            path: "assets/models/tree.glb".to_owned(),
            kind: AssetKind::Model,
            name: "tree".to_owned(),
        };
        look.toggle_quick(rock.clone());
        assert!(look.quick_open());
        look.toggle_quick(tree);
        assert!(look.quick_open(), "another asset switches to it");
        look.toggle_quick(rock.clone());
        look.toggle_quick(rock);
        assert!(!look.quick_open());
    }
}
