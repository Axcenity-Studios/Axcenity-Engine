//! A Build Game running on its own thread, so the editor stays responsive
//! and shows how far it has got: compiling the player when the editor runs
//! from the source tree, Asset Check, cooking, packing and writing.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::JoinHandle;

use axcenity_core::World;
use axcenity_project::BuildProfile;

use super::player::{self, PlayerSource};
use super::{BuiltGame, ExportTarget, Profile, Progress, build_game_reporting, needs_archive};

/// What a build is asked to make.
pub struct Request {
    /// The project's folder.
    pub folder: PathBuf,
    /// The folder the game goes in.
    pub destination: PathBuf,
    pub target: ExportTarget,
    /// The build profile's name and settings (R13).
    pub profile_name: String,
    pub settings: BuildProfile,
    /// The editor's world, for Asset Check (`None` reads the project's).
    pub world: Option<World>,
    pub steam_sdk: Option<PathBuf>,
    /// The editor program, beside which an installed editor's players are.
    pub editor: PathBuf,
}

/// How a build ended.
pub struct Finished {
    pub target: ExportTarget,
    pub destination: PathBuf,
    pub profile_name: String,
    pub result: Result<BuiltGame, String>,
    /// Said about the player that went in, such as one from another engine
    /// build.
    pub player_note: Option<String>,
}

enum Message {
    Progress(Progress),
    Finished(Box<Finished>),
}

/// A build running on its own thread.
pub struct BuildJob {
    pub target: ExportTarget,
    pub destination: PathBuf,
    /// The newest progress, and when the build started.
    pub progress: Progress,
    pub started: std::time::Instant,
    stop: Arc<AtomicBool>,
    receive: Receiver<Message>,
    thread: Option<JoinHandle<()>>,
}

impl BuildJob {
    /// Starts building `request` on a new thread.
    pub fn start(request: Request) -> BuildJob {
        let (send, receive) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let target = request.target;
        let destination = request.destination.clone();
        let thread = {
            let stop = Arc::clone(&stop);
            std::thread::Builder::new()
                .name("build game".to_owned())
                .spawn(move || {
                    let finished = run(request, &stop, &mut |progress| {
                        let _ = send.send(Message::Progress(progress));
                    });
                    let _ = send.send(Message::Finished(Box::new(finished)));
                })
                .expect("the build thread starts")
        };
        BuildJob {
            target,
            destination,
            progress: Progress::new("Starting the build", 0.0),
            started: std::time::Instant::now(),
            stop,
            receive,
            thread: Some(thread),
        }
    }

    /// Asks the build to stop at its next step.
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn cancelling(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Takes the progress so far; returns how the build ended once it has.
    pub fn poll(&mut self) -> Option<Finished> {
        loop {
            match self.receive.try_recv() {
                Ok(Message::Progress(progress)) => self.progress = progress,
                Ok(Message::Finished(finished)) => {
                    if let Some(thread) = self.thread.take() {
                        let _ = thread.join();
                    }
                    return Some(*finished);
                }
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => {
                    return Some(Finished {
                        target: self.target,
                        destination: self.destination.clone(),
                        profile_name: String::new(),
                        result: Err("the build stopped unexpectedly".to_owned()),
                        player_note: None,
                    });
                }
            }
        }
    }
}

impl Drop for BuildJob {
    fn drop(&mut self) {
        // An editor closing mid-build stops cargo rather than leaving it.
        self.cancel();
    }
}

/// The build: the player for the target (compiled from the source tree if
/// that's where the editor runs), then the game. The player's compiling
/// takes the bar's first half when it happens.
pub fn run(request: Request, stop: &AtomicBool, progress: &mut dyn FnMut(Progress)) -> Finished {
    let Request {
        folder,
        destination,
        target,
        profile_name,
        settings,
        world,
        steam_sdk,
        editor,
    } = request;
    let finish = |result, player_note| Finished {
        target,
        destination: destination.clone(),
        profile_name: profile_name.clone(),
        result,
        player_note,
    };
    let mut player_note = None;
    let (player, share) = match player::player_source(target, &editor) {
        PlayerSource::Shipped(path) => {
            // An installed editor's own OS player can say which engine it
            // is; one from another build may not read this editor's
            // projects.
            if target == ExportTarget::current() {
                let editor_commit = axcenity_release::BuildInfo::current().commit;
                if let Some(commit) = player::player_commit(&path)
                    && !commit.is_empty()
                    && !editor_commit.is_empty()
                    && commit != editor_commit
                {
                    player_note = Some(format!(
                        "The player beside the editor is from another engine build ({} \
                         instead of the editor's {}), so the game may not run as it does in \
                         Play. Reinstall the editor to pair them.",
                        &commit[..commit.len().min(9)],
                        &editor_commit[..editor_commit.len().min(9)]
                    ));
                }
            }
            (path, 0.0)
        }
        PlayerSource::Compiled {
            workspace,
            target_dir,
        } => {
            let compiled =
                player::compile_player(&workspace, &target_dir, target, stop, &mut |compiling| {
                    progress(Progress::new(compiling.text, 0.5 * compiling.fraction));
                });
            match compiled {
                Ok(path) => (path, 0.5),
                Err(err) => return finish(Err(err), None),
            }
        }
        PlayerSource::Unavailable(why) => return finish(Err(why), None),
    };
    let profile = Profile {
        name: &profile_name,
        settings: &settings,
        world: world.as_ref(),
        steam_sdk: steam_sdk.as_deref(),
    };
    let result = build_game_reporting(
        &folder,
        &destination,
        target,
        &player,
        needs_archive(target),
        &profile,
        stop,
        &mut |step| {
            progress(Progress::new(
                step.text,
                share + (1.0 - share) * step.fraction,
            ))
        },
    );
    finish(result, player_note)
}
