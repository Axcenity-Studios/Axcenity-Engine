//! Roofs drawn by hand (PlanRoof `Outline`, the editor's Roof tool): a
//! roof over an outline of its own, any shape, on the walls or off them
//! (a porch on posts, a wing past the house), in place of the outline of
//! the walls or of its rooms (`Layout::roof_outlines`). Written down, the
//! outline is plan points `x z` split by commas, along the walls' middles
//! where it stands on walls, as the walls' own outline is; its eaves
//! reach past it by the roof's Overhang.

use axcenity_core::InstanceId;
use glam::{Vec2, Vec3};

use super::roofs::{Roof, RoofShape, UnderEaves, roof_base};
use super::{
    Color3, Layout, Material, Plan, RoofLine, roof_edges, roof_faces, roof_lines, roofing,
};

/// The fewest corners a drawn roof has.
pub const DRAWN_FEWEST: usize = 3;
/// The most.
pub const DRAWN_MOST: usize = 64;

/// A drawn roof's outline from its `Outline` text: plan points `x z`,
/// split by commas, turned anticlockwise (as the plan's outlines are),
/// with repeated points and corners it doubles back at left out (a corner
/// on a straight side stays). Empty
/// when it's empty, or has fewer than three corners or a number that
/// doesn't read, or crosses itself.
pub fn drawn_outline(text: &str) -> Vec<Vec2> {
    let mut points = Vec::new();
    for item in text.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let numbers: Vec<f32> = item
            .split_whitespace()
            .map(str::parse)
            .collect::<Result<_, _>>()
            .unwrap_or_default();
        let [x, z] = numbers[..] else {
            return Vec::new();
        };
        if !x.is_finite() || !z.is_finite() {
            return Vec::new();
        }
        let p = Vec2::new(x, z);
        if points
            .last()
            .is_none_or(|&last: &Vec2| last.distance(p) > 0.01)
        {
            points.push(p);
        }
    }
    while points.len() > 1 && points[0].distance(points[points.len() - 1]) <= 0.01 {
        points.pop();
    }
    // Doubling back: a corner the outline turns straight back at. (One
    // on the line between its neighbours stays, to be dragged: the roof
    // is built over the outline straightened.)
    let mut i = 0;
    while points.len() > DRAWN_FEWEST && i < points.len() {
        let n = points.len();
        let (a, b, c) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
        let (d1, d2) = ((b - a).normalize_or_zero(), (c - b).normalize_or_zero());
        if d1.perp_dot(d2).abs() < 1e-4 && d1.dot(d2) < 0.0 {
            points.remove(i);
        } else {
            i += 1;
        }
    }
    if points.len() < DRAWN_FEWEST || points.len() > DRAWN_MOST || crosses_itself(&points) {
        return Vec::new();
    }
    if crate::building::area(&points) < 0.0 {
        points.reverse();
    }
    if crate::building::area(&points) < 0.01 {
        return Vec::new();
    }
    points
}

/// A mansard's Pitch is its nearly flat top: a new one's is this, not
/// the 30° of the others.
pub const MANSARD_PITCH: f32 = 15.0;

/// What the Roof tool shows while a roof of `shape` is drawn over
/// `outline` in `plan`: how high its eaves' foot stands, and its ridges,
/// hips, valleys and rakes, as a new roof there would be built (with the
/// plan's first roof's settings, as the tool gives it). None while the
/// outline isn't one yet.
pub fn drawn_preview(
    plan: &Plan,
    id: InstanceId,
    shape: RoofShape,
    outline: &[Vec2],
) -> Option<(f32, Vec<RoofLine>)> {
    let outline = drawn_outline(&outline_text(outline));
    if outline.is_empty() {
        return None;
    }
    let roof = Roof {
        shape,
        outline: outline.clone(),
        ..new_roof(plan, id, shape)
    };
    let outlines = [outline];
    Some((
        roof_base(plan, &outlines, &roof),
        roof_lines(plan, &outlines, &roof),
    ))
}

