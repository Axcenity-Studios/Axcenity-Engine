//! Edge snapping ("Edges" in the Snapping group): while something is moved,
//! its outline lines up with the outlines of the parts around it, so it
//! doesn't have to be placed by hand.
//!
//! Along each way the move may go, the moving box's two faces and its
//! middle are pulled into line with the faces and middles of nearby boxes
//! turned the same way ([`align`]): flush against a neighbour, in line
//! with its side, or centered on it. Unlike Surfaces, the neighbour doesn't
//! have to be in the move's path: a crate slid along a wall lines up with
//! the end of a shelf beside it. Each way is lined up on its own, so one
//! face can follow one part and the other way another; when both line up
//! with the same part, their edges meet. The lines it lined up along are
//! returned as guides to draw.
//!
//! The pieces are plain math on [`Obb`]s, so other tools can use them too:
//! [`group`] makes one box of a selection or a Model, [`align`] works for a
//! point (a box with no size), as a floor plan's corner being drawn, and
//! [`Obb::edges`] with [`onto_edge`] puts a point on the nearest edge.

use axcenity_render::glam::Vec3;

use super::points::Freedom;
use super::{Obb, Obstacle, SQUARE};

/// How far around a move (as a multiple of the snap reach, so in points on
/// screen: 8 × 10) the parts it can line up with are.
pub const NEIGHBOURS: f32 = 8.0;
/// How close to square to a surface's facing one of the box's own axes must
/// be to slide along it (about 2.5°).
const ACROSS: f32 = 0.045;
/// Lines closer than this (units) count as the same line.
const SAME: f32 = 1e-3;
/// The most guides drawn for one way.
const MOST_GUIDES: usize = 4;

/// How a move lined up along one way, named in the label beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lined {
    /// One face against the other part's facing face: edge to edge.
    EdgeToEdge,
    /// A face in line with the other part's face on the same side.
    InLine,
    /// Middle to middle.
    Middle,
}

impl Lined {
    /// Its name in the label (English: translate it where it's drawn).
    pub fn name(self) -> &'static str {
        match self {
            Lined::EdgeToEdge => "Edge to edge",
            Lined::InLine => "In line",
            Lined::Middle => "Middle",
        }
    }

    /// Which of [`pairs`]'s moves it is.
    fn of_pair(index: usize) -> Lined {
        match index {
            0 | 1 => Lined::EdgeToEdge,
            2 | 3 => Lined::InLine,
            _ => Lined::Middle,
        }
    }
}

/// Where an aligned move should go, and what it lined up with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alignment {
    /// How much further to move.
    pub shift: Vec3,
    /// The ways (one unit long, square to each other) it lined up along:
    /// `shift` goes only along these.
    pub ways: Vec<Vec3>,
    /// The lines lined up along, each from the moved box to the part it
    /// lined up with, both ends on the shared plane.
    pub guides: Vec<[Vec3; 2]>,
    /// How it lined up along each of `ways`, in the same order.
    pub lined: Vec<Lined>,
}

impl Obb {
    /// Its 12 edges, each as its two ends.
    pub fn edges(&self) -> Vec<[Vec3; 2]> {
        let corner = |x: f32, y: f32, z: f32| {
            self.center
                + self.axes[0] * self.half.x * x
                + self.axes[1] * self.half.y * y
                + self.axes[2] * self.half.z * z
        };
        let signs = [-1.0, 1.0];
        let mut edges = Vec::with_capacity(12);
        for a in signs {
            for b in signs {
                edges.push([corner(-1.0, a, b), corner(1.0, a, b)]);
                edges.push([corner(a, -1.0, b), corner(a, 1.0, b)]);
                edges.push([corner(a, b, -1.0), corner(a, b, 1.0)]);
            }
        }
        edges
    }

    /// Whether `other` is turned the same way, give or take quarter turns:
    /// each of its axes lies along one of this box's.
    pub fn parallel(&self, other: &Obb) -> bool {
        other.axes.iter().all(|&axis| self.square_to(axis))
    }
}

/// One box around all of `boxes`: in the first one's frame when they're
/// all turned the same way (a Model's walls, a row of crates), otherwise
/// along the world's axes. `None` for no boxes.
pub fn group(boxes: &[Obb]) -> Option<Obb> {
    let first = *boxes.first()?;
    if boxes.len() == 1 {
        return Some(first);
    }
    let axes = if boxes.iter().all(|obb| first.parallel(obb)) {
        first.axes
    } else {
        [Vec3::X, Vec3::Y, Vec3::Z]
    };
    let mut low = Vec3::splat(f32::INFINITY);
    let mut high = Vec3::splat(f32::NEG_INFINITY);
    for obb in boxes {
        for i in 0..3 {
            let (start, end) = obb.extent(axes[i]);
            low[i] = low[i].min(start);
            high[i] = high[i].max(end);
        }
    }
    let middle = (low + high) / 2.0;
    Some(Obb {
        center: axes[0] * middle.x + axes[1] * middle.y + axes[2] * middle.z,
        axes,
        half: (high - low) / 2.0,
    })
}

