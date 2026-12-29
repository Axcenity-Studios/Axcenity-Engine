//! The Expressions page's "Speak a line" test (natural speech): the
//! preview's face says a typed line, its mouth following the sounds, with
//! the words it stresses and its pauses at punctuation, in the mood of the
//! expression shown. With a recording picked, the line is timed to it and
//! the recording plays.
//!
//! With the optional voice add-on installed (Settings ▸ Voices) and a voice
//! picked for the character (kept in its file), Speak first has the voice
//! say the line (on the add-on's own thread, [`axcenity_voice::Speaker`]),
//! then times the line to what it said and plays it; Save line writes the
//! sound and its lip sync for a game to play (`Face:PlayLipSync`).
//!
//! With no expression picked (Neutral), the line is said in the mood its
//! words read in, phrase by phrase (`anim::line_mood`, [`speech::AUTO_MOOD`]):
//! the face follows what it says, and the voice says it in the line's mood.
//!
//! Each line the voice makes is kept while the character is open (the
//! last [`KEPT`]), so an earlier take can be played or saved again
//! without the voice making it again.
//!
//! The rest is editor state, like the rest of the page. The line is a lip
//! sync made in memory and put in the workspace's own asset cache under a
//! name of its own, so a new take never shows an old one.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use axcenity_anim::speech::{self, SpeakOptions};
use axcenity_assets::{CueKind, LipSync};
use axcenity_avatar::Voice;
use axcenity_core::face::LipSyncPlay;
use axcenity_locale::{tr, tr_args};
use axcenity_voice::{Layout, Made, Model, Speaker, VoiceChoice};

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
    pub fn open(path: &Path) -> Result<Recording, String> {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let bytes = std::fs::read(path).map_err(|err| format!("Could not read {name}: {err}"))?;
        Recording::from_bytes(name, bytes)
    }

    /// Decodes a sound file's `bytes`; `name` (with its extension) says
    /// what kind it is.
    pub fn from_bytes(name: String, bytes: Vec<u8>) -> Result<Recording, String> {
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
    /// The moods the face followed, in order, when no expression was
    /// picked (none read: empty).
    pub moods: Vec<String>,
}

/// A line the voice is making.
pub struct Making {
    pub line: axcenity_voice::Line,
    /// The typed line, with its stars.
    marked: String,
    pub started: Instant,
    receive: Receiver<Result<Made, String>>,
}

/// How many of the voice's lines are kept: the oldest goes after that.
pub const KEPT: usize = 8;

/// A line the voice made: what plays, and what Save line writes.
pub struct Voiced {
    pub line: axcenity_voice::Line,
    /// The typed line, with its stars.
    pub marked: String,
    pub wav: Vec<u8>,
    /// Its length in seconds.
    pub seconds: f64,
    /// Which line the voice made this was, counted from 1.
    pub number: u32,
    /// The expression picked when it was made (none: the face followed
    /// the words).
    pub expression: Option<String>,
    /// Its lip sync, once said, as Save line writes it.
    lip_sync: Option<LipSync>,
}

/// The test's state (editor state).
#[derive(Default)]
pub struct Speech {
    pub pace: Pace,
    /// A recording picked, or the voice's last line.
    pub recording: Option<Recording>,
    /// Where the voice add-on is installed (none in tests unless set).
    pub voices: Option<Layout>,
    /// Its models ready to use, read again every few seconds.
    pub installed: Vec<Model>,
    installed_read: Option<Instant>,
    /// Started the first time the voice says a line.
    speaker: Option<Speaker>,
    pub making: Option<Making>,
    /// The lines the voice made, newest first (at most [`KEPT`]).
    pub lines: Vec<Voiced>,
    /// Which of them plays and Save line writes.
    pub current: usize,
    /// The recording is the current line's (not a file picked).
    recording_is_voice: bool,
    /// Lines the voice made so far.
    made: u32,
    /// Which take of a line the voice says: New take changes it.
    take_seed: u64,
    /// What the last line said.
    pub said: Option<Said>,
    /// Lines said so far: each take's lip sync has a name of its own.
    takes: u32,
    /// The face is asked to speak (keeps the preview's face there).
    pub(super) active: bool,
    /// Made the first time a recording plays.
    audio: Option<axcenity_audio::AudioEngine>,
}

impl Speech {
    /// The test, with the voice add-on in `voices` (when it's there).
    pub fn with_voices(voices: Option<Layout>) -> Speech {
        Speech {
            voices,
            ..Speech::default()
        }
    }

    /// The line that plays and that Save line writes, if the voice made one.
    pub fn voiced(&self) -> Option<&Voiced> {
        self.lines.get(self.current)
    }
}

/// How much the face shows the moods it reads in a line, when no
/// expression is picked: more than a game's default (0.5), so the studio
/// shows clearly what the line reads as.
const FOLLOWED_MOOD: f32 = 0.75;

/// The asset name of take `take`.
fn take_path(take: u32) -> String {
    format!("character-studio-speech:{take}")
}

