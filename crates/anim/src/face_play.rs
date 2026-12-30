//! A face over time (facial animation F4): expressions blending in and
//! out, the layer stack, and the face's own motion (blinks, gaze, idle).
//!
//! Each frame a face's controls are built up layer by layer, in its
//! `LayerOrder`, lowest first: Base (the FaceControls' own properties),
//! Expression (`SetExpression`'s, blended in priority order), Dialogue
//! (lip sync, F5), Procedural (blinks, gaze and idle motion, worked out
//! from what's under them) and Override (`SetOverride`'s). Each layer
//! covers some controls by some amount; an Override layer replaces what's
//! under it by that amount times its weight and mask, an Additive one adds
//! to it.

use std::sync::OnceLock;

use axcenity_assets::{FaceExpression, FaceExpressions, Pose, Rig, expression_name};
use axcenity_core::face::{
    CaptureMask, CapturePart, ExpressionPlay, FACE_CONTROLS, FaceBlend, FaceLayer,
    FaceLayerSetting, FaceState, face_control,
};
use glam::{Vec2, Vec3};

use crate::face::FaceRig;
use crate::face_life::{Accent, Life, LifeFrame};

/// The built-in expressions, in the order of the 48 Paul's reference
/// sheets name (2026-12-23), with his spec's `Crying` (2026-11-14) after
/// `Grief`. The sheets' `Disgust` and `Fear` are the spec's `Disgusted`
/// and `Fearful`, and `Rolling Eyes` is `EyeRoll`.
pub const BUILT_IN_EXPRESSIONS: &[&str] = &[
    "Neutral",
    "Happy",
    "Sad",
    "Angry",
    "Surprised",
    "Fearful",
    "Disgusted",
    "Confused",
    "Contempt",
    "Excited",
    "Pain",
    "Exhausted",
    "Worried",
    "Frustrated",
    "Laughing",
    "Determined",
    "Disappointed",
    "Proud",
    "Embarrassed",
    "Thoughtful",
    "Bored",
    "Awestruck",
    "Sneaky",
    "Skeptical",
    "Terrified",
    "Paranoid",
    "Shocked",
    "Grief",
    "Crying",
    "Menacing",
    "Suspicious",
    "Relieved",
    "Guilty",
    "Resolute",
    "Pleading",
    "Dazed",
    "Wincing",
    "Straining",
    "Panting",
    "Screaming",
    "Smirk",
    "Concentrating",
    "Sleepy",
    "Yawning",
    "Shivering",
    "Pouting",
    "EyeRoll",
    "Winking",
    "Disbelief",
];

fn built_ins() -> &'static [(&'static str, FaceExpression)] {
    static BUILT_INS: OnceLock<Vec<(&'static str, FaceExpression)>> = OnceLock::new();
    BUILT_INS.get_or_init(|| {
        macro_rules! preset {
            ($name:literal) => {
                (
                    $name,
                    FaceExpression::from_json(include_str!(concat!(
                        "../faces/expressions/",
                        $name,
                        ".expression.json"
                    )))
                    .expect("built-in expression"),
                )
            };
        }
        vec![
            preset!("Neutral"),
            preset!("Happy"),
            preset!("Sad"),
            preset!("Angry"),
            preset!("Surprised"),
            preset!("Fearful"),
            preset!("Disgusted"),
            preset!("Confused"),
            preset!("Contempt"),
            preset!("Excited"),
            preset!("Pain"),
            preset!("Exhausted"),
            preset!("Worried"),
            preset!("Frustrated"),
            preset!("Laughing"),
            preset!("Determined"),
            preset!("Disappointed"),
            preset!("Proud"),
            preset!("Embarrassed"),
            preset!("Thoughtful"),
            preset!("Bored"),
            preset!("Awestruck"),
            preset!("Sneaky"),
            preset!("Skeptical"),
            preset!("Terrified"),
            preset!("Paranoid"),
            preset!("Shocked"),
            preset!("Grief"),
            preset!("Crying"),
            preset!("Menacing"),
            preset!("Suspicious"),
            preset!("Relieved"),
            preset!("Guilty"),
            preset!("Resolute"),
            preset!("Pleading"),
            preset!("Dazed"),
            preset!("Wincing"),
            preset!("Straining"),
            preset!("Panting"),
            preset!("Screaming"),
            preset!("Smirk"),
            preset!("Concentrating"),
            preset!("Sleepy"),
            preset!("Yawning"),
            preset!("Shivering"),
            preset!("Pouting"),
            preset!("EyeRoll"),
            preset!("Winking"),
            preset!("Disbelief"),
        ]
    })
}

/// A built-in expression by name (any case).
pub fn built_in_expression(name: &str) -> Option<&'static FaceExpression> {
    built_ins()
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(name))
        .map(|(_, expression)| expression)
}

/// The expression `name` names: the project's (by name or path) before a
/// built-in one.
pub fn find_expression<'a>(project: &'a FaceExpressions, name: &str) -> Option<&'a FaceExpression> {
    project
        .find(name)
        .map(|(_, expression)| expression)
        .or_else(|| built_in_expression(name))
}

/// Every expression a project can use by name: its own, then the
/// built-in ones it doesn't replace.
pub fn expression_names(project: &FaceExpressions) -> Vec<String> {
    let mut names: Vec<String> = project
        .expressions
        .iter()
        .map(|(path, expression)| expression_name(path, expression).to_owned())
        .collect();
    for name in BUILT_IN_EXPRESSIONS {
        if !names.iter().any(|known| known.eq_ignore_ascii_case(name)) {
            names.push((*name).to_owned());
        }
    }
    names
}

/// One layer's say over each control: how much it covers it (0 to 1) and
/// its value times that ("premultiplied").
#[derive(Clone, Debug, PartialEq)]
pub struct LayerValues {
    pub value: Vec<f32>,
    pub cover: Vec<f32>,
}

impl LayerValues {
    pub fn empty() -> Self {
        Self {
            value: vec![0.0; FACE_CONTROLS.len()],
            cover: vec![0.0; FACE_CONTROLS.len()],
        }
    }

    /// Sets `control` to `value` over what's covered so far, by `amount`.
    fn cover(&mut self, control: usize, value: f32, amount: f32) {
        let amount = amount.clamp(0.0, 1.0);
        self.value[control] = self.value[control] * (1.0 - amount) + value * amount;
        self.cover[control] = self.cover[control] * (1.0 - amount) + amount;
    }
}

/// The controls that part the lips and bare the teeth (FACS AU25 to AU27,
/// and the upper lip's raise, AU10). At part strength an expression's
/// corners and cheeks lead and these follow: each takes the strength to
/// the power `PARTING_LATER`, so a Happy at 25 % lifts its corners a
/// quarter of the way with the lips still nearly together. Taken alike,
/// the lips parted before the corners lifted, and a weak smile read as
/// unease (the coordinator beside Paul's references, 2026-12-24).
const PARTING: &[&str] = &[
    "Jaw_Open",
    "Mouth_Open",
    "Upper_Lip_Raise",
    "Upper_Lip_Raise_Left",
    "Upper_Lip_Raise_Right",
    "Lower_Lip_Lower",
    "Lower_Lip_Lower_Left",
    "Lower_Lip_Lower_Right",
    "Smile_Corner_Left",
    "Smile_Corner_Right",
];

