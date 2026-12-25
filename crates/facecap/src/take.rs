//! Face takes (`*.facetake`): a recording from a camera, kept as what the
//! tracker saw in each picture (never the pictures themselves) and as the
//! face solved from it, so a take can be solved again after the solver or
//! the calibration improves.
//!
//! The file, all numbers little-endian:
//!
//! - `AXFACETK`, the format version (`u32`) and the header's length in
//!   bytes (`u32`);
//! - the header, JSON ([`Header`]): the take's name, what recorded it, the
//!   performer's calibration, whether it was mirrored, how many frames
//!   there are and the solved controls' names;
//! - the raw frames, [`RAW_STRIDE`] `f32`s each: the time in seconds, 1 if
//!   a face was found (else the rest is 0), the presence, 1 if Google's
//!   face weights were read, the 478 points (`x y z` in picture pixels),
//!   the 52 weights, the head's turn (`x y z w`), size and place (`x y z`),
//!   and the crop (centre `x y`, size `x y`, turn);
//!   A depth camera's take (format 2, an iPhone through Live Link Face)
//!   has the performer's still face in its header (`depth_neutral`) and
//!   raw frames of [`DEPTH_STRIDE`] numbers instead: the time, 1 if a face
//!   was measured, and its [`DepthFace::numbers`];
//! - the solved frames: each control's value in the header's order, the
//!   head's turn (`x y z w`), each eye's turn in degrees (right `x y`, left
//!   `x y`), 1 if the lips are sealed, and the confidence.

use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::live_link::DepthFace;
use crate::solve::LookLimits;
use crate::{
    BLENDSHAPE_NAMES, Calibration, Face, HeadPose, POINTS, Region, Solved, Solver, SolverOptions,
};

/// The extension of a face take file, lowercase.
pub const FACE_TAKE_EXTENSION: &str = "facetake";
/// The format version this engine writes, and the newest it reads.
pub const FACE_TAKE_FORMAT: u32 = 2;

const MAGIC: &[u8; 8] = b"AXFACETK";

/// Numbers in one raw frame.
pub const RAW_STRIDE: usize = 4 + POINTS * 3 + BLENDSHAPE_NAMES.len() + 8 + 5;
/// Numbers in one raw frame of a depth camera's take.
pub const DEPTH_STRIDE: usize = 2 + DepthFace::NUMBERS;
/// Numbers in one solved frame after its controls.
const SOLVED_TAIL: usize = 4 + 4 + 2;

/// What recorded a take.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FaceRecorded {
    /// The camera's name as the system gives it.
    #[serde(default)]
    pub camera: String,
    /// The pictures' size.
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
}

/// One picture's tracking: when, and the face, if one was found.
#[derive(Clone, Debug)]
pub struct TakeFrame {
    /// Seconds from the take's start.
    pub time: f64,
    pub face: Option<Face>,
}

/// One frame solved: values in [`FaceTake::controls`]' order.
#[derive(Clone, Debug, PartialEq)]
pub struct SolvedFrame {
    pub controls: Vec<f32>,
    pub head: Quat,
    pub gaze: [Vec2; 2],
    pub lips_sealed: bool,
    pub confidence: f32,
}

impl SolvedFrame {
    fn of(solved: &Solved) -> SolvedFrame {
        SolvedFrame {
            controls: solved.controls.iter().map(|(_, v)| *v).collect(),
            head: solved.head,
            gaze: solved.gaze,
            lips_sealed: solved.lips_sealed,
            confidence: solved.confidence,
        }
    }
}

/// A face take: the raw frames and the face solved from them.
#[derive(Clone, Debug)]
pub struct FaceTake {
    pub name: String,
    pub recorded: FaceRecorded,
    /// The calibration it was solved with.
    pub calibration: Calibration,
    /// It was solved mirrored (left and right swapped).
    pub mirror: bool,
    pub frames: Vec<TakeFrame>,
    /// The solved controls' names, in their order in [`SolvedFrame`].
    pub controls: Vec<String>,
    /// One per raw frame.
    pub solved: Vec<SolvedFrame>,
    /// A depth camera's take: what it measured, one per raw frame (whose
    /// `face` is then `None`), and the performer's still face.
    pub depth: Option<DepthTake>,
}

/// What a depth camera measured in a take.
#[derive(Clone, Debug, PartialEq)]
pub struct DepthTake {
    pub neutral: DepthFace,
    pub faces: Vec<Option<DepthFace>>,
}

