//! What a face reads from the World each frame (facial animation F4): its
//! FaceControls' properties, the expressions and overrides scripts set
//! (`World::face_mut`), and where its gaze target is. The layers it makes
//! are composed into controls later, possibly off the main thread
//! ([`crate::face_play::FaceLayers::compose`]).

use std::collections::HashMap;

use axcenity_assets::{Assets, CueKind, LipSync, Model};
use axcenity_core::face::{CaptureMask, FACE_CONTROLS, FaceLayer, FaceState};
use axcenity_core::{ClassName, InstanceId, Value, World};
use glam::{Mat4, Vec3};

use crate::face_life::{Accent, LifeSettings};
use crate::face_play::{
    BlinkSettings, FaceDetail, FaceLayers, FaceMotion, LayerValues, LidPlacement, Procedural,
    advance_expressions_staggered, approach,
};
use crate::lip_sync::{CompiledVisemes, LipStyle, LipTiming, find_viseme_map};
use crate::ragdoll::{placement_with, to_vec3};
use crate::retarget::{HumanBone, HumanoidMap};

/// What a face looks at things with: the viewer's position, and the
/// resting head of each skinned model looked at (by model key).
pub(crate) struct Lookers<'a> {
    pub viewer: Option<Vec3>,
    pub heads: &'a mut HashMap<u64, Option<Vec3>>,
    /// What the character's controller looks at (`look_around.rs`): the
    /// eyes look there with GazeMode Animation.
    pub around: Option<Vec3>,
}

