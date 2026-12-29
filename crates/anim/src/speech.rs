//! Speech: a spoken line made into a lip sync the face can play
//! naturally, from what's said (typed text), how it's said (a recording:
//! its timing, pitch and loudness) or both.
//!
//! - [`read_line`]: the words of a line, in phrases split at punctuation,
//!   each word's phonemes ([`crate::pronounce`]) and whether it's stressed
//!   (`*marked*` or CAPITALS for emphasis).
//! - [`time_line`]: how long each phoneme lasts when nobody has recorded
//!   the line, from each sound's own length, stress, the phrase's end and
//!   the speaking rate (after Klatt's duration rules).
//! - [`Prosody`]: a recording's loudness and pitch every 10 ms.
//! - [`align`]: the phonemes of a line laid over its recording, so the
//!   mouth shapes land on the sounds.
//! - [`speech_cues`]: the moments the face reacts to: the words said with
//!   weight (the brows and head mark them, never every word), and where
//!   phrases start and end.
//! - [`speak`]: all of that into a [`LipSync`], with each mouth shape as
//!   wide as the sound was said, ready to save as `*.lipsync.json`.
//! - [`SpeechAccent`]: what the cues and the mood do to the brows and
//!   head at a moment of the line.
//! - [`AUTO_MOOD`]: a line said in the mood its words read in, phrase by
//!   phrase ([`crate::line_mood`]).

use axcenity_assets::{CueKind, LipSync, MoodKey, SpeechCue, VisemeKey};
use axcenity_core::face::VISEMES;

use crate::lip_sync::phoneme_viseme;
use crate::pronounce::{Phone, pronounce};

/// How a phrase ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PhraseEnd {
    /// The line goes on without a pause (the last phrase of an unpunctuated line).
    #[default]
    None,
    /// A comma, semicolon, colon or dash: a short pause.
    Short,
    /// A full stop.
    Stop,
    /// A question mark.
    Question,
    /// An exclamation mark.
    Exclaim,
    /// An ellipsis (`...`): a trailing pause.
    Trail,
}

impl PhraseEnd {
    /// The pause after it, in seconds at the normal rate.
    pub fn pause(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Short => 0.22,
            Self::Stop | Self::Question => 0.45,
            Self::Exclaim => 0.4,
            Self::Trail => 0.65,
        }
    }
}

/// One word of a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    /// As written.
    pub text: String,
    pub phones: Vec<Phone>,
    /// Marked for emphasis (`*word*` or CAPITALS).
    pub marked: bool,
    /// A function word ("the", "of", "and"...), rarely stressed.
    pub function: bool,
}

/// Words up to a pause.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phrase {
    pub words: Vec<Word>,
    pub end: PhraseEnd,
}

/// Words that carry little weight in a sentence.
const FUNCTION_WORDS: &[&str] = &[
    "a", "an", "the", "of", "to", "in", "on", "at", "by", "for", "with", "from", "and", "or",
    "but", "nor", "so", "as", "if", "than", "that", "this", "these", "those", "is", "am", "are",
    "was", "were", "be", "been", "being", "it", "its", "it's", "i", "i'm", "i'd", "i'll", "i've",
    "me", "my", "you", "your", "you're", "he", "him", "his", "she", "her", "we", "us", "our",
    "they", "them", "their", "do", "does", "did", "has", "have", "had", "will", "would", "can",
    "could", "shall", "should", "may", "might", "must", "there", "here", "up", "out", "just",
    "then", "what's", "that's", "there's", "let's",
];

/// The phrases of `text`. Punctuation splits phrases; `*word*` and words
/// in CAPITALS (when the line isn't all capitals) are marked for
/// emphasis; numbers are said as words.
pub fn read_line(text: &str) -> Vec<Phrase> {
    let shouting = text
        .chars()
        .filter(|c| c.is_alphabetic())
        .all(|c| c.is_uppercase());
    let mut phrases = vec![Phrase::default()];
    let mut word = String::new();
    let mut marking = false;
    let mut chars = text.chars().peekable();
    let finish = |word: &mut String, marked: bool, phrases: &mut Vec<Phrase>| {
        let written = std::mem::take(word);
        let letters: String = written.chars().filter(|c| c.is_alphanumeric()).collect();
        if letters.is_empty() {
            return;
        }
        let capitals = !shouting
            && letters.chars().filter(|c| c.is_alphabetic()).count() >= 2
            && letters
                .chars()
                .filter(|c| c.is_alphabetic())
                .all(|c| c.is_uppercase());
        let lower = written.to_lowercase();
        let phones = pronounce(&written);
        if phones.is_empty() {
            return;
        }
        phrases.last_mut().expect("one phrase").words.push(Word {
            function: FUNCTION_WORDS.contains(&lower.trim_matches('\'')),
            text: written,
            phones,
            marked: marked || capitals,
        });
    };
    let end_phrase = |phrases: &mut Vec<Phrase>, end: PhraseEnd| {
        let last = phrases.last_mut().expect("one phrase");
        if last.words.is_empty() {
            // Punctuation after punctuation ("?!"): the stronger counts.
            if let Some(before) = phrases.iter_mut().rev().nth(1)
                && (end == PhraseEnd::Question || before.end == PhraseEnd::None)
            {
                before.end = end;
            }
            return;
        }
        last.end = end;
        phrases.push(Phrase::default());
    };
    while let Some(c) = chars.next() {
        match c {
            '*' => {
                finish(&mut word, marking, &mut phrases);
                marking = !marking;
            }
            '.' | '\u{2026}' => {
                // A full stop inside a number ("3.5") or an abbreviation
                // is part of the word.
                if c == '.'
                    && chars.peek().is_some_and(|next| next.is_alphanumeric())
                    && !word.is_empty()
                {
                    word.push(' ');
                    continue;
                }
                finish(&mut word, marking, &mut phrases);
                let mut dots = if c == '.' { 1 } else { 3 };
                while chars.peek() == Some(&'.') {
                    chars.next();
                    dots += 1;
                }
                end_phrase(
                    &mut phrases,
                    if dots >= 2 {
                        PhraseEnd::Trail
                    } else {
                        PhraseEnd::Stop
                    },
                );
            }
            '?' => {
                finish(&mut word, marking, &mut phrases);
                end_phrase(&mut phrases, PhraseEnd::Question);
            }
            '!' => {
                finish(&mut word, marking, &mut phrases);
                end_phrase(&mut phrases, PhraseEnd::Exclaim);
            }
            ',' | ';' | ':' | '\u{2014}' | '\u{2013}' | '(' | ')' => {
                finish(&mut word, marking, &mut phrases);
                end_phrase(&mut phrases, PhraseEnd::Short);
            }
            '-' if chars.peek() == Some(&'-') => {
                chars.next();
                finish(&mut word, marking, &mut phrases);
                end_phrase(&mut phrases, PhraseEnd::Short);
            }
            c if c.is_alphanumeric() || c == '\'' || c == '\u{2019}' => {
                word.push(if c == '\u{2019}' { '\'' } else { c });
            }
            _ => {
                // Spaces, hyphens, quotes and anything else split words.
                let words: Vec<String> = std::mem::take(&mut word)
                    .split(' ')
                    .map(str::to_owned)
                    .collect();
                for mut part in words {
                    finish(&mut part, marking, &mut phrases);
                }
            }
        }
    }
    let words: Vec<String> = word.split(' ').map(str::to_owned).collect();
    for mut part in words {
        finish(&mut part, marking, &mut phrases);
    }
    if phrases.last().is_some_and(|last| last.words.is_empty()) {
        phrases.pop();
    }
    phrases
}

