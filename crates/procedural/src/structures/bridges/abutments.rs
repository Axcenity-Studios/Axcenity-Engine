//! A girder bridge's abutment built as a highway one is (Paul's road
//! reference, kit 2): a mechanically stabilised earth (MSE) wall of
//! precast concrete panels holding the ramp's fill, a cast concrete
//! coping along its top, and on it the bridge seat the girders' bearings
//! stand on, with a backwall behind the girders' ends up to the deck.
//!
//! Sizes are given in metres and turned into units ([`M`] units a metre).
//! Distances along the road are measured from where the span leaves the
//! fill, towards the span.

use axcenity_core::{Color3, Material};
use glam::DVec2;

use super::super::shapes::{Frame, loft};
use super::super::{ground_beside, piece, put};
use super::{ABUTMENT_BACK, PIER_CONCRETE, along};
use crate::rng::Rng;
use crate::roads::Piece;

/// Units a metre (a unit is 0.35 m).
const M: f64 = 1.0 / 0.35;

/// A precast facing panel: its side (they're square), thickness and the
/// joint between neighbours. Each row is set half a panel along from the
/// one under it, as they're stacked.
const PANEL: f64 = 1.5 * M;
const PANEL_THICK: f64 = 0.14 * M;
const PANEL_JOINT: f64 = 0.02 * M;
/// The coping along the wall's top: its depth down the face and how far
/// it stands out past the panels.
const COPING_DEEP: f64 = 0.45 * M;
const COPING_OUT: f64 = 0.1 * M;
/// Where the backwall's face stands (just behind the girders' ends, which
/// stop 0.3 units into the span) and the bridge seat's front (past the
/// bearings and their seats).
const BACKWALL_FACE: f64 = 0.3 - 0.05 * M;
const SEAT_FRONT: f64 = 0.9 * M;
/// Units into the span the wall's panels reach.
pub(super) const REACH: f64 = SEAT_FRONT + PANEL_THICK;

/// How far each panel's front edges are cut back, so its joints read
/// recessed.
const PANEL_CHAMFER: f64 = 0.015 * M;
/// The panels' concrete if their photographed look is missing.
const PANEL_CONCRETE: Color3 = Color3::new(0.62, 0.61, 0.58);
/// The panels are cast in batches, each a shade apart: their pieces, and
/// the material files they're drawn with (the bridge's concrete, and it a
/// little darker and darker still), picked by a hash of each panel's
/// place.
const PANEL_BATCHES: [(&str, &str); 3] = [
    ("AbutmentPanels", super::BRIDGE_CONCRETE_MATERIAL),
    ("AbutmentPanelsGrey", BRIDGE_PANEL_GREY_MATERIAL),
    ("AbutmentPanelsDark", BRIDGE_PANEL_DARK_MATERIAL),
];
/// The bridge's concrete a shade darker, and two shades, for its panels.
pub const BRIDGE_PANEL_GREY_MATERIAL: &str = "assets/materials/BridgePanelGrey.material.json";
pub const BRIDGE_PANEL_DARK_MATERIAL: &str = "assets/materials/BridgePanelDark.material.json";

