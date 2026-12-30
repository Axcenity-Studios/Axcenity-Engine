//! Lip sync (facial animation F5): a line's visemes over time
//! ([`LipSync`]) blended into a face's Dialogue layer through a viseme
//! map, and lip syncs made offline from phoneme timings or from a
//! recording.
//!
//! Each viseme key lasts until the next one. Neighbours cross-fade over
//! the face's `LipSyncSmoothing` seconds, centred `LipSyncAnticipation`
//! seconds before each key's time (mouths move before the sound comes),
//! and the weights always add up to 1 while the line plays, fading to 0
//! (the face's other layers) before the first key and after the end. A
//! key's weight says how much of its viseme there is over Silence.

use std::sync::OnceLock;

use axcenity_assets::{LipSync, VisemeKey, VisemeMap, VisemeMaps};
use axcenity_core::face::{FACE_CONTROLS, VISEMES, face_control, viseme};

use crate::face_play::LayerValues;

/// The built-in viseme map (`faces/visemes/default.visemes.json`).
pub fn default_viseme_map() -> &'static VisemeMap {
    static MAP: OnceLock<VisemeMap> = OnceLock::new();
    MAP.get_or_init(|| {
        VisemeMap::from_json(include_str!("../faces/visemes/default.visemes.json"))
            .expect("the built-in viseme map")
    })
}

/// The viseme map `name` names: the project's (by name or path), else the
/// built-in one for `""` or `"default"`.
pub fn find_viseme_map<'a>(project: &'a VisemeMaps, name: &str) -> Option<&'a VisemeMap> {
    let name = name.trim();
    let wanted = if name.is_empty() { "default" } else { name };
    match project.find(wanted) {
        Some((_, map)) => Some(map),
        None if wanted.eq_ignore_ascii_case("default") => Some(default_viseme_map()),
        None => None,
    }
}

/// A viseme map ready to blend: the controls it moves, and each viseme's
/// value for each of them (the jaw's share taken out of `Mouth_Open`).
#[derive(Clone, Debug, PartialEq)]
pub struct CompiledVisemes {
    /// Indices in `FACE_CONTROLS`.
    pub controls: Vec<usize>,
    /// By viseme (in `VISEMES` order), then by `controls`.
    pub values: Vec<Vec<f32>>,
}

impl CompiledVisemes {
    /// Compiles `map`. What doesn't fit (an unknown viseme or control) is
    /// left out and said in the problems.
    pub fn new(map: &VisemeMap) -> (Self, Vec<String>) {
        let mut problems = Vec::new();
        let mut controls = Vec::new();
        let mut set: Vec<Vec<(usize, f32)>> = vec![Vec::new(); VISEMES.len()];
        for (name, values) in &map.visemes {
            let Some(index) = viseme(name) else {
                problems.push(format!(
                    "`{name}` isn't a viseme (Silence, AI, E, O, U, FV, L, MBP, WQ, TH, TDN or KG)"
                ));
                continue;
            };
            for (control, &value) in values {
                let Some(control) = face_control(control) else {
                    problems.push(format!("`{control}` (in `{name}`) isn't a face control"));
                    continue;
                };
                set[index].push((control, value.clamp(0.0, 1.0)));
                if !controls.contains(&control) {
                    controls.push(control);
                }
            }
        }
        let share = map.jaw_share.clamp(0.0, 1.0);
        let (mouth, jaw) = (
            face_control("Mouth_Open").expect("standard"),
            face_control("Jaw_Open").expect("standard"),
        );
        if share > 0.0 && controls.contains(&mouth) && !controls.contains(&jaw) {
            controls.push(jaw);
        }
        controls.sort_unstable();
        let values = set
            .iter()
            .map(|pairs| {
                let mut row: Vec<f32> = controls
                    .iter()
                    .map(|control| {
                        pairs
                            .iter()
                            .find(|(c, _)| c == control)
                            .map_or(0.0, |(_, value)| *value)
                    })
                    .collect();
                if share > 0.0
                    && let (Some(m), Some(j)) = (
                        controls.iter().position(|&c| c == mouth),
                        controls.iter().position(|&c| c == jaw),
                    )
                {
                    let open = row[m];
                    row[m] = open * (1.0 - share);
                    row[j] = (row[j] + open * share).min(1.0);
                }
                row
            })
            .collect();
        (Self { controls, values }, problems)
    }

    /// The Dialogue layer for `weights` (one per viseme), all of it
    /// counting `amount` (0 to 1).
    pub(crate) fn layer(&self, weights: &[f32; 12], amount: f32) -> LayerValues {
        let mut layer = LayerValues::empty();
        let total: f32 = weights.iter().sum::<f32>().min(1.0) * amount.clamp(0.0, 1.0);
        if total <= 0.0 {
            return layer;
        }
        let scale = amount.clamp(0.0, 1.0);
        for (slot, &control) in self.controls.iter().enumerate() {
            let value: f32 = weights
                .iter()
                .zip(&self.values)
                .map(|(weight, row)| weight * row[slot])
                .sum();
            layer.value[control] = value * scale;
            layer.cover[control] = total;
        }
        layer
    }

