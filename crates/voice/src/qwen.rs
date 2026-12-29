//! Qwen3-TTS through the helper (`helper/axcenity_voice.py`), started once
//! in the add-on's Python and asked for one line at a time: a JSON line on
//! its stdin, a JSON line back on its stdout.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Instant;

use crate::install::HELPER;
use crate::{Layout, Line, Made, Model, mood};

/// The helper, running.
pub(crate) struct Qwen {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    asked: u64,
    /// Where lines are written before they're read back.
    scratch: PathBuf,
}

impl Qwen {
    pub(crate) fn start(layout: &Layout) -> Result<Qwen, String> {
        let python = layout.python();
        if !python.is_file() {
            return Err("Qwen3 isn't installed (Settings ▸ Voices)".into());
        }
        // This editor's helper, so an engine update updates it too.
        if std::fs::read_to_string(layout.helper()).ok().as_deref() != Some(HELPER) {
            std::fs::write(layout.helper(), HELPER)
                .map_err(|err| format!("could not write the voice helper: {err}"))?;
        }
        let mut child = Command::new(python)
            .arg(layout.helper())
            .arg("serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| format!("could not start Qwen3: {err}"))?;
        let input = child.stdin.take().ok_or("Qwen3 has no input")?;
        let output = BufReader::new(child.stdout.take().ok_or("Qwen3 has no output")?);
        let scratch = layout.root.join("lines");
        std::fs::create_dir_all(&scratch).map_err(|err| err.to_string())?;
        Ok(Qwen {
            child,
            input,
            output,
            asked: 0,
            scratch,
        })
    }

    /// Says `line` with one of the Qwen3 models.
    pub(crate) fn say(&mut self, layout: &Layout, line: &Line) -> Result<Made, String> {
        let started = Instant::now();
        self.asked += 1;
        let out = self.scratch.join(format!("line-{}.wav", self.asked));
        let kind = match line.voice.model {
            Model::Described => "described",
            Model::Preset => "preset",
            Model::Zonos => return Err("ZONOS3 doesn't run in the Qwen3 helper".into()),
        };
        let request = serde_json::json!({
            "id": self.asked,
            "model_dir": layout.model_dir(line.voice.model),
            "kind": kind,
            "text": line.text,
            "voice": line.voice.voice,
            "direction": mood::words(&line.mood, &line.stressed_words()),
            "seed": line.seed,
            "out": out,
            // Read for each line, so a change in Settings ▸ Voices counts
            // from the next one.
            "on_processor": layout.runs_on() == crate::RunsOn::Processor,
            "card_share": layout.runs_on().card_share(),
        });
        writeln!(self.input, "{request}")
            .and_then(|()| self.input.flush())
            .map_err(|err| format!("Qwen3 stopped: {err}"))?;
        let answer = self.answer(self.asked)?;
        if answer["ok"].as_bool() != Some(true) {
            return Err(answer["error"]
                .as_str()
                .unwrap_or("Qwen3 couldn't say the line")
                .to_owned());
        }
        let wav = std::fs::read(&out).map_err(|err| format!("could not read the line: {err}"))?;
        let _ = std::fs::remove_file(&out);
        Ok(Made {
            wav,
            seconds: answer["seconds"].as_f64().unwrap_or_default(),
            took: started.elapsed().as_secs_f64(),
        })
    }

    /// Reads lines until the answer to request `id`.
    fn answer(&mut self, id: u64) -> Result<serde_json::Value, String> {
        let mut text = String::new();
        loop {
            text.clear();
            let read = self
                .output
                .read_line(&mut text)
                .map_err(|err| format!("Qwen3 stopped: {err}"))?;
            if read == 0 {
                return Err("Qwen3 stopped before it answered".into());
            }
            let Ok(value) = serde_json::from_str::<serde_json::Value>(text.trim()) else {
                continue;
            };
            if value["id"].as_u64() == Some(id) {
                return Ok(value);
            }
        }
    }
}

impl Drop for Qwen {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
