//! The Profiler's **Reports** tab (performance initiative PI-2): Record a
//! stretch of Play, and stopping (or Stop) saves its report in the
//! project's `.axcenity/profiles/` as JSON, CSV and Markdown. The tab shows a
//! report's readings, filtered by name, beside an earlier one's with what
//! changed and whether it passes the regression thresholds, and exports the
//! report or the comparison as Markdown or CSV.

use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText};

use super::Profiler;
use axcenity_perf_report::{Change, Context, Gpu, Report, Source, Verdict};

use super::capture::{Capture, REPORTS_FOLDER};
use crate::theme::{self, type_scale};
use crate::widgets;

/// The panel width from which a comparison is a four-column table.
const WIDE: f32 = 420.0;
/// The report pickers' widest.
const PICK_WIDTH: f32 = 220.0;

/// The Reports tab's state, kept in [`Profiler`] across Plays.
#[derive(Default)]
pub struct ReportsTab {
    /// The open project's reports folder; `None` with no project (reports
    /// are then kept only while the editor runs).
    folder: Option<PathBuf>,
    project: String,
    /// The level playing, for the reports' scene.
    scene: String,
    /// The viewport's graphics card, once known.
    gpu: Option<Gpu>,
    /// Every report: those saved in the folder, then this session's.
    pub(super) saved: Vec<Report>,
    /// Which report is shown (an index into `saved`; the newest unless
    /// picked).
    pub(super) shown: Option<usize>,
    /// Which it's compared with.
    pub(super) baseline: Option<usize>,
    filter: String,
    /// What the last save or export did.
    message: Option<String>,
}

impl Profiler {
    /// A project was opened: its reports are read from its folder.
    pub fn set_project(&mut self, folder: Option<&Path>, name: &str) {
        let folder = folder.map(|folder| folder.join(REPORTS_FOLDER));
        let saved = folder.as_deref().map(Report::load_all).unwrap_or_default();
        let gpu = self.reports.gpu.take();
        self.reports = ReportsTab {
            gpu,
            shown: saved.len().checked_sub(1),
            baseline: saved.len().checked_sub(2),
            folder,
            project: name.to_owned(),
            saved,
            ..ReportsTab::default()
        };
    }

    /// The viewport's graphics card, for reports and the Usage tab.
    pub fn set_gpu(&mut self, gpu: Gpu) {
        self.set_usage_card(&gpu);
        self.reports.gpu = Some(gpu);
    }

    /// The level about to play, for reports.
    pub fn set_scene(&mut self, scene: &str) {
        scene.clone_into(&mut self.reports.scene);
    }

    /// What the viewport drew with this frame, kept while recording.
    pub fn record_setup(&mut self, graphics: &axcenity_render::GraphicsSettings, size: (u32, u32)) {
        if let Some(capture) = &mut self.capture {
            capture.record_setup(graphics, size);
        }
    }

    /// Whether Record is on.
    pub fn is_recording(&self) -> bool {
        self.capture.is_some()
    }

    /// Record: keeps every frame from now until [`Self::stop_recording`]
    /// (or Stop). Only while playing.
    pub fn start_recording(&mut self) {
        if self.is_live() {
            self.capture = Some(Capture::default());
            self.reports.message = None;
        }
    }

    /// Stops recording, makes its report and saves it in the project's
    /// reports folder. The report, or `None` if too little was recorded.
    pub fn stop_recording(&mut self) -> Option<&Report> {
        let capture = self.capture.take()?;
        let mut context = Context::now(Source::current(
            "editor Play",
            &self.reports.project,
            &self.reports.scene,
        ));
        context.gpu = self.reports.gpu.clone();
        let Some(mut report) = capture.report(context) else {
            self.reports.message = Some("Too short to report: record at least two frames.".into());
            return None;
        };
        let tab = &mut self.reports;
        // Two reports made in the same second get numbers (saving checks the
        // folder too).
        if tab.saved.iter().any(|saved| saved.name == report.name) {
            let base = report.name.clone();
            report.name = (2..)
                .map(|number| format!("{base} ({number})"))
                .find(|name| tab.saved.iter().all(|saved| &saved.name != name))
                .expect("a free name");
        }
        tab.message = Some(match &tab.folder {
            Some(folder) => match report.save(folder) {
                Ok(path) => format!(
                    "Saved as {} (with .csv and .md) in {REPORTS_FOLDER}.",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ),
                Err(err) => format!("Couldn't save the report: {err}"),
            },
            None => "Not saved: no project is open.".to_owned(),
        });
        tab.saved.push(report);
        let newest = tab.saved.len() - 1;
        // The new report is shown against the one shown before it.
        tab.baseline = tab
            .shown
            .filter(|&shown| shown != newest)
            .or(newest.checked_sub(1));
        tab.shown = Some(newest);
        tab.saved.last()
    }

