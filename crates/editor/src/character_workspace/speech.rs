//! The Expressions page's "Speak a line" test (natural speech): the
//! preview's face says a typed line, its mouth following the sounds, with
//! the words it stresses and its pauses at punctuation, in the mood of the
//! expression shown. With a recording picked, the line is timed to it and
//! the recording plays.
//!
//! All of it is editor state, like the rest of the page: nothing is saved
//! with the character. The line is a lip sync made in memory and put in
//! the workspace's own asset cache under a name of its own, so a new take
//! never shows an old one.

use axcenity_anim::speech::{self, SpeakOptions};
use axcenity_assets::{CueKind, LipSync};
use axcenity_core::face::LipSyncPlay;

use super::{CharacterWorkspace, PREVIEW_FACE};

/// The line the test starts with.
pub const SAMPLE_LINE: &str = "I *told* you this would happen. And you went ahead anyway.";

/// The pace of a line, as the page offers it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Pace {
    Slow,
    #[default]
    Normal,
    Fast,
}

impl Pace {
    /// How fast the line goes against its natural pace.
    pub fn rate(self) -> f64 {
        match self {
            Pace::Slow => 0.8,
            Pace::Normal => 1.0,
            Pace::Fast => 1.25,
        }
    }
}

/// A recording the line is timed to.
pub struct Recording {
    /// The file's name, as the page shows it.
    pub name: String,
    bytes: Vec<u8>,
    samples: Vec<f32>,
    rate: u32,
}

impl Recording {
    /// Reads and decodes the sound file at `path`.
    pub fn open(path: &std::path::Path) -> Result<Recording, String> {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let bytes =
            std::fs::read(path).map_err(|err| format!("Could not read {name}: {err}"))?;
        let (samples, rate) = axcenity_audio::decode_mono(&name, bytes.clone())
            .map_err(|err| format!("Could not play {name}: {err}"))?;
        Ok(Recording {
            name,
            bytes,
            samples,
            rate,
        })
    }

    /// Its length in seconds.
    pub fn seconds(&self) -> f64 {
        self.samples.len() as f64 / f64::from(self.rate.max(1))
    }
}

/// What the line said last: shown under the test.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub seconds: f64,
    /// The words it stressed, strongest first.
    pub stressed: Vec<String>,
    pub phrases: usize,
}

/// The test's state (editor state).
#[derive(Default)]
pub struct Speech {
    pub pace: Pace,
    pub recording: Option<Recording>,
    /// What the last line said.
    pub said: Option<Said>,
    /// Lines said so far: each take's lip sync has a name of its own.
    takes: u32,
    /// The face is asked to speak (keeps the preview's face there).
    pub(super) active: bool,
    /// Made the first time a recording plays.
    audio: Option<axcenity_audio::AudioEngine>,
}

/// The asset name of take `take`.
fn take_path(take: u32) -> String {
    format!("character-studio-speech:{take}")
}

impl CharacterWorkspace {
    /// Says `text` on the preview's face, timed to the recording if one is
    /// picked (which then plays). An empty line with a recording follows
    /// the recording alone.
    pub(super) fn speak(&mut self, text: &str) {
        let options = SpeakOptions {
            rate: self.speech.pace.rate(),
            ..SpeakOptions::default()
        };
        let audio = self
            .speech
            .recording
            .as_ref()
            .map(|recording| (recording.samples.as_slice(), recording.rate));
        if text.trim().is_empty() && audio.is_none() {
            return;
        }
        let line = speech::speak(text, audio, &options);
        self.speech.said = Some(said(text, options.rate, audio, &line));
        self.speech.takes += 1;
        let path = take_path(self.speech.takes);
        self.assets.insert_lip_sync(&path, line);
        self.speech.active = true;
        self.sync_preview_face(false);
        let Some(face) = self.preview_face() else {
            return;
        };
        if let Some(state) = self.world.face_mut(face) {
            let from = state.lip_sync.as_ref().map_or(0.0, |play| play.weight);
            state.lip_sync = Some(LipSyncPlay {
                path,
                time: 0.0,
                speed: 1.0,
                sound: None,
                heard: false,
                weight: from,
                target_weight: 1.0,
                fade: 0.1,
            });
        }
        self.play_recording();
    }

