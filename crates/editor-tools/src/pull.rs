//! The Pull tool's arithmetic (`docs/editor/sketches.md`, Pull): which way
//! a face points, how far the mouse has pulled it, and what pulling a face
//! a distance does to a part's box, a sketch solid's caps and the shape
//! its sides come from. Nothing here knows about the world: the editor
//! finds the face and makes the change.
//!
//! A distance is always along the face's outward direction: more than 0
//! pulls the face out of the solid, less than 0 pushes it in.

use axcenity_editor_kit::{lengths, number_math};
use axcenity_render::glam::{DVec2, DVec3, Quat, Vec3};

/// The thinnest a part or a sketch solid is pulled down to, in units: a
/// pull that would leave less is refused.
pub const THINNEST: f64 = 0.05;

/// How closely a direction must line up with an axis to count as it.
const LINED_UP: f32 = 0.999;

/// Which of a box's six faces `normal` (in the world) is, for a box
/// turned by `rotation`: its axis (0 X, 1 Y, 2 Z) and side (1 or -1).
/// `None` if it doesn't line up with one.
pub fn box_face(rotation: Quat, normal: Vec3) -> Option<(usize, f32)> {
    let local = rotation.inverse() * normal;
    let axis = local.abs().max_position();
    (local[axis].abs() > LINED_UP).then(|| (axis, local[axis].signum()))
}

/// A box at `position`, turned by `rotation`, `size` big, with its face on
/// `axis` and `side` moved `distance` out: its new size and middle. The
/// face across from it stays where it was. `None` if it would be thinner
/// than [`THINNEST`].
pub fn pulled_box(
    position: Vec3,
    rotation: Quat,
    size: Vec3,
    (axis, side): (usize, f32),
    distance: f32,
) -> Option<(Vec3, Vec3)> {
    let mut grown = size;
    grown[axis] += distance;
    if f64::from(grown[axis]) < THINNEST {
        return None;
    }
    let mut shift = Vec3::ZERO;
    shift[axis] = side * distance / 2.0;
    Some((grown, position + rotation * shift))
}

/// The new box a pull with Ctrl makes from that face, leaving the box as
/// it was: `distance` thick, outside it when more than 0 and inside it
/// when less. Its size and middle; `None` if thinner than [`THINNEST`].
pub fn pulled_copy(
    position: Vec3,
    rotation: Quat,
    size: Vec3,
    (axis, side): (usize, f32),
    distance: f32,
) -> Option<(Vec3, Vec3)> {
    if f64::from(distance.abs()) < THINNEST {
        return None;
    }
    let mut thin = size;
    thin[axis] = distance.abs();
    let mut shift = Vec3::ZERO;
    shift[axis] = side * (size[axis] + distance) / 2.0;
    Some((thin, position + rotation * shift))
}

/// How far along `normal` from `anchor` the mouse's ray (from `origin`
/// along `direction`) is: the nearest point of the line through `anchor`
/// to it. `None` when the ray runs along that line, so it can't say.
pub fn along(anchor: Vec3, normal: Vec3, origin: Vec3, direction: Vec3) -> Option<f32> {
    let normal = normal.normalize_or_zero();
    let direction = direction.normalize_or_zero();
    let between = anchor - origin;
    let b = normal.dot(direction);
    let apart = 1.0 - b * b;
    if apart < 1e-4 {
        return None;
    }
    let d = normal.dot(between);
    let e = direction.dot(between);
    Some((b * e - d) / apart)
}

/// `distance` rounded to the nearest `step` (none when `step` is 0).
pub fn stepped(distance: f32, step: f32) -> f32 {
    if step > 0.0 {
        (distance / step).round() * step
    } else {
        distance
    }
}

