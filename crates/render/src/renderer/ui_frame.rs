//! A frame's screen UI: made ready once ([`ScenePipeline::prepare_ui`]),
//! then drawn over a finished picture or, for a headset, by itself onto a
//! clear one that a panel in the world shows (`eye_panel.rs`).

use std::ops::Range;

use anyhow::{Context, Result};
use glyphon::Buffer;

use crate::draw_list::UiDrawItem;

use super::turned_text::TurnedPrep;
use super::types::ScenePipeline;
use super::ui_pass::{UiLayer, ui_layers};
use super::{SHEET_KEY, ui_vertices};

/// A list of screen UI ready to draw: its vertices are in the UI buffer
/// and its text is shaped.
pub(super) struct UiPrep {
    /// One per layer, drawn in order.
    layers: Vec<UiLayer>,
    /// The turned text sheet's underlines, first in the UI buffer.
    sheet_lines: Range<u32>,
    turned: TurnedPrep,
    /// Whether any rectangle, image or text is drawn.
    any: bool,
    /// The shaped text, which must live until it's drawn.
    _text: Vec<Buffer>,
}

impl UiPrep {
    /// Whether drawing it draws anything.
    pub(super) fn drawn(&self) -> bool {
        self.turned.drawn || self.any
    }
}

impl ScenePipeline {
    /// Makes `ui` ready to draw into a picture `viewport_size` pixels,
    /// with `fonts` the list's own. One list is ready at a time: the next
    /// call takes the UI buffer and the text over.
    pub(super) fn prepare_ui(
        &mut self,
        ui: &[UiDrawItem],
        fonts: &[crate::UiFont],
        viewport_size: (u32, u32),
    ) -> Result<UiPrep> {
        // In a web page the built-in fonts arrive after the start.
        let streamed = axcenity_platform::streamed::generation();
        if streamed != self.streamed_generation {
            self.streamed_generation = streamed;
            for face in crate::fonts::built_in_faces() {
                if let Some(data) = face.bytes()
                    && self.loaded_fonts.insert(crate::fonts::built_in_key(face))
                {
                    self.font_system.db_mut().load_font_data(data.to_vec());
                    self.fitted_sizes.clear();
                }
            }
        }
        for font in fonts {
            if self.loaded_fonts.insert(font.path.clone()) {
                self.font_system
                    .db_mut()
                    .load_font_data(font.data.as_ref().clone());
                // A new face can change what fits.
                self.fitted_sizes.clear();
            }
        }
        // UI is drawn in its list's order, layer by layer (see `ui_layers`).
        let layer_ranges = ui_layers(ui);
        let (text_buffers, text_lines, layers_with_text) =
            self.prepare_ui_text(ui, &layer_ranges, viewport_size)?;
        let turned = self.prepare_turned_text(ui, viewport_size)?;
        // The sheet's underlines go first in the buffer.
        let mut vertices = turned.lines.clone();
        let sheet_lines = 0..vertices.len() as u32;
        let mut layers = Vec::with_capacity(layer_ranges.len());
        for (index, range) in layer_ranges.iter().enumerate() {
            let start = vertices.len() as u32;
            vertices.extend(ui_vertices(ui, range.clone(), &text_lines, viewport_size));
            let rectangles = start..vertices.len() as u32;
            let images = self.ui_image_draws(
                ui,
                range.clone(),
                &turned.quads,
                viewport_size,
                &mut vertices,
            );
            layers.push(UiLayer {
                rectangles,
                images,
                text: layers_with_text[index],
            });
        }
        self.ensure_ui_capacity(vertices.len());
        if !vertices.is_empty() {
            self.queue
                .write_buffer(&self.ui_buffer, 0, bytemuck::cast_slice(&vertices));
        }
        Ok(UiPrep {
            layers,
            sheet_lines,
            turned,
            any: !vertices.is_empty() || !text_buffers.is_empty(),
            _text: text_buffers,
        })
    }

    /// Draws `ui`, the list last made ready, into `view`: over what's
    /// there, or with `clear` onto a clear picture (which is cleared even
    /// when there's nothing to draw). Drawn onto a clear picture its
    /// colors are left multiplied by how solid they are.
    pub(super) fn encode_ui(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        ui: &UiPrep,
        clear: bool,
    ) -> Result<()> {
        if ui.turned.drawn
            && let Some((sheet, _, _)) = &self.turned_text.sheet
        {
            let sheet_view = sheet.create_view(&wgpu::TextureViewDescriptor::default());
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("turned UI text"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    depth_slice: None,
                    view: &sheet_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });
            if !ui.sheet_lines.is_empty() {
                pass.set_pipeline(&self.ui_pipeline);
                pass.set_vertex_buffer(0, self.ui_buffer.slice(..));
                pass.draw(ui.sheet_lines.clone(), 0..1);
            }
            self.turned_text
                .renderer
                .render(&self.text_atlas, &self.turned_text.viewport, &mut pass)
                .context("could not render turned UI text")?;
        }

        if !ui.any && !clear {
            return Ok(());
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("UI overlay"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                depth_slice: None,
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: if clear {
                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            ..Default::default()
        });
        for (index, layer) in ui.layers.iter().enumerate() {
            if !layer.rectangles.is_empty() {
                pass.set_pipeline(&self.ui_pipeline);
                pass.set_vertex_buffer(0, self.ui_buffer.slice(..));
                pass.draw(layer.rectangles.clone(), 0..1);
            }
            if !layer.images.is_empty() {
                pass.set_vertex_buffer(0, self.ui_buffer.slice(..));
                for (key, start, count) in &layer.images {
                    let (pipeline, group) = if *key == SHEET_KEY {
                        let Some((_, group, _)) = &self.turned_text.sheet else {
                            continue;
                        };
                        (&self.ui_sheet_pipeline, group)
                    } else {
                        let Some(group) = self.ui_image_groups.get(key) else {
                            continue;
                        };
                        (&self.ui_image_pipeline, group)
                    };
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, group, &[]);
                    pass.draw(*start..*start + *count, 0..1);
                }
            }
            if layer.text {
                self.text_renderers[index]
                    .render(&self.text_atlas, &self.text_viewport, &mut pass)
                    .context("could not render UI text")?;
            }
        }
        Ok(())
    }
}