/// See [`PARTING`].
pub const PARTING_LATER: f32 = 1.8;

/// The controls that lift the corners and cheeks and narrow the eyes from
/// below (FACS AU12 and AU6): at part strength they come in sooner, each
/// taking the strength to the power `LEADING_SOONER`. At a straight share
/// a Happy at 25 % lifted its corners too little to read and looked
/// neutral or stern with its lips closed (the coordinator, 2026-12-24).
const LEADING: &[&str] = &[
    "Mouth_Smile_Left",
    "Mouth_Smile_Right",
    "Lip_Corner_Pull_Left",
    "Lip_Corner_Pull_Right",
    "Cheek_Raise_Left",
    "Cheek_Raise_Right",
    "Eye_Squint_Left",
    "Eye_Squint_Right",
];

/// See [`LEADING`].
pub const LEADING_SOONER: f32 = 0.55;

/// The share of an expression's value `control` takes at `strength`: the
/// strength itself, or between 0 and 1 its power `PARTING_LATER` for a
/// control in [`PARTING`] and `LEADING_SOONER` for one in [`LEADING`]
/// (full strength and past it unchanged).
pub fn strength_for(control: &str, strength: f32) -> f32 {
    if !(0.0..1.0).contains(&strength) {
        strength
    } else if PARTING.contains(&control) {
        strength.powf(PARTING_LATER)
    } else if LEADING.contains(&control) {
        strength.powf(LEADING_SOONER)
    } else {
        strength
    }
}

/// Eases 0 to 1 in and out.
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Moves `value` toward `target` by `step`.
pub(crate) fn approach(value: f64, target: f64, step: f64) -> f64 {
    if (target - value).abs() <= step {
        target
    } else {
        value + step * (target - value).signum()
    }
}

/// Moves `state`'s expressions on by `dt` seconds (dropping those that
/// have faded out) and returns the Expression layer. An expression that
/// can't be found is dropped and its name added to `unknown`.
#[cfg(test)]
pub(crate) fn advance_expressions(
    state: &mut FaceState,
    project: &FaceExpressions,
    dt: f64,
    unknown: &mut Vec<String>,
) -> LayerValues {
    advance_expressions_staggered(state, project, dt, 0.0, unknown)
}

/// When each part of the face moves as an expression arrives, at the
/// default stagger: seconds after the brows it starts, and how long it
/// takes as a share of the expression's transition. The brows lead, the
/// eyes come just after them and settle quickest, the cheeks and nose
/// follow, and the mouth and jaw come last, about a fifth of a second
/// behind, as a real face's do (the brows and lids are on the feeling
/// first; the mouth, heavier, follows). Going, the same times run back:
/// the mouth lets go first and the eyes and brows hold the feeling
/// longest. All of it was the brows and the mouth 60 to 100 ms apart with
/// the same length, which read as one block moving.
fn stagger_timing(group: axcenity_core::face::FaceGroup) -> (f64, f64) {
    use axcenity_core::face::FaceGroup;
    match group {
        FaceGroup::Eyebrows => (0.0, 1.0),
        FaceGroup::Eyes => (0.03, 0.7),
        FaceGroup::CheeksAndNose => (0.1, 1.0),
        FaceGroup::Neck => (0.14, 1.2),
        FaceGroup::Mouth | FaceGroup::JawAndTongue => (0.2, 1.2),
    }
}

/// The stagger the times in [`stagger_timing`] are for
/// (ExpressionStagger's default); others scale them.
const STAGGER_DEFAULT: f64 = 0.25;

/// A transition this short or longer keeps [`stagger_timing`]'s whole
/// delays; a shorter one (a startle, a flinch) shrinks them with it, down
/// to [`SHORTEST_DELAYS`] of them.
const DELAYS_FROM: f64 = 0.25;
const SHORTEST_DELAYS: f64 = 0.4;

/// How much longer a face takes to let an expression go than to take it
/// on, at the default stagger: feelings come quickly and fade slowly.
const LEAVING_SLOWER: f64 = 1.5;

/// The parts' times for one expression's transition of `seconds` at
/// `stagger`: each group's start and length (seconds), and the time the
/// whole takes.
struct Staggered {
    start: [f64; 5],
    length: [f64; 5],
    whole: f64,
    /// Times the whole takes to go.
    leaving: f64,
}

impl Staggered {
    fn new(seconds: f64, stagger: f64) -> Self {
        use axcenity_core::face::FaceGroup;
        let scale = stagger / STAGGER_DEFAULT;
        let shaped = scale.min(1.0);
        let delays = (seconds / DELAYS_FROM).clamp(SHORTEST_DELAYS, 1.0);
        let mut times = Self {
            start: [0.0; 5],
            length: [seconds; 5],
            whole: seconds,
            leaving: 1.0 + (LEAVING_SLOWER - 1.0) * shaped,
        };
        for group in [
            FaceGroup::Eyebrows,
            FaceGroup::Eyes,
            FaceGroup::CheeksAndNose,
            FaceGroup::Neck,
            FaceGroup::Mouth,
        ] {
            let (start, share) = stagger_timing(group);
            let slot = Self::slot(group);
            times.start[slot] = start * scale * delays;
            times.length[slot] = seconds * (1.0 + (share - 1.0) * shaped);
            times.whole = times.whole.max(times.start[slot] + times.length[slot]);
        }
        times
    }

    fn slot(group: axcenity_core::face::FaceGroup) -> usize {
        use axcenity_core::face::FaceGroup;
        match group {
            FaceGroup::Eyebrows => 0,
            FaceGroup::Eyes => 1,
            FaceGroup::CheeksAndNose => 2,
            FaceGroup::Neck => 3,
            FaceGroup::Mouth | FaceGroup::JawAndTongue => 4,
        }
    }

    /// How far `group` is in, 0 to 1, when the whole is `presence` of the
    /// way in.
    fn presence(&self, group: axcenity_core::face::FaceGroup, presence: f64) -> f64 {
        let slot = Self::slot(group);
        if self.length[slot] <= 0.0 {
            return if presence > 0.0 { 1.0 } else { 0.0 };
        }
        ((presence * self.whole - self.start[slot]) / self.length[slot]).clamp(0.0, 1.0)
    }
}

