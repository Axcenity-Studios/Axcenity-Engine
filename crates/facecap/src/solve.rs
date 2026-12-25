//! The solver: turns each tracked face into the engine's own face controls
//! (`FACE_CONTROLS` in `axcenity-core`), the eyes' turn and the head's turn.
//!
//! Every calibration face ([`Prompt`]) becomes a set of *moves*: what that
//! face changed, split into the eyes, the brows and the mouth, and into the
//! performer's right and left halves. A smile, say, is a mouth move and an
//! eye move (the squint and raised cheeks of a broad smile) on each side.
//! Each picture is then explained as a mix of those moves, all at once
//! (a small least-squares fit, each move 0 to 1), so moves compete for what
//! they share: an open jaw lifts the mouth's corners against the nose too,
//! but the jaw move explains that, not the smile. A move's amount drives
//! its controls. Moves no prompt was made for stand in from a typical
//! face's.
//!
//! What a picture shows are two kinds of signal ([`Signals`]): the face's
//! own shape ([`Measures`]: lid gaps, brow heights, the jaw's drop, the
//! mouth's corners), which doesn't depend on where the tracker's crop sits,
//! and Google's 52 weights, which see what shape alone shows poorly (a
//! squint against a blink, pressed lips). The few controls no prompt
//! covers come from what Google's weights show beyond the fitted moves.
//!
//! "Left" and "right" are the performer's own: the performer's left eye
//! drives the character's left eye, like a puppet. Google's weights use the
//! same sides (checked: closing the eye on the picture's left, the
//! performer's right, raises `eyeBlinkRight`). [`SolverOptions::mirror`]
//! swaps them.

use glam::{Quat, Vec2};

use crate::calibrate::{Calibration, GEOMETRIC, Prompt, Signals};
use crate::filter::{OneEuro, Smoothing};
use crate::measure::Measures;
use crate::{BLENDSHAPE_NAMES, Face};

/// The parts of the face a move belongs to, each fitted on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Area {
    Eyes,
    Brows,
    Mouth,
}

/// Which half of the face a signal or move is on, the performer's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Half {
    Right,
    Left,
    /// Both: the face's middle (the jaw, the mouth's width), or a move
    /// that isn't split.
    Middle,
}

/// One move: an area of one calibration face, on one half.
struct Move {
    prompt: Prompt,
    area: Area,
    half: Half,
    /// The controls it drives, and by how much at full.
    controls: &'static [(&'static str, f32)],
}

const fn sided(
    prompt: Prompt,
    area: Area,
    right: &'static [(&'static str, f32)],
    left: &'static [(&'static str, f32)],
) -> [Move; 2] {
    [
        Move {
            prompt,
            area,
            half: Half::Right,
            controls: right,
        },
        Move {
            prompt,
            area,
            half: Half::Left,
            controls: left,
        },
    ]
}

const fn middle(prompt: Prompt, area: Area, controls: &'static [(&'static str, f32)]) -> Move {
    Move {
        prompt,
        area,
        half: Half::Middle,
        controls,
    }
}

use Area::{Brows, Eyes, Mouth};

/// Every move, by area.
fn moves() -> Vec<Move> {
    let mut all = Vec::new();
    all.extend(sided(
        Prompt::EyesClosed,
        Eyes,
        &[("Blink_Right", 1.0)],
        &[("Blink_Left", 1.0)],
    ));
    all.extend(sided(
        Prompt::EyesWide,
        Eyes,
        &[("Eye_Wide_Right", 1.0)],
        &[("Eye_Wide_Left", 1.0)],
    ));
    all.extend(sided(
        Prompt::Smile,
        Eyes,
        &[("Eye_Squint_Right", 1.0), ("Cheek_Raise_Right", 1.0)],
        &[("Eye_Squint_Left", 1.0), ("Cheek_Raise_Left", 1.0)],
    ));
    all.extend(sided(
        Prompt::BrowsUp,
        Brows,
        &[("Brow_Raise_Right", 1.0)],
        &[("Brow_Raise_Left", 1.0)],
    ));
    all.extend(sided(
        Prompt::Frown,
        Brows,
        &[("Brow_Lower_Right", 1.0)],
        &[("Brow_Lower_Left", 1.0)],
    ));
    all.extend(sided(
        Prompt::Worry,
        Brows,
        &[("Brow_Inward_Right", 1.0)],
        &[("Brow_Inward_Left", 1.0)],
    ));
    all.extend(sided(
        Prompt::Smile,
        Mouth,
        &[("Mouth_Smile_Right", 1.0)],
        &[("Mouth_Smile_Left", 1.0)],
    ));
    all.extend(sided(
        Prompt::Sad,
        Mouth,
        &[("Mouth_Frown_Right", 1.0)],
        &[("Mouth_Frown_Left", 1.0)],
    ));
    all.extend(sided(
        Prompt::Sneer,
        Mouth,
        &[("Nose_Sneer_Right", 1.0)],
        &[("Nose_Sneer_Left", 1.0)],
    ));
    all.push(middle(Prompt::JawOpen, Mouth, &[("Jaw_Open", 1.0)]));
    all.push(middle(Prompt::Pucker, Mouth, &[("Mouth_Pucker", 1.0)]));
    all.push(middle(Prompt::WideMouth, Mouth, &[("Mouth_Wide", 1.0)]));
    all.push(middle(Prompt::MouthLeft, Mouth, &[("Mouth_Left", 1.0)]));
    all.push(middle(Prompt::MouthRight, Mouth, &[("Mouth_Right", 1.0)]));
    all.push(middle(Prompt::LipsPressed, Mouth, &[("Mouth_Press", 1.0)]));
    all.push(middle(Prompt::CheekPuff, Mouth, &[("Cheek_Puff", 1.0)]));
    all
}