/// One phoneme placed in time.
#[derive(Clone, Debug, PartialEq)]
pub struct TimedPhone {
    pub phone: Phone,
    /// Seconds.
    pub start: f64,
    pub end: f64,
    /// Which phrase and which word in it.
    pub phrase: usize,
    pub word: usize,
}

/// A sound's own length and the least it can be squeezed to, in seconds
/// (Klatt 1979, table 1, carried over to ARPAbet).
fn inherent(name: &str) -> (f64, f64) {
    let (inherent, least) = match name {
        "AA" => (240, 100),
        "AE" => (230, 80),
        "AH" => (140, 60),
        "AO" => (240, 100),
        "AW" => (260, 100),
        "AY" => (250, 150),
        "EH" => (150, 70),
        "ER" => (180, 80),
        "EY" => (180, 100),
        "IH" => (135, 40),
        "IY" => (155, 55),
        "OW" => (220, 80),
        "OY" => (280, 150),
        "UH" => (160, 60),
        "UW" => (210, 70),
        "W" => (80, 60),
        "Y" => (80, 40),
        "R" => (80, 30),
        "L" => (80, 40),
        "M" => (70, 60),
        "N" => (60, 50),
        "NG" => (95, 60),
        "F" => (100, 80),
        "V" => (60, 40),
        "TH" => (90, 60),
        "DH" => (50, 30),
        "S" => (105, 60),
        "Z" => (75, 40),
        "SH" => (105, 80),
        "ZH" => (70, 40),
        "HH" => (80, 20),
        "P" => (85, 50),
        "B" => (85, 60),
        "T" => (75, 50),
        "D" => (75, 50),
        "K" => (80, 60),
        "G" => (80, 60),
        "CH" => (135, 50),
        "JH" => (100, 50),
        _ => (80, 40),
    };
    (inherent as f64 / 1000.0, least as f64 / 1000.0)
}

/// Each phoneme of `phrases` in time, said at `rate` (1 normal, 2 twice as
/// fast), with the pauses punctuation asks for. Starts at 0.
pub fn time_line(phrases: &[Phrase], rate: f64) -> Vec<TimedPhone> {
    let rate = rate.clamp(0.25, 4.0);
    let mut timed = Vec::new();
    let mut now = 0.0f64;
    for (p, phrase) in phrases.iter().enumerate() {
        let last_word = phrase.words.len().saturating_sub(1);
        for (w, word) in phrase.words.iter().enumerate() {
            let stressed_vowel = word
                .phones
                .iter()
                .position(|phone| phone.stress == Some(1))
                .or_else(|| word.phones.iter().position(Phone::is_vowel));
            for (i, phone) in word.phones.iter().enumerate() {
                let (inherent, least) = inherent(&phone.name);
                let mut percent = 1.0;
                if phone.is_vowel() {
                    percent *= match phone.stress {
                        Some(1) => 1.0,
                        Some(2) => 0.75,
                        _ => 0.5,
                    };
                    if word.function {
                        percent *= 0.7;
                    }
                    if word.marked && Some(i) == stressed_vowel {
                        percent *= 1.3;
                    }
                } else {
                    // Consonants in a cluster are shorter.
                    let beside_consonant = [i.wrapping_sub(1), i + 1]
                        .iter()
                        .filter_map(|&j| word.phones.get(j))
                        .any(|other| !other.is_vowel());
                    if beside_consonant {
                        percent *= 0.75;
                    }
                }
                // The phrase's last syllable is drawn out.
                if w == last_word
                    && phrase.end != PhraseEnd::None
                    && stressed_vowel.is_some_and(|s| i >= s)
                {
                    percent *= 1.35;
                }
                let length = (least + (inherent - least) * percent) / rate;
                timed.push(TimedPhone {
                    phone: phone.clone(),
                    start: now,
                    end: now + length,
                    phrase: p,
                    word: w,
                });
                now += length;
            }
        }
        now += phrase.end.pause() / rate;
    }
    timed
}