/// `advance_expressions` with the face's parts out of step by `stagger`
/// (ExpressionStagger, 0 to 0.5; 0.25 is [`stagger_timing`]'s times), as a
/// real face's are, and letting go slower than they came. 0 moves every
/// part together, as fast as the transition says (a hit reaction's
/// flinch).
pub(crate) fn advance_expressions_staggered(
    state: &mut FaceState,
    project: &FaceExpressions,
    dt: f64,
    stagger: f64,
    unknown: &mut Vec<String>,
) -> LayerValues {
    let stagger = if stagger.is_finite() {
        stagger.clamp(0.0, 0.5)
    } else {
        0.0
    };
    let mut layer = LayerValues::empty();
    state.expressions.retain(|play| {
        let found = find_expression(project, &play.name).is_some();
        if !found {
            unknown.push(play.name.clone());
        }
        found
    });
    for play in &mut state.expressions {
        let expression = find_expression(project, &play.name).expect("kept above");
        let seconds = play.transition.unwrap_or(expression.transition as f64);
        let times = Staggered::new(seconds, stagger);
        let whole = if play.target_presence < play.presence {
            times.whole * times.leaving
        } else {
            times.whole
        };
        let step = if whole > 0.0 { dt / whole } else { 1.0 };
        play.presence = approach(play.presence, play.target_presence, step);
        let step = if seconds > 0.0 { dt / seconds } else { 1.0 };
        play.intensity = approach(
            play.intensity,
            play.target_intensity,
            step * play.target_intensity.abs().max(1.0),
        );
    }
    state
        .expressions
        .retain(|play| play.presence > 0.0 || play.target_presence > 0.0);
    let mut plays: Vec<&ExpressionPlay> = state.expressions.iter().collect();
    plays.sort_by_key(|play| (play.priority, play.order));
    for play in plays {
        let expression = find_expression(project, &play.name).expect("kept above");
        let weight = play.weight.clamp(0.0, 1.0);
        if play.presence <= 0.0 || weight <= 0.0 {
            continue;
        }
        let seconds = play.transition.unwrap_or(expression.transition as f64);
        let times = Staggered::new(seconds, stagger);
        let intensity = (play.intensity * expression.intensity as f64) as f32;
        for (name, &value) in &expression.controls {
            let Some(control) = face_control(name) else {
                continue;
            };
            let presence = times.presence(FACE_CONTROLS[control].group, play.presence);
            let amount = (smooth(presence) * weight) as f32;
            let side = side_scale(FACE_CONTROLS[control].name, play.asymmetry as f32);
            if side > 0.0 && amount > 0.0 {
                let strength = strength_for(FACE_CONTROLS[control].name, intensity);
                layer.cover(control, value * strength * side, amount);
            }
        }
    }
    layer
}

/// How much of a control `asymmetry` keeps: -1 keeps only the left side's
/// controls, 1 only the right side's, 0 both.
fn side_scale(control: &str, asymmetry: f32) -> f32 {
    let asymmetry = asymmetry.clamp(-1.0, 1.0);
    if control.ends_with("_Left") {
        1.0 - asymmetry.max(0.0)
    } else if control.ends_with("_Right") {
        1.0 + asymmetry.min(0.0)
    } else {
        1.0
    }
}

/// Where the face's own motion has got to this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Procedural {
    /// How closed each eye is by blinking, left then right.
    pub blink: [f32; 2],
    /// A point to look at in the model file's space, and how much.
    pub gaze: Option<(Vec3, f32)>,
    /// Idle eye darts, in degrees (toward the left, up).
    pub saccade: Vec2,
    /// Idle brow drift, added to both brows' raise.
    pub brow: f32,
    /// The face's and body's life (`face_life.rs`): small face movements,
    /// glances, the head and the breath.
    pub life: LifeFrame,
    /// Speech's accents over it: brows, and a nod or tilt.
    pub accent: Accent,
}

/// With nothing to look at, the share of darts that go somewhere else
/// to rest, and how far that can be (degrees to the side, up or down, at
/// full idle motion).
const LOOK_ELSEWHERE: f64 = 0.35;
const LOOK_SPOT: Vec2 = Vec2::new(28.0, 14.0);

/// Seconds a face takes to be its own again once a performance lets go.
pub(crate) const CAPTURE_RELEASE: f64 = 0.3;

impl Procedural {
    /// Leaves to a performance what `held` says it holds: the blinks (the
    /// eyes), the gaze and its darts and glances, the brows' drift and
    /// speech's brow accent, the head's own turns and speech's nods, and
    /// the life's small moves of each part. The breath and the body's sway
    /// go on.
    pub(crate) fn leave_to(&mut self, held: &CaptureMask) {
        if held.is_empty() {
            return;
        }
        let keep = |part| 1.0 - held.get(part);
        for blink in &mut self.blink {
            *blink *= keep(CapturePart::Eyes);
        }
        let gaze = keep(CapturePart::Gaze);
        if let Some((_, amount)) = &mut self.gaze {
            *amount *= gaze;
        }
        self.saccade *= gaze;
        self.life.away *= gaze;
        let brows = keep(CapturePart::Brows);
        self.brow *= brows;
        self.accent.brow_raise *= brows;
        self.accent.brow_inner *= brows;
        let head = keep(CapturePart::Head);
        self.accent.head_pitch *= head;
        self.accent.head_roll *= head;
        self.life.head_turn *= head;
        if let Some((_, share)) = &mut self.life.head_point {
            *share *= head;
        }
        for (control, amount) in &mut self.life.face {
            *amount *= 1.0 - held.of_control(*control);
        }
    }
}

/// Everything a face's controls are made from this frame.
#[derive(Clone, Debug)]
pub(crate) struct FaceLayers {
    pub base: Vec<f32>,
    pub expression: LayerValues,
    /// Lip sync (F5).
    pub dialogue: LayerValues,
    pub procedural: Procedural,
    pub overrides: Vec<(usize, f32)>,
    pub order: Vec<FaceLayer>,
    pub settings: Vec<FaceLayerSetting>,
    /// The character's own lid placement, over everything.
    pub lids: LidPlacement,
}

/// The MeshPart attributes that place a character's lids at rest (set by
/// the Upper lid height and Lower lid height sliders): `UpperLidHeight`
/// from -1 (heavy) to 1 (wide), `LowerLidHeight` from 0 to 1 (raised).
pub const LID_ATTRIBUTES: [&str; 2] = ["UpperLidHeight", "LowerLidHeight"];

/// How much of each eye control a lid slider at 1 adds: the upper lid
/// raised takes `Eye_Wide`, lowered `Eye_Closed`, the lower lid raised
/// `Lower_Lid_Raise` (since 2026-12-29: it lifts the lower lid alone, about
/// as far as `Eye_Squint`, which also drops the upper lid).
const UPPER_RAISED: f32 = 0.5;
const UPPER_LOWERED: f32 = 0.3;
const LOWER_RAISED: f32 = 0.5;

/// A character's own lid placement (Paul, 2026-12-24: "upper and lower
/// eyelid placement"). It isn't a shape baked into the face: an upper lid
/// moved by a shape would no longer meet the lower one in a blink, or
/// would pass it. It adds to the eye controls instead, by as much of the
/// eye as is still open, so a blink or a closed eye shuts as it always
/// does and the placement comes back as the eye opens.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LidPlacement {
    /// -1 (heavy) to 1 (wide).
    pub upper: f32,
    /// 0 to 1 (raised).
    pub lower: f32,
}