    /// The Dialogue layer for `lip_sync` at `time`, in `timing`'s style,
    /// all of it counting `amount` (0 to 1).
    pub(crate) fn sample(
        &self,
        lip_sync: &LipSync,
        time: f64,
        timing: LipTiming,
        amount: f32,
    ) -> LayerValues {
        match timing.style {
            LipStyle::Simple => self.layer(&viseme_weights(lip_sync, time, timing), amount),
            LipStyle::Natural => {
                let (values, present) = self.natural(lip_sync, time, timing);
                let mut layer = LayerValues::empty();
                let cover = present * amount.clamp(0.0, 1.0);
                if cover <= 0.0 {
                    return layer;
                }
                for (slot, &control) in self.controls.iter().enumerate() {
                    layer.value[control] = values[slot] * cover;
                    layer.cover[control] = cover;
                }
                layer
            }
        }
    }

    /// The controls' values (in `controls` order) at `time` into
    /// `lip_sync`, and how much the line is there (0 before it and after
    /// it, 1 while it's said). Each articulator ([`DOMINANCE`]) takes
    /// each key's shape by how much that key insists on it and how near it
    /// is, so the mouth flows through sounds instead of stepping, and a
    /// key's weight says how wide its shape is said. An M, B or P closes
    /// the jaw and lips whatever its neighbours do, an F or V brings the
    /// jaw nearly shut and lifts the lower lip, and an "oo" or a "w"
    /// rounds the lips fully, as a real mouth must to make them.
    pub fn natural(&self, lip_sync: &LipSync, time: f64, timing: LipTiming) -> (Vec<f32>, f32) {
        let keys = &lip_sync.visemes;
        let mut values = vec![0.0f32; self.controls.len()];
        let Some(first) = keys.first() else {
            return (values, 0.0);
        };
        let width = timing.smoothing.max(0.0);
        let early = timing.anticipation;
        let scale = (timing.smoothing / 0.06).clamp(0.1, 5.0);
        let end_of_line = lip_sync.duration.max(keys.last().map_or(0.0, |k| k.time));
        let present = (ramp(time - (first.time - early), width.max(0.04))
            - ramp(time - (end_of_line - early), width.max(0.04)))
        .clamp(0.0, 1.0) as f32;
        if present <= 0.0 {
            return (values, 0.0);
        }
        let groups: Vec<usize> = self
            .controls
            .iter()
            .map(|&control| Articulator::of(FACE_CONTROLS[control].name).slot())
            .collect();
        let mbp = viseme("MBP").expect("standard");
        let fv = viseme("FV").expect("standard");
        let (u, wq) = (
            viseme("U").expect("standard"),
            viseme("WQ").expect("standard"),
        );
        let (tdn, kg) = (
            viseme("TDN").expect("standard"),
            viseme("KG").expect("standard"),
        );
        // How much an S, T, D or N, and a K or G, hold the teeth together now.
        let (mut teeth_tdn, mut teeth_kg) = (0.0f32, 0.0f32);
        // How much an "oo" and a "w" hold the lips round now.
        let (mut round_u, mut round_wq) = (0.0f32, 0.0f32);
        let mut sums = vec![0.0f32; self.controls.len()];
        let mut totals = [0.0f32; 5];
        let (mut closed, mut nearly_closed) = (0.0f32, 0.0f32);
        // How much a pause holds the mouth at rest now.
        let mut rest = 0.0f32;
        for (index, key) in keys.iter().enumerate() {
            let start = key.time - early;
            let end = keys.get(index + 1).map_or(end_of_line, |next| next.time) - early;
            let said = viseme(&key.viseme).unwrap_or(0);
            if time < start - 1.0 || time > end + 1.0 {
                continue;
            }
            let weight = key.weight.clamp(0.0, 1.0);
            for group in 0..5 {
                let distance = if time < start {
                    (start - time) / (REACH_BEFORE[group] * scale)
                } else if time > end {
                    (time - end) / (REACH_AFTER[group] * scale)
                } else {
                    0.0
                };
                if distance > 8.0 {
                    continue;
                }
                let dominance = DOMINANCE[said][group] * (-distance).exp() as f32;
                totals[group] += dominance;
                for (slot, &g) in groups.iter().enumerate() {
                    if g == group {
                        sums[slot] += dominance * self.values[said][slot] * weight;
                    }
                }
            }
            // A pause of 0.2 s or more rests the mouth through it, the
            // next sound's shape coming in only in its last 0.12 s: the
            // lips started to round for a "w" over the whole half second
            // of quiet before it.
            if said == 0 && end - start >= 0.2 {
                let (from, to) = (start + 0.08, end - 0.12);
                let outside = (from - time).max(time - to).max(0.0);
                rest = rest.max((-(outside / 0.04).powi(2)).exp() as f32);
            }
            // How shut a closing sound holds the mouth: fully through the
            // middle of its stretch, easing off over 25 ms either side.
            if said == tdn || said == kg {
                let length = end - start;
                let (core_from, core_to) = (start + length * 0.2, end - length * 0.2);
                let outside = (core_from - time).max(time - core_to).max(0.0);
                let held = (-(outside / 0.03).powi(2)).exp() as f32 * weight;
                if said == tdn {
                    teeth_tdn = teeth_tdn.max(held);
                } else {
                    teeth_kg = teeth_kg.max(held);
                }
            }
            if said == mbp || said == fv || said == u || said == wq {
                let length = end - start;
                let (core_from, core_to) = (start + length * 0.15, end - length * 0.15);
                let outside = (core_from - time).max(time - core_to).max(0.0);
                let shut = (-(outside / 0.025).powi(2)).exp() as f32 * weight.max(0.6);
                if said == mbp {
                    closed = closed.max(shut);
                } else if said == fv {
                    nearly_closed = nearly_closed.max(shut);
                } else if said == u {
                    round_u = round_u.max(shut);
                } else {
                    round_wq = round_wq.max(shut);
                }
            }
        }
        for (slot, value) in values.iter_mut().enumerate() {
            let total = totals[groups[slot]];
            if total > 0.0 {
                *value = sums[slot] / total;
            }
            let name = FACE_CONTROLS[self.controls[slot]].name;
            if groups[slot] == Articulator::Jaw.slot() {
                *value *= (1.0 - 0.92 * closed) * (1.0 - 0.6 * nearly_closed);
                // An S, T, D or N brings the teeth nearly together in its
                // own stretch, a K or G partly, between open vowels too.
                *value *=
                    (1.0 - TEETH_TOGETHER.0 * teeth_tdn) * (1.0 - TEETH_TOGETHER.1 * teeth_kg);
                // An "oo" or a "w" is said through a small round hole, the
                // jaw nearly shut whatever the vowels around it open.
                let round = round_u.max(round_wq);
                *value = value.min(
                    (1.0 - round) * *value
                        + round * self.values[u][slot].max(self.values[wq][slot]) * 1.5,
                );
            }
            if name.starts_with("Lower_Lip_Lower") || name.starts_with("Upper_Lip_Raise") {
                *value *= 1.0 - closed;
            }
            // Pushing the lips forward parts them a little, so an M
            // between "oo"s keeps their narrowing but not all their pout:
            // it left a dark gap in the middle of a closed mouth.
            if name == "Mouth_Pucker" {
                *value *= 1.0 - 0.75 * closed;
            }
            // The lips' own shape for a closing sound holds whatever the
            // sounds around it do: an M between "oo"s still presses the
            // lips together, an F still lifts the lower lip to the teeth.
            if groups[slot] == Articulator::Lips.slot() {
                *value = value
                    .max(closed * self.values[mbp][slot])
                    .max(nearly_closed * self.values[fv][slot])
                    // An "oo" or "w" keeps its corners pressed shut.
                    .max(round_u * self.values[u][slot])
                    .max(round_wq * self.values[wq][slot]);
            }
            // Nor do the lips spread then, whatever the vowel after it
            // ("We" spread a "w" into a wide crescent).
            if groups[slot] == Articulator::Spread.slot() {
                *value *= 1.0 - 0.8 * round_u.max(round_wq);
            }
            // And an "oo" or a "w" rounds them as far as its own shape.
            if groups[slot] == Articulator::Round.slot() {
                *value = value
                    .max(round_u * self.values[u][slot])
                    .max(round_wq * self.values[wq][slot]);
            }
            *value = (*value * (1.0 - rest)).clamp(0.0, 1.0);
        }
        (values, present)
    }