/// A recording's loudness and pitch, every [`Prosody::HOP`] seconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prosody {
    /// Decibels below the loudest frame (0 the loudest, -60 near silence).
    pub loudness: Vec<f32>,
    /// Hz, 0 where unvoiced.
    pub pitch: Vec<f32>,
    /// How surely each frame is voiced, 0 to 1.
    pub voicing: Vec<f32>,
    /// How noisy (hiss) each frame is, 0 to 1.
    pub noise: Vec<f32>,
}

impl Prosody {
    /// Seconds between frames.
    pub const HOP: f64 = 0.01;

    /// Reads mono `samples` at `rate` per second.
    pub fn of(samples: &[f32], rate: u32) -> Self {
        let rate = rate.max(1) as usize;
        // Pitch on a copy at about 8-12 kHz: averaging neighbours is a
        // plain low pass, enough for a voice's fundamental.
        let step = (rate / 8000).max(1);
        let low: Vec<f32> = samples
            .chunks(step)
            .map(|chunk| chunk.iter().sum::<f32>() / chunk.len() as f32)
            .collect();
        let low_rate = rate / step;
        let hop = ((rate as f64 * Self::HOP) as usize).max(1);
        let frames = samples.len().div_ceil(hop);
        let window = (rate as f64 * 0.03) as usize;
        let mut prosody = Self::default();
        let mut raw = Vec::with_capacity(frames);
        for frame in 0..frames {
            let centre = frame * hop + hop / 2;
            let from = centre.saturating_sub(window / 2).min(samples.len());
            let to = (centre + window / 2).min(samples.len());
            let part = &samples[from..to];
            let n = part.len().max(1) as f32;
            let energy = part.iter().map(|s| s * s).sum::<f32>() / n;
            let crossings = part
                .windows(2)
                .filter(|pair| (pair[0] >= 0.0) != (pair[1] >= 0.0))
                .count() as f32
                / n;
            raw.push((energy.max(1e-12).log10() * 10.0, crossings));
            let (pitch, clarity) = pitch_at(&low, low_rate, centre / step);
            prosody.pitch.push(pitch);
            prosody.voicing.push(clarity);
        }
        let loudest = raw.iter().map(|r| r.0).fold(-120.0f32, f32::max);
        for (index, &(db, crossings)) in raw.iter().enumerate() {
            let loudness = (db - loudest).max(-60.0);
            prosody.loudness.push(loudness);
            // A voice crosses zero ~2-6 times a millisecond voiced, far
            // more in hiss; at 8 kHz or more, 0.25 a sample is hiss.
            let per_ms = crossings * rate as f32 / 1000.0;
            prosody.noise.push(((per_ms - 3.0) / 6.0).clamp(0.0, 1.0));
            if loudness < -40.0 || prosody.voicing[index] < 0.55 {
                prosody.pitch[index] = 0.0;
            }
        }
        prosody
    }

    /// Frames.
    pub fn len(&self) -> usize {
        self.loudness.len()
    }

    pub fn is_empty(&self) -> bool {
        self.loudness.is_empty()
    }

    /// The frame at `time` seconds.
    pub fn frame(&self, time: f64) -> usize {
        ((time / Self::HOP).max(0.0) as usize).min(self.len().saturating_sub(1))
    }

    /// The loudest (dB) and the median voiced pitch (Hz) between two
    /// times.
    fn peak(&self, from: f64, to: f64) -> (f32, f32) {
        let (a, b) = (self.frame(from), self.frame(to).max(self.frame(from)));
        let loud = self.loudness[a..=b]
            .iter()
            .copied()
            .fold(-60.0f32, f32::max);
        let mut pitches: Vec<f32> = self.pitch[a..=b]
            .iter()
            .copied()
            .filter(|p| *p > 0.0)
            .collect();
        pitches.sort_by(f32::total_cmp);
        let pitch = pitches.get(pitches.len() / 2).copied().unwrap_or(0.0);
        (loud, pitch)
    }
}

/// A voice's pitch around sample `at` of `samples` (at `rate`), and how
/// clearly it repeats (0 to 1): the best normalised autocorrelation from
/// 70 to 400 Hz over 40 ms.
fn pitch_at(samples: &[f32], rate: usize, at: usize) -> (f32, f32) {
    let window = rate * 40 / 1000;
    let (short, long) = (rate / 400, rate / 70);
    if at < window / 2 || at + window / 2 + long >= samples.len() || short == 0 {
        return (0.0, 0.0);
    }
    let part = &samples[at - window / 2..at + window / 2];
    let scores: Vec<f32> = (short..=long)
        .map(|lag| {
            let other = &samples[at - window / 2 + lag..at + window / 2 + lag];
            let (mut cross, mut a, mut b) = (0.0f32, 0.0f32, 0.0f32);
            for (x, y) in part.iter().zip(other) {
                cross += x * y;
                a += x * x;
                b += y * y;
            }
            if a > 0.0 && b > 0.0 {
                cross / (a * b).sqrt()
            } else {
                0.0
            }
        })
        .collect();
    let best = scores.iter().copied().fold(0.0f32, f32::max);
    if best <= 0.0 {
        return (0.0, 0.0);
    }
    // A voice repeats at twice its period too, nearly as well: take the
    // first lag that repeats nearly as well as the best, then the top of
    // its peak (else the pitch can drop an octave).
    let Some(mut at_lag) = scores.iter().position(|&score| score > best * 0.9) else {
        return (0.0, 0.0);
    };
    while at_lag + 1 < scores.len() && scores[at_lag + 1] > scores[at_lag] {
        at_lag += 1;
    }
    (
        rate as f32 / (short + at_lag) as f32,
        scores[at_lag].clamp(0.0, 1.0),
    )
}

