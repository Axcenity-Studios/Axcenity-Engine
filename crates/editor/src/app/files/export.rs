use super::*;
pub(in crate::app) use crate::build_game::ExportTarget;
use crate::build_game::job::{BuildJob, Finished, Request};
use crate::{theme, toast, widgets};

/// The build profile picked last in this project, on this computer (R13).
const PICKED_PROFILE_FILE: &str = ".axcenity/build-profile.txt";

/// The build profile File > Build Game uses for the project at `folder`:
/// the one picked last if it's still there, else Release.
pub(in crate::app) fn picked_profile(folder: &Path) -> String {
    let picked = fs::read_to_string(folder.join(PICKED_PROFILE_FILE))
        .map(|text| text.trim().to_owned())
        .unwrap_or_default();
    let profiles = project::BuildProfiles::read(folder).unwrap_or_default();
    if profiles.get(&picked).is_some() {
        picked
    } else {
        project::RELEASE_PROFILE.to_owned()
    }
}

impl EditorApp {
    pub(in crate::app) fn export_game_with_dialog(&mut self) {
        self.export_game_for_with_dialog(ExportTarget::current());
    }

    /// Picks the build profile File > Build Game uses (R13), remembered for
    /// this project on this computer.
    pub(in crate::app) fn pick_build_profile(&mut self, name: &str) {
        let Some(project) = &self.project else {
            return;
        };
        let path = project.folder.join(PICKED_PROFILE_FILE);
        let written = path
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&path, format!("{name}\n")));
        if let Err(err) = written {
            self.output
                .error(format!("Could not remember the build profile: {err}"));
        }
    }

    pub(in crate::app) fn export_game_for_with_dialog(&mut self, target: ExportTarget) {
        let Some(project) = &self.project else {
            return;
        };
        if self.playing() {
            return;
        }
        let folder = project.folder.clone();
        if self.unsaved() && !self.save() {
            return;
        }
        let asked = std::time::Instant::now();
        let Some(destination) = rfd::FileDialog::new()
            .set_title("Build game: choose a folder")
            .set_directory(&folder)
            .pick_folder()
        else {
            if super::pickers::picker_never_opened(asked) {
                self.output.warning(format!(
                    "Build Game couldn't open a folder picker: this desktop has no XDG \
                     desktop portal or zenity. Install one, or build from a terminal with \
                     `axcenity-editor --build-game \"{}\" <folder>`.",
                    folder.display()
                ));
                self.toasts
                    .warning("No folder picker opened: see the Console.");
            }
            return;
        };
        self.export_game_to(&destination, target);
    }

    pub(super) fn export_game_to(&mut self, destination: &Path, target: ExportTarget) {
        let Some(project) = &self.project else {
            return;
        };
        if self.build_job.is_some() {
            self.toasts
                .warning("A game is already being built: wait for it, or cancel it.");
            return;
        }
        let folder = project.folder.clone();
        let editor = match std::env::current_exe() {
            Ok(editor) => editor,
            Err(err) => {
                self.output
                    .error(format!("Could not locate the editor executable: {err}"));
                return;
            }
        };
        let profile_name = picked_profile(&folder);
        let settings = match project::BuildProfiles::read(&folder) {
            Ok(profiles) => profiles.get(&profile_name).unwrap_or_default(),
            Err(err) => {
                self.output.error(format!(
                    "Could not build the game: {} can't be read: {err}.",
                    project::BUILD_PROFILES_FILE
                ));
                return;
            }
        };
        let steam_sdk = (!self.steam_sdk.trim().is_empty())
            .then(|| std::path::PathBuf::from(self.steam_sdk.trim()));
        self.build_job = Some(Box::new(BuildJob::start(Request {
            folder,
            destination: destination.to_owned(),
            target,
            profile_name,
            settings,
            world: Some(self.world.clone()),
            steam_sdk,
            editor,
        })));
        self.build_window_open = true;
    }

    /// Follows a running build: its window with a progress bar and Cancel,
    /// the status bar's work, and what it made once it ends.
    pub(in crate::app) fn build_game_frame(&mut self, ctx: &egui::Context) -> Option<toast::Busy> {
        let job = self.build_job.as_mut()?;
        if let Some(finished) = job.poll() {
            self.build_job = None;
            self.report_build(finished);
            return None;
        }
        // Keeps frames coming, so the bar moves without input.
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        let palette = theme::palette(ctx);
        let elapsed = job.started.elapsed().as_secs();
        let title = format!("Building for {}", target_name(job.target));
        let mut open = self.build_window_open;
        widgets::tool_window(icons::FILE_ARROW_UP, &title)
            .fit(420.0)
            .show(ctx, &mut open, |ui| {
                ui.label(&job.progress.text);
                ui.add(
                    egui::ProgressBar::new(job.progress.fraction.clamp(0.0, 1.0))
                        .show_percentage()
                        .desired_width(ui.available_width()),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "{} · into {}",
                        elapsed_text(elapsed),
                        job.destination.display()
                    ))
                    .color(palette.text_weak),
                );
                ui.add_space(theme::space::S);
                let cancel = widgets::button(
                    widgets::Role::Secondary,
                    Some(icons::X),
                    if job.cancelling() {
                        "Stopping…"
                    } else {
                        "Cancel"
                    },
                    &palette,
                );
                if ui.add_enabled(!job.cancelling(), cancel).clicked() {
                    job.cancel();
                }
            });
        self.build_window_open = open;
        Some(toast::Busy {
            text: format!(
                "Building for {}: {}",
                target_name(job.target),
                job.progress.text
            ),
            fraction: job.progress.fraction,
        })
    }

    /// Says in Output how a build went.
    fn report_build(&mut self, finished: Finished) {
        let Finished {
            target,
            destination,
            profile_name,
            result,
            player_note,
        } = finished;
        let built = match result {
            Ok(built) => built,
            Err(err) if err == "stopped" => {
                self.output.info("Build Game cancelled.".to_owned());
                self.toasts.warning("Build cancelled.");
                return;
            }
            Err(err) => {
                self.output
                    .error(format!("Could not build the game: {err}"));
                self.toasts.error("The game didn't build: see the Console.");
                return;
            }
        };
        if let Some(note) = player_note {
            self.output.warning(note);
        }
        for problem in &built.report.problems {
            self.output
                .warning(format!("Asset Check before the build: {problem}"));
        }
        if built.cooked > 0 {
            self.output
                .info(format!("Cooked {} textures for the build.", built.cooked));
        }
        for (path, reason) in &built.uncooked {
            self.output.warning(format!(
                "The texture `{path}` ships as it is (it couldn't be cooked: {reason})."
            ));
        }
        for note in &built.notes {
            self.output
                .warning(format!("{note} The build uses Axcenity's in its place."));
        }
        if let Some(note) = &built.steam_note {
            self.output.warning(note.clone());
        }
        if let Some(reason) = &built.unsigned {
            self.output.warning(format!(
                "The game's app couldn't be signed, so macOS may refuse to open it on \
                 another Mac (codesign: {reason})."
            ));
        }
        self.output.info(format!(
            "Built the game for {} with the {} profile to `{}` (run `{}`): game.axgame is {} \
             in {} files. Build report: `{}`.",
            target.directory(),
            profile_name,
            destination.display(),
            target.output_name(),
            project::file_size_text(built.report.game_file_bytes),
            built.report.files,
            built.report_path.display()
        ));
        if let Some(archive) = &built.archive {
            self.output.info(format!(
                "Copy `{}` to the {} computer and unzip it there: Windows can't mark the \
                 player as a program, and the zip keeps that mark.",
                archive.display(),
                target.directory()
            ));
        }
        self.toasts
            .success(format!("Built the game for {}.", target_name(target)));
    }
}

/// The OS's name for people.
pub(in crate::app) fn target_name(target: ExportTarget) -> &'static str {
    match target {
        ExportTarget::Windows => "Windows",
        ExportTarget::MacOS => "macOS",
        ExportTarget::Linux => "Linux",
    }
}

/// "12 s" or "3 min 4 s" since the build started.
fn elapsed_text(seconds: u64) -> String {
    if seconds < 60 {
        format!("{seconds} s")
    } else {
        format!("{} min {} s", seconds / 60, seconds % 60)
    }
}