/// The controls no prompt covers: each from what one of Google's weights
/// (or the mean of two) shows beyond the fitted moves, 0 at the
/// performer's neutral and 1 at Google's full.
const LEFTOVERS: &[(&str, &[&str])] = &[
    ("Upper_Lip_Raise_Right", &["mouthUpperUpRight"]),
    ("Upper_Lip_Raise_Left", &["mouthUpperUpLeft"]),
    ("Lower_Lip_Lower_Right", &["mouthLowerDownRight"]),
    ("Lower_Lip_Lower_Left", &["mouthLowerDownLeft"]),
    ("Lip_Corner_Pull_Right", &["mouthDimpleRight"]),
    ("Lip_Corner_Pull_Left", &["mouthDimpleLeft"]),
    ("Chin_Raise", &["mouthShrugLower"]),
    ("Lip_Roll_Lower", &["mouthRollLower"]),
    ("Lip_Roll_Upper", &["mouthRollUpper"]),
    ("Mouth_Narrow", &["mouthFunnel"]),
    ("Jaw_Forward", &["jawForward"]),
];

/// The jaw's sideways move (cm of the average face) that `Jaw_Left` or
/// `Jaw_Right` 1 stands for, from what the chin shows beyond the mouth's
/// own sideways moves.
const JAW_SIDE_FULL: f32 = 0.8;

const LOOKS: [&str; 4] = [
    "Eye_Look_Left",
    "Eye_Look_Right",
    "Eye_Look_Up",
    "Eye_Look_Down",
];

/// Every control the solver drives, in its output order.
pub fn controls() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = Vec::new();
    for m in moves() {
        for (c, _) in m.controls {
            if !names.contains(c) {
                names.push(c);
            }
        }
    }
    names.extend(LEFTOVERS.iter().map(|(c, _)| *c));
    names.extend(["Jaw_Left", "Jaw_Right"]);
    names.extend(LOOKS);
    names
}