/// A typed distance (`2.5`, `-30cm`, `3' 6"`, `2*4`): a bare number is in
/// the unit lengths are shown in (Settings > Units). In units; `None` if
/// it isn't a length.
pub fn typed_distance(text: &str) -> Option<f32> {
    let value = match number_math::parse_length(text, lengths::shown())? {
        number_math::Change::Set(value) | number_math::Change::Add(value) => value,
        _ => return None,
    };
    (value.is_finite() && value.abs() < 100_000.0).then_some(value as f32)
}

/// A sketch solid's Distance and StartOffset with one of its caps pulled
/// `shift` units up off the sketch (down when less than 0): `end` is the
/// cap Distance reaches, as opposed to the one it starts at. Symmetric
/// solids grow both ways. `None` if it would be thinner than [`THINNEST`].
pub fn pulled_cap(
    symmetric: bool,
    (distance, start): (f64, f64),
    end: bool,
    shift: f64,
) -> Option<(f64, f64)> {
    let (distance, start) = match (symmetric, end) {
        (false, true) => (distance + shift, start),
        (false, false) => (distance - shift, start + shift),
        // The end cap is the one Distance points to.
        (true, true) => (distance + 2.0 * shift, start),
        (true, false) => (distance - 2.0 * shift, start),
    };
    (distance.abs() >= THINNEST).then_some((distance, start))
}

/// The height off the sketch of a solid's two caps: where it starts and
/// where Distance takes it.
pub fn cap_heights(symmetric: bool, distance: f64, start: f64) -> (f64, f64) {
    if symmetric {
        (-distance / 2.0, distance / 2.0)
    } else {
        (start, start + distance)
    }
}

/// A Rectangle's center and size with the side that `at` (on the sketch's
/// plane) is on moved `distance` along `normal` (the solid's outward
/// direction there, on the plane). `None` unless `normal` lines up with
/// one of the rectangle's sides, or if it would be thinner than
/// [`THINNEST`].
pub fn pulled_rectangle(
    (center, size, degrees): (DVec2, DVec2, f64),
    at: DVec2,
    normal: DVec2,
    distance: f64,
) -> Option<(DVec2, DVec2)> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let axes = [DVec2::new(cos, sin), DVec2::new(-sin, cos)];
    let axis = (0..2).find(|&i| normal.dot(axes[i]).abs() > f64::from(LINED_UP))?;
    let way = axes[axis];
    let side = (at - center).dot(way).signum();
    let moved = distance * normal.dot(way);
    let mut size = size;
    size[axis] += side * moved;
    (size[axis] >= THINNEST).then_some((center + way * moved / 2.0, size))
}

/// A round shape's radius (a Circle's, or a Polygon's to its corners) with
/// the side at `at` moved `distance` along `normal`, the solid's outward
/// direction there: out from the middle, it grows; a hole's side faces in,
/// so pulling it out shrinks the hole. A Polygon's sides are `sides` long
/// flat faces, so its corners move further than the face. `None` if it
/// would be smaller than [`THINNEST`].
pub fn pulled_radius(
    (center, radius, sides): (DVec2, f64, Option<u32>),
    at: DVec2,
    normal: DVec2,
    distance: f64,
) -> Option<f64> {
    let outward = (at - center).dot(normal).signum();
    let per = sides.map_or(1.0, |n| 1.0 / (std::f64::consts::PI / f64::from(n)).cos());
    let radius = radius + outward * distance * per;
    (radius >= THINNEST).then_some(radius)
}

/// Which face of a solid made by lifting `outlines` (loops on the sketch's
/// plane, holes and all) from `low` to `high` a ray meets first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PrismFace {
    /// The cap at `low` (facing down the plane's up) or `high`.
    Cap { high: bool },
    /// The side over edge `edge` (from point `edge` to the next) of
    /// outline `outline`.
    Side { outline: usize, edge: usize },
}