    /// The Reports tab.
    pub(super) fn reports_tab(&mut self, ui: &mut egui::Ui) {
        let palette = theme::palette(ui.ctx());
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| match &self.capture {
            Some(capture) => {
                let label = format!(
                    "Stop recording ({} frames, {:.1} s)",
                    capture.frames(),
                    capture.seconds()
                );
                if ui
                    .add(widgets::button(
                        widgets::Role::Danger,
                        Some(theme::icons::CIRCLE),
                        &label,
                        &palette,
                    ))
                    .clicked()
                {
                    self.stop_recording();
                }
            }
            None => {
                let record = ui
                    .add_enabled(
                        self.is_live(),
                        widgets::button(
                            widgets::Role::Primary,
                            Some(theme::icons::CIRCLE),
                            "Record",
                            &palette,
                        ),
                    )
                    .on_hover_text(
                        "Keep every frame until you stop, then save a report you can compare \
                             with later ones",
                    )
                    .on_disabled_hover_text("Press Play first");
                if record.clicked() {
                    self.start_recording();
                }
            }
        });
        if let Some(message) = &self.reports.message {
            ui.label(RichText::new(message).color(palette.text_secondary));
        }
        let tab = &mut self.reports;
        if tab.saved.is_empty() {
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Press Play, then Record, and play the part to measure. Stop recording (or \
                     Stop) saves a report: frame rate with its 1% and 0.1% lows, frame times, \
                     the CPU by step, the GPU by pass, draws and memory. Record the same part \
                     again after a change to compare them.",
                )
                .color(palette.text_secondary),
            );
            return;
        }
        let names: Vec<String> = tab.saved.iter().map(|report| report.name.clone()).collect();
        ui.add_space(4.0);
        crate::responsive::form(ui, "profiler reports pick", |ui| {
            ui.label("Report");
            let shown = tab.shown.unwrap_or(names.len() - 1);
            egui::ComboBox::from_id_salt("profiler report shown")
                .width(ui.available_width().min(PICK_WIDTH))
                .truncate()
                .selected_text(&names[shown])
                .show_ui(ui, |ui| {
                    for (index, name) in names.iter().enumerate() {
                        ui.selectable_value(&mut tab.shown, Some(index), name);
                    }
                });
            ui.end_row();
            ui.label("Compare with");
            egui::ComboBox::from_id_salt("profiler report baseline")
                .width(ui.available_width().min(PICK_WIDTH))
                .truncate()
                .selected_text(tab.baseline.map_or("Nothing", |index| &names[index]))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut tab.baseline, None, "Nothing");
                    for (index, name) in names.iter().enumerate() {
                        ui.selectable_value(&mut tab.baseline, Some(index), name);
                    }
                });
            ui.end_row();
        });
        let Some(report) = tab.shown.and_then(|index| tab.saved.get(index)) else {
            return;
        };
        let baseline = tab
            .baseline
            .filter(|&index| Some(index) != tab.shown)
            .and_then(|index| tab.saved.get(index));
        let source = &report.source;
        let mut about = match (source.project.is_empty(), source.scene.is_empty()) {
            (true, _) => String::new(),
            (false, true) => format!("{}: ", source.project),
            (false, false) => format!("{} ({}): ", source.project, source.scene),
        };
        about.push_str(&format!(
            "{} frames over {:.1} s, {}; engine {}",
            report.frames, report.seconds, report.bound, source.engine
        ));
        if let Some(size) = report.resolution {
            about.push_str(&format!(
                "; {} × {} at {:.0}%",
                size.width,
                size.height,
                size.render_scale * 100.0
            ));
        }
        if let Some(gpu) = &report.gpu {
            about.push_str(&format!("; {}", gpu.name));
        }
        ui.label(
            RichText::new(about)
                .color(palette.text_secondary)
                .size(type_scale::CAPTION),
        );
        if let Some(baseline) = baseline {
            let differences = report.differences(baseline);
            if !differences.is_empty() {
                ui.label(
                    RichText::new(format!(
                        "Not measured alike, so changes may not be the engine's: {}.",
                        differences.join("; ")
                    ))
                    .color(palette.warning)
                    .size(type_scale::CAPTION),
                );
            }
        }
        ui.horizontal_wrapped(|ui| {
            widgets::search_field(ui, &mut tab.filter, "Filter readings", 160.0);
            if ui
                .add(widgets::button(
                    widgets::Role::Secondary,
                    None,
                    "Export…",
                    &palette,
                ))
                .on_hover_text(
                    "Save this report, or its comparison, as Markdown to read and share or as \
                     CSV for a spreadsheet",
                )
                .clicked()
            {
                let picked = rfd::FileDialog::new()
                    .set_file_name(format!("{}.md", report.name))
                    .add_filter("Markdown", &["md"])
                    .add_filter("CSV", &["csv"])
                    .save_file();
                if let Some(path) = picked {
                    let csv = path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("csv"));
                    let text = match (csv, baseline) {
                        (true, Some(baseline)) => report.compare_csv(baseline),
                        (true, None) => report.csv(),
                        (false, _) => report.markdown(baseline),
                    };
                    tab.message = Some(match std::fs::write(&path, text) {
                        Ok(()) => format!("Exported to {}.", path.display()),
                        Err(err) => format!("Couldn't export: {err}"),
                    });
                }
            }
        });
        let filter = tab.filter.to_lowercase();
        let wanted = |name: &str| filter.is_empty() || name.to_lowercase().contains(&filter);
        ui.add_space(4.0);
        // Side by side in a wide panel; each reading over two lines in a
        // narrow one.
        let wide = ui.available_width() >= WIDE;
        match baseline {
            None => {
                egui::Grid::new("profiler report rows")
                    .num_columns(2)
                    .striped(true)
                    .show(ui, |ui| {
                        for row in report.rows().into_iter().filter(|row| wanted(&row.name)) {
                            ui.label(row.name.as_str());
                            ui.label(row.text());
                            ui.end_row();
                        }
                    });
            }
            Some(baseline) => {
                let changes: Vec<_> = report
                    .compare(baseline)
                    .into_iter()
                    .filter(|change| wanted(&change.name))
                    .collect();
                let verdict = |change: &Change| {
                    let color = match change.verdict {
                        Verdict::Better => palette.success,
                        Verdict::Same => palette.text_secondary,
                        Verdict::Worse => palette.warning,
                        Verdict::Regression => palette.error,
                    };
                    let share = change
                        .share
                        .map(|share| format!("{:+.1}% ", share * 100.0))
                        .unwrap_or_default();
                    RichText::new(format!("{share}{}", change.verdict.label())).color(color)
                };
                if wide {
                    egui::Grid::new("profiler report changes")
                        .num_columns(4)
                        .striped(true)
                        .show(ui, |ui| {
                            for title in ["Reading", "Before", "After", "Change"] {
                                ui.label(RichText::new(title).strong());
                            }
                            ui.end_row();
                            for change in &changes {
                                ui.label(change.name.as_str());
                                ui.label(change.before.as_str());
                                ui.label(change.after.as_str());
                                ui.label(verdict(change));
                                ui.end_row();
                            }
                        });
                } else {
                    for change in &changes {
                        ui.label(RichText::new(change.name.as_str()).strong());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("{} → {}", change.before, change.after));
                            ui.label(verdict(change));
                        });
                        ui.add_space(2.0);
                    }
                }
                ui.label(
                    RichText::new(
                        "A regression is a median frame rate 3% lower, a low 5% lower or memory 5% \
                         higher. Runs vary: record both again before believing one.",
                    )
                    .color(palette.text_weak)
                    .size(type_scale::CAPTION),
                );
            }
        }
    }
}
