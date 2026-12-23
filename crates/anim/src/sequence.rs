//! Cutscene sequences (`*.sequence.json`, Phase 51): a timeline of tracks
//! that move a world from start to end, played by a Sequence Instance and
//! previewed in the editor's Sequencer tab.
//!
//! A sequence's tracks, each finding what it moves by a **binding**: a path
//! of names from `game` (`Workspace/Door`) or `tag:` and a tag
//! (`tag:Hero`), which finds the first Instance with that tag, so placed
//! prefab copies can be bound.
//! - **Property tracks** (`tracks`): keys like a property clip's, one track
//!   per bound Instance and property, with the same easings and curves.
//!   Tracks whose target is [`CAMERA_TARGET`] are the sequence's own
//!   camera keys (`Position`, `Orientation`, `FieldOfView`).
//! - **The Environment track** (`environment`): keys that name environment
//!   presets (`environment.rs`: the sky and the weather under one name) at
//!   times; between two keys the world's look is their blend. A property
//!   track on the same property wins over it.
//! - **Camera cuts**: from each cut's time to the next, the view is a bound
//!   Camera's (its `Position`, `Orientation` and `FieldOfView`), or with no
//!   camera, the sequence's own camera keys. A cut can take over with a
//!   [`Transition`]: a dissolve from the shot before it, or a fade through
//!   a color.
//! - **Animation sections**: a clip played on a bound Animator (or the
//!   Animator inside the bound Instance), blending in and out.
//! - **Audio sections**: a bound Sound plays for the section, from where
//!   the playhead is in it (plus the section's `offset`).
//! - **Events**: a name, which hosts fire as `EventReached` when passed.
//! - **UI**: fades, letterbox bars and subtitles (string table keys), drawn
//!   by a ScreenGui named [`OVERLAY_NAME`] the sequence puts in the
//!   Workspace while it plays.
//! - **Level sections**: a level added beside the current one for the
//!   section (hosts do the adding, see [`Applied::levels`]).
//!
//! Playing is pure in time: [`SequenceRun::apply`] puts a world where the
//! sequence has it at a time, whatever time came before, so the preview,
//! Play and a built game show the same at the same time.

use std::collections::{BTreeSet, HashMap};

use axcenity_core::spline::SplineCurve;
use axcenity_core::{ClassName, Color3, InstanceId, UDim2, Value, Vector3, World};
use serde::{Deserialize, Serialize};

use crate::environment::{EnvironmentKey, EnvironmentTrack, apply_preset, is_preset_name};
use crate::files::{ClipEvent, ClipFile, FileError, PropertyName, PropertyTrack};
use crate::property_clip::{
    Applied as PropertyApplied, EvaluatedProperty, PropertyClip, apply_evaluated, resolve_target,
    target_path,
};

pub const SEQUENCES_FOLDER: &str = "assets/sequences";
pub const SEQUENCE_EXTENSION: &str = ".sequence.json";
pub const SEQUENCE_FORMAT: u32 = 1;
/// The target of the sequence's own camera keys.
pub const CAMERA_TARGET: &str = "@Camera";
/// A binding that starts with this finds an Instance by tag.
pub const TAG_PREFIX: &str = "tag:";
/// The ScreenGui a playing sequence's UI tracks draw in.
pub const OVERLAY_NAME: &str = "Cutscene";
/// A camera's field of view when nothing says otherwise, in degrees.
const DEFAULT_FIELD_OF_VIEW: f32 = 50.0;
/// How tall the subtitle line's box is, in points: room for its 28 point
/// text at any screen size.
const SUBTITLE_HIGH: f32 = 44.0;
/// A title's label in the overlay is named this and its section's id.
pub const TEXT_PREFIX: &str = "Text ";
/// The overlay's `DisplayOrder`: over the game's own UI.
const OVERLAY_ORDER: f64 = 1000.0;

/// A `*.sequence.json` file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SequenceFile {
    pub format_version: u32,
    /// Seconds from start to end.
    pub duration: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub camera_cuts: Vec<CameraCut>,
    /// Property tracks, and the camera's own keys.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<PropertyTrack>,
    /// The Environment track's keys, in time order. Left out of the file
    /// when there are none, so files from before it read and write as they
    /// were.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub environment: Vec<EnvironmentKey>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub animations: Vec<AnimationSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<AudioSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<ClipEvent>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fades: Vec<FadeSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub letterbox: Vec<LetterboxSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtitles: Vec<SubtitleSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<LevelSection>,
    /// Titles on screen. Left out when there are none, so files from
    /// before them read and write as they were.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<TextSection>,
    /// The game's own Screens and Panels shown for a while. Left out when
    /// there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ui: Vec<UiSection>,
}

/// From `time` until the next cut, the view is `camera`'s (a binding), or
/// with `camera` empty, the sequence's own camera keys.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraCut {
    pub id: String,
    pub time: f64,
    #[serde(default)]
    pub camera: String,
    /// How it takes over from the shot before it. Left out of the file
    /// for a plain cut, so files from before transitions read and write
    /// as they were.
    #[serde(default, skip_serializing_if = "Transition::is_cut")]
    pub transition: Transition,
}

/// How a camera cut takes over from the shot before it. A transition is
/// centred on the cut's time: half of it before, half after, never more
/// than half way to the cut before or after
/// ([`SequenceFile::transition_span`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum Transition {
    /// From one frame to the next.
    #[default]
    Cut,
    /// The shot before fades into this one over `duration` seconds while
    /// both carry on. It takes two views of the world at once, which only
    /// a rendered movie draws ([`Applied::dissolve`]); the game and the
    /// editor's preview cut at the cut's time.
    Dissolve { duration: f64 },
    /// The screen fades to `color` over the first half of `duration`
    /// seconds, the cut happens behind it, and it clears over the second
    /// half: what a fade out and a fade in around the cut would do. Drawn
    /// by the overlay, so it's the same in the game, the preview and a
    /// movie.
    FadeThrough {
        duration: f64,
        #[serde(default = "black")]
        color: [f32; 3],
    },
}