/// A face take file's header.
#[derive(Serialize, Deserialize)]
struct Header {
    name: String,
    #[serde(default)]
    recorded: FaceRecorded,
    calibration: Calibration,
    #[serde(default)]
    mirror: bool,
    frames: usize,
    controls: Vec<String>,
    /// A depth camera's take: the performer's still face's numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    depth_neutral: Option<Vec<f32>>,
}

/// A face take file that can't be read.
#[derive(Debug, thiserror::Error)]
pub enum TakeError {
    #[error("this isn't a face take file")]
    NotATake,
    #[error("this face take was made by a newer engine (format {0})")]
    Newer(u32),
    #[error("the face take is cut short")]
    Short,
    #[error("the face take's header can't be read: {0}")]
    Header(String),
}

impl FaceTake {
    /// A take of `frames` solved with `calibration` and `options` from the
    /// start (as the live solver would have, with its smoothing).
    pub fn solve(
        name: &str,
        recorded: FaceRecorded,
        frames: Vec<TakeFrame>,
        calibration: Calibration,
        options: SolverOptions,
    ) -> FaceTake {
        let mut solver = Solver::new(calibration.clone(), options);
        let mut last = None;
        let solved = frames
            .iter()
            .map(|frame| {
                let dt = last.map_or(1.0 / 30.0, |t| (frame.time - t) as f32);
                last = Some(frame.time);
                SolvedFrame::of(&solver.solve(frame.face.as_ref(), dt))
            })
            .collect();
        FaceTake {
            name: name.to_owned(),
            recorded,
            calibration,
            mirror: options.mirror,
            frames,
            controls: crate::solve::controls()
                .into_iter()
                .map(str::to_owned)
                .collect(),
            solved,
            depth: None,
        }
    }

    /// A depth camera's take of `faces` (each with its time from the
    /// start; `None` where no face was measured), solved from the
    /// performer's still face `neutral` (see [`crate::live_link::solve`]).
    pub fn solve_depth(
        name: &str,
        recorded: FaceRecorded,
        faces: Vec<(f64, Option<DepthFace>)>,
        neutral: DepthFace,
        limits: LookLimits,
        mirror: bool,
    ) -> FaceTake {
        let still = crate::live_link::solve(&neutral, Some(&neutral), limits, mirror);
        let mut last = SolvedFrame::of(&still);
        last.confidence = 0.0;
        let solved = faces
            .iter()
            .map(|(_, face)| {
                if let Some(face) = face {
                    let solved = crate::live_link::solve(face, Some(&neutral), limits, mirror);
                    last = SolvedFrame::of(&solved);
                    last.clone()
                } else {
                    // Lost for a moment: held, unsure.
                    SolvedFrame {
                        confidence: 0.0,
                        ..last.clone()
                    }
                }
            })
            .collect();
        FaceTake {
            name: name.to_owned(),
            recorded,
            calibration: Calibration {
                neutral: crate::calibrate::Signals(Vec::new()),
                neutral_head: Quat::IDENTITY,
                prompts: Default::default(),
                turn: None,
            },
            mirror,
            frames: faces
                .iter()
                .map(|&(time, _)| TakeFrame { time, face: None })
                .collect(),
            controls: crate::live_link::controls()
                .into_iter()
                .map(str::to_owned)
                .collect(),
            solved,
            depth: Some(DepthTake {
                neutral,
                faces: faces.into_iter().map(|(_, face)| face).collect(),
            }),
        }
    }

    /// The take solved again (another `mirror`, a depth take's `limits`),
    /// from what it keeps.
    pub fn solved_again(self, options: SolverOptions) -> FaceTake {
        match self.depth {
            Some(depth) => FaceTake::solve_depth(
                &self.name,
                self.recorded,
                self.frames
                    .iter()
                    .map(|f| f.time)
                    .zip(depth.faces)
                    .collect(),
                depth.neutral,
                options.look_limits,
                options.mirror,
            ),
            None => FaceTake::solve(
                &self.name,
                self.recorded,
                self.frames,
                self.calibration,
                options,
            ),
        }
    }

    /// Seconds from the first frame to the last.
    pub fn duration(&self) -> f64 {
        match (self.frames.first(), self.frames.last()) {
            (Some(first), Some(last)) => (last.time - first.time).max(0.0),
            _ => 0.0,
        }
    }

