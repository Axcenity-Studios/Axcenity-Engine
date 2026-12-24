//! Regions and areas in Sculpt mode (ZBrush-style stage 5).
//!
//! **Regions** are parts of the object picked out to work on alone: the
//! masked parts become a new one (**From Mask**), or each material slot
//! one (**By Material**); **Show regions** draws each in a color of its
//! own. They are saved, and each change is an undo step.
//!
//! **Draw areas** turns the mouse from sculpting to drawing a box or a
//! lasso on the view: what's inside is masked, unmasked, hidden or shown
//! alone. A click (no drag) does the same to the whole region under the
//! mouse. Masks and hiding aren't undo steps, as with the Mask brush.

use axcenity_locale::{tr, tr_args};
use axcenity_mesh_edit::sculpt::{Sculpt, face_regions, regions_by_material, triangle_regions};
use axcenity_render::glam::Vec3;
use eframe::egui;

use super::ModelStudio;
use crate::responsive;
use crate::screen::Screen;
use crate::theme::{self, icons};
use crate::widgets;

/// Drags shorter than this, in points, are clicks.
const CLICK: f32 = 4.0;

/// The outline an area is drawn with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AreaShape {
    /// A box from where the drag began to where it is.
    #[default]
    Box,
    /// Wherever the mouse goes, closed back to the start.
    Lasso,
}

/// What an area (or a clicked region) does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AreaAction {
    #[default]
    Mask,
    Unmask,
    Hide,
    /// Hides everything else.
    ShowOnly,
}

impl AreaAction {
    pub const ALL: [AreaAction; 4] = [
        AreaAction::Mask,
        AreaAction::Unmask,
        AreaAction::Hide,
        AreaAction::ShowOnly,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AreaAction::Mask => tr("Mask"),
            AreaAction::Unmask => tr("Unmask"),
            AreaAction::Hide => tr("Hide"),
            AreaAction::ShowOnly => tr("Show Only"),
        }
    }

    fn tip(self) -> &'static str {
        match self {
            AreaAction::Mask => tr("Mask what's inside, so brushes leave it alone"),
            AreaAction::Unmask => tr("Free what's inside from the mask"),
            AreaAction::Hide => tr("Hide what's inside (Show All brings it back)"),
            AreaAction::ShowOnly => tr("Hide everything outside"),
        }
    }
}

/// The area tool's settings, and the area being drawn.
#[derive(Clone, Debug, Default)]
pub struct AreaTool {
    /// Dragging draws areas instead of sculpting.
    pub on: bool,
    pub shape: AreaShape,
    pub action: AreaAction,
    /// The drag so far, on the view.
    drag: Option<Vec<egui::Pos2>>,
}

/// True if `point` is inside `outline` (closed back to its start), by the
/// even-odd rule.
fn inside(outline: &[egui::Pos2], point: egui::Pos2) -> bool {
    let mut inside = false;
    let mut last = match outline.last() {
        Some(&last) => last,
        None => return false,
    };
    for &here in outline {
        if (here.y > point.y) != (last.y > point.y)
            && point.x < (last.x - here.x) * (point.y - here.y) / (last.y - here.y) + here.x
        {
            inside = !inside;
        }
        last = here;
    }
    inside
}

impl AreaTool {
    /// The outline of the drag: a box's four corners, or the lasso.
    fn outline(&self) -> Option<Vec<egui::Pos2>> {
        let drag = self.drag.as_ref()?;
        let (&first, &last) = (drag.first()?, drag.last()?);
        Some(match self.shape {
            AreaShape::Box => vec![
                first,
                egui::pos2(last.x, first.y),
                last,
                egui::pos2(first.x, last.y),
            ],
            AreaShape::Lasso => drag.clone(),
        })
    }

    /// True if the drag never went further than a click.
    fn is_click(&self) -> bool {
        self.drag.as_ref().is_some_and(|drag| {
            drag.first()
                .is_some_and(|&first| drag.iter().all(|p| p.distance(first) < CLICK))
        })
    }
}

