//! The Sketch panel's pictures, in the Build tab's look: what each drawing
//! tool draws on the sketch plane (Line, Rectangle, Circle and Arc are the
//! ribbon's own), and the solid each Make button builds from the drawn
//! shape, with the accent on what's drawn or made.

use std::f32::consts::{PI, TAU};

use super::build::{dots, drawn, mark, on, p, painted, plane, plane_color};
use super::tools::Frame;
use super::*;

/// A button in the Sketch panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SketchPicture {
    /// The pointer over the plane.
    Select,
    Line,
    Rectangle,
    Circle,
    /// A six-sided shape on the plane.
    Polygon,
    /// A rounded slot.
    Slot,
    Arc,
    /// A round hole down into the plane.
    Hole,
    /// A moulding's profile at the end of its length.
    Moulding,
    /// Looking straight down at the plane.
    LookAt,
    /// The drawn shape kept, with a tick.
    Finish,
    /// The drawn shape dropped, with a cross.
    Cancel,
    /// A new plane with a pencil on it (the ribbon's New Sketch).
    NewSketch,
    /// Back into a sketch to change it.
    EditSketch,
    /// The shape pushed up into a solid (the ribbon's Pull).
    Extrude,
    /// The shape cut down into a part as a pocket.
    Cut,
    /// The shape carried along a curve.
    Sweep,
    /// The shape turned round an axis: a vase.
    Revolve,
    /// One shape blended into another above it.
    Loft,
    /// A moulding run all round a box's top face.
    AroundFace,
}

impl SketchPicture {
    #[cfg(test)]
    pub(crate) const ALL: [SketchPicture; 20] = [
        SketchPicture::Select,
        SketchPicture::Line,
        SketchPicture::Rectangle,
        SketchPicture::Circle,
        SketchPicture::Polygon,
        SketchPicture::Slot,
        SketchPicture::Arc,
        SketchPicture::Hole,
        SketchPicture::Moulding,
        SketchPicture::LookAt,
        SketchPicture::Finish,
        SketchPicture::Cancel,
        SketchPicture::NewSketch,
        SketchPicture::EditSketch,
        SketchPicture::Extrude,
        SketchPicture::Cut,
        SketchPicture::Sweep,
        SketchPicture::Revolve,
        SketchPicture::Loft,
        SketchPicture::AroundFace,
    ];
}

