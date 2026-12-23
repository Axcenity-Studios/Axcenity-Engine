//! Ropes and cords (`Rope`): the settings physics simulates them with, the
//! curve one hangs in at rest, and the shape physics last left it in.
//!
//! Physics owns the simulation (`physics::ropes`, on rapier's soft bodies)
//! and writes each Rope's points into the World as a [`SoftShape`] after
//! its steps ([`World::set_soft_shape`](crate::World::set_soft_shape)).
//! The scene draws a Rope from that shape, or from [`rest_points`] while
//! nothing simulates it (in the editor, before Play), so a Rope looks the
//! same just before and just after Play starts.

use crate::{Instance, Value, Vector3};

/// The fewest and most points a Rope is simulated with.
pub const MIN_POINTS: usize = 2;
pub const MAX_POINTS: usize = 200;
/// Points a unit of Length when `Segments` is 0.
pub const POINTS_PER_UNIT: f32 = 2.0;
/// The shortest and longest a Rope may be, in units.
pub const MIN_LENGTH: f32 = 0.1;
pub const MAX_LENGTH: f32 = 2000.0;

/// Where a simulated Rope's (or Cloth's) points are, in the world, from one end
/// (`Attachment0`) to the other. `version` changes whenever they move, so
/// the renderer rewrites its copy only then.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoftShape {
    pub points: Vec<Vector3>,
    pub version: u64,
    /// 0 for a Rope. A Cloth's points are a grid this many columns
    /// across (`cloth::Grid`), as it was built.
    pub columns: usize,
}

/// A Rope's properties, read once and kept in range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RopeSettings {
    pub enabled: bool,
    pub length: f32,
    pub thickness: f32,
    pub mass: f32,
    /// 0 to 1.
    pub stiffness: f32,
    pub bend_stiffness: f32,
    pub damping: f32,
    /// How many points it's simulated with.
    pub points: usize,
    pub wind_affected: bool,
    pub can_collide: bool,
}

impl RopeSettings {
    /// `rope`'s settings, with anything missing, not finite or out of
    /// range set back into range.
    pub fn of(rope: &Instance) -> Self {
        let number = |name, default: f32| {
            rope.property(name)
                .and_then(Value::as_number)
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(default)
        };
        let flag = |name, default| {
            rope.property(name)
                .and_then(Value::as_bool)
                .unwrap_or(default)
        };
        let length = number("Length", 10.0).clamp(MIN_LENGTH, MAX_LENGTH);
        Self {
            enabled: flag("Enabled", true),
            length,
            thickness: number("Thickness", 0.2).clamp(0.01, 50.0),
            mass: number("Mass", 1.0).clamp(0.001, 1.0e6),
            stiffness: number("Stiffness", 1.0).clamp(0.0, 1.0),
            bend_stiffness: number("BendStiffness", 0.05).clamp(0.0, 1.0),
            damping: number("Damping", 0.1).clamp(0.0, 1.0),
            points: point_count(length, number("Segments", 0.0)),
            wind_affected: flag("WindAffected", true),
            can_collide: flag("CanCollide", true),
        }
    }
}

/// How many points a Rope `length` units long is simulated with when its
/// `Segments` says `segments` (0 or less: about [`POINTS_PER_UNIT`] a unit).
pub fn point_count(length: f32, segments: f32) -> usize {
    let wanted = if segments >= 1.0 {
        segments.round() + 1.0
    } else {
        (length * POINTS_PER_UNIT).ceil() + 1.0
    };
    (wanted as usize).clamp(MIN_POINTS, MAX_POINTS)
}