/// The abutment at one end of `span` whose cross-section (across the road
/// from its line, X right, Y up) is `section`, a convex outline from the
/// deck's top down past the ground, and whose bridge seat's top is
/// `seat` (above the line). `end` is the frame where the span leaves the
/// fill, `towards` +1 if the span is ahead of it along the road, -1 if
/// behind.
pub(super) fn mse(
    end: &Frame,
    towards: f64,
    section: &[DVec2],
    seat: f64,
    ground: &impl Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) {
    // The frames from `a` to `b` units towards the span, in order along
    // the road.
    let between = |a: f64, b: f64| {
        let (a, b) = (end.moved(towards * a), end.moved(towards * b));
        if towards > 0.0 { [a, b] } else { [b, a] }
    };
    let concrete = |body| piece("BridgeAbutments", body, Material::Concrete, PIER_CONCRETE);
    // The backwall and wing walls, up to the deck, from the fill back.
    let frames = between(-ABUTMENT_BACK, BACKWALL_FACE);
    put(out, concrete(loft(&frames, &along(&frames, section), 0.0)));
    // The wall in front of it, up to the bridge seat.
    let front = clip_below(section, seat);
    if front.len() < 3 {
        return;
    }
    let frames = between(BACKWALL_FACE, SEAT_FRONT);
    put(out, concrete(loft(&frames, &along(&frames, &front), 0.0)));
    // The coping, along every edge of the wall's face that has open air
    // over it (its flat top and the wing walls' slopes).
    let frames = between(SEAT_FRONT - 0.05, SEAT_FRONT + PANEL_THICK + COPING_OUT);
    for (p, q) in top_edges(&front) {
        let down = DVec2::new(0.0, COPING_DEEP);
        let band = vec![p - down, q - down, q, p];
        put(out, concrete(loft(&frames, &along(&frames, &band), 0.0)));
    }
    // The panels, over the face under the coping and above the ground.
    let face = end.moved(towards * SEAT_FRONT);
    let under: Vec<DVec2> = front
        .iter()
        .map(|&p| p - DVec2::new(0.0, COPING_DEEP))
        .collect();
    let (left, right) = under
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, r), p| (l.min(p.x), r.max(p.x)));
    let (low, high) = under
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
    let front = SEAT_FRONT + PANEL_THICK;
    let mut frames = between(SEAT_FRONT, front - PANEL_CHAMFER).to_vec();
    frames.insert(
        if towards > 0.0 { 2 } else { 0 },
        end.moved(towards * front),
    );
    let half_joint = PANEL_JOINT / 2.0;
    let mut row = 0;
    let mut y = low;
    while y < high {
        let mut x = left - PANEL + if row % 2 == 1 { PANEL / 2.0 } else { 0.0 };
        let mut column = 0u64;
        while x < right {
            column += 1;
            let square = [
                DVec2::new(x + half_joint, y + half_joint),
                DVec2::new(x + PANEL - half_joint, y + half_joint),
                DVec2::new(x + PANEL - half_joint, y + PANEL - half_joint),
                DVec2::new(x + half_joint, y + PANEL - half_joint),
            ];
            let panel = clip(&square, &under);
            let shows = panel.len() >= 3
                && area(&panel) > 0.05
                && ground_beside(ground, &face, x + PANEL / 2.0, 0.0).is_none_or(|g| {
                    let top = panel.iter().map(|p| p.y).fold(f64::MIN, f64::max);
                    face.at.y + top > g
                });
            if shows {
                let cut = inset(&panel, PANEL_CHAMFER).unwrap_or_else(|| panel.clone());
                let mut sections = vec![panel.clone(), panel, cut];
                if towards < 0.0 {
                    sections.reverse();
                }
                let mut body = loft(&frames, &sections, 0.0);
                // Each panel its own part of the photo, and its batch's
                // shade.
                let place = (row as u64) << 32 | column;
                let mut rng = Rng::new(if towards > 0.0 { 11 } else { 12 }, place);
                let shift = [rng.unit(), rng.unit()];
                for uv in &mut body.uvs {
                    uv[0] += shift[0];
                    uv[1] += shift[1];
                }
                let (name, look) = PANEL_BATCHES[rng.below(PANEL_BATCHES.len())];
                let mut panel = piece(name, body, Material::Concrete, PANEL_CONCRETE);
                panel.variant = look.to_owned();
                put(out, panel);
            }
            x += PANEL;
        }
        y += PANEL;
        row += 1;
    }
}

/// `polygon` (convex) with every edge moved `by` inwards, if it's still
/// there.
fn inset(polygon: &[DVec2], by: f64) -> Option<Vec<DVec2>> {
    let n = polygon.len();
    let turn = signed_area(polygon).signum();
    // Each edge's line moved in: a point on it and its way.
    let lines: Vec<(DVec2, DVec2)> = (0..n)
        .map(|k| {
            let (a, b) = (polygon[k], polygon[(k + 1) % n]);
            let way = (b - a).normalize_or_zero();
            let inward = DVec2::new(-way.y, way.x) * turn;
            (a + inward * by, way)
        })
        .collect();
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let (p, u) = lines[(k + n - 1) % n];
        let (q, v) = lines[k];
        let cross = u.perp_dot(v);
        if cross.abs() < 1e-9 {
            out.push(q);
            continue;
        }
        let t = (q - p).perp_dot(v) / cross;
        out.push(p + u * t);
    }
    // Every edge still runs the way it did (an inset too deep turns them
    // round).
    let kept = (0..n).all(|k| {
        let was = polygon[(k + 1) % n] - polygon[k];
        let now = out[(k + 1) % n] - out[k];
        was.dot(now) > 0.0
    });
    kept.then_some(out)
}