/// The kind of sound a phoneme is, for lining it up with a recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SoundKind {
    Silence,
    Vowel,
    Nasal,
    VoicedHiss,
    Hiss,
    Stop,
}

impl SoundKind {
    fn of(name: &str) -> Self {
        match name {
            "M" | "N" | "NG" => Self::Nasal,
            "V" | "DH" | "Z" | "ZH" | "JH" => Self::VoicedHiss,
            "F" | "TH" | "S" | "SH" | "HH" | "CH" => Self::Hiss,
            "P" | "B" | "T" | "D" | "K" | "G" => Self::Stop,
            _ => Self::Vowel,
        }
    }

    /// How likely a frame (loudness 0 to 1, voicing, noise) is this kind
    /// of sound, as a log.
    fn score(self, loud: f32, voiced: f32, noise: f32) -> f32 {
        // (mean, spread) for loudness, voicing and noise.
        let [(lm, ls), (vm, vs), (nm, ns)] = match self {
            Self::Silence => [(0.02, 0.1), (0.1, 0.35), (0.3, 1.0)],
            Self::Vowel => [(0.75, 0.25), (0.9, 0.25), (0.1, 0.25)],
            Self::Nasal => [(0.5, 0.25), (0.85, 0.25), (0.1, 0.25)],
            Self::VoicedHiss => [(0.4, 0.25), (0.6, 0.3), (0.45, 0.3)],
            Self::Hiss => [(0.3, 0.25), (0.15, 0.3), (0.7, 0.3)],
            Self::Stop => [(0.2, 0.3), (0.3, 0.4), (0.3, 0.4)],
        };
        let term = |x: f32, m: f32, s: f32| -((x - m) / s).powi(2) * 0.5;
        term(loud, lm, ls) + term(voiced, vm, vs) + term(noise, nm, ns)
    }
}

/// `timed` (from [`time_line`]) laid over a recording read as `prosody`:
/// the same phonemes, moved to where the recording says them. Pauses
/// between words may be taken or skipped, and the line may start late or
/// end early in the recording.
///
/// Each phoneme is matched to frames by the kind of sound it is (a vowel
/// is loud and voiced, an S is hiss...), and each lasts about as long as
/// the typed timing says, scaled to the recording's speaking stretch (an
/// explicit-duration Viterbi search, so a run of voiced sounds that look
/// alike splits by their lengths, not all into the first).
pub fn align(timed: &[TimedPhone], prosody: &Prosody) -> Vec<TimedPhone> {
    let frames = prosody.len();
    if timed.is_empty() || frames < 2 {
        return timed.to_vec();
    }
    struct State {
        kind: SoundKind,
        /// The phoneme it is; `None` for a silence that may be skipped.
        phone: Option<usize>,
        /// Expected frames (silences: `0`, any length up to `longest`).
        frames: f64,
        longest: usize,
    }
    let spoken: Vec<usize> = (0..frames)
        .filter(|&f| prosody.loudness[f] > -35.0)
        .collect();
    let span = match (spoken.first(), spoken.last()) {
        (Some(a), Some(b)) => (b - a + 1) as f64,
        _ => frames as f64,
    };
    let typed = timed.last().map_or(1.0, |last| last.end) / Prosody::HOP;
    let scale = (span / typed.max(1.0)).clamp(0.3, 3.0);
    let silence = |longest: usize| State {
        kind: SoundKind::Silence,
        phone: None,
        frames: 0.0,
        longest,
    };
    let mut states = vec![silence(frames)];
    for (index, phone) in timed.iter().enumerate() {
        let expected = ((phone.end - phone.start) / Prosody::HOP * scale).max(1.0);
        states.push(State {
            kind: SoundKind::of(&phone.phone.name),
            phone: Some(index),
            frames: expected,
            longest: ((expected * 3.0) as usize + 4).min(frames),
        });
        let last = index + 1 == timed.len();
        let word_ends = timed
            .get(index + 1)
            .is_none_or(|next| (next.phrase, next.word) != (phone.phrase, phone.word));
        if last {
            states.push(silence(frames));
        } else if word_ends {
            states.push(silence((2.0 / Prosody::HOP) as usize));
        }
    }
    let count = states.len();
    // Running sums of each kind's frame scores, for any stretch at once.
    let kinds = [
        SoundKind::Silence,
        SoundKind::Vowel,
        SoundKind::Nasal,
        SoundKind::VoicedHiss,
        SoundKind::Hiss,
        SoundKind::Stop,
    ];
    let sums: Vec<Vec<f32>> = kinds
        .iter()
        .map(|kind| {
            let mut sum = vec![0.0f32; frames + 1];
            for f in 0..frames {
                let loud = ((prosody.loudness[f] + 45.0) / 45.0).clamp(0.0, 1.0);
                let voiced = if prosody.pitch[f] > 0.0 {
                    prosody.voicing[f]
                } else {
                    prosody.voicing[f] * 0.5
                };
                sum[f + 1] = sum[f] + kind.score(loud, voiced, prosody.noise[f]);
            }
            sum
        })
        .collect();
    let kind_index = |kind: SoundKind| kinds.iter().position(|k| *k == kind).expect("listed");
    let stretch = |s: usize, from: usize, to: usize| {
        let sum = &sums[kind_index(states[s].kind)];
        sum[to] - sum[from]
    };
    let length = |s: usize, d: usize| -> f32 {
        let state = &states[s];
        if state.phone.is_none() {
            // Any pause is as likely; a long one between words a little less.
            return -0.01 * d as f32;
        }
        let spread = state.frames * 0.35 + 1.5;
        -0.5 * (((d as f64 - state.frames) / spread).powi(2)) as f32
    };
    const NONE: f32 = f32::NEG_INFINITY;
    // best[s][t]: the best score with state `s` ending at frame `t`
    // (exclusive), and where it started.
    let mut best = vec![NONE; count * (frames + 1)];
    let mut start = vec![0u32; count * (frames + 1)];
    let mut came = vec![u32::MAX; count * (frames + 1)];
    let at = |s: usize, t: usize| s * (frames + 1) + t;
    for s in 0..count {
        for t in 1..=frames {
            let mut top = (NONE, 0usize, u32::MAX);
            for d in 1..=states[s].longest.min(t) {
                let from = t - d;
                // What came before: nothing (the line's start, or right
                // after the skippable lead silence), the state before, or
                // the one before a skipped silence.
                let mut before = NONE;
                let mut which = u32::MAX;
                if from == 0 && (s == 0 || (s == 1 && states[0].phone.is_none())) {
                    before = 0.0;
                } else if from > 0 {
                    if s >= 1 && best[at(s - 1, from)] > before {
                        before = best[at(s - 1, from)];
                        which = (s - 1) as u32;
                    }
                    if s >= 2 && states[s - 1].phone.is_none() && best[at(s - 2, from)] > before {
                        before = best[at(s - 2, from)];
                        which = (s - 2) as u32;
                    }
                }
                if before == NONE {
                    continue;
                }
                let score = before + stretch(s, from, t) + length(s, d);
                if score > top.0 {
                    top = (score, from, which);
                }
            }
            best[at(s, t)] = top.0;
            start[at(s, t)] = top.1 as u32;
            came[at(s, t)] = top.2;
        }
    }
    let mut s = if best[at(count - 1, frames)] >= best[at(count - 2, frames)] {
        count - 1
    } else {
        count - 2
    };
    let mut t = frames;
    let mut out = timed.to_vec();
    while t > 0 {
        let from = start[at(s, t)] as usize;
        if let Some(index) = states[s].phone {
            out[index].start = from as f64 * Prosody::HOP;
            out[index].end = t as f64 * Prosody::HOP;
        }
        let previous = came[at(s, t)];
        if previous == u32::MAX {
            break;
        }
        s = previous as usize;
        t = from;
    }
    out
}