    /// Sets `controls` (one per standard control) to what `lip_sync` has
    /// at `time` in `timing`'s style, as the Dialogue layer covers the
    /// layers under it.
    pub fn apply_at(&self, lip_sync: &LipSync, time: f64, timing: LipTiming, controls: &mut [f32]) {
        let layer = self.sample(lip_sync, time, timing, 1.0);
        for ((control, value), cover) in controls.iter_mut().zip(&layer.value).zip(&layer.cover) {
            *control = *control * (1.0 - cover) + value;
        }
    }

    /// Sets `controls` (one per standard control) to what `weights` (one
    /// per viseme) say, as the Dialogue layer covers the layers under it.
    pub fn apply(&self, weights: &[f32; 12], controls: &mut [f32]) {
        let layer = self.layer(weights, 1.0);
        for ((control, value), cover) in controls.iter_mut().zip(&layer.value).zip(&layer.cover) {
            *control = *control * (1.0 - cover) + value;
        }
    }
}

/// How lip sync keys blend.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LipTiming {
    /// Seconds a cross-fade between neighbours takes.
    pub smoothing: f64,
    /// Seconds before its time a key's cross-fade is centred.
    pub anticipation: f64,
    pub style: LipStyle,
}

impl Default for LipTiming {
    fn default() -> Self {
        Self {
            smoothing: 0.06,
            anticipation: 0.04,
            style: LipStyle::Natural,
        }
    }
}

