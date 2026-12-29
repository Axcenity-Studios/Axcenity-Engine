//! A fence or wall along a road's sides, out past everything else it
//! stands (its right of way's fence, or a noise wall): a floor plan fence
//! ([`fence_along`]) of the road's [`RoadsideFence`] style, its posts a
//! bay apart along a line `RoadsideFenceOffset` units out from the road's
//! outermost piece (its sidewalk, barrier or poles), on the ground there.
//!
//! It stops where a junction cuts the road's edge, as the other props do
//! ([`side_cuts`]), and further back the further out it stands, so it
//! leaves a side road's mouth open; each stretch between ends on braced
//! end posts. Its good side faces away from the road (a field fence's
//! wire on the field's side). On the inside of a bend tighter than its
//! offset, the points that would double back are left out.

use axcenity_core::Value;
use glam::{DVec2, DVec3, Vec2};

use super::{PropSettings, opened, point_at, right_of, side_cuts};
use crate::building::Block;
use crate::floor_plan::{FenceLook, FenceSlope, FenceStyle, fence_along};
use crate::junctions::Cuts;
use crate::paths::PathSettings;
use crate::roads::kept;

/// A noise wall panel's face (`assets/roads/hardware/make.py`
/// `noise_wall_concrete`): precast concrete with rain streaks hanging
/// from its top.
pub const NOISE_WALL_MATERIAL: &str = "assets/materials/roadside/Noise wall concrete.material.json";

/// The most fence bays one road stands, both sides together.
const MOST_BAYS: usize = 3000;
/// Units between the points the offset line is read at along the road.
const STEP: f64 = 1.0;

/// What stands along a road's sides out at its right of way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoadsideFence {
    #[default]
    None,
    /// Woven wire field fence under barbed wire, on steel T-posts.
    WovenWire,
    /// Galvanized chain link on pipe posts.
    ChainLink,
    /// A paddock's three board post-and-rail.
    Ranch,
    /// Rough split rails through split posts.
    SplitRail,
    /// Precast concrete panels between steel H-posts.
    NoiseWall,
}

impl RoadsideFence {
    pub const ALL: [RoadsideFence; 6] = [
        RoadsideFence::None,
        RoadsideFence::WovenWire,
        RoadsideFence::ChainLink,
        RoadsideFence::Ranch,
        RoadsideFence::SplitRail,
        RoadsideFence::NoiseWall,
    ];

    /// The fence a property (`RoadsideFence`) names, none if none.
    pub fn of(value: Option<&Value>) -> RoadsideFence {
        match value {
            Some(Value::EnumItem(item)) => RoadsideFence::ALL
                .into_iter()
                .find(|fence| fence.name() == item.item)
                .unwrap_or_default(),
            _ => RoadsideFence::None,
        }
    }

    /// Its name, as the enum's item.
    pub fn name(self) -> &'static str {
        match self {
            RoadsideFence::None => "None",
            RoadsideFence::WovenWire => "WovenWire",
            RoadsideFence::ChainLink => "ChainLink",
            RoadsideFence::Ranch => "Ranch",
            RoadsideFence::SplitRail => "SplitRail",
            RoadsideFence::NoiseWall => "NoiseWall",
        }
    }

    /// The floor plan fence style it's built as.
    pub fn style(self) -> Option<FenceStyle> {
        Some(match self {
            RoadsideFence::None => return None,
            RoadsideFence::WovenWire => FenceStyle::WovenWire,
            RoadsideFence::ChainLink => FenceStyle::ChainLink,
            RoadsideFence::Ranch => FenceStyle::Ranch,
            RoadsideFence::SplitRail => FenceStyle::SplitRail,
            RoadsideFence::NoiseWall => FenceStyle::NoiseWall,
        })
    }
}

/// Units from `path`'s line to its fence on `side` (0 right, 1 left):
/// `props`' offset past the outermost of the road's own pieces and what
/// stands beside it.
fn fence_out(path: &PathSettings, props: &PropSettings, side: usize) -> f64 {
    let road = f64::from(path.span()).max(super::reach(path, props, side));
    road + props.fence_offset
}

/// A road's fence in `style`: following the ground, built lighter
/// than a yard's for its length ([`FenceLook::light`]).
fn look(style: FenceStyle) -> FenceLook {
    FenceLook {
        slope: FenceSlope::Follow,
        light: true,
        ..FenceLook::new(style)
    }
}

/// Whether the fence `props` stand along a road is wood painted over (a
/// Ranch fence, the Roads panel's Board: [`FenceLook::painted_wood`]),
/// so its paint peels to wood.
pub(crate) fn painted_wood(props: &PropSettings) -> bool {
    props
        .fence
        .style()
        .is_some_and(|style| look(style).painted_wood())
}