/// A typical face's change at each prompt, for prompts not yet made:
/// (signal, change). In the average face's centimetres (lid gaps as a
/// share of the eye's width), and Google's weights 0 to 1.
fn typical(prompt: Prompt) -> &'static [(&'static str, f32)] {
    match prompt {
        Prompt::EyesClosed => &[
            ("eye_open_right", -0.26),
            ("eye_open_left", -0.26),
            ("google.eyeBlinkRight", 0.7),
            ("google.eyeBlinkLeft", 0.7),
        ],
        Prompt::EyesWide => &[
            ("eye_open_right", 0.1),
            ("eye_open_left", 0.1),
            ("google.eyeWideRight", 0.5),
            ("google.eyeWideLeft", 0.5),
        ],
        Prompt::BrowsUp => &[
            ("brow_height_right", 0.5),
            ("brow_height_left", 0.5),
            ("google.browOuterUpRight", 0.6),
            ("google.browOuterUpLeft", 0.6),
            ("google.browInnerUp", 0.5),
        ],
        Prompt::Frown => &[
            ("brow_height_right", -0.25),
            ("brow_height_left", -0.25),
            ("brow_inner_lift_right", -0.12),
            ("brow_inner_lift_left", -0.12),
            ("google.browDownRight", 0.6),
            ("google.browDownLeft", 0.6),
        ],
        Prompt::Worry => &[
            ("brow_inner_lift_right", 0.3),
            ("brow_inner_lift_left", 0.3),
            ("google.browInnerUp", 0.7),
        ],
        Prompt::Smile => &[
            ("eye_open_right", -0.08),
            ("eye_open_left", -0.08),
            ("google.eyeSquintRight", 0.4),
            ("google.eyeSquintLeft", 0.4),
            ("google.cheekSquintRight", 0.4),
            ("google.cheekSquintLeft", 0.4),
            ("corner_up_right", 0.6),
            ("corner_up_left", 0.6),
            ("corner_out_right", 0.5),
            ("corner_out_left", 0.5),
            ("mouth_width", 1.0),
            ("google.mouthSmileRight", 0.8),
            ("google.mouthSmileLeft", 0.8),
        ],
        Prompt::JawOpen => &[
            ("jaw_drop", 3.0),
            ("lip_gap", 2.5),
            ("corner_up_right", -0.8),
            ("corner_up_left", -0.8),
            ("mouth_width", -0.3),
            ("google.jawOpen", 0.8),
        ],
        Prompt::Pucker => &[
            ("mouth_width", -1.2),
            ("corner_out_right", -0.6),
            ("corner_out_left", -0.6),
            ("lips_forward", 0.5),
            ("google.mouthPucker", 0.8),
        ],
        Prompt::WideMouth => &[
            ("mouth_width", 1.0),
            ("corner_out_right", 0.5),
            ("corner_out_left", 0.5),
            ("google.mouthStretchRight", 0.6),
            ("google.mouthStretchLeft", 0.6),
        ],
        Prompt::Sad => &[
            ("corner_up_right", -0.35),
            ("corner_up_left", -0.35),
            ("google.mouthFrownRight", 0.6),
            ("google.mouthFrownLeft", 0.6),
        ],
        Prompt::MouthLeft => &[("mouth_side", 0.6), ("google.mouthLeft", 0.7)],
        Prompt::MouthRight => &[("mouth_side", -0.6), ("google.mouthRight", 0.7)],
        Prompt::LipsPressed => &[
            ("lip_thickness", -0.3),
            ("google.mouthPressRight", 0.6),
            ("google.mouthPressLeft", 0.6),
        ],
        Prompt::CheekPuff => &[("google.cheekPuff", 0.7), ("mouth_width", -0.2)],
        Prompt::Sneer => &[
            ("google.noseSneerRight", 0.6),
            ("google.noseSneerLeft", 0.6),
            ("google.mouthUpperUpRight", 0.2),
            ("google.mouthUpperUpLeft", 0.2),
        ],
        Prompt::Neutral | Prompt::TurnHead => &[],
    }
}

/// The area and half of a signal, or `None` for signals no move fits
/// (the irises and Google's look weights: the eyes' turn is measured on
/// its own).
fn place(i: usize) -> Option<(Area, Half)> {
    let name = Signals::name(i);
    let half_of = |n: &str| {
        if n.ends_with("_right") || n.ends_with("Right") {
            Half::Right
        } else if n.ends_with("_left") || n.ends_with("Left") {
            Half::Left
        } else {
            Half::Middle
        }
    };
    if let Some(w) = name.strip_prefix("google.") {
        let area = if w.starts_with("eyeLook") || w == "_neutral" {
            return None;
        } else if w.starts_with("eye") || w.starts_with("cheekSquint") {
            Eyes
        } else if w.starts_with("brow") {
            Brows
        } else {
            Mouth
        };
        // The whole mouth or jaw moving to one side is a middle move.
        let half = if matches!(w, "mouthLeft" | "mouthRight" | "jawLeft" | "jawRight") {
            Half::Middle
        } else {
            half_of(w)
        };
        return Some((area, half));
    }
    let area = if name.starts_with("eye_open") {
        Eyes
    } else if name.starts_with("brow") {
        Brows
    } else if name.starts_with("iris") {
        return None;
    } else {
        Mouth
    };
    Some((area, half_of(&name)))
}

