//! Match Photo (File ▸ Import; tool comparison stage 5): a site photo
//! over the Scene View, two red lines along edges that run along the
//! world's X axis, two blue along Z and a yellow origin on the ground,
//! dragged into place on the photo; Apply puts a Camera named "Photo
//! Match" where the photo was taken (`crate::photo_match`) and looks
//! through it, so the model is seen from the photo's own viewpoint with
//! the photo over it. `docs/editor/photo-match.md`.

use std::path::{Path, PathBuf};

use axcenity_core::units::METRES_PER_UNIT;
use axcenity_editor_kit::{lengths, number_math, numeric};
use axcenity_locale::{tr, tr_args};
use axcenity_render::glam::{Vec2, Vec3};

use super::*;
use crate::history::{self, Move, Place};
use crate::photo_match::{Lines, Match, solve};

/// The name of the Camera a match is put in.
pub(crate) const CAMERA_NAME: &str = "Photo Match";

/// The camera's height above the origin a new match starts with: eye
/// height, 1.6 m.
const EYE_HEIGHT: f32 = (1.6 / METRES_PER_UNIT) as f32;

/// The longest side a photo is shown at, in pixels: plenty for lining
/// up edges, and kind to the GPU's memory.
const LARGEST: u32 = 2048;

/// Roll past this many degrees is mentioned: the match is drawn level.
const ROLL_NOTE: f32 = 3.0;

/// The handles' radius, in points.
const HANDLE: f32 = 7.0;

/// The photo being matched.
struct Photo {
    path: PathBuf,
    texture: egui::TextureHandle,
    aspect: f32,
}

/// The Match Photo window and what's over the Scene View.
pub(super) struct PhotoMatch {
    open: bool,
    photo: Option<Photo>,
    pub(super) lines: Lines,
    /// How much of the photo shows over the scene, 0 to 1.
    opacity: f32,
    /// The photo's drawn over the Scene View (while the window is open or
    /// the view looks through the match's Camera).
    show: bool,
    /// The point of the model the yellow dot marks.
    pub(super) origin_at: Vec3,
    /// The Camera the last Apply put the match in.
    camera: Option<InstanceId>,
}

impl Default for PhotoMatch {
    fn default() -> Self {
        Self {
            open: false,
            photo: None,
            lines: Lines::starting(1.5, EYE_HEIGHT),
            opacity: 0.5,
            show: true,
            origin_at: Vec3::ZERO,
            camera: None,
        }
    }
}

/// A photo file as a texture no larger than [`LARGEST`] a side.
fn load_photo(ctx: &egui::Context, path: &Path) -> Result<Photo, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let mut image = image::load_from_memory(&bytes).map_err(|error| error.to_string())?;
    if image.width().max(image.height()) > LARGEST {
        image = image.resize(LARGEST, LARGEST, image::imageops::FilterType::Triangle);
    }
    let rgba = image.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let aspect = rgba.width() as f32 / rgba.height().max(1) as f32;
    let colour = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    let texture = ctx.load_texture("photo match", colour, egui::TextureOptions::LINEAR);
    Ok(Photo {
        path: path.to_owned(),
        texture,
        aspect,
    })
}

/// Where a photo `aspect` wide is drawn in the Scene View's `rect`: as
/// tall as the view, in its middle, so the view's field of view is the
/// photo's (a narrow view cuts off its sides).
pub(crate) fn photo_rect(rect: egui::Rect, aspect: f32) -> egui::Rect {
    egui::Rect::from_center_size(
        rect.center(),
        egui::vec2(rect.height() * aspect, rect.height()),
    )
}

/// A length box over `value` (units) in the unit lengths are shown in,
/// kept above `low`.
fn length_box(ui: &mut egui::Ui, value: &mut f32, low: f64) -> bool {
    let current = f64::from(*value);
    let mut edited = current;
    let drag = egui::DragValue::new(&mut edited)
        .range(low..=100_000.0)
        .speed(0.05)
        .max_decimals(2)
        .suffix(lengths::box_suffix());
    let (response, typed) = number_math::add_length(ui, drag, current);
    if let Some(change) = typed {
        edited = change.apply(current).max(low);
    }
    if edited != current {
        *value = edited as f32;
    }
    response.changed() || typed.is_some()
}

fn to_screen(photo: egui::Rect, point: Vec2) -> egui::Pos2 {
    photo.min + egui::vec2(point.x * photo.width(), point.y * photo.height())
}

fn to_photo(photo: egui::Rect, pos: egui::Pos2) -> Vec2 {
    let at = (pos - photo.min) / photo.size().max(egui::vec2(1.0, 1.0));
    Vec2::new(at.x.clamp(0.0, 1.0), at.y.clamp(0.0, 1.0))
}

