//! The Performance Advisor panel: Analyze, then the findings in three
//! lists, measured first, rules of thumb after and the look checks last,
//! each with its evidence, a link
//! to its documentation and, where there is one, a fix to preview, tick
//! for a batch and apply after confirming. The panel only asks
//! ([`AdvisorAction`]); the editor applies a fix as one undo step.

use axcenity_locale::{tr, tr_args};
use std::collections::BTreeSet;

use axcenity_core::{InstanceId, World};
use axcenity_editor_kit::responsive;
use axcenity_editor_kit::theme::{self, icons, space, type_scale};
use axcenity_editor_kit::widgets;
use eframe::egui::{self, Color32, RichText};

use crate::watch::{PlayWatch, StillReport};
use crate::{Basis, Change, Finding, Fix, Rule, Severity, count};

/// How many changes a fix's preview lists before "and N more".
const PREVIEW_ROWS: usize = 20;

/// What the panel asked the editor to do.
#[derive(Debug, Default, PartialEq)]
pub enum AdvisorAction {
    #[default]
    None,
    /// Look again.
    Analyze,
    /// Select these Instances.
    Select(Vec<InstanceId>),
    /// Open this rule's heading in the documentation.
    OpenDoc(Rule),
    /// Make these fixes, confirmed, as one undo step.
    Apply(Vec<Fix>),
    /// Undo the fixes just applied.
    Undo,
}

/// The panel's state: the last analysis, what's picked, and the Play test
/// being watched.
#[derive(Default)]
pub struct Advisor {
    findings: Vec<Finding>,
    notes: Vec<String>,
    analyzed: bool,
    /// Findings whose fixes are picked for one batch.
    ticked: BTreeSet<usize>,
    /// The finding whose fix is previewed.
    previewed: Option<usize>,
    /// The findings whose fixes wait for Confirm.
    confirming: Option<Vec<usize>>,
    /// The undo step's name of the fixes last applied.
    applied: Option<String>,
    /// The Play test playing now, and what the last one found.
    watch: Option<PlayWatch>,
    still: Option<StillReport>,
}

impl Advisor {
    /// Shows a new analysis ([`crate::advise`]), forgetting what was picked.
    pub fn set(&mut self, (findings, notes): (Vec<Finding>, Vec<String>)) {
        self.findings = findings;
        self.notes = notes;
        self.analyzed = true;
        self.ticked.clear();
        self.previewed = None;
        self.confirming = None;
    }

    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// The editor applied fixes as the undo step `label`.
    pub fn applied(&mut self, label: Option<String>) {
        self.applied = label;
    }

    /// The undo step's name of the fixes last applied, for Undo.
    pub fn applied_label(&self) -> Option<&str> {
        self.applied.as_deref()
    }

    /// Play started in `world`: watch its unanchored parts.
    pub fn play_started(&mut self, world: &World) {
        self.watch = Some(PlayWatch::start(world));
    }

    /// A Play frame of `seconds` in `world`.
    pub fn play_frame(&mut self, world: &World, seconds: f64) {
        if let Some(watch) = &mut self.watch {
            watch.frame(world, seconds);
        }
    }

    /// Play is stopping; `world` is the game's world as it ends.
    pub fn play_stopped(&mut self, world: &World) {
        if let Some(watch) = self.watch.take() {
            self.still = Some(watch.finish(world));
        }
    }

    /// What the last Play test found, for [`crate::Inputs::still`].
    pub fn still(&self) -> Option<&StillReport> {
        self.still.as_ref()
    }

    /// A project closed or opened: nothing from the last one is kept.
    pub fn clear(&mut self) {
        *self = Advisor::default();
    }

