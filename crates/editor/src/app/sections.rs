//! Section views (Model > Measure > Section; `docs/editor/measure.md`,
//! "Section views"): the Scene view cut open at a height, like a plan
//! drawing, or to a box around what's being worked on, with cut walls and
//! floors filled solid. The renderer cuts (`DrawList::section`) and the
//! viewport picks only what's kept (`viewport/section.rs`); this keeps the
//! cut and shows its panel. A Floor Plan sets the height for its levels
//! through [`EditorApp::set_section_height`].

use axcenity_core::units;
use axcenity_editor_kit::{lengths, number_math};
use axcenity_locale::tr;
use axcenity_render::glam::Vec3;

use super::*;
use crate::viewport::section::SectionCut;
use crate::widgets::{Role, Tip};

/// Where a plan drawing cuts a storey, above its floor: 1.2 m (4 ft), so
/// windows and doors show cut and counters and sills show whole.
pub(crate) const PLAN_CUT_METRES: f32 = 1.2;

/// How far a box made around the selection reaches past it, in units.
const BOX_MARGIN: f32 = 0.5;

/// Where a new cut goes: [`PLAN_CUT_METRES`] above the bottom of `bounds`
/// (the selection's world box), or above the ground with nothing selected.
pub(super) fn first_height(bounds: Option<(Vec3, Vec3)>) -> f32 {
    let floor = bounds.map_or(0.0, |(min, _)| min.y);
    floor + PLAN_CUT_METRES * units::UNITS_PER_METRE as f32
}

/// A box around `bounds`, a little bigger so its faces aren't cut.
pub(super) fn box_around((min, max): (Vec3, Vec3)) -> SectionCut {
    SectionCut::Inside {
        min: min - Vec3::splat(BOX_MARGIN),
        max: max + Vec3::splat(BOX_MARGIN),
    }
}

/// A number box for a length, in the shown unit, taking typed math.
fn length_box(ui: &mut egui::Ui, value: &mut f32, tip: &str) -> bool {
    let mut number = f64::from(*value);
    let drag = egui::DragValue::new(&mut number)
        .speed(0.05)
        .custom_formatter(|units, _| lengths::text(units));
    let (response, _) = number_math::add(ui, drag, f64::from(*value));
    let response = response.tip(tip);
    let changed = response.changed() && number.is_finite() && number as f32 != *value;
    if changed {
        *value = number as f32;
    }
    changed
}

/// What the panel asked for.
enum PanelAsk {
    Off,
    Height,
    Box,
    FitSelection,
}

impl EditorApp {
    /// Turns the section view on (cut at a plan height over the selection,
    /// or the ground) or off.
    pub(super) fn toggle_section(&mut self) {
        if self.section.take().is_none() {
            let bounds = super::assets::bounds(&self.world, &self.selection_roots());
            self.set_section_height(Some(first_height(bounds)));
            self.output.info(tr(
                "Section: the view is cut open at the height in the Section panel, and walls \
                 and floors the cut goes through are filled. Clicks go through what's cut \
                 away. Turn it off with the Section button or the panel's Off.",
            ));
        }
    }

    /// Cuts the view open above `height` (world units), or stops cutting
    /// it with `None`: what a Floor Plan's level view sets (Cutaway cuts
    /// above the level being edited; Full shows everything).
    pub(crate) fn set_section_height(&mut self, height: Option<f32>) {
        self.section = height
            .filter(|height| height.is_finite())
            .map(SectionCut::Below);
    }

    /// How the view is cut open, if it is.
    pub(crate) fn section_cut(&self) -> Option<SectionCut> {
        self.section
    }

