//! The Paint Surfaces brush's frame, strokes and actions (the brush and its
//! Properties section are `surface_brush.rs`). One stroke, a Fill, a Clear
//! or a new layer is one undo step.

use axcenity_core::{InstanceId, World};
use axcenity_locale::{tr, tr_args};
use eframe::egui;

use super::EditorApp;
use crate::shortcuts::{self, Action};
use crate::surface_brush::{
    self, BrushAction, BrushLayer, Look, RADIUS_RANGE, RADIUS_STEP, Stroke,
};

impl EditorApp {
    /// The parts the brush paints: the selected ones (and the part a
    /// selected SurfacePaint or PaintLayer is in).
    pub(in crate::app) fn surface_brush_parts(&self) -> Vec<InstanceId> {
        let selection: Vec<InstanceId> = if self.selection.is_empty() {
            self.selected.into_iter().collect()
        } else {
            self.selection.clone()
        };
        surface_brush::parts(&self.world, &selection)
    }

    /// Whether the brush is on and has parts to paint: then the viewport's
    /// left button paints instead of selecting.
    pub(in crate::app) fn surface_brush_on(&self) -> bool {
        self.surface_brush.painting && !self.playing() && !self.surface_brush_parts().is_empty()
    }

    /// Turns the brush on or off (the ribbon's Paint Surfaces).
    pub(in crate::app) fn toggle_surface_brush(&mut self) {
        if self.surface_brush.painting {
            self.put_surface_brush_down();
        } else if !self.playing() {
            if self.surface_brush_parts().is_empty() {
                self.output
                    .warning("Paint Surfaces paints the selected parts: select a part first.");
                return;
            }
            self.surface_brush.painting = true;
        }
    }

    fn put_surface_brush_down(&mut self) {
        self.finish_surface_stroke();
        self.surface_brush.painting = false;
    }