impl Transition {
    pub fn is_cut(&self) -> bool {
        matches!(self, Transition::Cut)
    }

    /// Seconds from its start to its end (0 for a cut).
    pub fn duration(&self) -> f64 {
        match self {
            Transition::Cut => 0.0,
            Transition::Dissolve { duration } | Transition::FadeThrough { duration, .. } => {
                *duration
            }
        }
    }
}

/// `clip` (an `*.anim.json` path) played on the Animator bound by
/// `target` from `start` to `end`, from `offset` seconds into the clip (its
/// start when left out). Its weight rises over `blend_in` seconds and
/// falls over the last `blend_out`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimationSection {
    pub id: String,
    pub start: f64,
    pub end: f64,
    pub target: String,
    pub clip: String,
    #[serde(default)]
    pub blend_in: f64,
    #[serde(default)]
    pub blend_out: f64,
    /// Seconds into the clip where the section starts: the second half of
    /// a section cut in two carries on where the first stopped. Left out
    /// of the file at 0, so files from before it read and write as they
    /// were.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub offset: f64,
}

/// The Sound bound by `sound` plays at `start`, from `offset` seconds into
/// it (its start when left out), and stops at `end`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioSection {
    pub id: String,
    pub start: f64,
    pub end: f64,
    pub sound: String,
    /// Seconds into the Sound where the section starts. Left out at 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub offset: f64,
}

/// Whether a number is 0, so it's left out of the file.
fn is_zero(n: &f64) -> bool {
    *n == 0.0
}

/// The screen covered in `color`, from `from` (0 clear, 1 covered) at
/// `start` to `to` at `end`. After the section it stays at `to` until the
/// next fade.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FadeSection {
    pub id: String,
    pub start: f64,
    pub end: f64,
    pub from: f32,
    pub to: f32,
    #[serde(default = "black")]
    pub color: [f32; 3],
}

fn black() -> [f32; 3] {
    [0.0, 0.0, 0.0]
}

/// Black bars at the top and bottom of the screen, each `size` of its
/// height, sliding in over `ramp` seconds and out over the last `ramp`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LetterboxSection {
    pub id: String,
    pub start: f64,
    pub end: f64,
    #[serde(default = "letterbox_size")]
    pub size: f32,
    #[serde(default)]
    pub ramp: f64,
}

fn letterbox_size() -> f32 {
    0.12
}

/// A line at the bottom of the screen: the string table's `key` in the
/// player's language, or `text` when the table hasn't got it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubtitleSection {
    pub id: String,
    pub start: f64,
    pub end: f64,
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub text: String,
}

/// A title on screen, as a video editor's: `text` (or the string table's
/// `key` in the player's language) centred at `position` (fractions of the
/// screen across and down), `size` points high, in `color`, fading in over
/// `fade_in` seconds and out over `fade_out`. Everything but the text is
/// left out of the file at its default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextSection {
    pub id: String,
    pub start: f64,
    pub end: f64,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    #[serde(
        default = "TextSection::middle",
        skip_serializing_if = "TextSection::is_middle"
    )]
    pub position: [f32; 2],
    #[serde(
        default = "TextSection::title_size",
        skip_serializing_if = "TextSection::is_title_size"
    )]
    pub size: f32,
    #[serde(
        default = "TextSection::white",
        skip_serializing_if = "TextSection::is_white"
    )]
    pub color: [f32; 3],
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fade_in: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fade_out: f64,
}

impl TextSection {
    /// The middle of the screen.
    pub const MIDDLE: [f32; 2] = [0.5, 0.5];
    /// How high a title's letters are, in points, unless set.
    pub const TITLE_SIZE: f32 = 48.0;

    /// A title reading `text` from `start` to `end`, in the middle, white.
    pub fn new(id: String, start: f64, end: f64, text: &str) -> Self {
        Self {
            id,
            start,
            end,
            text: text.to_owned(),
            key: String::new(),
            position: Self::MIDDLE,
            size: Self::TITLE_SIZE,
            color: Self::white(),
            fade_in: 0.0,
            fade_out: 0.0,
        }
    }

    fn middle() -> [f32; 2] {
        Self::MIDDLE
    }
    fn is_middle(position: &[f32; 2]) -> bool {
        *position == Self::MIDDLE
    }
    fn title_size() -> f32 {
        Self::TITLE_SIZE
    }
    fn is_title_size(size: &f32) -> bool {
        *size == Self::TITLE_SIZE
    }
    fn white() -> [f32; 3] {
        [1.0, 1.0, 1.0]
    }
    fn is_white(color: &[f32; 3]) -> bool {
        *color == Self::white()
    }

    /// How much it shows at `time`: 0 outside it, rising over its fade in
    /// and falling over its fade out.
    pub fn shown_at(&self, time: f64) -> f32 {
        if time < self.start || time > self.end {
            return 0.0;
        }
        let ramp = |gone: f64, fade: f64| {
            if fade > 0.0 {
                (gone / fade).clamp(0.0, 1.0)
            } else {
                1.0
            }
        };
        ramp(time - self.start, self.fade_in).min(ramp(self.end - time, self.fade_out)) as f32
    }
}

/// The game's own Screen (ScreenGui) or Panel `target` (a binding), shown
/// from `start` to `end`: a menu, a title card, a HUD. Outside every
/// section that shows it, it's hidden while the sequence plays, and given
/// back as it was when the sequence finishes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiSection {
    pub id: String,
    pub start: f64,
    pub end: f64,
    pub target: String,
}

/// The level `level` is added beside the current one at `start` and taken
/// out at `end`. A section that reaches the sequence's end leaves it added.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelSection {
    pub id: String,
    pub start: f64,
    pub end: f64,
    pub level: String,
}

