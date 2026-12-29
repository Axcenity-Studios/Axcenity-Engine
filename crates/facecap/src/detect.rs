//! Finding faces in a whole picture: Google's short-range face finder
//! (a 128 × 128 single-shot detector with 896 anchor boxes), decoded the way
//! Google's own runner decodes it.

use glam::Vec2;

/// The finder's input side, in pixels.
pub const INPUT_SIDE: usize = 128;

/// How many boxes the finder scores.
pub const ANCHORS: usize = 896;

/// Values per box: centre, size, then six key points (x, y).
const VALUES: usize = 16;

/// Overlap above which two found boxes are taken as the same face.
const SAME_FACE_OVERLAP: f32 = 0.3;

/// A face the finder saw, in picture pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Detection {
    pub center: Vec2,
    pub size: Vec2,
    /// Right eye, left eye (the performer's), nose tip, mouth centre, right
    /// ear, left ear.
    pub keypoints: [Vec2; 6],
    /// How sure the finder is, 0 to 1.
    pub score: f32,
}

/// The anchor centres, 0 to 1 across the input, in the model's order: a
/// 16 × 16 grid with two boxes per cell (stride 8), then an 8 × 8 grid
/// with six per cell (three layers of stride 16, two boxes each).
pub fn anchors() -> Vec<Vec2> {
    let mut out = Vec::with_capacity(ANCHORS);
    for (stride, per_cell) in [(8usize, 2usize), (16, 6)] {
        let cells = INPUT_SIDE.div_ceil(stride);
        for y in 0..cells {
            for x in 0..cells {
                let c = Vec2::new(
                    (x as f32 + 0.5) / cells as f32,
                    (y as f32 + 0.5) / cells as f32,
                );
                out.extend(std::iter::repeat_n(c, per_cell));
            }
        }
    }
    out
}

/// Every face in the finder's output (`boxes`: 896 × 16 values, `scores`:
/// 896 raw scores) at or over `min_score`, best first, with overlapping
/// boxes merged. `to_picture` maps a point 0 to 1 across the input onto the
/// picture; it must keep shapes (the input is a square on the picture).
pub fn decode(
    boxes: &[f32],
    scores: &[f32],
    anchors: &[Vec2],
    min_score: f32,
    to_picture: impl Fn(Vec2) -> Vec2,
) -> Vec<Detection> {
    let side = INPUT_SIDE as f32;
    let mut found = Vec::new();
    for (i, anchor) in anchors.iter().enumerate() {
        let (Some(raw), Some(&score)) = (boxes.get(i * VALUES..(i + 1) * VALUES), scores.get(i))
        else {
            break;
        };
        let score = sigmoid(score.clamp(-100.0, 100.0));
        if score < min_score {
            continue;
        }
        let center = Vec2::new(raw[0], raw[1]) / side + *anchor;
        let size = Vec2::new(raw[2], raw[3]) / side;
        let keypoints =
            std::array::from_fn(|k| Vec2::new(raw[4 + 2 * k], raw[5 + 2 * k]) / side + *anchor);
        // The input is square on the picture, so its scale is the same
        // both ways.
        let scale = to_picture(Vec2::X).distance(to_picture(Vec2::ZERO));
        found.push(Detection {
            center: to_picture(center),
            size: size * scale,
            keypoints: keypoints.map(&to_picture),
            score,
        });
    }
    merge(found)
}

/// Google's weighted non-maximum suppression: the best box takes every box
/// overlapping it, and their places are averaged by score.
fn merge(mut found: Vec<Detection>) -> Vec<Detection> {
    found.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut out = Vec::new();
    while let Some(best) = found.first().cloned() {
        let (same, rest): (Vec<_>, Vec<_>) = found
            .into_iter()
            .partition(|d| overlap(&best, d) > SAME_FACE_OVERLAP);
        found = rest;
        let total: f32 = same.iter().map(|d| d.score).sum();
        let mut merged = best.clone();
        merged.center = same.iter().map(|d| d.center * d.score).sum::<Vec2>() / total;
        merged.size = same.iter().map(|d| d.size * d.score).sum::<Vec2>() / total;
        for k in 0..6 {
            merged.keypoints[k] =
                same.iter().map(|d| d.keypoints[k] * d.score).sum::<Vec2>() / total;
        }
        out.push(merged);
    }
    out
}

/// Intersection over union of two boxes.
fn overlap(a: &Detection, b: &Detection) -> f32 {
    let (a0, a1) = (a.center - a.size * 0.5, a.center + a.size * 0.5);
    let (b0, b1) = (b.center - b.size * 0.5, b.center + b.size * 0.5);
    let inside = (a1.min(b1) - a0.max(b0)).max(Vec2::ZERO);
    let both = inside.x * inside.y;
    let union = a.size.x * a.size.y + b.size.x * b.size.y - both;
    if union > 0.0 { both / union } else { 0.0 }
}

pub(crate) fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}
