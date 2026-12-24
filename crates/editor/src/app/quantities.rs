//! The Quantities panel and File > Export > Quantities
//! (`docs/editor/measure.md`, Quantity takeoff): how much the world's floor
//! plans and parts are made of, worked out by `procedural::quantities`.
//! The panel shows the whole world or the floor plan being edited, in the
//! unit lengths are shown in, and writes the same figures as CSV for a
//! spreadsheet or JSON for other programs. Nothing here changes the world.

use axcenity_core::units::LengthUnit;
use axcenity_editor_kit::lengths;
use axcenity_locale::{tr, tr_args, tr_ctx};
use axcenity_procedural::quantities::{Quantities, export};

use crate::widgets::Tip;

use super::*;

/// Which part of the takeoff the panel shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum QuantitiesTab {
    #[default]
    Summary,
    Walls,
    Rooms,
    Openings,
    Stairs,
    Parts,
}

impl QuantitiesTab {
    const ALL: [QuantitiesTab; 6] = [
        QuantitiesTab::Summary,
        QuantitiesTab::Walls,
        QuantitiesTab::Rooms,
        QuantitiesTab::Openings,
        QuantitiesTab::Stairs,
        QuantitiesTab::Parts,
    ];

    fn label(self) -> &'static str {
        match self {
            QuantitiesTab::Summary => tr("Summary"),
            QuantitiesTab::Walls => tr("Walls"),
            QuantitiesTab::Rooms => tr("Rooms"),
            QuantitiesTab::Openings => tr("Doors & Windows"),
            QuantitiesTab::Stairs => tr("Stairs & Trims"),
            QuantitiesTab::Parts => tr("Parts"),
        }
    }
}

/// A file the takeoff is written as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum QuantitiesFormat {
    Csv,
    Json,
}

impl QuantitiesFormat {
    fn extension(self) -> &'static str {
        match self {
            QuantitiesFormat::Csv => "csv",
            QuantitiesFormat::Json => "json",
        }
    }

    /// The file's text for `quantities` in `unit`.
    pub(crate) fn write(self, quantities: &Quantities, unit: LengthUnit) -> String {
        match self {
            QuantitiesFormat::Csv => export::csv(quantities, unit),
            QuantitiesFormat::Json => export::json(quantities, unit),
        }
    }
}

/// The panel's state: what it shows, and the takeoff last worked out.
#[derive(Default)]
pub(crate) struct QuantitiesPanel {
    pub(crate) tab: QuantitiesTab,
    /// Only the floor plan being edited, not the whole world.
    pub(crate) plan_only: bool,
    /// The takeoff, with the world's revision, the plan it was worked out
    /// for and when, so it's only redone when something changes (and, in
    /// Play, where parts move every frame, once a second at most).
    cache: Option<(u64, Option<InstanceId>, Instant, Quantities)>,
}

impl EditorApp {
    /// What the panel or an export counts: the floor plan being edited
    /// when the panel asks for it and there is one, else the whole world.
    pub(crate) fn quantities_scope(&self) -> Option<InstanceId> {
        if self.quantities.plan_only {
            self.floor_plan_editing().map(|plan| {
                axcenity_procedural::floor_plan::plan_of(&self.world, plan).unwrap_or(plan)
            })
        } else {
            None
        }
    }

    /// The takeoff for the panel's scope, worked out again only when the
    /// world or the scope changed.
    pub(crate) fn current_quantities(&mut self) -> &Quantities {
        let world = shown(&self.world, &self.play);
        let revision = world.revision_version();
        let scope = self.quantities_scope();
        let playing = self.play.is_some();
        let stale = match &self.quantities.cache {
            Some((at, plan, when, _)) if *plan == scope => {
                *at != revision && (!playing || when.elapsed() >= Duration::from_secs(1))
            }
            _ => true,
        };
        if stale {
            let quantities = match scope {
                Some(plan) => Quantities::of(world, plan),
                None => Quantities::of(world, world.workspace()),
            };
            self.quantities.cache = Some((revision, scope, Instant::now(), quantities));
        }
        &self.quantities.cache.as_ref().expect("just filled").3
    }

