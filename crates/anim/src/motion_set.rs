//! Motion Set files (MM3, `*.motionset.json`): the takes a motion matching
//! database is built from, which parts of them to leave out, their tags,
//! whether to add mirrored copies, and how much each feature counts.
//!
//! The clips are ordinary clip files, usually linked to long takes, so
//! retargeting (G16) applies to them as to any clip. The database itself
//! is `motion_db.rs`.

use serde::{Deserialize, Serialize};

use crate::files::FileError;

/// What a Motion Set file's name ends with.
pub const MOTION_SET_EXTENSION: &str = ".motionset.json";

/// The format this build writes.
pub const MOTION_SET_FORMAT: u32 = 1;

/// True for a `*.motionset.json` path.
pub fn is_motion_set(path: &str) -> bool {
    path.ends_with(MOTION_SET_EXTENSION)
}

/// A Motion Set file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionSetFile {
    #[serde(default = "format")]
    pub format_version: u32,
    /// The clips the database is made of, in order.
    #[serde(default)]
    pub clips: Vec<MotionClip>,
    /// How much each feature counts in a search.
    #[serde(default)]
    pub weights: FeatureWeights,
    /// Frames a second the clips are sampled at for the database.
    #[serde(default = "frame_rate")]
    pub frame_rate: f64,
    /// How a search goes through the frames (MM6): all of them, or by
    /// boxes around runs of them, which finds the same frame sooner in a
    /// big set.
    #[serde(default, skip_serializing_if = "is_default")]
    pub search: SearchKind,
}

/// How a database is searched. Both find the same frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchKind {
    /// Every frame, stopping each one early once it's worse than the best.
    #[default]
    BruteForce,
    /// Boxes around runs of 16 and 64 frames of a clip first: a box whose
    /// nearest point is worse than the best so far is skipped whole.
    Boxes,
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// One clip of a Motion Set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionClip {
    /// A clip file's path (`*.anim.json`).
    pub clip: String,
    /// Words its frames are known by, such as `Walk` or `Stop`; a Motion
    /// Matching state can pick only frames with or without some (MM6).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Stretches of it, in seconds from its start, that are never picked
    /// (they still play when the clip runs through them).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<[f64; 2]>,
    /// Add a copy mirrored left to right: twice the data from the same
    /// capture (a turn left becomes a turn right).
    #[serde(default, skip_serializing_if = "is_false")]
    pub mirror: bool,
}

impl MotionClip {
    pub fn new(clip: impl Into<String>) -> Self {
        Self {
            clip: clip.into(),
            tags: Vec::new(),
            exclude: Vec::new(),
            mirror: false,
        }
    }
}

/// How much each kind of feature counts. Each is spread over its numbers
/// after they're scaled to the same size, so 1 for all of them counts them
/// equally.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureWeights {
    /// Where the path goes, a third, two thirds and a second ahead. It
    /// counts twice as much as the rest by default, so a set without
    /// clips that go from one speed to another still follows the input
    /// (the pose of a walk is far from a run's).
    #[serde(default = "path_weight")]
    pub trajectory_position: f32,
    /// Which way it faces along the path.
    #[serde(default = "one")]
    pub trajectory_facing: f32,
    /// Where the feet are.
    #[serde(default = "one")]
    pub foot_position: f32,
    /// How fast the feet move.
    #[serde(default = "one")]
    pub foot_velocity: f32,
    /// How fast the hips move.
    #[serde(default = "one")]
    pub hip_velocity: f32,
}

impl Default for FeatureWeights {
    fn default() -> Self {
        Self {
            trajectory_position: path_weight(),
            trajectory_facing: 1.0,
            foot_position: 1.0,
            foot_velocity: 1.0,
            hip_velocity: 1.0,
        }
    }
}