impl EditorApp {
    /// File ▸ Import ▸ Match Photo…: opens the window (and asks for a
    /// photo when there's none yet).
    pub(in crate::app) fn open_photo_match(&mut self, ctx: &egui::Context) {
        self.photo_match.open = true;
        if self.photo_match.photo.is_none() {
            self.choose_match_photo(ctx);
        }
    }

    fn choose_match_photo(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .set_title(tr("Choose a photo to match"))
            .add_filter(tr("Photos"), &["jpg", "jpeg", "png", "webp", "tif", "tiff"])
            .pick_file()
        else {
            return;
        };
        self.set_match_photo(ctx, &path);
    }

    /// Shows `path` to match, with the lines where they start.
    pub(crate) fn set_match_photo(&mut self, ctx: &egui::Context, path: &Path) {
        match load_photo(ctx, path) {
            Ok(photo) => {
                let height = self.photo_match.lines.height;
                self.photo_match.lines = Lines::starting(photo.aspect, height);
                self.photo_match.photo = Some(photo);
                self.photo_match.show = true;
            }
            Err(error) => {
                self.output.error(format!(
                    "Could not open the photo {}: {error}",
                    path.display()
                ));
                self.toasts
                    .error(tr("Could not open the photo. Output says why."));
            }
        }
    }