/// `count` points (at least two) spaced evenly along a rope `length` long
/// hanging still from `start`: to `end` in a catenary, the curve a chain
/// hangs in, or straight down when `end` is `None`. Pulled tighter than
/// the gap, it's the straight line between them.
pub fn rest_points(
    start: Vector3,
    end: Option<Vector3>,
    length: f32,
    count: usize,
) -> Vec<Vector3> {
    let count = count.max(2);
    let length = if length.is_finite() {
        length.max(MIN_LENGTH)
    } else {
        MIN_LENGTH
    };
    let along = |t: f32| t * length / (count - 1) as f32;
    let Some(end) = end else {
        return (0..count)
            .map(|i| Vector3::new(start.x, start.y - along(i as f32), start.z))
            .collect();
    };
    let (dx, dy, dz) = (end.x - start.x, end.y - start.y, end.z - start.z);
    let chord = (dx * dx + dy * dy + dz * dz).sqrt();
    let lerp = |t: f32| Vector3::new(start.x + dx * t, start.y + dy * t, start.z + dz * t);
    if length <= chord * 1.0001 || !chord.is_finite() {
        return (0..count)
            .map(|i| lerp(i as f32 / (count - 1) as f32))
            .collect();
    }
    let span = (dx * dx + dz * dz).sqrt();
    if span < 1e-4 * length {
        return hang_folded(start, end, length, count);
    }
    // In the upright plane through both ends: x across from `start`
    // toward `end`, y up. The curve is y = a cosh((x - x0) / a) + c.
    let (h, v) = (span as f64, dy as f64);
    let l = length as f64;
    let target = (l * l - v * v).sqrt();
    // 2a sinh(h / 2a) falls as a grows, toward h, which is less than
    // `target`; halve the range in log a until it fits.
    let fits = |a: f64| 2.0 * a * (h / (2.0 * a)).sinh() - target;
    let (mut low, mut high) = (h / 160.0, h * 1.0e6);
    for _ in 0..100 {
        let middle = (low * high).sqrt();
        if fits(middle) > 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    let a = (low * high).sqrt();
    let x0 = h / 2.0 - a * (v / (2.0 * a * (h / (2.0 * a)).sinh())).asinh();
    let c = -a * (-x0 / a).cosh();
    // Arc length is measured from the lowest point: s(x) = a sinh((x - x0) / a).
    let s0 = a * (-x0 / a).sinh();
    let (across_x, across_z) = (dx as f64 / h, dz as f64 / h);
    (0..count)
        .map(|i| {
            if i == count - 1 {
                return end;
            }
            let x = x0 + a * ((s0 + along(i as f32) as f64) / a).asinh();
            let y = a * ((x - x0) / a).cosh() + c;
            Vector3::new(
                start.x + (x * across_x) as f32,
                start.y + y as f32,
                start.z + (x * across_z) as f32,
            )
        })
        .collect()
}

/// A rope hanging between two ends one above the other: down from the
/// higher end, past the lower one by half the slack, and back up.
fn hang_folded(start: Vector3, end: Vector3, length: f32, count: usize) -> Vec<Vector3> {
    let bottom = start.y.min(end.y) - (length - (start.y - end.y).abs()) / 2.0;
    let down = start.y - bottom;
    (0..count)
        .map(|i| {
            let s = i as f32 * length / (count - 1) as f32;
            let (base, y) = if s <= down {
                (start, start.y - s)
            } else {
                (end, bottom + (s - down))
            };
            Vector3::new(base.x, y.min(start.y.max(end.y)), base.z)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gap(a: Vector3, b: Vector3) -> f32 {
        ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
    }

    fn measured(points: &[Vector3]) -> f32 {
        points.windows(2).map(|w| gap(w[0], w[1])).sum()
    }

    #[test]
    fn a_slack_rope_hangs_in_a_curve_as_long_as_its_length_between_its_ends() {
        for (start, end) in [
            (Vector3::new(0.0, 10.0, 0.0), Vector3::new(8.0, 10.0, 0.0)),
            (Vector3::new(0.0, 10.0, 0.0), Vector3::new(3.0, 4.0, 5.0)),
            (Vector3::new(-2.0, 1.0, 0.0), Vector3::new(0.0, 1.0, 0.1)),
        ] {
            let points = rest_points(start, Some(end), 12.0, 64);
            assert_eq!(points.len(), 64);
            assert!(gap(points[0], start) < 1e-3, "{:?}", points[0]);
            assert!(gap(points[63], end) < 1e-3);
            assert!(
                (measured(&points) - 12.0).abs() < 0.05,
                "{}",
                measured(&points)
            );
            // It sags below the lower end.
            let lowest = points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
            assert!(lowest < start.y.min(end.y) - 0.5, "{lowest}");
            // Evenly spaced along it.
            let first = gap(points[0], points[1]);
            assert!(
                points
                    .windows(2)
                    .all(|w| (gap(w[0], w[1]) - first).abs() < 0.02)
            );
        }
    }

    #[test]
    fn a_taut_rope_is_the_straight_line_and_a_free_one_hangs_straight_down() {
        let (start, end) = (Vector3::new(0.0, 0.0, 0.0), Vector3::new(10.0, 0.0, 0.0));
        let taut = rest_points(start, Some(end), 5.0, 11);
        assert!(taut.iter().all(|p| p.y.abs() < 1e-6));
        assert!(gap(taut[10], end) < 1e-5);
        let free = rest_points(start, None, 4.0, 5);
        assert_eq!(free[4], Vector3::new(0.0, -4.0, 0.0));
    }

    #[test]
    fn ends_one_above_the_other_fold_the_rope_below_the_lower_one() {
        let (start, end) = (Vector3::new(0.0, 10.0, 0.0), Vector3::new(0.0, 6.0, 0.0));
        let points = rest_points(start, Some(end), 8.0, 33);
        assert!((measured(&points) - 8.0).abs() < 1e-3);
        let lowest = points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        assert!((lowest - 4.0).abs() < 1e-4, "{lowest}");
    }

    #[test]
    fn point_counts_follow_length_or_segments_within_limits() {
        assert_eq!(point_count(10.0, 0.0), 21);
        assert_eq!(point_count(10.0, 4.0), 5);
        assert_eq!(point_count(10_000.0, 0.0), MAX_POINTS);
        assert_eq!(point_count(0.1, 0.0), 2);
        assert_eq!(point_count(5.0, 1e9), MAX_POINTS);
    }
}