    /// Stops the line and its recording.
    pub(super) fn stop_speaking(&mut self) {
        if let Some(audio) = &mut self.speech.audio {
            audio.stop_file();
        }
        if let Some(face) = self.preview_face()
            && let Some(state) = self.world.face_mut(face)
            && let Some(play) = &mut state.lip_sync
        {
            play.target_weight = 0.0;
            play.fade = 0.15;
        }
    }

    /// Ends the test (leaving the page): the line stops and the face is
    /// no longer kept for it.
    pub(super) fn leave_speech(&mut self) {
        self.stop_speaking();
        if let Some(face) = self.preview_face()
            && let Some(state) = self.world.face_mut(face)
        {
            state.lip_sync = None;
        }
        self.speech.active = false;
    }

    /// The face is saying a line now.
    pub fn speaking(&self) -> bool {
        self.preview_face()
            .and_then(|face| self.world.face(face))
            .is_some_and(|state| {
                state
                    .lip_sync
                    .as_ref()
                    .is_some_and(|play| play.target_weight > 0.0)
            })
    }

    /// Times lines to the sound file at `path`, or to none.
    pub(super) fn set_recording(&mut self, path: Option<std::path::PathBuf>) {
        self.stop_speaking();
        self.speech.recording = None;
        let Some(path) = path else {
            return;
        };
        match Recording::open(&path) {
            Ok(recording) => self.speech.recording = Some(recording),
            Err(err) => self.notice = Some(err),
        }
    }

    fn play_recording(&mut self) {
        let Some(recording) = &self.speech.recording else {
            return;
        };
        if self.speech.audio.is_none() {
            match axcenity_audio::AudioEngine::new() {
                Ok(audio) => self.speech.audio = Some(audio),
                Err(err) => {
                    self.notice = Some(format!("Could not play the recording: {err}"));
                    return;
                }
            }
        }
        if let Some(audio) = &mut self.speech.audio
            && let Err(err) = audio.play_file(&recording.name, recording.bytes.clone())
        {
            self.notice = Some(format!("Could not play {}: {err}", recording.name));
        }
    }

    /// The preview's FaceControls, if there is one.
    fn preview_face(&self) -> Option<axcenity_core::InstanceId> {
        let body = axcenity_gameplay::description::body_of(&self.world, self.character?)?;
        self.world
            .get(body)?
            .children()
            .iter()
            .copied()
            .find(|child| {
                self.world
                    .get(*child)
                    .is_some_and(|child| child.name() == PREVIEW_FACE)
            })
    }
}

/// What `line` (said from `text`, at `rate`, timed to `audio` if any)
/// says, for the page: its length, phrases and the words it stressed.
fn said(text: &str, rate: f64, audio: Option<(&[f32], u32)>, line: &LipSync) -> Said {
    let phrases = speech::read_line(text);
    let typed = speech::time_line(&phrases, rate);
    let prosody = audio.map(|(samples, rate)| speech::Prosody::of(samples, rate));
    let timed = match &prosody {
        Some(prosody) => speech::align(&typed, prosody),
        None => typed,
    };
    let mut emphasis: Vec<_> = speech::speech_cues(&phrases, &timed, prosody.as_ref())
        .into_iter()
        .filter(|cue| cue.kind == CueKind::Emphasis)
        .collect();
    emphasis.sort_by(|a, b| b.strength.total_cmp(&a.strength));
    let stressed = emphasis
        .iter()
        .filter_map(|cue| {
            let phone = timed
                .iter()
                .find(|phone| phone.start <= cue.time && cue.time < phone.end)?;
            let word = phrases.get(phone.phrase)?.words.get(phone.word)?;
            Some(word.text.clone())
        })
        .collect();
    Said {
        seconds: line.duration,
        stressed,
        phrases: line
            .cues
            .iter()
            .filter(|cue| cue.kind == CueKind::PhraseStart)
            .count(),
    }
}