/// The gable ends chosen by hand from a roof's `GableEnds` text: plan
/// points `x z` split by commas, one on each end edge; `Some(empty)` for
/// "none" (every edge sloping); None for "" or a list that doesn't read
/// (the short ends, worked out).
pub fn gable_points(text: &str) -> Option<Vec<Vec2>> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let mut points = Vec::new();
    for item in text.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let numbers: Vec<f32> = item
            .split_whitespace()
            .map(str::parse)
            .collect::<Result<_, _>>()
            .ok()?;
        let [x, z] = numbers[..] else {
            return None;
        };
        (x.is_finite() && z.is_finite()).then_some(())?;
        points.push(Vec2::new(x, z));
    }
    (!points.is_empty()).then_some(points)
}

/// `points` written down as a roof's `GableEnds` ("none" for none).
pub fn gable_points_text(points: &[Vec2]) -> String {
    if points.is_empty() {
        "none".to_owned()
    } else {
        outline_text(points)
    }
}

/// How near an edge a chosen gable end's point must be, in units.
const ON_EDGE: f32 = 0.05;

/// Whether edge `i` of the anticlockwise `outline` can be a gable end:
/// both its corners stick out.
pub fn can_be_end(outline: &[Vec2], i: usize) -> bool {
    let n = outline.len();
    let edge = |i: usize| outline[(i + 1) % n] - outline[i % n];
    let convex = |i: usize| edge((i + n - 1) % n).perp_dot(edge(i)) > 0.0;
    n >= 3 && convex(i) && convex((i + 1) % n)
}

/// Which edges of `outline` are gable ends by the chosen `points`: an
/// edge with one on it (within a few hundredths), that can be one
/// ([`can_be_end`]) and whose neighbours aren't already (two side by side
/// would leave a corner with no slope).
pub(super) fn chosen_ends(outline: &[Vec2], points: &[Vec2]) -> Vec<bool> {
    let n = outline.len();
    let mut ends = vec![false; n];
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let on = points.iter().any(|&p| {
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
            p.distance(a + ab * t) <= ON_EDGE
        });
        let neighbour = ends[(i + n - 1) % n] || (i == n - 1 && ends[0]);
        ends[i] = on && can_be_end(outline, i) && !neighbour;
    }
    ends
}

/// The outlines `roof` covers, straightened as its slopes are built on
/// them, each with which of its edges are gable ends: for the Scene
/// view's slope or gable handles.
pub fn roof_ends(plan: &Plan, roof: &Roof) -> Vec<(Vec<Vec2>, Vec<bool>)> {
    Layout::of(plan)
        .roof_outlines(plan, roof)
        .iter()
        .map(|outline| {
            let outline = super::roofs::straightened(outline);
            let ends = super::roof_shapes::gable_edges(roof, &outline);
            (outline, ends)
        })
        .collect()
}

/// Where `roof`'s handles stand in the Scene view (the editor's
/// `roof_handles.rs`): the outlines it covers, the height its eaves' foot
/// stands at over the plan's ground, and its highest point on the plan
/// (the middle of its ridge; none for a flat roof).
pub struct Reach {
    pub outlines: Vec<Vec<Vec2>>,
    pub base: f32,
    pub peak: Option<Vec3>,
}