impl FeatureWeights {
    /// Tuning presets (MM6), by name: Balanced is the default; Responsive
    /// follows the input sooner at some cost to smoothness; Smooth keeps
    /// the pose flowing and follows the input later.
    pub const PRESETS: [(&'static str, FeatureWeights); 3] = [
        (
            "Balanced",
            FeatureWeights {
                trajectory_position: 2.0,
                trajectory_facing: 1.0,
                foot_position: 1.0,
                foot_velocity: 1.0,
                hip_velocity: 1.0,
            },
        ),
        (
            "Responsive",
            FeatureWeights {
                trajectory_position: 3.0,
                trajectory_facing: 2.0,
                foot_position: 0.5,
                foot_velocity: 0.5,
                hip_velocity: 0.5,
            },
        ),
        (
            "Smooth",
            FeatureWeights {
                trajectory_position: 1.0,
                trajectory_facing: 1.0,
                foot_position: 1.5,
                foot_velocity: 1.5,
                hip_velocity: 1.5,
            },
        ),
    ];

    /// The name of the preset these weights are, if they're one.
    pub fn preset(&self) -> Option<&'static str> {
        Self::PRESETS
            .iter()
            .find(|(_, weights)| weights == self)
            .map(|(name, _)| *name)
    }

    /// In the order of the database's feature groups.
    pub fn by_group(&self) -> [f32; 5] {
        [
            self.trajectory_position,
            self.trajectory_facing,
            self.foot_position,
            self.foot_velocity,
            self.hip_velocity,
        ]
    }
}

impl Default for MotionSetFile {
    fn default() -> Self {
        Self {
            format_version: MOTION_SET_FORMAT,
            clips: Vec::new(),
            weights: FeatureWeights::default(),
            frame_rate: frame_rate(),
            search: SearchKind::default(),
        }
    }
}

impl MotionSetFile {
    pub fn from_json(text: &str) -> Result<Self, FileError> {
        let file: Self = serde_json::from_str(text).map_err(|err| FileError(format!("{err}")))?;
        if file.format_version > MOTION_SET_FORMAT {
            return Err(FileError(format!(
                "it's format {}, newer than this build reads ({MOTION_SET_FORMAT})",
                file.format_version
            )));
        }
        Ok(file)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a motion set is plain data")
    }

    /// The frame rate to sample at: the file's, kept between 10 and 120.
    pub fn rate(&self) -> f64 {
        if self.frame_rate.is_finite() {
            self.frame_rate.clamp(10.0, 120.0)
        } else {
            frame_rate()
        }
    }
}

fn format() -> u32 {
    MOTION_SET_FORMAT
}

fn frame_rate() -> f64 {
    30.0
}

fn one() -> f32 {
    1.0
}

fn path_weight() -> f32 {
    2.0
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_motion_set_round_trips_and_leaves_defaults_out() {
        let mut set = MotionSetFile::default();
        set.clips
            .push(MotionClip::new("assets/animations/hero/Walk.anim.json"));
        let mut turns = MotionClip::new("assets/animations/hero/Turns.anim.json");
        turns.tags = vec!["Turn".into()];
        turns.exclude = vec![[0.0, 0.5]];
        turns.mirror = true;
        set.clips.push(turns);
        let json = set.to_json();
        assert_eq!(MotionSetFile::from_json(&json).unwrap(), set);
        assert!(!json.contains("\"tags\": []"));
        let bare =
            MotionSetFile::from_json(r#"{ "clips": [ { "clip": "a.anim.json" } ] }"#).unwrap();
        assert_eq!(bare.frame_rate, 30.0);
        assert_eq!(bare.weights, FeatureWeights::default());
        assert!(MotionSetFile::from_json(r#"{ "format_version": 9 }"#).is_err());
        assert!(MotionSetFile::from_json(r#"{ "clipz": [] }"#).is_err());
        assert!(is_motion_set("assets/animations/hero/hero.motionset.json"));
    }
}

#[cfg(test)]
mod format_pin {
    #[test]
    fn the_release_files_list_this_format() {
        assert_eq!(
            crate::format_pins::released("motion_sets"),
            super::MOTION_SET_FORMAT
        );
    }
}
