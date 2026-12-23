//! The built-in assistant's side of the toolkit (`docs/editor/assistant.md`):
//! a model chatting in the Assistant panel calls the same tools an outside
//! client does, as a session of its own in this window, so each change is
//! one step in Undo labelled `AI (<model>): …`, the session's first write
//! keeps a version, and every call is a line in the log.
//!
//! A destructive call doesn't hand its confirm token to the model: the
//! panel shows the preview and the user's Allow sends the call again with
//! it ([`Ran::NeedsConfirm`]). Slow work (the Depot's downloads) runs on a
//! thread of its own, as for clients of the open editor ([`Ran::Working`]).

use std::any::Any;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use axcenity_mcp::{Args, Code, Mode, Profile, ToolError, ToolSpec};
use serde_json::{Map, Value};

use super::changes::ChangeLog;
use super::{Finish, Host, Session, TOOLS, run, run_finish};
use crate::app::EditorApp;

/// This session's number in a change log shared with outside clients,
/// out of the range the open editor gives them.
const ME: u32 = u32::MAX - 1;

/// What one call came to.
#[derive(Debug, PartialEq)]
pub(crate) enum Ran {
    Done {
        text: String,
        is_error: bool,
        png: Option<Vec<u8>>,
    },
    /// A destructive call, waiting for the user: what it would do, and
    /// the token that lets the same call go ahead.
    NeedsConfirm { preview: String, token: String },
    /// Its slow half runs on a thread; [`Runner::poll`] finishes it.
    Working,
}

struct Pending {
    spec: &'static ToolSpec,
    args: Args,
    finish: Finish,
    done: Receiver<Box<dyn Any + Send>>,
}

/// The assistant's session in this window.
pub(crate) struct Runner {
    session: Session,
    /// Its own change log, while no outside client shares the window's.
    changes: ChangeLog,
    pending: Option<Pending>,
}

impl Runner {
    pub(crate) fn new(mode: Mode) -> Runner {
        let mut session = Session::new(mode, ME);
        session.off_thread = true;
        Runner {
            session,
            changes: ChangeLog::default(),
            pending: None,
        }
    }

    pub(crate) fn set_mode(&mut self, mode: Mode) {
        self.session.mode = mode;
    }

    /// Runs tool `name` with `args` as `client` (the model, for undo
    /// labels). `confirm` is the token from the user's Allow.
    pub(crate) fn run(
        &mut self,
        app: &mut EditorApp,
        client: &str,
        name: &str,
        args: Map<String, Value>,
        confirm: Option<&str>,
    ) -> Ran {
        let Some(spec) = TOOLS
            .iter()
            .map(|tool| tool.spec)
            .find(|spec| spec.name == name)
        else {
            let names: Vec<&str> = TOOLS.iter().map(|tool| tool.spec.name).collect();
            let error = ToolError::not_found(format!("no tool {name}")).with_fix(
                match axcenity_mcp::closest(name, names.iter().copied(), 1).first() {
                    Some(close) => format!("did you mean {close}?"),
                    None => "use one of the tools you were given".to_owned(),
                },
            );
            return done(Err(error), None);
        };
        // A small model sends `null` for what it leaves out.
        let mut args: Map<String, Value> = args
            .into_iter()
            .filter(|(_, value)| !value.is_null())
            .collect();
        if let Some(token) = confirm {
            args.insert("confirm".into(), token.into());
        }
        if let Some(text) = args.remove("_unreadable_arguments") {
            let error = ToolError::bad_args(format!(
                "the arguments weren't JSON: {}",
                text.as_str()
                    .unwrap_or_default()
                    .chars()
                    .take(200)
                    .collect::<String>()
            ))
            .with_fix("send the arguments as one JSON object");
            return done(Err(error), None);
        }
        let mut args = Args::new(args);
        if let Err(error) = args.check(spec) {
            return done(Err(error), None);
        }
        let outcome = self.with_host(app, |host| run(host, spec, &args, Some(client)));
        if let Some(later) = self.session.later.take() {
            let (sender, done) = mpsc::channel();
            let work = later.work;
            std::thread::spawn(move || {
                let _ = sender.send(work());
            });
            self.pending = Some(Pending {
                spec,
                args,
                finish: later.finish,
                done,
            });
            return Ran::Working;
        }
        let png = self.session.png.take();
        match outcome {
            Err(error) if error.code == Code::NeedsConfirm => {
                match super::ops::confirm_token(&error) {
                    Some(token) => Ran::NeedsConfirm {
                        preview: error.message.trim_start_matches("preview: ").to_owned(),
                        token,
                    },
                    None => done(Err(error), None),
                }
            }
            outcome => done(outcome, png),
        }
    }

