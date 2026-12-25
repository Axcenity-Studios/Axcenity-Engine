//! The tracker: finds a face, follows it from picture to picture, and
//! reads its points, head pose and Google's face weights.
//!
//! Each picture runs one model (the face points) while the face is
//! followed; the face finder runs only when there is no face yet or it was
//! lost. This is the same chain as Google's Face Landmarker, so its output
//! can be checked against Google's own runner.

use std::path::Path;
use std::sync::Arc;

use glam::{Vec2, Vec3};
use tract_tflite::prelude::*;

use crate::detect::{self, Detection};
use crate::geometry::{CanonicalFace, HeadPose};
use crate::models;
use crate::picture::{Picture, Region};
use crate::{BLENDSHAPE_NAMES, BLENDSHAPE_POINTS, Error};

/// How many points the face model reads: 468 over the face, then five for
/// each iris (right eye's 468-472, left eye's 473-477).
pub const POINTS: usize = 478;

/// The face points model's input side, in pixels.
const LANDMARKS_SIDE: usize = 256;

/// The eye corners whose line levels the face crop (Google's 33 and 263:
/// the outer corners of the right and the left eye).
const LEVEL_FROM: usize = 33;
const LEVEL_TO: usize = 263;

/// How much bigger than the face box the crop for the points model is.
const CROP_SCALE: f32 = 1.5;

type Plan = Arc<TypedRunnableModel>;

/// What the tracker saw in one picture.
#[derive(Clone, Debug)]
pub struct Face {
    /// The 478 points in picture pixels: x right, y down, z away from the
    /// camera, on the same scale as x (as Google gives them).
    pub points: Vec<Vec3>,
    /// How sure the points model is that a face fills its crop, 0 to 1.
    pub presence: f32,
    /// Google's 52 face weights, 0 to 1, in [`BLENDSHAPE_NAMES`] order.
    /// Empty when the tracker was made without them.
    pub weights: Vec<f32>,
    /// The head's turn, size and place against Google's average face, in
    /// [`Face::fitting_space`].
    pub head: Option<HeadPose>,
    /// The crop the points were read from.
    pub region: Region,
}

impl Face {
    /// The points in the space the head pose is fitted in: x right, y up,
    /// z towards the camera, in pixels.
    pub fn fitting_space(&self) -> Vec<Vec3> {
        self.points
            .iter()
            .map(|p| Vec3::new(p.x, -p.y, -p.z))
            .collect()
    }

    /// Distance between the eyes' outer corners, in pixels: a measure of the
    /// face's size in the picture.
    pub fn eye_span(&self) -> f32 {
        self.points[LEVEL_FROM]
            .truncate()
            .distance(self.points[LEVEL_TO].truncate())
    }
}

/// Settings for [`Tracker`].
#[derive(Clone, Copy, Debug)]
pub struct TrackerOptions {
    /// The face finder's lowest score taken as a face.
    pub min_detection: f32,
    /// The points model's lowest presence taken as still a face; below it
    /// the tracker looks for the face again.
    pub min_presence: f32,
    /// Run the face finder on every picture instead of following the face,
    /// as Google's runner does for single pictures. For checks.
    pub detect_every_picture: bool,
    /// Also run Google's face weights model.
    pub weights: bool,
    /// Keeps the points model's crop where it was until the face has moved
    /// more than this share of the crop's size (or turned this many
    /// radians). A crop that shifts by a pixel or two every picture makes
    /// a still face's points and weights shimmer; 0 follows every move.
    pub steady: f32,
}

impl Default for TrackerOptions {
    fn default() -> TrackerOptions {
        TrackerOptions {
            min_detection: 0.5,
            min_presence: 0.5,
            detect_every_picture: false,
            weights: true,
            steady: 0.03,
        }
    }
}

/// Follows one face from picture to picture.
pub struct Tracker {
    detector: Plan,
    landmarks: Plan,
    blendshapes: Option<Plan>,
    canonical: CanonicalFace,
    anchors: Vec<Vec2>,
    options: TrackerOptions,
    /// Where to read the face next time, from the last picture's points.
    follow: Option<Region>,
}

impl Tracker {
    /// Loads the models from `dir` (see [`models::install`]).
    pub fn open(dir: &Path, options: TrackerOptions) -> Result<Tracker, Error> {
        if !models::installed(dir) {
            return Err(Error::Model(format!(
                "the face models aren't installed in {}",
                dir.display()
            )));
        }
        let load = |name: &str| -> Result<Plan, Error> {
            let path = dir.join(name);
            tract_tflite::tflite()
                .model_for_path(&path)
                .and_then(|m| m.into_optimized())
                .and_then(|m| m.into_runnable())
                .map_err(|e| Error::Model(format!("{name} won't load: {e}")))
        };
        let canonical = CanonicalFace::parse(&std::fs::read(dir.join(models::GEOMETRY_FILE))?)?;
        Ok(Tracker {
            detector: load(models::DETECTOR_FILE)?,
            landmarks: load(models::LANDMARKS_FILE)?,
            blendshapes: options
                .weights
                .then(|| load(models::BLENDSHAPES_FILE))
                .transpose()?,
            canonical,
            anchors: detect::anchors(),
            options,
            follow: None,
        })
    }