/// The ways (one unit long) along `moving`'s own axes that `freedom`
/// lets it go: the handle's line if one of its axes lies along it, or the
/// axes lying across the surface it slides on.
fn ways(moving: &Obb, freedom: Freedom) -> Vec<Vec3> {
    match freedom {
        Freedom::Along(way) => moving
            .axes
            .iter()
            .filter(|axis| axis.dot(way).abs() > SQUARE)
            .map(|&axis| axis * axis.dot(way).signum())
            .collect(),
        Freedom::Across(normal) => moving
            .axes
            .iter()
            .filter(|axis| axis.dot(normal).abs() < ACROSS)
            .copied()
            .collect(),
    }
}

/// The places along `way` a box can be lined up by: its start, its end
/// and its middle, as `(start, end, middle)`.
fn lines(obb: &Obb, way: Vec3) -> [f32; 3] {
    let (start, end) = obb.extent(way);
    [start, end, (start + end) / 2.0]
}

/// The moves along a way that line `own` up with `theirs` (each from
/// [`lines`]), with the line each lands on: either face against either
/// face, and middle to middle.
fn pairs(own: [f32; 3], theirs: [f32; 3]) -> [(f32, f32); 5] {
    let [start, end, middle] = own;
    let [other_start, other_end, other_middle] = theirs;
    [
        (other_start - end, other_start),
        (other_end - start, other_end),
        (other_start - start, other_start),
        (other_end - end, other_end),
        (other_middle - middle, other_middle),
    ]
}

/// For `moving` (where the move has got it so far), the nearest further
/// move, within `reach` units along each way `freedom` allows, that lines
/// its faces or middle up with those of a visible box within `radius`
/// units that's turned the same way. `None` if nothing is that close.
pub fn align(
    moving: &Obb,
    freedom: Freedom,
    obstacles: &[Obstacle],
    reach: f32,
    radius: f32,
) -> Option<Alignment> {
    if reach <= 0.0 {
        return None;
    }
    let near: Vec<&Obb> = obstacles
        .iter()
        .filter(|other| other.visible && moving.gap(&other.obb) <= radius)
        .map(|other| &other.obb)
        .collect();
    let mut found = Alignment::default();
    let mut any = false;
    for way in ways(moving, freedom) {
        let own = lines(moving, way);
        let square: Vec<&&Obb> = near
            .iter()
            .filter(|other| other.square_to(way) && moving.parallel(other))
            .collect();
        let best = square
            .iter()
            .flat_map(|other| pairs(own, lines(other, way)).into_iter().enumerate())
            .filter(|(_, (shift, _))| shift.abs() <= reach)
            .min_by(|a, b| a.1.0.abs().total_cmp(&b.1.0.abs()));
        let Some((index, (shift, _))) = best else {
            continue;
        };
        any = true;
        found.shift += way * shift;
        found.ways.push(way);
        found.lined.push(Lined::of_pair(index));
        // Every box lined up with by that move, nearest first.
        let mut lined: Vec<(f32, Vec3)> = square
            .iter()
            .filter_map(|other| {
                let plane = pairs(own, lines(other, way))
                    .into_iter()
                    .find(|(other_shift, _)| (other_shift - shift).abs() < SAME)?
                    .1;
                Some((
                    moving.gap(other),
                    other.center + way * (plane - other.center.dot(way)),
                ))
            })
            .collect();
        lined.sort_by(|a, b| a.0.total_cmp(&b.0));
        // From the moved box's middle, on the shared plane, to the part's.
        let middle = moving.center + way * shift;
        for (_, to) in lined.into_iter().take(MOST_GUIDES) {
            let from = middle + way * (to.dot(way) - middle.dot(way));
            found.guides.push([from, to]);
        }
    }
    any.then_some(found)
}

/// The edges of the visible boxes within `radius` units of `moving`.
pub fn nearby_edges(moving: &Obb, obstacles: &[Obstacle], radius: f32) -> Vec<[Vec3; 2]> {
    obstacles
        .iter()
        .filter(|other| other.visible && moving.gap(&other.obb) <= radius)
        .flat_map(|other| other.obb.edges())
        .collect()
}