/// How a lip sync's mouth shapes run into each other (a FaceControls'
/// `LipSyncStyle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LipStyle {
    /// Like a real mouth: the jaw, the lips' rounding and spreading, their
    /// closing and the tongue each follow the sounds that need them most
    /// and coast through the rest (lips round early for an "oo", stay as
    /// the vowel has them through a T or K), and an M, B or P always
    /// closes the lips ([`CompiledVisemes::natural`]).
    #[default]
    Natural,
    /// Each shape cross-fades into the next over `smoothing` seconds
    /// ([`viseme_weights`]), as lip syncs played before speech came.
    Simple,
}

impl LipStyle {
    /// From a `LipSyncStyle` property: `Simple`, else Natural.
    pub fn from_name(name: &str) -> Self {
        if name.trim().eq_ignore_ascii_case("simple") {
            Self::Simple
        } else {
            Self::Natural
        }
    }
}

/// The parts of a mouth that move apart from each other in speech, each
/// with its own say over which sound shapes it ([`CompiledVisemes::natural`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Articulator {
    Jaw,
    Round,
    Spread,
    Lips,
    Tongue,
}

impl Articulator {
    fn of(control: &str) -> Self {
        match control {
            "Jaw_Open" | "Mouth_Open" | "Jaw_Forward" => Self::Jaw,
            "Mouth_Pucker" | "Mouth_Narrow" | "Mouth_Funnel" => Self::Round,
            c if c.starts_with("Mouth_Wide")
                || c.starts_with("Lip_Corner_Pull")
                || c.starts_with("Mouth_Smile") =>
            {
                Self::Spread
            }
            c if c.starts_with("Tongue") => Self::Tongue,
            _ => Self::Lips,
        }
    }

    fn slot(self) -> usize {
        self as usize
    }
}

/// How much each viseme insists on each articulator (jaw, rounding,
/// spreading, lips, tongue), in `VISEMES` order: an M, B or P must close
/// the lips, an "oo" must round them, an L or TH needs only the tongue and
/// leaves the lips to the vowels around it (after Cohen and Massaro's
/// dominance model of coarticulation). An S, T, D or N holds the jaw
/// nearly shut (the teeth all but meet for an S), a K or G a little less:
/// at a third of their pull on the jaw, the vowels around them held the
/// mouth open from one word to the next.
const DOMINANCE: [[f32; 5]; 12] = [
    [0.35, 0.35, 0.35, 0.35, 0.35], // Silence
    [1.0, 0.4, 0.6, 0.5, 0.2],      // AI
    [0.7, 0.4, 0.9, 0.5, 0.2],      // E
    [0.8, 0.9, 0.5, 0.5, 0.2],      // O
    [0.5, 1.0, 0.9, 0.5, 0.2],      // U
    [0.6, 0.2, 0.3, 1.0, 0.1],      // FV
    [0.5, 0.15, 0.2, 0.2, 1.0],     // L
    [0.9, 0.3, 0.3, 1.0, 0.1],      // MBP
    [0.5, 1.0, 0.9, 0.6, 0.2],      // WQ
    [0.6, 0.15, 0.2, 0.4, 1.0],     // TH
    [0.7, 0.1, 0.15, 0.15, 0.8],    // TDN
    [0.5, 0.1, 0.15, 0.15, 0.6],    // KG
];

/// How much of the jaw's opening an S, T, D or N, and a K or G, take
/// back in the middle of their own stretch (as an M, B or P closes it):
/// the dominance alone left the jaw at three quarters open for an S
/// between two open vowels.
const TEETH_TOGETHER: (f32, f32) = (0.5, 0.3);

/// How long (seconds, at the default 0.06 s smoothing) each articulator
/// moves toward a sound before it (anticipation) and lingers after it:
/// lips round well ahead of an "oo".
const REACH_BEFORE: [f64; 5] = [0.06, 0.14, 0.08, 0.05, 0.05];
const REACH_AFTER: [f64; 5] = [0.07, 0.1, 0.08, 0.05, 0.05];

