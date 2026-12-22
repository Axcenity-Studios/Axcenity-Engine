//! Whether what's left standing of a broken part balances on what still
//! holds it (destruction, 2026-12-22, from the showcase's Desert shed: a
//! corner of wall left standing on the floor held up the whole roof).
//!
//! A group of a Progressive Fracture's pieces stays anchored while it
//! holds a support. Once something a support rested on has broken away
//! or fallen ([`crate::progressive::Progressive::lose_supports`]), that's
//! not enough: its middle (by volume) must be over where its supports
//! still rest, within the outline round that seen from above, or it tips
//! off and falls. A roof left on one post or one corner of wall comes
//! down; one on three of its four posts stays. A part held from the side
//! (a lintel, [`crate::held`]) and one whose holders all still stand are
//! left as they are, however it broke itself: a plank snapped between
//! its pillars keeps its ends on them, and a wall holed at its foot
//! stands round the hole, fixed where they were built.

use rapier3d::glamx::{Vec2, Vec3};

use crate::held::PieceBox;

/// How far past the outline round its supports a middle may be and still
/// balance, in units (pieces are cut a little rough).
const SLACK: f32 = 0.05;

/// Whether `middle` is over `footprint` (points seen from above, x and
/// z: the corners of where each support rests on what holds it), within
/// [`SLACK`] of the outline round them. False with none.
pub(crate) fn balances(middle: Vec3, footprint: &[Vec2]) -> bool {
    let outline = outline(footprint.to_vec());
    let point = Vec2::new(middle.x, middle.z);
    match outline.len() {
        0 => false,
        1 => outline[0].distance(point) <= SLACK,
        2 => distance_to_segment(point, outline[0], outline[1]) <= SLACK,
        n => (0..n).all(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let edge = b - a;
            // Counter-clockwise: inside is to the left of every edge.
            edge.perp_dot(point - a) >= -SLACK * edge.length()
        }),
    }
}

/// Where `piece` rests on `holder`, seen from above: the corners of the
/// overlap of their outlines (each box's extent in x and z), or of the
/// piece's own outline if they don't overlap.
pub(crate) fn resting_on(piece: &PieceBox, holder: &PieceBox) -> [Vec2; 4] {
    let (piece_low, piece_high) = extent(piece);
    let (holder_low, holder_high) = extent(holder);
    let low = piece_low.max(holder_low);
    let high = piece_high.min(holder_high);
    let (low, high) = if low.cmple(high).all() {
        (low, high)
    } else {
        (piece_low, piece_high)
    };
    [
        low,
        Vec2::new(high.x, low.y),
        high,
        Vec2::new(low.x, high.y),
    ]
}

/// The outline of `piece` seen from above.
pub(crate) fn outline_of(piece: &PieceBox) -> [Vec2; 4] {
    let (low, high) = extent(piece);
    [
        low,
        Vec2::new(high.x, low.y),
        high,
        Vec2::new(low.x, high.y),
    ]
}

/// A box's least and most x and z.
fn extent(piece: &PieceBox) -> (Vec2, Vec2) {
    corners_from_above(piece).fold(
        (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
        |(low, high), c| (low.min(c), high.max(c)),
    )
}

/// A box's eight corners seen from above (x and z).
fn corners_from_above(piece: &PieceBox) -> impl Iterator<Item = Vec2> + '_ {
    (0..8).map(move |i| {
        let sign = Vec3::new(
            if i & 1 == 0 { -1.0 } else { 1.0 },
            if i & 2 == 0 { -1.0 } else { 1.0 },
            if i & 4 == 0 { -1.0 } else { 1.0 },
        );
        let corner = piece.center + piece.turn * (piece.half * sign);
        Vec2::new(corner.x, corner.z)
    })
}

/// The smallest convex outline round `points`, counter-clockwise (the
/// monotone chain): one or two points if they're all one or on a line.
fn outline(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup_by(|a, b| a.distance(*b) < 1e-6);
    if points.len() < 3 {
        return points;
    }
    let turns_left = |o: Vec2, a: Vec2, b: Vec2| (a - o).perp_dot(b - o) > 1e-9;
    let mut lower: Vec<Vec2> = Vec::new();
    for &p in &points {
        while lower.len() >= 2 && !turns_left(lower[lower.len() - 2], lower[lower.len() - 1], p) {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<Vec2> = Vec::new();
    for &p in points.iter().rev() {
        while upper.len() >= 2 && !turns_left(upper[upper.len() - 2], upper[upper.len() - 1], p) {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn distance_to_segment(point: Vec2, a: Vec2, b: Vec2) -> f32 {
    let edge = b - a;
    let along = ((point - a).dot(edge) / edge.length_squared().max(1e-12)).clamp(0.0, 1.0);
    point.distance(a + edge * along)
}

#[cfg(test)]
mod tests {
    use rapier3d::glamx::Quat;

    use super::*;

    fn post(x: f32, z: f32) -> PieceBox {
        PieceBox::new(
            Vec3::new(x, 3.0, z),
            Quat::IDENTITY,
            Vec3::new(1.0, 6.0, 1.0),
        )
    }

    #[test]
    fn a_middle_balances_over_three_posts_of_four_and_not_over_one() {
        let middle = Vec3::new(0.0, 6.5, 0.0);
        let posts = [
            post(-4.0, -4.0),
            post(4.0, -4.0),
            post(4.0, 4.0),
            post(-4.0, 4.0),
        ];
        let on =
            |chosen: &[PieceBox]| -> Vec<Vec2> { chosen.iter().flat_map(outline_of).collect() };
        assert!(balances(middle, &on(&posts)));
        assert!(balances(middle, &on(&posts[..3])));
        assert!(!balances(middle, &on(&posts[..1])));
        // Two posts on a diagonal hold it; two along one side don't.
        assert!(balances(middle, &on(&[posts[0], posts[2]])));
        assert!(!balances(middle, &on(&posts[..2])));
        assert!(!balances(middle, &[]));
    }

    #[test]
    fn a_piece_rests_only_where_it_is_over_what_holds_it() {
        // A 4 × 3 roof piece reaching from x -1 to 3, on a post from 2 to 3.
        let piece = PieceBox::new(
            Vec3::new(1.0, 6.5, 0.0),
            Quat::IDENTITY,
            Vec3::new(4.0, 1.0, 3.0),
        );
        let post = post(2.5, 0.0);
        let rests = resting_on(&piece, &post);
        assert!(!balances(Vec3::new(0.0, 6.5, 0.0), &rests));
        assert!(balances(Vec3::new(2.5, 6.5, 0.0), &rests));
    }

    #[test]
    fn a_turned_box_is_seen_from_above_as_turned() {
        // A 6 × 1 plank turned a quarter round stands along z, not x.
        let plank = PieceBox::new(
            Vec3::ZERO,
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            Vec3::new(6.0, 1.0, 1.0),
        );
        assert!(balances(Vec3::new(0.0, 2.0, 2.5), &outline_of(&plank)));
        assert!(!balances(Vec3::new(2.5, 2.0, 0.0), &outline_of(&plank)));
    }
}