impl LidPlacement {
    /// From the attributes `value` gives ([`LID_ATTRIBUTES`]); a missing
    /// or non-finite one is 0, and each is kept to its range.
    pub fn from_attributes(value: impl Fn(&str) -> Option<f64>) -> Self {
        let read = |name| value(name).filter(|v| v.is_finite()).unwrap_or(0.0) as f32;
        Self {
            upper: read(LID_ATTRIBUTES[0]).clamp(-1.0, 1.0),
            lower: read(LID_ATTRIBUTES[1]).clamp(0.0, 1.0),
        }
    }

    /// Adds the placement to the face's controls `out` (composed, with
    /// the blink already limited), each eye by how open it still is.
    pub fn apply(&self, out: &mut [f32]) {
        if *self == Self::default() {
            return;
        }
        let room = blink_room(out);
        let sides = [
            (
                "Blink_Left",
                "Eye_Wide_Left",
                "Eye_Closed_Left",
                "Lower_Lid_Raise_Left",
            ),
            (
                "Blink_Right",
                "Eye_Wide_Right",
                "Eye_Closed_Right",
                "Lower_Lid_Raise_Right",
            ),
        ];
        for (eye, (blink, wide, closed, lower)) in sides.into_iter().enumerate() {
            let (Some(blink), Some(wide), Some(closed), Some(lower)) = (
                face_control(blink),
                face_control(wide),
                face_control(closed),
                face_control(lower),
            ) else {
                continue;
            };
            let open = (room[eye] - out[blink]).clamp(0.0, 1.0);
            let mut add = |control: usize, amount: f32| {
                out[control] = (out[control] + amount * open).clamp(0.0, 1.0);
            };
            if self.upper > 0.0 {
                add(wide, self.upper * UPPER_RAISED);
            } else {
                add(closed, -self.upper * UPPER_LOWERED);
            }
            add(lower, self.lower * LOWER_RAISED);
        }
    }
}

/// How much of the way to shut each control already takes an eye at 1,
/// which a blink then leaves alone. A head made for the standard controls
/// is built to these shares: they are the most the retired realistic head's
/// squint, raised cheek and lowered brow close its eye anywhere along
/// the lids (the build measures them, `face.blink_shares` in its report).
type BlinkYields = (&'static str, [(&'static str, f32); 4]);
pub(crate) const BLINK_YIELDS: [BlinkYields; 2] = [
    (
        "Blink_Left",
        [
            ("Eye_Closed_Left", 1.0),
            ("Eye_Squint_Left", 0.71),
            ("Cheek_Raise_Left", 0.31),
            ("Brow_Lower_Left", 0.26),
        ],
    ),
    (
        "Blink_Right",
        [
            ("Eye_Closed_Right", 1.0),
            ("Eye_Squint_Right", 0.71),
            ("Cheek_Raise_Right", 0.31),
            ("Brow_Lower_Right", 0.26),
        ],
    ),
];

/// How much of each eye (left, right) is left for a blink to close, by
/// `controls`: what the controls in [`BLINK_YIELDS`] haven't closed.
pub(crate) fn blink_room(controls: &[f32]) -> [f32; 2] {
    BLINK_YIELDS.map(|(_, yields)| {
        let closed: f32 = yields
            .iter()
            .filter_map(|(control, share)| {
                let value = controls.get(face_control(control)?)?;
                Some(value.clamp(0.0, 1.0) * share)
            })
            .sum();
        (1.0 - closed).max(0.0)
    })
}

impl FaceLayers {
    /// The face's controls: every layer over the ones under it. `rig` and
    /// `pose` (the body's, done) aim the gaze.
    pub fn compose(&self, face: &FaceRig, rig: Option<&Rig>, pose: Option<&Pose>) -> Vec<f32> {
        let mut out = vec![0.0; FACE_CONTROLS.len()];
        for &layer in &self.order {
            let setting = &self.settings[layer as usize];
            let values = match layer {
                FaceLayer::Base => LayerValues {
                    value: self.base.clone(),
                    cover: vec![1.0; FACE_CONTROLS.len()],
                },
                FaceLayer::Expression => self.expression.clone(),
                FaceLayer::Dialogue => self.dialogue.clone(),
                FaceLayer::Procedural => self.procedural(&out, face, rig, pose),
                FaceLayer::Override => {
                    let mut values = LayerValues::empty();
                    for &(control, value) in &self.overrides {
                        values.cover(control, value, 1.0);
                    }
                    values
                }
            };
            blend(&mut out, &values, setting);
        }
        for value in &mut out {
            *value = value.clamp(0.0, 1.0);
        }
        // `Blink` and `Eye_Closed` both close a lid, and a squint, a raised
        // cheek and a lowered brow each close part of it. Blend shapes add,
        // so a blink closes only what the others leave open, or the upper
        // lid would go on past the lower one (a blink during a laugh).
        for (eye, (blink, _)) in BLINK_YIELDS.into_iter().enumerate() {
            let Some(blink) = face_control(blink) else {
                continue;
            };
            out[blink] = out[blink].min(blink_room(&out)[eye]);
        }
        self.lids.apply(&mut out);
        out
    }

    fn procedural(
        &self,
        below: &[f32],
        face: &FaceRig,
        rig: Option<&Rig>,
        pose: Option<&Pose>,
    ) -> LayerValues {
        let motion = &self.procedural;
        let mut values = LayerValues::empty();
        let index = |name| face_control(name).expect("a standard control");
        for (eye, name) in ["Blink_Left", "Blink_Right"].into_iter().enumerate() {
            if motion.blink[eye] > 0.0 {
                values.cover(index(name), 1.0, motion.blink[eye]);
            }
        }
        let looks = [
            "Eye_Look_Up",
            "Eye_Look_Down",
            "Eye_Look_Left",
            "Eye_Look_Right",
        ]
        .map(index);
        match motion.gaze {
            Some((point, amount)) if amount > 0.0 => {
                let aim = face.gaze(rig, pose, point, motion.saccade);
                let amount = amount * aim.visible;
                for (control, look) in looks.into_iter().zip(aim.look) {
                    values.cover(control, look, amount);
                }
            }
            _ if motion.saccade != Vec2::ZERO => {
                // Darts over whatever the controls have the eyes doing.
                let dart = face.look_from_degrees(motion.saccade);
                let net = [
                    below[looks[0]] - below[looks[1]] + dart[0] - dart[1],
                    below[looks[2]] - below[looks[3]] + dart[2] - dart[3],
                ];
                values.cover(looks[0], net[0].max(0.0), 1.0);
                values.cover(looks[1], (-net[0]).max(0.0), 1.0);
                values.cover(looks[2], net[1].max(0.0), 1.0);
                values.cover(looks[3], (-net[1]).max(0.0), 1.0);
            }
            _ => {}
        }
        // Speech's accent raises the brows, or (below 0) lowers them.
        let raise = motion.brow + motion.accent.brow_raise.max(0.0);
        if raise != 0.0 {
            for name in ["Brow_Raise_Left", "Brow_Raise_Right"] {
                let control = index(name);
                values.cover(control, below[control] + raise, 1.0);
            }
        }
        let lower = (-motion.accent.brow_raise).max(0.0);
        if lower > 0.0 {
            for name in ["Brow_Lower_Left", "Brow_Lower_Right"] {
                let control = index(name);
                values.cover(control, below[control] + lower, 1.0);
            }
        }
        if motion.accent.brow_inner != 0.0 {
            for name in ["Brow_Inward_Left", "Brow_Inward_Right"] {
                let control = index(name);
                values.cover(control, below[control] + motion.accent.brow_inner, 1.0);
            }
        }
        // The face's own small movements, over what's under them.
        for &(control, amount) in &motion.life.face {
            if amount != 0.0 {
                values.cover(control, below[control] + amount, 1.0);
            }
        }
        values
    }
}

