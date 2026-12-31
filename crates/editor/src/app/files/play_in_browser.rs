//! Play in Browser (the Play menu; browser plan W5): the project built for
//! the web into the editor's cache folder, served on this computer only
//! (`build_game::web_server`) and opened in the default browser, for a
//! quick test of how the game plays in a web page. Build Game > Web makes
//! the folder to upload.

use super::*;
use crate::build_game::job::{BuildJob, Finished, Request, STOPPED};
use crate::build_game::player::{PlayerSource, Program, player_source};
use crate::build_game::web_server::{self, Served};
use crate::toast;

/// Play in Browser's build while it runs, then the folder it serves.
#[derive(Default)]
pub(in crate::app) struct BrowserPlay {
    job: Option<Box<BuildJob>>,
    /// The newest web build, served until the next one or until the editor
    /// closes.
    served: Option<Served>,
}

/// Where Play in Browser builds: the editor's cache folder, as nothing
/// there is for players.
fn build_folder() -> std::path::PathBuf {
    axcenity_platform::cache_folder()
        .unwrap_or_else(axcenity_platform::temp_folder)
        .join("Play in Browser")
}

/// Why Play in Browser can't run from this editor, if it can't (the web
/// player missing, Windows' source tree).
pub(in crate::app) fn browser_play_unavailable() -> Option<String> {
    let editor = std::env::current_exe().ok()?;
    match player_source(ExportTarget::Web, &editor) {
        PlayerSource::Unavailable(why) => Some(why),
        _ => None,
    }
}

impl EditorApp {
    /// Whether Play in Browser is building.
    pub(in crate::app) fn browser_play_building(&self) -> bool {
        self.browser_play.job.is_some()
    }

    /// The Play menu's Play in Browser: saves, builds the project for the
    /// web with the picked build profile and opens it once it's built.
    pub(in crate::app) fn play_in_browser(&mut self) {
        let Some(project) = &self.project else {
            return;
        };
        if self.browser_play.job.is_some() || self.playing() {
            return;
        }
        let folder = project.folder.clone();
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
        let settings = project::BuildProfiles::read(&folder)
            .ok()
            .and_then(|profiles| profiles.get(&profile_name))
            .unwrap_or_default();
        self.browser_play.job = Some(Box::new(BuildJob::start(Request {
            folder,
            destination: build_folder(),
            targets: vec![ExportTarget::Web],
            servers: Vec::new(),
            profile_name,
            settings,
            world: Some(self.world.clone()),
            steam_sdk: None,
            editor,
            zip: false,
        })));
    }

    /// Follows Play in Browser's build: the status bar's work, then the
    /// page opened once it's built.
    pub(in crate::app) fn browser_play_frame(
        &mut self,
        ctx: &egui::Context,
    ) -> Option<toast::Busy> {
        if let Some(finished) = self.browser_play.job.as_mut().and_then(|job| job.poll()) {
            self.browser_play.job = None;
            self.open_in_browser(ctx, finished);
        }
        let job = self.browser_play.job.as_ref()?;
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        Some(toast::Busy {
            text: format!("Building for the browser: {}", job.progress.text),
            fraction: job.progress.fraction,
        })
    }

    fn open_in_browser(&mut self, ctx: &egui::Context, finished: Finished) {
        let Some(outcome) = finished
            .outcomes
            .into_iter()
            .find(|outcome| outcome.program == Program::Player)
        else {
            return;
        };
        let built = match outcome.result {
            Ok(built) => built,
            Err(err) if err == STOPPED => return,
            Err(err) => {
                self.output
                    .error(format!("Could not build the game for the browser: {err}"));
                self.toasts
                    .warning("Play in Browser: the build failed (see the Console).");
                return;
            }
        };
        // The last build's server goes first: one page at a time.
        self.browser_play.served = None;
        match web_server::serve(&built.folder) {
            Ok(served) => {
                let url = served.url();
                self.output.info(format!(
                    "Playing in the browser at {url} (served from `{}` on this computer only). \
                     The browser needs WebGPU: Chrome or Edge, Safari 26, Firefox on Windows.",
                    built.folder.display()
                ));
                ctx.open_url(egui::OpenUrl::new_tab(&url));
                self.browser_play.served = Some(served);
            }
            Err(err) => {
                self.output
                    .error(format!("Could not serve the game to the browser: {err}"));
            }
        }
    }
}