impl SequenceFile {
    /// An empty sequence `duration` seconds long.
    pub fn new(duration: f64) -> Self {
        Self {
            format_version: SEQUENCE_FORMAT,
            duration,
            camera_cuts: Vec::new(),
            tracks: Vec::new(),
            environment: Vec::new(),
            animations: Vec::new(),
            audio: Vec::new(),
            events: Vec::new(),
            fades: Vec::new(),
            letterbox: Vec::new(),
            subtitles: Vec::new(),
            levels: Vec::new(),
            texts: Vec::new(),
            ui: Vec::new(),
        }
    }

    /// Reads and checks a sequence: its keys sorted, every section inside
    /// the duration and ending after it starts.
    pub fn from_json(text: &str) -> Result<Self, FileError> {
        let mut file: SequenceFile =
            serde_json::from_str(text).map_err(|err| FileError(err.to_string()))?;
        if file.format_version != SEQUENCE_FORMAT {
            return Err(FileError(format!(
                "it's format {}; this engine reads format {SEQUENCE_FORMAT}",
                file.format_version
            )));
        }
        let keyed = PropertyClip::from_file(file.keyed_clip())?;
        file.set_keyed(keyed.file);
        file.camera_cuts.sort_by(|a, b| a.time.total_cmp(&b.time));
        let duration = file.duration;
        let inside = |what: &str, id: &str, start: f64, end: f64| {
            if !(start.is_finite() && end.is_finite() && 0.0 <= start && start <= end)
                || end > duration
            {
                return Err(FileError(format!(
                    "{what} `{id}` runs from {start}s to {end}s; it must start before it ends, inside 0..{duration}"
                )));
            }
            Ok(())
        };
        for cut in &file.camera_cuts {
            inside("camera cut", &cut.id, cut.time, cut.time)?;
            let length = cut.transition.duration();
            if !length.is_finite() || length < 0.0 {
                return Err(FileError(format!(
                    "camera cut `{}`'s transition lasts {length}s; it must be a number 0 or more",
                    cut.id
                )));
            }
        }
        file.environment.sort_by(|a, b| a.time.total_cmp(&b.time));
        for key in &file.environment {
            inside("environment key", &key.id, key.time, key.time)?;
            if !is_preset_name(&key.preset) {
                return Err(FileError(format!(
                    "environment key `{}` names the preset `{}`; it needs a preset's name, such as Storm",
                    key.id, key.preset
                )));
            }
            if key.bezier.is_some_and(|h| !h.iter().all(|n| n.is_finite())) {
                return Err(FileError(format!(
                    "environment key `{}` has a non-finite Bezier handle",
                    key.id
                )));
            }
        }
        let offset = |what: &str, id: &str, offset: f64| {
            if !(offset.is_finite() && offset >= 0.0) {
                return Err(FileError(format!(
                    "{what} `{id}` starts {offset}s into its clip; it must be a number 0 or more"
                )));
            }
            Ok(())
        };
        for s in &file.animations {
            inside("animation", &s.id, s.start, s.end)?;
            offset("animation", &s.id, s.offset)?;
        }
        for s in &file.audio {
            inside("audio section", &s.id, s.start, s.end)?;
            offset("audio section", &s.id, s.offset)?;
        }
        for s in &file.fades {
            inside("fade", &s.id, s.start, s.end)?;
        }
        for s in &file.letterbox {
            inside("letterbox", &s.id, s.start, s.end)?;
        }
        for s in &file.subtitles {
            inside("subtitle", &s.id, s.start, s.end)?;
        }
        for s in &file.levels {
            inside("level section", &s.id, s.start, s.end)?;
        }
        for s in &file.texts {
            inside("text", &s.id, s.start, s.end)?;
            if !(s.fade_in.is_finite()
                && s.fade_in >= 0.0
                && s.fade_out.is_finite()
                && s.fade_out >= 0.0)
            {
                return Err(FileError(format!(
                    "text `{}` fades over {}s and {}s; each must be a number 0 or more",
                    s.id, s.fade_in, s.fade_out
                )));
            }
            if !(s.size.is_finite() && s.size > 0.0)
                || !s.position.iter().chain(&s.color).all(|n| n.is_finite())
            {
                return Err(FileError(format!(
                    "text `{}` needs a size above 0 and finite numbers for its place and color",
                    s.id
                )));
            }
        }
        for s in &file.ui {
            inside("UI section", &s.id, s.start, s.end)?;
        }
        Ok(file)
    }

