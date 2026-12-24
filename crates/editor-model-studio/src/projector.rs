//! The Projector in Sculpt mode (ZBrush-style stage 6): an image over the
//! view that strokes go through. Its grey shapes what the shaping brushes
//! and Mask do (black holds them back), and Vertex Paint paints its colors.
//! It's placed by Alt-dragging in the view and sized, turned and faded in
//! the panel, as texture paint's stencil is (they're drawn the same way,
//! and **Use in Paint** hands it to texture paint as its stencil, to paint
//! onto the model's textures).

use std::sync::Arc;

use axcenity_locale::tr;
use axcenity_mesh_edit::paint::{BrushImage, ImageMode};
use axcenity_mesh_edit::sculpt::{SculptProjector, ToView};
use axcenity_render::glam::Vec2;
use eframe::egui;

use super::{ModelStudio, StudioAction};
use crate::responsive;
use crate::screen::Screen;
use crate::theme::{self, icons};
use crate::widgets;

/// The Projector's state.
pub struct ProjectorState {
    /// Its image and place on the view (a stencil's).
    pub image: Option<BrushImage>,
    /// Its grey shapes the shaping brushes and Mask.
    pub shape: bool,
    /// Vertex Paint paints its colors.
    pub color: bool,
    /// How much of it shows over the model, 0 to 1.
    pub see_through: f32,
    /// The texture it's drawn with, and its image's key.
    shown: Option<(egui::TextureHandle, u64)>,
}

impl Default for ProjectorState {
    fn default() -> Self {
        Self {
            image: None,
            shape: true,
            color: true,
            see_through: 0.35,
            shown: None,
        }
    }
}

impl ProjectorState {
    /// What the sculpt's strokes go through on `screen`, if it's on.
    pub(super) fn for_sculpt(&self, screen: &Screen) -> Option<SculptProjector> {
        let image = self.image.clone()?;
        if !self.shape && !self.color {
            return None;
        }
        let screen = *screen;
        Some(SculptProjector {
            image,
            to_view: ToView(Arc::new(move |p| {
                screen.point(p).map(|at| Vec2::new(at.x, at.y))
            })),
            shape: self.shape,
            color: self.color,
        })
    }
}

/// Puts `image` (a stencil) in the middle of `rect` if it has no place
/// yet, and moves it by an Alt-drag. True while Alt is held over the view
/// (the drag is the stencil's, not a stroke's).
pub(super) fn place_stencil(
    ui: &egui::Ui,
    response: &egui::Response,
    image: &mut BrushImage,
) -> bool {
    if !image.center.is_finite() {
        let middle = response.rect.center();
        image.center = Vec2::new(middle.x, middle.y);
    }
    let alt = ui.input(|input| input.modifiers.alt);
    if alt && response.dragged_by(egui::PointerButton::Primary) {
        let delta = response.drag_delta();
        image.center += Vec2::new(delta.x, delta.y);
    }
    alt && response.contains_pointer()
}