    /// The solved frame showing at `time` seconds from the start (the
    /// last one at or before it).
    pub fn at(&self, time: f64) -> Option<&SolvedFrame> {
        let start = self.frames.first()?.time;
        let index = self
            .frames
            .partition_point(|frame| frame.time - start <= time)
            .saturating_sub(1);
        self.solved.get(index)
    }

    /// Control `name`'s place in the solved frames.
    pub fn control(&self, name: &str) -> Option<usize> {
        self.controls.iter().position(|c| c == name)
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let header = Header {
            name: self.name.clone(),
            recorded: self.recorded.clone(),
            calibration: self.calibration.clone(),
            mirror: self.mirror,
            frames: self.frames.len(),
            controls: self.controls.clone(),
            depth_neutral: self.depth.as_ref().map(|d| d.neutral.numbers().to_vec()),
        };
        let header = serde_json::to_vec(&header).expect("a face take header writes");
        let mut out = Vec::with_capacity(
            16 + header.len()
                + self.frames.len() * (RAW_STRIDE + self.controls.len() + SOLVED_TAIL) * 4,
        );
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&FACE_TAKE_FORMAT.to_le_bytes());
        out.extend_from_slice(&(header.len() as u32).to_le_bytes());
        out.extend_from_slice(&header);
        let mut put = |v: f32| out.extend_from_slice(&v.to_le_bytes());
        for (i, frame) in self.frames.iter().enumerate() {
            let row = match &self.depth {
                Some(depth) => depth_row(frame.time, depth.faces.get(i).copied().flatten()),
                None => raw_row(frame),
            };
            for v in row {
                put(v);
            }
        }
        for (i, _) in self.frames.iter().enumerate() {
            let solved = self.solved.get(i);
            for c in 0..self.controls.len() {
                put(solved
                    .and_then(|s| s.controls.get(c))
                    .copied()
                    .unwrap_or(0.0));
            }
            let s = solved.cloned().unwrap_or(SolvedFrame {
                controls: Vec::new(),
                head: Quat::IDENTITY,
                gaze: [Vec2::ZERO; 2],
                lips_sealed: false,
                confidence: 0.0,
            });
            for v in s.head.to_array() {
                put(v);
            }
            for g in s.gaze {
                put(g.x);
                put(g.y);
            }
            put(f32::from(u8::from(s.lips_sealed)));
            put(s.confidence);
        }
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<FaceTake, TakeError> {
        if bytes.len() < 16 || &bytes[..8] != MAGIC {
            return Err(TakeError::NotATake);
        }
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4 bytes"));
        let format = word(8);
        if format > FACE_TAKE_FORMAT {
            return Err(TakeError::Newer(format));
        }
        let header_len = word(12) as usize;
        let header_end = 16usize.checked_add(header_len).ok_or(TakeError::Short)?;
        let header: Header =
            serde_json::from_slice(bytes.get(16..header_end).ok_or(TakeError::Short)?)
                .map_err(|e| TakeError::Header(e.to_string()))?;
        let solved_stride = header.controls.len() + SOLVED_TAIL;
        let depth_neutral = match &header.depth_neutral {
            Some(numbers) => Some(DepthFace::from_numbers(numbers).ok_or(TakeError::Short)?),
            None => None,
        };
        let raw_stride = if depth_neutral.is_some() {
            DEPTH_STRIDE
        } else {
            RAW_STRIDE
        };
        let need = header
            .frames
            .checked_mul((raw_stride + solved_stride) * 4)
            .and_then(|n| n.checked_add(header_end))
            .ok_or(TakeError::Short)?;
        if bytes.len() < need {
            return Err(TakeError::Short);
        }
        let numbers: Vec<f32> = bytes[header_end..need]
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes(b.try_into().expect("4 bytes")))
            .collect();
        let (raw, solved) = numbers.split_at(header.frames * raw_stride);
        let (frames, depth) = match depth_neutral {
            Some(neutral) => {
                let rows = raw.chunks_exact(DEPTH_STRIDE);
                let frames = rows
                    .clone()
                    .map(|row| TakeFrame {
                        time: f64::from(row[0]),
                        face: None,
                    })
                    .collect();
                let faces = rows
                    .map(|row| {
                        (row[1] > 0.5)
                            .then(|| DepthFace::from_numbers(&row[2..]))
                            .flatten()
                    })
                    .collect();
                (frames, Some(DepthTake { neutral, faces }))
            }
            None => (raw.chunks_exact(RAW_STRIDE).map(frame_of).collect(), None),
        };
        let solved = solved
            .chunks_exact(solved_stride)
            .map(|row| {
                let (controls, tail) = row.split_at(header.controls.len());
                SolvedFrame {
                    controls: controls.to_vec(),
                    head: Quat::from_array([tail[0], tail[1], tail[2], tail[3]]),
                    gaze: [Vec2::new(tail[4], tail[5]), Vec2::new(tail[6], tail[7])],
                    lips_sealed: tail[8] > 0.5,
                    confidence: tail[9],
                }
            })
            .collect();
        Ok(FaceTake {
            name: header.name,
            recorded: header.recorded,
            calibration: header.calibration,
            mirror: header.mirror,
            frames,
            controls: header.controls,
            solved,
            depth,
        })
    }
}