/// `roof`'s [`Reach`] in `plan`.
pub fn roof_reach(plan: &Plan, roof: &Roof) -> Reach {
    let outlines = Layout::of(plan).roof_outlines(plan, roof);
    let base = roof_base(plan, &outlines, roof);
    // The middle of its highest points: a ridge's middle, not one end.
    let peak = (roof.shape != RoofShape::Flat)
        .then(|| {
            let corners: Vec<Vec3> = roof_faces(plan, &outlines, roof)
                .iter()
                .flat_map(|face| face.corners)
                .collect();
            let top = corners.iter().map(|c| c.y).fold(f32::MIN, f32::max);
            let highest: Vec<Vec3> = corners.into_iter().filter(|c| c.y > top - 0.01).collect();
            let (low, high) = highest.iter().fold(
                (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                |(low, high), &c| (low.min(c), high.max(c)),
            );
            (!highest.is_empty()).then(|| (low + high) / 2.0)
        })
        .flatten();
    Reach {
        outlines,
        base,
        peak,
    }
}

/// A new drawn roof of `shape` in `plan`: the plan's first roof's
/// settings (its pitch, overhang, covering and colours, so the house's
/// roofs match), else a new PlanRoof's; standing on the walls under it
/// (no Base) at its own pitch (no Height), its gutters laid out for it.
fn new_roof(plan: &Plan, id: InstanceId, shape: RoofShape) -> Roof {
    let pitch = |degrees: f32| degrees.to_radians();
    let first = plan.roofs.first().cloned().unwrap_or(Roof {
        id,
        shape,
        pitch: pitch(30.0),
        height: 0.0,
        lower_pitch: 0.0,
        break_height: 0.0,
        parapet: 1.5,
        overhang: 1.0,
        thickness: 0.5,
        material: Material::Slate,
        variant: None,
        color: Color3::new(0.32, 0.3, 0.32),
        base: 0.0,
        fascia: true,
        gutters: true,
        splash_blocks: true,
        under_eaves: UnderEaves::of(None),
        ridge_caps: true,
        flashing: true,
        brackets: None,
        gable_accent: None,
        covering: roofing::Covering::of(None),
        belly_band: true,
        trim: Default::default(),
        gutter_layout: roof_edges::GutterLayout::Automatic,
        downspouts: Default::default(),
        outline: Vec::new(),
        gable_points: None,
        against: Vec::new(),
    });
    // From or to a mansard, its default pitch swaps.
    let pitch = match (
        first.shape == RoofShape::Mansard,
        shape == RoofShape::Mansard,
    ) {
        // 30° is the class's, 36.87° (9 in 12) the editor's for a new roof.
        (false, true)
            if [30.0, 36.87]
                .iter()
                .any(|&p| (first.pitch - pitch(p)).abs() < 1e-4) =>
        {
            pitch(MANSARD_PITCH)
        }
        (true, false) if (first.pitch - pitch(MANSARD_PITCH)).abs() < 1e-4 => pitch(36.87),
        _ => first.pitch,
    };
    Roof {
        id,
        shape,
        pitch,
        height: 0.0,
        lower_pitch: 0.0,
        break_height: 0.0,
        base: 0.0,
        gutter_layout: roof_edges::GutterLayout::Automatic,
        ..first
    }
}

/// `points` written down as a drawn roof's `Outline`.
pub fn outline_text(points: &[Vec2]) -> String {
    let number = |v: f32| {
        let rounded = (v * 1000.0).round() / 1000.0;
        // No "-0".
        format!("{}", if rounded == 0.0 { 0.0 } else { rounded })
    };
    points
        .iter()
        .map(|p| format!("{} {}", number(p.x), number(p.y)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Whether two edges of the closed outline `points` (not neighbours)
/// cross or touch.
fn crosses_itself(points: &[Vec2]) -> bool {
    let n = points.len();
    let cross = |o: Vec2, a: Vec2, b: Vec2| (a - o).perp_dot(b - o);
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        for j in i + 1..n {
            if j == i || (j + 1) % n == i || (i + 1) % n == j {
                continue;
            }
            let (c, d) = (points[j], points[(j + 1) % n]);
            let (d1, d2) = (cross(c, d, a), cross(c, d, b));
            let (d3, d4) = (cross(a, b, c), cross(a, b, d));
            if d1 * d2 <= 0.0 && d3 * d4 <= 0.0 {
                return true;
            }
        }
    }
    false
}