/// The moments the face reacts to in a line: per phrase its start and end
/// (a question where it's asked), and the words said with weight. A word
/// weighs more marked, as a content word, and as the phrase's last
/// content word (where English puts its main stress); with `prosody`,
/// also by how much louder and higher it is than the rest of its phrase.
/// Only a phrase's strongest word, a marked word, and in a long phrase a
/// second clear peak become emphasis, so the face doesn't nod at every
/// word.
pub fn speech_cues(
    phrases: &[Phrase],
    timed: &[TimedPhone],
    prosody: Option<&Prosody>,
) -> Vec<SpeechCue> {
    let mut cues = Vec::new();
    for (p, phrase) in phrases.iter().enumerate() {
        let mine: Vec<&TimedPhone> = timed.iter().filter(|t| t.phrase == p).collect();
        let (Some(first), Some(last)) = (mine.first(), mine.last()) else {
            continue;
        };
        cues.push(SpeechCue {
            time: first.start,
            kind: CueKind::PhraseStart,
            strength: 1.0,
        });
        // Each word's stressed vowel, and how much weight it has.
        let last_content = phrase.words.iter().rposition(|word| !word.function);
        let mut words: Vec<(usize, f64, f64, f32)> = Vec::new(); // (word, start, end, weight)
        for (w, word) in phrase.words.iter().enumerate() {
            let vowel = mine
                .iter()
                .filter(|t| t.word == w && t.phone.is_vowel())
                .max_by_key(|t| match t.phone.stress {
                    Some(1) => 3,
                    Some(2) => 2,
                    _ => 1,
                });
            let Some(vowel) = vowel else { continue };
            let mut weight = if word.function { 0.1 } else { 0.45 };
            if Some(w) == last_content {
                weight += 0.25;
            }
            if word.marked {
                weight += 0.6;
            }
            if phrase.end == PhraseEnd::Exclaim {
                weight += 0.1;
            }
            words.push((w, vowel.start, vowel.end, weight));
        }
        if let Some(prosody) = prosody.filter(|p| !p.is_empty()) {
            let peaks: Vec<(f32, f32)> = words.iter().map(|w| prosody.peak(w.1, w.2)).collect();
            let mean_loud = peaks.iter().map(|p| p.0).sum::<f32>() / peaks.len().max(1) as f32;
            let mut pitches: Vec<f32> = peaks.iter().map(|p| p.1).filter(|p| *p > 0.0).collect();
            pitches.sort_by(f32::total_cmp);
            let median = pitches.get(pitches.len() / 2).copied().unwrap_or(0.0);
            for (word, (loud, pitch)) in words.iter_mut().zip(peaks) {
                let louder = ((loud - mean_loud) / 6.0).clamp(-0.5, 0.6);
                let higher = if pitch > 0.0 && median > 0.0 {
                    ((12.0 * (pitch / median).log2()) / 4.0).clamp(-0.5, 0.6)
                } else {
                    0.0
                };
                word.3 += louder * 0.5 + higher * 0.5;
            }
        }
        let strongest = words.iter().copied().max_by(|a, b| a.3.total_cmp(&b.3));
        let mut chosen: Vec<(f64, f32)> = Vec::new();
        if let Some(top) = strongest.filter(|top| top.3 >= 0.5) {
            chosen.push((top.1, top.3));
        }
        let long = phrase.words.len() >= 6;
        for &(w, start, _, weight) in &words {
            let marked = phrase.words[w].marked;
            let second = long && weight >= 0.75;
            let far = chosen.iter().all(|c| (c.0 - start).abs() > 0.45);
            if (marked || second) && far {
                chosen.push((start, weight));
            }
        }
        for (time, weight) in chosen {
            cues.push(SpeechCue {
                time,
                kind: CueKind::Emphasis,
                strength: ((weight - 0.3) / 0.9).clamp(0.15, 1.0),
            });
        }
        let question = phrase.end == PhraseEnd::Question
            || prosody.is_some_and(|prosody| rises(prosody, last.end));
        cues.push(SpeechCue {
            time: last.end,
            kind: if question {
                CueKind::Question
            } else {
                CueKind::PhraseEnd
            },
            strength: 1.0,
        });
    }
    cues.sort_by(|a, b| a.time.total_cmp(&b.time));
    cues
}

