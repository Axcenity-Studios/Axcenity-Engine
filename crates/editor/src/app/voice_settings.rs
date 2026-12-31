//! Settings ▸ Voices: installs and removes the optional voice add-on's
//! models (`axcenity-voice`; the editor's names for them, `voices.rs`).
//!
//! An install runs on a thread of its own (it downloads gigabytes and
//! can build a program), so it never holds the editor; what it's doing is
//! taken in each frame by [`EditorApp::voices_frame`], whether or not
//! Settings is open. One install or removal runs at a time.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use axcenity_locale::{tr, tr_args, tr_key};
use axcenity_voice::install::Stage;
use axcenity_voice::{Layout, Model, RunsOn, Status};

use super::settings::{found, page_title, section};
use super::*;
use crate::theme::{self, icons, space};
use crate::voices;

/// What the install thread says.
enum Event {
    Stage(Stage),
    Done(Result<(), String>),
}

/// An install or removal running.
struct Job {
    model: Model,
    removing: bool,
    stage: Option<Stage>,
    receive: Receiver<Event>,
    cancel: Arc<AtomicBool>,
}

/// The page's state.
#[derive(Default)]
pub(crate) struct VoicesUi {
    /// Where the add-on goes (`None` with no data folder).
    layout: Option<Layout>,
    /// What's installed, read when the page is first drawn and after each
    /// job.
    status: Option<Status>,
    job: Option<Job>,
    /// The last result, and whether it was a problem.
    note: Option<(String, bool)>,
}

impl EditorApp {
    /// Keeps the voice add-on in `layout`.
    pub fn set_voices(&mut self, layout: Option<Layout>) {
        self.voices.layout = layout;
        self.voices.status = None;
    }

    /// Starts installing (or removing) `model` on a thread.
    fn voice_job(&mut self, model: Model, removing: bool) {
        let Some(layout) = self.voices.layout.clone() else {
            return;
        };
        if self.voices.job.is_some() {
            return;
        }
        let (send, receive) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        std::thread::Builder::new()
            .name("voice-install".into())
            .spawn(move || {
                let result = if removing {
                    axcenity_voice::install::remove(&layout, model)
                } else {
                    let progress = send.clone();
                    axcenity_voice::install::install(
                        &layout,
                        &[model],
                        &mut |stage| {
                            let _ = progress.send(Event::Stage(stage));
                        },
                        &stop,
                    )
                };
                let _ = send.send(Event::Done(result));
            })
            .ok();
        self.voices.note = None;
        self.voices.job = Some(Job {
            model,
            removing,
            stage: None,
            receive,
            cancel,
        });
    }

    /// Each frame: follows a running install and takes in its result.
    pub(super) fn voices_frame(&mut self, ctx: &egui::Context) {
        let Some(job) = &mut self.voices.job else {
            return;
        };
        let mut done = None;
        loop {
            match job.receive.try_recv() {
                Ok(Event::Stage(stage)) => job.stage = Some(stage),
                Ok(Event::Done(result)) => {
                    done = Some(result);
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    done = Some(Err(tr("The install stopped.").to_owned()));
                    break;
                }
            }
        }
        let Some(result) = done else {
            ctx.request_repaint_after(Duration::from_millis(250));
            return;
        };
        let (model, removing, cancelled) =
            (job.model, job.removing, job.cancel.load(Ordering::Relaxed));
        self.voices.job = None;
        self.voices.status = None;
        let name = voices::name(model);
        let note = match result {
            Ok(()) if removing => (tr_args("Removed {voice}.", &[("voice", &name)]), false),
            Ok(()) => (
                tr_args(
                    "{voice} is installed. Pick it for a character in Character Studio \
                     (Expressions ▸ Speak a line).",
                    &[("voice", &name)],
                ),
                false,
            ),
            Err(_) if cancelled => (
                tr("Install cancelled. What it downloaded is kept for next time.").to_owned(),
                false,
            ),
            Err(problem) => (problem, true),
        };
        if note.1 {
            self.output.error(format!("Voices: {}", note.0));
        } else {
            self.output.info(note.0.clone());
        }
        self.voices.note = Some(note);
    }

