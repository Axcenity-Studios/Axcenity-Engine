//! Calibration: how far this performer's face moves.
//!
//! Faces differ: one person's smile lifts the mouth corners 3 mm, another's
//! 8 mm; deep-set eyes show a smaller lid gap. So each performer holds a
//! neutral face and then makes a short list of prompted faces
//! ([`Prompt::ALL`], about a minute). Every signal the solver reads is
//! stored at neutral and at each prompt, and a control is then 0 at the
//! performer's neutral and 1 at their own full move.

use std::collections::BTreeMap;

use glam::Quat;
use serde::{Deserialize, Serialize};

use crate::measure::Measures;
use crate::{BLENDSHAPE_NAMES, Face};

/// A face the performer is asked to make while calibrating.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Prompt {
    Neutral,
    EyesClosed,
    EyesWide,
    BrowsUp,
    Frown,
    Worry,
    Smile,
    JawOpen,
    Pucker,
    WideMouth,
    Sad,
    MouthLeft,
    MouthRight,
    LipsPressed,
    CheekPuff,
    Sneer,
    /// A still, neutral face while the head turns slowly round: shows how
    /// the tracker's measures drift with the head's turn alone.
    TurnHead,
}

impl Prompt {
    /// Every prompt, in the order they're asked.
    pub const ALL: [Prompt; 17] = [
        Prompt::Neutral,
        Prompt::EyesClosed,
        Prompt::EyesWide,
        Prompt::BrowsUp,
        Prompt::Frown,
        Prompt::Worry,
        Prompt::Smile,
        Prompt::JawOpen,
        Prompt::Pucker,
        Prompt::WideMouth,
        Prompt::Sad,
        Prompt::MouthLeft,
        Prompt::MouthRight,
        Prompt::LipsPressed,
        Prompt::CheekPuff,
        Prompt::Sneer,
        Prompt::TurnHead,
    ];

    /// What the performer is asked, as shown on screen.
    pub fn instruction(self) -> &'static str {
        match self {
            Prompt::Neutral => "Relax your face and look at the camera.",
            Prompt::EyesClosed => "Close your eyes gently. Open them at the tone.",
            Prompt::EyesWide => "Open your eyes wide.",
            Prompt::BrowsUp => "Raise your eyebrows as high as they go.",
            Prompt::Frown => "Frown: pull your eyebrows down and together.",
            Prompt::Worry => "Lift just the inner ends of your eyebrows, as if worried.",
            Prompt::Smile => "Smile as wide as you can.",
            Prompt::JawOpen => "Open your mouth as wide as it goes.",
            Prompt::Pucker => "Pucker your lips, as for a kiss.",
            Prompt::WideMouth => "Say \"eee\" and pull your mouth wide.",
            Prompt::Sad => "Pull the corners of your mouth down.",
            Prompt::MouthLeft => "Push your closed mouth to your left.",
            Prompt::MouthRight => "Push your closed mouth to your right.",
            Prompt::LipsPressed => "Press your lips together firmly.",
            Prompt::CheekPuff => "Puff out your cheeks.",
            Prompt::Sneer => "Wrinkle your nose.",
            Prompt::TurnHead => {
                "Keep your face relaxed and slowly turn your head left, right, up and down."
            }
        }
    }
}

/// How many geometric signals come before Google's weights.
pub const GEOMETRIC: usize = 19;

/// Every number the solver reads off one picture: the face's measures
/// ([`Measures`]), then Google's 52 weights.
#[derive(Clone, Debug, PartialEq)]
pub struct Signals(pub Vec<f32>);

impl Signals {
    /// The geometric signals' names, in order.
    pub const GEOMETRIC_NAMES: [&'static str; GEOMETRIC] = [
        "eye_open_right",
        "eye_open_left",
        "brow_height_right",
        "brow_height_left",
        "brow_inner_lift_right",
        "brow_inner_lift_left",
        "jaw_drop",
        "jaw_side",
        "lip_gap",
        "mouth_width",
        "corner_up_right",
        "corner_up_left",
        "mouth_side",
        "iris_x",
        "iris_y",
        "corner_out_right",
        "corner_out_left",
        "lips_forward",
        "lip_thickness",
    ];