/// The layers of the FaceControls `face` in `owner` (whose model is
/// `model`) this frame, with its expressions and own motion moved on by
/// `dt` seconds, working out only what `detail` says. What's wrong goes
/// in `problems`, one sentence each.
#[allow(clippy::too_many_arguments)]
pub(crate) fn face_layers(
    world: &mut World,
    assets: &Assets,
    face: InstanceId,
    owner: InstanceId,
    model: &Model,
    motion: &mut FaceMotion,
    lookers: Lookers,
    detail: FaceDetail,
    dt: f64,
    problems: &mut Vec<String>,
) -> Option<FaceLayers> {
    let instance = world.get(face)?;
    let name = world.full_name(face).unwrap_or_default();
    let number = |property: &str, default: f64| {
        instance
            .property(property)
            .and_then(Value::as_number)
            .unwrap_or(default)
    };
    let text = |property: &str| {
        instance
            .property(property)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
    };
    let base: Vec<f32> = FACE_CONTROLS
        .iter()
        .map(|control| number(control.name, 0.0) as f32)
        .collect();
    let order = FaceLayer::order(
        instance
            .property("LayerOrder")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    )
    .unwrap_or_else(|why| {
        problems.push(format!("The FaceControls `{name}`'s LayerOrder: {why}."));
        FaceLayer::ALL.to_vec()
    });
    let blink = BlinkSettings {
        enabled: detail.procedural
            && instance.property("BlinkEnabled").and_then(Value::as_bool) != Some(false),
        eyes: match text("BlinkEyes").as_str() {
            "left" => [true, false],
            "right" => [false, true],
            _ => [true, true],
        },
        interval: (
            number("BlinkIntervalMin", 2.0),
            number("BlinkIntervalMax", 6.0),
        ),
        duration: number("BlinkDuration", 0.15),
        double_chance: number("DoubleBlinkChance", 0.15),
        variety: 0.0,
    };
    let idle = if detail.idle {
        number("IdleMotion", 0.5) as f32
    } else {
        0.0
    };
    // The face's life (`face_life.rs`): Liveliness, shared out by
    // GlanceAway, HeadMotion and Breathing. The face's part only up close,
    // like the idle motion.
    let liveliness = number("Liveliness", 0.5).clamp(0.0, 1.0) as f32;
    let share = |property: &str| liveliness * number(property, 1.0).clamp(0.0, 1.0) as f32;
    let up_close = if detail.idle { 1.0 } else { 0.0 };
    let life = LifeSettings {
        idle: liveliness * up_close,
        glance: share("GlanceAway") * up_close,
        head: share("HeadMotion"),
        breathing: share("Breathing"),
        body: detail.body,
    };
    let blink = BlinkSettings {
        variety: liveliness,
        ..blink
    };
    let stagger = number("ExpressionStagger", 0.25);
    let expressiveness = number("SpeechExpressiveness", 1.0) as f32;
    let timing = LipTiming {
        smoothing: number("LipSyncSmoothing", 0.06),
        anticipation: number("LipSyncAnticipation", 0.04),
        style: LipStyle::from_name(&text("LipSyncStyle")),
    };
    let map_name = instance
        .property("VisemeMap")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let smoothing = number("GazeSmoothing", 0.12);
    let weight = number("GazeWeight", 1.0) as f32;
    let gaze_mode = if detail.procedural {
        text("GazeMode")
    } else {
        String::new()
    };
    let gaze_at = match gaze_mode.as_str() {
        "camera" => lookers.viewer,
        "target" => instance
            .property("GazeTarget")
            .and_then(Value::as_instance)
            .and_then(|target| look_point(world, assets, lookers.heads, target)),
        "position" => instance
            .property("GazePosition")
            .and_then(Value::as_vector3)
            .map(to_vec3),
        "animation" | "" => lookers.around,
        other => {
            problems.push(format!(
                "The FaceControls `{name}` has GazeMode `{other}`; it can be Animation, Camera, Target or Position."
            ));
            None
        }
    };
    // Into the model file's space, where the face's bones are.
    let fit = model.rig.as_ref().map_or(Mat4::IDENTITY, |rig| rig.fit);
    let gaze_at = gaze_at
        .zip(placement_with(world, owner, fit))
        .map(|(point, place)| place.inverse().transform_point3(point))
        .filter(|point| point.is_finite());

    // Whether the Sound a lip sync keeps time with plays, and how fast:
    // `None` without one, `Some(None)` once it's gone.
    let sound = world
        .face(face)
        .and_then(|state| state.lip_sync.as_ref())
        .and_then(|play| play.sound)
        .map(|sound| {
            world.get(sound).map(|sound| {
                (
                    sound.property("Playing").and_then(Value::as_bool) == Some(true),
                    sound
                        .property("PlaybackSpeed")
                        .and_then(Value::as_number)
                        .unwrap_or(1.0),
                )
            })
        });

    let expressions = assets.face_expressions();
    let state = world.face_mut(face)?;
    // What a performance playing on the face holds of it (face capture).
    let held = motion.hold_capture(state.captured, dt);
    let (mut dialogue, spoken) = advance_lip_sync(
        state,
        assets,
        sound,
        (&map_name, timing, expressiveness),
        dt,
        &name,
        problems,
    );
    leave_to_capture(&mut dialogue, &held);
    if !detail.dialogue {
        // Kept in time, but not shown.
        dialogue = LayerValues::empty();
    }
    let mut unknown = Vec::new();
    let mut expression =
        advance_expressions_staggered(state, &expressions, dt, stagger, &mut unknown);
    speak_over(&mut dialogue, &mut expression);
    for missing in unknown {
        problems.push(format!(
            "The FaceControls `{name}` was given the expression `{missing}`, which isn't built in or a `*.expression.json` file in assets/faces/expressions, so it's skipped."
        ));
    }
    let settings = FaceLayer::ALL.map(|layer| state.layer(layer)).to_vec();
    let overrides = state
        .overrides
        .iter()
        .map(|(&control, &value)| (control, value as f32))
        .collect();

    let (saccade, brow) = motion.idle(idle, gaze_at.is_some(), dt);
    let gaze = motion.gaze(gaze_at, weight, smoothing, dt);
    // Speech's cues, before the life's step so it answers them this frame.
    motion.set_talking(spoken.talking);
    for &(kind, strength) in &spoken.cues {
        match kind {
            CueKind::PhraseStart => motion.cue_phrase_start(),
            CueKind::PhraseEnd | CueKind::Question => motion.cue_phrase_end(),
            CueKind::Emphasis => motion.cue_emphasis(strength),
        }
    }
    let life = motion.life.step(&life, gaze, dt);
    // (After the life's step: a big glance may ask for a blink now.)
    let blink = motion.blink(&blink, dt);
    // The character's own lid placement, on its MeshPart (the sliders').
    let lids = world.get(owner).map_or_else(LidPlacement::default, |part| {
        LidPlacement::from_attributes(|name| part.attribute(name).and_then(Value::as_number))
    });
    let mut procedural = Procedural {
        blink,
        gaze,
        saccade: saccade + life.away,
        brow,
        life,
        accent: if detail.procedural {
            spoken.accent
        } else {
            Accent::default()
        },
    };
    procedural.leave_to(&held);
    Some(FaceLayers {
        base,
        expression,
        dialogue,
        procedural,
        overrides,
        order,
        settings,
        lids,
    })
}

