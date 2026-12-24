//! Check Overlaps (tool comparison stage 9, Fusion's interference check;
//! `docs/editor/transforms.md`): the Measure group's button lists the
//! parts whose solids go into each other, among the selection or in the
//! whole Workspace, deepest first, and a click on a pair picks and frames
//! both. The check itself is `axcenity_physics::overlaps`. The list is kept
//! in egui's memory while its window is open; nothing in the world
//! changes.

use axcenity_core::units::METRES_PER_UNIT;
use axcenity_editor_kit::lengths;
use axcenity_locale::{tr, tr_args};
use axcenity_physics::Overlap;
use axcenity_render::glam::Vec3;

use super::*;
use crate::explorer::scene_bounds;

/// Overlaps no deeper than this (1 mm, in units) are parts touching.
const TOLERANCE: f32 = (0.001 / METRES_PER_UNIT) as f32;

/// The most pairs the window lists.
const MOST: usize = 200;

/// The last check's result, shown in the window.
#[derive(Clone, Default)]
struct Report {
    pairs: Vec<Overlap>,
    /// What was checked: the selection's top objects, or the whole
    /// Workspace (`None`).
    among: Option<Vec<InstanceId>>,
}

fn report_id() -> egui::Id {
    egui::Id::new("check overlaps report")
}

impl EditorApp {
    /// Checks the selection (or the whole Workspace, with nothing
    /// selected) for overlapping parts and opens the window listing them.
    pub(in crate::app) fn check_overlaps(&mut self, ctx: &egui::Context) {
        let among =
            (!self.selection.is_empty() || self.selected.is_some()).then(|| self.selection_roots());
        let report = self.overlap_report(among);
        let count = report.pairs.len();
        self.output.info(match count {
            0 => "Check Overlaps: no parts go into each other.".to_owned(),
            1 => "Check Overlaps: 1 pair of parts goes into each other.".to_owned(),
            n => format!("Check Overlaps: {n} pairs of parts go into each other."),
        });
        ctx.data_mut(|d| d.insert_temp(report_id(), report));
    }

    fn overlap_report(&self, among: Option<Vec<InstanceId>>) -> Report {
        let pairs =
            axcenity_physics::overlaps(&self.world, &self.assets, among.as_deref(), TOLERANCE);
        Report { pairs, among }
    }