    /// The signals of one tracked face. `None` without a head pose.
    pub fn of(face: &Face) -> Option<(Signals, Measures, Quat)> {
        let head = face.head?;
        let points: Vec<_> = face
            .fitting_space()
            .into_iter()
            .map(|p| head.unplace(p))
            .collect();
        let m = Measures::of(&points);
        Some((Signals::from_measures(&m, &face.weights), m, head.rotation))
    }

    pub fn from_measures(m: &Measures, weights: &[f32]) -> Signals {
        let iris = (m.iris[0] + m.iris[1]) * 0.5;
        let mut v = vec![
            m.eye_open[0],
            m.eye_open[1],
            m.brow_height[0],
            m.brow_height[1],
            m.brow_inner[0] - m.brow_height[0],
            m.brow_inner[1] - m.brow_height[1],
            m.jaw_drop,
            m.jaw_side,
            m.lip_gap,
            m.mouth_width,
            m.corner_up[0],
            m.corner_up[1],
            m.mouth_side,
            iris.x,
            iris.y,
            m.corner_out[0],
            m.corner_out[1],
            m.lips_forward,
            m.lip_thickness,
        ];
        v.extend((0..BLENDSHAPE_NAMES.len()).map(|i| weights.get(i).copied().unwrap_or(0.0)));
        Signals(v)
    }

    /// A signal's name: a geometric name, or `google.<weight>`.
    pub fn name(i: usize) -> String {
        match Self::GEOMETRIC_NAMES.get(i) {
            Some(n) => n.to_string(),
            None => format!("google.{}", BLENDSHAPE_NAMES[i - GEOMETRIC]),
        }
    }

    /// A signal's number by name.
    pub fn index(name: &str) -> Option<usize> {
        if let Some(w) = name.strip_prefix("google.") {
            return crate::blendshape(w).map(|i| i + GEOMETRIC);
        }
        Self::GEOMETRIC_NAMES.iter().position(|n| *n == name)
    }

    fn to_map(&self) -> BTreeMap<String, f32> {
        self.0
            .iter()
            .enumerate()
            .map(|(i, v)| (Self::name(i), *v))
            .collect()
    }

    fn from_map(map: &BTreeMap<String, f32>) -> Signals {
        let mut v = vec![f32::NAN; GEOMETRIC + BLENDSHAPE_NAMES.len()];
        for (name, value) in map {
            if let Some(i) = Self::index(name) {
                v[i] = *value;
            }
        }
        Signals(v)
    }

    /// The middle value of each signal over `frames`.
    pub fn median(frames: &[Signals]) -> Option<Signals> {
        let n = frames.first()?.0.len();
        Some(Signals(
            (0..n)
                .map(|i| {
                    let mut v: Vec<f32> = frames.iter().map(|f| f.0[i]).collect();
                    v.sort_by(f32::total_cmp);
                    v[v.len() / 2]
                })
                .collect(),
        ))
    }
}

/// One performer's calibration, saved as JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "SavedCalibration", into = "SavedCalibration")]
pub struct Calibration {
    /// Every signal at the performer's neutral face.
    pub neutral: Signals,
    /// The head's turn while neutral (looking at the camera).
    pub neutral_head: Quat,
    /// Every signal at each prompt made so far.
    pub prompts: BTreeMap<Prompt, Signals>,
    /// How each signal drifts with the head's turn alone, from
    /// [`Prompt::TurnHead`].
    pub turn: Option<TurnDrift>,
}

