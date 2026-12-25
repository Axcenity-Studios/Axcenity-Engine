//! ZONOS3-Mini through its own server (`zonos3-server`, built on
//! install), started on a free local port and asked over HTTP
//! (`POST /v2/generate`). A line's mood becomes steering dials over the
//! whole line ([`mood::dials`]), and each stressed word gets the emphasis
//! dial on its own characters, placed where the model is reading.

use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::install::zonos_heads;
use crate::{Layout, Line, Made, Model, exe, mood};

/// The server, running.
pub(crate) struct Zonos {
    child: Child,
    url: String,
    agent: ureq::Agent,
    /// Its preset voices: (name, id).
    voices: Vec<(String, String)>,
}

/// Lines are short: a long one is a mistake, not a wait.
const MAX_LINE_BYTES: u64 = 64 * 1024 * 1024;

impl Zonos {
    pub(crate) fn start(layout: &Layout) -> Result<Zonos, String> {
        let status = crate::status(layout);
        if !status.has(Model::Zonos) {
            return Err("ZONOS3 isn't installed (Settings ▸ Voices)".into());
        }
        let models = layout.model_dir(Model::Zonos).join("gguf");
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .map_err(|err| format!("no free port for ZONOS3: {err}"))?
            .port();
        let mut command = Command::new(layout.root.join("bin").join(exe("zonos3-server")));
        command
            .current_dir(&models)
            .arg("backbone-ptq.gguf")
            .args(["--zac", "zac-keep2.gguf"])
            .args(["--spk-encoder", "spk-encoder.gguf"])
            .args(["--steer", "steer.gguf"])
            .arg("--laci-heads")
            .arg(format!("en_us={}", zonos_heads(layout).display()))
            .arg("--tts-default-voices-dir")
            .arg(models.join("voices"))
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .arg(if status.zonos_build.as_deref() == Some("cpu") {
                "--cpu"
            } else {
                "--gpu"
            })
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let child = command
            .spawn()
            .map_err(|err| format!("could not start ZONOS3: {err}"))?;
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(600)))
            .build()
            .into();
        let mut zonos = Zonos {
            child,
            url: format!("http://127.0.0.1:{port}"),
            agent,
            voices: Vec::new(),
        };
        zonos.wait_until_ready()?;
        zonos.voices = zonos.list_voices()?;
        Ok(zonos)
    }

    /// Waits (up to two minutes: the first start compiles its shaders) for
    /// the server to answer.
    fn wait_until_ready(&mut self) -> Result<(), String> {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(120) {
            if let Ok(Some(status)) = self.child.try_wait() {
                return Err(format!("ZONOS3 stopped as it started ({status})"));
            }
            let health = self.agent.get(format!("{}/v2/health", self.url)).call();
            if health.is_ok_and(|response| response.status().is_success()) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        Err("ZONOS3 didn't start in two minutes".into())
    }

    fn list_voices(&self) -> Result<Vec<(String, String)>, String> {
        let text = self
            .agent
            .get(format!("{}/v2/speakers", self.url))
            .call()
            .map_err(|err| format!("ZONOS3: {err}"))?
            .into_body()
            .read_to_string()
            .map_err(|err| format!("ZONOS3: {err}"))?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|err| format!("ZONOS3: {err}"))?;
        let list = value["speakers"].as_array().cloned().unwrap_or_default();
        Ok(list
            .iter()
            .filter_map(|speaker| {
                let id = speaker["id"].as_str()?.to_owned();
                let name = speaker["original_name"]
                    .as_str()
                    .or(speaker["label"].as_str())?;
                Some((name.to_owned(), id))
            })
            .collect())
    }

    /// The id of the preset voice called `name` (its file starts with it).
    fn voice_id(&self, name: &str) -> Result<&str, String> {
        let wanted = name.to_ascii_lowercase();
        self.voices
            .iter()
            .find(|(label, _)| {
                let label = label.to_ascii_lowercase();
                label == wanted || label.starts_with(&format!("{wanted}_"))
            })
            .map(|(_, id)| id.as_str())
            .ok_or_else(|| format!("ZONOS3 has no voice called {name}"))
    }

    pub(crate) fn say(&mut self, line: &Line) -> Result<Made, String> {
        let started = Instant::now();
        let request = request(line, self.voice_id(&line.voice.voice)?);
        let mut response = self
            .agent
            .post(format!("{}/v2/generate", self.url))
            .header("Content-Type", "application/json")
            .send(request.to_string())
            .map_err(|err| format!("ZONOS3 stopped: {err}"))?;
        let ok = response.status().is_success();
        let body = response
            .body_mut()
            .with_config()
            .limit(MAX_LINE_BYTES)
            .read_to_vec()
            .map_err(|err| format!("ZONOS3: {err}"))?;
        if !ok {
            return Err(format!(
                "ZONOS3 couldn't say the line: {}",
                String::from_utf8_lossy(&body)
            ));
        }
        let seconds = wav_seconds(&body).unwrap_or_default();
        Ok(Made {
            wav: body,
            seconds,
            took: started.elapsed().as_secs_f64(),
        })
    }
}