    /// Readable JSON, the same for the same sequence.
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("sequence files always serialize");
        text.push('\n');
        text
    }

    /// The keys (property tracks and camera keys) and events as a clip,
    /// which the Sequencer's dope sheet and curves edit.
    pub fn keyed_clip(&self) -> ClipFile {
        let mut clip = ClipFile::new(self.duration);
        clip.tracks = self.tracks.clone();
        clip.events = self.events.clone();
        clip
    }

    /// Takes the keys, events and duration from `clip` (see
    /// [`keyed_clip`](Self::keyed_clip)).
    pub fn set_keyed(&mut self, clip: ClipFile) {
        self.duration = clip.duration;
        self.tracks = clip.tracks;
        self.events = clip.events;
    }

    /// The events passed going from `from` to `to` seconds, in time order:
    /// those at `from` or later and before `to`, and at the very end those
    /// at the end too.
    pub fn events_between(&self, from: f64, to: f64) -> Vec<String> {
        let end = to >= self.duration;
        let mut passed: Vec<&ClipEvent> = self
            .events
            .iter()
            .filter(|e| e.time >= from && (e.time < to || (end && e.time <= to)))
            .collect();
        passed.sort_by(|a, b| a.time.total_cmp(&b.time));
        passed.into_iter().map(|e| e.name.clone()).collect()
    }

    /// The levels added at `time`.
    pub fn levels_at(&self, time: f64) -> Vec<String> {
        self.levels
            .iter()
            .filter(|s| s.start <= time && (time < s.end || s.end >= self.duration))
            .map(|s| s.level.clone())
            .collect()
    }

    /// How much of the screen the fade covers at `time` (0 to 1), and its color.
    pub fn fade_at(&self, time: f64) -> (f32, [f32; 3]) {
        let mut shown = (0.0, black());
        let mut latest = f64::NEG_INFINITY;
        for fade in &self.fades {
            if fade.start <= time && time <= fade.end {
                let span = (fade.end - fade.start).max(1e-9);
                let t = ((time - fade.start) / span).clamp(0.0, 1.0) as f32;
                return (fade.from + (fade.to - fade.from) * t, fade.color);
            }
            if fade.end < time && fade.end > latest {
                latest = fade.end;
                shown = (fade.to, fade.color);
            }
        }
        shown
    }

    /// How tall each letterbox bar is at `time`, as a share of the screen.
    pub fn letterbox_at(&self, time: f64) -> f32 {
        self.letterbox
            .iter()
            .filter(|s| s.start <= time && time <= s.end)
            .map(|s| {
                let ramp = |gone: f64| {
                    if s.ramp > 0.0 {
                        (gone / s.ramp).clamp(0.0, 1.0) as f32
                    } else {
                        1.0
                    }
                };
                s.size * ramp(time - s.start).min(ramp(s.end - time))
            })
            .fold(0.0, f32::max)
    }

    /// The subtitle showing at `time`.
    pub fn subtitle_at(&self, time: f64) -> Option<&SubtitleSection> {
        self.subtitles
            .iter()
            .rfind(|s| s.start <= time && time < s.end)
    }

    /// The camera cut in charge at `time`.
    pub fn cut_at(&self, time: f64) -> Option<&CameraCut> {
        self.camera_cuts.iter().rfind(|cut| cut.time <= time)
    }

    /// The place in `camera_cuts` of the cut in charge at `time`.
    pub fn cut_index_at(&self, time: f64) -> Option<usize> {
        self.camera_cuts.iter().rposition(|cut| cut.time <= time)
    }

    /// When the cut in charge at `time` gives way: the next cut's time, or
    /// the end.
    pub fn cut_end(&self, time: f64) -> f64 {
        self.camera_cuts
            .iter()
            .find(|cut| cut.time > time)
            .map_or(self.duration, |cut| cut.time)
    }

    /// The seconds the transition of the cut at `index` runs over, or
    /// `None` for a plain cut: half its duration either side of the cut,
    /// stopping at the sequence's ends and half way to the cut before and
    /// the cut after, so two transitions never overlap.
    pub fn transition_span(&self, index: usize) -> Option<(f64, f64)> {
        let cut = self.camera_cuts.get(index)?;
        let half = cut.transition.duration() / 2.0;
        if cut.transition.is_cut() || half.is_nan() || half <= 0.0 {
            return None;
        }
        let before = index
            .checked_sub(1)
            .and_then(|i| self.camera_cuts.get(i))
            .map_or(0.0, |previous| (previous.time + cut.time) / 2.0);
        let after = self
            .camera_cuts
            .get(index + 1)
            .map_or(self.duration, |next| (cut.time + next.time) / 2.0);
        let span = ((cut.time - half).max(before), (cut.time + half).min(after));
        (span.1 > span.0).then_some(span)
    }

    /// The dissolve under way at `time`: the place in `camera_cuts` of the
    /// cut coming in, and how much of the picture is its shot (from 0 at
    /// the dissolve's start to 1 at its end).
    pub fn dissolve_at(&self, time: f64) -> Option<(usize, f32)> {
        self.camera_cuts
            .iter()
            .enumerate()
            .find_map(|(index, cut)| {
                if !matches!(cut.transition, Transition::Dissolve { .. }) {
                    return None;
                }
                let (start, end) = self.transition_span(index)?;
                (start < time && time < end)
                    .then(|| (index, ((time - start) / (end - start)) as f32))
            })
    }

    /// How much of the screen the cuts' fades through a color cover at
    /// `time` (0 to 1, all of it at the cut itself), and the color.
    fn fade_through_at(&self, time: f64) -> Option<(f32, [f32; 3])> {
        self.camera_cuts
            .iter()
            .enumerate()
            .find_map(|(index, cut)| {
                let Transition::FadeThrough { color, .. } = cut.transition else {
                    return None;
                };
                let (start, end) = self.transition_span(index)?;
                if !(start <= time && time <= end) {
                    return None;
                }
                let share = |gone: f64, span: f64| {
                    if span > 0.0 {
                        (gone / span).clamp(0.0, 1.0) as f32
                    } else {
                        1.0
                    }
                };
                let cover = if time < cut.time {
                    share(time - start, cut.time - start)
                } else {
                    share(end - time, end - cut.time)
                };
                Some((cover, color))
            })
    }

    /// How much of the screen is covered at `time` and in what color: the
    /// fade sections ([`fade_at`](Self::fade_at)) or a cut's fade through a
    /// color, whichever covers more.
    pub fn cover_at(&self, time: f64) -> (f32, [f32; 3]) {
        let fade = self.fade_at(time);
        match self.fade_through_at(time) {
            Some(through) if through.0 > fade.0 => through,
            _ => fade,
        }
    }

    /// Whether anything is drawn in the overlay.
    fn has_ui(&self) -> bool {
        !(self.fades.is_empty()
            && self.letterbox.is_empty()
            && self.subtitles.is_empty()
            && self.texts.is_empty())
            || self
                .camera_cuts
                .iter()
                .any(|cut| matches!(cut.transition, Transition::FadeThrough { .. }))
    }
}

/// Reads the sequence at `path` through `assets`, or says why it can't.
pub fn load_sequence(assets: &axcenity_assets::Assets, path: &str) -> Result<SequenceFile, String> {
    let bytes = assets.read_file(path)?;
    let text = String::from_utf8(bytes).map_err(|_| "it isn't text".to_owned())?;
    SequenceFile::from_json(&text).map_err(|err| err.0)
}