/// `which` button's picture, fitted into `rect`.
pub(crate) fn draw_sketch(painter: &Painter, rect: Rect, which: SketchPicture) {
    use SketchPicture as S;
    let look = look(painter);
    let frame = Frame::new(rect);
    let mut scene = metal_scene(&look);
    match which {
        S::Line => draw_build(painter, rect, BuildPicture::Line),
        S::Rectangle => draw_build(painter, rect, BuildPicture::Rectangle),
        S::Circle => draw_build(painter, rect, BuildPicture::Circle),
        S::Arc => draw_build(painter, rect, BuildPicture::Arc),
        S::NewSketch => draw_build(painter, rect, BuildPicture::NewSketch),
        S::Extrude => draw_build(painter, rect, BuildPicture::Pull),
        S::Select => {
            plane(&mut scene, &look);
            let corners = [on(-1.1, -0.8), on(0.5, -0.8), on(0.5, 0.6), on(-1.1, 0.6)];
            let mut ring = corners.to_vec();
            ring.push(corners[0]);
            scene.layer = 1.0;
            scene.line(ring, Stroke::new(1.3, look.line));
            let at = painted(scene, painter, frame.rect(0.0, 0.0, 1.0, 0.74));
            dots(painter, &at, &look, &[corners[1]]);
            super::tools::pointer(painter, &look, at(on(-0.3, -0.1)), frame.len(0.5));
        }
        S::Polygon => {
            plane(&mut scene, &look);
            let corners: Vec<Vec3> = (0..6)
                .map(|k| {
                    let t = TAU * k as f32 / 6.0 + PI / 6.0;
                    on(t.cos() * 1.15, t.sin() * 1.05)
                })
                .collect();
            let mut ring = corners.clone();
            ring.push(corners[0]);
            drawn(&mut scene, &look, ring);
            let at = painted(scene, painter, rect);
            dots(painter, &at, &look, &corners);
        }
        S::Slot => {
            plane(&mut scene, &look);
            let mut ring = arc(on(0.75, 0.0), 0.55, -PI / 2.0, PI / 2.0, 10);
            ring.extend(arc(on(-0.75, 0.0), 0.55, PI / 2.0, 1.5 * PI, 10));
            ring.push(ring[0]);
            drawn(&mut scene, &look, ring);
            let at = painted(scene, painter, rect);
            dots(painter, &at, &look, &[on(0.75, 0.0), on(-0.75, 0.0)]);
        }
        S::Hole => {
            // A thicker plate, a dark round hole in it and the accent's
            // rim round the hole, with a dashed line down its middle.
            tinted(
                &mut scene,
                &look,
                p(-1.6, -0.7, -1.3),
                p(1.6, 0.0, 1.3),
                plane_color(&look),
            );
            scene.layer = 1.0;
            let hole = arc(on(0.0, 0.0), 0.7, 0.0, TAU, 24);
            scene.mark(
                hole.clone(),
                p(0.0, -1.0, 0.0),
                crate::theme::mix(look.body, Color32::BLACK, 0.75),
            );
            scene.layer = 2.0;
            scene.line(hole, mark(&look, 1.5));
            for k in 0..3 {
                let y0 = 1.0 - k as f32 * 0.45;
                scene.line(
                    vec![p(0.0, y0, 0.0), p(0.0, y0 - 0.25, 0.0)],
                    Stroke::new(1.1, look.line),
                );
            }
            scene.paint(painter, rect);
        }
        S::Moulding => {
            // A length of crown moulding: its body in metal, its curved
            // profile drawn in the accent on its near end.
            let profile = moulding_profile();
            let near = 1.1;
            let far = -1.4;
            extruded(&mut scene, &profile, far, near, look.body);
            scene.layer = 1.0;
            let mut ring: Vec<Vec3> = profile.iter().map(|&(z, y)| p(near + 0.01, y, z)).collect();
            ring.push(ring[0]);
            scene.line(ring, mark(&look, 1.5));
            scene.paint(painter, rect);
        }
        S::LookAt => {
            // The plane, and the accent's arrow coming straight down onto
            // the middle of it.
            plane(&mut scene, &look);
            scene.layer = 1.0;
            let ring = arc(on(0.0, 0.0), 0.5, 0.0, TAU, 20);
            scene.line(ring, Stroke::new(1.1, look.line));
            scene.layer = 2.0;
            scene.arrow(vec![p(0.0, 2.4, 0.0), p(0.0, 0.1, 0.0)], mark(&look, 1.8));
            scene.paint(painter, rect);
        }
        S::Finish | S::Cancel | S::EditSketch => {
            // The drawn shape on its plane, with a tick (kept), a cross
            // (thrown away) or the pencil (back in to change it).
            plane(&mut scene, &look);
            let ring = vec![
                on(-1.3, -0.4),
                on(-0.2, -1.1),
                on(1.0, -0.4),
                on(0.2, 0.9),
                on(-1.3, -0.4),
            ];
            if which == S::Cancel {
                let layer = scene.layer;
                scene.layer = layer + 1.0;
                for pair in ring.windows(2) {
                    dashes(&mut scene, pair[0], pair[1], Stroke::new(1.2, look.line));
                }
                scene.layer = layer;
            } else {
                drawn(&mut scene, &look, ring);
            }
            scene.paint(painter, frame.rect(0.0, 0.22, 0.84, 1.0));
            match which {
                S::Finish => {
                    let tick = [
                        frame.at(0.52, 0.2),
                        frame.at(0.68, 0.36),
                        frame.at(0.98, 0.02),
                    ];
                    bold_2d(painter, tick.to_vec(), look.accent, false);
                }
                S::Cancel => {
                    let c = frame.at(0.8, 0.2);
                    let d = frame.len(0.16);
                    for (a, b) in [(vec2(-d, -d), vec2(d, d)), (vec2(-d, d), vec2(d, -d))] {
                        bold_2d(painter, vec![c + a, c + b], look.line, false);
                    }
                }
                _ => {
                    let tip = frame.at(0.56, 0.5);
                    let back = frame.at(0.96, 0.02);
                    thin(painter, &[tip, back], look.line, 3.2, false);
                    thin(
                        painter,
                        &[tip, tip.lerp(back, 0.18)],
                        look.accent,
                        3.2,
                        false,
                    );
                }
            }
        }
        S::Cut => {
            // A part with a square pocket cut into its top, the accent's
            // arrow going down into it.
            metal(&mut scene, &look, p(-1.4, 0.0, -1.1), p(1.4, 1.0, 1.1));
            scene.layer = 1.0;
            let y = 1.01;
            let pocket = vec![
                p(-0.6, y, -0.5),
                p(0.6, y, -0.5),
                p(0.6, y, 0.5),
                p(-0.6, y, 0.5),
            ];
            scene.mark(
                pocket.clone(),
                p(0.0, 0.0, 0.0),
                crate::theme::mix(look.body, Color32::BLACK, 0.72),
            );
            // Its far walls, lit, so it reads as a pocket and not a patch.
            let depth = 0.45;
            scene.mark(
                vec![
                    p(-0.6, y, -0.5),
                    p(0.6, y, -0.5),
                    p(0.6, y - depth, -0.5),
                    p(-0.6, y - depth, -0.5),
                ],
                p(0.0, y, 0.0),
                crate::theme::mix(look.body, Color32::BLACK, 0.4),
            );
            scene.layer = 2.0;
            let mut ring = pocket;
            ring.push(ring[0]);
            scene.line(ring, mark(&look, 1.3));
            scene.arrow(vec![p(0.0, 2.3, 0.0), p(0.0, 0.7, 0.0)], mark(&look, 1.8));
            scene.paint(painter, rect);
        }
        S::Sweep => {
            // A rail swept along a bend, the accent's profile at its start
            // and the curve it follows drawn beside it.
            let radius = 1.6;
            let steps = 8;
            let start = 0.25;
            let end = PI - 0.25;
            let half = Vec3::new(0.0, 0.22, 0.22);
            let mut sections = Vec::new();
            for k in 0..=steps {
                let t = start + (end - start) * k as f32 / steps as f32;
                let centre = p(t.cos() * radius, 0.3, -t.sin() * radius + 0.8);
                let across = Vec3::new(t.cos(), 0.0, -t.sin());
                sections.push((centre, across));
            }
            for pair in sections.windows(2) {
                let (a, ua) = pair[0];
                let (b, ub) = pair[1];
                let corners = |c: Vec3, u: Vec3| {
                    [
                        c - u * half.z - Vec3::Y * half.y,
                        c + u * half.z - Vec3::Y * half.y,
                        c + u * half.z + Vec3::Y * half.y,
                        c - u * half.z + Vec3::Y * half.y,
                    ]
                };
                let (ca, cb) = (corners(a, ua), corners(b, ub));
                let inside = (a + b) / 2.0;
                for i in 0..4 {
                    let j = (i + 1) % 4;
                    scene.mark(vec![ca[i], ca[j], cb[j], cb[i]], inside, look.body);
                }
            }
            scene.layer = 1.0;
            let (c, u) = sections[0];
            let ring = vec![
                c - u * half.z - Vec3::Y * half.y,
                c + u * half.z - Vec3::Y * half.y,
                c + u * half.z + Vec3::Y * half.y,
                c - u * half.z + Vec3::Y * half.y,
                c - u * half.z - Vec3::Y * half.y,
            ];
            scene.face(ring[..4].to_vec(), sections[1].0, look.accent);
            scene.line(ring, look.edge);
            scene.paint(painter, rect);
        }
        S::Revolve => {
            // A vase turned from its profile, round the accent's dashed
            // axis, with an arrow round it.
            let profile = [
                (0.55, 0.0),
                (0.8, 0.3),
                (0.85, 0.7),
                (0.6, 1.2),
                (0.38, 1.55),
                (0.5, 1.9),
            ];
            lathe(&mut scene, &profile, look.body);
            scene.layer = 2.0;
            for k in 0..4 {
                let y0 = -0.3 + k as f32 * 0.7;
                scene.line(
                    vec![p(0.0, y0, 0.0), p(0.0, y0 + 0.35, 0.0)],
                    mark(&look, 1.3),
                );
            }
            let round = arc(p(0.0, 2.15, 0.0), 0.8, 0.6, 0.6 + TAU * 0.8, 20);
            scene.arrow(round, mark(&look, 1.4));
            scene.paint(painter, rect);
        }
        S::Loft => {
            // A square at the bottom blended into a smaller circle above:
            // both outlines in the accent.
            let n = 24;
            let square = |k: usize| -> Vec3 {
                let t = TAU * k as f32 / n as f32 + PI / 4.0;
                let (c, s) = (t.cos(), t.sin());
                let m = c.abs().max(s.abs());
                p(c / m, 0.0, s / m)
            };
            let circle = |k: usize| -> Vec3 {
                let t = TAU * k as f32 / n as f32 + PI / 4.0;
                p(t.cos() * 0.55, 1.8, t.sin() * 0.55)
            };
            let inside = p(0.0, 0.9, 0.0);
            for k in 0..n {
                let j = (k + 1) % n;
                scene.mark(
                    vec![square(k), square(j), circle(j), circle(k)],
                    inside,
                    look.body,
                );
            }
            scene.face((0..n).map(circle).collect(), inside, look.body);
            scene.layer = 1.0;
            let mut top: Vec<Vec3> = (0..n).map(circle).collect();
            top.push(top[0]);
            scene.line(top, mark(&look, 1.4));
            let mut bottom: Vec<Vec3> = (0..n).map(square).collect();
            bottom.push(bottom[0]);
            scene.line(bottom, mark(&look, 1.4));
            scene.paint(painter, rect);
        }
        S::AroundFace => {
            // A box with a moulding in the accent all round its top edge.
            metal(&mut scene, &look, p(-1.2, 0.0, -1.0), p(1.2, 1.2, 1.0));
            scene.layer = 1.0;
            let lip = crate::theme::mix(look.body, look.accent, 0.65);
            let (y0, y1) = (1.2, 1.55);
            let w = 0.25;
            for (low, high) in [
                (p(-1.2 - w, y0, 1.0 - w + w), p(1.2 + w, y1, 1.0 + w)),
                (p(1.2 - w + w, y0, -1.0 - w), p(1.2 + w, y1, 1.0 + w)),
                (p(-1.2 - w, y0, -1.0 - w), p(1.2 + w, y1, -1.0)),
                (p(-1.2 - w, y0, -1.0 - w), p(-1.2, y1, 1.0 + w)),
            ] {
                tinted(&mut scene, &look, low, high, lip);
            }
            scene.paint(painter, rect);
        }
    }
}