/// How each signal drifts as the head turns while the face holds still:
/// the tracker sees a turned face a little differently (its depth is only
/// an estimate), so a nod can read as raised brows. Per signal, a curve in
/// the head's yaw and pitch (radians from the neutral head): `[yaw, pitch,
/// yaw², pitch², yaw × pitch]`.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnDrift(pub Vec<[f32; 5]>);

impl TurnDrift {
    /// Fits the drift of every signal from frames of a still face at many
    /// head turns. `None` with too few frames or too little turning.
    pub fn fit(frames: &[(Signals, Quat)], neutral_head: Quat) -> Option<TurnDrift> {
        let rows: Vec<([f32; 6], &Signals)> = frames
            .iter()
            .map(|(s, head)| (features(turn_from(neutral_head, *head)), s))
            .collect();
        let spread = |k: usize| {
            let (lo, hi) = rows.iter().fold((f32::MAX, f32::MIN), |(lo, hi), (f, _)| {
                (lo.min(f[k]), hi.max(f[k]))
            });
            hi - lo
        };
        // About 10° of yaw and 6° of pitch either way at least.
        if rows.len() < 30 || spread(1) < 0.35 || spread(2) < 0.2 {
            return None;
        }
        let n = rows[0].1.0.len();
        let mut gram = [[0.0f64; 6]; 6];
        for (f, _) in &rows {
            for a in 0..6 {
                for b in 0..6 {
                    gram[a][b] += f64::from(f[a] * f[b]);
                }
            }
        }
        for (a, row) in gram.iter_mut().enumerate().skip(1) {
            // A little ridge, so a turn the performer didn't make (all
            // yaw and no pitch, say) fits as no drift rather than noise.
            row[a] += 1e-3 * rows.len() as f64;
        }
        let coefficients = (0..n)
            .map(|i| {
                let mut rhs = [0.0f64; 6];
                for (f, s) in &rows {
                    let v = s.0[i];
                    if v.is_finite() {
                        for a in 0..6 {
                            rhs[a] += f64::from(f[a] * v);
                        }
                    }
                }
                let c = solve6(gram, rhs);
                [c[1], c[2], c[3], c[4], c[5]].map(|v| v as f32)
            })
            .collect();
        Some(TurnDrift(coefficients))
    }

    /// How far each signal has drifted at the head's `turn` (yaw, pitch).
    pub fn at(&self, i: usize, turn: (f32, f32)) -> f32 {
        let f = features(turn);
        self.0
            .get(i)
            .map_or(0.0, |c| c.iter().zip(&f[1..]).map(|(c, f)| c * f).sum())
    }
}

/// The head's yaw and pitch (radians) from `neutral` to `head`.
pub fn turn_from(neutral: Quat, head: Quat) -> (f32, f32) {
    let (yaw, pitch, _) = (neutral.inverse() * head).to_euler(glam::EulerRot::YXZ);
    (yaw, pitch)
}

fn features((yaw, pitch): (f32, f32)) -> [f32; 6] {
    [1.0, yaw, pitch, yaw * yaw, pitch * pitch, yaw * pitch]
}

