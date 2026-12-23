//! Live detail in Sculpt mode: while a stroke goes on, the triangles
//! under the brush are split or merged toward a detail size (a share of
//! the brush), so the surface gets detail where the brush goes. Each time
//! the brush has gone its own radius, the places it went are refined and
//! the sculpt is made again from the new mesh; the stroke stays one undo
//! step. When making it again takes longer than a frame, the stroke goes
//! on without and refines once when it ends.

use std::sync::Arc;
use std::time::{Duration, Instant};

use axcenity_locale::tr;
use axcenity_mesh_edit::live_detail::Refined;
use axcenity_mesh_edit::sculpt::{Sculpt, SculptDab, SculptTool};
use axcenity_render::glam::Vec3;
use eframe::egui;

use super::ModelStudio;
use super::sculpt_layers::{drop_layers, merged_note};
use crate::responsive;

/// Refining mid-stroke stops once making the sculpt again takes longer.
const QUICK: Duration = Duration::from_millis(16);

/// Live detail's settings.
#[derive(Clone, Debug)]
pub struct LiveDetail {
    /// Whether strokes split and merge triangles as they go.
    pub on: bool,
    /// The edges' length under the brush, as a share of its radius.
    pub size: f32,
    /// The last time making the sculpt again took longer than a frame.
    slow: bool,
}

impl Default for LiveDetail {
    fn default() -> Self {
        Self {
            on: false,
            size: 0.25,
            slow: false,
        }
    }
}

/// What a stroke has left to refine.
#[derive(Debug, Default)]
pub(super) struct LiveStroke {
    /// Each dab (and mirrored copy) since the last refine: its middle,
    /// radius and detail size.
    places: Vec<(Vec3, f32, f32)>,
    /// How far the brush has gone since the last refine, in units.
    travelled: f32,
    last: Option<Vec3>,
    /// True once the stroke changed the triangles (it's an undo step then
    /// even if nothing moved).
    pub(super) refined: bool,
}

impl LiveDetail {
    /// True if `tool`'s strokes refine: not the brushes that drag (their
    /// vertices keep their hold), nor Mask, nor Restore (its shape to go
    /// back to is per vertex).
    fn works_with(&self, tool: SculptTool) -> bool {
        self.on && !tool.drags() && tool != SculptTool::Mask && tool != SculptTool::Restore
    }
}

impl ModelStudio {
    /// Before a dab: notes where it goes, and refines first if it's the
    /// stroke's first or the brush has gone its radius since the last.
    pub(super) fn live_detail_before(&mut self, dab: &SculptDab, symmetry: [bool; 3]) {
        let live = &self.sculpt.live;
        let Some(stroke) = &mut self.sculpt.stroke else {
            return;
        };
        let shapes = self
            .sculpt
            .cache
            .as_ref()
            .is_some_and(|cache| cache.sculpt.shapes_with(stroke.tool));
        if !live.works_with(stroke.tool) || !shapes {
            return;
        }
        let detail = dab.radius * live.size.clamp(0.02, 1.0);
        for (copy, _) in dab.mirrored(symmetry) {
            stroke.live.places.push((copy.center, copy.radius, detail));
        }
        let first = stroke.live.last.is_none();
        if let Some(last) = stroke.live.last {
            stroke.live.travelled += last.distance(dab.center);
        }
        stroke.live.last = Some(dab.center);
        if (first || stroke.live.travelled >= dab.radius) && !live.slow {
            stroke.live.travelled = 0.0;
            self.refine_live();
        }
    }

    /// Refines the places the stroke went since the last time, and makes
    /// the sculpt again from the new mesh. True if the triangles changed.
    pub(super) fn refine_live(&mut self) -> bool {
        let Some(stroke) = &mut self.sculpt.stroke else {
            return false;
        };
        let places = std::mem::take(&mut stroke.live.places);
        let (Some(doc), Some(cache)) = (&mut self.doc, &mut self.sculpt.cache) else {
            return false;
        };
        let Some(object) = doc.model.objects.get_mut(cache.object) else {
            return false;
        };
        let Some(mut live) = object
            .mesh
            .as_ref()
            .and_then(|mesh| cache.sculpt.live_mesh(mesh))
        else {
            return false;
        };
        let started = Instant::now();
        let mut changed = false;
        for (center, radius, detail) in places {
            changed |= live.refine(center, radius, detail);
        }
        if !changed {
            return false;
        }
        let Refined {
            mesh,
            mask,
            paint,
            hidden,
            regions,
        } = live.finish();
        let paint = paint
            .zip(cache.sculpt.vertex_paint())
            .map(|(values, paint)| paint.with_values(values));
        let mut sculpt = Sculpt::new(&mesh);
        sculpt.set_mask(&mask);
        sculpt.set_hidden(&hidden);
        // Each face is one triangle: the faces' regions are the triangles'.
        sculpt.set_regions(&regions);
        sculpt.set_show_regions(cache.sculpt.shows_regions());
        sculpt.set_vertex_paint(paint.clone());
        sculpt.set_stamp(&self.sculpt.brush.stamp);
        sculpt.set_vertex_brush(&self.sculpt.paint.brush());
        sculpt.begin_stroke();
        // The object takes the stroke so far; the undo step still goes
        // back to before it.
        object.vertex_paint = paint.map(Arc::new);
        object.mask = if mask.iter().any(|&m| m > 0.0) {
            mask
        } else {
            Vec::new()
        };
        object.regions = if regions.iter().any(|&r| r > 0) {
            regions
        } else {
            Vec::new()
        };
        if drop_layers(object) {
            self.sculpt.status = Some(merged_note(tr("Live detail")));
        }
        object.mesh = Some(mesh);
        object.detail = None;
        doc.selection.clear();
        cache.meshes = vec![[None, None]; sculpt.chunks().len()];
        cache.textures = vec![None; sculpt.chunks().len()];
        cache.sculpt = sculpt;
        stroke.live.refined = true;
        self.sculpt.live.slow = started.elapsed() > QUICK;
        true
    }

    /// The Live detail switch and size, under Detail.
    pub(super) fn live_detail_ui(&mut self, ui: &mut egui::Ui) {
        let live = &mut self.sculpt.live;
        ui.checkbox(&mut live.on, tr("Live detail"))
            .on_hover_text(tr(
                "Strokes split big triangles and merge small ones under the brush, so the \
             surface has detail where you sculpt (faces become triangles; uvs go)",
            ));
        if live.on {
            responsive::form(ui, "studio sculpt live detail", |ui| {
                ui.label(tr("Detail size")).on_hover_text(tr(
                    "How long the edges under the brush become, as a share of its size",
                ));
                let mut percent = live.size * 100.0;
                if ui
                    .add(egui::Slider::new(&mut percent, 5.0..=100.0).suffix(tr("% of brush")))
                    .changed()
                {
                    live.size = percent / 100.0;
                }
                ui.end_row();
            });
            if live.slow {
                ui.weak(tr(
                    "This model is big: detail is added when each stroke ends",
                ));
            }
        }
    }
}