    /// The match's Camera, while it's still in the world.
    fn match_camera(&self) -> Option<InstanceId> {
        self.photo_match.camera.filter(|&id| {
            self.world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::Camera)
        })
    }

    /// The bottom corner of the selection's box nearest the Scene View's
    /// camera: where a building's corner usually is.
    pub(super) fn selection_base_corner(&self) -> Option<Vec3> {
        let mut low = Vec3::splat(f32::INFINITY);
        let mut high = Vec3::splat(f32::NEG_INFINITY);
        for root in self.selection_roots() {
            for part in std::iter::once(root).chain(self.world.descendants(root)) {
                for (a, b) in axcenity_scene::part_box_edges(&self.world, part)
                    .into_iter()
                    .flatten()
                {
                    low = low.min(a).min(b);
                    high = high.max(a).max(b);
                }
            }
        }
        if !low.is_finite() || !high.is_finite() {
            return None;
        }
        let eye = self.viewport.render_camera().position;
        [
            Vec3::new(low.x, low.y, low.z),
            Vec3::new(high.x, low.y, low.z),
            Vec3::new(low.x, low.y, high.z),
            Vec3::new(high.x, low.y, high.z),
        ]
        .into_iter()
        .min_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)))
    }

    /// The match for the lines as drawn, placed at the point the dot marks.
    pub(super) fn placed_match(&self) -> Result<Match, crate::photo_match::Problem> {
        let origin = self.photo_match.origin_at;
        solve(&self.photo_match.lines).map(|found| Match {
            position: found.position + origin,
            ..found
        })
    }

    /// The Match Photo window, while it's open.
    pub(super) fn photo_match_window(&mut self, ctx: &egui::Context) {
        if !self.photo_match.open {
            return;
        }
        let palette = theme::palette(ctx);
        let solved = self.placed_match();
        let corner = self.selection_base_corner();
        let matched = self.match_camera().is_some();
        let looking = matched && self.looking_through() == self.photo_match.camera;
        let mut open = true;
        let mut choose = false;
        let mut apply = false;
        let mut turned = false;
        let state = &mut self.photo_match;
        // By the screen's right edge, over the side panels: the photo and
        // its lines fill the Scene View.
        let at = ctx.content_rect().right_top() + egui::vec2(-16.0, 72.0);
        widgets::tool_window(icons::CAMERA, tr("Match Photo"))
            .fit(340.0)
            .placed(egui::Align2::RIGHT_TOP, at)
            .show(ctx, &mut open, |ui| {
                ui.horizontal_wrapped(|ui| {
                    match &state.photo {
                        Some(photo) => {
                            let name = photo
                                .path
                                .file_name()
                                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                            ui.label(egui::RichText::new(name).strong());
                            if ui.button(tr("Change…")).clicked() {
                                choose = true;
                            }
                        }
                        None => {
                            if ui
                                .button(theme::with_icon(icons::IMAGE, tr("Choose Photo…")))
                                .clicked()
                            {
                                choose = true;
                            }
                        }
                    }
                });
                ui.label(
                    egui::RichText::new(tr(
                        "Drag the red lines along two edges that run one way (a wall's top and bottom), the blue lines along two edges at right angles to them, and the yellow dot to a corner on the ground: the world's origin.",
                    ))
                    .color(palette.text_weak),
                );
                ui.add_space(4.0);
                egui::Grid::new("photo match settings")
                    .num_columns(2)
                    .spacing([8.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(tr("Camera height"))
                            .on_hover_text(tr("How high the camera was above the yellow dot when the photo was taken: about 1.6 m for a photo taken standing."));
                        length_box(ui, &mut state.lines.height, 0.01);
                        ui.end_row();

                        ui.label(tr("Dot at"))
                            .on_hover_text(tr("The point of the model the yellow dot marks on the photo, such as a building's corner at the ground."));
                        ui.horizontal(|ui| {
                            let origin = &mut state.origin_at;
                            for value in [&mut origin.x, &mut origin.y, &mut origin.z] {
                                length_box(ui, value, -100_000.0);
                            }
                        });
                        ui.end_row();

                        ui.label("");
                        if ui
                            .add_enabled(corner.is_some(), egui::Button::new(tr("Selection's Corner")))
                            .on_hover_text(tr("Put the dot's point at the bottom corner of the selection nearest the view."))
                            .on_disabled_hover_text(tr("Select the building first."))
                            .clicked()
                            && let Some(corner) = corner
                        {
                            state.origin_at = corner;
                        }
                        ui.end_row();

                        ui.label(tr("Photo"));
                        let mut percent = state.opacity * 100.0;
                        if numeric::slider(ui, "photo opacity", &mut percent, 0.0..=100.0, "%")
                            .changed()
                        {
                            state.opacity = percent / 100.0;
                        }
                        ui.end_row();
                    });
                ui.horizontal_wrapped(|ui| {
                    widgets::toggle(ui, &mut state.show);
                    ui.label(tr("Show photo"));
                    if ui
                        .button(theme::with_icon(icons::ARROW_CLOCKWISE, tr("Turn Axes")))
                        .on_hover_text(tr(
                            "Turn the world a quarter round the origin, for when the model faces the wrong way in the photo.",
                        ))
                        .clicked()
                    {
                        state.lines.turn = (state.lines.turn + 1) % 4;
                        turned = true;
                    }
                    if ui
                        .button(theme::with_icon(icons::ARROW_COUNTER_CLOCKWISE, tr("Reset Lines")))
                        .clicked()
                    {
                        let aspect = state.photo.as_ref().map_or(1.5, |p| p.aspect);
                        state.lines = Lines::starting(aspect, state.lines.height);
                    }
                });
                ui.add_space(4.0);
                match solved {
                    Ok(found) => {
                        ui.label(tr_args(
                            "Field of view {degrees}°",
                            &[("degrees", &format!("{:.1}", found.field_of_view))],
                        ));
                        if looking {
                            ui.label(
                                egui::RichText::new(tr(
                                    "If the model faces the wrong way, press Turn Axes until it matches.",
                                ))
                                .color(palette.text_weak),
                            );
                        }
                        if found.roll.abs() > ROLL_NOTE {
                            ui.label(
                                egui::RichText::new(tr(
                                    "The lines say the photo is tilted sideways. The match is drawn level, so check the lines follow their edges.",
                                ))
                                .color(palette.warning),
                            );
                        }
                    }
                    Err(problem) => {
                        ui.label(egui::RichText::new(tr(problem.advice())).color(palette.warning));
                    }
                }
                ui.add_space(4.0);
                let can = state.photo.is_some() && solved.is_ok();
                if ui
                    .add_enabled(
                        can,
                        egui::Button::new(theme::with_icon(icons::CHECK, tr("Apply to Camera"))),
                    )
                    .on_hover_text(tr(
                        "Put a Camera named Photo Match where the photo was taken and look through it, with the photo over the scene.",
                    ))
                    .clicked()
                {
                    apply = true;
                }
            });
        if choose {
            self.choose_match_photo(ctx);
        }
        // Turning while looking through the match shows the turn at once.
        if (apply || (turned && looking))
            && let Ok(found) = self.placed_match()
        {
            self.apply_photo_match(found);
        }
        if !open {
            self.photo_match.open = false;
        }
    }

    /// Puts the match in its Camera (a new one in the Workspace the first
    /// time), as one undo step, and looks through it.
    pub(crate) fn apply_photo_match(&mut self, found: Match) {
        if self.playing() {
            return;
        }
        let (position, orientation) =
            axcenity_scene::FlyCamera::looking_at(found.position, found.position + found.forward)
                .view();
        let properties = [
            ("Position", Value::Vector3(position)),
            ("Orientation", Value::Vector3(orientation)),
            ("FieldOfView", Value::Number(f64::from(found.field_of_view))),
        ];
        let id = match self.match_camera() {
            Some(id) => {
                if self.looking_through() == Some(id) {
                    self.stop_looking_through();
                }
                self.history.seal();
                self.change(
                    id,
                    Field::Property("Position"),
                    "Match Photo".to_owned(),
                    properties
                        .into_iter()
                        .map(|(name, value)| Edit::Property(name, value))
                        .collect(),
                );
                self.history.seal();
                id
            }
            None => {
                let Ok(id) = self.world.create(ClassName::Camera) else {
                    return;
                };
                let _ = self.world.set_name(id, CAMERA_NAME);
                for (name, value) in properties {
                    let _ = self.world.set_property(id, name, value);
                }
                let workspace = self.world.workspace();
                let index = self.world.get(workspace).map_or(0, |w| w.children().len());
                let place = Place {
                    parent: workspace,
                    index,
                };
                if history::put(&mut self.world, id, Some(place)).is_err() {
                    let _ = self.world.destroy(id);
                    return;
                }
                self.history.record_tree(
                    &mut self.world,
                    "Match Photo".to_owned(),
                    vec![Move {
                        id,
                        before: None,
                        after: Some(place),
                    }],
                );
                id
            }
        };
        self.photo_match.camera = Some(id);
        self.look_through(id);
        self.output.info(format!(
            "Matched the photo: Camera {CAMERA_NAME} at {:.1}, {:.1}, {:.1}, field of view {:.1}°.",
            found.position.x, found.position.y, found.position.z, found.field_of_view
        ));
    }

    /// The photo over the Scene View in `rect`, and while the window is
    /// open its lines and handles to drag.
    pub(in crate::app) fn photo_match_viewport(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        let state = &self.photo_match;
        let through = state.camera.is_some() && self.looking_through() == state.camera;
        let Some(photo) = state
            .photo
            .as_ref()
            .filter(|_| state.open || (through && state.show))
        else {
            return;
        };
        let place = photo_rect(rect, photo.aspect);
        let painter = ctx
            .layer_painter(egui::LayerId::new(
                egui::Order::Background,
                egui::Id::new("photo match"),
            ))
            .with_clip_rect(rect);
        if state.show {
            let alpha = (state.opacity.clamp(0.0, 1.0) * 255.0) as u8;
            painter.image(
                photo.texture.id(),
                place,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::from_white_alpha(alpha),
            );
        }
        if !state.open {
            return;
        }
        let lines = state.lines;
        let pairs = [
            (lines.x[0], theme::overlay::AXIS_X),
            (lines.x[1], theme::overlay::AXIS_X),
            (lines.z[0], theme::overlay::AXIS_Z),
            (lines.z[1], theme::overlay::AXIS_Z),
        ];
        for ([a, b], colour) in pairs {
            let (a, b) = (to_screen(place, a), to_screen(place, b));
            // Faintly on across the photo, so it can be laid along an
            // edge's whole length.
            let along = (b - a).normalized() * place.width().max(place.height()) * 2.0;
            painter.line_segment(
                [a - along, b + along],
                egui::Stroke::new(1.0, colour.gamma_multiply(0.35)),
            );
            painter.line_segment([a, b], egui::Stroke::new(2.0, colour));
        }
        // The handles: each end of each line, then the origin.
        let mut points: Vec<(Vec2, egui::Color32)> = pairs
            .iter()
            .flat_map(|([a, b], colour)| [(*a, *colour), (*b, *colour)])
            .collect();
        points.push((lines.origin, theme::overlay::HOVER));
        let mut moved = Vec::new();
        for (index, (point, colour)) in points.iter().enumerate() {
            let at = to_screen(place, *point);
            let response = egui::Area::new(egui::Id::new(("photo match handle", index)))
                .order(egui::Order::Middle)
                .fixed_pos(at - egui::vec2(HANDLE, HANDLE))
                .constrain(false)
                .show(ctx, |ui| {
                    let (handle, response) = ui.allocate_exact_size(
                        egui::vec2(HANDLE * 2.0, HANDLE * 2.0),
                        egui::Sense::drag(),
                    );
                    let hot = response.hovered() || response.dragged();
                    ui.painter().circle(
                        handle.center(),
                        if hot { HANDLE } else { HANDLE - 2.0 },
                        colour.gamma_multiply(if hot { 1.0 } else { 0.85 }),
                        egui::Stroke::new(1.5, egui::Color32::BLACK),
                    );
                    response.on_hover_cursor(egui::CursorIcon::Grab)
                })
                .inner;
            if response.dragged()
                && let Some(pointer) = response.interact_pointer_pos()
            {
                moved.push((index, to_photo(place, pointer)));
            }
        }
        let lines = &mut self.photo_match.lines;
        for (index, point) in moved {
            match index {
                0..=3 => lines.x[index / 2][index % 2] = point,
                4..=7 => lines.z[(index - 4) / 2][index % 2] = point,
                _ => lines.origin = point,
            }
        }
    }
}