/// How the solver behaves.
#[derive(Clone, Copy, Debug)]
pub struct SolverOptions {
    /// Swap left and right, for a performer who wants the character to
    /// copy them like a mirror.
    pub mirror: bool,
    /// Smoothing for each area, and for the eyes' and head's turns.
    pub eyes: Smoothing,
    pub brows: Smoothing,
    pub mouth: Smoothing,
    pub gaze: Smoothing,
    pub head: Smoothing,
    /// How long to hold the last face when the face is lost (a hand in
    /// front, a turn too far) before easing back to neutral.
    pub hold_seconds: f32,
    /// How long the ease back to neutral takes.
    pub return_seconds: f32,
    /// The lip gap (cm of the average face) above the performer's neutral
    /// gap under which the lips count as closed.
    pub lip_seal: f32,
    /// The sideways, up and down turn of the eyes that a control's 1
    /// stands for (the face profile's look limits; 30°, 25° and 20° by
    /// default).
    pub look_limits: LookLimits,
    /// The face profile's `lids_follow`: how far the character's lids go
    /// with its eyes by themselves (`FaceRig::lids` in `axcenity-anim`).
    /// A performer's lids follow their eyes too, so that share is taken
    /// out of the blink and wide eye here, or the lids would go twice.
    pub lids_follow: f32,
    /// Values below this read as 0 and the rest is stretched back to 0 to
    /// 1, so the small moves the fit finds in a still face don't show.
    pub dead_zone: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookLimits {
    pub side: f32,
    pub up: f32,
    pub down: f32,
}

/// As `FaceRig::lids`: the lids close fully with the eyes 60° down, and
/// lift half as far looking up.
const LIDS_CLOSE_AT: f32 = 60.0;
const LIDS_LIFT: f32 = 0.5;

/// The eye's half width over the eyeball's radius on an average face: an
/// iris that moves half the eye's width has turned asin(0.5 × this).
const HALF_EYE_OVER_EYEBALL: f32 = 1.25;

/// A move may go a little past its calibrated full, as a face can, before
/// its controls are clamped to 1.
const MOVE_MAX: f32 = 1.3;
/// How strongly each move is held towards 0 (a ridge): in the fit, signals
/// count by how far past a still face's noise they move ([`noise`]), so a
/// move only a few noise widths big is mostly held back rather than read
/// from noise, and a big one barely. Tuned on the Humanoid check
/// (`docs/research/face-capture.md`): 0.3 to 10 all land within 0.01 of
/// each other there.
const PRIOR: f32 = 6.0;

impl Default for SolverOptions {
    fn default() -> SolverOptions {
        SolverOptions {
            mirror: false,
            // Values in 0 to 1; a blink closes at about 10 a second and
            // lasts four or five pictures, so it must barely be held back.
            eyes: Smoothing {
                min_cutoff: 2.0,
                beta: 5.0,
            },
            brows: Smoothing {
                min_cutoff: 1.0,
                beta: 0.6,
            },
            mouth: Smoothing {
                min_cutoff: 1.5,
                beta: 0.8,
            },
            // Degrees; a glance turns hundreds of degrees a second.
            gaze: Smoothing {
                min_cutoff: 1.0,
                beta: 0.05,
            },
            // Radians.
            head: Smoothing {
                min_cutoff: 1.0,
                beta: 0.5,
            },
            hold_seconds: 0.4,
            return_seconds: 0.8,
            lip_seal: 0.08,
            look_limits: LookLimits {
                side: 30.0,
                up: 25.0,
                down: 20.0,
            },
            lids_follow: 1.0,
            dead_zone: 0.15,
        }
    }
}

/// One picture's solved face.
#[derive(Clone, Debug, PartialEq)]
pub struct Solved {
    /// Each control by name ([`controls`]), 0 to 1.
    pub controls: Vec<(&'static str, f32)>,
    /// Each eye's turn in degrees, (right eye, left eye) as the
    /// character's: x towards the character's left, y up.
    pub gaze: [Vec2; 2],
    /// The head's turn from the performer's neutral, in the face's own
    /// frame: x towards the character's left, y up, z out of the face.
    pub head: Quat,
    /// The lips touch (for a lip sync's M, B and P).
    pub lips_sealed: bool,
    /// How sure the tracker is, 0 to 1; it falls to 0 while the face is
    /// lost and the solver eases back to neutral.
    pub confidence: f32,
    /// A face was tracked in this picture.
    pub found: bool,
}

impl Solved {
    pub fn get(&self, control: &str) -> Option<f32> {
        self.controls
            .iter()
            .find(|(name, _)| *name == control)
            .map(|(_, v)| *v)
    }

