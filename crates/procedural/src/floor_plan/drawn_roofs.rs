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
/// with repeated points and straight-through corners left out. Empty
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
    // Straight through: a corner on the line between its neighbours.
    let mut i = 0;
    while points.len() > DRAWN_FEWEST && i < points.len() {
        let n = points.len();
        let (a, b, c) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
        let (d1, d2) = ((b - a).normalize_or_zero(), (c - b).normalize_or_zero());
        if d1.perp_dot(d2).abs() < 1e-4 && d1.dot(d2) > 0.0 {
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

/// Where `roof`'s handles stand in the Scene view (the editor's
/// `roof_handles.rs`): the outlines it covers, the height its eaves' foot
/// stands at over the plan's ground, and its highest point on the plan
/// (none for a flat roof).
pub struct Reach {
    pub outlines: Vec<Vec<Vec2>>,
    pub base: f32,
    pub peak: Option<Vec3>,
}

/// `roof`'s [`Reach`] in `plan`.
pub fn roof_reach(plan: &Plan, roof: &Roof) -> Reach {
    let outlines = Layout::of(plan).roof_outlines(plan, roof);
    let base = roof_base(plan, &outlines, roof);
    let peak = (roof.shape != RoofShape::Flat)
        .then(|| {
            roof_faces(plan, &outlines, roof)
                .iter()
                .flat_map(|face| face.corners)
                .max_by(|a, b| a.y.total_cmp(&b.y))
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
        gutter_layout: roof_edges::GutterLayout::Automatic,
        outline: Vec::new(),
        ridge_turned: false,
    });
    // From or to a mansard, its default pitch swaps.
    let pitch = match (
        first.shape == RoofShape::Mansard,
        shape == RoofShape::Mansard,
    ) {
        (false, true) if (first.pitch - pitch(30.0)).abs() < 1e-4 => pitch(MANSARD_PITCH),
        (true, false) if (first.pitch - pitch(MANSARD_PITCH)).abs() < 1e-4 => pitch(30.0),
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