/// The Dialogue layer `dialogue` without what a performance holds
/// (`held`): its mouth, and the mood's brows and eyes, give way, while the
/// lip sync keeps time underneath so it comes back in step.
fn leave_to_capture(dialogue: &mut LayerValues, held: &CaptureMask) {
    if held.is_empty() {
        return;
    }
    for control in 0..dialogue.value.len() {
        let keep = 1.0 - held.of_control(control);
        dialogue.value[control] *= keep;
        dialogue.cover[control] *= keep;
    }
}

/// What a line being said does this frame beyond the mouth: the brows'
/// and head's accent (by SpeechExpressiveness and the line's weight), how
/// much the face is talking, and the cues it passed since the last frame.
#[derive(Clone, Debug, Default, PartialEq)]
struct Spoken {
    accent: Accent,
    talking: f32,
    cues: Vec<(CueKind, f32)>,
}

impl Spoken {
    /// `clip` said from `from` to `to` seconds, at `weight`, with the
    /// accent at `expressiveness`.
    fn of(clip: &LipSync, from: f64, to: f64, expressiveness: f32, weight: f32) -> Self {
        let mood = crate::speech::mood_at(clip, to);
        let said = crate::speech::SpeechAccent::at(&clip.cues, mood, to, expressiveness);
        let accent = Accent {
            brow_raise: said.brow_raise * weight,
            brow_inner: said.brow_inner * weight,
            head_pitch: said.head_pitch * weight,
            head_roll: said.head_roll * weight,
        };
        // Talking from each phrase's start to its end; a lip sync without
        // phrase cues (an older file, a rough one from a sound) talks for
        // its whole length.
        let phrased = clip.cues.iter().any(|cue| cue.kind == CueKind::PhraseStart);
        let inside = if phrased {
            let mut inside = false;
            for cue in clip.cues.iter().filter(|cue| cue.time <= to) {
                match cue.kind {
                    CueKind::PhraseStart => inside = true,
                    CueKind::PhraseEnd | CueKind::Question => inside = false,
                    CueKind::Emphasis => {}
                }
            }
            inside
        } else {
            to <= clip.duration
        };
        let cues = clip
            .cues
            .iter()
            .filter(|cue| cue.time > from && cue.time <= to)
            .map(|cue| (cue.kind, cue.strength))
            .collect();
        Self {
            accent,
            talking: if inside { weight } else { 0.0 },
            cues,
        }
    }
}