/// `values` over `out`, by `setting`'s weight, blend and mask.
fn blend(out: &mut [f32], values: &LayerValues, setting: &FaceLayerSetting) {
    let weight = setting.weight.clamp(0.0, 1.0) as f32;
    if weight == 0.0 {
        return;
    }
    for (control, out) in out.iter_mut().enumerate() {
        let masked = setting
            .mask
            .as_ref()
            .is_some_and(|mask| !mask.contains(&control));
        if masked {
            continue;
        }
        let value = values.value[control] * weight;
        match setting.blend {
            FaceBlend::Override => {
                let cover = values.cover[control] * weight;
                *out = *out * (1.0 - cover) + value;
            }
            FaceBlend::Additive => *out += value,
        }
    }
}

/// How much of a face is worked out (facial LOD, F7), by how far it is
/// from the camera and whether it's in view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FaceLod {
    /// Every frame, everything.
    #[default]
    Full,
    /// 15 times a second, without idle motion.
    Reduced,
    /// 4 times a second, only the controls and expressions (no
    /// blinking, gaze, idle motion or lip sync shown).
    Static,
    /// Not shown: it rests, and its expressions and lip sync only keep
    /// time, twice a second.
    Off,
}

impl FaceLod {
    pub const ALL: [FaceLod; 4] = [
        FaceLod::Full,
        FaceLod::Reduced,
        FaceLod::Static,
        FaceLod::Off,
    ];

    /// The level for a face `distance` units from the camera (`None`
    /// without one) with LodDistance `lod_distance` (0 or less: always
    /// whole), `in_view` or not.
    pub fn of(distance: Option<f32>, lod_distance: f32, in_view: bool) -> Self {
        let Some(distance) = distance.filter(|_| lod_distance > 0.0) else {
            return FaceLod::Full;
        };
        if !in_view || distance >= lod_distance * 4.0 {
            FaceLod::Off
        } else if distance >= lod_distance * 2.0 {
            FaceLod::Static
        } else if distance >= lod_distance {
            FaceLod::Reduced
        } else {
            FaceLod::Full
        }
    }

    /// Seconds between updates at this level (0: every frame).
    pub fn interval(self) -> f64 {
        match self {
            FaceLod::Full => 0.0,
            FaceLod::Reduced => 1.0 / 15.0,
            FaceLod::Static => 0.25,
            FaceLod::Off => 0.5,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FaceLod::Full => "Full",
            FaceLod::Reduced => "Reduced",
            FaceLod::Static => "Expressions only",
            FaceLod::Off => "Off",
        }
    }
}

/// What a face works out this update: its procedural motion (blinks,
/// gaze, idle) and idle motion, and its lip sync, each on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FaceDetail {
    pub procedural: bool,
    pub idle: bool,
    pub dialogue: bool,
    /// The face's life may move the body (breathing, the head): near, and
    /// not a ragdoll (the caller says).
    pub body: bool,
}

impl FaceDetail {
    /// At `lod`, with the FaceControls' ProceduralEnabled `procedural`.
    pub fn at(lod: FaceLod, procedural: bool) -> Self {
        let shown = matches!(lod, FaceLod::Full | FaceLod::Reduced);
        Self {
            procedural: procedural && shown,
            idle: procedural && lod == FaceLod::Full,
            dialogue: shown,
            body: procedural && lod == FaceLod::Full,
        }
    }
}

/// A face's blink settings, from its FaceControls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BlinkSettings {
    pub enabled: bool,
    /// Which eyes: left, right.
    pub eyes: [bool; 2],
    pub interval: (f64, f64),
    pub duration: f64,
    pub double_chance: f64,
    /// How much blinks vary (IdleMotion, 0 to 1): 0 is every blink alike,
    /// as long and as deep, at an even spread of waits; more varies their
    /// length, leaves some short of shut and makes short waits likelier,
    /// as people's are.
    pub variety: f32,
}

/// A face's own motion between frames: blinks, idle darts, the gaze it's
/// following.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FaceMotion {
    random: u64,
    /// Seconds to the next blink, and how far into the one going on.
    blink_wait: f64,
    blinking: Option<f64>,
    /// The blink going on is followed by another.
    double: bool,
    gaze_point: Option<Vec3>,
    gaze_amount: f32,
    saccade: Vec2,
    saccade_target: Vec2,
    saccade_wait: f64,
    /// Where the eyes rest between darts when there's nothing to look at
    /// (degrees toward the left, up).
    look_spot: Vec2,
    time: f64,
    /// This blink's length and how far it shuts the eyes (1: all the way).
    blink_length: f64,
    blink_depth: f64,
    /// Seconds since the last blink ended.
    since_blink: f64,
    /// The face's life (`face_life.rs`).
    pub(crate) life: Life,
    /// What a performance holds of the face, eased back as it lets go.
    held: CaptureMask,
}

impl FaceMotion {
    /// A face's motion, its randomness seeded by `seed` (so two faces don't
    /// blink together, and a face blinks the same way every run).
    pub fn new(seed: u64) -> Self {
        let mut motion = Self {
            random: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
            blink_wait: 0.0,
            blinking: None,
            double: false,
            gaze_point: None,
            gaze_amount: 0.0,
            saccade: Vec2::ZERO,
            saccade_target: Vec2::ZERO,
            saccade_wait: 0.0,
            look_spot: Vec2::ZERO,
            time: 0.0,
            blink_length: 0.15,
            blink_depth: 1.0,
            since_blink: 0.0,
            life: Life::new(seed),
            held: CaptureMask::default(),
        };
        motion.blink_wait = motion.next() * 3.0;
        motion.saccade_wait = motion.next() * 2.0;
        motion
    }