    /// The panel. `world` is the edited world (for the preview's names),
    /// `can_fix` false during Play, `can_undo` whether the last undo step
    /// is the fixes last applied.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        world: &World,
        can_fix: bool,
        can_undo: bool,
    ) -> AdvisorAction {
        let palette = theme::palette(ui.ctx());
        let mut action = AdvisorAction::None;
        responsive::toolbar(ui, |ui| {
            if ui
                .add(widgets::button(
                    widgets::Role::Secondary,
                    Some(icons::GAUGE),
                    tr("Analyze"),
                    &palette,
                ))
                .on_hover_text(tr(
                    "Look at the viewport's last frame, the last Play test, the Profiler's \
                     script recording and the world for what makes the game slow. Nothing \
                     changes until you apply a fix.",
                ))
                .clicked()
            {
                action = AdvisorAction::Analyze;
            }
        });
        ui.add_space(space::XS);
        if !self.analyzed {
            let analyze = widgets::empty_state(
                ui,
                icons::GAUGE,
                tr("Performance Advisor"),
                tr(
                    "Play the game for a while, then press Analyze: measured problems come first, \
                 rules of thumb after, each with its evidence and a fix where one is safe.",
                ),
                Some((icons::GAUGE, tr("Analyze"))),
            );
            if analyze {
                action = AdvisorAction::Analyze;
            }
            return action;
        }
        if let Some(label) = &self.applied {
            responsive::toolbar(ui, |ui| {
                ui.label(
                    RichText::new(theme::with_icon(icons::CHECK_CIRCLE, &format!("{label}.")))
                        .size(type_scale::SMALL)
                        .color(palette.success),
                );
                if ui
                    .add_enabled(
                        can_undo,
                        widgets::button(
                            widgets::Role::Ghost,
                            Some(icons::ARROW_COUNTER_CLOCKWISE),
                            tr("Undo"),
                            &palette,
                        ),
                    )
                    .on_disabled_hover_text(tr("Something else was done since: use Edit > Undo."))
                    .clicked()
                {
                    action = AdvisorAction::Undo;
                }
            });
        }
        if let Some(waiting) = self.confirming.clone() {
            if let Some(confirmed) = self.confirm(ui, &waiting, can_fix) {
                self.confirming = None;
                if confirmed {
                    let fixes = waiting
                        .iter()
                        .filter_map(|&index| self.findings.get(index)?.fix.clone())
                        .collect();
                    self.ticked.clear();
                    action = AdvisorAction::Apply(fixes);
                }
            }
            ui.add_space(space::S);
        }
        for note in &self.notes {
            ui.label(
                RichText::new(theme::with_icon(icons::INFO, note))
                    .size(type_scale::SMALL)
                    .color(palette.text_secondary),
            );
        }
        if self.findings.is_empty() {
            ui.add_space(space::S);
            ui.label(
                RichText::new(theme::with_icon(
                    icons::CHECK_CIRCLE,
                    tr("Nothing found. Record a Profiler report to measure the game in more detail."),
                ))
                .color(palette.success),
            );
            return action;
        }
        if !can_fix {
            ui.label(
                RichText::new(tr("Stop the game to apply fixes."))
                    .size(type_scale::SMALL)
                    .color(palette.text_secondary),
            );
        }
        let mut picked = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for basis in [Basis::Measured, Basis::Heuristic, Basis::Look] {
                    let indices: Vec<usize> = (0..self.findings.len())
                        .filter(|&index| self.findings[index].basis == basis)
                        .collect();
                    if indices.is_empty() {
                        continue;
                    }
                    let title = match basis {
                        Basis::Measured => tr_args(
                            "Measured on this computer ({count})",
                            &[("count", &indices.len())],
                        ),
                        Basis::Heuristic => tr_args(
                            "Rules of thumb, not timed ({count})",
                            &[("count", &indices.len())],
                        ),
                        Basis::Look => {
                            tr_args("How real it looks ({count})", &[("count", &indices.len())])
                        }
                    };
                    let icon = match basis {
                        Basis::Measured => icons::GAUGE,
                        Basis::Heuristic => icons::LIGHTBULB,
                        Basis::Look => icons::SUN,
                    };
                    widgets::section(icon, &title)
                        .id_salt(basis.label())
                        .show(ui, |ui| {
                            for index in indices {
                                if let Some(asked) = self.row(ui, world, index, can_fix) {
                                    picked = Some(asked);
                                }
                            }
                        });
                }
            });
        if let Some(asked) = picked {
            action = asked;
        }
        if !self.ticked.is_empty() && self.confirming.is_none() {
            ui.add_space(space::XS);
            let label = match self.ticked.len() {
                1 => tr("Apply 1 picked fix…").to_owned(),
                n => tr_args("Apply {count} picked fixes…", &[("count", &n)]),
            };
            if ui
                .add_enabled(
                    can_fix,
                    widgets::button(widgets::Role::Primary, Some(icons::CHECK), &label, &palette),
                )
                .clicked()
            {
                self.confirming = Some(self.ticked.iter().copied().collect());
            }
        }
        action
    }

    /// One finding. Returns what its buttons asked for.
    fn row(
        &mut self,
        ui: &mut egui::Ui,
        world: &World,
        index: usize,
        can_fix: bool,
    ) -> Option<AdvisorAction> {
        let palette = theme::palette(ui.ctx());
        let finding = &self.findings[index];
        let mut action = None;
        ui.add_space(space::S);
        let severity_color = match finding.severity {
            Severity::High => palette.error,
            Severity::Medium => palette.warning,
            Severity::Low => palette.text_secondary,
        };
        ui.label(
            RichText::new(format!(
                "{} · {}",
                finding.severity.label(),
                finding.basis.label()
            ))
            .size(type_scale::CAPTION)
            .color(severity_color),
        );
        ui.add(
            egui::Label::new(
                RichText::new(&finding.title)
                    .family(theme::medium_family())
                    .color(palette.text_strong),
            )
            .wrap(),
        );
        for line in &finding.evidence {
            small(ui, line, palette.text_secondary);
        }
        small(ui, &finding.advice, palette.text);
        if let Some(estimate) = &finding.estimate {
            small(
                ui,
                &tr_args(
                    "Estimate, not measured: {estimate}",
                    &[("estimate", &estimate)],
                ),
                palette.text_weak,
            );
        }
        responsive::toolbar(ui, |ui| {
            if !finding.instances.is_empty()
                && ui
                    .add(widgets::button(
                        widgets::Role::Ghost,
                        Some(icons::CURSOR_CLICK),
                        tr("Select"),
                        &palette,
                    ))
                    .on_hover_text(tr_args(
                        "Select {objects}.",
                        &[(
                            "objects",
                            &(count(finding.instances.len(), "object", "objects")),
                        )],
                    ))
                    .clicked()
            {
                action = Some(AdvisorAction::Select(finding.instances.clone()));
            }
            if ui
                .add(widgets::button(
                    widgets::Role::Ghost,
                    Some(icons::BOOK_OPEN),
                    tr("Learn more"),
                    &palette,
                ))
                .on_hover_text(tr(
                    "How this rule decides, and what to do, in Help > Learn.",
                ))
                .clicked()
            {
                action = Some(AdvisorAction::OpenDoc(finding.rule));
            }
        });
        let Some(fix) = &finding.fix else {
            return action;
        };
        let previewing = self.previewed == Some(index);
        let mut ticked = self.ticked.contains(&index);
        responsive::toolbar(ui, |ui| {
            let preview = if previewing {
                tr("Hide preview")
            } else {
                tr("Preview fix")
            };
            if ui
                .add(widgets::button(
                    widgets::Role::Secondary,
                    Some(icons::EYE),
                    preview,
                    &palette,
                ))
                .on_hover_text(&fix.label)
                .clicked()
            {
                self.previewed = (!previewing).then_some(index);
            }
            if ui
                .add_enabled(
                    can_fix,
                    widgets::button(
                        widgets::Role::Secondary,
                        Some(icons::CHECK),
                        tr("Apply…"),
                        &palette,
                    ),
                )
                .on_hover_text(&fix.label)
                .clicked()
            {
                self.confirming = Some(vec![index]);
            }
            if ui
                .add_enabled(can_fix, egui::Checkbox::new(&mut ticked, tr("Batch")))
                .on_hover_text(tr(
                    "Pick it to apply with the other picked fixes, as one undo step.",
                ))
                .changed()
            {
                if ticked {
                    self.ticked.insert(index);
                } else {
                    self.ticked.remove(&index);
                }
            }
        });
        if self.previewed == Some(index) {
            preview(ui, world, fix);
        }
        action
    }

    /// The confirmation for `waiting`'s fixes. `Some(true)` when confirmed,
    /// `Some(false)` when cancelled.
    fn confirm(&self, ui: &mut egui::Ui, waiting: &[usize], can_fix: bool) -> Option<bool> {
        let palette = theme::palette(ui.ctx());
        let fixes: Vec<&Fix> = waiting
            .iter()
            .filter_map(|&index| self.findings.get(index)?.fix.as_ref())
            .collect();
        let changes: usize = fixes.iter().map(|fix| fix.changes.len()).sum();
        let objects: BTreeSet<InstanceId> = fixes
            .iter()
            .flat_map(|fix| fix.changes.iter().map(|change| change.id))
            .collect();
        let mut answer = None;
        egui::Frame::new()
            .fill(palette.surface)
            .stroke(egui::Stroke::new(1.0, palette.border))
            .corner_radius(theme::radius::CARD)
            .inner_margin(space::S)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(tr_args(
                        "Apply the picked fixes as one undo step? Fixes: {fixes} · properties set: {properties} · objects: {objects}.",
                        &[
                            ("fixes", &fixes.len()),
                            ("properties", &changes),
                            ("objects", &objects.len()),
                        ],
                    ))
                    .family(theme::medium_family())
                    .color(palette.text_strong),
                );
                for fix in &fixes {
                    small(ui, &fix.label, palette.text);
                    small(ui, &fix.caution, palette.warning);
                }
                let for_speed = waiting.iter().any(|&index| {
                    self.findings
                        .get(index)
                        .is_some_and(|finding| finding.basis != Basis::Look)
                });
                if for_speed {
                    small(
                        ui,
                        tr("What it gains isn't measured: record a Profiler report before and \
                         after to see."),
                        palette.text_secondary,
                    );
                }
                responsive::toolbar(ui, |ui| {
                    if ui
                        .add_enabled(
                            can_fix,
                            widgets::button(
                                widgets::Role::Primary,
                                Some(icons::CHECK),
                                tr("Apply"),
                                &palette,
                            ),
                        )
                        .clicked()
                    {
                        answer = Some(true);
                    }
                    if ui
                        .add(widgets::button(
                            widgets::Role::Ghost,
                            None,
                            tr("Cancel"),
                            &palette,
                        ))
                        .clicked()
                    {
                        answer = Some(false);
                    }
                });
            });
        answer
    }
}