/// A crown moulding's profile, as (z, y) points going round once: a flat
/// back and bottom, a cove and a bead on its face.
fn moulding_profile() -> Vec<(f32, f32)> {
    let mut points = vec![(-0.8, 0.0), (-0.8, 1.4), (-0.5, 1.4)];
    // The cove curving out and down.
    for k in 1..=6 {
        let t = k as f32 / 6.0 * (PI / 2.0);
        points.push((-0.5 + 0.9 * t.sin(), 1.4 - 0.9 * (1.0 - t.cos())));
    }
    // A small bead below it, then back to the bottom.
    for k in 1..=5 {
        let t = -PI / 2.0 + k as f32 / 5.0 * PI;
        points.push((0.4 + 0.18 * t.cos(), 0.32 + 0.18 * t.sin()));
    }
    points.push((0.4, 0.0));
    points
}

/// The profile `profile` ((z, y) points) run along x from `from` to `to`:
/// its sides, and both ends cut as convex pieces.
fn extruded(scene: &mut Scene, profile: &[(f32, f32)], from: f32, to: f32, color: Color32) {
    let n = profile.len();
    let middle = {
        let (z, y) = profile
            .iter()
            .fold((0.0, 0.0), |(az, ay), &(z, y)| (az + z, ay + y));
        (z / n as f32, y / n as f32)
    };
    for i in 0..n {
        let (z0, y0) = profile[i];
        let (z1, y1) = profile[(i + 1) % n];
        scene.mark(
            vec![
                p(from, y0, z0),
                p(to, y0, z0),
                p(to, y1, z1),
                p(from, y1, z1),
            ],
            p((from + to) / 2.0, middle.1, middle.0),
            color,
        );
    }
    // The near end as a fan of triangles round its middle (the profile
    // isn't convex).
    let centre = p(to, middle.1, middle.0);
    for i in 0..n {
        let (z0, y0) = profile[i];
        let (z1, y1) = profile[(i + 1) % n];
        scene.mark(
            vec![centre, p(to, y0, z0), p(to, y1, z1)],
            centre - Vec3::X,
            color,
        );
    }
}

/// A solid turned round the up axis from `profile` ((radius, height)
/// points, bottom up), in 20 facets, with its top closed.
fn lathe(scene: &mut Scene, profile: &[(f32, f32)], color: Color32) {
    let segments = 20;
    let at = |r: f32, y: f32, k: usize| {
        let t = TAU * k as f32 / segments as f32;
        p(t.cos() * r, y, t.sin() * r)
    };
    for pair in profile.windows(2) {
        let ((r0, y0), (r1, y1)) = (pair[0], pair[1]);
        let inside = p(0.0, (y0 + y1) / 2.0, 0.0);
        for k in 0..segments {
            scene.mark(
                vec![
                    at(r0, y0, k),
                    at(r0, y0, k + 1),
                    at(r1, y1, k + 1),
                    at(r1, y1, k),
                ],
                inside,
                color,
            );
        }
    }
    let (r, y) = profile[profile.len() - 1];
    let mouth: Vec<Vec3> = (0..segments).map(|k| at(r, y, k)).collect();
    scene.face(
        mouth,
        p(0.0, y - 1.0, 0.0),
        crate::theme::mix(color, Color32::BLACK, 0.6),
    );
}