/// The blocks of the fences `props` stand along `path`'s road (its
/// `line`, a ring if `ring`), less what `cuts` leaves out, on `ground`
/// (world X, Z to its height, `None` off the terrain: there, the road's
/// own height).
pub(crate) fn blocks(
    path: &PathSettings,
    props: &PropSettings,
    line: &[DVec3],
    ring: bool,
    cuts: &Cuts,
    ground: &dyn Fn(DVec2) -> Option<f64>,
) -> Vec<Block> {
    let Some(style) = props.fence.style() else {
        return Vec::new();
    };
    if line.len() < 2 {
        return Vec::new();
    }
    let closed = ring && cuts.is_empty();
    let (open, length) = opened(line, ring);
    let look = look(style);
    let mut out = Vec::new();
    let mut bays = 0;
    for side in 0..2 {
        if !super::on_side(props.fence_sides, side) {
            continue;
        }
        let away = fence_out(path, props, side);
        let sign = if side == 1 { -1.0 } else { 1.0 };
        // Back from a junction's cut by as far again as it stands out,
        // clear of the side road's corners.
        let gone: Vec<(f64, f64)> = side_cuts(cuts, side)
            .into_iter()
            .map(|(a, b)| (a - away, b + away))
            .collect();
        let stretches = if closed {
            vec![(0.0, length)]
        } else {
            kept(length, &[&gone])
        };
        for (from, to) in stretches {
            if to - from < look.style.bay() as f64 * 1.5 {
                continue;
            }
            // The line out at the fence, read every STEP along the road,
            // leaving out what doubles back inside a tight bend.
            let steps = ((to - from) / STEP).ceil().max(1.0) as usize;
            let mut points: Vec<(DVec2, f64)> = Vec::new();
            for i in 0..=steps {
                let at = from + (to - from) * i as f64 / steps as f64;
                let (p, way) = point_at(&open, at);
                let q = p + right_of(way) * (away * sign);
                let flat = DVec2::new(q.x, q.z);
                if let Some(&(last, _)) = points.last() {
                    let ahead = DVec2::new(way.x, way.z);
                    if (flat - last).dot(ahead) <= 1e-6 {
                        continue;
                    }
                }
                points.push((flat, p.y));
            }
            let posts = spaced(&points, look.style.bay() as f64 * 0.999);
            if posts.len() < 2 {
                continue;
            }
            bays += posts.len() - 1;
            if bays > MOST_BAYS {
                return out;
            }
            // Off the terrain, the road's height under the post (the
            // nearest point read along it).
            let heights: Vec<(Vec2, f32)> = points
                .iter()
                .map(|&(p, y)| (Vec2::new(p.x as f32, p.y as f32), y as f32))
                .collect();
            let ground_at = |p: Vec2| -> f32 {
                ground(DVec2::new(p.x as f64, p.y as f64))
                    .map(|y| y as f32)
                    .unwrap_or_else(|| nearest_height(&heights, p))
            };
            let look = FenceLook {
                // Its good side away from the road: the right of its
                // path on the right side, the left on the left.
                flip: side == 1,
                ..look.clone()
            };
            let path: Vec<Vec2> = posts
                .iter()
                .map(|p| Vec2::new(p.x as f32, p.y as f32))
                .collect();
            out.extend(fence_along(&path, &ground_at, &look, &[]));
        }
    }
    out
}

/// Points along `points` (a line's flat points, each with its height)
/// `spacing` apart in a straight line from each to the next (the fence's
/// posts: each bay straight between them), its first and last
/// included.
fn spaced(points: &[(DVec2, f64)], spacing: f64) -> Vec<DVec2> {
    let mut out = Vec::new();
    let Some(&(first, _)) = points.first() else {
        return out;
    };
    out.push(first);
    let mut last = first;
    for &(p, _) in &points[1..] {
        // Where the line crosses the circle `spacing` round the last
        // post, stepping on until it's past.
        while last.distance(p) >= spacing {
            let toward = (p - last).normalize_or_zero();
            last += toward * spacing;
            out.push(last);
        }
    }
    let end = points[points.len() - 1].0;
    // The last bay: to the end, or the last post moved there if the bay
    // would be short.
    if end.distance(last) > spacing * 0.35 {
        out.push(end);
    } else if out.len() > 1 {
        *out.last_mut().unwrap() = end;
    }
    out
}

/// The height of the point in `heights` nearest `p`.
fn nearest_height(heights: &[(Vec2, f32)], p: Vec2) -> f32 {
    heights
        .iter()
        .min_by(|a, b| a.0.distance_squared(p).total_cmp(&b.0.distance_squared(p)))
        .map_or(0.0, |&(_, y)| y)
}