/// `polygon`'s signed area: positive counter-clockwise (X right, Y up).
fn area(polygon: &[DVec2]) -> f64 {
    let n = polygon.len();
    (0..n)
        .map(|k| polygon[k].perp_dot(polygon[(k + 1) % n]))
        .sum::<f64>()
        .abs()
        / 2.0
}

fn signed_area(polygon: &[DVec2]) -> f64 {
    let n = polygon.len();
    (0..n)
        .map(|k| polygon[k].perp_dot(polygon[(k + 1) % n]))
        .sum::<f64>()
        / 2.0
}

/// The part of `polygon` (convex) at or below `y`.
fn clip_below(polygon: &[DVec2], y: f64) -> Vec<DVec2> {
    clip_half(polygon, |p| y - p.y)
}

/// The part of `polygon` where `inside` is not negative (Sutherland and
/// Hodgman, one edge).
fn clip_half(polygon: &[DVec2], inside: impl Fn(DVec2) -> f64) -> Vec<DVec2> {
    let n = polygon.len();
    let mut out = Vec::new();
    for k in 0..n {
        let (a, b) = (polygon[k], polygon[(k + 1) % n]);
        let (da, db) = (inside(a), inside(b));
        if da >= 0.0 {
            out.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            out.push(a + (b - a) * (da / (da - db)));
        }
    }
    out.dedup_by(|a, b| a.distance(*b) < 1e-9);
    if out.len() > 1 && out[0].distance(out[out.len() - 1]) < 1e-9 {
        out.pop();
    }
    out
}

/// `polygon` clipped to the convex `by`.
fn clip(polygon: &[DVec2], by: &[DVec2]) -> Vec<DVec2> {
    let turn = signed_area(by).signum();
    let n = by.len();
    let mut out = polygon.to_vec();
    for k in 0..n {
        if out.len() < 3 {
            break;
        }
        let (a, b) = (by[k], by[(k + 1) % n]);
        out = clip_half(&out, |p| turn * (b - a).perp_dot(p - a));
    }
    out
}

/// The edges of `polygon` (convex) with open air over them: its outward
/// side faces up.
fn top_edges(polygon: &[DVec2]) -> Vec<(DVec2, DVec2)> {
    let turn = signed_area(polygon).signum();
    let n = polygon.len();
    (0..n)
        .map(|k| (polygon[k], polygon[(k + 1) % n]))
        .filter(|(a, b)| {
            let d = *b - *a;
            // Outward is to the right of the way round for a
            // counter-clockwise outline.
            let outward = DVec2::new(d.y, -d.x) * turn;
            d.length() > 1e-6 && outward.normalize().y > 0.3
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipping_keeps_what_is_inside() {
        let square = [
            DVec2::new(0.0, 0.0),
            DVec2::new(2.0, 0.0),
            DVec2::new(2.0, 2.0),
            DVec2::new(0.0, 2.0),
        ];
        assert!((area(&clip_below(&square, 1.0)) - 2.0).abs() < 1e-9);
        let triangle = [
            DVec2::new(0.0, 0.0),
            DVec2::new(2.0, 0.0),
            DVec2::new(0.0, 2.0),
        ];
        let both = clip(&square, &triangle);
        assert!((area(&both) - 2.0).abs() < 1e-9, "{both:?}");
        // Clockwise works too.
        let clockwise: Vec<DVec2> = triangle.iter().rev().copied().collect();
        assert!((area(&clip(&square, &clockwise)) - 2.0).abs() < 1e-9);
        // A wall with sloped wings: its top and both slopes face up.
        let wall = [
            DVec2::new(-1.0, 4.0),
            DVec2::new(1.0, 4.0),
            DVec2::new(5.0, 2.0),
            DVec2::new(5.0, -1.0),
            DVec2::new(-5.0, -1.0),
            DVec2::new(-5.0, 2.0),
        ];
        assert_eq!(top_edges(&wall).len(), 3);
        let cut = inset(&square, 0.25).unwrap();
        assert!((area(&cut) - 1.5 * 1.5).abs() < 1e-9, "{cut:?}");
        assert!(inset(&square, 1.5).is_none());
    }
}
