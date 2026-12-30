//! Make voice lines (the Lines panel's Announcements step,
//! `docs/editor/transit-lines.md`): every announcement the lines make
//! (`transit::announce::all_words`), read aloud by the optional voice
//! add-on (`axcenity-voice`, Settings ▸ Voices) one at a time on its own
//! thread, each saved in the project where the game looks for it
//! (`announce::voice_file`). Without the add-on, announcements chime and
//! show their words; nothing else is needed.
//!
//! With a voice installed the lines are made by themselves (Paul,
//! 2026-12-30: "there is no announcer voice like in most trains or
//! metros"): once the world has been still a moment and no track is being
//! drawn or stations clicked, each announcement without a voice line is
//! read, and the Transit bar shows how far it's got. Without one, the bar
//! offers **Add an announcer voice**, which opens Settings ▸ Voices.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use axcenity_procedural::transit::announce;
use axcenity_voice::{Line, Made, Model, Speaker, VoiceChoice};
use eframe::egui;

use axcenity_locale::{tr, tr_args};

use super::*;
use crate::widgets::Tip;

/// The announcer's voice when Qwen3's described voices are installed:
/// written in words, nobody's in particular.
const ANNOUNCER: &str = "A calm, clear announcer in her forties with a neutral American voice, speaking evenly and a little slowly, as over a station's speakers";

/// How long the world stays unchanged before voice lines are made by
/// themselves, so a name being typed isn't read at every letter.
const STILL_FOR: Duration = Duration::from_secs(3);
/// How often the voices installed are looked for again.
const LOOK_AGAIN: Duration = Duration::from_secs(5);

/// Make voice lines' state between frames.
#[derive(Default)]
pub(in crate::app) struct VoiceLines {
    speaker: Option<Speaker>,
    /// The words still to read, the one being read, and where each goes.
    queue: Vec<(String, PathBuf)>,
    reading: Option<(PathBuf, Receiver<Result<Made, String>>)>,
    pub made: usize,
    pub total: usize,
    pub problem: Option<String>,
    /// How many announcements have no voice line, for the world revision
    /// and lines made it was counted at.
    missing: Option<((u64, usize), usize)>,
    /// The undo history's last step seen and when it was first seen, so
    /// lines are made once nothing has been edited for [`STILL_FOR`].
    still: Option<(u64, Instant)>,
    /// The history's step a making stopped with a problem at: it isn't
    /// tried again by itself until something is edited.
    gave_up_at: Option<u64>,
    /// The voices installed, and when they were looked for.
    installed: Option<(Instant, Vec<Model>)>,
}

impl VoiceLines {
    /// Lines are being made.
    pub fn busy(&self) -> bool {
        self.reading.is_some() || !self.queue.is_empty()
    }
}

/// The voice the announcements are read in: Qwen3's described announcer,
/// else a preset voice, from what's installed.
pub(in crate::app) fn announcer(installed: &[Model]) -> Option<VoiceChoice> {
    let model = [Model::Described, Model::Preset, Model::Zonos]
        .into_iter()
        .find(|model| installed.contains(model))?;
    let voice = match model {
        Model::Described => ANNOUNCER.to_owned(),
        _ => crate::voices::first_voice(model, Some(true)),
    };
    Some(VoiceChoice { model, voice })
}

impl EditorApp {
    /// The voice models installed, read from the add-on's folder at most
    /// every [`LOOK_AGAIN`].
    pub(in crate::app) fn installed_voices(&mut self) -> Vec<Model> {
        let now = Instant::now();
        match &self.transit.voices.installed {
            Some((at, models)) if now.duration_since(*at) < LOOK_AGAIN => models.clone(),
            _ => {
                let models: Vec<Model> = crate::voices::default_layout()
                    .map(|layout| axcenity_voice::installed(&layout))
                    .unwrap_or_default();
                self.transit.voices.installed = Some((now, models.clone()));
                models
            }
        }
    }

    /// How many announcements have no voice line yet, counted again only
    /// when the world or the lines made change.
    pub(in crate::app) fn missing_voice_lines(&mut self) -> usize {
        let key = (self.world.revision_version(), self.transit.voices.made);
        match self.transit.voices.missing {
            Some((at, count)) if at == key => count,
            _ => {
                let count = self.unvoiced_announcements().len();
                self.transit.voices.missing = Some((key, count));
                count
            }
        }
    }

    /// Whether voice lines should start being made by themselves at
    /// `now` with `installed`: a voice to read them, a project to keep
    /// them in, some missing, nothing being made, no track being drawn or
    /// stations clicked (the words are still changing), and nothing
    /// edited for [`STILL_FOR`] (nor since a making last failed).
    pub(in crate::app) fn voice_lines_due(&mut self, installed: &[Model], now: Instant) -> bool {
        let (revision, editing) = self.history.revision();
        let voices = &mut self.transit.voices;
        match voices.still {
            Some((at, _)) if at == revision => {}
            _ => voices.still = Some((revision, now)),
        }
        if voices.busy()
            || voices.gave_up_at == Some(revision)
            || announcer(installed).is_none()
            || self.project.is_none()
            || self.transit.drawing_track
            || self.transit.adding
            || editing
        {
            return false;
        }
        let still = voices
            .still
            .is_some_and(|(_, since)| now.duration_since(since) >= STILL_FOR);
        still && self.missing_voice_lines() > 0
    }

