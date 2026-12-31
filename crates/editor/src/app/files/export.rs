use super::*;
pub(in crate::app) use crate::build_game::ExportTarget;
use crate::build_game::job::{self, BuildJob, Finished, Request, STOPPED};
use crate::build_game::player::{PlayerSource, Program};
use crate::{theme, toast, widgets};

/// The build profile picked last in this project, on this computer (R13).
const PICKED_PROFILE_FILE: &str = ".axcenity/build-profile.txt";
/// Where builds of this project went last, on this computer.
const BUILD_FOLDER_FILE: &str = ".axcenity/build-folder.txt";
/// The systems ticked last in this project, on this computer.
const BUILD_SYSTEMS_FILE: &str = ".axcenity/build-systems.txt";
/// The systems whose dedicated server was ticked last (P2.1).
const BUILD_SERVERS_FILE: &str = ".axcenity/build-servers.txt";
/// "off" when Zip for sharing was turned off last, on this computer.
const BUILD_ZIP_FILE: &str = ".axcenity/build-zip.txt";

/// Shown under the macOS system in Build Game: Axcenity can only sign a Mac
/// game ad hoc, so publishing one for Apple devices takes the developer's own
/// Apple membership ([install.md](../../../../../docs/project/install.md)).
const APPLE_NOTE: &str = "Apple doesn't sign games built here. To publish one for Mac, iPhone or \
     iPad without a warning, sign it with your own Apple Developer membership.";

/// File > Build Game's window: which systems, where, then the build's
/// progress and what it made.
#[derive(Default)]
pub(in crate::app) struct BuildWindow {
    pub open: bool,
    /// Ticked systems, in [`ExportTarget::ALL`]'s order.
    systems: [bool; 4],
    /// The folder the game's folder goes in.
    folder: String,
    /// What each system's build would use, worked out when the window
    /// opens.
    sources: Vec<(ExportTarget, PlayerSource)>,
    /// Ticked dedicated servers, in [`ExportTarget::DESKTOP`]'s order.
    servers: [bool; 3],
    /// Where each system's server would come from.
    server_sources: Vec<(ExportTarget, PlayerSource)>,
    /// Zip for sharing: each system's game also zipped into one file to
    /// send. On unless it was turned off last time.
    zip: bool,
    /// The last build's results: each build's name and what it made, or
    /// why it failed.
    results: Vec<(String, Result<Made, String>)>,
}

/// What one build made, for the window.
struct Made {
    /// The system's folder.
    folder: std::path::PathBuf,
    /// The zip to send, when there is one.
    archive: Option<std::path::PathBuf>,
    /// What the friend it's sent to does with it, for a game's zip.
    friend: Option<String>,
}

/// The folder Build Game suggests for the project at `folder`: where it
/// went last, else `Builds` beside the project (never inside it).
fn suggested_build_folder(folder: &Path) -> std::path::PathBuf {
    if let Ok(text) = fs::read_to_string(folder.join(BUILD_FOLDER_FILE)) {
        let saved = text.trim();
        if !saved.is_empty() {
            return std::path::PathBuf::from(saved);
        }
    }
    folder
        .parent()
        .map_or_else(|| folder.join("Builds"), |parent| parent.join("Builds"))
}

/// Remembers `value` in the project's `.axcenity/<file>`.
fn remember(folder: &Path, file: &str, value: &str) -> std::io::Result<()> {
    let path = folder.join(file);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, format!("{value}\n"))
}

/// Shows `file` in its folder in the system's file manager: picked out
/// where the file manager can do that (Windows, macOS), else its folder.
fn show_in_folder(file: &Path) -> std::io::Result<()> {
    if cfg!(windows) {
        // Explorer wants `/select,` and the path as one argument.
        let mut select = std::ffi::OsString::from("/select,");
        select.push(file);
        std::process::Command::new("explorer").arg(select).spawn()?;
        Ok(())
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open")
            .arg("-R")
            .arg(file)
            .spawn()?;
        Ok(())
    } else {
        reveal(file.parent().unwrap_or(file))
    }
}