    /// Finishes a call whose slow half is done, if it is.
    pub(crate) fn poll(&mut self, app: &mut EditorApp) -> Option<Ran> {
        let pending = self.pending.take()?;
        let made = match pending.done.try_recv() {
            Ok(made) => made,
            Err(TryRecvError::Empty) => {
                self.pending = Some(pending);
                return None;
            }
            Err(TryRecvError::Disconnected) => {
                return Some(done(
                    Err(ToolError::internal("the work stopped unexpectedly")),
                    None,
                ));
            }
        };
        let Pending {
            spec, args, finish, ..
        } = pending;
        let outcome = self.with_host(app, |host| run_finish(host, spec, &args, finish, made));
        let png = self.session.png.take();
        Some(done(outcome, png))
    }

    /// Lends the editor and this session to a call. With outside clients
    /// in the window, their shared change log is used, so `history
    /// changes` tells each who did what.
    fn with_host<T>(&mut self, app: &mut EditorApp, call: impl FnOnce(&mut Host) -> T) -> T {
        let mut live = app.ai.live.take();
        let changes = match live.as_mut() {
            Some(live) => live.changes_mut(),
            None => &mut self.changes,
        };
        let mut host = Host {
            app: &mut *app,
            session: &mut self.session,
            changes,
        };
        let answer = call(&mut host);
        // A call doesn't start or stop listening, but put back what was
        // taken whatever it did.
        if app.ai.live.is_none() {
            app.ai.live = live;
        }
        answer
    }
}

fn done(outcome: Result<String, ToolError>, png: Option<Vec<u8>>) -> Ran {
    match outcome {
        Ok(text) => Ran::Done {
            text,
            is_error: false,
            png,
        },
        Err(error) => Ran::Done {
            text: error.to_string(),
            is_error: true,
            png: None,
        },
    }
}

/// Every tool the toolkit has, for a connection to pick its profile's.
pub(crate) fn all_tools() -> Vec<&'static ToolSpec> {
    TOOLS.iter().map(|tool| tool.spec).collect()
}

/// What the model is told first, in every request. Short: it's sent each
/// time, and small models have little room.
pub(crate) fn instructions(profile: Profile) -> String {
    let mut text = super::setup(profile, None).instructions;
    text.push_str(
        " You are the assistant in the Axcenity editor's chat. The user sees the scene and \
         changes as you make them, and can undo each step. Do what they ask with the tools, \
         one step at a time, and look before you change: for a change relative to now (twice as \
         wide, a bit higher), read the current value with object_get first. Answer in a few plain sentences, \
         without code unless they ask. The user saves with Ctrl+S: call project_save only when \
         asked. If a tool says the user declined, don't try it another way.",
    );
    text
}

/// One line about what's selected, added to the user's words, so "make
/// this red" names something.
pub(crate) fn selection_note(app: &EditorApp) -> Option<String> {
    let world = &app.world;
    let ids: Vec<_> = app
        .selection
        .iter()
        .copied()
        .filter(|id| world.get(*id).is_some())
        .collect();
    if ids.is_empty() {
        return None;
    }
    let shown: Vec<String> = ids
        .iter()
        .take(5)
        .map(|id| super::refs::label(world, *id))
        .collect();
    let more = if ids.len() > 5 {
        format!(" and {} more", ids.len() - 5)
    } else {
        String::new()
    };
    Some(format!(
        "(Selected in the editor: {}{more})",
        shown.join(", ")
    ))
}