    fn neutral() -> Solved {
        Solved {
            controls: controls().into_iter().map(|c| (c, 0.0)).collect(),
            gaze: [Vec2::ZERO; 2],
            head: Quat::IDENTITY,
            lips_sealed: true,
            confidence: 0.0,
            found: false,
        }
    }
}

/// One area's fit, ready to run: the moves' changes, scaled.
struct AreaFit {
    /// The moves (indices into the solver's moves).
    moves: Vec<usize>,
    /// The signals it reads, and each one's scale.
    signals: Vec<(usize, f32)>,
    /// Each move's change per signal, scaled: `changes[move][signal]`.
    changes: Vec<Vec<f32>>,
    /// `changesᵀ changes + ridge`, for the fit.
    gram: Vec<Vec<f32>>,
}

/// Solves a performer's faces, one picture after another.
pub struct Solver {
    calibration: Calibration,
    options: SolverOptions,
    moves: Vec<Move>,
    areas: Vec<AreaFit>,
    /// Each move's full change, unscaled, per signal (for leftovers).
    deltas: Vec<Vec<f32>>,
    names: Vec<&'static str>,
    filters: Vec<OneEuro>,
    gaze_filters: [OneEuro; 4],
    head_filters: [OneEuro; 3],
    last: Solved,
    lost_for: f32,
    weak: Vec<Prompt>,
}

impl Solver {
    pub fn new(calibration: Calibration, options: SolverOptions) -> Solver {
        let moves = moves();
        let count = GEOMETRIC + BLENDSHAPE_NAMES.len();
        let neutral = &calibration.neutral;
        let calibrated = |prompt: Prompt| -> Option<Vec<f32>> {
            calibration.prompts.get(&prompt).map(|p| {
                (0..count)
                    .map(|i| {
                        let d = p.0[i] - neutral.0[i];
                        if d.is_finite() { d } else { 0.0 }
                    })
                    .collect()
            })
        };
        let typical_change = |prompt: Prompt| -> Vec<f32> {
            let mut d = vec![0.0; count];
            for (name, v) in typical(prompt) {
                if let Some(i) = Signals::index(name) {
                    d[i] = *v;
                }
            }
            d
        };
        // Each move's change: its prompt's change in its area, on its half
        // (the middle shared half and half between the two sides). A
        // calibrated move that changed too little to tell from a still
        // face's noise (the camera couldn't see it, or the performer
        // hardly made it) takes a typical face's change instead.
        let mut weak = Vec::new();
        let deltas: Vec<Vec<f32>> = moves
            .iter()
            .map(|m| {
                let own = calibrated(m.prompt).map(|whole| split(m, &whole));
                match own {
                    Some(d) if strength(&d) >= MOVE_STRENGTH => d,
                    own => {
                        if own.is_some() && !weak.contains(&m.prompt) {
                            weak.push(m.prompt);
                        }
                        split(m, &typical_change(m.prompt))
                    }
                }
            })
            .collect();
        let areas = [Eyes, Brows, Mouth]
            .into_iter()
            .map(|area| area_fit(area, &moves, &deltas, count))
            .collect();
        let names = controls();
        Solver {
            weak,
            filters: vec![OneEuro::default(); names.len()],
            names,
            calibration,
            options,
            moves,
            areas,
            deltas,
            gaze_filters: Default::default(),
            head_filters: Default::default(),
            last: Solved::neutral(),
            lost_for: 0.0,
        }
    }

    pub fn calibration(&self) -> &Calibration {
        &self.calibration
    }

    /// The prompts made whose face (or a part of it) changed too little to
    /// use: a typical face's move stands in. Worth making again, bigger.
    pub fn weak_prompts(&self) -> &[Prompt] {
        &self.weak
    }