/// Whether the voice rises at the end of a phrase ending at `end` (more
/// than 3 semitones over its last 0.4 s): asked, not told.
fn rises(prosody: &Prosody, end: f64) -> bool {
    let voiced: Vec<f32> = (prosody.frame(end - 0.4)..=prosody.frame(end))
        .map(|f| prosody.pitch[f])
        .filter(|p| *p > 0.0)
        .collect();
    if voiced.len() < 6 {
        return false;
    }
    let third = voiced.len() / 3;
    let early = voiced[..third].iter().sum::<f32>() / third as f32;
    let late = voiced[voiced.len() - third..].iter().sum::<f32>() / third as f32;
    12.0 * (late / early).log2() > 3.0
}

/// The mood that has a line said in the mood its words read in, phrase by
/// phrase ([`crate::line_mood`]): the face follows what it says.
pub const AUTO_MOOD: &str = "Auto";

/// The mood of `clip` at `time`: its mood change then, or its mood.
pub fn mood_at(clip: &LipSync, time: f64) -> &str {
    clip.moods
        .iter()
        .rev()
        .find(|key| key.time <= time)
        .map_or(clip.mood.as_str(), |key| key.mood.as_str())
}

/// How a line is said, for [`speak`].
#[derive(Clone, Debug, PartialEq)]
pub struct SpeakOptions {
    /// An expression the line is said in (`Happy`, `Angry`...), empty for
    /// none, or [`AUTO_MOOD`] for the mood its words read in.
    pub mood: String,
    /// How much the mood shows, 0 to 1.
    pub mood_weight: f32,
    /// Speaking rate for a typed line (1 normal).
    pub rate: f64,
    /// How wide the mouth opens, 0.5 to 1.5 (1 normal): a whisper is
    /// smaller, a shout bigger.
    pub articulation: f32,
}

impl Default for SpeakOptions {
    fn default() -> Self {
        Self {
            mood: String::new(),
            mood_weight: 0.5,
            rate: 1.0,
            articulation: 1.0,
        }
    }
}