/// The weight of `section` at `time`: 0 outside it, rising over its blend
/// in and falling over its blend out.
fn section_weight(section: &AnimationSection, time: f64) -> f64 {
    if time < section.start || time > section.end {
        return 0.0;
    }
    let ramp = |gone: f64, blend: f64| {
        if blend > 0.0 {
            (gone / blend).clamp(0.0, 1.0)
        } else {
            1.0
        }
    };
    ramp(time - section.start, section.blend_in).min(ramp(section.end - time, section.blend_out))
}

/// The Instance `binding` names: `tag:` and a tag finds the first Instance
/// with that tag, anything else is a path of names from `game`.
pub fn resolve_binding(world: &World, binding: &str) -> Option<InstanceId> {
    if let Some(tag) = binding.strip_prefix(TAG_PREFIX) {
        return world.tagged(tag.trim()).first().copied();
    }
    let binding = binding.trim();
    if binding.is_empty() || binding.starts_with('@') {
        return None;
    }
    resolve_target(world, world.root(), binding)
}

/// The path binding of `id` (`Workspace/Door`).
pub fn binding_path(world: &World, id: InstanceId) -> Option<String> {
    target_path(world, world.root(), id).filter(|path| path != ".")
}

/// Where a camera cut looks from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub position: Vector3,
    /// Degrees, as a Part's.
    pub orientation: Vector3,
    /// Vertical, in degrees.
    pub field_of_view: f32,
    /// The Camera Instance it looks through, if the cut names one: its
    /// lens (`core::optics`) draws the shot.
    pub camera: Option<InstanceId>,
}

impl Shot {
    /// The shot again with its Camera's place as `world` has it now: after
    /// a camera rig (`core::camera_rig::step`) moved the Camera since the
    /// shot was worked out.
    pub fn refreshed(self, world: &World) -> Shot {
        let Some(camera) = self.camera.and_then(|id| world.get(id)) else {
            return self;
        };
        let vector = |name| camera.property(name).and_then(Value::as_vector3);
        Shot {
            position: vector("Position").unwrap_or(self.position),
            orientation: vector("Orientation").unwrap_or(self.orientation),
            ..self
        }
    }
}

/// A Sound to start or stop. A started one plays from the seconds given:
/// where the playhead is in its section, plus the section's offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SoundCue {
    Start(InstanceId, f64),
    Stop(InstanceId),
}

/// Two shots mixed while a cut dissolves in ([`Transition::Dissolve`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dissolve {
    /// The shot going out, carried on past the cut: `None` when no cut
    /// was in charge before (the host's own camera).
    pub from: Option<Shot>,
    /// The shot coming in, started before its cut.
    pub to: Option<Shot>,
    /// How much of the picture is `to`, from 0 to 1.
    pub weight: f32,
}

/// What a sequence leaves to its host at one time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Applied {
    /// The view, while a camera cut is in charge.
    pub camera: Option<Shot>,
    /// While a cut dissolves in: both shots and their mix. A host that
    /// draws one view shows `camera`, which cuts at the cut's time; one
    /// that can draw two (a rendered movie) blends them.
    pub dissolve: Option<Dissolve>,
    /// Sounds to start or stop since the last time applied.
    pub sounds: Vec<SoundCue>,
    /// The levels that should be added now.
    pub levels: Vec<String>,
}

/// One sequence playing in one world: what it made there (clips loaded on
/// Animators, the overlay) and what it set going (Sounds).
#[derive(Debug)]
pub struct SequenceRun {
    pub file: SequenceFile,
    keys: PropertyClip,
    /// The Environment track, with the presets its keys name.
    environment: EnvironmentTrack,
    properties: PropertyApplied,
    /// Each animation section's Animator, Animation and AnimationTrack.
    clips: HashMap<String, (InstanceId, InstanceId, InstanceId)>,
    overlay: Option<InstanceId>,
    /// The Screens and Panels UI sections show or hide, with the property
    /// that does (`Enabled` or `Visible`) and what it was before, to give
    /// back when it finishes.
    ui_before: Vec<(InstanceId, &'static str, Value)>,
    sounding: BTreeSet<InstanceId>,
    /// Bindings (and `binding:Property`) that found nothing, so a host
    /// reports each once.
    pub missing: BTreeSet<String>,
}

impl SequenceRun {
    /// A run of `file`. Its Environment track finds only the built-in
    /// presets until [`with_presets`](Self::with_presets) reads the
    /// project's.
    pub fn new(file: SequenceFile) -> Result<Self, FileError> {
        let keys = PropertyClip::from_file(file.keyed_clip())?;
        let environment = EnvironmentTrack::new(&file.environment, crate::environment::built_in);
        Ok(Self {
            file,
            keys,
            environment,
            properties: PropertyApplied::default(),
            clips: HashMap::new(),
            overlay: None,
            ui_before: Vec::new(),
            sounding: BTreeSet::new(),
            missing: BTreeSet::new(),
        })
    }

    /// Finds the Environment track's presets through `assets`: the
    /// project's own (`assets/environments/`) before the built-ins. Every
    /// host that plays a sequence calls this once it has the project.
    pub fn with_presets(mut self, assets: &axcenity_assets::Assets) -> Self {
        if !self.file.environment.is_empty() {
            self.environment = EnvironmentTrack::load(&self.file.environment, assets);
        }
        self
    }

    pub fn duration(&self) -> f64 {
        self.file.duration
    }