fn depth_row(time: f64, face: Option<DepthFace>) -> Vec<f32> {
    let mut row = Vec::with_capacity(DEPTH_STRIDE);
    row.push(time as f32);
    match face {
        Some(face) => {
            row.push(1.0);
            row.extend(face.numbers());
        }
        None => row.resize(DEPTH_STRIDE, 0.0),
    }
    row
}

fn raw_row(frame: &TakeFrame) -> Vec<f32> {
    let mut row = Vec::with_capacity(RAW_STRIDE);
    row.push(frame.time as f32);
    match &frame.face {
        None => row.resize(RAW_STRIDE, 0.0),
        Some(face) => {
            row.push(1.0);
            row.push(face.presence);
            let weights = face.weights.len() == BLENDSHAPE_NAMES.len();
            row.push(f32::from(u8::from(weights)));
            for i in 0..POINTS {
                let p = face.points.get(i).copied().unwrap_or(Vec3::ZERO);
                row.extend([p.x, p.y, p.z]);
            }
            for i in 0..BLENDSHAPE_NAMES.len() {
                row.push(if weights { face.weights[i] } else { 0.0 });
            }
            let head = face.head.unwrap_or(HeadPose {
                rotation: Quat::IDENTITY,
                scale: 0.0,
                translation: Vec3::ZERO,
            });
            row.extend(head.rotation.to_array());
            row.push(head.scale);
            row.extend(head.translation.to_array());
            let r = face.region;
            row.extend([r.center.x, r.center.y, r.size.x, r.size.y, r.rotation]);
        }
    }
    row
}