/// Where a ray (in the sketch's own space: X and Z on its plane, Y up off
/// it) first meets the solid made by lifting `outlines` from `low` to
/// `high`, counting a point inside an odd number of outlines as solid:
/// how far along the ray, which face, and the face's outward direction.
pub fn hit_prism(
    outlines: &[Vec<DVec2>],
    (low, high): (f64, f64),
    origin: DVec3,
    direction: DVec3,
) -> Option<(f64, PrismFace, DVec3)> {
    let (low, high) = (low.min(high), low.max(high));
    let mut best: Option<(f64, PrismFace, DVec3)> = None;
    let mut keep = |t: f64, face: PrismFace, normal: DVec3| {
        if t > 1e-6 && best.is_none_or(|(near, _, _)| t < near) {
            best = Some((t, face, normal));
        }
    };
    if direction.y.abs() > 1e-9 {
        for (height, is_high) in [(low, false), (high, true)] {
            let t = (height - origin.y) / direction.y;
            let point = origin + direction * t;
            if solid_at(outlines, DVec2::new(point.x, point.z)) {
                let up = if is_high { 1.0 } else { -1.0 };
                keep(
                    t,
                    PrismFace::Cap { high: is_high },
                    DVec3::new(0.0, up, 0.0),
                );
            }
        }
    }
    let flat = DVec2::new(direction.x, direction.z);
    let from = DVec2::new(origin.x, origin.z);
    for (o, outline) in outlines.iter().enumerate() {
        let count = outline.len();
        if count < 3 {
            continue;
        }
        for edge in 0..count {
            let (a, b) = (outline[edge], outline[(edge + 1) % count]);
            let along = b - a;
            let Some(across) = DVec2::new(along.y, -along.x).try_normalize() else {
                continue;
            };
            let facing = across.dot(flat);
            if facing.abs() < 1e-12 {
                continue;
            }
            let t = across.dot(a - from) / facing;
            let point = origin + direction * t;
            let on = (DVec2::new(point.x, point.z) - a).dot(along) / along.length_squared();
            if !(0.0..=1.0).contains(&on) || point.y < low || point.y > high {
                continue;
            }
            // Out of the solid: away from the side that's solid.
            let middle = (a + b) / 2.0;
            let reach = 1e-4 * along.length().max(1e-3);
            let out = if solid_at(outlines, middle + across * reach) {
                -across
            } else {
                across
            };
            keep(
                t,
                PrismFace::Side { outline: o, edge },
                DVec3::new(out.x, 0.0, out.y),
            );
        }
    }
    best
}

/// Whether `point` is inside an odd number of `outlines`: solid, with a
/// shape inside another a hole and one inside that solid again.
pub fn solid_at(outlines: &[Vec<DVec2>], point: DVec2) -> bool {
    outlines
        .iter()
        .filter(|outline| inside(outline, point))
        .count()
        % 2
        == 1
}