    /// The Quantities tab ([`Pane::Quantities`]).
    pub(in crate::app) fn quantities_pane(&mut self, ui: &mut egui::Ui) {
        if self.project.is_none() {
            crate::widgets::empty_state(
                ui,
                icons::CALCULATOR,
                tr("No project open"),
                tr("Open a project to count what its buildings are made of."),
                None,
            );
            return;
        }
        let mut export_as = None;
        ui.horizontal_wrapped(|ui| {
            let editing = self.floor_plan_editing().is_some();
            let mut plan_only = self.quantities.plan_only && editing;
            if ui
                .add_enabled(
                    editing,
                    egui::Checkbox::new(&mut plan_only, tr("Only the plan being edited")),
                )
                .tip(tr("Count only the floor plan selected in the Scene view, with the levels inside it."))
                .on_disabled_hover_text(tr("Select a floor plan, or something in one, first."))
                .changed()
            {
                self.quantities.plan_only = plan_only;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(crate::theme::with_icon(icons::BRACKETS_CURLY, tr("JSON…")))
                    .tip(tr("Save these figures as JSON, for other programs."))
                    .clicked()
                {
                    export_as = Some(QuantitiesFormat::Json);
                }
                if ui
                    .button(crate::theme::with_icon(icons::FILE_CSV, tr("CSV…")))
                    .tip(tr("Save these figures as CSV, to open in a spreadsheet."))
                    .clicked()
                {
                    export_as = Some(QuantitiesFormat::Csv);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            for tab in QuantitiesTab::ALL {
                if crate::widgets::chip(ui, tab.label(), self.quantities.tab == tab).clicked() {
                    self.quantities.tab = tab;
                }
            }
        });
        ui.separator();
        let tab = self.quantities.tab;
        let quantities = self.current_quantities();
        if quantities.is_empty() {
            crate::widgets::empty_state(
                ui,
                icons::CALCULATOR,
                tr("Nothing to count"),
                tr(
                    "Draw a floor plan (Insert > Floor Plan) or add parts, and their walls, rooms, doors, windows, stairs and materials are counted here.",
                ),
                None,
            );
        } else {
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| quantities_tab(ui, quantities, tab));
        }
        if let Some(format) = export_as {
            self.export_quantities(format);
        }
    }

    /// File > Export > Quantities: asks where, then writes the panel's
    /// takeoff there in the unit lengths are shown in.
    pub(crate) fn export_quantities(&mut self, format: QuantitiesFormat) {
        let name = self
            .project
            .as_ref()
            .and_then(|project| project.folder.file_name())
            .map_or("Quantities".to_owned(), |name| {
                format!("{} quantities", name.to_string_lossy())
            });
        let Some(path) = rfd::FileDialog::new()
            .set_title(tr("Export quantities"))
            .set_file_name(format!("{name}.{}", format.extension()))
            .add_filter(format.extension().to_uppercase(), &[format.extension()])
            .save_file()
        else {
            return;
        };
        self.write_quantities(format, &path);
    }

    /// Writes the takeoff as `format` to `path`, and says how it went.
    pub(crate) fn write_quantities(&mut self, format: QuantitiesFormat, path: &Path) {
        let unit = lengths::shown();
        let text = format.write(self.current_quantities(), unit);
        match std::fs::write(path, text) {
            Ok(()) => {
                self.output
                    .info(format!("Wrote the quantities to {}.", path.display()));
                self.toasts.success(tr("Exported the quantities"));
            }
            Err(err) => {
                self.output.error(format!(
                    "Could not write the quantities to {}: {err}",
                    path.display()
                ));
                self.toasts
                    .error(tr("Could not export the quantities. Output says why."));
            }
        }
    }
}

/// One tab of the takeoff, as a table.
fn quantities_tab(ui: &mut egui::Ui, q: &Quantities, tab: QuantitiesTab) {
    let len = lengths::text;
    let area = lengths::area_text;
    let vol = lengths::volume_text;
    match tab {
        QuantitiesTab::Summary => {
            crate::widgets::section_label(ui, tr("Walls by material"));
            table(
                ui,
                "walls by material",
                &[
                    tr("Material"),
                    tr("Walls"),
                    tr_ctx("takeoff", "Length"),
                    tr("Net area"),
                    tr("Openings"),
                    tr_ctx("takeoff", "Volume"),
                ],
                q.wall_totals().iter().map(|t| {
                    vec![
                        t.material.clone(),
                        t.walls.to_string(),
                        len(t.length),
                        area(t.net_area),
                        area(t.openings_area),
                        vol(t.volume),
                    ]
                }),
            );
            crate::widgets::section_label(ui, tr("Totals"));
            let doors = count_kind(q, axcenity_procedural::floor_plan::OpeningKind::Door);
            let windows = count_kind(q, axcenity_procedural::floor_plan::OpeningKind::Window);
            let (baseboard, crown, handrail) = q
                .plans
                .iter()
                .map(|p| p.trims())
                .fold((0.0, 0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2));
            let risers: u32 = q
                .plans
                .iter()
                .flat_map(|p| &p.stairs)
                .map(|s| s.risers)
                .sum();
            table(
                ui,
                "totals",
                &[tr("What"), tr("Amount")],
                [
                    (tr("Floor area"), area(q.floor_area())),
                    (tr("Doors"), doors.to_string()),
                    (tr_ctx("takeoff", "Windows"), windows.to_string()),
                    (tr("Stair risers"), risers.to_string()),
                    (tr("Baseboard"), len(baseboard)),
                    (tr("Crown"), len(crown)),
                    (tr("Handrail"), len(handrail)),
                    (
                        tr("Parts"),
                        q.parts.iter().map(|p| p.count).sum::<usize>().to_string(),
                    ),
                ]
                .into_iter()
                .map(|(what, amount)| vec![what.to_owned(), amount]),
            );
            if q.has_phases() {
                phase_table(ui, q);
            }
        }
        QuantitiesTab::Walls => table(
            ui,
            "walls",
            &[
                tr("Plan"),
                tr("Wall"),
                tr_ctx("takeoff", "Length"),
                tr("Height"),
                tr("Thickness"),
                tr("Net area"),
                tr_ctx("takeoff", "Volume"),
            ],
            q.plans.iter().flat_map(|plan| {
                plan.walls.iter().map(|w| {
                    vec![
                        plan.name.clone(),
                        w.name.clone(),
                        len(w.length),
                        len(w.height),
                        len(w.thickness),
                        area(w.net_area),
                        vol(w.volume),
                    ]
                })
            }),
        ),
        QuantitiesTab::Rooms => table(
            ui,
            "rooms",
            &[
                tr("Plan"),
                tr("Room"),
                tr("Floor"),
                tr("Floor area"),
                tr("Ceiling area"),
                tr("Perimeter"),
                tr("Paint"),
            ],
            q.plans.iter().flat_map(|plan| {
                plan.rooms.iter().map(|r| {
                    vec![
                        plan.name.clone(),
                        r.name.clone(),
                        r.floor_material.clone(),
                        area(r.floor_area),
                        area(r.ceiling_area),
                        len(r.perimeter),
                        area(r.paint_area),
                    ]
                })
            }),
        ),
        QuantitiesTab::Openings => table(
            ui,
            "schedule",
            &[
                tr("Kind"),
                tr("Type"),
                tr("Count"),
                tr("Width"),
                tr("Height"),
                tr("Sill"),
                tr("Marks"),
            ],
            q.schedule().into_iter().map(|row| {
                vec![
                    tr_key_kind(row.kind).to_owned(),
                    row.preset,
                    row.count.to_string(),
                    len(row.width),
                    len(row.height),
                    len(row.sill),
                    row.marks.join(", "),
                ]
            }),
        ),
        QuantitiesTab::Stairs => {
            table(
                ui,
                "stairs",
                &[
                    tr("Plan"),
                    tr("Stair"),
                    tr("Risers"),
                    tr("Riser"),
                    tr("Treads"),
                    tr("Landings"),
                    tr("Handrail"),
                ],
                q.plans.iter().flat_map(|plan| {
                    plan.stairs.iter().map(|s| {
                        vec![
                            plan.name.clone(),
                            s.name.clone(),
                            s.risers.to_string(),
                            len(s.riser),
                            s.treads.to_string(),
                            s.landings.to_string(),
                            len(s.handrail),
                        ]
                    })
                }),
            );
            table(
                ui,
                "trims",
                &[
                    tr("Plan"),
                    tr("Baseboard"),
                    tr("Crown"),
                    tr("Handrail"),
                    tr("Posts"),
                    tr("Balusters"),
                ],
                q.plans.iter().map(|plan| {
                    let (baseboard, crown, handrail) = plan.trims();
                    vec![
                        plan.name.clone(),
                        len(baseboard),
                        len(crown),
                        len(handrail),
                        plan.railings
                            .iter()
                            .map(|r| r.posts)
                            .sum::<usize>()
                            .to_string(),
                        plan.railings
                            .iter()
                            .map(|r| r.balusters)
                            .sum::<usize>()
                            .to_string(),
                    ]
                }),
            );
        }
        QuantitiesTab::Parts => {
            // With phases marked, alike parts in two phases are two rows.
            let phased = q.has_phases();
            let mut header = vec![tr("Class"), tr("Material")];
            if phased {
                header.push(tr("Phase"));
            }
            header.extend([tr("Count"), tr_ctx("takeoff", "Volume")]);
            table(
                ui,
                "parts",
                &header,
                q.parts.iter().map(|p| {
                    let volume = if p.boxed_volume > 0.0 && p.volume == 0.0 {
                        tr_args("about {volume} (box)", &[("volume", &vol(p.boxed_volume))])
                    } else {
                        vol(p.volume)
                    };
                    let mut row = vec![p.class.clone(), p.material.clone()];
                    if phased {
                        row.push(tr(crate::phases::label(p.phase)).to_owned());
                    }
                    row.extend([p.count.to_string(), volume]);
                    row
                }),
            )
        }
    }
}

/// The Summary's renovation phases (Model > Measure > Phases): what each
/// phase adds up to, shown once anything is marked Demolish or New.
fn phase_table(ui: &mut egui::Ui, q: &Quantities) {
    crate::widgets::section_label(ui, tr("By renovation phase"));
    table(
        ui,
        "by phase",
        &[
            tr("Phase"),
            tr("Walls"),
            tr("Net area"),
            tr("Doors"),
            tr_ctx("takeoff", "Windows"),
            tr("Floor area"),
            tr("Parts"),
        ],
        q.phase_totals().iter().map(|t| {
            vec![
                tr(crate::phases::label(t.phase)).to_owned(),
                t.walls.to_string(),
                lengths::area_text(t.wall_area),
                t.doors.to_string(),
                t.windows.to_string(),
                lengths::area_text(t.floor_area),
                t.parts.to_string(),
            ]
        }),
    );
}

fn count_kind(q: &Quantities, kind: axcenity_procedural::floor_plan::OpeningKind) -> usize {
    q.plans
        .iter()
        .flat_map(|p| &p.openings)
        .filter(|o| o.kind == kind)
        .count()
}

fn tr_key_kind(kind: axcenity_procedural::floor_plan::OpeningKind) -> &'static str {
    use axcenity_procedural::floor_plan::OpeningKind;
    match kind {
        OpeningKind::Door => tr("Door"),
        OpeningKind::Window => tr_ctx("takeoff", "Window"),
        OpeningKind::Opening => tr("Opening"),
    }
}

/// A striped table: a header row, then `rows`. Shows "None" alone when
/// there are no rows.
fn table(
    ui: &mut egui::Ui,
    id: &str,
    header: &[&str],
    rows: impl IntoIterator<Item = Vec<String>>,
) {
    let mut rows = rows.into_iter().peekable();
    if rows.peek().is_none() {
        ui.weak(tr("None"));
        ui.add_space(crate::theme::space::S);
        return;
    }
    egui::Grid::new(("quantities", id))
        .striped(true)
        .num_columns(header.len())
        .show(ui, |ui| {
            for name in header {
                ui.strong(*name);
            }
            ui.end_row();
            for row in rows {
                for cell in row {
                    ui.label(cell);
                }
                ui.end_row();
            }
        });
    ui.add_space(crate::theme::space::S);
}

#[cfg(test)]
#[path = "quantities_tests.rs"]
mod tests;