/// A lip sync for `text`, from a recording of it (`audio`: mono samples
/// and their rate) when given, else timed as typed. Each mouth shape is
/// as wide as its sound was said (stressed vowels widest; with a
/// recording, by its loudness), and the line's cues are kept for the face.
/// With a recording and no text, the mouth follows the recording alone
/// ([`crate::lip_sync::lip_sync_from_audio`]) and emphasis comes from its
/// loudest moments.
pub fn speak(text: &str, audio: Option<(&[f32], u32)>, options: &SpeakOptions) -> LipSync {
    let phrases = read_line(text);
    let prosody = audio.map(|(samples, rate)| Prosody::of(samples, rate));
    let duration_of_audio = audio.map(|(samples, rate)| samples.len() as f64 / rate.max(1) as f64);
    if phrases.is_empty() {
        let mut lip = match audio {
            Some((samples, rate)) => crate::lip_sync::lip_sync_from_audio(samples, rate),
            None => LipSync::default(),
        };
        if let Some(prosody) = &prosody {
            lip.cues = loudness_cues(prosody);
        }
        lip.mood = options.mood.clone();
        lip.mood_weight = options.mood_weight.clamp(0.0, 1.0);
        return lip;
    }
    let typed = time_line(&phrases, options.rate);
    let timed = match &prosody {
        Some(prosody) => align(&typed, prosody),
        None => typed,
    };
    let cues = speech_cues(&phrases, &timed, prosody.as_ref());
    let (mood, moods) = if options.mood.trim().eq_ignore_ascii_case(AUTO_MOOD) {
        read_moods(&phrases, &timed)
    } else {
        (options.mood.clone(), Vec::new())
    };
    let end = timed.last().map_or(0.0, |last| last.end);
    let duration = duration_of_audio.unwrap_or(end + 0.15).max(end);
    let mut keys: Vec<VisemeKey> = Vec::new();
    let articulation = options.articulation.clamp(0.3, 1.6);
    let mut until = 0.0f64;
    for phone in &timed {
        if phone.start > until + 0.04 || (keys.is_empty() && phone.start > 0.0) {
            keys.push(VisemeKey {
                time: until,
                viseme: "Silence".into(),
                weight: 1.0,
            });
        }
        let index = phoneme_viseme(&phone.phone.name).unwrap_or(0);
        let mut weight = match phone.phone.stress {
            Some(1) => 1.0,
            Some(2) => 0.85,
            Some(_) => 0.7,
            None => 0.9,
        } * articulation;
        if let Some(prosody) = &prosody {
            let (loud, _) = prosody.peak(phone.start, phone.end.max(phone.start + 0.01));
            // 0 dB (the loudest) full, -24 dB about two thirds.
            weight *= (1.0 + loud / 70.0).clamp(0.55, 1.0);
        }
        let weight = (weight.clamp(0.0, 1.0) * 100.0).round() / 100.0;
        match keys.last_mut() {
            Some(last) if last.viseme == VISEMES[index].name && phone.start - last.time < 0.25 => {
                last.weight = last.weight.max(weight);
            }
            _ => keys.push(VisemeKey {
                time: (phone.start * 1000.0).round() / 1000.0,
                viseme: VISEMES[index].name.to_owned(),
                weight,
            }),
        }
        until = phone.end;
    }
    if until < duration && !keys.is_empty() {
        keys.push(VisemeKey {
            time: (until * 1000.0).round() / 1000.0,
            viseme: "Silence".into(),
            weight: 1.0,
        });
    }
    LipSync {
        duration,
        visemes: keys,
        text: text.trim().to_owned(),
        mood,
        mood_weight: options.mood_weight.clamp(0.0, 1.0),
        moods,
        cues: cues
            .into_iter()
            .map(|mut cue| {
                cue.time = (cue.time * 1000.0).round() / 1000.0;
                cue.strength = (cue.strength * 100.0).round() / 100.0;
                cue
            })
            .collect(),
        ..LipSync::default()
    }
}

/// The mood a line's words read in overall, and where it changes: a key
/// at the start of each phrase whose mood differs from the one before
/// (none when the line reads in one mood throughout).
fn read_moods(phrases: &[Phrase], timed: &[TimedPhone]) -> (String, Vec<MoodKey>) {
    let Some(line) = crate::line_mood::line_mood(phrases) else {
        return (String::new(), Vec::new());
    };
    let mut keys: Vec<MoodKey> = Vec::new();
    for (index, read) in crate::line_mood::phrase_moods(phrases)
        .into_iter()
        .enumerate()
    {
        let Some(start) = timed.iter().find(|phone| phone.phrase == index) else {
            continue;
        };
        let (mood, weight) = read.map_or(("", 1.0), |read| (read.mood, read.strength));
        let weight = (weight.clamp(0.0, 1.0) * 100.0).round() / 100.0;
        if keys
            .last()
            .is_some_and(|last| last.mood == mood && (last.weight - weight).abs() < 0.2)
        {
            continue;
        }
        keys.push(MoodKey {
            time: (start.start * 1000.0).round() / 1000.0,
            mood: mood.to_owned(),
            weight,
        });
    }
    // One mood all through needs no changes.
    if keys.iter().all(|key| key.mood == line.mood) && keys.len() <= 1 {
        keys.clear();
    }
    (line.mood.to_owned(), keys)
}

/// How a script's typed line (`FaceControls:Say`) is named where a lip
/// sync's path goes: `say:` then the mood, the rate and the words, split
/// by `|`. Every machine makes the same lip sync from the same name, so a
/// line said on the server plays the same on every player's screen.
pub const SAY_PREFIX: &str = "say:";

/// The name [`said_line`] reads back.
pub fn say_path(text: &str, mood: &str, rate: f64) -> String {
    let clean = |part: &str| part.replace('|', " ");
    format!(
        "{SAY_PREFIX}{}|{rate}|{}",
        clean(mood.trim()),
        clean(text.trim())
    )
}

/// The lip sync a `say:` name ([`say_path`]) stands for, or `None` for any
/// other path.
pub fn said_line(path: &str) -> Option<LipSync> {
    let rest = path.strip_prefix(SAY_PREFIX)?;
    let mut parts = rest.splitn(3, '|');
    let mood = parts.next()?.to_owned();
    let rate = parts
        .next()?
        .parse::<f64>()
        .ok()
        .filter(|r| r.is_finite())?;
    let text = parts.next()?;
    let options = SpeakOptions {
        mood,
        rate: rate.clamp(0.25, 4.0),
        ..SpeakOptions::default()
    };
    Some(speak(text, None, &options))
}

/// Cues from a recording alone: phrases between pauses of 0.25 s or more,
/// and the loudest moment of each as its emphasis.
fn loudness_cues(prosody: &Prosody) -> Vec<SpeechCue> {
    let mut cues = Vec::new();
    let quiet = |f: usize| prosody.loudness[f] < -35.0;
    let gap = (0.25 / Prosody::HOP) as usize;
    let mut f = 0;
    while f < prosody.len() {
        if quiet(f) {
            f += 1;
            continue;
        }
        let start = f;
        let mut end = f;
        let mut silent = 0;
        while f < prosody.len() && silent < gap {
            if quiet(f) {
                silent += 1;
            } else {
                silent = 0;
                end = f;
            }
            f += 1;
        }
        let loudest = (start..=end)
            .max_by(|&a, &b| prosody.loudness[a].total_cmp(&prosody.loudness[b]))
            .unwrap_or(start);
        let time = |f: usize| f as f64 * Prosody::HOP;
        cues.push(SpeechCue {
            time: time(start),
            kind: CueKind::PhraseStart,
            strength: 1.0,
        });
        if end - start > 20 {
            cues.push(SpeechCue {
                time: time(loudest),
                kind: CueKind::Emphasis,
                strength: 0.6,
            });
        }
        let kind = if rises(prosody, time(end)) {
            CueKind::Question
        } else {
            CueKind::PhraseEnd
        };
        cues.push(SpeechCue {
            time: time(end + 1),
            kind,
            strength: 1.0,
        });
    }
    cues
}