/// The point on any of `edges` nearest `point`, if one is within `reach`
/// units, with the edge it's on.
pub fn onto_edge(point: Vec3, edges: &[[Vec3; 2]], reach: f32) -> Option<(Vec3, [Vec3; 2])> {
    edges
        .iter()
        .map(|&[a, b]| {
            let along = b - a;
            let t = if along.length_squared() > 0.0 {
                ((point - a).dot(along) / along.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (a + along * t, [a, b])
        })
        .filter(|(at, _)| at.distance(point) <= reach)
        .min_by(|a, b| a.0.distance(point).total_cmp(&b.0.distance(point)))
}

#[cfg(test)]
mod tests {
    use axcenity_render::glam::Quat;

    use super::super::{obb, wall};
    use super::*;

    fn block(center: Vec3, size: Vec3) -> Obb {
        obb(center, size, Quat::IDENTITY)
    }

    fn close(a: Vec3, b: Vec3) -> bool {
        a.abs_diff_eq(b, 1e-4)
    }

    #[test]
    fn a_box_beside_another_lines_its_end_up_with_the_other_s_end() {
        // A 2×2×2 crate on the floor, sliding along X past a 6-long shelf
        // standing 3 units off to its side (not in its way).
        let shelf = wall(block(Vec3::new(5.0, 1.0, 3.0), Vec3::new(6.0, 2.0, 1.0)));
        // The shelf runs from x 2 to 8; the crate's left face is at 1.8.
        let crate_box = block(Vec3::new(2.8, 1.0, 0.0), Vec3::splat(2.0));
        let found = align(&crate_box, Freedom::Across(Vec3::Y), &[shelf], 0.5, 8.0).unwrap();
        assert!(
            close(found.shift, Vec3::new(0.2, 0.0, 0.0)),
            "{}",
            found.shift
        );
        // One guide, along the shared line x = 2, from the crate to the shelf.
        assert_eq!(found.guides.len(), 1);
        let [from, to] = found.guides[0];
        assert!((from.x - 2.0).abs() < 1e-4 && (to.x - 2.0).abs() < 1e-4);
        assert!(close(to, Vec3::new(2.0, 1.0, 3.0)), "{to}");
        assert_eq!(found.lined, [Lined::InLine]);
    }

    #[test]
    fn each_way_lines_up_on_its_own_and_meeting_edges_line_up_both() {
        // A pillar near a crate's corner: across the floor, X lines up with
        // its right face and Z sits flush against its front.
        let pillar = wall(block(Vec3::new(0.0, 2.0, 0.0), Vec3::new(2.0, 4.0, 2.0)));
        let crate_box = block(Vec3::new(0.15, 1.0, 2.1), Vec3::splat(2.0));
        let found = align(&crate_box, Freedom::Across(Vec3::Y), &[pillar], 0.5, 8.0).unwrap();
        assert!(
            close(found.shift, Vec3::new(-0.15, 0.0, -0.1)),
            "{}",
            found.shift
        );
        assert_eq!(found.guides.len(), 2);
        // In line along X, flush (edge to edge) along Z.
        let along = |way: Vec3| {
            let i = found
                .ways
                .iter()
                .position(|w| w.abs_diff_eq(way, 1e-4) || w.abs_diff_eq(-way, 1e-4));
            found.lined[i.unwrap()]
        };
        assert_eq!(along(Vec3::X), Lined::InLine);
        assert_eq!(along(Vec3::Z), Lined::EdgeToEdge);
    }

    #[test]
    fn a_box_centers_on_a_part_when_its_middle_comes_near() {
        // A 1-wide window slid along a 10-long wall centers on it at x 0.
        let wall_part = wall(block(Vec3::new(0.0, 2.0, 0.0), Vec3::new(10.0, 4.0, 0.4)));
        let window = block(Vec3::new(0.3, 2.0, 0.5), Vec3::new(1.0, 1.0, 0.2));
        let found = align(&window, Freedom::Along(Vec3::X), &[wall_part], 0.4, 8.0).unwrap();
        assert!(
            close(found.shift, Vec3::new(-0.3, 0.0, 0.0)),
            "{}",
            found.shift
        );
        // The guide runs along the middle line.
        assert!(found.guides[0].iter().all(|end| end.x.abs() < 1e-4));
        assert_eq!(found.lined, [Lined::Middle]);
    }

    #[test]
    fn far_turned_hidden_or_out_of_reach_parts_do_not_pull() {
        let crate_box = block(Vec3::new(2.8, 1.0, 0.0), Vec3::splat(2.0));
        let shelf = block(Vec3::new(5.0, 1.0, 3.0), Vec3::new(6.0, 2.0, 1.0));
        let across = Freedom::Across(Vec3::Y);
        // Too far around the move to count.
        assert_eq!(align(&crate_box, across, &[wall(shelf)], 0.5, 1.0), None);
        // Its lines are more than `reach` away.
        assert_eq!(align(&crate_box, across, &[wall(shelf)], 0.1, 8.0), None);
        let hidden = Obstacle {
            visible: false,
            ..wall(shelf)
        };
        assert_eq!(align(&crate_box, across, &[hidden], 0.5, 8.0), None);
        // Turned 30°: its faces don't run the crate's way.
        let turned = obb(
            shelf.center,
            Vec3::new(6.0, 2.0, 1.0),
            Quat::from_rotation_y(30f32.to_radians()),
        );
        assert_eq!(align(&crate_box, across, &[wall(turned)], 0.5, 8.0), None);
    }

    #[test]
    fn a_turned_box_lines_up_with_a_part_turned_the_same_way_along_their_own_axes() {
        let turn = Quat::from_rotation_y(30f32.to_radians());
        let along = turn * Vec3::X;
        let wall_part = wall(obb(Vec3::ZERO, Vec3::new(10.0, 4.0, 0.4), turn));
        // A crate turned the same way, its right end 0.2 short of the wall's.
        let crate_box = obb(along * 4.0 + turn * Vec3::Z * 2.0, Vec3::splat(1.6), turn);
        let found = align(&crate_box, Freedom::Across(Vec3::Y), &[wall_part], 0.5, 8.0).unwrap();
        // It goes along the wall's length, not the world's X.
        assert!(close(found.shift, along * 0.2), "{}", found.shift);
    }

    #[test]
    fn a_handle_move_lines_up_only_along_its_own_line() {
        let shelf = wall(block(Vec3::new(5.0, 1.0, 3.0), Vec3::new(6.0, 2.0, 1.0)));
        let crate_box = block(Vec3::new(2.8, 1.2, 0.0), Vec3::splat(2.0));
        let found = align(&crate_box, Freedom::Along(Vec3::NEG_X), &[shelf], 0.5, 8.0).unwrap();
        assert!(
            close(found.shift, Vec3::new(0.2, 0.0, 0.0)),
            "{}",
            found.shift
        );
        // Up and down isn't its line, so the 0.2 off in height stays.
        assert_eq!(found.shift.y, 0.0);
    }

    #[test]
    fn a_group_of_boxes_makes_one_box_in_their_frame_or_the_world_s() {
        let turn = Quat::from_rotation_y(0.5);
        let a = obb(Vec3::ZERO, Vec3::splat(2.0), turn);
        let b = obb(turn * Vec3::new(4.0, 0.0, 0.0), Vec3::splat(2.0), turn);
        let both = group(&[a, b]).unwrap();
        assert!(close(both.half, Vec3::new(3.0, 1.0, 1.0)), "{}", both.half);
        assert!(close(both.center, turn * Vec3::new(2.0, 0.0, 0.0)));
        assert_eq!(both.axes, a.axes);
        // Mixed turns: the world box around them.
        let straight = block(Vec3::new(0.0, 5.0, 0.0), Vec3::splat(2.0));
        let mixed = group(&[a, straight]).unwrap();
        assert_eq!(mixed.axes, [Vec3::X, Vec3::Y, Vec3::Z]);
        assert!(mixed.extent(Vec3::Y).1 > 5.99);
        assert_eq!(group(&[]), None);
    }

    #[test]
    fn a_point_lands_on_the_nearest_edge_in_reach() {
        let edges = block(Vec3::ZERO, Vec3::splat(2.0)).edges();
        assert_eq!(edges.len(), 12);
        let (at, [a, b]) = onto_edge(Vec3::new(0.3, 1.1, 1.05), &edges, 0.2).unwrap();
        assert!(close(at, Vec3::new(0.3, 1.0, 1.0)), "{at}");
        assert!(close(a, Vec3::new(-1.0, 1.0, 1.0)) && close(b, Vec3::new(1.0, 1.0, 1.0)));
        assert_eq!(onto_edge(Vec3::new(0.0, 2.0, 0.0), &edges, 0.2), None);
    }

    #[test]
    fn a_point_lines_up_with_the_faces_around_it_like_a_plan_corner() {
        // A floor plan's corner (a box with no size) drawn near a room's
        // wall lines up with the wall's outside face.
        let room_wall = wall(block(Vec3::new(0.0, 1.5, 0.0), Vec3::new(8.0, 3.0, 0.2)));
        let corner = block(Vec3::new(4.1, 0.0, 3.0), Vec3::ZERO);
        let found = align(&corner, Freedom::Across(Vec3::Y), &[room_wall], 0.3, 8.0).unwrap();
        assert!(
            close(found.shift, Vec3::new(-0.1, 0.0, 0.0)),
            "{}",
            found.shift
        );
    }
}
