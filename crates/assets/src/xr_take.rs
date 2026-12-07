//! Take files recorded from a headset (`*.xrtake`, Axcenity XR, phase XR1).
//!
//! A take file holds two things: the raw tracking frames as the headset
//! gave them (so the take can be solved again after the solver improves),
//! and the take solved onto a skeleton, which is what clips play. Only the
//! `xr` crate knows what the raw numbers mean; here they are just numbers
//! in rows of `stride`.
//!
//! The file, all numbers little-endian:
//!
//! - `AXXRTAKE`, then the format version (`u32`) and the header's length in
//!   bytes (`u32`);
//! - the header, JSON: the take's name, what recorded it, the raw layout,
//!   the solved skeleton and which channels each solved track keys;
//! - the raw frames: `frames × stride` `f32`s;
//! - the solved keys, track by track: a rotation (`x y z w`) per frame if
//!   the track keys rotation, then a translation (`x y z`) per frame if it
//!   keys translation. Frame `i` is at `i / frame_rate` seconds.
//!
//! [`load_xr_takes`] gives the solved take as an ordinary [`Take`], so a
//! clip links to an `.xrtake` file exactly as it does to an FBX or glTF
//! file, and retargeting, root motion and Convert to keys work unchanged.

use std::sync::Arc;

use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::{Bone, BoneTransform, Keys, Take, TakeClip, Track};

/// The extension of a take file, lowercase.
pub const XR_TAKE_EXTENSION: &str = "xrtake";
/// The format version this engine writes, and the newest it reads.
pub const XR_TAKE_FORMAT: u32 = 1;

const MAGIC: &[u8; 8] = b"AXXRTAKE";

/// A take file: raw frames and the take solved from them.
#[derive(Clone, Debug, PartialEq)]
pub struct XrTakeFile {
    /// What recorded it, such as the OpenXR runtime and headset.
    pub recorded: XrRecorded,
    /// The raw tracking frames.
    pub raw: XrRaw,
    /// The solver's settings and calibration, as the `xr` crate writes
    /// them (`null` when there are none).
    pub settings: serde_json::Value,
    /// The take solved onto a skeleton: its name, duration, frame rate,
    /// tracks and skeleton.
    pub take: Take,
}

/// What recorded a take.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct XrRecorded {
    /// The OpenXR runtime's name, such as `WiVRn` or `Oculus`; `Replay` for
    /// a take made from another take, `Synthetic` for one made by code.
    #[serde(default)]
    pub runtime: String,
    /// The headset's name as the runtime gives it.
    #[serde(default)]
    pub system: String,
    /// The model whose skeleton the take is solved onto, such as
    /// `assets/models/Humanoid/Humanoid.glb` (empty if unknown).
    #[serde(default)]
    pub target: String,
}

/// Raw tracking frames: `values.len() / stride` rows of `stride` numbers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct XrRaw {
    /// What the numbers in a row mean, named by the `xr` crate (such as
    /// `axcenity-xr-1`).
    pub layout: String,
    /// Numbers in one frame.
    pub stride: u32,
    pub values: Vec<f32>,
}

impl XrRaw {
    /// How many whole frames there are.
    pub fn frames(&self) -> usize {
        match self.stride {
            0 => 0,
            stride => self.values.len() / stride as usize,
        }
    }
}

/// Why a take file couldn't be read.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum XrTakeError {
    #[error("it isn't a take file")]
    NotATake,
    #[error("it was written by a newer engine (format {0}); update the engine to open it")]
    Newer(u32),
    #[error("it is damaged: {0}")]
    Damaged(String),
}

#[derive(Serialize, Deserialize)]
struct Header {
    name: String,
    #[serde(default)]
    recorded: XrRecorded,
    #[serde(default)]
    settings: serde_json::Value,
    raw: RawHeader,
    solved: SolvedHeader,
}

#[derive(Serialize, Deserialize)]
struct RawHeader {
    layout: String,
    stride: u32,
    frames: u32,
}