    /// Runs every frame: puts the brush down when there's nothing to paint
    /// or the game is playing, and `[`, `]` and Escape while it's on.
    pub(in crate::app) fn surface_brush_frame(&mut self, ctx: &egui::Context) {
        if !self.surface_brush.painting {
            return;
        }
        if self.playing() || self.surface_brush_parts().is_empty() {
            self.put_surface_brush_down();
            return;
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let (smaller, bigger, escape) = ctx.input_mut(|input| {
            (
                shortcuts::consume(input, Action::BrushSmaller),
                shortcuts::consume(input, Action::BrushBigger),
                shortcuts::consume(input, Action::PutBrushDown),
            )
        });
        let radius = &mut self.surface_brush.radius;
        if smaller {
            *radius = (*radius / RADIUS_STEP).max(RADIUS_RANGE.0);
        }
        if bigger {
            *radius = (*radius * RADIUS_STEP).min(RADIUS_RANGE.1);
        }
        if escape {
            self.put_surface_brush_down();
        }
    }

    /// The brush over the Scene view in `rect`: its ring, and the stroke
    /// the left button paints.
    pub(in crate::app) fn surface_brush_viewport(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        if !self.surface_brush_on() {
            self.finish_surface_stroke();
            return;
        }
        let parts = self.surface_brush_parts();
        let (pressed, down, shift, alt, seconds, over, clicked) = ctx.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.modifiers.shift,
                input.modifiers.alt,
                input.stable_dt,
                input.pointer.hover_pos(),
                input.pointer.primary_clicked(),
            )
        });
        // Only over the Scene view itself, not a window or menu over it.
        let in_view = over.is_some_and(|pos| {
            rect.contains(pos)
                && ctx
                    .layer_id_at(pos)
                    .is_none_or(|layer| layer.order == egui::Order::Background)
        });
        let spot = in_view
            .then(|| {
                surface_brush::overlay(
                    ctx,
                    rect,
                    self.viewport.editing_view(rect),
                    &self.world,
                    &self.assets,
                    &parts,
                    &self.surface_brush,
                )
            })
            .flatten();
        // Alt+click picks up the look there (shared rule 17); Alt+drag
        // still turns the camera.
        if clicked
            && alt
            && in_view
            && self.surface_brush.stroke.is_none()
            && let Some(at) = over
        {
            self.pick_surface_look(rect, at);
            return;
        }
        if pressed && in_view && !alt && self.surface_brush.stroke.is_none() {
            self.surface_brush.stroke = Some(Stroke {
                before: self.world.clone(),
                path: None,
                radius: 1.0,
                held: 0.0,
                erase: shift,
                changed: false,
            });
        }
        let Some(mut stroke) = self.surface_brush.stroke.take() else {
            return;
        };
        // A stroke starts with its first dab, on a part.
        let starting = stroke.path.is_none();
        if starting && !down {
            // Let go before it started: nothing to keep.
            return;
        }
        // Off the window, the stroke waits where its brush is.
        let Some(mouse) = over.or(stroke.path.as_ref().map(|path| path.brush())) else {
            self.surface_brush.stroke = Some(stroke);
            return;
        };
        if starting && spot.is_none() {
            self.surface_brush.stroke = Some(stroke);
            return;
        }
        // Dabs are laid in points on the view: the brush's size there,
        // where it's over a part (else as it last was).
        let camera = self.viewport.editing_view(rect);
        let screen = axcenity_editor_kit::screen::Screen::with_view(camera.0, camera.1, rect);
        let at = stroke.path.as_ref().map_or(mouse, |path| path.brush());
        if let Some(near) =
            surface_brush::spot_at(&self.world, &self.assets, camera, rect, at, &parts).or(spot)
        {
            stroke.radius =
                self.surface_brush.radius / screen.studs_per_point(near.point).max(1e-6);
        }
        let radius = stroke.radius;
        let style = self.surface_brush.stroke_style;
        let dabs = surface_brush::stroke_dabs(&mut stroke, style, mouse, radius, seconds, !down);
        for dab in dabs {
            let Some(hit) =
                surface_brush::spot_at(&self.world, &self.assets, camera, rect, dab.at, &parts)
            else {
                continue;
            };
            stroke.changed |= surface_brush::dab(
                &mut self.world,
                hit.part,
                (hit.point, hit.normal),
                (dab.size, dab.strength),
                &self.surface_brush,
                stroke.erase,
            );
        }
        self.surface_brush.stroke = Some(stroke);
        if down {
            ctx.request_repaint();
        } else {
            self.finish_surface_stroke();
        }
    }

    /// Alt+click at `at`: the brush takes the look showing there, on any
    /// paintable part, and says what it took.
    pub(in crate::app) fn pick_surface_look(&mut self, rect: egui::Rect, at: egui::Pos2) {
        let camera = self.viewport.editing_view(rect);
        match surface_brush::pick_at(&self.world, &self.assets, camera, rect, at) {
            Some(layer) => {
                let name = match &layer {
                    BrushLayer::Look(look) => look.name.clone(),
                    BrushLayer::OwnLook => tr("Own look").to_owned(),
                };
                self.surface_brush.layer = layer;
                self.output.info(tr_args(
                    "Picked up {name} to paint with.",
                    &[("name", &name)],
                ));
            }
            None => self.output.info(tr(
                "Nothing to pick up there. Alt+click on a part to paint with its look.",
            )),
        }
    }

    /// Ends the stroke under way, as one undo step if it painted anything.
    pub(in crate::app) fn finish_surface_stroke(&mut self) {
        let Some(stroke) = self.surface_brush.stroke.take() else {
            return;
        };
        if !stroke.changed {
            return;
        }
        let label = if stroke.erase || self.surface_brush.layer == BrushLayer::OwnLook {
            "Erase Paint"
        } else {
            "Paint Surface"
        };
        self.history
            .record_world(&mut self.world, label.to_owned(), stroke.before);
    }

    /// Does what the Paint Surfaces section asked, as one undo step.
    pub(in crate::app) fn surface_brush_action(&mut self, action: BrushAction) {
        if self.playing() {
            return;
        }
        let parts = self.surface_brush_parts();
        let before: World = self.world.clone();
        let (changed, label) = match action {
            BrushAction::AddLayer(material) => {
                let look = Look::built_in(material);
                let mut added = false;
                for &part in &parts {
                    added |= surface_brush::layer_for(&mut self.world, part, &look).is_some();
                }
                if !added {
                    self.output.warning(format!(
                        "A part has at most {} paint layers.",
                        axcenity_core::surface_paint::MAX_PAINT_LAYERS
                    ));
                }
                self.surface_brush.layer = BrushLayer::Look(look);
                (added, "Add Paint Layer")
            }
            BrushAction::Fill => (
                surface_brush::fill(&mut self.world, &parts, &self.surface_brush.layer),
                "Fill Paint",
            ),
            BrushAction::Clear => (
                surface_brush::clear(&mut self.world, &parts, &self.surface_brush.layer),
                "Clear Paint",
            ),
        };
        if changed {
            self.history
                .record_world(&mut self.world, label.to_owned(), before);
        }
    }
}