impl CharacterWorkspace {
    /// Says `text` on the preview's face, timed to the recording if one is
    /// picked (which then plays). An empty line with a recording follows
    /// the recording alone.
    pub(super) fn speak(&mut self, text: &str) {
        // A picked expression is worn by the preview already: the line
        // takes its mood for how the brows and head mark the words. With
        // none, the face follows what the line says.
        let options = match &self.expression {
            Some(expression) => SpeakOptions {
                rate: self.speech.pace.rate(),
                mood: expression.clone(),
                mood_weight: 0.0,
                ..SpeakOptions::default()
            },
            None => SpeakOptions {
                rate: self.speech.pace.rate(),
                mood: speech::AUTO_MOOD.to_owned(),
                mood_weight: FOLLOWED_MOOD,
                ..SpeakOptions::default()
            },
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
        if self.speech.recording_is_voice
            && let Some(voiced) = self.speech.lines.get_mut(self.speech.current)
        {
            let mut saved = line.clone();
            saved.text = text.to_owned();
            if voiced.expression.is_some() {
                // In a game the face wears the mood under the mouth.
                saved.mood = voiced.line.mood.clone();
                saved.mood_weight = SpeakOptions::default().mood_weight;
            }
            voiced.lip_sync = Some(saved);
        }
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

    /// Says `marked` (a typed line with `*stressed*` words) in the
    /// character's voice when it has one that's installed: the voice makes
    /// it first ([`CharacterWorkspace::follow_voice`] takes it in), unless
    /// it just made this very take. Otherwise the face mouths it as typed.
    pub(super) fn speak_line(&mut self, marked: &str) {
        let Some(choice) = self.voice_choice() else {
            if std::mem::take(&mut self.speech.recording_is_voice) {
                self.speech.recording = None;
            }
            self.speak(marked);
            return;
        };
        if marked.trim().is_empty() {
            return;
        }
        let mood = self.expression.clone().unwrap_or_else(|| {
            axcenity_anim::line_mood::line_mood(&speech::read_line(marked))
                .map(|read| read.mood.to_owned())
                .unwrap_or_default()
        });
        let mut line = axcenity_voice::Line::from_marked(marked, &mood, choice);
        line.seed = self.speech.take_seed;
        if let Some(kept) = self
            .speech
            .lines
            .iter()
            .position(|voiced| voiced.line == line && voiced.expression == self.expression)
        {
            self.play_line(kept);
            return;
        }
        let Some(layout) = self.speech.voices.clone() else {
            return;
        };
        self.stop_speaking();
        let speaker = self
            .speech
            .speaker
            .get_or_insert_with(|| Speaker::new(layout));
        let receive = speaker.say(line.clone());
        self.speech.making = Some(Making {
            line,
            marked: marked.to_owned(),
            started: Instant::now(),
            receive,
        });
    }

    /// Plays line `index` of the kept ones (newest first) again, in the
    /// expression it was said in; New take then goes on from it.
    pub(super) fn play_line(&mut self, index: usize) {
        let Some(voiced) = self.speech.lines.get(index) else {
            return;
        };
        let marked = voiced.marked.clone();
        let expression = voiced.expression.clone();
        let seed = voiced.line.seed;
        let recording = Recording::from_bytes(tr("Voice").to_owned() + ".wav", voiced.wav.clone());
        self.stop_speaking();
        if expression != self.expression {
            self.preview_expression(expression);
        }
        match recording {
            Ok(recording) => {
                self.speech.current = index;
                self.speech.take_seed = seed;
                self.speech.recording = Some(recording);
                self.speech.recording_is_voice = true;
                self.speak(&marked);
            }
            Err(err) => self.notice = Some(err),
        }
    }

    /// Sets which take the voice says next (as New take does).
    #[cfg(test)]
    pub(super) fn speech_seed_for_tests(&mut self, seed: u64) {
        self.speech.take_seed = seed;
    }

    /// Says the line again in another take of the voice.
    pub(super) fn new_take(&mut self, marked: &str) {
        self.speech.take_seed += 1;
        self.speak_line(marked);
    }

    /// The character's voice, when its model is installed.
    pub fn voice_choice(&self) -> Option<VoiceChoice> {
        let voice = self.description.voice.as_ref()?;
        let model = Model::from_id(&voice.model)?;
        self.speech.installed.contains(&model).then(|| VoiceChoice {
            model,
            voice: voice.voice.clone(),
        })
    }

    /// Gives the character `voice` (or none), as part of its file.
    pub(super) fn set_voice(&mut self, voice: Option<Voice>) {
        if self.description.voice != voice {
            self.edit(|description| description.voice = voice);
        }
    }

    /// Each frame: reads which voices are installed now and then, and
    /// takes in a line the voice finished, which then plays.
    pub(super) fn follow_voice(&mut self) {
        let Some(layout) = &self.speech.voices else {
            return;
        };
        if self
            .speech
            .installed_read
            .is_none_or(|read| read.elapsed() > Duration::from_secs(3))
        {
            self.speech.installed = axcenity_voice::installed(layout);
            self.speech.installed_read = Some(Instant::now());
        }
        let Some(making) = &self.speech.making else {
            return;
        };
        let made = match making.receive.try_recv() {
            Ok(made) => made,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(tr("the voice stopped").to_owned()),
        };
        let Some(making) = self.speech.making.take() else {
            return;
        };
        self.take_voiced(making.line, &making.marked, made);
    }

    /// Plays a line the voice made (or says why it couldn't).
    pub(super) fn take_voiced(
        &mut self,
        line: axcenity_voice::Line,
        marked: &str,
        made: Result<Made, String>,
    ) {
        let made = match made {
            Ok(made) => made,
            Err(err) => {
                self.notice = Some(tr_args(
                    "The voice couldn't say the line: {problem}",
                    &[("problem", &err)],
                ));
                return;
            }
        };
        match Recording::from_bytes(tr("Voice").to_owned() + ".wav", made.wav.clone()) {
            Ok(recording) => {
                self.speech.made += 1;
                self.speech.lines.insert(
                    0,
                    Voiced {
                        line,
                        marked: marked.to_owned(),
                        wav: made.wav,
                        seconds: recording.seconds(),
                        number: self.speech.made,
                        expression: self.expression.clone(),
                        lip_sync: None,
                    },
                );
                self.speech.lines.truncate(KEPT);
                self.speech.current = 0;
                self.speech.recording = Some(recording);
                self.speech.recording_is_voice = true;
                self.speak(marked);
            }
            Err(err) => self.notice = Some(err),
        }
    }

    /// Saves the voice's last line as `<file>.wav` and its lip sync
    /// beside it, `<file>.lipsync.json`, for a game to play.
    pub(super) fn save_voice_line(&mut self, wav: &Path) -> Result<(), String> {
        let Some((voiced, line)) = self
            .speech
            .voiced()
            .and_then(|voiced| Some((voiced, voiced.lip_sync.as_ref()?)))
        else {
            return Err(tr("Speak the line in the character's voice first.").to_owned());
        };
        let wav = wav.with_extension("wav");
        let name = wav
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut lip_sync = line.clone();
        lip_sync.sound = name;
        let json = lip_sync_path(&wav);
        if let Some(folder) = wav.parent() {
            std::fs::create_dir_all(folder).map_err(|err| err.to_string())?;
        }
        std::fs::write(&wav, &voiced.wav)
            .and_then(|()| std::fs::write(&json, lip_sync.to_json()))
            .map_err(|err| {
                tr_args(
                    "Could not save the line: {problem}",
                    &[("problem", &err.to_string())],
                )
            })?;
        self.saved_files.push(wav);
        self.saved_files.push(json);
        Ok(())
    }

    /// Where Save line suggests: the studio folder's
    /// `Voice Lines/<character>/`, named from the line's first words.
    pub fn voice_line_place(&self) -> (PathBuf, String) {
        let character = file_name_from(&self.description.name, "Character");
        let folder = self.folder.join("Voice Lines").join(character);
        let words: String = self
            .speech
            .voiced()
            .map(|voiced| {
                voiced
                    .line
                    .text
                    .split_whitespace()
                    .take(5)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        (folder, file_name_from(&words, "Line") + ".wav")
    }

    /// Stops the line and its recording.
    pub(super) fn stop_speaking(&mut self) {
        self.speech.making = None;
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
    pub(super) fn set_recording(&mut self, path: Option<PathBuf>) {
        self.stop_speaking();
        self.speech.recording = None;
        self.speech.recording_is_voice = false;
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
    pub(super) fn preview_face(&self) -> Option<axcenity_core::InstanceId> {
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

/// `<file>.lipsync.json` beside `wav`, `<file>.wav`.
pub fn lip_sync_path(wav: &Path) -> PathBuf {
    let stem = wav
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    wav.with_file_name(format!("{stem}.lipsync.json"))
}

/// `text` as a file name: letters, digits, spaces and dashes kept, the
/// rest dropped; `fallback` when nothing is left.
fn file_name_from(text: &str, fallback: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .collect();
    let kept = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    if kept.is_empty() {
        fallback.to_owned()
    } else {
        kept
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
    let mut moods: Vec<String> = Vec::new();
    for mood in line
        .moods
        .iter()
        .map(|key| key.mood.as_str())
        .chain(line.moods.is_empty().then_some(line.mood.as_str()))
    {
        let mood = if mood.is_empty() { "Neutral" } else { mood };
        if moods.last().map(String::as_str) != Some(mood) {
            moods.push(mood.to_owned());
        }
    }
    if line.mood.is_empty() && line.moods.is_empty() || !line.mood_weight.is_normal() {
        moods.clear();
    }
    Said {
        moods,
        seconds: line.duration,
        stressed,
        phrases: line
            .cues
            .iter()
            .filter(|cue| cue.kind == CueKind::PhraseStart)
            .count(),
    }
}