impl ModelStudio {
    /// What the mouse does in the view while Draw areas is on: press,
    /// drag and let go draws an area and uses it. False if it's off.
    pub(super) fn area_in_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
    ) -> bool {
        if !self.sculpt.area.on {
            self.sculpt.area.drag = None;
            return false;
        }
        let (pointer, pressed, down) = ui.input(|input| {
            (
                input.pointer.latest_pos(),
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
            )
        });
        let over =
            pointer.is_some_and(|at| response.rect.contains(at)) && response.contains_pointer();
        let area = &mut self.sculpt.area;
        match (&mut area.drag, pointer) {
            (None, Some(at)) if pressed && over => area.drag = Some(vec![at]),
            (Some(drag), Some(at))
                if down && drag.last().is_none_or(|last| last.distance(at) >= 2.0) =>
            {
                drag.push(at);
            }
            _ => {}
        }
        if area.drag.is_some() && !down {
            let click = area.is_click();
            let outline = area.outline();
            let first = area.drag.take().and_then(|drag| drag.first().copied());
            match (click, first, outline) {
                (true, Some(at), _) => {
                    self.use_region_at(screen, at);
                }
                (false, _, Some(outline)) => {
                    self.use_area(screen, &outline);
                }
                _ => {}
            }
        }
        if let Some(outline) = self.sculpt.area.outline() {
            let stroke = egui::Stroke::new(1.5, theme::palette(ui.ctx()).accent);
            let painter = ui.painter_at(response.rect);
            painter.add(egui::Shape::closed_line(outline, stroke));
        }
        true
    }

    /// The area tool's action on what `outline` (on the view) takes.
    pub fn use_area(&mut self, screen: &Screen, outline: &[egui::Pos2]) -> bool {
        let action = self.sculpt.area.action;
        let takes = |p: Vec3| screen.point(p).is_some_and(|at| inside(outline, at));
        self.change_mask_or_hidden(action, |sculpt| match action {
            AreaAction::Mask => sculpt.mask_where(takes, 1.0),
            AreaAction::Unmask => sculpt.mask_where(takes, 0.0),
            AreaAction::Hide => sculpt.hide_where(takes, false),
            AreaAction::ShowOnly => sculpt.hide_where(takes, true),
        })
    }

    /// The area tool's action on the whole region under `at`.
    pub fn use_region_at(&mut self, screen: &Screen, at: egui::Pos2) -> bool {
        let action = self.sculpt.area.action;
        let ray = screen.ray(at);
        self.change_mask_or_hidden(action, |sculpt| {
            let Some((triangle, _)) = sculpt.ray(ray.origin, ray.direction) else {
                return false;
            };
            let region = sculpt.regions()[triangle as usize];
            match action {
                AreaAction::Mask => sculpt.mask_region(region, 1.0),
                AreaAction::Unmask => sculpt.mask_region(region, 0.0),
                AreaAction::Hide => sculpt.hide_region(region),
                AreaAction::ShowOnly => sculpt.isolate_region(region),
            }
        })
    }

    /// `change` on the sculpt; the object keeps a changed mask. Not an
    /// undo step.
    pub(super) fn change_mask_or_hidden(
        &mut self,
        action: AreaAction,
        change: impl FnOnce(&mut Sculpt) -> bool,
    ) -> bool {
        let Some((doc, cache)) = self.sculpt_and_doc() else {
            return false;
        };
        let changed = change(&mut cache.sculpt);
        if changed && matches!(action, AreaAction::Mask | AreaAction::Unmask) {
            doc.set_mask(cache.object, cache.sculpt.mask());
        }
        self.sculpt.status = (!changed).then(|| tr("The area took nothing").to_owned());
        changed
    }

    /// Puts `regions` (per triangle of the sculpt, or none: all one) on
    /// the active object, as an undo step called `label`.
    fn set_regions(&mut self, label: &str, regions: Option<Vec<u32>>) -> bool {
        let Some((doc, cache)) = self.sculpt_and_doc() else {
            return false;
        };
        let before = doc.snapshot();
        let Some(object) = doc.model.objects.get_mut(cache.object) else {
            return false;
        };
        let Some(mesh) = object.mesh.as_ref() else {
            return false;
        };
        let faces = regions.map_or_else(Vec::new, |regions| face_regions(mesh, &regions));
        if faces == object.regions || (faces.iter().all(|&r| r == 0) && object.regions().is_none())
        {
            return false;
        }
        cache
            .sculpt
            .set_regions(&triangle_regions(mesh, Some(&faces)));
        object.regions = faces;
        doc.record(label, before);
        // The sculpt is the mesh as it is now (with what it hides).
        cache.revision = doc.revision;
        true
    }

    /// The masked parts become a new region.
    pub fn region_from_mask(&mut self) -> bool {
        let Some((_, cache)) = self.sculpt_and_doc() else {
            return false;
        };
        let Some((regions, region)) = cache.sculpt.region_from_mask() else {
            self.sculpt.status = Some(tr("Mask a part first").to_owned());
            return false;
        };
        let label = tr_args("New Region {region}", &[("region", &region)]);
        self.set_regions(&label, Some(regions))
    }

    /// One region per material slot.
    pub fn regions_by_material(&mut self) -> bool {
        let Some((doc, _)) = self.sculpt_and_doc() else {
            return false;
        };
        let Some(mesh) = doc.mesh() else {
            return false;
        };
        let regions = triangle_regions(mesh, Some(&regions_by_material(mesh)));
        self.set_regions(tr("Regions by Material"), Some(regions))
    }

    /// Everything back in one region.
    pub fn clear_regions(&mut self) -> bool {
        self.set_regions(tr("Clear Regions"), None)
    }

    /// How many regions the active object has (1 with none set).
    fn region_count(&mut self) -> usize {
        self.sculpt_and_doc().map_or(1, |(_, cache)| {
            let mut regions = cache.sculpt.regions().to_vec();
            regions.sort_unstable();
            regions.dedup();
            regions.len().max(1)
        })
    }

    /// The Mask section's extra row: Grow, Shrink and Mask Cavities.
    pub(super) fn mask_more_ui(&mut self, ui: &mut egui::Ui) {
        let mut action: Option<fn(&mut Sculpt) -> bool> = None;
        responsive::toolbar(ui, |ui| {
            if ui
                .button(theme::with_icon(icons::PLUS, tr("Grow")))
                .on_hover_text(tr("Mask one more ring of vertices round the mask"))
                .clicked()
            {
                action = Some(Sculpt::grow_mask);
            }
            if ui
                .button(theme::with_icon(icons::MINUS, tr("Shrink")))
                .on_hover_text(tr("Free the mask's outer ring of vertices"))
                .clicked()
            {
                action = Some(Sculpt::shrink_mask);
            }
            if ui
                .button(theme::with_icon(icons::DROP, tr("Mask Cavities")))
                .on_hover_text(tr(
                    "Mask the creases and hollows, deepest most, so brushes work the raised parts",
                ))
                .clicked()
            {
                action = Some(Sculpt::mask_cavities);
            }
        });
        if let Some(action) = action {
            self.change_mask(|sculpt| {
                action(sculpt);
            });
        }
    }

    /// The Regions and Areas sections of the Sculpt panel.
    pub(super) fn regions_ui(&mut self, ui: &mut egui::Ui) {
        widgets::section_label(ui, tr("Regions"));
        let count = self.region_count();
        ui.checkbox(&mut self.sculpt.show_regions, tr("Show regions"))
            .on_hover_text(tr("Draw each region in a color of its own"));
        ui.weak(tr_args("{count} regions", &[("count", &count)]));
        responsive::toolbar(ui, |ui| {
            if ui
                .button(theme::with_icon(icons::SELECTION_PLUS, tr("From Mask")))
                .on_hover_text(tr("The masked parts become a new region"))
                .clicked()
            {
                self.region_from_mask();
            }
            if ui
                .button(theme::with_icon(icons::PALETTE, tr("By Material")))
                .on_hover_text(tr("One region for each material"))
                .clicked()
            {
                self.regions_by_material();
            }
            if ui
                .add_enabled(
                    count > 1,
                    egui::Button::new(theme::with_icon(icons::ERASER, tr("Clear"))),
                )
                .on_hover_text(tr("Everything back in one region"))
                .clicked()
            {
                self.clear_regions();
            }
        });
        ui.add_space(8.0);
        widgets::section_label(ui, tr("Areas"));
        let area = &mut self.sculpt.area;
        if ui
            .checkbox(&mut area.on, tr("Draw areas"))
            .on_hover_text(tr(
                "Drag on the model to draw a box or lasso instead of sculpting; click a region to \
             use all of it",
            ))
            .changed()
            && area.on
        {
            // One drawing tool at a time.
            self.sculpt.cut.on = false;
            self.sculpt.curve.on = false;
        }
        let area = &mut self.sculpt.area;
        if area.on {
            responsive::form(ui, "studio sculpt area", |ui| {
                ui.label(tr("Shape"));
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut area.shape, AreaShape::Box, tr("Box"));
                    ui.selectable_value(&mut area.shape, AreaShape::Lasso, tr("Lasso"));
                });
                ui.end_row();
                ui.label(tr("Action"));
                ui.horizontal_wrapped(|ui| {
                    for action in AreaAction::ALL {
                        ui.selectable_value(&mut area.action, action, action.label())
                            .on_hover_text(action.tip());
                    }
                });
                ui.end_row();
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::inside;
    use eframe::egui::pos2;

    #[test]
    fn a_point_is_inside_a_lasso_by_the_even_odd_rule() {
        // An L shape.
        let l = [
            pos2(0.0, 0.0),
            pos2(10.0, 0.0),
            pos2(10.0, 4.0),
            pos2(4.0, 4.0),
            pos2(4.0, 10.0),
            pos2(0.0, 10.0),
        ];
        assert!(inside(&l, pos2(2.0, 8.0)));
        assert!(inside(&l, pos2(8.0, 2.0)));
        assert!(!inside(&l, pos2(8.0, 8.0)));
        assert!(!inside(&l, pos2(-1.0, 2.0)));
        assert!(!inside(&[], pos2(0.0, 0.0)));
    }
}