#[derive(Serialize, Deserialize)]
struct SolvedHeader {
    frame_rate: f32,
    frames: u32,
    skeleton: Vec<StoredBone>,
    tracks: Vec<StoredTrack>,
}

#[derive(Serialize, Deserialize)]
struct StoredBone {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent: Option<usize>,
    translation: [f32; 3],
    rotation: [f32; 4],
    #[serde(default = "one", skip_serializing_if = "is_one")]
    scale: [f32; 3],
}

#[derive(Serialize, Deserialize)]
struct StoredTrack {
    bone: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    rotation: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    translation: bool,
}

fn one() -> [f32; 3] {
    [1.0; 3]
}

fn is_one(scale: &[f32; 3]) -> bool {
    *scale == [1.0; 3]
}

impl XrTakeFile {
    /// The file's bytes. The take's tracks are sampled once a frame at its
    /// frame rate, from 0 to its duration; a track keys rotation or
    /// translation when it has keys for it (scale isn't kept).
    pub fn to_bytes(&self) -> Vec<u8> {
        let take = &self.take;
        let frame_rate = if take.frame_rate > 0.0 {
            take.frame_rate
        } else {
            30.0
        };
        let frames = (take.duration.max(0.0) * frame_rate).round() as u32 + 1;
        let tracks: Vec<StoredTrack> = take
            .tracks
            .iter()
            .map(|track| StoredTrack {
                bone: track.bone.clone(),
                rotation: !track.rotation.times.is_empty(),
                translation: !track.translation.times.is_empty(),
            })
            .collect();
        let header = Header {
            name: take.name.clone(),
            recorded: self.recorded.clone(),
            settings: self.settings.clone(),
            raw: RawHeader {
                layout: self.raw.layout.clone(),
                stride: self.raw.stride,
                frames: self.raw.frames() as u32,
            },
            solved: SolvedHeader {
                frame_rate,
                frames,
                skeleton: take
                    .skeleton
                    .iter()
                    .map(|bone| StoredBone {
                        name: bone.name.clone(),
                        parent: bone.parent,
                        translation: bone.rest.translation.to_array(),
                        rotation: bone.rest.rotation.to_array(),
                        scale: bone.rest.scale.to_array(),
                    })
                    .collect(),
                tracks,
            },
        };
        let json = serde_json::to_vec(&header).unwrap_or_default();
        let mut bytes = Vec::with_capacity(16 + json.len() + 4 * self.raw.values.len());
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&XR_TAKE_FORMAT.to_le_bytes());
        bytes.extend_from_slice(&(json.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&json);
        let whole = self.raw.frames() * self.raw.stride as usize;
        for value in &self.raw.values[..whole] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for track in &take.tracks {
            for frame in 0..frames {
                let time = frame as f32 / frame_rate;
                if let Some(rotation) = track.rotation.sample(time) {
                    for value in rotation.to_array() {
                        bytes.extend_from_slice(&value.to_le_bytes());
                    }
                }
            }
            for frame in 0..frames {
                let time = frame as f32 / frame_rate;
                if let Some(translation) = track.translation.sample(time) {
                    for value in translation.to_array() {
                        bytes.extend_from_slice(&value.to_le_bytes());
                    }
                }
            }
        }
        bytes
    }

    /// Reads a take file's bytes. Every count in the header is checked
    /// against the bytes that follow, so a damaged or hostile file can't
    /// make it allocate more than the file holds.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, XrTakeError> {
        let mut reader = Reader { bytes, at: 0 };
        if reader.take(8).ok() != Some(MAGIC.as_slice()) {
            return Err(XrTakeError::NotATake);
        }
        let format = reader.u32()?;
        if format > XR_TAKE_FORMAT {
            return Err(XrTakeError::Newer(format));
        }
        let length = reader.u32()? as usize;
        let header: Header = serde_json::from_slice(reader.take(length)?)
            .map_err(|err| XrTakeError::Damaged(format!("its header can't be read: {err}")))?;
        let raw_count = (header.raw.frames as usize)
            .checked_mul(header.raw.stride as usize)
            .ok_or_else(|| damaged("its raw frames are too many"))?;
        let raw = reader.floats(raw_count)?;