/// Moves the lip sync `state` plays on by `dt` (while its Sound plays, if
/// it has one) and returns the Dialogue layer, dropping it once it has
/// faded out, with what the line does beyond the mouth. `sound` is whether
/// its Sound plays and how fast (`None` without one, `Some(None)` once the
/// Sound is gone).
fn advance_lip_sync(
    state: &mut FaceState,
    assets: &Assets,
    sound: Option<Option<(bool, f64)>>,
    (map_name, timing, expressiveness): (&str, LipTiming, f32),
    dt: f64,
    name: &str,
    problems: &mut Vec<String>,
) -> (LayerValues, Spoken) {
    let Some(play) = state.lip_sync.as_mut() else {
        return (LayerValues::empty(), Spoken::default());
    };
    // A script's typed line is made here, the first time, on every machine.
    if play.path.starts_with(crate::speech::SAY_PREFIX)
        && assets.lip_sync(&play.path).is_err()
        && let Some(line) = crate::speech::said_line(&play.path)
    {
        assets.insert_lip_sync(&play.path, line);
    }
    let clip = match assets.lip_sync(&play.path) {
        Ok(clip) => clip,
        Err(why) => {
            problems.push(format!(
                "The FaceControls `{name}` can't play the lip sync `{}`: {why}.",
                play.path
            ));
            state.lip_sync = None;
            return (LayerValues::empty(), Spoken::default());
        }
    };
    let before = play.time;
    let rate = match sound {
        None => Some(1.0),
        Some(None) => None,
        Some(Some((true, speed))) => {
            play.heard = true;
            Some(speed)
        }
        Some(Some((false, _))) => None,
    };
    let sound_ended = matches!(sound, Some(None)) || (play.heard && rate.is_none());
    if let Some(rate) = rate {
        play.time += dt * play.speed * rate;
    }
    let over = play.time > clip.duration + timing.smoothing.max(0.0) + timing.anticipation.abs();
    if sound_ended || over {
        play.target_weight = 0.0;
    }
    let step = if play.fade > 0.0 { dt / play.fade } else { 1.0 };
    play.weight = approach(play.weight, play.target_weight, step);
    if play.weight <= 0.0 && play.target_weight <= 0.0 {
        state.lip_sync = None;
        return (LayerValues::empty(), Spoken::default());
    }
    let maps = assets.viseme_maps();
    let map = find_viseme_map(&maps, map_name).unwrap_or_else(|| {
        problems.push(format!(
            "The FaceControls `{name}` has VisemeMap `{map_name}`, which isn't a `*.visemes.json` file in assets/faces/visemes, so the built-in one is used."
        ));
        crate::lip_sync::default_viseme_map()
    });
    let (compiled, map_problems) = CompiledVisemes::new(map);
    for problem in map_problems {
        problems.push(format!("The viseme map `{map_name}`: {problem}."));
    }
    let mut layer = mood_layer(&clip, play.time, &compiled, assets);
    let speech = compiled.sample(&clip, play.time, timing, 1.0);
    for control in 0..layer.value.len() {
        let cover = speech.cover[control];
        layer.value[control] = layer.value[control] * (1.0 - cover) + speech.value[control];
        layer.cover[control] = layer.cover[control] * (1.0 - cover) + cover;
    }
    let weight = play.weight as f32;
    for (value, cover) in layer.value.iter_mut().zip(&mut layer.cover) {
        *value *= weight;
        *cover *= weight;
    }
    let spoken = Spoken::of(&clip, before, play.time, expressiveness, weight);
    (layer, spoken)
}

/// The face a line's mood (its lip sync's `mood`, an expression) wears
/// under the mouth while it's said: everything but what speech moves,
/// easing in over 0.4 s from the start and out over 0.6 s after the end.
/// A line whose mood changes as it goes (`moods`) eases from one to the
/// next over 0.35 s, starting just before the phrase that changes it.
fn mood_layer(clip: &LipSync, time: f64, speech: &CompiledVisemes, assets: &Assets) -> LayerValues {
    let layer = LayerValues::empty();
    let ease = |t: f64| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let amount = (ease(time / 0.4) * ease((clip.duration + 0.6 - time) / 0.6)) as f32
        * clip.mood_weight.clamp(0.0, 1.0);
    if amount <= 0.0 {
        return layer;
    }
    // The moods worn now, each with how much.
    let mut worn: Vec<(&str, f32)> = Vec::new();
    if clip.moods.is_empty() {
        worn.push((clip.mood.as_str(), 1.0));
    } else {
        const LEAD: f64 = 0.15;
        const BLEND: f64 = 0.35;
        if let Some(index) = clip.moods.iter().rposition(|key| key.time - LEAD <= time) {
            let key = &clip.moods[index];
            let toward = ease((time - (key.time - LEAD)) / BLEND) as f32;
            // Before the first change, the line is calm.
            if let Some(before) = index.checked_sub(1).map(|before| &clip.moods[before]) {
                worn.push((before.mood.as_str(), before.weight * (1.0 - toward)));
            }
            worn.push((key.mood.as_str(), key.weight * toward));
        }
    }
    wear(layer, &worn, amount, speech, assets)
}

