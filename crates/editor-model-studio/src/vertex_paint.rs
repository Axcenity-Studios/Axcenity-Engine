//! Vertex Paint in Sculpt mode: the sculpt brushes paint color, roughness
//! and metalness onto the vertices, with or without moving the surface
//! (`mesh_edit::vertex_paint`). Its panel section picks what a stroke
//! changes; Fill, Clear and To Texture work on the whole object, each one
//! undo step. A stroke that only paints is one too ("Vertex Paint
//! Stroke").
//!
//! While an object has Vertex Paint, its sculpt chunks are drawn with it:
//! each chunk gets two small textures (color, and roughness and metalness)
//! with a cell per triangle (`Sculpt::painted_chunk`), since the renderer
//! draws no colors per vertex.

use axcenity_locale::{tr, tr_args};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axcenity_mesh_edit::sculpt::PaintedChunk;
use axcenity_mesh_edit::vertex_paint::{VertexBrush, VertexPaint};
use axcenity_mesh_edit::{DocObject, EditMesh};
use axcenity_render::TextureSource;
use eframe::egui;

use super::ModelStudio;
use crate::theme::{self, icons};
use crate::{responsive, widgets};

/// Painted chunks' texture keys, apart from the models' own.
static NEXT_TEXTURE: AtomicU64 = AtomicU64::new((1 << 62) + (1 << 61));

/// The map size To Texture paints a slot at that isn't painted yet.
const TO_TEXTURE_SIZE: u32 = 1024;

/// What a sculpt stroke changes, as the panel sets it. Each channel keeps
/// its value while it's off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintChannels {
    /// The brush moves the surface.
    pub shape: bool,
    pub color: bool,
    /// sRGB, 0 to 1.
    pub color_value: [f32; 3],
    pub roughness: bool,
    pub roughness_value: f32,
    pub metalness: bool,
    pub metalness_value: f32,
}

impl Default for PaintChannels {
    fn default() -> Self {
        Self {
            shape: true,
            color: false,
            color_value: [0.8, 0.25, 0.2],
            roughness: false,
            roughness_value: 0.5,
            metalness: false,
            metalness_value: 1.0,
        }
    }
}

impl PaintChannels {
    /// The sculpt's brush for these.
    pub fn brush(&self) -> VertexBrush {
        VertexBrush {
            shape: self.shape,
            color: self.color.then_some(self.color_value),
            roughness: self.roughness.then_some(self.roughness_value),
            metalness: self.metalness.then_some(self.metalness_value),
        }
    }
}

/// A painted chunk's texture.
pub(super) struct CellTexture {
    key: u64,
    size: u32,
    rgba: Vec<u8>,
}

impl CellTexture {
    fn shared(size: u32, rgba: Vec<u8>) -> Arc<dyn TextureSource> {
        Arc::new(CellTexture {
            key: NEXT_TEXTURE.fetch_add(1, Ordering::Relaxed),
            size,
            rgba,
        })
    }
}

impl TextureSource for CellTexture {
    fn key(&self) -> u64 {
        self.key
    }
    fn size(&self) -> (u32, u32) {
        (self.size, self.size)
    }
    fn rgba(&self) -> &[u8] {
        &self.rgba
    }
    /// Each texel is one corner's paint: never shrunk.
    fn exact(&self) -> bool {
        true
    }
}

/// A painted chunk's two textures: color, and roughness (red) with
/// metalness (green).
pub(super) fn chunk_textures(painted: &mut PaintedChunk) -> [Arc<dyn TextureSource>; 2] {
    let size = painted.size;
    [
        CellTexture::shared(size, std::mem::take(&mut painted.color)),
        CellTexture::shared(size, std::mem::take(&mut painted.surface)),
    ]
}

/// Vertex Paint for `object` with `mesh`, nothing painted yet: its first
/// face's material's own color, roughness and metalness everywhere.
pub(super) fn new_paint(object: &DocObject, mesh: &EditMesh) -> VertexPaint {
    let slot = (mesh.face_count() > 0).then(|| mesh.face(0).material as usize);
    let material = slot
        .and_then(|slot| object.materials.get(slot))
        .or(object.materials.first())
        .cloned()
        .unwrap_or_default();
    VertexPaint::of_material(mesh.vertex_count(), &material)
}

impl ModelStudio {
    /// Paints the whole active object with the panel's channels, where
    /// it isn't masked, as one undo step. False if nothing changed.
    pub fn fill_vertex_paint(&mut self) -> bool {
        let brush = self.sculpt.paint.brush();
        if !brush.paints() {
            self.sculpt.status =
                Some(tr("Turn on Color, Roughness or Metalness to fill").to_owned());
            return false;
        }
        let Some((doc, cache)) = self.sculpt_and_doc() else {
            return false;
        };
        let before = doc.snapshot();
        if cache.sculpt.vertex_paint().is_none() {
            let (Some(object), Some(mesh)) = (doc.model.objects.get(cache.object), doc.mesh())
            else {
                return false;
            };
            cache.sculpt.set_vertex_paint(Some(new_paint(object, mesh)));
        }
        cache.sculpt.set_vertex_brush(&brush);
        if !cache.sculpt.fill_vertex_paint() {
            return false;
        }
        cache.sculpt.take_painted();
        let paint = cache.sculpt.vertex_paint().cloned().map(Arc::new);
        if let Some(object) = doc.model.objects.get_mut(cache.object) {
            object.vertex_paint = paint;
        }
        doc.record(tr("Fill Vertex Paint"), before);
        cache.revision = doc.revision;
        self.sculpt.status = None;
        true
    }