    /// What a performance holds of the face this frame, from what it
    /// holds now (`captured`): a part is taken at once and given back over
    /// [`CAPTURE_RELEASE`] seconds, so the face's own motion and speech fade
    /// in again rather than jump.
    pub fn hold_capture(&mut self, captured: Option<CaptureMask>, dt: f64) -> CaptureMask {
        let now = captured.unwrap_or_default();
        let step = (dt / CAPTURE_RELEASE) as f32;
        for part in CapturePart::ALL {
            let held = self.held.get_mut(part);
            let wanted = now.get(part);
            *held = if wanted >= *held {
                wanted
            } else {
                (*held - step).max(wanted)
            };
        }
        self.held
    }

    /// 0 to 1 (xorshift64*).
    fn next(&mut self) -> f64 {
        self.random ^= self.random >> 12;
        self.random ^= self.random << 25;
        self.random ^= self.random >> 27;
        let bits = self.random.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        bits as f64 / (1u64 << 53) as f64
    }

    /// Moves the blinks on by `dt` and says how closed each eye is.
    pub fn blink(&mut self, settings: &BlinkSettings, dt: f64) -> [f32; 2] {
        // (Asked for by the face's life: a big glance, a phrase's end.)
        let wanted = self.life.take_blink();
        if !settings.enabled {
            self.blinking = None;
            return [0.0; 2];
        }
        let variety = f64::from(settings.variety.clamp(0.0, 1.0));
        let amount = match self.blinking {
            Some(time) => {
                let time = time + dt;
                let duration = self.blink_length;
                if time >= duration {
                    self.blinking = None;
                    self.since_blink = 0.0;
                    let (low, high) = settings.interval;
                    let (low, high) = (low.max(0.05), high.max(low.max(0.05)));
                    self.blink_wait = if std::mem::take(&mut self.double) {
                        0.08
                    } else {
                        // Short waits are likelier than long ones.
                        low + (high - low) * self.next().powf(1.0 + 0.5 * variety)
                    };
                    0.0
                } else {
                    self.blinking = Some(time);
                    // Closing takes 40% of the blink, opening the rest; a
                    // varied one shuts faster and opens slower.
                    let closing = duration * (0.4 - 0.08 * variety);
                    let shut = if time < closing {
                        smooth(time / closing)
                    } else {
                        1.0 - smooth((time - closing) / (duration - closing))
                    };
                    shut * self.blink_depth
                }
            }
            None => {
                self.since_blink += dt;
                self.blink_wait -= dt;
                if wanted && self.since_blink > 0.4 {
                    self.blink_wait = 0.0;
                }
                if self.blink_wait <= 0.0 {
                    self.blinking = Some(0.0);
                    self.double =
                        !self.double && self.next() < settings.double_chance.clamp(0.0, 1.0);
                    let duration = settings.duration.max(0.02);
                    (self.blink_length, self.blink_depth) = if variety > 0.0 {
                        let length = duration * (1.0 + variety * (self.next() * 0.9 - 0.25));
                        let partial = self.next() < 0.15 * variety;
                        let depth = if partial {
                            0.55 + 0.3 * self.next()
                        } else {
                            1.0
                        };
                        (length.max(0.02), depth)
                    } else {
                        (duration, 1.0)
                    };
                }
                0.0
            }
        } as f32;
        [
            if settings.eyes[0] { amount } else { 0.0 },
            if settings.eyes[1] { amount } else { 0.0 },
        ]
    }

    // Speech's cues (the speech module calls these as its phrases and
    // stressed words come).
    /// How much the face is talking now, 0 to 1 (speech's cue): calmer
    /// eye darts, no lip presses of its own.
    pub fn set_talking(&mut self, amount: f32) {
        self.life.set_talking(amount);
    }

    /// Speech's cue that a phrase starts: the eyes may glance away as the
    /// thought starts.
    pub fn cue_phrase_start(&mut self) {
        self.life.cue_phrase_start();
    }

    /// Speech's cue that a phrase ended: usually a blink, and the eyes
    /// come back to the listener.
    pub fn cue_phrase_end(&mut self) {
        self.life.cue_phrase_end();
    }

    /// Speech's cue of a stressed word, `strength` 0 to 1.
    pub fn cue_emphasis(&mut self, strength: f32) {
        self.life.cue_emphasis(strength);
    }

    /// Moves the idle motion on by `dt` at `amount` (0 to 1): eye darts in
    /// degrees, and the brows' drift. `looking`: the eyes have something
    /// to look at (a gaze target, or what the character looks at), so the
    /// darts stay small, round it; with nothing, now and then the eyes go
    /// somewhere else and rest there a while, as a person's do looking
    /// round a room. Darts of a few degrees only, every two seconds, read
    /// as a stare.
    pub fn idle(&mut self, amount: f32, looking: bool, dt: f64) -> (Vec2, f32) {
        self.time += dt;
        let amount = amount.clamp(0.0, 1.0);
        if amount == 0.0 {
            self.saccade = Vec2::ZERO;
            return (Vec2::ZERO, 0.0);
        }
        self.saccade_wait -= dt;
        if self.saccade_wait <= 0.0 {
            self.saccade_wait = 0.6 + 1.9 * self.next();
            if looking {
                self.look_spot = Vec2::ZERO;
            } else if self.next() < LOOK_ELSEWHERE {
                // Mostly sideways, a little more often down than up.
                self.look_spot = Vec2::new(
                    (self.next() as f32 * 2.0 - 1.0) * LOOK_SPOT.x,
                    (self.next() as f32 * 1.6 - 1.0) * LOOK_SPOT.y,
                );
                self.saccade_wait += 1.0 + 2.0 * self.next();
            }
            self.saccade_target = self.look_spot
                + Vec2::new(
                    (self.next() as f32 * 2.0 - 1.0) * 6.0,
                    (self.next() as f32 * 2.0 - 1.0) * 3.0,
                );
        }
        // A dart takes about 40 ms.
        let follow = 1.0 - (-dt as f32 / 0.04).exp();
        self.saccade += (self.saccade_target * self.life.dart_scale() - self.saccade) * follow;
        let drift = 0.04 * ((self.time * 0.7).sin() + 0.5 * (self.time * 1.9 + 1.3).sin()) as f32;
        (self.saccade * amount, drift * amount)
    }