    /// Puts `world` where the sequence has it at `time` seconds (kept
    /// inside the duration): keyed properties, clips on Animators and the
    /// overlay. Hosts do the rest: the camera, Sounds and levels.
    pub fn apply(&mut self, world: &mut World, time: f64) -> Applied {
        let time = if time.is_finite() {
            time.clamp(0.0, self.file.duration.max(0.0))
        } else {
            0.0
        };
        let evaluated = self.keys.evaluate(time);
        let mut own_camera = Vec::new();
        let mut targets: Vec<(&str, Vec<EvaluatedProperty>)> = Vec::new();
        for item in &evaluated {
            if item.target == CAMERA_TARGET {
                own_camera.push(item);
                continue;
            }
            let rooted = EvaluatedProperty {
                target: ".".to_owned(),
                ..item.clone()
            };
            match targets.iter_mut().find(|(t, _)| *t == item.target) {
                Some((_, items)) => items.push(rooted),
                None => targets.push((&item.target, vec![rooted])),
            }
        }
        // What the property tracks key, which the Environment track
        // leaves to them.
        let mut keyed: Vec<(InstanceId, &'static str)> = Vec::new();
        for (binding, items) in targets {
            let Some(id) = resolve_binding(world, binding) else {
                self.missing.insert(binding.to_owned());
                continue;
            };
            keyed.extend(items.iter().map(|item| (id, item.property.as_str())));
            apply_evaluated(world, id, &items, &mut self.properties);
            for missed in std::mem::take(&mut self.properties.missing) {
                let property = missed.rsplit(':').next().unwrap_or_default();
                self.missing.insert(format!("{binding}:{property}"));
            }
        }
        self.apply_environment(world, time, &keyed);
        self.apply_clips(world, time);
        self.apply_overlay(world, time);
        self.apply_ui(world, time);
        let camera = self
            .file
            .cut_index_at(time)
            .and_then(|index| self.shot_of(world, index, time, &own_camera));
        let dissolve = self.file.dissolve_at(time).map(|(index, weight)| Dissolve {
            from: index
                .checked_sub(1)
                .and_then(|before| self.shot_of(world, before, time, &own_camera)),
            to: self.shot_of(world, index, time, &own_camera),
            weight,
        });
        Applied {
            camera,
            dissolve,
            sounds: self.cue_sounds(world, time),
            levels: self.file.levels_at(time),
        }
    }

    /// Lets go of what the sequence set going: its clips stop, the overlay
    /// goes and its Sounds stop. Keyed properties stay where they are.
    pub fn finish(&mut self, world: &mut World) -> Vec<SoundCue> {
        for &(_, _, track) in self.clips.values() {
            if let Some(state) = world.animation_track_mut(track) {
                state.playing = false;
                state.stopping = false;
                state.weight = 0.0;
            }
        }
        if let Some(overlay) = self.overlay.take() {
            let _ = world.destroy(overlay);
        }
        for (id, property, before) in std::mem::take(&mut self.ui_before) {
            if world.contains(id) {
                set(world, id, property, before);
            }
        }
        std::mem::take(&mut self.sounding)
            .into_iter()
            .map(SoundCue::Stop)
            .collect()
    }

    /// Stops the Sounds it set going, leaving the rest (the editor's
    /// preview, scrubbing). The next apply starts those it wants again.
    pub fn stop_sounds(&mut self) -> Vec<SoundCue> {
        std::mem::take(&mut self.sounding)
            .into_iter()
            .map(SoundCue::Stop)
            .collect()
    }

    /// The Environment track: the blend of the presets around `time`, but
    /// for the properties in `keyed`, which property tracks set.
    fn apply_environment(
        &mut self,
        world: &mut World,
        time: f64,
        keyed: &[(InstanceId, &'static str)],
    ) {
        for name in &self.environment.missing {
            self.missing
                .insert(format!("the environment preset {name}"));
        }
        let Some(look) = self.environment.sample(time) else {
            return;
        };
        let missing = apply_preset(world, &look, |id, name| {
            keyed
                .iter()
                .any(|(on, property)| *on == id && *property == name)
        });
        for target in missing {
            // A world with no ColorCorrectionEffect just isn't graded, and
            // one without shafts of light or a mist has none.
            use crate::environment::EnvironmentTarget::{ColorCorrection, Fog, SunRays};
            if !matches!(target, ColorCorrection | SunRays | Fog) {
                self.missing.insert(format!(
                    "Lighting/{} (for the Environment track)",
                    target.name()
                ));
            }
        }
    }

    fn apply_clips(&mut self, world: &mut World, time: f64) {
        for section in &self.file.animations {
            let weight = section_weight(section, time);
            let animator = resolve_binding(world, &section.target).and_then(|id| {
                let instance = world.get(id)?;
                if instance.class() == ClassName::Animator {
                    return Some(id);
                }
                instance.children().iter().copied().find(|&c| {
                    world
                        .get(c)
                        .is_some_and(|c| c.class() == ClassName::Animator)
                })
            });
            let Some(animator) = animator else {
                self.missing.insert(section.target.clone());
                continue;
            };
            let loaded = self
                .clips
                .get(&section.id)
                .filter(|(on, _, track)| *on == animator && world.contains(*track))
                .copied();
            let track = match loaded {
                Some((_, _, track)) => track,
                None if weight > 0.0 => {
                    let Some(track) = load_clip(world, animator, &section.clip) else {
                        continue;
                    };
                    self.clips.insert(section.id.clone(), track);
                    track.2
                }
                None => continue,
            };
            let Some(state) = world.animation_track_mut(track) else {
                continue;
            };
            if weight > 0.0 {
                // Held at the sequence's time: the Animators sample it there
                // and don't move it on.
                state.playing = true;
                state.stopping = false;
                state.speed = 0.0;
                state.fade = 0.0;
                state.time = time - section.start + section.offset;
                state.weight = weight;
                state.target_weight = weight;
            } else if state.playing {
                state.playing = false;
                state.weight = 0.0;
            }
        }
    }

    fn cue_sounds(&mut self, world: &World, time: f64) -> Vec<SoundCue> {
        // Each Sound wanted now, and how far into it the playhead is.
        let mut wanted: HashMap<InstanceId, f64> = HashMap::new();
        for section in &self.file.audio {
            if !(section.start <= time && time < section.end) {
                continue;
            }
            match resolve_binding(world, &section.sound)
                .filter(|&id| world.get(id).is_some_and(|s| s.class() == ClassName::Sound))
            {
                Some(sound) => {
                    wanted.insert(sound, time - section.start + section.offset);
                }
                None => {
                    self.missing.insert(section.sound.clone());
                }
            }
        }
        let wanted_ids: BTreeSet<InstanceId> = wanted.keys().copied().collect();
        let mut cues: Vec<SoundCue> = self
            .sounding
            .difference(&wanted_ids)
            .map(|&id| SoundCue::Stop(id))
            .collect();
        cues.extend(
            wanted_ids
                .difference(&self.sounding)
                .map(|&id| SoundCue::Start(id, wanted[&id].max(0.0))),
        );
        self.sounding = wanted_ids;
        cues
    }

    /// The shot of the cut at `index` at `time`, which may be outside the
    /// cut's own stretch (a dissolve shows a shot before its cut and after
    /// the next): a bound Camera is where its keys have it at `time`, and
    /// a Spline's camera waits at its start and stays at its end.
    fn shot_of(
        &mut self,
        world: &World,
        index: usize,
        time: f64,
        own: &[&EvaluatedProperty],
    ) -> Option<Shot> {
        let cut = self.file.camera_cuts.get(index)?;
        let cut_end = self
            .file
            .camera_cuts
            .get(index + 1)
            .map_or(self.file.duration, |next| next.time);
        if cut.camera.is_empty() {
            let numbers = |property| {
                own.iter()
                    .find(|item| item.property == property)
                    .map(|item| item.value.as_slice())
            };
            let vector = |property| match numbers(property) {
                Some([x, y, z]) => Some(Vector3::new(*x, *y, *z)),
                _ => None,
            };
            return Some(Shot {
                position: vector(PropertyName::Position)?,
                orientation: vector(PropertyName::Orientation).unwrap_or_default(),
                field_of_view: match numbers(PropertyName::FieldOfView) {
                    Some([fov]) => *fov,
                    _ => DEFAULT_FIELD_OF_VIEW,
                },
                camera: None,
            });
        }
        let bound = resolve_binding(world, &cut.camera);
        let Some(camera) = bound.and_then(|id| world.get(id)) else {
            self.missing.insert(cut.camera.clone());
            return None;
        };
        // A Spline (Phase 73): the camera rides it from its start at the
        // cut to its end when the cut gives way, facing along it.
        if camera.class() == ClassName::Spline {
            let curve = SplineCurve::of(world, bound?)?;
            let span = cut_end - cut.time;
            let share = if span > 0.0 {
                ((time - cut.time) / span).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let distance = share as f32 * curve.length();
            return Some(Shot {
                position: curve.position_at_distance(distance),
                orientation: curve.orientation_at_distance(distance),
                field_of_view: DEFAULT_FIELD_OF_VIEW,
                camera: None,
            });
        }
        let vector = |name| camera.property(name).and_then(Value::as_vector3);
        Some(Shot {
            position: vector("Position")?,
            orientation: vector("Orientation").unwrap_or_default(),
            // A physical lens's comes from its focal length and sensor.
            field_of_view: if camera.class() == ClassName::Camera {
                axcenity_core::optics::field_of_view_of(camera)
            } else {
                camera
                    .property("FieldOfView")
                    .and_then(Value::as_number)
                    .map_or(DEFAULT_FIELD_OF_VIEW, |n| n as f32)
            },
            camera: bound.filter(|_| camera.class() == ClassName::Camera),
        })
    }

    fn apply_overlay(&mut self, world: &mut World, time: f64) {
        if !self.file.has_ui() {
            return;
        }
        let overlay = match self.overlay.filter(|&id| world.contains(id)) {
            Some(overlay) => overlay,
            None => {
                let overlay = make_overlay(world);
                self.overlay = Some(overlay);
                overlay
            }
        };
        let child = |world: &World, name| world.find_first_child(overlay, name);
        let (cover, [r, g, b]) = self.file.cover_at(time);
        if let Some(fade) = child(world, "Fade") {
            set(
                world,
                fade,
                "BackgroundColor",
                Value::Color3(Color3::new(r, g, b)),
            );
            let shown = 1.0 - f64::from(cover.clamp(0.0, 1.0));
            set(world, fade, "BackgroundTransparency", Value::Number(shown));
            set(world, fade, "Visible", Value::Bool(cover > 0.0));
        }
        let bar = self.file.letterbox_at(time);
        for (name, top) in [("TopBar", 0.0), ("BottomBar", 1.0 - bar)] {
            if let Some(id) = child(world, name) {
                set(
                    world,
                    id,
                    "Position",
                    Value::UDim2(UDim2::new(0.0, 0.0, top, 0.0)),
                );
                set(
                    world,
                    id,
                    "Size",
                    Value::UDim2(UDim2::new(1.0, 0.0, bar, 0.0)),
                );
                set(world, id, "Visible", Value::Bool(bar > 0.0));
            }
        }
        let subtitle = self.file.subtitle_at(time).cloned();
        if let Some(label) = child(world, "Subtitle") {
            // Its bottom above the letterbox's bottom bar, however tall it
            // is; its box is the line's height in points, so a small view
            // doesn't clip the text.
            let bottom = (0.96 - bar).min(0.86);
            set(
                world,
                label,
                "Position",
                Value::UDim2(UDim2::new(0.1, 0.0, bottom, -SUBTITLE_HIGH)),
            );
            let (key, text) = subtitle
                .as_ref()
                .map(|s| (s.key.clone(), s.text.clone()))
                .unwrap_or_default();
            set(world, label, "Visible", Value::Bool(subtitle.is_some()));
            set(world, label, "TextKey", Value::String(key));
            set(world, label, "Text", Value::String(text));
        }
        // Each title: a label of its own, made the first time it's needed.
        for section in &self.file.texts {
            let name = format!("{TEXT_PREFIX}{}", section.id);
            let label = match world.find_first_child(overlay, &name) {
                Some(label) => label,
                None => {
                    // A button's text is centred (a label's starts at the
                    // left); this one takes no clicks and has no background.
                    let Ok(label) = world.create(ClassName::TextButton) else {
                        continue;
                    };
                    let _ = world.set_name(label, &name);
                    set(world, label, "Interactable", Value::Bool(false));
                    set(world, label, "BackgroundTransparency", Value::Number(1.0));
                    set(world, label, "ZIndex", Value::Number(2.5));
                    let _ = world.set_parent(label, Some(overlay));
                    label
                }
            };
            let shown = section.shown_at(time);
            let [x, y] = section.position;
            let high = section.size * 1.5;
            let [r, g, b] = section.color;
            set(world, label, "Visible", Value::Bool(shown > 0.0));
            set(world, label, "Text", Value::String(section.text.clone()));
            set(world, label, "TextKey", Value::String(section.key.clone()));
            set(
                world,
                label,
                "TextSize",
                Value::Number(f64::from(section.size)),
            );
            set(
                world,
                label,
                "TextColor",
                Value::Color3(Color3::new(r, g, b)),
            );
            set(
                world,
                label,
                "TextTransparency",
                Value::Number(1.0 - f64::from(shown)),
            );
            set(
                world,
                label,
                "Position",
                Value::UDim2(UDim2::new(x - 0.45, 0.0, y, -high / 2.0)),
            );
            set(
                world,
                label,
                "Size",
                Value::UDim2(UDim2::new(0.9, 0.0, 0.0, high)),
            );
        }
    }

    /// UI sections: each Screen or Panel they bind is shown while one of
    /// them covers `time` and hidden otherwise; what it was first is kept to
    /// give back in [`finish`](Self::finish).
    fn apply_ui(&mut self, world: &mut World, time: f64) {
        let mut seen: Vec<InstanceId> = Vec::new();
        for section in &self.file.ui {
            let Some(id) = resolve_binding(world, &section.target) else {
                self.missing.insert(section.target.clone());
                continue;
            };
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            let Some(instance) = world.get(id) else {
                continue;
            };
            let property = if instance.class() == ClassName::ScreenGui {
                "Enabled"
            } else {
                "Visible"
            };
            let Some(before) = instance.property(property).cloned() else {
                continue;
            };
            if !self.ui_before.iter().any(|(kept, _, _)| *kept == id) {
                self.ui_before.push((id, property, before));
            }
            let on = self.file.ui.iter().any(|s| {
                s.start <= time && time <= s.end && resolve_binding(world, &s.target) == Some(id)
            });
            set(world, id, property, Value::Bool(on));
        }
    }
}

/// Sets `name` of `id` if it differs, so an unchanged frame records no change.
fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    if world.get(id).and_then(|i| i.property(name)) != Some(&value) {
        let _ = world.set_property(id, name, value);
    }
}

/// Loads `clip` on `animator` through an Animation of its own, outside the
/// tree (so it's never saved or shown): the Animator, Animation and track.
fn load_clip(
    world: &mut World,
    animator: InstanceId,
    clip: &str,
) -> Option<(InstanceId, InstanceId, InstanceId)> {
    let animation = world.create(ClassName::Animation).ok()?;
    world
        .set_property(animation, "Clip", Value::String(clip.to_owned()))
        .ok()?;
    let track = world.load_animation(animator, animation)?;
    let order = world.animator_mut(animator)?.start_order();
    world.animation_track_mut(track)?.order = order;
    Some((animator, animation, track))
}

/// The overlay ScreenGui in the Workspace: a fade over everything, the two
/// letterbox bars and the subtitle line, all hidden.
fn make_overlay(world: &mut World) -> InstanceId {
    let gui = world.create(ClassName::ScreenGui).expect("not a service");
    let _ = world.set_name(gui, OVERLAY_NAME);
    set(world, gui, "DisplayOrder", Value::Number(OVERLAY_ORDER));
    let parts = [
        ("TopBar", ClassName::Frame, 1.0),
        ("BottomBar", ClassName::Frame, 1.0),
        ("Subtitle", ClassName::TextLabel, 2.0),
        ("Fade", ClassName::Frame, 3.0),
    ];
    for (name, class, z) in parts {
        let id = world.create(class).expect("not a service");
        let _ = world.set_name(id, name);
        set(world, id, "Visible", Value::Bool(false));
        set(world, id, "Interactable", Value::Bool(false));
        set(world, id, "ZIndex", Value::Number(z));
        set(
            world,
            id,
            "BackgroundColor",
            Value::Color3(Color3::new(0.0, 0.0, 0.0)),
        );
        if class == ClassName::TextLabel {
            set(
                world,
                id,
                "Position",
                Value::UDim2(UDim2::new(0.1, 0.0, 0.86, -SUBTITLE_HIGH)),
            );
            set(
                world,
                id,
                "Size",
                Value::UDim2(UDim2::new(0.8, 0.0, 0.0, SUBTITLE_HIGH)),
            );
            set(world, id, "TextSize", Value::Number(28.0));
            set(world, id, "Text", Value::String(String::new()));
        } else {
            set(
                world,
                id,
                "Size",
                Value::UDim2(UDim2::new(1.0, 0.0, 1.0, 0.0)),
            );
        }
        let _ = world.set_parent(id, Some(gui));
    }
    let workspace = world.workspace();
    let _ = world.set_parent(gui, Some(workspace));
    gui
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod format_pin {
    #[test]
    fn the_release_files_list_this_format() {
        assert_eq!(
            crate::format_pins::released("sequences"),
            super::SEQUENCE_FORMAT
        );
    }
}