/// Whether `point` is inside the loop `outline` (even-odd).
fn inside(outline: &[DVec2], point: DVec2) -> bool {
    let mut inside = false;
    let count = outline.len();
    for i in 0..count {
        let (a, b) = (outline[i], outline[(i + 1) % count]);
        if (a.y > point.y) != (b.y > point.y) {
            let x = a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if point.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn a_box_face_grows_out_while_the_face_across_stays() {
        let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        // The box's +X face, turned a quarter, faces -Z in the world.
        let face = box_face(turn, Vec3::NEG_Z).unwrap();
        assert_eq!(face, (0, 1.0));
        let (size, middle) =
            pulled_box(Vec3::ZERO, turn, Vec3::new(4.0, 2.0, 2.0), face, 1.0).unwrap();
        assert!(close(size, Vec3::new(5.0, 2.0, 2.0)), "{size}");
        assert!(close(middle, Vec3::new(0.0, 0.0, -0.5)), "{middle}");
        // The -X face (at +Z in the world) stayed at z = 2.
        assert!((middle.z + size.x / 2.0 - 2.0).abs() < 1e-4);
        // Pushed in further than it's thick: refused.
        assert!(pulled_box(Vec3::ZERO, turn, Vec3::new(4.0, 2.0, 2.0), face, -4.0).is_none());
        // A slanted normal isn't a box face.
        assert!(box_face(Quat::IDENTITY, Vec3::new(1.0, 1.0, 0.0).normalize()).is_none());
    }

    #[test]
    fn a_pull_with_ctrl_makes_a_new_box_on_the_face_or_inside_it() {
        let size = Vec3::new(4.0, 2.0, 2.0);
        let (thin, middle) = pulled_copy(Vec3::ZERO, Quat::IDENTITY, size, (1, 1.0), 3.0).unwrap();
        assert!(close(thin, Vec3::new(4.0, 3.0, 2.0)), "{thin}");
        assert!(close(middle, Vec3::new(0.0, 2.5, 0.0)), "{middle}");
        let (thin, middle) = pulled_copy(Vec3::ZERO, Quat::IDENTITY, size, (1, 1.0), -0.5).unwrap();
        assert!(close(thin, Vec3::new(4.0, 0.5, 2.0)), "{thin}");
        assert!(close(middle, Vec3::new(0.0, 0.75, 0.0)), "{middle}");
    }

    #[test]
    fn the_mouse_pulls_as_far_as_its_ray_comes_near_the_faces_line() {
        // Looking along -Z at the line up through the origin, from y = 3.
        let pulled = along(Vec3::ZERO, Vec3::Y, Vec3::new(0.0, 3.0, 10.0), Vec3::NEG_Z).unwrap();
        assert!((pulled - 3.0).abs() < 1e-4, "{pulled}");
        // Straight down the line: can't say.
        assert!(along(Vec3::ZERO, Vec3::Y, Vec3::new(0.0, 9.0, 0.0), Vec3::NEG_Y).is_none());
        assert_eq!(stepped(1.26, 0.5), 1.5);
        assert_eq!(stepped(1.26, 0.0), 1.26);
    }

    #[test]
    fn a_typed_distance_takes_units_math_and_a_minus() {
        let shown = lengths::shown();
        lengths::set(axcenity_core::units::LengthUnit::Units);
        assert_eq!(typed_distance("2.5"), Some(2.5));
        assert_eq!(typed_distance("-3"), Some(-3.0));
        assert_eq!(typed_distance("2*4"), Some(8.0));
        let metre = typed_distance("1m").unwrap();
        assert!((f64::from(metre) - axcenity_core::units::UNITS_PER_METRE).abs() < 1e-4);
        assert_eq!(typed_distance("wide"), None);
        lengths::set(shown);
    }

    #[test]
    fn pulling_a_cap_moves_only_that_cap() {
        // Rising 4 from 1 off the sketch: the top pulled 1 up.
        assert_eq!(pulled_cap(false, (4.0, 1.0), true, 1.0), Some((5.0, 1.0)));
        // The bottom pulled 1 down: it starts lower and is as much taller.
        assert_eq!(pulled_cap(false, (4.0, 1.0), false, -1.0), Some((5.0, 0.0)));
        // Symmetric grows both ways.
        assert_eq!(pulled_cap(true, (4.0, 0.0), true, 1.0), Some((6.0, 0.0)));
        assert_eq!(pulled_cap(true, (4.0, 0.0), false, -1.0), Some((6.0, 0.0)));
        // Down through the other cap: refused.
        assert_eq!(pulled_cap(false, (4.0, 0.0), true, -4.0), None);
        assert_eq!(cap_heights(true, 4.0, 9.0), (-2.0, 2.0));
        assert_eq!(cap_heights(false, 4.0, 1.0), (1.0, 5.0));
    }

    #[test]
    fn a_rectangles_side_moves_out_and_a_holes_side_moves_in() {
        let rect = (DVec2::ZERO, DVec2::new(4.0, 2.0), 0.0);
        // Its +X side pulled out 1: 5 wide, its middle half a unit over.
        let (center, size) = pulled_rectangle(rect, DVec2::new(2.0, 0.3), DVec2::X, 1.0).unwrap();
        assert_eq!((center, size), (DVec2::new(0.5, 0.0), DVec2::new(5.0, 2.0)));
        // As a hole, that side's solid faces -X (into the hole): pulled out
        // 1, the hole is a unit narrower, its far side where it was.
        let (center, size) =
            pulled_rectangle(rect, DVec2::new(2.0, 0.3), DVec2::NEG_X, 1.0).unwrap();
        assert_eq!(
            (center, size),
            (DVec2::new(-0.5, 0.0), DVec2::new(3.0, 2.0))
        );
        // Turned a quarter, its long side faces Y.
        let turned = (DVec2::ZERO, DVec2::new(4.0, 2.0), 90.0);
        let (_, size) = pulled_rectangle(turned, DVec2::new(0.0, 2.0), DVec2::Y, 1.0).unwrap();
        assert!((size - DVec2::new(5.0, 2.0)).length() < 1e-9, "{size}");
        // A slanted side isn't one of a rectangle's.
        assert!(pulled_rectangle(rect, DVec2::X, DVec2::ONE.normalize(), 1.0).is_none());
    }

    #[test]
    fn a_round_side_grows_its_radius_and_a_polygons_corners_go_further() {
        let at = DVec2::new(2.0, 0.0);
        assert_eq!(
            pulled_radius((DVec2::ZERO, 2.0, None), at, DVec2::X, 0.5),
            Some(2.5)
        );
        // A round hole pulled out (its face looks in) gets smaller.
        assert_eq!(
            pulled_radius((DVec2::ZERO, 2.0, None), at, DVec2::NEG_X, 0.5),
            Some(1.5)
        );
        // A square's corners are 1/cos(45°) further than its sides.
        let square = pulled_radius((DVec2::ZERO, 2.0, Some(4)), at, DVec2::X, 1.0).unwrap();
        assert!((square - (2.0 + 2f64.sqrt())).abs() < 1e-9, "{square}");
    }

    #[test]
    fn a_ray_meets_a_solid_with_a_hole_on_its_cap_or_its_inner_side() {
        let square = |half: f64| {
            vec![
                DVec2::new(-half, -half),
                DVec2::new(half, -half),
                DVec2::new(half, half),
                DVec2::new(-half, half),
            ]
        };
        let outlines = vec![square(2.0), square(1.0)];
        // Straight down onto the ring: the top cap, facing up.
        let (t, face, normal) = hit_prism(
            &outlines,
            (0.0, 3.0),
            DVec3::new(1.5, 10.0, 0.0),
            DVec3::NEG_Y,
        )
        .unwrap();
        assert_eq!(face, PrismFace::Cap { high: true });
        assert!((t - 7.0).abs() < 1e-9 && normal == DVec3::Y);
        // Down through the hole: nothing.
        assert!(
            hit_prism(
                &outlines,
                (0.0, 3.0),
                DVec3::new(0.0, 10.0, 0.0),
                DVec3::NEG_Y
            )
            .is_none()
        );
        // From inside the hole across to its +X side: that face looks back
        // into the hole, so -X is out of the solid.
        let (t, face, normal) =
            hit_prism(&outlines, (0.0, 3.0), DVec3::new(0.0, 1.0, 0.0), DVec3::X).unwrap();
        assert_eq!(
            face,
            PrismFace::Side {
                outline: 1,
                edge: 1
            }
        );
        assert!((t - 1.0).abs() < 1e-9, "{t}");
        assert!((normal - DVec3::NEG_X).length() < 1e-9, "{normal}");
        // From outside onto the outer +X side.
        let (_, face, normal) = hit_prism(
            &outlines,
            (0.0, 3.0),
            DVec3::new(9.0, 1.0, 0.5),
            DVec3::NEG_X,
        )
        .unwrap();
        assert_eq!(
            face,
            PrismFace::Side {
                outline: 0,
                edge: 1
            }
        );
        assert!((normal - DVec3::X).length() < 1e-9, "{normal}");
    }
}
