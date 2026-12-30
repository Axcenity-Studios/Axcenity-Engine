//! Fewer points (Paul, 2026-12-30: a curve "makes a lot of sections"):
//! the points of a road or track its Spline's smooth curve doesn't need,
//! taken out in one undo step, the curve kept within [`KEEP_WITHIN`] of
//! where it ran. Curves drawn since then are laid through a few points
//! (`viewport/road_draw.rs` `curve_stops`); this is for those drawn
//! before, with a point every 10 units. Behavior: `docs/architecture/splines.md`.

use axcenity_core::spline::{ControlPoint, SplineCurve, TangentMode};
use axcenity_core::{InstanceId, Value, Vector3, World};

use super::*;

/// The most the curve may move where a point is taken out, in units
/// (about 0.15 m).
pub(crate) const KEEP_WITHIN: f32 = 0.5;
/// The longest stretch taking points out may leave, in units, so the
/// road still follows the ground (as a curve drawn now,
/// `road_draw::CURVE_LONGEST_STRETCH`).
const LONGEST: f32 = crate::viewport::road_draw::CURVE_LONGEST_STRETCH;
/// The fewest points a Spline must have before any are offered to go.
const FEWEST: usize = 4;

/// Which of `points` (an open Spline's) can go, in order, taking out the
/// one that moves the curve least each time while that stays within
/// `within`. Its ends stay, and so does a point that isn't plain Auto
/// (Smoothing 1), starts or ends a straight stretch, or is held at a
/// height its neighbours aren't (`keep`).
pub(crate) fn spare_points(points: &[ControlPoint], keep: &[bool], within: f32) -> Vec<usize> {
    // Which of the originals are still in, by their index.
    let mut left: Vec<usize> = (0..points.len()).collect();
    let mut gone = Vec::new();
    let original = SplineCurve::new(points, false);
    let Some(original) = original else {
        return gone;
    };
    let starts = original.stretch_starts();
    loop {
        let controls: Vec<ControlPoint> = left.iter().map(|&i| points[i]).collect();
        let best = (1..left.len().saturating_sub(1))
            .filter(|&k| {
                let i = left[k];
                let (before, after) = (left[k - 1], left[k + 1]);
                !keep[i]
                    && points[i].mode == TangentMode::Auto
                    && (points[i].smoothing - 1.0).abs() < 1e-3
                    && !points[i].straight
                    && !points[before].straight
                    && length(points[before].position, points[after].position) <= LONGEST
            })
            .filter_map(|k| {
                let moved = moves_without(&controls, k, &original, &starts, &left)?;
                (moved <= within).then_some((k, moved))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((k, _)) = best else {
            break;
        };
        gone.push(left.remove(k));
        if left.len() < 3 {
            break;
        }
    }
    gone.sort_unstable();
    gone
}

/// How far the curve through `controls` moves, at most, from `original`
/// (whose points the `left` indices name, its stretches starting at
/// `starts`) where `controls[k]` is left out: measured on the stretches
/// a point's Auto handles reach, two either side.
fn moves_without(
    controls: &[ControlPoint],
    k: usize,
    original: &SplineCurve,
    starts: &[f32],
    left: &[usize],
) -> Option<f32> {
    let low = k.saturating_sub(3);
    let high = (k + 3).min(controls.len() - 1);
    let mut window: Vec<ControlPoint> = controls[low..=high].to_vec();
    window.remove(k - low);
    let after = SplineCurve::new(&window, false)?;
    let line = after.polyline(0.5);
    // The original between the points two before and two after.
    let from = starts[left[k.saturating_sub(2)]];
    let to = starts[left[(k + 2).min(left.len() - 1)]];
    let steps = ((to - from) / 1.0).ceil().max(1.0) as usize;
    let mut most: f32 = 0.0;
    for s in 0..=steps {
        let p = original.position_at_distance(from + (to - from) * s as f32 / steps as f32);
        let near = line.iter().map(|&q| length(p, q)).fold(f32::MAX, f32::min);
        most = most.max(near);
    }
    Some(most)
}

fn length(a: Vector3, b: Vector3) -> f32 {
    let (x, y, z) = (a.x - b.x, a.y - b.y, a.z - b.z);
    (x * x + y * y + z * z).sqrt()
}

/// The SplinePoints of `spline` that can go ([`spare_points`]): none of a
/// closed Spline's, nor of one with under [`FEWEST`] points.
pub(crate) fn spare_point_ids(world: &World, spline: InstanceId) -> Vec<InstanceId> {
    let Some(instance) = world.get(spline) else {
        return Vec::new();
    };
    if instance.property("Closed") == Some(&Value::Bool(true)) {
        return Vec::new();
    }
    let ids = crate::splines::points(world, spline);
    if ids.len() < FEWEST {
        return Vec::new();
    }
    let points: Vec<ControlPoint> = ids
        .iter()
        .filter_map(|&id| ControlPoint::of(world, id))
        .collect();
    if points.len() != ids.len() {
        return Vec::new();
    }
    // A point held at a height of its own (a bridge's, a ramp's) stays
    // unless both its neighbours are held the same.
    let held = |id: InstanceId| {
        world
            .get(id)
            .and_then(|point| point.property("Elevation"))
            .cloned()
    };
    let keep: Vec<bool> = (0..ids.len())
        .map(|i| {
            i > 0 && i + 1 < ids.len() && {
                let here = held(ids[i]);
                here != held(ids[i - 1]) || here != held(ids[i + 1])
            }
        })
        .collect();
    spare_points(&points, &keep, KEEP_WITHIN)
        .into_iter()
        .map(|i| ids[i])
        .collect()
}

impl EditorApp {
    /// Takes out the points of `spline` (or the Spline a road is in) its
    /// curve doesn't need, with the road's ground laid again, as one undo
    /// step. Says how many went.
    pub(super) fn fewer_points(&mut self, id: InstanceId) {
        let spline = match self.world.get(id).map(|i| i.class()) {
            Some(ClassName::Spline) => id,
            Some(_) => match crate::splines::spline_of(&self.world, id) {
                Some(spline) => spline,
                None => return,
            },
            None => return,
        };
        let spare = spare_point_ids(&self.world, spline);
        if spare.is_empty() {
            self.toasts
                .refused(axcenity_locale::tr("Every point is needed for this curve."));
            return;
        }
        let before = self.world.clone();
        let laid = self.laid_ground(&self.roads_changed_by(spline));
        for &point in &spare {
            let _ = self.world.destroy(point);
        }
        self.put_ground_back(&laid);
        let label = axcenity_locale::tr("Fewer points");
        self.history
            .record_world(&mut self.world, label.to_owned(), before);
        self.toasts.success(axcenity_locale::tr_args(
            "Took out {count} points the curve didn't need.",
            &[("count", &spare.len())],
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::road_draw::curve_points;
    use axcenity_render::glam::Vec3;

    fn controls(points: &[Vec3]) -> Vec<ControlPoint> {
        points
            .iter()
            .map(|p| ControlPoint::at(Vector3::new(p.x, p.y, p.z)))
            .collect()
    }

    #[test]
    fn a_curve_drawn_with_a_point_every_ten_units_keeps_a_few_and_its_shape() {
        // As curves were drawn before 2026-12-30: a straight, then a
        // right-angle curve laid as a point every 10 units, then a
        // straight.
        let mut drawn = vec![Vec3::new(-150.0, 0.0, 0.0), Vec3::ZERO];
        drawn.extend(curve_points(
            Vec3::ZERO,
            Vec3::new(100.0, 0.0, 0.0),
            Vec3::new(100.0, 0.0, 100.0),
            10.0,
        ));
        drawn.push(Vec3::new(100.0, 0.0, 250.0));
        let points = controls(&drawn);
        assert!(points.len() >= 20, "{}", points.len());
        let keep = vec![false; points.len()];
        let gone = spare_points(&points, &keep, KEEP_WITHIN);
        let left: Vec<ControlPoint> = (0..points.len())
            .filter(|i| !gone.contains(i))
            .map(|i| points[i])
            .collect();
        assert!(left.len() <= 9, "{} points left", left.len());
        // Its ends stay, and the curve barely moves.
        assert!(!gone.contains(&0) && !gone.contains(&(points.len() - 1)));
        let before = SplineCurve::new(&points, false).unwrap().polyline(1.0);
        let after = SplineCurve::new(&left, false).unwrap().polyline(0.5);
        for p in &before {
            let near = after
                .iter()
                .map(|&q| length(*p, q))
                .fold(f32::MAX, f32::min);
            assert!(near <= KEEP_WITHIN + 0.3, "moved {near} at {p:?}");
        }
    }

    #[test]
    fn a_point_a_straight_stretch_or_a_height_holds_stays() {
        let drawn: Vec<Vec3> = (0..8)
            .map(|i| Vec3::new(i as f32 * 10.0, 0.0, 0.0))
            .collect();
        let mut points = controls(&drawn);
        // Points on a straight line: all but the ends could go...
        let keep = vec![false; points.len()];
        assert_eq!(spare_points(&points, &keep, KEEP_WITHIN).len(), 6);
        // ...but not one held, nor the ends of a straight stretch.
        let mut keep = keep;
        keep[3] = true;
        points[5].straight = true;
        let gone = spare_points(&points, &keep, KEEP_WITHIN);
        assert!(
            !gone.contains(&3) && !gone.contains(&5) && !gone.contains(&6),
            "{gone:?}"
        );
    }
}