        let solved = &header.solved;
        if !(solved.frame_rate.is_finite() && solved.frame_rate > 0.0) {
            return Err(damaged("its frame rate isn't a positive number"));
        }
        let mut skeleton = Vec::with_capacity(solved.skeleton.len().min(bytes.len()));
        for (index, bone) in solved.skeleton.iter().enumerate() {
            if bone.parent.is_some_and(|parent| parent >= index) {
                return Err(damaged("a bone comes before its parent"));
            }
            skeleton.push(Bone {
                name: bone.name.clone(),
                parent: bone.parent,
                rest: BoneTransform {
                    translation: Vec3::from_array(bone.translation),
                    rotation: Quat::from_array(bone.rotation).normalize(),
                    scale: Vec3::from_array(bone.scale),
                },
            });
        }
        let frames = solved.frames as usize;
        let times: Vec<f32> = (0..frames)
            .map(|frame| frame as f32 / solved.frame_rate)
            .collect();
        let mut tracks = Vec::with_capacity(solved.tracks.len().min(bytes.len()));
        for stored in &solved.tracks {
            let mut track = Track {
                bone: stored.bone.clone(),
                ..Track::default()
            };
            if stored.rotation {
                let values = reader.floats(frames.saturating_mul(4))?;
                track.rotation = Keys {
                    times: times.clone(),
                    values: values
                        .chunks_exact(4)
                        .map(|q| Quat::from_xyzw(q[0], q[1], q[2], q[3]))
                        .collect(),
                };
            }
            if stored.translation {
                let values = reader.floats(frames.saturating_mul(3))?;
                track.translation = Keys {
                    times: times.clone(),
                    values: values
                        .chunks_exact(3)
                        .map(|v| Vec3::new(v[0], v[1], v[2]))
                        .collect(),
                };
            }
            tracks.push(track);
        }
        let duration = frames.saturating_sub(1) as f32 / solved.frame_rate;
        Ok(Self {
            recorded: header.recorded,
            raw: XrRaw {
                layout: header.raw.layout,
                stride: header.raw.stride,
                values: raw,
            },
            settings: header.settings,
            take: Take {
                name: header.name,
                duration,
                frame_rate: solved.frame_rate,
                tracks,
                skeleton: Arc::new(skeleton),
                clip: TakeClip::default(),
            },
        })
    }
}

/// The takes in a take file's bytes: the one solved take.
pub fn load_xr_takes(bytes: &[u8]) -> Result<Vec<Take>, XrTakeError> {
    Ok(vec![XrTakeFile::from_bytes(bytes)?.take])
}

/// Whether `path` names a take file, by its extension in any case.
pub fn is_xr_take(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case(XR_TAKE_EXTENSION))
}