    /// Each frame: goes on making voice lines, and starts by itself when
    /// they're due ([`Self::voice_lines_due`]).
    pub(in crate::app) fn keep_voice_lines(&mut self, ctx: &egui::Context) {
        if self.transit.voices.busy() {
            if self.follow_voice_lines() {
                ctx.request_repaint_after(Duration::from_millis(100));
            } else if self.transit.voices.problem.is_some() {
                self.transit.voices.gave_up_at = Some(self.history.revision().0);
            }
            return;
        }
        // Nothing to say, nothing to look for: no lines at all.
        if self.missing_voice_lines() == 0 {
            return;
        }
        let installed = self.installed_voices();
        if self.voice_lines_due(&installed, Instant::now()) {
            self.make_voice_lines();
            ctx.request_repaint();
        } else if announcer(&installed).is_some() {
            // Look again when the world will have been still long enough.
            ctx.request_repaint_after(STILL_FOR);
        }
    }

    /// Opens Settings at Voices, where the voice add-on is installed.
    pub(in crate::app) fn open_voice_settings(&mut self) {
        self.settings.open = true;
        self.settings.page = super::settings::SettingsPage::Voices;
    }

    /// The announcements with no voice line in the project yet, and where
    /// each one's goes.
    pub(in crate::app) fn unvoiced_announcements(&self) -> Vec<(String, PathBuf)> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        announce::all_words(&self.world)
            .into_iter()
            .map(|words| {
                let path = project.folder.join(announce::voice_file(&words));
                (words, path)
            })
            .filter(|(_, path)| !path.is_file())
            .collect()
    }

    /// Starts reading every announcement without a voice line aloud.
    pub(in crate::app) fn make_voice_lines(&mut self) {
        let voices = &mut self.transit.voices;
        voices.problem = None;
        let Some(layout) = crate::voices::default_layout() else {
            voices.problem = Some(tr("Install a voice in Settings ▸ Voices first.").to_owned());
            return;
        };
        let queue = self.unvoiced_announcements();
        let voices = &mut self.transit.voices;
        voices.made = 0;
        voices.total = queue.len();
        voices.queue = queue;
        voices.queue.reverse();
        voices.speaker.get_or_insert_with(|| Speaker::new(layout));
    }

    /// Each frame while lines are being made: saves one that's done and
    /// starts the next. True while there's more to come.
    pub(in crate::app) fn follow_voice_lines(&mut self) -> bool {
        let installed = self.installed_voices();
        let voices = &mut self.transit.voices;
        if let Some((path, receive)) = &voices.reading {
            match receive.try_recv() {
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => {
                    voices.problem =
                        Some(tr("The voice stopped before the line was made.").to_owned());
                    voices.queue.clear();
                }
                Ok(Err(why)) => {
                    voices.problem = Some(why);
                    voices.queue.clear();
                }
                Ok(Ok(made)) => {
                    let saved = path
                        .parent()
                        .map_or(Ok(()), std::fs::create_dir_all)
                        .and_then(|()| std::fs::write(path, &made.wav));
                    match saved {
                        Ok(()) => voices.made += 1,
                        Err(why) => {
                            voices.problem = Some(why.to_string());
                            voices.queue.clear();
                        }
                    }
                }
            }
            voices.reading = None;
        }
        let Some((words, path)) = voices.queue.pop() else {
            return false;
        };
        let (Some(speaker), Some(voice)) = (&voices.speaker, announcer(&installed)) else {
            voices.problem = Some(tr("Install a voice in Settings ▸ Voices first.").to_owned());
            voices.queue.clear();
            return false;
        };
        let line = Line::from_marked(&words, "", voice);
        voices.reading = Some((path, speaker.say(line)));
        true
    }

    /// The Lines panel's Announcements step.
    pub(in crate::app) fn line_voices_section(&mut self, ui: &mut egui::Ui, playing: bool) {
        crate::widgets::section_label(ui, tr("4  Announcements"));
        ui.label(
            egui::RichText::new(tr(
                "Platforms chime and say each train as it comes, and the words show as captions.",
            ))
            .weak(),
        );
        if self.transit.voices.busy() {
            let voices = &self.transit.voices;
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr_args(
                    "Making voice lines: {made} of {total}",
                    &[("made", &voices.made), ("total", &voices.total)],
                ));
            });
            return;
        }
        if let Some(problem) = &self.transit.voices.problem {
            ui.colored_label(theme::palette(ui.ctx()).error, problem);
        }
        let installed = self.installed_voices();
        if announcer(&installed).is_none() {
            ui.label(
                egui::RichText::new(tr(
                    "To have them read aloud, install a voice in Settings ▸ Voices. Until then they chime and show their words.",
                ))
                .weak(),
            );
            if ui.button(tr("Add an announcer voice")).clicked() {
                self.open_voice_settings();
            }
            return;
        }
        let missing = self.missing_voice_lines();
        if missing == 0 {
            ui.label(tr("Every announcement has its voice line."));
            return;
        }
        let made = self.transit.voices.made;
        if made > 0 {
            ui.label(tr_args("{made} voice lines made.", &[("made", &made)]));
        }
        let button = ui
            .add_enabled(
                !playing && self.project.is_some(),
                egui::Button::new(tr_args(
                    "Make voice lines ({count})",
                    &[("count", &missing)],
                )),
            )
            .tip(tr(
                "Reads each announcement aloud with the installed voice and saves it in the project's assets/voice/transit folder, where the game plays it after the chime.",
            ));
        if button.clicked() {
            self.make_voice_lines();
        }
    }
}