    /// The Voices page.
    pub(super) fn voices_page(&mut self, ui: &mut egui::Ui) {
        page_title(
            ui,
            tr("Voices"),
            tr(
                "Optional voices that say characters' lines out loud in Character Studio, and read a transit line's announcements: once one is installed, they're made by themselves.",
            ),
        );
        let palette = theme::palette(ui.ctx());
        let weak = |ui: &mut egui::Ui, text: &str| {
            ui.add(egui::Label::new(egui::RichText::new(text).color(palette.text_weak)).wrap());
        };
        let layout = self.voices.layout.clone();
        if layout.is_none() {
            weak(
                ui,
                tr(
                    "This computer has no folder for the editor's data, so voices can't be \
                     installed.",
                ),
            );
        }
        weak(
            ui,
            tr(
                "Each voice downloads from Hugging Face when you install it and stays on this \
                 computer. Nothing is added to projects or games: they only get the voice lines \
                 you save, as sounds and lip syncs.",
            ),
        );
        weak(
            ui,
            tr(
                "Voices run on the graphics card where they can (NVIDIA, AMD on Linux, Apple), \
                 otherwise on the processor, which takes about half a minute a line.",
            ),
        );
        ui.add_space(space::M);
        if self.voices.status.is_none()
            && let Some(layout) = &layout
        {
            self.voices.status = Some(axcenity_voice::status(layout));
        }
        let status = self.voices.status.clone().unwrap_or_default();

        section(ui, tr_key("Voice models"));
        let busy = self.voices.job.is_some() || layout.is_none();
        // With none installed, each Install says what it brings and how
        // big it is, so the choice is made right there (the 2026-12-31
        // walk came here from "Add an announcer voice").
        let none_installed = Model::ALL.iter().all(|&model| !status.has(model));
        let mut asked = None;
        for model in Model::ALL {
            ui.add_space(space::S);
            let installed = status.has(model);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(theme::with_icon(icons::USER_SOUND, voices::name(model)))
                        .strong(),
                );
                if installed {
                    ui.colored_label(palette.success, tr("installed"));
                } else {
                    ui.label(
                        egui::RichText::new(tr_args(
                            "{size} download",
                            &[("size", &voices::size(model.download_size()))],
                        ))
                        .color(palette.text_weak),
                    );
                }
            });
            weak(ui, voices::about(model));
            ui.horizontal_wrapped(|ui| {
                if installed {
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(theme::with_icon(icons::TRASH, tr("Remove"))),
                        )
                        .on_hover_text(tr(
                            "Delete its download. Voice lines already saved keep working.",
                        ))
                        .clicked()
                    {
                        asked = Some((model, true));
                    }
                } else if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(theme::with_icon(icons::DOWNLOAD_SIMPLE, tr("Install"))),
                    )
                    .on_hover_text(tr(
                        "Download it from Hugging Face and set it up. It takes a while: you can \
                         keep working.",
                    ))
                    .clicked()
                {
                    asked = Some((model, false));
                }
                if !installed && none_installed {
                    weak(
                        ui,
                        &tr_args(
                            "Installing it lets characters speak their lines and the announcer read each station out loud: a {size} download.",
                            &[("size", &voices::size(model.download_size()))],
                        ),
                    );
                }
            });
            if model == Model::Zonos && !installed {
                let missing = axcenity_voice::install::missing_build_tools();
                if !missing.is_empty() {
                    ui.colored_label(
                        palette.warning,
                        tr_args(
                            "Install {tools} first to build it.",
                            &[("tools", &missing.join(", "))],
                        ),
                    );
                }
            }
            if let Some(job) = &self.voices.job
                && job.model == model
            {
                let job_stage = job.stage.clone();
                let removing = job.removing;
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(if removing {
                        tr("Removing…").to_owned()
                    } else {
                        stage_text(job_stage.as_ref())
                    });
                });
                if let Some(Stage::Download { done, total, .. }) = job_stage {
                    ui.add(
                        egui::ProgressBar::new(done as f32 / total.max(1) as f32).show_percentage(),
                    );
                }
                if !removing && ui.button(tr("Cancel")).clicked() {
                    job.cancel.store(true, Ordering::Relaxed);
                }
            }
        }
        if let Some((model, removing)) = asked {
            self.voice_job(model, removing);
        }
        if let Some((note, problem)) = &self.voices.note {
            ui.add_space(space::S);
            let color = if *problem {
                palette.error
            } else {
                palette.text_secondary
            };
            ui.add(egui::Label::new(egui::RichText::new(note.as_str()).color(color)).wrap());
        }
        ui.add_space(space::L);

        let Some(layout) = layout else {
            return;
        };
        section(ui, tr_key("On this computer"));
        if let Some(device) = &status.python_device {
            weak(
                ui,
                &tr_args("Qwen3 runs on: {device}", &[("device", device)]),
            );
        }
        let qwen = status.has(Model::Described) || status.has(Model::Preset);
        if qwen
            && status
                .python_device
                .as_deref()
                .is_some_and(|device| device != "cpu")
        {
            runs_on_choice(ui, &layout, &mut self.voices.note);
        }
        if let Some(build) = &status.zonos_build {
            let on = if build == "cpu" {
                tr("the processor")
            } else {
                tr("the graphics card")
            };
            weak(ui, &tr_args("ZONOS3 runs on: {device}", &[("device", &on)]));
        }
        weak(
            ui,
            &tr_args(
                "Voices use {size} in {folder}. The last install's details are in install.log \
                 there.",
                &[
                    ("size", &voices::size(status.bytes)),
                    ("folder", &layout.root.display().to_string()),
                ],
            ),
        );
        let row = ui.button(theme::with_icon(icons::FOLDER_OPEN, tr("Show files")));
        found(ui, &row, "Show files");
        if row.clicked() {
            let _ = std::fs::create_dir_all(&layout.root);
            if let Err(err) = crate::asset_inventory::open_folder(&layout.root) {
                self.voices.note = Some((err.to_string(), true));
            }
        }
    }
}