fn damaged(why: &str) -> XrTakeError {
    XrTakeError::Damaged(why.to_owned())
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], XrTakeError> {
        let end = self
            .at
            .checked_add(count)
            .filter(|&end| end <= self.bytes.len())
            .ok_or_else(|| damaged("it ends early"))?;
        let slice = &self.bytes[self.at..end];
        self.at = end;
        Ok(slice)
    }

    fn u32(&mut self) -> Result<u32, XrTakeError> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn floats(&mut self, count: usize) -> Result<Vec<f32>, XrTakeError> {
        let bytes = self.take(
            count
                .checked_mul(4)
                .ok_or_else(|| damaged("it ends early"))?,
        )?;
        Ok(bytes
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_file() -> XrTakeFile {
        let skeleton = vec![
            Bone {
                name: "Hips".into(),
                parent: None,
                rest: BoneTransform {
                    translation: Vec3::new(0.0, 1.0, 0.0),
                    ..BoneTransform::IDENTITY
                },
            },
            Bone {
                name: "Spine".into(),
                parent: Some(0),
                rest: BoneTransform {
                    translation: Vec3::new(0.0, 0.1, 0.0),
                    ..BoneTransform::IDENTITY
                },
            },
        ];
        let times = vec![0.0, 0.5, 1.0];
        let turn = Quat::from_rotation_y(0.5);
        XrTakeFile {
            recorded: XrRecorded {
                runtime: "Synthetic".into(),
                system: "Test".into(),
                target: "assets/models/Humanoid/Humanoid.glb".into(),
            },
            raw: XrRaw {
                layout: "test".into(),
                stride: 2,
                values: vec![0.0, 1.0, 2.0, 3.0],
            },
            settings: serde_json::json!({ "scale": 1.0 }),
            take: Take {
                name: "Wave".into(),
                duration: 1.0,
                frame_rate: 2.0,
                tracks: vec![
                    Track {
                        bone: "Hips".into(),
                        translation: Keys {
                            times: times.clone(),
                            values: vec![Vec3::Y, Vec3::new(0.0, 1.0, 1.0), Vec3::Y],
                        },
                        ..Track::default()
                    },
                    Track {
                        bone: "Spine".into(),
                        rotation: Keys {
                            times,
                            values: vec![Quat::IDENTITY, turn, Quat::IDENTITY],
                        },
                        ..Track::default()
                    },
                ],
                skeleton: Arc::new(skeleton),
                clip: TakeClip::default(),
            },
        }
    }

    #[test]
    fn a_take_file_reads_back_as_written() {
        let file = sample_file();
        let read = XrTakeFile::from_bytes(&file.to_bytes()).unwrap();
        assert_eq!(read, file);
        let takes = load_xr_takes(&file.to_bytes()).unwrap();
        assert_eq!(takes.len(), 1);
        assert_eq!(takes[0].name, "Wave");
        assert_eq!(takes[0].frames(), 2);
    }

    #[test]
    fn a_take_keyed_at_other_times_is_sampled_once_a_frame() {
        let mut file = sample_file();
        file.take.frame_rate = 4.0;
        let read = XrTakeFile::from_bytes(&file.to_bytes()).unwrap();
        let spine = &read.take.tracks[1];
        assert_eq!(spine.rotation.times, vec![0.0, 0.25, 0.5, 0.75, 1.0]);
        let quarter = spine.rotation.sample(0.25).unwrap();
        assert!(quarter.angle_between(Quat::from_rotation_y(0.25)) < 1e-4);
    }

    #[test]
    fn damaged_files_are_refused_without_reading_past_their_end() {
        let bytes = sample_file().to_bytes();
        assert_eq!(
            XrTakeFile::from_bytes(b"not a take"),
            Err(XrTakeError::NotATake)
        );
        for cut in [9, 14, 20, bytes.len() - 1] {
            assert!(matches!(
                XrTakeFile::from_bytes(&bytes[..cut]),
                Err(XrTakeError::Damaged(_))
            ));
        }
        let mut newer = bytes.clone();
        newer[8..12].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(XrTakeFile::from_bytes(&newer), Err(XrTakeError::Newer(2)));
    }

    #[test]
    fn huge_counts_in_a_header_are_refused() {
        let header = serde_json::json!({
            "name": "x",
            "raw": { "layout": "x", "stride": u32::MAX, "frames": u32::MAX },
            "solved": { "frame_rate": 30.0, "frames": 1, "skeleton": [], "tracks": [] }
        });
        let json = serde_json::to_vec(&header).unwrap();
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&(json.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&json);
        assert!(matches!(
            XrTakeFile::from_bytes(&bytes),
            Err(XrTakeError::Damaged(_))
        ));
    }

    #[test]
    fn take_files_are_found_by_extension() {
        assert!(is_xr_take("assets/mocap/Reload.xrtake"));
        assert!(is_xr_take("assets/mocap/Reload.XRTAKE"));
        assert!(!is_xr_take("assets/models/Hero.fbx"));
    }
}