    /// Google's average face, as read from the models bundle.
    pub fn canonical(&self) -> &CanonicalFace {
        &self.canonical
    }

    /// Forgets the face being followed, so the next picture looks afresh.
    pub fn reset(&mut self) {
        self.follow = None;
    }

    /// Tracks the face in `picture`, or `None` when there is none.
    pub fn track(&mut self, picture: &Picture) -> Result<Option<Face>, Error> {
        let followed = if self.options.detect_every_picture {
            None
        } else {
            self.follow.take()
        };
        if let Some(region) = followed
            && let Some(face) = self.read_face(picture, region)?
        {
            return Ok(Some(face));
        }
        let Some(found) = self.find_faces(picture)?.into_iter().next() else {
            return Ok(None);
        };
        self.read_face(picture, face_region(&found))
    }

    /// Every face the face finder sees in the whole picture, best first.
    pub fn find_faces(&self, picture: &Picture) -> Result<Vec<Detection>, Error> {
        let region = Region::whole(picture);
        let side = detect::INPUT_SIDE;
        let input = region.crop(picture, side, -1.0, 1.0);
        let input = Tensor::from_shape(&[1, side, side, 3], &input).map_err(model_error)?;
        let out = self
            .detector
            .run(tvec![input.into()])
            .map_err(model_error)?;
        let (boxes, scores) = (slice(&out, 0)?, slice(&out, 1)?);
        Ok(detect::decode(
            boxes,
            scores,
            &self.anchors,
            self.options.min_detection,
            |uv| region.to_picture(uv),
        ))
    }

    /// Reads the face points from `region`; `None` when no face fills it.
    fn read_face(&mut self, picture: &Picture, region: Region) -> Result<Option<Face>, Error> {
        let side = LANDMARKS_SIDE;
        let input = region.crop(picture, side, 0.0, 1.0);
        let input = Tensor::from_shape(&[1, side, side, 3], &input).map_err(model_error)?;
        let out = self
            .landmarks
            .run(tvec![input.into()])
            .map_err(model_error)?;
        let raw = slice(&out, 0)?;
        let presence = detect::sigmoid(slice(&out, 1)?.first().copied().unwrap_or(-100.0));
        if presence < self.options.min_presence || raw.len() < POINTS * 3 {
            return Ok(None);
        }
        let to_crop = 1.0 / side as f32;
        // z is in crop pixels like x; on the picture it scales with the crop.
        let z_scale = region.size.x * to_crop;
        let points: Vec<Vec3> = raw
            .chunks_exact(3)
            .take(POINTS)
            .map(|p| {
                let at = region.to_picture(Vec2::new(p[0], p[1]) * to_crop);
                at.extend(p[2] * z_scale)
            })
            .collect();
        self.follow = Region::around(
            points.iter().map(|p| p.truncate()),
            points[LEVEL_FROM].truncate(),
            points[LEVEL_TO].truncate(),
        )
        .map(|r| r.grown_square(CROP_SCALE))
        .map(|next| steadied(region, next, self.options.steady));
        let weights = match &self.blendshapes {
            Some(plan) => blendshapes(plan, &points)?,
            None => Vec::new(),
        };
        let mut face = Face {
            points,
            presence,
            weights,
            head: None,
            region,
        };
        face.head = self.canonical.fit(&face.fitting_space());
        Ok(Some(face))
    }
}

/// `next` crop, or `last` again while the two are within `steady` of each
/// other.
pub fn steadied(last: Region, next: Region, steady: f32) -> Region {
    let side = last.size.x.max(1.0);
    let moved = last.center.distance(next.center) / side;
    let grown = (next.size.x / side - 1.0).abs();
    let turned = crate::picture::normalize_angle(next.rotation - last.rotation).abs();
    if moved < steady && grown < steady && turned < steady {
        last
    } else {
        next
    }
}

/// The crop for the points model around a found face: its box, levelled by
/// the eyes, grown and made square.
pub fn face_region(found: &Detection) -> Region {
    Region {
        center: found.center,
        size: found.size,
        rotation: crate::picture::level_angle(found.keypoints[0], found.keypoints[1]),
    }
    .grown_square(CROP_SCALE)
}

/// Google's 52 face weights from the 146 points it reads them from, given
/// in picture pixels.
fn blendshapes(plan: &Plan, points: &[Vec3]) -> Result<Vec<f32>, Error> {
    let input: Vec<f32> = BLENDSHAPE_POINTS
        .iter()
        .flat_map(|&i| [points[i].x, points[i].y])
        .collect();
    let input =
        Tensor::from_shape(&[1, BLENDSHAPE_POINTS.len(), 2], &input).map_err(model_error)?;
    let out = plan.run(tvec![input.into()]).map_err(model_error)?;
    let weights = slice(&out, 0)?;
    Ok(weights
        .iter()
        .take(BLENDSHAPE_NAMES.len())
        .copied()
        .collect())
}

fn slice(out: &TVec<TValue>, i: usize) -> Result<&[f32], Error> {
    out.get(i)
        .ok_or_else(|| Error::Model(format!("a face model gave no output {i}")))?
        .try_as_plain_ram()
        .and_then(|v| v.as_slice::<f32>())
        .map_err(model_error)
}

fn model_error(e: impl std::fmt::Display) -> Error {
    Error::Model(format!("a face model failed: {e}"))
}
