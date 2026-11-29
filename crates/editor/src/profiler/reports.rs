//! The Profiler's **Reports** tab (performance initiative PI-2): Record a
//! stretch of Play, and stopping (or Stop) saves its report in the
//! project's `.axcenity/profiles/` as JSON and Markdown. The tab shows a
//! report's readings, filtered by name, beside an earlier one's with what
//! changed and whether it passes the regression thresholds, and exports the
//! comparison as Markdown.

use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText};

use super::Profiler;
use super::capture::{self, About, Capture, REPORTS_FOLDER, Report, Verdict};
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
        self.reports = ReportsTab {
            shown: saved.len().checked_sub(1),
            baseline: saved.len().checked_sub(2),
            folder,
            project: name.to_owned(),
            saved,
            ..ReportsTab::default()
        };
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
        let Some(mut report) = capture.report(About::now(&self.reports.project)) else {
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
                    "Saved as {} (and .md) in {REPORTS_FOLDER}.",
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
        ui.label(
            RichText::new(format!(
                "{}{} frames over {:.1} s, {}; engine {}",
                if report.project.is_empty() {
                    String::new()
                } else {
                    format!("{}: ", report.project)
                },
                report.frames,
                report.seconds,
                report.bound,
                report.engine
            ))
            .color(palette.text_secondary)
            .size(type_scale::CAPTION),
        );
        ui.horizontal_wrapped(|ui| {
            widgets::search_field(ui, &mut tab.filter, "Filter readings", 160.0);
            if ui
                .add(widgets::button(
                    widgets::Role::Secondary,
                    None,
                    "Export Markdown…",
                    &palette,
                ))
                .clicked()
            {
                let markdown = report.markdown(baseline);
                let picked = rfd::FileDialog::new()
                    .set_file_name(format!("{}.md", report.name))
                    .add_filter("Markdown", &["md"])
                    .save_file();
                if let Some(path) = picked {
                    tab.message = Some(match std::fs::write(&path, markdown) {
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
                let verdict = |change: &capture::Change| {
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