/// Solves a 6 × 6 system by Gaussian elimination with partial pivoting.
fn solve6(mut a: [[f64; 6]; 6], mut b: [f64; 6]) -> [f64; 6] {
    for col in 0..6 {
        let pivot = (col..6)
            .max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()))
            .unwrap_or(col);
        a.swap(col, pivot);
        b.swap(col, pivot);
        if a[col][col].abs() < 1e-12 {
            continue;
        }
        let top = a[col];
        for row in col + 1..6 {
            let f = a[row][col] / top[col];
            for (v, t) in a[row].iter_mut().zip(&top).skip(col) {
                *v -= f * t;
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = [0.0; 6];
    for row in (0..6).rev() {
        let rest: f64 = (row + 1..6).map(|k| a[row][k] * x[k]).sum();
        x[row] = if a[row][row].abs() < 1e-12 {
            0.0
        } else {
            (b[row] - rest) / a[row][row]
        };
    }
    x
}

impl Calibration {
    /// A calibration from one neutral face only: every control then uses
    /// typical faces' ranges until the performer calibrates.
    pub fn from_neutral(neutral: Signals, neutral_head: Quat) -> Calibration {
        Calibration {
            neutral,
            neutral_head,
            prompts: BTreeMap::new(),
            turn: None,
        }
    }

    /// `signals` with the head turn's drift taken out ([`TurnDrift`]).
    pub fn without_turn(&self, signals: &Signals, head: Quat) -> Signals {
        match &self.turn {
            None => signals.clone(),
            Some(drift) => {
                let turn = turn_from(self.neutral_head, head);
                Signals(
                    signals
                        .0
                        .iter()
                        .enumerate()
                        .map(|(i, v)| v - drift.at(i, turn))
                        .collect(),
                )
            }
        }
    }

    /// Signal `i` at `prompt`, when that prompt was made.
    pub fn at(&self, prompt: Prompt, i: usize) -> Option<f32> {
        if prompt == Prompt::Neutral {
            return Some(self.neutral.0[i]);
        }
        self.prompts
            .get(&prompt)
            .map(|s| s.0[i])
            .filter(|v| v.is_finite())
    }
}

#[derive(Serialize, Deserialize)]
struct SavedCalibration {
    format: u32,
    neutral: BTreeMap<String, f32>,
    neutral_head: [f32; 4],
    prompts: BTreeMap<Prompt, BTreeMap<String, f32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    turn: Option<BTreeMap<String, [f32; 5]>>,
}

impl From<Calibration> for SavedCalibration {
    fn from(c: Calibration) -> SavedCalibration {
        SavedCalibration {
            format: 1,
            neutral: c.neutral.to_map(),
            neutral_head: c.neutral_head.to_array(),
            prompts: c.prompts.iter().map(|(p, s)| (*p, s.to_map())).collect(),
            turn: c.turn.map(|t| {
                t.0.iter()
                    .enumerate()
                    .map(|(i, c)| (Signals::name(i), *c))
                    .collect()
            }),
        }
    }
}

impl From<SavedCalibration> for Calibration {
    fn from(s: SavedCalibration) -> Calibration {
        Calibration {
            neutral: Signals::from_map(&s.neutral),
            neutral_head: Quat::from_array(s.neutral_head).normalize(),
            prompts: s
                .prompts
                .iter()
                .map(|(p, m)| (*p, Signals::from_map(m)))
                .collect(),
            turn: s.turn.map(|map| {
                let mut c = vec![[0.0; 5]; GEOMETRIC + BLENDSHAPE_NAMES.len()];
                for (name, v) in map {
                    if let Some(i) = Signals::index(&name) {
                        c[i] = v;
                    }
                }
                TurnDrift(c)
            }),
        }
    }
}

/// How long a prompt is held, and the part of it that is kept (the face
/// settles first).
pub const HOLD_SECONDS: f32 = 2.5;
pub const KEEP_SECONDS: f32 = 1.0;
/// How long the head-turning step lasts; all of it is kept.
pub const TURN_SECONDS: f32 = 8.0;

/// Takes the performer through the prompts, one hold each.
#[derive(Clone, Debug)]
pub struct Calibrator {
    prompts: Vec<Prompt>,
    step: usize,
    elapsed: f32,
    kept: Vec<Signals>,
    heads: Vec<Quat>,
    done: BTreeMap<Prompt, Signals>,
    neutral: Option<(Signals, Quat)>,
    turn: Option<TurnDrift>,
}

/// Where the calibration is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CalibrationStep {
    /// Make this face; `progress` runs 0 to 1 over its hold.
    Hold {
        prompt: Prompt,
        progress: f32,
    },
    Finished,
}

impl Calibrator {
    /// Every prompt in [`Prompt::ALL`]; neutral must come first.
    pub fn new() -> Calibrator {
        Calibrator::with(Prompt::ALL.to_vec())
    }