/// The `/v2/generate` request for `line` in the voice `voice_id`.
fn request(line: &Line, voice_id: &str) -> serde_json::Value {
    let dials = |dials: &[(&str, f32)]| -> serde_json::Map<String, serde_json::Value> {
        dials
            .iter()
            .map(|(name, dose)| ((*name).to_owned(), serde_json::json!(dose)))
            .collect()
    };
    // The server counts characters, not bytes.
    let chars = |byte: usize| line.text[..byte.min(line.text.len())].chars().count();
    let spans: Vec<_> = line
        .stressed
        .iter()
        .map(|range| {
            serde_json::json!({
                "start": chars(range.start),
                "end": chars(range.end),
                "controls": dials(mood::EMPHASIS),
            })
        })
        .collect();
    let mut request = serde_json::json!({
        "text": line.text,
        "language": "en_us",
        "stream": false,
        "format": "wav",
        "speaker_embedding_id": voice_id,
        "seed": line.seed,
        "controls": dials(mood::dials(&line.mood)),
    });
    if !spans.is_empty() {
        request["control_spans"] = serde_json::Value::Array(spans);
        request["control_span_follow"] = "reading".into();
    }
    request
}

/// A 16-bit PCM WAV file's length in seconds, from its header.
pub(crate) fn wav_seconds(wav: &[u8]) -> Option<f64> {
    let u32_at = |at: usize| Some(u32::from_le_bytes(wav.get(at..at + 4)?.try_into().ok()?));
    let u16_at = |at: usize| Some(u16::from_le_bytes(wav.get(at..at + 2)?.try_into().ok()?));
    if wav.get(0..4)? != b"RIFF" || wav.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut at = 12;
    let (mut rate, mut block) = (0, 0);
    while at + 8 <= wav.len() {
        let size = u32_at(at + 4)? as usize;
        match wav.get(at..at + 4)? {
            b"fmt " => {
                rate = u32_at(at + 12)?;
                block = u16_at(at + 20)?;
            }
            b"data" if rate > 0 && block > 0 => {
                let size = size.min(wav.len() - at - 8);
                return Some(size as f64 / f64::from(block) / f64::from(rate));
            }
            _ => {}
        }
        at += 8 + size + size % 2;
    }
    None
}

impl Drop for Zonos {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VoiceChoice;

    #[test]
    fn a_request_carries_the_mood_and_stresses_each_marked_word() {
        let line = Line::from_marked(
            "Don’t you *dare* lie to me.",
            "Angry",
            VoiceChoice {
                model: Model::Zonos,
                voice: "Wyatt".into(),
            },
        );
        let request = request(&line, "default_1");
        assert_eq!(request["speaker_embedding_id"], "default_1");
        assert_eq!(request["controls"]["emotions.angry"], 2.0);
        // "Don’t you " is 10 characters (the curly quote is 3 bytes).
        assert_eq!(request["control_spans"][0]["start"], 10);
        assert_eq!(request["control_spans"][0]["end"], 14);
        assert_eq!(request["control_span_follow"], "reading");
    }

    #[test]
    fn a_wav_header_gives_the_length() {
        let mut wav = Vec::new();
        wav.extend(b"RIFF\0\0\0\0WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes()); // PCM
        wav.extend(1u16.to_le_bytes()); // mono
        wav.extend(1000u32.to_le_bytes());
        wav.extend(2000u32.to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(3000u32.to_le_bytes());
        wav.extend(vec![0; 3000]);
        assert_eq!(wav_seconds(&wav), Some(1.5));
        assert_eq!(wav_seconds(b"nope"), None);
    }
}