fn frame_of(row: &[f32]) -> TakeFrame {
    let time = f64::from(row[0]);
    if row[1] < 0.5 {
        return TakeFrame { time, face: None };
    }
    let points = row[4..4 + POINTS * 3]
        .chunks_exact(3)
        .map(|p| Vec3::new(p[0], p[1], p[2]))
        .collect();
    let at = 4 + POINTS * 3;
    let weights = if row[3] > 0.5 {
        row[at..at + BLENDSHAPE_NAMES.len()].to_vec()
    } else {
        Vec::new()
    };
    let h = &row[at + BLENDSHAPE_NAMES.len()..];
    let head = (h[4] > 0.0).then(|| HeadPose {
        rotation: Quat::from_array([h[0], h[1], h[2], h[3]]).normalize(),
        scale: h[4],
        translation: Vec3::new(h[5], h[6], h[7]),
    });
    let r = &h[8..13];
    TakeFrame {
        time,
        face: Some(Face {
            points,
            presence: row[2],
            weights,
            head,
            region: Region {
                center: Vec2::new(r[0], r[1]),
                size: Vec2::new(r[2], r[3]),
                rotation: r[4],
            },
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calibrate::Signals;

    fn calibration() -> Calibration {
        let n = crate::calibrate::GEOMETRIC + BLENDSHAPE_NAMES.len();
        Calibration::from_neutral(Signals(vec![0.25; n]), Quat::from_rotation_y(0.1))
    }

    fn face(k: f32) -> Face {
        Face {
            points: (0..POINTS)
                .map(|i| Vec3::new(i as f32, k, -(i as f32) * 0.5))
                .collect(),
            presence: 0.9,
            weights: (0..BLENDSHAPE_NAMES.len())
                .map(|i| i as f32 / 100.0)
                .collect(),
            head: Some(HeadPose {
                rotation: Quat::from_rotation_x(0.2),
                scale: 3.5,
                translation: Vec3::new(1.0, 2.0, 3.0),
            }),
            region: Region {
                center: Vec2::new(320.0, 240.0),
                size: Vec2::splat(200.0),
                rotation: 0.05,
            },
        }
    }

    #[test]
    fn a_take_keeps_its_frames_and_solved_face_through_saving() {
        let mut take = FaceTake::solve(
            "Hello",
            FaceRecorded {
                camera: "Test camera".into(),
                width: 640,
                height: 480,
            },
            vec![
                TakeFrame {
                    time: 0.0,
                    face: Some(face(1.0)),
                },
                TakeFrame {
                    time: 1.0 / 30.0,
                    face: None,
                },
                TakeFrame {
                    time: 2.0 / 30.0,
                    face: Some(face(2.0)),
                },
            ],
            calibration(),
            SolverOptions::default(),
        );
        take.solved[1].controls[0] = 0.5;
        take.solved[1].lips_sealed = true;
        let back = FaceTake::from_bytes(&take.to_bytes()).unwrap();
        assert_eq!(back.name, "Hello");
        assert_eq!(back.recorded, take.recorded);
        assert_eq!(back.calibration, take.calibration);
        assert_eq!(back.controls, take.controls);
        assert_eq!(back.solved, take.solved);
        assert_eq!(back.frames.len(), 3);
        assert!(back.frames[1].face.is_none());
        let (a, b) = (
            back.frames[2].face.as_ref().unwrap(),
            take.frames[2].face.as_ref().unwrap(),
        );
        assert_eq!(a.points, b.points);
        assert_eq!(a.weights, b.weights);
        assert_eq!(a.region, b.region);
        assert_eq!(a.presence, b.presence);
        let (ha, hb) = (a.head.unwrap(), b.head.unwrap());
        assert!(ha.rotation.angle_between(hb.rotation) < 1e-5);
        assert_eq!((ha.scale, ha.translation), (hb.scale, hb.translation));
        assert!((back.duration() - 2.0 / 30.0).abs() < 1e-6);
        assert_eq!(back.at(0.04), back.solved.get(1));
        assert_eq!(back.at(10.0), back.solved.get(2));
    }

    #[test]
    fn a_broken_or_newer_file_is_refused() {
        let take = FaceTake::solve(
            "A",
            FaceRecorded::default(),
            Vec::new(),
            calibration(),
            SolverOptions::default(),
        );
        let bytes = take.to_bytes();
        assert!(FaceTake::from_bytes(&bytes).is_ok());
        assert!(matches!(
            FaceTake::from_bytes(b"AXXRTAKE00000000"),
            Err(TakeError::NotATake)
        ));
        let mut newer = bytes.clone();
        newer[8] = 9;
        assert!(matches!(
            FaceTake::from_bytes(&newer),
            Err(TakeError::Newer(9))
        ));
        let full = FaceTake::solve(
            "B",
            FaceRecorded::default(),
            vec![TakeFrame {
                time: 0.0,
                face: None,
            }],
            calibration(),
            SolverOptions::default(),
        )
        .to_bytes();
        assert!(matches!(
            FaceTake::from_bytes(&full[..full.len() - 4]),
            Err(TakeError::Short)
        ));
    }

    #[test]
    fn a_depth_cameras_take_keeps_what_it_measured_through_saving() {
        let mut still = DepthFace::from_numbers(&[0.0; DepthFace::NUMBERS]).unwrap();
        still.shapes[crate::live_link::shape("mouthSmileLeft").unwrap()] = 0.2;
        let mut open = still;
        open.shapes[crate::live_link::shape("jawOpen").unwrap()] = 0.7;
        open.head = Vec3::new(0.2, 0.0, 0.0);
        let limits = SolverOptions::default().look_limits;
        let take = FaceTake::solve_depth(
            "Phone",
            FaceRecorded {
                camera: "iPhone".into(),
                ..Default::default()
            },
            vec![
                (0.0, Some(still)),
                (1.0 / 60.0, None),
                (2.0 / 60.0, Some(open)),
            ],
            still,
            limits,
            false,
        );
        let jaw = take.control("Jaw_Open").unwrap();
        assert_eq!(take.solved[2].controls[jaw], 0.7);
        assert_eq!(take.solved[1].confidence, 0.0, "lost: held, unsure");
        let back = FaceTake::from_bytes(&take.to_bytes()).unwrap();
        assert_eq!(back.depth, take.depth);
        assert_eq!(back.solved, take.solved);
        assert_eq!(back.frames.len(), 3);
        // Solved again mirrored, from what it kept.
        let options = SolverOptions {
            mirror: true,
            ..Default::default()
        };
        let again = back.solved_again(options);
        assert!(again.mirror);
        assert_eq!(again.solved[2].controls[jaw], 0.7);
    }
}