/// What a line's cues and mood do to the brows and head at a moment:
/// filled into the face's procedural accent, over its own idle motion.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpeechAccent {
    /// Both brows' raise (negative lowers them), control units.
    pub brow_raise: f32,
    /// The inner brows' lift (worry, pleading), control units.
    pub brow_inner: f32,
    /// Head nod, degrees (positive tips the chin down).
    pub head_pitch: f32,
    /// Head tilt to the side, degrees.
    pub head_roll: f32,
}

/// How a mood marks a stressed word.
#[derive(Clone, Copy, Debug, PartialEq)]
struct AccentStyle {
    raise: f32,
    inner: f32,
    nod: f32,
    tilt: f32,
}

fn accent_style(mood: &str) -> AccentStyle {
    let style = |raise, inner, nod, tilt| AccentStyle {
        raise,
        inner,
        nod,
        tilt,
    };
    match mood.trim().to_ascii_lowercase().as_str() {
        "angry" | "determined" | "menacing" | "frustrated" | "resolute" | "contempt" => {
            style(-0.35, 0.0, 4.0, 0.0)
        }
        "sad" | "worried" | "pleading" | "grief" | "guilty" | "disappointed" | "crying" => {
            style(0.1, 0.45, 1.5, 1.5)
        }
        "fearful" | "terrified" | "paranoid" | "scared" | "shocked" => style(0.35, 0.35, 1.0, 0.0),
        "happy" | "excited" | "proud" | "laughing" | "relieved" => style(0.4, 0.0, 3.0, 1.0),
        "surprised" | "awestruck" | "disbelief" => style(0.55, 0.1, 1.5, 0.0),
        "suspicious" | "skeptical" | "sneaky" | "smirk" => style(0.3, 0.0, 2.0, 2.5),
        "bored" | "exhausted" | "sleepy" | "dazed" => style(0.1, 0.0, 1.0, 0.0),
        "thoughtful" | "concentrating" | "confused" => style(0.25, 0.15, 1.5, 2.0),
        _ => style(0.3, 0.05, 2.5, 0.5),
    }
}

/// 0 before `from`, rising to 1 over `rise`, holding `hold`, falling to 0
/// over `fall` seconds.
fn envelope(t: f64, from: f64, rise: f64, hold: f64, fall: f64) -> f32 {
    let x = t - from;
    let eased = |v: f64| {
        let v = v.clamp(0.0, 1.0);
        v * v * (3.0 - 2.0 * v)
    };
    let value = if x < 0.0 {
        0.0
    } else if x < rise {
        eased(x / rise)
    } else if x < rise + hold {
        1.0
    } else {
        1.0 - eased((x - rise - hold) / fall)
    };
    value as f32
}

impl SpeechAccent {
    /// The accent at `time` seconds into a line with `cues`, said in
    /// `mood`, by `amount` (0 none, 1 normal, up to 2 strong).
    pub fn at(cues: &[SpeechCue], mood: &str, time: f64, amount: f32) -> Self {
        let style = accent_style(mood);
        let mut accent = Self::default();
        let amount = amount.clamp(0.0, 2.0);
        if amount == 0.0 {
            return accent;
        }
        for cue in cues {
            if (cue.time - time).abs() > 1.5 {
                continue;
            }
            let s = cue.strength.clamp(0.0, 1.0);
            match cue.kind {
                CueKind::Emphasis => {
                    // The brows lift just before the word and settle after.
                    let brow = envelope(time, cue.time - 0.15, 0.12, 0.12, 0.35) * s;
                    accent.brow_raise += style.raise * brow;
                    accent.brow_inner += style.inner * brow;
                    // The head dips on the beat and comes back a little past.
                    let down = envelope(time, cue.time - 0.1, 0.1, 0.03, 0.25);
                    let back = envelope(time, cue.time + 0.2, 0.15, 0.0, 0.35);
                    accent.head_pitch += style.nod * s * (down - 0.3 * back);
                    accent.head_roll +=
                        style.tilt * s * 0.5 * envelope(time, cue.time - 0.2, 0.2, 0.2, 0.6);
                }
                CueKind::Question => {
                    // Asking: brows up and the head tilts over the last
                    // words, held a moment for the answer.
                    let ask = envelope(time, cue.time - 0.45, 0.3, 0.5, 0.6);
                    accent.brow_raise += (style.raise.abs().max(0.25)) * 0.8 * ask;
                    accent.head_roll += (style.tilt + 2.0) * ask;
                    accent.head_pitch -= 1.0 * ask;
                }
                CueKind::PhraseEnd => {
                    // A small settle of the head as a statement ends.
                    accent.head_pitch += 1.0 * envelope(time, cue.time - 0.2, 0.2, 0.1, 0.5);
                }
                CueKind::PhraseStart => {}
            }
        }
        accent.brow_raise *= amount;
        accent.brow_inner *= amount;
        accent.head_pitch *= amount;
        accent.head_roll *= amount;
        accent
    }
}

#[cfg(test)]
mod tests;