/// One line on what a friend does with `zip`, a game built for `target`
/// whose program is `program`: unzip it and open the program, and get past
/// the warning their system shows for a game nobody paid to sign.
fn friend_line(target: ExportTarget, zip: &str, program: &str) -> String {
    match target {
        ExportTarget::Windows => format!(
            "Send {zip}. Your friend unzips it and opens {program}. Windows may say \"Windows \
             protected your PC\" because the game isn't signed: they click More info, then Run \
             anyway."
        ),
        ExportTarget::MacOS => format!(
            "Send {zip}. Your friend unzips it and opens {program}. The first time, macOS stops \
             it because Apple hasn't checked it: they click Done, then Open Anyway in System \
             Settings › Privacy & Security."
        ),
        ExportTarget::Linux => format!(
            "Send {zip}. Your friend unzips it and opens {program}; the zip keeps it runnable."
        ),
        ExportTarget::Web => format!(
            "Upload {zip} to itch.io as an HTML game, then send your friend the page's link."
        ),
    }
}

/// Shows `folder` in the system's file manager.
fn reveal(folder: &Path) -> std::io::Result<()> {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program).arg(folder).spawn()?;
    Ok(())
}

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
    /// File > Build Game: the window, with this system ticked as well as
    /// what was ticked last time.
    pub(in crate::app) fn export_game_with_dialog(&mut self) {
        self.open_build_window(None);
    }

    /// File > Build Game ▸ For <system>: the window with only that system.
    pub(in crate::app) fn export_game_for_with_dialog(&mut self, target: ExportTarget) {
        self.open_build_window(Some(target));
    }

    /// Picks the build profile File > Build Game uses (R13), remembered for
    /// this project on this computer.
    pub(in crate::app) fn pick_build_profile(&mut self, name: &str) {
        let Some(project) = &self.project else {
            return;
        };
        if let Err(err) = remember(&project.folder, PICKED_PROFILE_FILE, name) {
            self.output
                .error(format!("Could not remember the build profile: {err}"));
        }
    }

    fn open_build_window(&mut self, only: Option<ExportTarget>) {
        let Some(project) = &self.project else {
            return;
        };
        if self.playing() {
            return;
        }
        let folder = project.folder.clone();
        let window = &mut self.build_window;
        window.open = true;
        if self.build_job.is_some() {
            return;
        }
        window.results.clear();
        window.sources = std::env::current_exe()
            .map(|editor| job::player_sources(&editor))
            .unwrap_or_default();
        window.server_sources = std::env::current_exe()
            .map(|editor| job::server_sources(&editor))
            .unwrap_or_default();
        let saved_servers = fs::read_to_string(folder.join(BUILD_SERVERS_FILE)).unwrap_or_default();
        for (index, target) in ExportTarget::DESKTOP.into_iter().enumerate() {
            window.servers[index] = only.is_none()
                && saved_servers
                    .split_whitespace()
                    .any(|name| name == target.directory());
        }
        if window.folder.is_empty() {
            window.folder = suggested_build_folder(&folder).display().to_string();
        }
        window.zip =
            !fs::read_to_string(folder.join(BUILD_ZIP_FILE)).is_ok_and(|text| text.trim() == "off");
        let saved = fs::read_to_string(folder.join(BUILD_SYSTEMS_FILE)).unwrap_or_default();
        for (index, target) in ExportTarget::ALL.into_iter().enumerate() {
            window.systems[index] = match only {
                Some(only) => only == target,
                None => {
                    target == ExportTarget::current()
                        || saved
                            .split_whitespace()
                            .any(|name| name == target.directory())
                }
            };
        }
    }

    /// Starts building the ticked systems into the window's folder.
    fn start_build(&mut self) {
        let Some(project) = &self.project else {
            return;
        };
        if self.build_job.is_some() {
            return;
        }
        let folder = project.folder.clone();
        let window = &self.build_window;
        let targets: Vec<ExportTarget> = ExportTarget::ALL
            .into_iter()
            .zip(window.systems)
            .filter_map(|(target, ticked)| ticked.then_some(target))
            .collect();
        let servers: Vec<ExportTarget> = ExportTarget::DESKTOP
            .into_iter()
            .zip(window.servers)
            .filter_map(|(target, ticked)| ticked.then_some(target))
            .collect();
        let destination = std::path::PathBuf::from(window.folder.trim());
        if (targets.is_empty() && servers.is_empty()) || window.folder.trim().is_empty() {
            return;
        }
        if self.unsaved() && !self.save() {
            return;
        }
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
        // Remembered for next time; a failure only loses the suggestion.
        let names: Vec<&str> = targets.iter().map(|target| target.directory()).collect();
        let _ = remember(&folder, BUILD_SYSTEMS_FILE, &names.join(" "));
        let server_names: Vec<&str> = servers.iter().map(|target| target.directory()).collect();
        let _ = remember(&folder, BUILD_SERVERS_FILE, &server_names.join(" "));
        let _ = remember(
            &folder,
            BUILD_FOLDER_FILE,
            &destination.display().to_string(),
        );
        let zip = self.build_window.zip;
        let _ = remember(&folder, BUILD_ZIP_FILE, if zip { "on" } else { "off" });
        let steam_sdk = (!self.steam_sdk.trim().is_empty())
            .then(|| std::path::PathBuf::from(self.steam_sdk.trim()));
        self.build_window.results.clear();
        self.build_job = Some(Box::new(BuildJob::start(Request {
            folder,
            destination,
            targets,
            servers,
            profile_name,
            settings,
            world: Some(self.world.clone()),
            steam_sdk,
            editor,
            zip,
        })));
    }

    /// Asks for the folder builds go in.
    fn choose_build_folder(&mut self) {
        let asked = std::time::Instant::now();
        let start = std::path::PathBuf::from(self.build_window.folder.trim());
        let mut dialog = rfd::FileDialog::new().set_title("Build Game: where builds go");
        if start.is_dir() {
            dialog = dialog.set_directory(&start);
        } else if let Some(parent) = start.parent().filter(|parent| parent.is_dir()) {
            dialog = dialog.set_directory(parent);
        }
        match dialog.pick_folder() {
            Some(folder) => self.build_window.folder = folder.display().to_string(),
            None if super::pickers::picker_never_opened(asked) => {
                self.output.warning(
                    "Build Game couldn't open a folder picker: this desktop has no XDG \
                     desktop portal or zenity. Type the folder in the box instead."
                        .to_owned(),
                );
                self.toasts
                    .warning("No folder picker opened: type the folder instead.");
            }
            None => {}
        }
    }

    /// File > Build Game's window, and following a running build: the
    /// status bar's work, and what it made once it ends.
    pub(in crate::app) fn build_game_frame(&mut self, ctx: &egui::Context) -> Option<toast::Busy> {
        if let Some(finished) = self.build_job.as_mut().and_then(|job| job.poll()) {
            self.build_job = None;
            self.report_build(finished);
        }
        if self.build_window.open {
            self.build_window_ui(ctx);
        }
        let job = self.build_job.as_ref()?;
        // Keeps frames coming, so the bar moves without input.
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        Some(toast::Busy {
            text: format!("Building the game: {}", job.progress.text),
            fraction: job.progress.fraction,
        })
    }

    fn build_window_ui(&mut self, ctx: &egui::Context) {
        let palette = theme::palette(ctx);
        let mut open = self.build_window.open;
        let mut build = false;
        let mut choose = false;
        let mut reveal_folder = None;
        let mut show_file = None;
        let name = self
            .project
            .as_ref()
            .and_then(|project| project::project_name(&project.folder))
            .unwrap_or_else(|| "Game".to_owned());
        let game_folder = crate::build_game::file_name_for(&name);
        widgets::tool_window(icons::FILE_ARROW_UP, "Build Game")
            .fit(460.0)
            .show(ctx, &mut open, |ui| {
                if let Some(job) = &self.build_job {
                    let elapsed = job.started.elapsed().as_secs();
                    ui.label(&job.progress.text);
                    ui.add(
                        egui::ProgressBar::new(job.progress.fraction.clamp(0.0, 1.0))
                            .show_percentage()
                            .desired_width(ui.available_width()),
                    );
                    let systems: Vec<String> = job
                        .targets
                        .iter()
                        .map(|&target| job::build_label(target, Program::Player))
                        .chain(
                            job.servers
                                .iter()
                                .map(|&target| job::build_label(target, Program::Server)),
                        )
                        .collect();
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · {} · into {}",
                            systems.join(", "),
                            elapsed_text(elapsed),
                            job.destination.join(&game_folder).display()
                        ))
                        .color(palette.text_weak),
                    );
                    ui.label(
                        egui::RichText::new(
                            "You can close this window and keep working: the status bar \
                             shows the build.",
                        )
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
                    return;
                }
                let window = &mut self.build_window;
                // What a first game is built for comes first: the one file
                // to send a friend (the first-game walk, 2026-12-30).
                ui.checkbox(&mut window.zip, "Zip for sharing");
                ui.indent("build zip", |ui| {
                    ui.label(
                        egui::RichText::new(
                            "Makes one .zip of each system's game: the file to send a friend. \
                             It holds only the game, none of the project's files.",
                        )
                        .color(palette.text_weak),
                    );
                });
                ui.add_space(theme::space::S);
                ui.strong("Which computers it runs on");
                for (index, (target, source)) in window.sources.iter().enumerate() {
                    let can = !matches!(source, PlayerSource::Unavailable(_));
                    let slot = ExportTarget::ALL
                        .iter()
                        .position(|t| t == target)
                        .unwrap_or(index);
                    if !can {
                        window.systems[slot] = false;
                    }
                    let response = ui.add_enabled(
                        can,
                        egui::Checkbox::new(&mut window.systems[slot], target.label()),
                    );
                    // One plain line each; how it's made is on hover, and
                    // why one can't be made here on the box.
                    let (note, how) = match source {
                        PlayerSource::Shipped(_) if *target == ExportTarget::Web => (
                            "A web page, and a zip for itch.io.",
                            "Uses the web player that came with the editor.",
                        ),
                        PlayerSource::Shipped(_) => (
                            "Ready to build.",
                            "Uses the player that came with the editor.",
                        ),
                        PlayerSource::Compiled { .. } if *target == ExportTarget::Web => (
                            "A web page, and a zip for itch.io. The first build takes a while.",
                            "Compiles the web player from the engine's source first (the C++ \
                             compiler for it is downloaded once).",
                        ),
                        PlayerSource::Compiled { .. } if *target == ExportTarget::current() => (
                            "Ready to build. The first build takes a few minutes.",
                            "Compiles the player from the engine's source first (quick when \
                             it's up to date).",
                        ),
                        PlayerSource::Compiled { .. } => (
                            "May need extra tools on this computer; the build says which.",
                            "Compiles the player for it from the engine's source; needs that \
                             system's Rust target and linker (the build says how if missing).",
                        ),
                        PlayerSource::Unavailable(_) => ("Can't be built on this computer.", ""),
                    };
                    if let PlayerSource::Unavailable(why) = source {
                        response.on_disabled_hover_text(why.as_str());
                    } else {
                        response.on_hover_text(how);
                    }
                    ui.indent(("build system", index), |ui| {
                        let line = ui.label(egui::RichText::new(note).color(palette.text_weak));
                        if let PlayerSource::Unavailable(why) = source {
                            line.on_hover_text(why.as_str());
                        }
                        if *target == ExportTarget::MacOS && window.systems[slot] {
                            ui.label(egui::RichText::new(APPLE_NOTE).color(palette.text_weak));
                        }
                    });
                }
                ui.add_space(theme::space::S);
                // Hosting is for later: folded unless one is ticked.
                let any_server = window.servers.iter().any(|&on| on);
                egui::CollapsingHeader::new("Dedicated server (for hosting)")
                    .id_salt("build servers")
                    .default_open(any_server)
                    .show(ui, |ui| {
                        ui.label(
                    egui::RichText::new(
                        "The game with axcenity-server, a start script and hosting samples, \
                         for a computer or game panel that hosts it with no player of its own.",
                    )
                    .color(palette.text_weak),
                );
                        for (index, (target, source)) in window.server_sources.iter().enumerate() {
                            let can = !matches!(source, PlayerSource::Unavailable(_));
                            let slot = ExportTarget::DESKTOP
                                .iter()
                                .position(|t| t == target)
                                .unwrap_or(index);
                            if !can {
                                window.servers[slot] = false;
                            }
                            let checkbox = egui::Checkbox::new(
                                &mut window.servers[slot],
                                format!("{} server", target.label()),
                            );
                            let response = ui.add_enabled(can, checkbox);
                            if let PlayerSource::Unavailable(why) = source {
                                response.on_disabled_hover_text(why.as_str());
                            }
                        }
                    });
                ui.add_space(theme::space::S);
                ui.strong("Where builds go");
                ui.horizontal(|ui| {
                    let choose_button = widgets::button(
                        widgets::Role::Secondary,
                        Some(icons::FOLDER_OPEN),
                        "Choose…",
                        &palette,
                    );
                    let width = ui.available_width() - 90.0;
                    ui.add(egui::TextEdit::singleline(&mut window.folder).desired_width(width));
                    choose = ui.add(choose_button).clicked();
                });
                let base = std::path::PathBuf::from(window.folder.trim());
                ui.label(
                    egui::RichText::new(format!(
                        "Each system gets its own folder in {}",
                        base.join(&game_folder).display()
                    ))
                    .color(palette.text_weak),
                );
                for (label, result) in &window.results {
                    ui.add_space(theme::space::XS);
                    match result {
                        Ok(made) => {
                            ui.horizontal(|ui| {
                                ui.label(format!("{} {label} built.", icons::CHECK));
                                let button = widgets::button(
                                    widgets::Role::Secondary,
                                    Some(icons::FOLDER_OPEN),
                                    "Show in folder",
                                    &palette,
                                );
                                if ui.add(button).clicked() {
                                    match &made.archive {
                                        Some(zip) => show_file = Some(zip.clone()),
                                        None => reveal_folder = Some(made.folder.clone()),
                                    }
                                }
                            });
                            if let Some(friend) = &made.friend {
                                ui.label(egui::RichText::new(friend).color(palette.text_weak));
                            }
                        }
                        Err(why) => {
                            let first = why.lines().next().unwrap_or_default();
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} {label}: {first} (more in the Console)",
                                    icons::X_CIRCLE,
                                ))
                                .color(palette.error),
                            );
                        }
                    }
                }
                ui.add_space(theme::space::S);
                let ticked = window.systems.iter().filter(|on| **on).count();
                let servers = window.servers.iter().filter(|on| **on).count();
                let label = build_button_label(ticked, servers);
                let button = widgets::button(
                    widgets::Role::Primary,
                    Some(icons::FILE_ARROW_UP),
                    &label,
                    &palette,
                );
                build = ui
                    .add_enabled(
                        ticked + servers > 0 && !window.folder.trim().is_empty(),
                        button,
                    )
                    .clicked();
            });
        self.build_window.open = open;
        if choose {
            self.choose_build_folder();
        }
        if build {
            self.start_build();
        }
        if let Some(folder) = reveal_folder
            && let Err(err) = reveal(&folder)
        {
            self.output
                .error(format!("Could not open `{}`: {err}", folder.display()));
        }
        if let Some(file) = show_file
            && let Err(err) = show_in_folder(&file)
        {
            self.output
                .error(format!("Could not show `{}`: {err}", file.display()));
        }
    }

    /// Says in Output how a build went, and keeps each system's result for
    /// the window.
    fn report_build(&mut self, finished: Finished) {
        let stopped = finished.stopped();
        let Finished {
            profile_name,
            outcomes,
        } = finished;
        self.build_window.results.clear();
        let mut built_count = 0;
        for outcome in outcomes {
            let target = outcome.target;
            let label = job::build_label(target, outcome.program);
            let built = match outcome.result {
                Ok(built) => built,
                Err(err) if err == STOPPED => continue,
                Err(err) => {
                    let what = match outcome.program {
                        Program::Player => "game",
                        Program::Server => "dedicated server",
                    };
                    self.output.error(format!(
                        "Could not build the {what} for {}: {err}",
                        target.label()
                    ));
                    self.build_window.results.push((label, Err(err)));
                    continue;
                }
            };
            if outcome.program == Program::Server {
                built_count += 1;
                for note in &built.notes {
                    self.output.warning(note.clone());
                }
                self.output.info(format!(
                    "Built the dedicated server for {} in `{}`: run `{}` there, or upload `{}` \
                     to a game panel (README.txt says how).",
                    target.label(),
                    built.folder.display(),
                    built
                        .run
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    built.archive.as_deref().unwrap_or(&built.folder).display(),
                ));
                self.build_window.results.push((
                    label,
                    Ok(Made {
                        folder: built.folder.clone(),
                        archive: None,
                        friend: None,
                    }),
                ));
                continue;
            }
            built_count += 1;
            if let Some(note) = outcome.player_note {
                self.output.warning(note);
            }
            // What every system shares is said once.
            if built_count == 1 {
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
            }
            for note in &built.notes {
                self.output
                    .warning(format!("{note} The build uses Axcenity's in its place."));
            }
            if let Some(note) = &built.steam_note {
                self.output.warning(note.clone());
            }
            if let Some(note) = &built.vr_note {
                self.output.warning(note.clone());
            }
            if let Some(reason) = &built.unsigned {
                self.output.warning(format!(
                    "The game's app couldn't be signed, so macOS may refuse to open it on \
                     another Mac (codesign: {reason})."
                ));
            }
            self.output.info(format!(
                "Built the game for {} with the {} profile in `{}` (run `{}`): game.axgame is {} \
                 in {} files. Build report: `{}`.",
                target.label(),
                profile_name,
                built.folder.display(),
                built
                    .run
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                project::file_size_text(built.report.game_file_bytes),
                built.report.files,
                built.report_path.display()
            ));
            let program = built
                .run
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let friend = built.archive.as_deref().map(|archive| {
                let zip = archive
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                friend_line(target, &zip, &program)
            });
            if let Some(archive) = &built.archive {
                self.output.info(format!(
                    "Zipped the game for {} into `{}`. {}",
                    target.label(),
                    archive.display(),
                    friend.as_deref().unwrap_or_default()
                ));
            }
            self.build_window.results.push((
                label,
                Ok(Made {
                    folder: built.folder.clone(),
                    archive: built.archive.clone(),
                    friend,
                }),
            ));
        }
        let failed = self
            .build_window
            .results
            .iter()
            .filter(|(_, result)| result.is_err())
            .count();
        if stopped {
            self.output.info("Build Game canceled.".to_owned());
            self.toasts.warning("Build canceled.");
        } else if failed > 0 {
            self.toasts.error(format!(
                "{failed} of {} builds failed: see the Console.",
                failed + built_count
            ));
            self.build_window.open = true;
        } else if built_count > 0 {
            self.toasts.success(if built_count == 1 {
                "The game is built.".to_owned()
            } else {
                format!("The game's {built_count} builds are done.")
            });
            self.build_window.open = true;
        }
    }
}

