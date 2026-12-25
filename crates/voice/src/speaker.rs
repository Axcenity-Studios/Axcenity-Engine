//! [`Speaker`]: a thread that makes lines one at a time, starting Qwen3's
//! helper or ZONOS3's server the first time a line needs it and keeping
//! it for the next (loading a model takes longer than saying a line).
//! Dropping the speaker stops them.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use crate::qwen::Qwen;
use crate::zonos::Zonos;
use crate::{Layout, Line, Made, Model};

type Job = (Line, Sender<Result<Made, String>>);

/// Makes lines on a thread of its own.
pub struct Speaker {
    jobs: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
}

impl Speaker {
    /// A speaker using the add-on in `layout`. Nothing starts until the
    /// first line.
    pub fn new(layout: Layout) -> Speaker {
        let (jobs, inbox) = channel::<Job>();
        let thread = std::thread::Builder::new()
            .name("voice".into())
            .spawn(move || work(&layout, &inbox))
            .ok();
        Speaker {
            jobs: Some(jobs),
            thread,
        }
    }

    /// Asks for `line`; the answer comes on the receiver when it's made.
    pub fn say(&self, line: Line) -> Receiver<Result<Made, String>> {
        let (answer, receiver) = channel();
        let sent = self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send((line, answer.clone())).is_ok());
        if !sent {
            let _ = answer.send(Err("the voice thread stopped".into()));
        }
        receiver
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn work(layout: &Layout, inbox: &Receiver<Job>) {
    let mut qwen: Option<Qwen> = None;
    let mut zonos: Option<Zonos> = None;
    while let Ok((line, answer)) = inbox.recv() {
        let made = match line.voice.model {
            Model::Described | Model::Preset => {
                say_with(&mut qwen, || Qwen::start(layout), |q| q.say(layout, &line))
            }
            Model::Zonos => say_with(&mut zonos, || Zonos::start(layout), |z| z.say(&line)),
        };
        let _ = answer.send(made);
    }
}

/// Says a line with `engine`, starting it first if needed; one that
/// fails is let go, so the next line starts it again.
fn say_with<E>(
    engine: &mut Option<E>,
    start: impl FnOnce() -> Result<E, String>,
    say: impl FnOnce(&mut E) -> Result<Made, String>,
) -> Result<Made, String> {
    if engine.is_none() {
        *engine = Some(start()?);
    }
    let Some(running) = engine.as_mut() else {
        return Err("the voice didn't start".into());
    };
    let made = say(running);
    if made.as_ref().is_err_and(|err| err.contains("stopped")) {
        *engine = None;
    }
    made
}
