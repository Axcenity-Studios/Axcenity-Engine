//! A Build Game running on its own thread, so the editor stays responsive
//! and shows how far it has got: Asset Check, cooking and packing once,
//! then for each system asked for, compiling its player when the editor
//! runs from the source tree and writing its folder.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::JoinHandle;

use axcenity_core::World;
use axcenity_project::BuildProfile;

use super::player::{self, PlayerSource};
use super::{BuiltGame, ExportTarget, Profile, Progress, needs_archive, prepare_game, write_game};

/// What a build is asked to make.
pub struct Request {
    /// The project's folder.
    pub folder: PathBuf,
    /// The folder the game's folder goes in.
    pub destination: PathBuf,
    /// The systems to build for, each once.
    pub targets: Vec<ExportTarget>,
    /// The build profile's name and settings (R13).
    pub profile_name: String,
    pub settings: BuildProfile,
    /// The editor's world, for Asset Check (`None` reads the project's).
    pub world: Option<World>,
    pub steam_sdk: Option<PathBuf>,
    /// The editor program, beside which an installed editor's players are.
    pub editor: PathBuf,
}

/// How one system's build ended.
pub struct Outcome {
    pub target: ExportTarget,
    pub result: Result<BuiltGame, String>,
    /// Said about the player that went in, such as one from another engine
    /// build.
    pub player_note: Option<String>,
}

/// How a build ended, system by system.
pub struct Finished {
    pub profile_name: String,
    pub outcomes: Vec<Outcome>,
}

impl Finished {
    /// Whether the build was cancelled.
    pub fn stopped(&self) -> bool {
        self.outcomes
            .iter()
            .any(|outcome| matches!(&outcome.result, Err(err) if err == STOPPED))
    }
}

/// The error of a build that was cancelled.
pub const STOPPED: &str = "stopped";

enum Message {
    Progress(Progress),
    Finished(Box<Finished>),
}

/// A build running on its own thread.
pub struct BuildJob {
    pub targets: Vec<ExportTarget>,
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
        let targets = request.targets.clone();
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
            targets,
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
                        profile_name: String::new(),
                        outcomes: self
                            .targets
                            .iter()
                            .map(|&target| Outcome {
                                target,
                                result: Err("the build stopped unexpectedly".to_owned()),
                                player_note: None,
                            })
                            .collect(),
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

/// What each system can be built with from the editor at `editor`.
pub fn player_sources(editor: &std::path::Path) -> Vec<(ExportTarget, PlayerSource)> {
    ExportTarget::ALL
        .into_iter()
        .map(|target| (target, player::player_source(target, editor)))
        .collect()
}

/// The build: the game packed once (Asset Check, cooking, packing), then
/// for each system its player (compiled from the source tree if that's
/// where the editor runs) and its folder. A system that fails doesn't stop
/// the others.
pub fn run(request: Request, stop: &AtomicBool, progress: &mut dyn FnMut(Progress)) -> Finished {
    let Request {
        folder,
        destination,
        targets,
        profile_name,
        settings,
        world,
        steam_sdk,
        editor,
    } = request;
    let finish = |outcomes| Finished {
        profile_name: profile_name.clone(),
        outcomes,
    };
    let fail_all = |err: &str| {
        targets
            .iter()
            .map(|&target| Outcome {
                target,
                result: Err(err.to_owned()),
                player_note: None,
            })
            .collect::<Vec<_>>()
    };
    let profile = Profile {
        name: &profile_name,
        settings: &settings,
        world: world.as_ref(),
        steam_sdk: steam_sdk.as_deref(),
    };
    // The bar: packing takes the first share, then each system an equal
    // part of the rest (most of it compiling, when that happens).
    const PACKING: f32 = 0.3;
    let prepared = match prepare_game(&folder, &profile, stop, &mut |step| {
        progress(Progress::new(step.text, PACKING * step.fraction))
    }) {
        Ok(prepared) => prepared,
        Err(err) => return finish(fail_all(&err)),
    };
    let share = (1.0 - PACKING) / targets.len().max(1) as f32;
    let mut outcomes = Vec::new();
    for (index, &target) in targets.iter().enumerate() {
        let start = PACKING + share * index as f32;
        let which = if targets.len() > 1 {
            format!("{} ({} of {})", target.label(), index + 1, targets.len())
        } else {
            target.label().to_owned()
        };
        let mut say = |text: String, fraction: f32| {
            progress(Progress::new(
                format!("{which}: {text}"),
                start + share * fraction,
            ))
        };
        if stop.load(Ordering::Relaxed) {
            outcomes.push(Outcome {
                target,
                result: Err(STOPPED.to_owned()),
                player_note: None,
            });
            continue;
        }
        let mut player_note = None;
        let (player, compiled_share) = match player::player_source(target, &editor) {
            PlayerSource::Shipped(path) => {
                player_note = shipped_player_note(target, &path);
                (path, 0.0)
            }
            PlayerSource::Compiled {
                workspace,
                target_dir,
            } => {
                let compiled = player::compile_player(
                    &workspace,
                    &target_dir,
                    target,
                    stop,
                    &mut |compiling| say(compiling.text, 0.8 * compiling.fraction),
                );
                match compiled {
                    Ok(path) => (path, 0.8),
                    Err(err) => {
                        outcomes.push(Outcome {
                            target,
                            result: Err(err),
                            player_note: None,
                        });
                        continue;
                    }
                }
            }
            PlayerSource::Unavailable(why) => {
                outcomes.push(Outcome {
                    target,
                    result: Err(why),
                    player_note: None,
                });
                continue;
            }
        };
        let result = write_game(
            &folder,
            &destination,
            target,
            &player,
            needs_archive(target),
            &profile,
            &prepared,
            &mut |step| {
                say(
                    step.text,
                    compiled_share + (1.0 - compiled_share) * step.fraction,
                )
            },
        );
        outcomes.push(Outcome {
            target,
            result,
            player_note,
        });
    }
    finish(outcomes)
}

/// An installed editor's own OS player can say which engine it is; one
/// from another build may not read this editor's projects.
fn shipped_player_note(target: ExportTarget, path: &std::path::Path) -> Option<String> {
    if target != ExportTarget::current() {
        return None;
    }
    let editor_commit = axcenity_release::BuildInfo::current().commit;
    let commit = player::player_commit(path)?;
    (!commit.is_empty() && !editor_commit.is_empty() && commit != editor_commit).then(|| {
        format!(
            "The player beside the editor is from another engine build ({} instead of the \
             editor's {}), so the game may not run as it does in Play. Reinstall the editor \
             to pair them.",
            &commit[..commit.len().min(9)],
            &editor_commit[..editor_commit.len().min(9)]
        )
    })
}