/// Lays `worn` expressions (each by its share) at `amount` on `layer`.
fn wear(
    mut layer: LayerValues,
    worn: &[(&str, f32)],
    amount: f32,
    speech: &CompiledVisemes,
    assets: &Assets,
) -> LayerValues {
    let expressions = assets.face_expressions();
    for &(mood, share) in worn {
        if mood.trim().is_empty() || share <= 0.0 {
            continue;
        }
        let Some(expression) = crate::face_play::find_expression(&expressions, mood) else {
            continue;
        };
        let amount = amount * share.clamp(0.0, 1.0);
        for (name, &value) in &expression.controls {
            let Some(control) = axcenity_core::face::face_control(name) else {
                continue;
            };
            if speech.controls.contains(&control) {
                continue;
            }
            layer.value[control] += value * expression.intensity * amount;
            layer.cover[control] = (layer.cover[control] + amount).min(1.0);
        }
    }
    layer
}

/// The mouth's own shapes, which speech owns while a line is said: its
/// opening, rounding and the lips' shape. An expression's values for them
/// give way to speech's as the line comes in, so a smile's open, thinned
/// lips don't pull against an "oo" (pucker and narrow at full over a
/// smile tore the mouth's inside out through the cheeks, and turned the
/// lower lip into a deep V; the face film, 2026-12-30).
pub(crate) const SPEECH_OWNS: &[&str] = &[
    "Jaw_Open",
    "Jaw_Forward",
    "Jaw_Left",
    "Jaw_Right",
    "Tongue_Out",
    "Tongue_Up",
    "Tongue_Down",
    "Mouth_Open",
    "Mouth_Narrow",
    "Mouth_Pucker",
    "Mouth_Funnel",
    "Mouth_Press",
    "Lower_Lip_Lower",
    "Chin_Raise",
    "Lip_Roll_Lower",
    "Lip_Roll_Upper",
    "Upper_Lip_Thin",
    "Upper_Lip_Full",
    "Lower_Lip_Thin",
    "Lower_Lip_Full",
    "Upper_Lip_Arc",
    "Lower_Lip_Arc",
    "Smile_Corner_Left",
    "Smile_Corner_Right",
];

/// The controls that lift the upper lip off the teeth: an expression
/// keeps them while speech moves the mouth (the larger of the two counts),
/// and gives them up to lips pressed shut. Owned by speech, a smile's
/// upper lip dropped back over the teeth whenever it talked, and only its
/// lower teeth showed under the opening.
/// How far speech raises both lips (`Lips_Up`, 2.5 mm at 1), as it talks:
/// at rest the lips meet at the upper teeth's edge and the lower lip's top
/// lies 2.6 mm below the lower teeth's, so a talking mouth showed the lower
/// teeth and hid the upper ones, the reverse of a person's. It eases in and
/// out with the line (the dialogue layer's own fade); pressed lips still
/// meet, both lips going up together.
pub(crate) const LIPS_UP_TALKING: f32 = 1.0;

/// How much of an expression's upper-lip raise `Lips_Up` stands for while
/// talking (`Upper_Lip_Raise` lifts the lip's middle about 10 mm at 1, so
/// 2.5 mm is a quarter): a smile's raise is lowered by that much, else its
/// upper lip went 2.5 mm higher still and showed a red strip of its inside
/// above the teeth.
const RAISE_PER_LIPS_UP: f32 = 0.25;

const LIFT: &[&str] = &[
    "Upper_Lip_Raise",
    "Upper_Lip_Raise_Left",
    "Upper_Lip_Raise_Right",
];