    /// How much of each move `signals` shows (unsmoothed), and what is
    /// left of each signal beyond them.
    fn fit(&self, signals: &Signals) -> (Vec<f32>, Vec<f32>) {
        let neutral = &self.calibration.neutral.0;
        let mut amounts = vec![0.0; self.moves.len()];
        for area in &self.areas {
            let x: Vec<f32> = area
                .signals
                .iter()
                .map(|&(i, s)| {
                    let d = (signals.0[i] - neutral[i]) / s;
                    if d.is_finite() { d } else { 0.0 }
                })
                .collect();
            let rhs: Vec<f32> = area
                .changes
                .iter()
                .map(|c| c.iter().zip(&x).map(|(a, b)| a * b).sum())
                .collect();
            // Box-bounded least squares by projected Gauss-Seidel: each
            // move in turn takes the amount that best explains what the
            // others leave, kept within 0 to MOVE_MAX. It converges here
            // because the ridge keeps the Gram matrix positive definite.
            let n = area.moves.len();
            let mut w = vec![0.0f32; n];
            for _ in 0..60 {
                for a in 0..n {
                    let others: f32 = (0..n)
                        .filter(|&b| b != a)
                        .map(|b| area.gram[a][b] * w[b])
                        .sum();
                    w[a] = ((rhs[a] - others) / area.gram[a][a]).clamp(0.0, MOVE_MAX);
                }
            }
            for (a, &k) in area.moves.iter().enumerate() {
                amounts[k] = w[a];
            }
        }
        let left: Vec<f32> = (0..signals.0.len())
            .map(|i| {
                let explained: f32 = amounts
                    .iter()
                    .zip(&self.deltas)
                    .map(|(w, d)| w * d[i])
                    .sum();
                signals.0[i] - neutral[i] - explained
            })
            .collect();
        (amounts, left)
    }

    fn index(&self, control: &str) -> usize {
        self.names
            .iter()
            .position(|n| *n == control)
            .expect("a known control")
    }