/// 0 well before `x`, 1 well after, eased over `width` seconds centred
/// on 0.
fn ramp(x: f64, width: f64) -> f64 {
    if width <= 0.0 {
        return if x >= 0.0 { 1.0 } else { 0.0 };
    }
    let t = (x / width + 0.5).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Each viseme's weight at `time` seconds into `lip_sync`: they add up to
/// 1 while it's said, and to 0 before and after. Unknown visemes count as
/// Silence.
pub fn viseme_weights(lip_sync: &LipSync, time: f64, timing: LipTiming) -> [f32; 12] {
    let mut weights = [0.0f32; 12];
    let keys = &lip_sync.visemes;
    let width = timing.smoothing.max(0.0);
    let early = timing.anticipation;
    for (index, key) in keys.iter().enumerate() {
        let start = key.time - early;
        let end = keys
            .get(index + 1)
            .map_or(lip_sync.duration.max(key.time), |next| next.time)
            - early;
        if time < start - width || time > end + width {
            continue;
        }
        let present = (ramp(time - start, width) - ramp(time - end, width)) as f32;
        if present <= 0.0 {
            continue;
        }
        let said = viseme(&key.viseme).unwrap_or(0);
        let weight = key.weight.clamp(0.0, 1.0);
        weights[said] += present * weight;
        weights[0] += present * (1.0 - weight);
    }
    weights
}

/// The viseme a phoneme looks like: ARPAbet (as CMUdict and most aligners
/// write them, stress digits allowed: `AA1`, `IY0`) or a viseme's own
/// name; pauses (`sil`, `sp`, `pau`, empty) are Silence.
pub fn phoneme_viseme(phoneme: &str) -> Option<usize> {
    let plain: String = phoneme
        .trim()
        .chars()
        .filter(|c| !c.is_ascii_digit())
        .collect::<String>()
        .to_ascii_uppercase();
    let name = match plain.as_str() {
        "" | "SIL" | "SP" | "PAU" | "SPN" => "Silence",
        "AA" | "AH" | "AY" | "AW" | "HH" => "AI",
        "AE" | "EH" | "EY" | "IH" | "IY" | "Y" | "ER" => "E",
        "AO" | "OW" | "OY" => "O",
        "UH" | "UW" => "U",
        "F" | "V" => "FV",
        "L" => "L",
        "M" | "B" | "P" => "MBP",
        "W" | "R" => "WQ",
        "TH" | "DH" => "TH",
        "T" | "D" | "N" | "S" | "Z" | "SH" | "ZH" | "CH" | "JH" => "TDN",
        "K" | "G" | "NG" => "KG",
        _ => return viseme(phoneme),
    };
    viseme(name)
}

/// A lip sync from phoneme timings (`(start, end, phoneme)` in seconds, as
/// a forced aligner or a dialogue tool gives them): one key per phoneme,
/// Silence in the gaps, neighbours that look the same merged. Unknown
/// phonemes are returned beside it.
pub fn lip_sync_from_phonemes(
    phonemes: &[(f64, f64, String)],
    duration: f64,
) -> (LipSync, Vec<String>) {
    let mut unknown = Vec::new();
    let mut keys: Vec<VisemeKey> = Vec::new();
    let push = |keys: &mut Vec<VisemeKey>, time: f64, index: usize| {
        if keys
            .last()
            .is_some_and(|last| viseme(&last.viseme) == Some(index))
        {
            return;
        }
        keys.push(VisemeKey {
            time,
            viseme: VISEMES[index].name.to_owned(),
            weight: 1.0,
        });
    };
    let mut sorted: Vec<&(f64, f64, String)> = phonemes
        .iter()
        .filter(|(start, end, _)| start.is_finite() && end.is_finite())
        .collect();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut until = 0.0f64;
    for (start, end, phoneme) in sorted {
        if *start > until + 0.01 || keys.is_empty() && *start > 0.0 {
            push(&mut keys, until.min(*start), 0);
        }
        let index = phoneme_viseme(phoneme).unwrap_or_else(|| {
            if !unknown.contains(phoneme) {
                unknown.push(phoneme.clone());
            }
            0
        });
        push(&mut keys, *start, index);
        until = until.max(*end);
    }
    let duration = duration.max(until);
    if until < duration && !keys.is_empty() {
        push(&mut keys, until, 0);
    }
    (
        LipSync {
            duration,
            visemes: keys,
            ..LipSync::default()
        },
        unknown,
    )
}

/// A lip sync worked out from a recording (mono samples at `rate` per
/// second), on the machine: each 20 ms is Silence when quiet, else a
/// viseme guessed from how noisy and how bright it sounds (hiss: TDN; a
/// breathy, bright noise: FV; voiced sounds from brightest to dullest: E,
/// AI, O, U), worded as loud as it is. Runs shorter than 60 ms join the
/// one before. Rough, but it opens and closes the mouth with the words;
/// for exact shapes, give phoneme timings ([`lip_sync_from_phonemes`]) or
/// fix keys by hand.
pub fn lip_sync_from_audio(samples: &[f32], rate: u32) -> LipSync {
    let rate = rate.max(1) as usize;
    let hop = (rate / 50).max(1);
    let window = hop;
    let duration = samples.len() as f64 / rate as f64;
    struct Frame {
        loudness: f32,
        crossings: f32,
        brightness: f32,
    }
    let frames: Vec<Frame> = (0..samples.len().div_ceil(hop))
        .map(|frame| {
            let start = frame * hop;
            let part = &samples[start..(start + window).min(samples.len())];
            let energy = part.iter().map(|s| s * s).sum::<f32>() / part.len().max(1) as f32;
            let change = part
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).powi(2))
                .sum::<f32>()
                / part.len().max(1) as f32;
            let crossings = part
                .windows(2)
                .filter(|pair| (pair[0] >= 0.0) != (pair[1] >= 0.0))
                .count() as f32
                / part.len().max(1) as f32;
            Frame {
                loudness: energy.sqrt(),
                crossings,
                brightness: if energy > 0.0 {
                    (change / energy).sqrt()
                } else {
                    0.0
                },
            }
        })
        .collect();
    let loudest = frames.iter().map(|f| f.loudness).fold(0.0f32, f32::max);
    let quiet = (loudest * 0.08).max(0.004);
    let pick = |frame: &Frame| -> (usize, f32) {
        if frame.loudness < quiet {
            return (0, 1.0);
        }
        let weight = (frame.loudness / loudest).sqrt().clamp(0.35, 1.0);
        let name = if frame.crossings > 0.3 {
            "TDN"
        } else if frame.crossings > 0.18 {
            "FV"
        } else if frame.brightness > 0.5 {
            "E"
        } else if frame.brightness > 0.2 {
            "AI"
        } else if frame.brightness > 0.08 {
            "O"
        } else {
            "U"
        };
        (viseme(name).expect("a viseme"), weight)
    };
    // Runs of the same viseme, then short runs joined to the one before.
    let mut runs: Vec<(usize, usize, f32)> = Vec::new(); // (first frame, viseme, weight)
    for (index, frame) in frames.iter().enumerate() {
        let (said, weight) = pick(frame);
        match runs.last_mut() {
            Some(last) if last.1 == said => last.2 = last.2.max(weight),
            _ => runs.push((index, said, weight)),
        }
    }
    let shortest = (0.06 * 50.0) as usize; // frames
    let mut kept: Vec<(usize, usize, f32)> = Vec::new();
    for (index, run) in runs.iter().enumerate() {
        let next = runs.get(index + 1).map_or(frames.len(), |next| next.0);
        let short = next - run.0 < shortest;
        match kept.last_mut() {
            Some(last) if short || last.1 == run.1 => last.2 = last.2.max(run.2),
            _ => kept.push(*run),
        }
    }
    LipSync {
        duration,
        visemes: kept
            .into_iter()
            .map(|(frame, said, weight)| VisemeKey {
                time: (frame * hop) as f64 / rate as f64,
                viseme: VISEMES[said].name.to_owned(),
                weight: (weight * 100.0).round() / 100.0,
            })
            .collect(),
        ..LipSync::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(keys: &[(f64, &str)], duration: f64) -> LipSync {
        LipSync {
            duration,
            visemes: keys
                .iter()
                .map(|(time, name)| VisemeKey {
                    time: *time,
                    viseme: (*name).into(),
                    weight: 1.0,
                })
                .collect(),
            ..LipSync::default()
        }
    }

    #[test]
    fn the_built_in_map_names_only_visemes_and_controls() {
        let (compiled, problems) = CompiledVisemes::new(default_viseme_map());
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(default_viseme_map().visemes.len(), 12);
        let jaw = face_control("Jaw_Open").unwrap();
        let mouth = face_control("Mouth_Open").unwrap();
        let ai = viseme("AI").unwrap();
        let at = |control| {
            compiled
                .controls
                .iter()
                .position(|&c| c == control)
                .unwrap()
        };
        // 0.75 open, 60% of it carried by the jaw.
        assert!((compiled.values[ai][at(mouth)] - 0.3).abs() < 1e-6);
        assert!((compiled.values[ai][at(jaw)] - 0.45).abs() < 1e-6);
        assert!(
            compiled.values[0].iter().all(|&v| v == 0.0),
            "Silence rests"
        );
        assert!(find_viseme_map(&VisemeMaps::default(), "").is_some());
        assert!(find_viseme_map(&VisemeMaps::default(), "Klingon").is_none());
    }

    /// The built-in map opens the jaw only through `jaw_share`: one map
    /// drives both families, and a viseme that turned the jaw by itself
    /// opened the stylized head's mouth to a slit with the teeth's flat
    /// front in it (R9 review 2, TH).
    #[test]
    fn the_built_in_map_opens_the_jaw_only_by_its_share() {
        let map = default_viseme_map();
        for (name, values) in &map.visemes {
            assert!(
                !values.contains_key("Jaw_Open"),
                "{name} sets Jaw_Open: {values:?}"
            );
        }
        // TH still puts the tongue out between the teeth.
        let th = &map.visemes["TH"];
        assert!(th["Tongue_Out"] >= 0.7, "{th:?}");
    }

    #[test]
    fn neighbours_cross_fade_early_and_the_line_fades_in_and_out() {
        let lip = line(&[(0.0, "MBP"), (0.5, "AI"), (1.0, "Silence")], 1.2);
        let timing = LipTiming {
            smoothing: 0.1,
            anticipation: 0.05,
            style: LipStyle::Simple,
        };
        let at = |time| viseme_weights(&lip, time, timing);
        let (mbp, ai) = (viseme("MBP").unwrap(), viseme("AI").unwrap());
        assert_eq!(at(-1.0), [0.0; 12]);
        assert_eq!(at(0.25)[mbp], 1.0);
        // The change to AI is centred 50 ms early.
        let middle = at(0.45);
        assert!((middle[mbp] - 0.5).abs() < 1e-6 && (middle[ai] - 0.5).abs() < 1e-6);
        assert_eq!(at(0.6)[ai], 1.0);
        for time in [0.0, 0.3, 0.42, 0.47, 0.9, 1.0] {
            let total: f32 = at(time).iter().sum();
            assert!((total - 1.0).abs() < 1e-5 || time < 0.01, "{time}: {total}");
        }
        assert_eq!(
            at(2.0),
            [0.0; 12],
            "after the end the face is its own again"
        );
        // A soft key is partly Silence.
        let mut soft = lip.clone();
        soft.visemes[1].weight = 0.25;
        let weights = viseme_weights(&soft, 0.7, timing);
        assert_eq!((weights[ai], weights[0]), (0.25, 0.75));
    }

    #[test]
    fn the_layer_covers_the_maps_controls_by_how_much_is_said() {
        let (compiled, _) = CompiledVisemes::new(default_viseme_map());
        let mut weights = [0.0; 12];
        weights[viseme("O").unwrap()] = 0.5;
        let layer = compiled.layer(&weights, 1.0);
        let pucker = face_control("Mouth_Pucker").unwrap();
        assert_eq!(layer.cover[pucker], 0.5);
        assert!((layer.value[pucker] - 0.15).abs() < 1e-6, "premultiplied");
        let blink = face_control("Blink_Left").unwrap();
        assert_eq!(layer.cover[blink], 0.0, "the eyes are left alone");
    }

    #[test]
    fn phonemes_become_visemes_with_silence_in_the_gaps() {
        let phonemes = [
            (0.1, 0.2, "HH".to_owned()),
            (0.2, 0.35, "EH1".to_owned()),
            (0.35, 0.45, "L".to_owned()),
            (0.45, 0.6, "OW0".to_owned()),
            (0.9, 1.0, "M".to_owned()),
            (1.0, 1.05, "XX".to_owned()),
        ];
        let (lip, unknown) = lip_sync_from_phonemes(&phonemes, 1.2);
        let said: Vec<(f64, &str)> = lip
            .visemes
            .iter()
            .map(|key| (key.time, key.viseme.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                (0.0, "Silence"),
                (0.1, "AI"),
                (0.2, "E"),
                (0.35, "L"),
                (0.45, "O"),
                (0.6, "Silence"),
                (0.9, "MBP"),
                (1.0, "Silence"),
            ]
        );
        assert_eq!(unknown, ["XX"]);
        assert_eq!(lip.duration, 1.2);
    }

    #[test]
    fn a_recording_opens_the_mouth_for_sounds_and_closes_it_between() {
        let rate = 16_000u32;
        let mut samples = vec![0.0f32; rate as usize / 4];
        // A low hum: a dull voiced vowel.
        samples
            .extend((0..rate / 2).map(|i| {
                0.5 * (i as f32 * 2.0 * std::f32::consts::PI * 140.0 / rate as f32).sin()
            }));
        samples.extend(vec![0.0; rate as usize / 4]);
        // Hiss.
        let mut seed = 9u32;
        samples.extend((0..rate / 4).map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed as f32 / u32::MAX as f32 - 0.5) * 0.6
        }));
        samples.extend(vec![0.0; rate as usize / 4]);
        let lip = lip_sync_from_audio(&samples, rate);
        let said: Vec<&str> = lip.visemes.iter().map(|key| key.viseme.as_str()).collect();
        assert_eq!(
            said,
            ["Silence", "U", "Silence", "TDN", "Silence"],
            "{lip:?}"
        );
        assert!((lip.visemes[1].time - 0.25).abs() < 0.03);
        assert!((lip.duration - 1.5).abs() < 1e-9);
    }

    fn natural_at(lip: &LipSync, time: f64) -> Vec<f32> {
        let (compiled, _) = CompiledVisemes::new(default_viseme_map());
        let mut controls = vec![0.0; FACE_CONTROLS.len()];
        compiled.apply_at(lip, time, LipTiming::default(), &mut controls);
        controls
    }

    fn control(controls: &[f32], name: &str) -> f32 {
        controls[face_control(name).unwrap()]
    }

    #[test]
    fn natural_lips_close_on_a_short_b_between_open_vowels() {
        // "a-b-a", the B only 60 ms long.
        let lip = line(
            &[(0.0, "AI"), (0.3, "MBP"), (0.36, "AI"), (0.7, "Silence")],
            0.8,
        );
        let middle = natural_at(&lip, 0.33 - 0.04);
        let open = control(&middle, "Jaw_Open") + control(&middle, "Mouth_Open");
        assert!(open < 0.05, "closed for the B: {open}");
        assert!(control(&middle, "Mouth_Press") > 0.2);
        // Open again for the vowels either side.
        let vowel = natural_at(&lip, 0.15);
        assert!(control(&vowel, "Jaw_Open") + control(&vowel, "Mouth_Open") > 0.6);
    }

    #[test]
    fn natural_jaw_nearly_shuts_for_an_s_between_open_vowels() {
        // "a-s-a" and "a-k-a", the consonant 90 ms long, as a typed line
        // times them.
        for consonant in ["TDN", "KG"] {
            let lip = line(
                &[
                    (0.0, "AI"),
                    (0.25, consonant),
                    (0.34, "AI"),
                    (0.6, "Silence"),
                ],
                0.7,
            );
            let open = |at: f64| {
                let controls = natural_at(&lip, at);
                control(&controls, "Jaw_Open") + control(&controls, "Mouth_Open")
            };
            let (vowel, middle) = (open(0.12), open(0.295 - 0.04));
            let most = if consonant == "TDN" { 0.45 } else { 0.6 };
            assert!(
                middle < vowel * most,
                "{consonant}: {middle:.2} between vowels open {vowel:.2}"
            );
        }
    }

    #[test]
    fn natural_lips_round_ahead_of_an_oo_and_the_tongue_keeps_to_its_sound() {
        // "a-t-oo": the lips round during the T, before the "oo".
        let lip = line(
            &[(0.0, "AI"), (0.3, "TDN"), (0.4, "U"), (0.8, "Silence")],
            0.9,
        );
        let during_t = natural_at(&lip, 0.33);
        let pucker = control(&during_t, "Mouth_Pucker");
        let u = natural_at(&lip, 0.6);
        assert!(
            pucker > control(&u, "Mouth_Pucker") * 0.3,
            "rounding early: {pucker}"
        );
        assert!(control(&during_t, "Tongue_Up") > 0.15);
        assert!(control(&u, "Tongue_Up") < 0.05);
    }

    #[test]
    fn natural_m_closes_round_lips_f_lifts_the_lower_lip_and_oo_rounds_fully() {
        // "moved" (M, OO, V, D): the M between "oo"-rounded lips still
        // presses them shut; the "oo" rounds as far as its own shape, its
        // neighbours notwithstanding; the V lifts the lower lip.
        let lip = line(
            &[
                (0.0, "WQ"),
                (0.08, "E"),
                (0.2, "MBP"),
                (0.27, "U"),
                (0.48, "FV"),
                (0.54, "TDN"),
                (0.7, "Silence"),
            ],
            0.8,
        );
        let map = crate::lip_sync::default_viseme_map();
        let mbp_press = map.visemes["MBP"]["Mouth_Press"];
        let m = natural_at(&lip, 0.235 - 0.04);
        assert!(
            control(&m, "Mouth_Press") > 0.8 * mbp_press,
            "pressed shut: {}",
            control(&m, "Mouth_Press")
        );
        assert!(control(&m, "Jaw_Open") + control(&m, "Mouth_Open") < 0.05);
        let oo = natural_at(&lip, 0.375 - 0.04);
        assert!(
            control(&oo, "Mouth_Pucker") > 0.85 * map.visemes["U"]["Mouth_Pucker"],
            "fully round: {}",
            control(&oo, "Mouth_Pucker")
        );
        let v = natural_at(&lip, 0.51 - 0.04);
        assert!(
            control(&v, "Chin_Raise") > 0.8 * map.visemes["FV"]["Chin_Raise"],
            "the lower lip up to the teeth: {}",
            control(&v, "Chin_Raise")
        );
    }

    #[test]
    fn natural_a_long_pause_rests_the_mouth_until_just_before_the_next_sound() {
        let lip = line(&[(0.0, "Silence"), (0.6, "WQ"), (0.8, "Silence")], 1.0);
        let quiet = natural_at(&lip, 0.3);
        assert!(quiet.iter().all(|&v| v < 0.01), "at rest: {quiet:?}");
        let before = natural_at(&lip, 0.55);
        assert!(
            control(&before, "Mouth_Pucker") > 0.2,
            "rounding just ahead of the w: {}",
            control(&before, "Mouth_Pucker")
        );
    }

    #[test]
    fn a_natural_line_moves_smoothly_and_by_each_keys_weight() {
        let lip = crate::speech::speak(
            "Don't you dare lie to me. I was standing right there!",
            None,
            &crate::speech::SpeakOptions::default(),
        );
        let mut before = natural_at(&lip, 0.0);
        let mut biggest = 0.0f32;
        let mut t = 0.0;
        while t < lip.duration + 0.2 {
            let now = natural_at(&lip, t);
            for (a, b) in before.iter().zip(&now) {
                biggest = biggest.max((a - b).abs());
            }
            before = now;
            t += 0.005;
        }
        assert!(biggest < 0.2, "no snaps between 5 ms frames: {biggest}");
        // Half the weight, half as wide.
        let full = line(&[(0.0, "AI"), (0.5, "Silence")], 0.6);
        let mut half = full.clone();
        half.visemes[0].weight = 0.5;
        let (a, b) = (natural_at(&full, 0.2), natural_at(&half, 0.2));
        assert!((control(&b, "Mouth_Open") - control(&a, "Mouth_Open") * 0.5).abs() < 1e-4);
    }
}