/// The controls that spread the lips' corners: an expression keeps them
/// while speech moves the mouth, and gives them up to a rounded vowel.
const SPREAD: &[&str] = &[
    "Lip_Corner_Pull_Left",
    "Lip_Corner_Pull_Right",
    "Mouth_Smile_Left",
    "Mouth_Smile_Right",
    "Mouth_Wide",
    "Dimple_Left",
    "Dimple_Right",
];

/// The controls that pull the corners down: they give way as the spread
/// does (pulled down under pushed-out lips, even a quarter of Sad's frown
/// turned the mouth's inside out at the corners).
const CORNERS_DOWN: &[&str] = &["Mouth_Frown_Left", "Mouth_Frown_Right", "Neck_Tense"];

/// How much of an expression a face keeps while it talks, of all but
/// what speech owns: the corners, cheeks, eyes and brows still say what
/// it feels, a little quieter, so the mouth's words read.
pub(crate) const KEPT_WHILE_TALKING: f32 = 0.75;

/// How much of the corners' pull a fully rounded vowel takes back: a
/// smiling mouth says "oo" with its corners drawn in, as a real one does,
/// and the cheeks and eyes keep the smile. Kept at 0.7 the feminine
/// body's mouth inside still showed beside the corners, and even a tenth
/// of a smile under a full "oo" showed it.
pub(crate) const ROUNDING_TAKES_SPREAD: f32 = 1.0;

/// How much a smile (its strongest spreading control, as kept while
/// talking) softens a rounded vowel: smiling, an "oo" is smaller.
pub(crate) const SMILE_SOFTENS_ROUNDING: f32 = 0.8;

/// How much of the corners' spread lips pressed shut (an M, B or P) take
/// back: pressed over a broad smile, they turned the lips' inside out at
/// the corners. The cheeks and eyes keep the smile through the sound.
pub(crate) const PRESS_TAKES_SPREAD: f32 = 0.7;

