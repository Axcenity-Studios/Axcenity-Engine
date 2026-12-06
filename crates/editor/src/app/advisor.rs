//! The Performance Advisor panel's actions (performance initiative PI-5;
//! the rules and the panel are the `editor-advisor` crate,
//! `crate::advisor` here): Analyze reads the viewport's last frame, the
//! Profiler's script recording, the last Play test and the edited world;
//! a fix is applied, once confirmed, as one undo step through
//! `EditorApp::change_many`, leaving out any value changed since Analyze.

use axcenity_assets::{LodReport, LookReport};
use axcenity_core::InstanceId;

use super::EditorApp;
use crate::advisor::{self, AdvisorAction, Fix, Frame, Inputs, ScriptCost, Scripts};
use crate::history::Field;
use crate::properties::Edit;

impl EditorApp {
    pub(in crate::app) fn advisor_pane(&mut self, ui: &mut eframe::egui::Ui) {
        let can_fix = !self.playing();
        let can_undo = self
            .advisor
            .applied_label()
            .is_some_and(|label| self.history.undo_label() == Some(label));
        match self.advisor.show(ui, &self.world, can_fix, can_undo) {
            AdvisorAction::None => {}
            AdvisorAction::Analyze => self.analyze_performance(),
            AdvisorAction::Select(ids) => self.select_advised(ids),
            AdvisorAction::OpenDoc(rule) => {
                if self.start.open_page(advisor::DOC_PAGE, &rule.anchor()) {
                    self.learn_open = true;
                }
            }
            AdvisorAction::Apply(fixes) => self.apply_advice(&fixes),
            AdvisorAction::Undo => {
                if can_undo {
                    self.undo();
                    self.advisor.applied(None);
                    self.analyze_performance();
                }
            }
        }
    }

    /// Play started: the Advisor watches its unanchored parts.
    pub(in crate::app) fn advisor_play_started(&mut self) {
        if let Some(play) = &self.play {
            self.advisor.play_started(play.server().world());
        }
    }

    /// Looks again and shows what the Advisor found.
    pub(in crate::app) fn analyze_performance(&mut self) {
        let frame = self.last_drawn.map(|drawn| {
            let (texture_budget, mesh_budget) =
                self.viewport.graphics().map_or((0, 0), |graphics| {
                    (graphics.texture_budget, graphics.mesh_budget)
                });
            Frame {
                stats: drawn.cost.stats,
                texture_budget,
                mesh_budget,
                size: drawn.size,
                playing: drawn.playing,
            }
        });
        let profile = self.profiler.script_profile();
        let scripts = Scripts {
            rows: profile
                .work
                .iter()
                .map(|row| ScriptCost {
                    what: row.what.clone(),
                    path: row.path.clone(),
                    line: row.line,
                    calls: row.calls,
                    time: row.time,
                    longest: row.longest,
                    client: row.client,
                })
                .collect(),
            total: profile.total,
        };
        let assets = &self.assets;
        let models = |mesh: &str| assets.model_ready(mesh).map(|model| LodReport::of(&model));
        let looks = |mesh: &str| assets.model_ready(mesh).map(|model| LookReport::of(&model));
        let sky_image = |path: &str| assets.sky_image(path);
        let inputs = Inputs {
            world: &self.world,
            frame,
            models: &models,
            scripts: Some(&scripts),
            still: self.advisor.still(),
            looks: &looks,
            sky_image: &sky_image,
        };
        let analysis = advisor::advise(&inputs);
        self.advisor.set(analysis);
    }

    fn select_advised(&mut self, ids: Vec<InstanceId>) {
        let world = super::shown(&self.world, &self.play);
        let ids: Vec<InstanceId> = ids
            .into_iter()
            .filter(|&id| world.get(id).is_some())
            .collect();
        if ids.is_empty() {
            self.output
                .info("Those objects aren't in the world any more: Analyze again.");
            return;
        }
        self.select_many(ids);
    }

    /// Makes `fixes` as one undo step, skipping each value that isn't what
    /// it was when they were worked out; then analyzes again.
    pub(in crate::app) fn apply_advice(&mut self, fixes: &[Fix]) {
        if self.playing() || fixes.is_empty() {
            return;
        }
        let mut edits: Vec<(InstanceId, Vec<Edit>)> = Vec::new();
        let mut skipped = 0;
        for change in fixes.iter().flat_map(|fix| &fix.changes) {
            if !change.still_applies(&self.world) {
                skipped += 1;
                continue;
            }
            let edit = Edit::Property(change.property, change.after.clone());
            match edits.iter_mut().find(|(id, _)| *id == change.id) {
                Some((_, list)) => list.push(edit),
                None => edits.push((change.id, vec![edit])),
            }
        }
        let label = match fixes {
            [only] => only.label.clone(),
            many => format!("Apply {} Performance Advisor fixes", many.len()),
        };
        if edits.is_empty() {
            self.output.warning(format!(
                "{label}: nothing to change, everything it would set has changed since. \
                 Analyze again."
            ));
            self.analyze_performance();
            return;
        }
        let key = fixes[0]
            .changes
            .first()
            .map_or(Field::Name, |change| Field::Property(change.property));
        // Its own undo step, never merged with an edit just before it.
        self.history.seal();
        self.change_many(key, label.clone(), edits);
        self.history.seal();
        if skipped > 0 {
            self.output.warning(format!(
                "{label}: left {skipped} {} alone that changed since Analyze.",
                if skipped == 1 { "value" } else { "values" }
            ));
        }
        self.output
            .info(format!("{label}. Undo takes it back as one step."));
        self.analyze_performance();
        self.advisor.applied(Some(label));
    }
}