    /// The Section panel at the bottom left of the viewport, while a
    /// section is on: how it cuts, and where.
    pub(super) fn section_panel(&mut self, ctx: &egui::Context, viewport: egui::Rect) {
        let Some(mut cut) = self.section else {
            return;
        };
        let palette = theme::palette(ctx);
        let has_selection = !self.selection.is_empty();
        let mut ask = None;
        egui::Area::new(egui::Id::new("section panel"))
            .pivot(egui::Align2::LEFT_BOTTOM)
            .fixed_pos(viewport.left_bottom() + egui::vec2(12.0, -12.0))
            .constrain_to(viewport)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_max_width(360.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(theme::with_icon(
                                    icons::SCISSORS,
                                    tr("Section"),
                                ))
                                .strong(),
                            );
                            let height = matches!(cut, SectionCut::Below(_));
                            if ui
                                .selectable_label(height, tr("Height"))
                                .tip(tr("Cut away everything above a height, like a plan."))
                                .clicked()
                                && !height
                            {
                                ask = Some(PanelAsk::Height);
                            }
                            if ui
                                .selectable_label(!height, tr("Box"))
                                .tip(tr("Keep only what's inside a box."))
                                .clicked()
                                && height
                            {
                                ask = Some(PanelAsk::Box);
                            }
                            let off =
                                widgets::button(Role::Ghost, Some(icons::X), tr("Off"), &palette);
                            if ui.add(off).tip(tr("Show everything again.")).clicked() {
                                ask = Some(PanelAsk::Off);
                            }
                        });
                        match &mut cut {
                            SectionCut::Below(height) => {
                                ui.horizontal(|ui| {
                                    ui.label(tr("Cut at"));
                                    length_box(
                                        ui,
                                        height,
                                        tr("The height everything above is cut away at. \
                                             Drag, or type a length such as 1.2m or 4ft."),
                                    );
                                });
                            }
                            SectionCut::Inside { min, max } => {
                                for (label, corner) in [(tr("From"), min), (tr("To"), max)] {
                                    ui.horizontal(|ui| {
                                        ui.label(label);
                                        for (axis, value) in
                                            ["X", "Y", "Z"].into_iter().zip(corner.as_mut())
                                        {
                                            ui.label(
                                                egui::RichText::new(axis)
                                                    .color(palette.text_secondary),
                                            );
                                            length_box(ui, value, tr("A corner of the box."));
                                        }
                                    });
                                }
                            }
                        }
                        let fit = widgets::button(
                            Role::Secondary,
                            Some(icons::CUBE_TRANSPARENT),
                            tr("Box Around Selection"),
                            &palette,
                        );
                        if ui
                            .add_enabled(has_selection, fit)
                            .tip(tr("Keep only what's around the selected objects."))
                            .clicked()
                        {
                            ask = Some(PanelAsk::FitSelection);
                        }
                    });
            });
        let bounds = || super::assets::bounds(&self.world, &self.selection_roots());
        self.section = match ask {
            None => Some(cut),
            Some(PanelAsk::Off) => None,
            Some(PanelAsk::Height) => Some(SectionCut::Below(match cut {
                SectionCut::Inside { max, .. } => max.y,
                below => return self.section = Some(below),
            })),
            Some(PanelAsk::Box) => Some(match bounds() {
                Some(bounds) => box_around(bounds),
                // Nothing selected: a box under the height, round the camera's focus.
                None => {
                    let height = match cut {
                        SectionCut::Below(height) => height,
                        inside => return self.section = Some(inside),
                    };
                    let focus = self.viewport.focus();
                    SectionCut::Inside {
                        min: Vec3::new(focus.x - 20.0, focus.y.min(height) - 20.0, focus.z - 20.0),
                        max: Vec3::new(focus.x + 20.0, height, focus.z + 20.0),
                    }
                }
            }),
            Some(PanelAsk::FitSelection) => bounds().map(box_around).or(Some(cut)),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_cut_goes_at_plan_height_over_the_selection_or_the_ground() {
        let plan = PLAN_CUT_METRES * units::UNITS_PER_METRE as f32;
        assert!((first_height(None) - plan).abs() < 1e-5);
        let bounds = (Vec3::new(0.0, 10.0, 0.0), Vec3::new(5.0, 30.0, 5.0));
        assert!((first_height(Some(bounds)) - (10.0 + plan)).abs() < 1e-5);
        // 1.2 m is about 3.4 units.
        assert!((plan - 3.43).abs() < 0.01);
    }

    #[test]
    fn a_box_round_the_selection_reaches_a_little_past_it() {
        let cut = box_around((Vec3::ZERO, Vec3::new(4.0, 2.0, 4.0)));
        assert_eq!(
            cut,
            SectionCut::Inside {
                min: Vec3::splat(-BOX_MARGIN),
                max: Vec3::new(4.0, 2.0, 4.0) + Vec3::splat(BOX_MARGIN),
            }
        );
    }

    #[test]
    fn a_floor_plan_sets_and_clears_the_section_height() {
        let mut app = EditorApp::new(None);
        app.set_section_height(Some(7.5));
        assert_eq!(app.section_cut(), Some(SectionCut::Below(7.5)));
        app.set_section_height(Some(f32::NAN));
        assert_eq!(app.section_cut(), None, "a broken height cuts nothing");
        app.toggle_section();
        assert!(matches!(app.section_cut(), Some(SectionCut::Below(_))));
        app.toggle_section();
        assert_eq!(app.section_cut(), None);
    }
}