/// Draws `image` as a stencil over `rect`, turned, `see_through` of it
/// showing, with an outline. `shown` keeps its texture between frames.
pub(super) fn draw_stencil(
    ui: &egui::Ui,
    rect: egui::Rect,
    image: &BrushImage,
    see_through: f32,
    shown: &mut Option<(egui::TextureHandle, u64)>,
) {
    let key = image.image.key();
    if shown.as_ref().is_none_or(|(_, drawn)| *drawn != key) {
        let pixels = egui::ColorImage::from_rgba_unmultiplied(
            [image.image.width as usize, image.image.height as usize],
            image.image.rgba(),
        );
        let handle = ui
            .ctx()
            .load_texture("studio stencil", pixels, egui::TextureOptions::LINEAR);
        *shown = Some((handle, key));
    }
    let Some((handle, _)) = shown else {
        return;
    };
    let corners = image.stencil_corners().map(|c| egui::pos2(c.x, c.y));
    let tint = egui::Color32::from_white_alpha((see_through.clamp(0.0, 1.0) * 255.0) as u8);
    let mut mesh = egui::Mesh::with_texture(handle.id());
    for (corner, uv) in corners
        .iter()
        .zip([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
    {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: *corner,
            uv: egui::pos2(uv.0, uv.1),
            color: tint,
        });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    let painter = ui.painter_at(rect);
    painter.add(egui::Shape::mesh(mesh));
    let accent = theme::palette(ui.ctx()).accent;
    painter.add(egui::Shape::closed_line(
        corners.to_vec(),
        egui::Stroke::new(1.0, accent.gamma_multiply(0.6)),
    ));
}

/// A stencil's size and turn, in a form row each.
pub(super) fn stencil_size_ui(ui: &mut egui::Ui, image: &mut BrushImage) {
    ui.label(tr("Size"));
    ui.add(
        egui::DragValue::new(&mut image.width)
            .range(16.0..=4000.0)
            .suffix(tr(" pt wide")),
    );
    ui.end_row();
    ui.label(tr("Turn"));
    let mut degrees = image.turn.to_degrees();
    if ui
        .add(egui::Slider::new(&mut degrees, -180.0..=180.0).suffix("°"))
        .changed()
    {
        image.turn = degrees.to_radians();
    }
    ui.end_row();
}

impl ModelStudio {
    /// Reads a project image (its `bytes`) as the Projector's.
    pub fn use_projector_image(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let mut image = super::paint::brush_image(path, bytes)?;
        // Where the last one was, if there was one.
        if let Some(old) = &self.sculpt.projector.image {
            image.center = old.center;
            image.width = old.width;
            image.turn = old.turn;
        }
        self.sculpt.projector.image = Some(image);
        Ok(())
    }

    /// In the view: Alt-drag moves the Projector, which is drawn over the
    /// model. True while Alt is held (no stroke starts).
    pub(super) fn projector_in_view(&mut self, ui: &egui::Ui, response: &egui::Response) -> bool {
        let projector = &mut self.sculpt.projector;
        let Some(image) = &mut projector.image else {
            return false;
        };
        let held = place_stencil(ui, response, image);
        draw_stencil(
            ui,
            response.rect,
            image,
            projector.see_through,
            &mut projector.shown,
        );
        held
    }

    /// The Projector section of the Sculpt panel.
    pub(super) fn projector_ui(&mut self, ui: &mut egui::Ui, actions: &mut Vec<StudioAction>) {
        widgets::section_label(ui, tr("Projector"));
        let projector = &mut self.sculpt.projector;
        let shown = projector
            .image
            .as_ref()
            .map_or_else(|| tr("None").to_owned(), |image| image.path.clone());
        let mut use_in_paint = false;
        responsive::form(ui, "studio sculpt projector", |ui| {
            ui.label(tr("Image")).on_hover_text(tr(
                "An image over the view that strokes go through: its gray shapes them, and \
                 Vertex Paint takes its colors",
            ));
            egui::ComboBox::from_id_salt("studio sculpt projector image")
                .selected_text(shown.rsplit('/').next().unwrap_or(&shown).to_owned())
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(projector.image.is_none(), tr("None"))
                        .clicked()
                    {
                        projector.image = None;
                    }
                    for path in &self.images {
                        let name = path.rsplit('/').next().unwrap_or(path);
                        let picked = projector.image.as_ref().is_some_and(|i| &i.path == path);
                        if ui.selectable_label(picked, name).clicked() {
                            actions.push(StudioAction::ProjectorImage(path.clone()));
                        }
                    }
                });
            ui.end_row();
            if let Some(image) = &mut projector.image {
                stencil_size_ui(ui, image);
                ui.label(tr("See-through"))
                    .on_hover_text(tr("How much of it shows over the model"));
                ui.add(egui::Slider::new(&mut projector.see_through, 0.0..=1.0));
                ui.end_row();
            }
        });
        if projector.image.is_none() {
            return;
        }
        ui.checkbox(&mut projector.shape, tr("Shapes strokes"))
            .on_hover_text(tr(
                "Its gray sets how much brushes and Mask do: black holds them back, white lets \
                 them through",
            ));
        ui.checkbox(&mut projector.color, tr("Paints its colors"))
            .on_hover_text(tr(
                "Vertex Paint paints the image's colors in place of the brush's",
            ));
        responsive::toolbar(ui, |ui| {
            if ui
                .button(theme::with_icon(icons::CROSSHAIR, tr("Center")))
                .on_hover_text(tr("Back to the middle of the view"))
                .clicked()
                && let Some(image) = &mut projector.image
            {
                image.center = Vec2::NAN;
            }
            if ui
                .button(theme::with_icon(icons::PAINT_BRUSH, tr("Use in Paint")))
                .on_hover_text(tr(
                    "Paint mode's brush takes it as its stencil, to paint it onto the model's \
                     textures",
                ))
                .clicked()
            {
                use_in_paint = true;
            }
        });
        ui.weak(tr("Alt-drag in the view moves it."));
        if use_in_paint {
            self.projector_to_paint();
        }
    }

    /// Paint mode's brush takes the Projector as its stencil. False
    /// without one.
    pub fn projector_to_paint(&mut self) -> bool {
        let Some(image) = &self.sculpt.projector.image else {
            return false;
        };
        let mut image = image.clone();
        image.mode = ImageMode::Stencil;
        self.paint.brush.image = Some(image);
        true
    }
}