/// The Build button's words for `systems` games and `servers` servers.
fn build_button_label(systems: usize, servers: usize) -> String {
    let count = |n: usize, one: &str, many: &str| match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    };
    match (systems, servers) {
        (0, 0) => "Build".to_owned(),
        (n, 0) => format!("Build {}", count(n, "system", "systems")),
        (0, m) => format!("Build {}", count(m, "server", "servers")),
        (n, m) => format!(
            "Build {} and {}",
            count(n, "system", "systems"),
            count(m, "server", "servers")
        ),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The line under a built game names the file to send and the program,
    /// and gets the friend past their system's warning for an unsigned game.
    #[test]
    fn the_friend_line_says_what_to_send_and_how_to_open_it() {
        for target in ExportTarget::ALL {
            let line = friend_line(target, "Coins-linux.zip", "Coins");
            assert!(line.contains("Coins-linux.zip"), "{line}");
            if target != ExportTarget::Web {
                assert!(line.contains("unzips it and opens Coins"), "{line}");
            }
        }
        let windows = friend_line(ExportTarget::Windows, "Coins-windows.zip", "Coins.exe");
        assert!(windows.contains("More info, then Run anyway"), "{windows}");
        let mac = friend_line(ExportTarget::MacOS, "Coins-macos.zip", "Coins.app");
        assert!(mac.contains("Open Anyway"), "{mac}");
    }

    /// The window has Zip for sharing, on for a project that never turned
    /// it off, and after a build each system's Show in folder and the line
    /// for the friend.
    #[test]
    fn the_window_offers_zip_for_sharing_and_shows_each_zip() {
        let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/part");
        let mut app = EditorApp::new(Some(&project));
        app.export_game_with_dialog();
        assert!(app.build_window.open);
        assert!(app.build_window.zip, "on by default");
        let zip = std::path::PathBuf::from("/builds/Hello Part/Hello Part-linux.zip");
        app.build_window.results.push((
            "Linux".to_owned(),
            Ok(Made {
                folder: "/builds/Hello Part/Linux".into(),
                archive: Some(zip),
                friend: Some(friend_line(
                    ExportTarget::Linux,
                    "Hello Part-linux.zip",
                    "Hello Part",
                )),
            }),
        ));
        let ctx = crate::theme::test_context();
        let mut texts = Vec::new();
        // Two frames: a window's first is a sizing pass, drawn invisibly.
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1400.0, 1000.0),
                )),
                ..Default::default()
            };
            let out = crate::theme::run(&ctx, input, |ui| app.build_window_ui(ui.ctx()));
            texts.clear();
            for clipped in &out.shapes {
                texts_in(&clipped.shape, &mut texts);
            }
        }
        let has = |words: &str| texts.iter().any(|text| text.contains(words));
        assert!(has("Zip for sharing"), "{texts:?}");
        assert!(has("Show in folder"), "{texts:?}");
        assert!(
            has("Your friend unzips it and opens Hello Part"),
            "{texts:?}"
        );
    }

    /// A beginner's window (the first-game walk's stumble 9): Zip for
    /// sharing first, a plain line for each computer, and nothing about
    /// compilers, linkers or Xcode until a hover asks; servers folded.
    #[test]
    fn the_window_speaks_to_a_beginner_with_zip_for_sharing_first() {
        let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/part");
        let mut app = EditorApp::new(Some(&project));
        app.export_game_with_dialog();
        let ctx = crate::theme::test_context();
        let mut texts = Vec::new();
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1400.0, 1000.0),
                )),
                ..Default::default()
            };
            let out = crate::theme::run(&ctx, input, |ui| app.build_window_ui(ui.ctx()));
            texts.clear();
            for clipped in &out.shapes {
                texts_in(&clipped.shape, &mut texts);
            }
        }
        let at = |words: &str| texts.iter().position(|text| text.contains(words));
        let zip = at("Zip for sharing").expect("Zip for sharing");
        let computers = at("Which computers it runs on").expect("the systems");
        assert!(zip < computers, "Zip for sharing comes first: {texts:?}");
        for jargon in [
            "linker",
            "Rust target",
            "wasm-bindgen",
            "cargo install",
            "Xcode",
            "axcenity-server",
        ] {
            assert!(
                at(jargon).is_none(),
                "{jargon} waits for a hover: {texts:?}"
            );
        }
        assert!(at("Dedicated server (for hosting)").is_some(), "{texts:?}");
    }

    fn texts_in(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
            egui::Shape::Vec(all) => all.iter().for_each(|s| texts_in(s, out)),
            _ => {}
        }
    }
}