    /// Only these prompts (neutral is put first if missing).
    pub fn with(mut prompts: Vec<Prompt>) -> Calibrator {
        prompts.retain(|p| *p != Prompt::Neutral);
        prompts.insert(0, Prompt::Neutral);
        Calibrator {
            prompts,
            step: 0,
            elapsed: 0.0,
            kept: Vec::new(),
            heads: Vec::new(),
            done: BTreeMap::new(),
            neutral: None,
            turn: None,
        }
    }

    pub fn step(&self) -> CalibrationStep {
        match self.prompts.get(self.step) {
            Some(&prompt) => CalibrationStep::Hold {
                prompt,
                progress: (self.elapsed / hold(prompt)).min(1.0),
            },
            None => CalibrationStep::Finished,
        }
    }

    /// Takes one tracked picture, `dt` seconds after the last. Pictures
    /// with no face don't count towards the hold.
    pub fn take(&mut self, face: Option<&Face>, dt: f32) -> CalibrationStep {
        match face.and_then(Signals::of) {
            Some((signals, _, head)) => self.take_signals(signals, head, dt),
            None => self.step(),
        }
    }

    /// As [`Calibrator::take`], from a face's signals and head turn.
    pub fn take_signals(&mut self, signals: Signals, head: Quat, dt: f32) -> CalibrationStep {
        let Some(&prompt) = self.prompts.get(self.step) else {
            return CalibrationStep::Finished;
        };
        self.elapsed += dt;
        let keep_from = if prompt == Prompt::TurnHead {
            0.0
        } else {
            HOLD_SECONDS - KEEP_SECONDS
        };
        if self.elapsed >= keep_from {
            self.kept.push(signals);
            self.heads.push(head);
        }
        if self.elapsed >= hold(prompt) {
            if prompt == Prompt::TurnHead {
                if let Some((_, neutral_head)) = &self.neutral {
                    let frames: Vec<(Signals, Quat)> = self
                        .kept
                        .iter()
                        .cloned()
                        .zip(self.heads.iter().copied())
                        .collect();
                    self.turn = TurnDrift::fit(&frames, *neutral_head);
                }
            } else if let Some(median) = Signals::median(&self.kept) {
                if prompt == Prompt::Neutral {
                    let head = self.heads[self.heads.len() / 2];
                    self.neutral = Some((median, head));
                } else {
                    self.done.insert(prompt, median);
                }
            }
            self.kept.clear();
            self.heads.clear();
            self.elapsed = 0.0;
            self.step += 1;
        }
        self.step()
    }

    /// Steps back to redo the last prompt.
    pub fn redo(&mut self) {
        self.step = self.step.saturating_sub(1);
        if let Some(p) = self.prompts.get(self.step) {
            self.done.remove(p);
            if *p == Prompt::TurnHead {
                self.turn = None;
            }
        }
        self.elapsed = 0.0;
        self.kept.clear();
        self.heads.clear();
    }

    /// The calibration so far, once neutral is done.
    pub fn calibration(&self) -> Option<Calibration> {
        let (neutral, head) = self.neutral.clone()?;
        Some(Calibration {
            neutral,
            neutral_head: head,
            prompts: self.done.clone(),
            turn: self.turn.clone(),
        })
    }

    /// The head-turning step finished but too little turning was seen to
    /// learn from: ask the performer to turn further.
    pub fn turn_missed(&self) -> bool {
        let past = self.prompts[..self.step.min(self.prompts.len())].contains(&Prompt::TurnHead);
        past && self.turn.is_none()
    }
}

fn hold(prompt: Prompt) -> f32 {
    if prompt == Prompt::TurnHead {
        TURN_SECONDS
    } else {
        HOLD_SECONDS
    }
}

impl Default for Calibrator {
    fn default() -> Calibrator {
        Calibrator::new()
    }
}