/// The changes a fix would make, by name.
fn preview(ui: &mut egui::Ui, world: &World, fix: &Fix) {
    let palette = theme::palette(ui.ctx());
    small(ui, &fix.caution, palette.warning);
    for change in fix.changes.iter().take(PREVIEW_ROWS) {
        small(ui, &describe(world, change), palette.text_secondary);
    }
    if fix.changes.len() > PREVIEW_ROWS {
        small(
            ui,
            &tr_args(
                "and {changes} more",
                &[("changes", &(fix.changes.len() - PREVIEW_ROWS))],
            ),
            palette.text_weak,
        );
    }
}

/// "Workspace.Crate.Anchored: false → true".
pub(crate) fn describe(world: &World, change: &Change) -> String {
    let name = world
        .full_name(change.id)
        .unwrap_or_else(|| "(gone)".to_owned());
    format!(
        "{name}.{}: {} → {}",
        change.property,
        short(&change.before),
        short(&change.after)
    )
}

fn short(value: &axcenity_core::Value) -> String {
    match value {
        axcenity_core::Value::Bool(on) => on.to_string(),
        axcenity_core::Value::Number(n) => format!("{n}"),
        other => format!("{other:?}"),
    }
}

fn small(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.add(egui::Label::new(RichText::new(text).size(type_scale::SMALL).color(color)).wrap());
}