/// Where Qwen3 makes lines: sharing the graphics card with the screen (the
/// default), the card at full speed, or the processor.
fn runs_on_choice(ui: &mut egui::Ui, layout: &Layout, note: &mut Option<(String, bool)>) {
    let palette = theme::palette(ui.ctx());
    ui.add_space(space::S);
    ui.label(tr("Qwen3 makes lines on"));
    let current = layout.runs_on();
    for runs in RunsOn::ALL {
        let (label, about) = match runs {
            RunsOn::CardShared => (
                tr("The graphics card, shared with the screen"),
                tr(
                    "Pauses between steps so the screen keeps drawing smoothly. Lines take \
                    about as long.",
                ),
            ),
            RunsOn::CardFull => (
                tr("The graphics card, full speed"),
                tr(
                    "No pauses. The screen can stutter or flicker while a line is made, \
                    since the voice keeps the card busy.",
                ),
            ),
            RunsOn::Processor => (
                tr("The processor"),
                tr(
                    "Leaves the graphics card alone. A line takes about four times as \
                    long.",
                ),
            ),
        };
        if ui.radio(current == runs, label).clicked()
            && current != runs
            && let Err(err) = layout.set_runs_on(runs)
        {
            *note = Some((err.to_string(), true));
        }
        ui.indent(("voices runs on", runs as u8), |ui| {
            ui.add(
                egui::Label::new(egui::RichText::new(about).small().color(palette.text_weak))
                    .wrap(),
            );
        });
    }
    ui.add_space(space::S);
}

/// What an install stage is doing, for the page.
fn stage_text(stage: Option<&Stage>) -> String {
    match stage {
        None | Some(Stage::Tools) => tr("Getting the installer…").to_owned(),
        Some(Stage::Python) => tr("Setting up Python…").to_owned(),
        Some(Stage::Torch) => tr("Installing PyTorch for this computer…").to_owned(),
        Some(Stage::Packages) => tr("Installing Qwen3's libraries…").to_owned(),
        Some(Stage::Download { done, total, .. }) => tr_args(
            "Downloading the model: {done} of {total}…",
            &[
                ("done", &voices::size(*done)),
                ("total", &voices::size(*total)),
            ],
        ),
        Some(Stage::Source) => tr("Getting ZONOS3's source…").to_owned(),
        Some(Stage::Build) => tr("Building ZONOS3 (several minutes)…").to_owned(),
        Some(Stage::Check) => tr("Trying it out…").to_owned(),
    }
}

#[cfg(test)]
#[path = "voice_settings_tests.rs"]
mod tests;