    /// Follows `target` (a point in the model file's space, or none) with
    /// `smoothing` seconds of lag, fading in and out to `weight`. Returns
    /// where the eyes look and how much.
    pub fn gaze(
        &mut self,
        target: Option<Vec3>,
        weight: f32,
        smoothing: f64,
        dt: f64,
    ) -> Option<(Vec3, f32)> {
        let wanted = if target.is_some() {
            weight.clamp(0.0, 1.0)
        } else {
            0.0
        };
        // A quarter of a second to look at something or away.
        self.gaze_amount = approach(self.gaze_amount as f64, wanted as f64, dt * 4.0) as f32;
        if let Some(target) = target {
            let follow = if smoothing > 0.0 {
                1.0 - (-dt / smoothing).exp() as f32
            } else {
                1.0
            };
            let point = self.gaze_point.get_or_insert(target);
            *point += (target - *point) * follow;
        }
        if self.gaze_amount <= 0.0 {
            self.gaze_point = None;
            return None;
        }
        self.gaze_point.map(|point| (point, self.gaze_amount))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_faces_lod_follows_its_distance_and_view() {
        let lod = |distance, in_view| FaceLod::of(distance, 10.0, in_view);
        assert_eq!(lod(None, false), FaceLod::Full, "no camera: whole");
        assert_eq!(lod(Some(5.0), true), FaceLod::Full);
        assert_eq!(lod(Some(10.0), true), FaceLod::Reduced);
        assert_eq!(lod(Some(25.0), true), FaceLod::Static);
        assert_eq!(lod(Some(40.0), true), FaceLod::Off);
        assert_eq!(lod(Some(5.0), false), FaceLod::Off, "out of view");
        assert_eq!(
            FaceLod::of(Some(500.0), 0.0, false),
            FaceLod::Full,
            "0: always whole"
        );
        assert!(FaceLod::Reduced.interval() < FaceLod::Static.interval());

        let full = FaceDetail::at(FaceLod::Full, true);
        assert!(full.procedural && full.idle && full.dialogue);
        let reduced = FaceDetail::at(FaceLod::Reduced, true);
        assert!(reduced.procedural && !reduced.idle && reduced.dialogue);
        let still = FaceDetail::at(FaceLod::Static, true);
        assert!(!still.procedural && !still.dialogue);
        let switched_off = FaceDetail::at(FaceLod::Full, false);
        assert!(!switched_off.procedural && !switched_off.idle && switched_off.dialogue);
    }

    fn play(name: &str, priority: i32, order: u64) -> ExpressionPlay {
        ExpressionPlay {
            name: name.into(),
            intensity: 1.0,
            target_intensity: 1.0,
            presence: 0.0,
            target_presence: 1.0,
            transition: Some(0.5),
            weight: 1.0,
            priority,
            asymmetry: 0.0,
            order,
        }
    }

    /// A built-in expression's value for one control.
    fn preset(expression: &str, control: &str) -> f32 {
        built_in_expression(expression).unwrap().controls[control]
    }

    fn at(layer: &LayerValues, name: &str) -> (f32, f32) {
        let control = face_control(name).unwrap();
        (layer.value[control], layer.cover[control])
    }

    #[test]
    fn every_built_in_expression_reads_and_names_only_controls() {
        assert_eq!(built_ins().len(), BUILT_IN_EXPRESSIONS.len());
        for name in BUILT_IN_EXPRESSIONS {
            let expression = built_in_expression(name).unwrap();
            assert!(!expression.controls.is_empty(), "{name}");
            for (control, value) in &expression.controls {
                assert!(face_control(control).is_some(), "{name}: {control}");
                assert!((0.0..=1.0).contains(value), "{name}: {control} {value}");
            }
        }
        assert!(built_in_expression("happy").is_some());
        assert_eq!(
            expression_names(&FaceExpressions::default()).len(),
            BUILT_IN_EXPRESSIONS.len()
        );
        assert_eq!(BUILT_IN_EXPRESSIONS.len(), 49);
    }

    #[test]
    fn expressions_fade_in_blend_by_priority_and_fade_out() {
        let mut state = FaceState::default();
        state.expressions.push(play("Happy", 0, 0));
        let project = FaceExpressions::default();
        let mut unknown = Vec::new();
        let layer = advance_expressions(&mut state, &project, 0.25, &mut unknown);
        let (value, cover) = at(&layer, "Mouth_Smile_Left");
        assert!((cover - 0.5).abs() < 1e-6, "halfway in, eased: {cover}");
        let smile = preset("Happy", "Mouth_Smile_Left");
        // (The value grows with the fade: half the smile, halfway in.)
        assert!((value - 0.5 * smile).abs() < 1e-6, "{value} {smile}");
        let layer = advance_expressions(&mut state, &project, 0.5, &mut unknown);
        assert_eq!(at(&layer, "Mouth_Smile_Left"), (smile, 1.0));
        assert_eq!(
            at(&layer, "Blink_Left"),
            (0.0, 0.0),
            "Happy leaves blinks alone"
        );

        // Sad at a higher priority goes over Happy where both say something.
        let mut sad = play("Sad", 1, 1);
        sad.presence = 1.0;
        state.expressions.push(sad);
        let layer = advance_expressions(&mut state, &project, 0.0, &mut unknown);
        let frown = preset("Sad", "Mouth_Frown_Left");
        assert_eq!(at(&layer, "Mouth_Frown_Left"), (frown, 1.0));
        assert_eq!(
            at(&layer, "Mouth_Smile_Left"),
            (smile, 1.0),
            "Sad doesn't say"
        );

        // Cleared, Happy fades out and is dropped.
        state.expressions[0].target_presence = 0.0;
        advance_expressions(&mut state, &project, 1.0, &mut unknown);
        assert_eq!(state.expressions.len(), 1);
        assert_eq!(state.expressions[0].name, "Sad");

        state.expressions.push(play("Smug", 0, 2));
        advance_expressions(&mut state, &project, 0.1, &mut unknown);
        assert_eq!(unknown, ["Smug"]);
        assert_eq!(state.expressions.len(), 1);
    }

    #[test]
    fn staggered_the_brows_lead_an_expression_in_and_the_mouth_lets_go_first() {
        let mut state = FaceState::default();
        state.expressions.push(play("Happy", 0, 0));
        let project = FaceExpressions::default();
        let mut unknown = Vec::new();
        let brow = |layer: &LayerValues| at(layer, "Brow_Inward_Left").1;
        let mouth = |layer: &LayerValues| at(layer, "Mouth_Smile_Left").1;
        let layer = advance_expressions_staggered(&mut state, &project, 0.1, 0.25, &mut unknown);
        assert!(
            brow(&layer) > mouth(&layer) + 0.05,
            "{} {}",
            brow(&layer),
            mouth(&layer)
        );
        // The brows take the transition (0.5 s); the mouth, starting 0.2 s
        // later and a fifth slower, is there at 0.8 s.
        let layer = advance_expressions_staggered(&mut state, &project, 0.69, 0.25, &mut unknown);
        assert!(mouth(&layer) < 1.0);
        let layer = advance_expressions_staggered(&mut state, &project, 0.01, 0.25, &mut unknown);
        assert_eq!((brow(&layer), mouth(&layer)), (1.0, 1.0));
        state.expressions[0].target_presence = 0.0;
        let layer = advance_expressions_staggered(&mut state, &project, 0.2, 0.25, &mut unknown);
        assert!(
            mouth(&layer) < brow(&layer) - 0.05,
            "the mouth lets go first"
        );
        // 0 keeps every part together.
        let mut together = FaceState::default();
        together.expressions.push(play("Happy", 0, 0));
        let layer = advance_expressions_staggered(&mut together, &project, 0.1, 0.0, &mut unknown);
        assert_eq!(brow(&layer), mouth(&layer));
    }

    #[test]
    fn the_mouth_follows_the_brows_by_a_fifth_of_a_second_and_a_face_lets_go_slower() {
        let project = FaceExpressions::default();
        let mut unknown = Vec::new();
        let brow = |layer: &LayerValues| at(layer, "Brow_Inward_Left").1;
        let mouth = |layer: &LayerValues| at(layer, "Mouth_Smile_Left").1;
        // When each part first moves, and when it's all the way, in 10 ms
        // steps from the start.
        let run = |stagger: f64, leaving: bool| {
            let mut state = FaceState::default();
            let mut happy = play("Happy", 0, 0);
            if leaving {
                happy.presence = 1.0;
                happy.target_presence = 0.0;
            }
            state.expressions.push(happy);
            let (mut brow_moved, mut mouth_moved, mut done) = (None, None, None);
            for step in 1..=200 {
                let layer = advance_expressions_staggered(
                    &mut state,
                    &project,
                    0.01,
                    stagger,
                    &mut Vec::new(),
                );
                let (b, m) = if leaving {
                    (1.0 - brow(&layer), 1.0 - mouth(&layer))
                } else {
                    (brow(&layer), mouth(&layer))
                };
                let at = step as f64 * 0.01;
                if b > 0.01 && brow_moved.is_none() {
                    brow_moved = Some(at);
                }
                if m > 0.01 && mouth_moved.is_none() {
                    mouth_moved = Some(at);
                }
                if b >= 1.0 && m >= 1.0 && done.is_none() {
                    done = Some(at);
                }
            }
            (brow_moved.unwrap(), mouth_moved.unwrap(), done.unwrap())
        };
        // (`play` gives a transition of 0.5 s.)
        let (brows, mouth_in, arrived) = run(STAGGER_DEFAULT, false);
        let lag = mouth_in - brows;
        assert!((0.15..=0.25).contains(&lag), "the mouth {lag:.2} s behind");
        // Going, the mouth goes first, and it all takes half as long again.
        let (brows_out, mouth_out, gone) = run(STAGGER_DEFAULT, true);
        assert!(mouth_out < brows_out, "{mouth_out} {brows_out}");
        assert!(gone >= arrived * 1.4, "in {arrived:.2} s, out {gone:.2} s");
        // At 0 (fast, for a flinch) every part moves at once, in the
        // transition's own time either way.
        let (brows, mouth, arrived) = run(0.0, false);
        assert_eq!(brows, mouth);
        assert!((arrived - 0.5).abs() < 0.015, "{arrived}");
        let (_, _, gone) = run(0.0, true);
        assert!((gone - 0.5).abs() < 0.015, "{gone}");
        // A startle (Surprised, 0.12 s) keeps its mouth close behind.
        let mut state = FaceState::default();
        state.expressions.push(play("Surprised", 0, 0));
        let times = Staggered::new(0.12, STAGGER_DEFAULT);
        assert!(times.start[4] < 0.1, "{}", times.start[4]);
        let _ = advance_expressions_staggered(&mut state, &project, 0.05, 0.25, &mut unknown);
    }

    #[test]
    fn with_nothing_to_look_at_the_eyes_look_round_and_with_something_they_stay_on_it() {
        let widest = |looking: bool| {
            let mut motion = FaceMotion::new(7);
            let (mut yaw, mut pitch) = (0.0f32, 0.0f32);
            for _ in 0..(30 * 60) {
                let (dart, _) = motion.idle(0.5, looking, 1.0 / 60.0);
                yaw = yaw.max(dart.x.abs());
                pitch = pitch.max(dart.y.abs());
            }
            (yaw, pitch)
        };
        // Default idle motion (0.5), half a minute.
        let (yaw, pitch) = widest(false);
        assert!(
            yaw >= 8.0 && pitch >= 3.0,
            "looking round: {yaw:.1} {pitch:.1}"
        );
        let (yaw, pitch) = widest(true);
        assert!(
            yaw <= 3.0 && pitch <= 1.5,
            "on a target: {yaw:.1} {pitch:.1}"
        );
    }

    #[test]
    fn asymmetry_keeps_one_side() {
        let mut state = FaceState::default();
        // (Excited: a recipe with a control in the middle of the face.)
        let mut excited = play("Excited", 0, 0);
        excited.presence = 1.0;
        excited.asymmetry = -1.0;
        state.expressions.push(excited);
        let layer = advance_expressions(
            &mut state,
            &FaceExpressions::default(),
            0.0,
            &mut Vec::new(),
        );
        let smile = preset("Excited", "Mouth_Smile_Left");
        assert_eq!(at(&layer, "Mouth_Smile_Left"), (smile, 1.0));
        assert_eq!(at(&layer, "Mouth_Smile_Right"), (0.0, 0.0));
        let jaw = preset("Excited", "Jaw_Open");
        assert_eq!(at(&layer, "Jaw_Open"), (jaw, 1.0), "middle controls stay");
    }

    #[test]
    fn blinks_close_and_open_within_their_duration_and_wait_between() {
        let settings = BlinkSettings {
            enabled: true,
            eyes: [true, false],
            interval: (1.0, 1.0),
            duration: 0.2,
            double_chance: 0.0,
            variety: 0.0,
        };
        let mut motion = FaceMotion::new(7);
        let mut closed_at = Vec::new();
        let step = 1.0 / 100.0;
        for frame in 0..600 {
            let [left, right] = motion.blink(&settings, step);
            assert_eq!(right, 0.0, "only the left eye");
            if left > 0.99 {
                closed_at.push(frame as f64 * step);
            }
        }
        // Blinks start a second after the last one ended.
        let starts: Vec<f64> = closed_at
            .windows(2)
            .filter(|pair| pair[1] - pair[0] > 0.5)
            .map(|pair| pair[1] - pair[0])
            .collect();
        assert!(!starts.is_empty());
        for gap in starts {
            assert!((gap - 1.2).abs() < 0.05, "{gap}");
        }
        let off = BlinkSettings {
            enabled: false,
            ..settings
        };
        assert_eq!(motion.blink(&off, 0.5), [0.0, 0.0]);
    }

    #[test]
    fn gaze_follows_with_lag_and_fades_in() {
        let mut motion = FaceMotion::new(1);
        let target = Vec3::new(1.0, 0.0, 5.0);
        let (point, amount) = motion.gaze(Some(target), 1.0, 0.1, 0.125).unwrap();
        assert_eq!(point, target, "starts on its first target");
        assert!((amount - 0.5).abs() < 1e-6);
        let moved = Vec3::new(-1.0, 0.0, 5.0);
        let (point, amount) = motion.gaze(Some(moved), 1.0, 0.1, 0.125).unwrap();
        assert!(point.x < 0.0 && point.x > -1.0, "catching up: {point}");
        assert_eq!(amount, 1.0);
        assert!(motion.gaze(None, 1.0, 0.1, 0.1).is_some(), "fading out");
        assert!(motion.gaze(None, 1.0, 0.1, 1.0).is_none());
    }
}