    /// The Overlaps window, while it's open.
    pub(super) fn overlaps_window(&mut self, ctx: &egui::Context) {
        let Some(mut report) = ctx.data(|d| d.get_temp::<Report>(report_id())) else {
            return;
        };
        let palette = theme::palette(ctx);
        let mut open = true;
        let mut pick = None;
        let mut again = false;
        widgets::tool_window(icons::INTERSECT, tr("Overlaps"))
            .fit(320.0)
            .show(ctx, &mut open, |ui| {
                let what = match &report.among {
                    Some(_) => tr("In the selection"),
                    None => tr("In the whole Workspace"),
                };
                let found = match report.pairs.len() {
                    0 => tr("no parts go into each other.").to_owned(),
                    1 => tr("1 pair of parts goes into each other.").to_owned(),
                    _ => tr_args(
                        "{count} pairs of parts go into each other.",
                        &[("count", &report.pairs.len())],
                    ),
                };
                ui.label(format!("{what}: {found}"));
                ui.label(
                    egui::RichText::new(tr(
                        "Touching doesn't count. Pieces one floor plan or road makes aren't \
                         checked against each other. Click a pair to pick and look at both.",
                    ))
                    .color(palette.text_secondary),
                );
                ui.add_space(theme::space::S);
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for overlap in report.pairs.iter().take(MOST) {
                            let name = |id| {
                                self.world.get(id).map_or_else(
                                    || tr("(gone)").to_owned(),
                                    |i| i.name().to_owned(),
                                )
                            };
                            let depth = overlap.depth.map_or_else(
                                || tr("overlap").to_owned(),
                                |depth| lengths::text(f64::from(depth)),
                            );
                            let row =
                                format!("{}  ↔  {}   {depth}", name(overlap.a), name(overlap.b));
                            if ui
                                .selectable_label(false, row)
                                .on_hover_text(tr("How far one goes into the other."))
                                .clicked()
                            {
                                pick = Some(*overlap);
                            }
                        }
                        if report.pairs.len() > MOST {
                            ui.label(tr_args(
                                "…and {count} more.",
                                &[("count", &(report.pairs.len() - MOST))],
                            ));
                        }
                    });
                ui.add_space(theme::space::S);
                if ui
                    .button(theme::with_icon(icons::ARROWS_CLOCKWISE, tr("Check Again")))
                    .on_hover_text(tr("Check the same parts again, as they are now."))
                    .clicked()
                {
                    again = true;
                }
            });
        if again {
            report = self.overlap_report(report.among.clone());
        }
        if let Some(overlap) = pick {
            self.look_at_overlap(ctx, overlap);
        }
        if open {
            ctx.data_mut(|d| d.insert_temp(report_id(), report));
        } else {
            ctx.data_mut(|d| d.remove::<Report>(report_id()));
        }
    }

    /// Picks both parts of `overlap` and frames them in the Scene View.
    fn look_at_overlap(&mut self, ctx: &egui::Context, overlap: Overlap) {
        let ids: Vec<InstanceId> = [overlap.a, overlap.b]
            .into_iter()
            .filter(|&id| self.world.get(id).is_some())
            .collect();
        let Some(&last) = ids.last() else {
            return;
        };
        self.select_from_viewport(Some(last));
        self.selection = ids.clone();
        let bounds: Vec<(Vec3, f32)> = ids
            .iter()
            .filter_map(|&id| scene_bounds(&self.world, id))
            .collect();
        if let Some(&(first, _)) = bounds.first() {
            let center = bounds.iter().map(|(c, _)| *c).sum::<Vec3>() / bounds.len() as f32;
            let radius = bounds
                .iter()
                .map(|(c, r)| c.distance(center) + r)
                .fold(0.0, f32::max)
                .max(first.distance(center));
            let now = ctx.input(|input| input.time);
            self.viewport.frame(center, radius, now, 0.0);
            self.layout.open(Pane::Scene);
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(app: &mut EditorApp, x: f32, name: &str) -> InstanceId {
        let id = app.world.create(ClassName::Part).unwrap();
        app.world.set_name(id, name).unwrap();
        app.world
            .set_parent(id, Some(app.world.workspace()))
            .unwrap();
        let v = |x, y, z| Value::Vector3(Vector3::new(x, y, z));
        app.world
            .set_property(id, "Position", v(x, 2.0, 0.0))
            .unwrap();
        app.world
            .set_property(id, "Size", v(4.0, 4.0, 4.0))
            .unwrap();
        id
    }

    #[test]
    fn check_overlaps_lists_the_pairs_and_a_click_picks_both() {
        let mut app = EditorApp::new(None);
        let ctx = theme::test_context();
        let a = part(&mut app, 100.0, "Beam");
        let b = part(&mut app, 103.0, "Duct");
        let _beside = part(&mut app, 107.0, "Wall");
        app.selection.clear();
        app.selected = None;
        app.check_overlaps(&ctx);
        let report = ctx.data(|d| d.get_temp::<Report>(report_id())).unwrap();
        assert!(report.among.is_none(), "the whole Workspace");
        let ours: Vec<&Overlap> = report
            .pairs
            .iter()
            .filter(|o| [a, b].contains(&o.a) || [a, b].contains(&o.b))
            .collect();
        assert_eq!(ours.len(), 1, "touching Wall doesn't count: {ours:?}");
        assert_eq!((ours[0].a, ours[0].b), (a, b));
        assert!((ours[0].depth.unwrap() - 1.0).abs() < 1e-3);

        // The window draws; a pick selects both.
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.overlaps_window(ui.ctx())
        });
        out.textures_delta.clear();
        app.look_at_overlap(&ctx, *ours[0]);
        assert_eq!(app.selection, vec![a, b]);

        // With them picked, only they are checked.
        app.check_overlaps(&ctx);
        let report = ctx.data(|d| d.get_temp::<Report>(report_id())).unwrap();
        assert_eq!(report.pairs.len(), 1);
        assert!(report.among.is_some());
    }
}