    /// Takes all Vertex Paint off the active object, as one undo step.
    pub fn clear_vertex_paint(&mut self) -> bool {
        let Some(doc) = &mut self.doc else {
            return false;
        };
        let before = doc.snapshot();
        let Some(object) = doc.model.objects.get_mut(doc.active) else {
            return false;
        };
        if object.vertex_paint.take().is_none() {
            return false;
        }
        doc.record(tr("Clear Vertex Paint"), before);
        true
    }

    /// Puts the active object's Vertex Paint onto its texture paint, a
    /// layer on each painted map, as one undo step. How many layers it
    /// added, or why it couldn't.
    pub fn vertex_paint_to_texture(&mut self) -> Result<usize, String> {
        let doc = self.doc.as_mut().ok_or_else(|| tr("Open a model first"))?;
        let before = doc.snapshot();
        let added = doc
            .model
            .vertex_paint_to_texture(doc.active, TO_TEXTURE_SIZE)?;
        doc.record(tr("Vertex Paint to Texture"), before);
        Ok(added)
    }

    /// The Vertex Paint section of the Sculpt panel.
    pub(super) fn vertex_paint_ui(&mut self, ui: &mut egui::Ui) {
        widgets::section_label(ui, tr("Vertex Paint"));
        let channels = &mut self.sculpt.paint;
        responsive::form(ui, "studio vertex paint", |ui| {
            ui.label(tr("Shape"));
            ui.checkbox(&mut channels.shape, tr("Move the surface"))
                .on_hover_text(tr(
                    "Off: the brush only paints, Ctrl erases and Shift softens the paint",
                ));
            ui.end_row();
            ui.checkbox(&mut channels.color, tr("Color"))
                .on_hover_text(tr("Strokes paint this color"));
            ui.add_enabled_ui(channels.color, |ui| {
                ui.color_edit_button_rgb(&mut channels.color_value);
            });
            ui.end_row();
            ui.checkbox(&mut channels.roughness, tr("Roughness"))
                .on_hover_text(tr("Strokes paint how rough or shiny the surface is"));
            ui.add_enabled(
                channels.roughness,
                egui::Slider::new(&mut channels.roughness_value, 0.0..=1.0),
            );
            ui.end_row();
            ui.checkbox(&mut channels.metalness, tr("Metalness"))
                .on_hover_text(tr("Strokes paint how metal the surface is"));
            ui.add_enabled(
                channels.metalness,
                egui::Slider::new(&mut channels.metalness_value, 0.0..=1.0),
            );
            ui.end_row();
        });
        let brush = channels.brush();
        if brush.paints() && self.sculpt.brush.tool.drags() {
            ui.weak(tr("Grab brushes only move the surface; they don't paint."));
        } else if !brush.paints() && !brush.shape {
            ui.weak(tr(
                "Turn on Shape or a paint channel for strokes to do something.",
            ));
        }
        let painted = self
            .doc
            .as_ref()
            .and_then(|doc| doc.model.objects.get(doc.active))
            .is_some_and(|object| object.vertex_paint().is_some());
        let mut action = None;
        responsive::toolbar(ui, |ui| {
            if ui
                .add_enabled(
                    brush.paints(),
                    egui::Button::new(theme::with_icon(icons::PAINT_BUCKET, tr("Fill"))),
                )
                .on_hover_text(tr(
                    "Paint the whole object with these, where it isn't masked",
                ))
                .clicked()
            {
                action = Some(0);
            }
            if ui
                .add_enabled(
                    painted,
                    egui::Button::new(theme::with_icon(icons::ERASER, tr("Clear"))),
                )
                .on_hover_text(tr("Take all the Vertex Paint off"))
                .clicked()
            {
                action = Some(1);
            }
            if ui
                .add_enabled(
                    painted,
                    egui::Button::new(theme::with_icon(icons::IMAGE, tr("To Texture"))),
                )
                .on_hover_text(tr(
                    "Put the Vertex Paint onto the object's texture paint as a layer, \
                     which games draw (needs uvs)",
                ))
                .clicked()
            {
                action = Some(2);
            }
        });
        match action {
            Some(0) => {
                self.fill_vertex_paint();
            }
            Some(1) => {
                self.clear_vertex_paint();
            }
            Some(2) => {
                self.sculpt.status = Some(match self.vertex_paint_to_texture() {
                    Ok(layers) => tr_args(
                        "To Texture: {layers} layers added; see them in Paint mode",
                        &[("layers", &layers)],
                    ),
                    Err(why) => why,
                });
            }
            _ => {}
        }
        if painted {
            ui.weak(tr(
                "Vertex Paint shows here and in Bake; To Texture puts it where games see it.",
            ));
        }
    }
}