/// Speech over the Expression layer, by how much a line is being said
/// (the Dialogue layer's cover of its opening): what speech owns gives
/// way to it, the rest of the expression is kept at
/// [`KEPT_WHILE_TALKING`], a smile's spread stays (speech's spreading
/// controls take the larger of theirs and the expression's) and a rounded
/// vowel draws the spread corners in ([`ROUNDING_TAKES_SPREAD`]).
pub(crate) fn speak_over(dialogue: &mut LayerValues, expression: &mut LayerValues) {
    let index = |name: &str| axcenity_core::face::face_control(name).expect("a standard control");
    let talking = dialogue.cover[index("Mouth_Open")].clamp(0.0, 1.0);
    if talking <= 0.0 {
        return;
    }
    let owned: Vec<usize> = SPEECH_OWNS.iter().map(|name| index(name)).collect();
    let spread: Vec<usize> = SPREAD.iter().map(|name| index(name)).collect();
    let kept = 1.0 - (1.0 - KEPT_WHILE_TALKING) * talking;
    for control in 0..expression.value.len() {
        if owned.contains(&control) {
            expression.value[control] *= 1.0 - talking;
        } else {
            expression.value[control] *= kept;
        }
    }
    let rounding = ["Mouth_Narrow", "Mouth_Pucker", "Mouth_Funnel"]
        .into_iter()
        .map(|name| {
            let control = index(name);
            let cover = dialogue.cover[control];
            if cover > 0.0 {
                dialogue.value[control] / cover
            } else {
                0.0
            }
        })
        .fold(0.0f32, f32::max)
        .clamp(0.0, 1.0);
    // A smile softens the rounding: an "oo" said smiling is a smaller one.
    let smile = SPREAD
        .iter()
        .map(|name| expression.value[index(name)])
        .fold(0.0f32, f32::max)
        .clamp(0.0, 1.0);
    let softened = 1.0 - SMILE_SOFTENS_ROUNDING * smile * talking;
    for name in ["Mouth_Narrow", "Mouth_Pucker", "Mouth_Funnel"] {
        dialogue.value[index(name)] *= softened;
    }
    let rounding = rounding * softened;
    let press = {
        let control = index("Mouth_Press");
        let cover = dialogue.cover[control];
        if cover > 0.0 {
            (dialogue.value[control] / cover).clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let yielded = (1.0
        - (ROUNDING_TAKES_SPREAD * rounding).max(PRESS_TAKES_SPREAD * press) * talking)
        .clamp(0.0, 1.0);
    for name in CORNERS_DOWN {
        expression.value[index(name)] *= yielded;
    }
    for &control in &spread {
        let cover = dialogue.cover[control];
        if cover > 0.0 {
            // The expression's value under full cover, as speech's is.
            let kept = expression.value[control] * cover;
            dialogue.value[control] = dialogue.value[control].max(kept);
        }
        dialogue.value[control] *= yielded;
        expression.value[control] *= yielded;
    }
    let lips_up = LIPS_UP_TALKING * talking;
    let up = index("Lips_Up");
    dialogue.value[up] = dialogue.value[up].max(lips_up);
    dialogue.cover[up] = dialogue.cover[up].max(talking);
    expression.value[up] *= 1.0 - talking;
    let lifted = (1.0 - press * talking).clamp(0.0, 1.0);
    for name in LIFT {
        let control = index(name);
        expression.value[control] =
            (expression.value[control] - RAISE_PER_LIPS_UP * lips_up).max(0.0);
        let cover = dialogue.cover[control];
        if cover > 0.0 {
            let kept = expression.value[control] * cover;
            dialogue.value[control] = dialogue.value[control].max(kept);
        }
        dialogue.value[control] *= lifted;
        expression.value[control] *= lifted;
    }
}

/// Where in the world to look at `target`: a part's or Attachment's
/// position, a skinned MeshPart's resting head, or a Model's Head (else
/// the head of its skinned body, else its PrimaryPart, else its first part).
pub(crate) fn look_point(
    world: &World,
    assets: &Assets,
    heads: &mut HashMap<u64, Option<Vec3>>,
    target: InstanceId,
) -> Option<Vec3> {
    let instance = world.get(target)?;
    match instance.class() {
        ClassName::Model => {
            let head = world
                .find_first_child(target, "Head")
                .filter(|&head| {
                    world
                        .get(head)
                        .is_some_and(|head| head.class().is_base_part())
                })
                // A character's skinned body has its head in its rig: at
                // its root part (by the hips), a fighter a step away
                // looked down at the other's belt.
                .or_else(|| {
                    world.descendants_iter(target).find(|&part| {
                        world
                            .get(part)
                            .is_some_and(|p| p.class() == ClassName::MeshPart)
                            && crate::animators::mesh_model(world, assets, part)
                                .is_some_and(|model| model.rig.is_some())
                    })
                })
                .or_else(|| {
                    instance
                        .property("PrimaryPart")
                        .and_then(Value::as_instance)
                })
                .or_else(|| {
                    world.descendants_iter(target).find(|&part| {
                        world
                            .get(part)
                            .is_some_and(|part| part.class().is_base_part())
                    })
                })?;
            look_point(world, assets, heads, head)
        }
        ClassName::MeshPart => {
            let skinned = crate::animators::mesh_model(world, assets, target)
                .filter(|model| model.rig.is_some());
            if let Some(model) = skinned {
                let rig = model.rig.as_ref().expect("filtered");
                let head = *heads.entry(model.key()).or_insert_with(|| {
                    let head = HumanoidMap::detect(&rig.bones).get(HumanBone::Head)?;
                    Some(rig.world(&rig.rest_pose())[head].w_axis.truncate())
                });
                if let Some(head) = head {
                    return placement_with(world, target, rig.fit)
                        .map(|place| place.transform_point3(head));
                }
            }
            crate::ik_control::frame_of(world, target).map(|frame| frame.position)
        }
        _ => crate::ik_control::frame_of(world, target).map(|frame| frame.position),
    }
}