    /// Each control's value (unsmoothed) for `signals`, performer's sides.
    fn raw(&self, signals: &Signals) -> Vec<f32> {
        let (amounts, left) = self.fit(signals);
        let mut values = vec![0.0f32; self.names.len()];
        for (m, w) in self.moves.iter().zip(&amounts) {
            for (c, share) in m.controls {
                values[self.index(c)] += w * share;
            }
        }
        for (control, weights) in LEFTOVERS {
            let ids: Vec<usize> = weights
                .iter()
                .filter_map(|w| Signals::index(&format!("google.{w}")))
                .collect();
            let mean = |v: &[f32]| ids.iter().map(|&i| v[i]).sum::<f32>() / ids.len() as f32;
            let room = (1.0 - mean(&self.calibration.neutral.0)).max(0.2);
            values[self.index(control)] = mean(&left) / room;
        }
        if let Some(i) = Signals::index("jaw_side") {
            values[self.index("Jaw_Left")] = left[i] / JAW_SIDE_FULL;
            values[self.index("Jaw_Right")] = -left[i] / JAW_SIDE_FULL;
        }
        for v in &mut values {
            *v = if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
        values
    }

    /// Solves the face tracked `dt` seconds after the last picture (`None`
    /// when the tracker found no face).
    pub fn solve(&mut self, face: Option<&Face>, dt: f32) -> Solved {
        match face.and_then(Signals::of) {
            Some((signals, measures, head)) => {
                let presence = face.map_or(0.0, |f| f.presence);
                self.solve_signals(&signals, &measures, head, presence, dt)
            }
            None => {
                self.lost_for += dt;
                self.ease_lost()
            }
        }
    }

    /// Solves one face from its signals and measures, its head's turn and
    /// the tracker's presence; [`Solver::solve`] for a tracked face.
    pub fn solve_signals(
        &mut self,
        signals: &Signals,
        m: &Measures,
        head: Quat,
        presence: f32,
        dt: f32,
    ) -> Solved {
        self.lost_for = 0.0;
        let o = self.options;
        let signals = self.calibration.without_turn(signals, head);

        // Eyes' turn, from where each iris sits against neutral.
        let neutral_iris = Vec2::new(self.neutral_signal("iris_x"), self.neutral_signal("iris_y"));
        // A closing lid covers the iris and the tracker's iris drops with
        // it, which would read as a glance down (and a lid following it):
        // as an eye closes, its turn holds where it was.
        let neutral_open = [
            self.neutral_signal("eye_open_right"),
            self.neutral_signal("eye_open_left"),
        ];
        let held = self.last.gaze;
        let gaze = [0, 1].map(|eye| {
            let d = m.iris[eye] - neutral_iris;
            let deg = |v: f32| {
                (v * HALF_EYE_OVER_EYEBALL)
                    .clamp(-1.0, 1.0)
                    .asin()
                    .to_degrees()
            };
            let seen = Vec2::new(deg(d.x), deg(d.y));
            let open = (m.eye_open[eye] / neutral_open[eye].max(1e-3) - 0.3) / 0.5;
            held[eye].lerp(seen, open.clamp(0.0, 1.0))
        });
        let mut gaze_filtered = [Vec2::ZERO; 2];
        for (eye, g) in gaze.iter().enumerate() {
            gaze_filtered[eye] = Vec2::new(
                self.gaze_filters[eye * 2].filter(g.x, dt, o.gaze),
                self.gaze_filters[eye * 2 + 1].filter(g.y, dt, o.gaze),
            );
        }
        let both = (gaze_filtered[0] + gaze_filtered[1]) * 0.5;

        let mut raw = self.raw(&signals);
        // The lids that went with the eyes: the character's own lids will
        // go with its eyes again (the engine's blink becomes
        // v + (1 - v) × share, so v is taken back out of that).
        let down = -(gaze[0].y + gaze[1].y) * 0.5;
        let share = o.lids_follow.max(0.0) * (down.abs() / LIDS_CLOSE_AT).min(1.0);
        let (lower, lift) = if down >= 0.0 {
            (share, 0.0)
        } else {
            (0.0, share * LIDS_LIFT)
        };
        let undo = |v: f32, by: f32| ((v - by) / (1.0 - by).max(0.05)).clamp(0.0, 1.0);
        for c in ["Blink_Right", "Blink_Left"] {
            let i = self.index(c);
            raw[i] = undo(raw[i], lower);
        }
        for c in ["Eye_Wide_Right", "Eye_Wide_Left"] {
            let i = self.index(c);
            raw[i] = undo(raw[i], lift);
        }
        // Lips: the gap over the performer's own closed gap.
        let lips_sealed = m.lip_gap < self.neutral_signal("lip_gap") + o.lip_seal;
        if lips_sealed {
            // Closed lips stay closed, whatever the weights' noise.
            for c in ["Lower_Lip_Lower_Right", "Lower_Lip_Lower_Left"] {
                let i = self.index(c);
                raw[i] = 0.0;
            }
        }
        let dead = o.dead_zone.clamp(0.0, 0.9);
        for v in &mut raw {
            *v = ((*v - dead) / (1.0 - dead)).max(0.0);
        }
        for (name, v) in LOOKS.iter().zip(look_values(both, o.look_limits)) {
            let i = self.index(name);
            raw[i] = v;
        }

        let names = &self.names;
        let values: Vec<f32> = raw
            .iter()
            .zip(names)
            .zip(&mut self.filters)
            .map(|((v, name), f)| {
                let s = if LOOKS.contains(name) {
                    // Already smoothed as degrees.
                    Smoothing::OFF
                } else if name.starts_with("Eye_")
                    || name.starts_with("Blink")
                    || name.starts_with("Cheek_Raise")
                {
                    o.eyes
                } else if name.starts_with("Brow") {
                    o.brows
                } else {
                    o.mouth
                };
                f.filter(*v, dt, s).clamp(0.0, 1.0)
            })
            .collect();

        // The head, against the neutral face's turn.
        let relative = (self.calibration.neutral_head.inverse() * head).normalize();
        let (y, x, z) = relative.to_euler(glam::EulerRot::YXZ);
        let mut smoothed = [0.0; 3];
        for (i, a) in [y, x, z].iter().enumerate() {
            smoothed[i] = self.head_filters[i].filter(*a, dt, o.head);
        }
        let head = Quat::from_euler(glam::EulerRot::YXZ, smoothed[0], smoothed[1], smoothed[2]);

        let mut solved = Solved {
            controls: names.iter().copied().zip(values).collect(),
            gaze: gaze_filtered,
            head,
            lips_sealed,
            confidence: presence.clamp(0.0, 1.0),
            found: true,
        };
        if o.mirror {
            solved = mirrored(solved);
        }
        self.last = solved.clone();
        solved
    }

    fn neutral_signal(&self, name: &str) -> f32 {
        Signals::index(name).map_or(0.0, |i| self.calibration.neutral.0[i])
    }

    /// While the face is lost: hold the last face found, then ease back
    /// to neutral.
    fn ease_lost(&mut self) -> Solved {
        let o = self.options;
        let mut solved = self.last.clone();
        solved.found = false;
        if self.lost_for <= o.hold_seconds {
            return solved;
        }
        let t = ((self.lost_for - o.hold_seconds) / o.return_seconds.max(1e-3)).clamp(0.0, 1.0);
        let keep = 1.0 - t * t * (3.0 - 2.0 * t);
        for (_, v) in &mut solved.controls {
            *v *= keep;
        }
        for g in &mut solved.gaze {
            *g *= keep;
        }
        solved.head = Quat::IDENTITY.slerp(solved.head, keep);
        solved.confidence *= keep;
        if t >= 1.0 {
            for f in &mut self.filters {
                f.reset();
            }
            for f in self.gaze_filters.iter_mut().chain(&mut self.head_filters) {
                f.reset();
            }
        }
        solved
    }
}

/// How far a still face's signals wander (tracker noise, and the head
/// turn's drift that calibration leaves): centimetres of the average face,
/// lid shares, and Google's weights.
fn noise(i: usize) -> f32 {
    let name = Signals::name(i);
    if name.starts_with("google.") {
        // Google's weights are far from proportional (a half smile lifts
        // the corners 70 % of the way and Google's smile weight 7 %), so
        // they count for less than the face's shape in a straight-line fit.
        0.2
    } else if name.starts_with("eye_open") {
        0.015
    } else {
        0.05
    }
}

/// How many noise widths a move must change its signals by, together, to
/// be told from a still face.
const MOVE_STRENGTH: f32 = 3.0;

fn strength(change: &[f32]) -> f32 {
    change
        .iter()
        .enumerate()
        .map(|(i, d)| (d / noise(i)).powi(2))
        .sum::<f32>()
        .sqrt()
}

/// `m`'s share of its prompt's `whole` change.
fn split(m: &Move, whole: &[f32]) -> Vec<f32> {
    (0..whole.len())
        .map(|i| match place(i) {
            Some((area, half)) if area == m.area => match (m.half, half) {
                (Half::Middle, _) => whole[i],
                (_, Half::Middle) => whole[i] * 0.5,
                (a, b) if a == b => whole[i],
                _ => 0.0,
            },
            _ => 0.0,
        })
        .collect()
}

/// One area's moves and signals, scaled for the fit: each signal by its
/// noise, so centimetres, lid shares and Google's weights weigh alike and
/// a steady signal counts for more than a jittery one.
fn area_fit(area: Area, moves: &[Move], deltas: &[Vec<f32>], count: usize) -> AreaFit {
    let ids: Vec<usize> = (0..moves.len())
        .filter(|&k| moves[k].area == area)
        .collect();
    let signals: Vec<(usize, f32)> = (0..count)
        .filter(|&i| place(i).is_some_and(|(a, _)| a == area))
        .map(|i| (i, noise(i)))
        .collect();
    let changes: Vec<Vec<f32>> = ids
        .iter()
        .map(|&k| signals.iter().map(|&(i, s)| deltas[k][i] / s).collect())
        .collect();
    let gram = (0..ids.len())
        .map(|a| {
            (0..ids.len())
                .map(|b| {
                    let dot: f32 = changes[a].iter().zip(&changes[b]).map(|(x, y)| x * y).sum();
                    if a == b { dot + PRIOR } else { dot }
                })
                .collect()
        })
        .collect();
    AreaFit {
        moves: ids,
        signals,
        changes,
        gram,
    }
}

/// The look controls for both eyes' turn (degrees), in [`LOOKS`] order.
pub(crate) fn look_values(gaze: Vec2, limits: LookLimits) -> [f32; 4] {
    let share = |deg: f32, limit: f32| (deg / limit.max(1.0)).clamp(0.0, 1.0);
    [
        share(gaze.x, limits.side),
        share(-gaze.x, limits.side),
        share(gaze.y, limits.up),
        share(-gaze.y, limits.down),
    ]
}

/// `solved` as a mirror would show it.
pub(crate) fn mirrored(mut solved: Solved) -> Solved {
    let names: Vec<&'static str> = solved.controls.iter().map(|(n, _)| *n).collect();
    for (name, _) in &mut solved.controls {
        *name = swapped(name, &names);
    }
    solved.gaze = [solved.gaze[1], solved.gaze[0]].map(|g| Vec2::new(-g.x, g.y));
    // A reflection across x: turns about y and z go the other way.
    let q = solved.head;
    solved.head = Quat::from_xyzw(q.x, -q.y, -q.z, q.w);
    solved
}

/// The control on the other side ("Blink_Left" for "Blink_Right"), or the
/// same one when it has no side.
fn swapped(control: &'static str, names: &[&'static str]) -> &'static str {
    let other = if let Some(base) = control.strip_suffix("_Left") {
        format!("{base}_Right")
    } else if let Some(base) = control.strip_suffix("_Right") {
        format!("{base}_Left")
    } else {
        return control;
    };
    names
        .iter()
        .copied()
        .find(|c| *c == other)
        .unwrap_or(control)
}
