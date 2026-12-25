//! The Build tab's pictures, in the polished metal look: what each sketch
//! tool draws on a sketch plane, what each Combine action does to two
//! parts, the Part Tools acting on a part, the measuring tools, joints, and
//! where models come from. The accent marks what the tool makes or changes.

use super::tools::{Frame, cube};
use super::*;
use crate::gizmo::Tool;

/// Which button a picture is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BuildPicture {
    NewSketch,
    Pull,
    Line,
    Rectangle,
    Circle,
    Arc,
    Offset,
    Flip,
    Guides,
    Union,
    Negate,
    Intersect,
    Separate,
    GroupAsMesh,
    UngroupMesh,
    ToTerrain,
    ConformToTerrain,
    BlendIntoTerrain,
    MaterialEditor,
    PhysicsDrop,
    PaintSurfaces,
    Measure,
    Pin,
    Phases,
    KeepDimensions,
    ReviewPanel,
    Section,
    Overlaps,
    Weld,
    Constraint,
    Attachment,
    Gear,
    Import,
    ModelStudio,
    Depot,
}

impl BuildPicture {
    /// Every Build tab picture, for tests.
    #[cfg(test)]
    pub(crate) const ALL: [BuildPicture; 35] = [
        BuildPicture::NewSketch,
        BuildPicture::Pull,
        BuildPicture::Line,
        BuildPicture::Rectangle,
        BuildPicture::Circle,
        BuildPicture::Arc,
        BuildPicture::Offset,
        BuildPicture::Flip,
        BuildPicture::Guides,
        BuildPicture::Union,
        BuildPicture::Negate,
        BuildPicture::Intersect,
        BuildPicture::Separate,
        BuildPicture::GroupAsMesh,
        BuildPicture::UngroupMesh,
        BuildPicture::ToTerrain,
        BuildPicture::ConformToTerrain,
        BuildPicture::BlendIntoTerrain,
        BuildPicture::MaterialEditor,
        BuildPicture::PhysicsDrop,
        BuildPicture::PaintSurfaces,
        BuildPicture::Measure,
        BuildPicture::Pin,
        BuildPicture::Phases,
        BuildPicture::KeepDimensions,
        BuildPicture::ReviewPanel,
        BuildPicture::Section,
        BuildPicture::Overlaps,
        BuildPicture::Weld,
        BuildPicture::Constraint,
        BuildPicture::Attachment,
        BuildPicture::Gear,
        BuildPicture::Import,
        BuildPicture::ModelStudio,
        BuildPicture::Depot,
    ];
}

fn p(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The accent's line, `width` wide.
fn mark(look: &Look, width: f32) -> Stroke {
    Stroke::new(width, look.accent)
}

/// A darker metal, for planes and the ground under a part.
fn plane_color(look: &Look) -> Color32 {
    crate::theme::mix(look.body, Color32::BLACK, 0.35)
}

/// A sketch plane: a thin dark slab, its top at height 0.
fn plane(scene: &mut Scene, look: &Look) {
    tinted(
        scene,
        look,
        p(-1.7, -0.2, -1.4),
        p(1.7, 0.0, 1.4),
        plane_color(look),
    );
}

/// A point on the plane's top, a hair above it.
fn on(x: f32, z: f32) -> Vec3 {
    p(x, 0.02, z)
}

/// Accent lines through `points` on the plane, over it.
fn drawn(scene: &mut Scene, look: &Look, points: Vec<Vec3>) {
    let layer = scene.layer;
    scene.layer = layer + 1.0;
    scene.line(points, mark(look, 1.6));
    scene.layer = layer;
}

/// Small accent dots at `points`, drawn in 2D over the painted scene.
fn dots(painter: &Painter, at: &impl Fn(Vec3) -> Pos2, look: &Look, points: &[Vec3]) {
    for &point in points {
        painter.circle(at(point), 1.7, look.accent, look.edge);
    }
}

/// Paints `scene` into `rect` and gives back where its points landed.
fn painted(scene: Scene, painter: &Painter, rect: Rect) -> impl Fn(Vec3) -> Pos2 + use<> {
    let at = scene.projector(rect);
    scene.paint(painter, rect);
    at
}

/// A Part Tool's picture (Paint, Material, Anchor, Lighting, Emission,
/// Angular), fitted into `rect`.
pub(crate) fn draw_part_tool(painter: &Painter, rect: Rect, tool: Tool) {
    let look = look(painter);
    let frame = Frame::new(rect);
    match tool {
        Tool::Paint => {
            // A part with its top painted in the accent, a drop falling.
            let mut scene = metal_scene(&look);
            metal(&mut scene, &look, p(-1.0, 0.0, -1.0), p(1.0, 1.2, 1.0));
            scene.layer = 1.0;
            let y = 1.21;
            scene.mark(
                vec![
                    p(-1.0, y, -1.0),
                    p(1.0, y, -1.0),
                    p(1.0, y, 1.0),
                    p(-1.0, y, 1.0),
                ],
                p(0.0, 0.0, 0.0),
                look.accent,
            );
            scene.paint(painter, frame.rect(0.0, 0.3, 0.8, 1.0));
            drop(painter, &look, frame.at(0.78, 0.06), frame.len(0.3));
        }
        Tool::Material => {
            // A part with brick courses across its faces.
            let mut scene = metal_scene(&look);
            metal(&mut scene, &look, p(-1.0, 0.0, -1.0), p(1.0, 1.6, 1.0));
            scene.layer = 1.0;
            let course = Stroke::new(0.9, crate::theme::mix(look.body, Color32::BLACK, 0.5));
            for k in 1..4 {
                let y = k as f32 * 0.4;
                scene.line(
                    vec![p(-1.0, y, 1.01), p(1.01, y, 1.01), p(1.01, y, -1.0)],
                    course,
                );
                let shift = if k % 2 == 0 { 0.0 } else { 0.5 };
                for x in [-0.5 + shift, 0.5 + shift] {
                    if x < 1.0 {
                        scene.line(vec![p(x, y - 0.4, 1.01), p(x, y, 1.01)], course);
                    }
                }
            }
            scene.paint(painter, frame.rect(0.05, 0.05, 0.95, 0.95));
        }
        Tool::Anchor => {
            // A part pinned in place: the accent's pin through its top.
            cube(painter, &look, frame.rect(0.06, 0.3, 0.8, 1.0));
            let head = frame.at(0.44, 0.22);
            thin(
                painter,
                &[head, frame.at(0.44, 0.6)],
                look.accent,
                2.0,
                false,
            );
            painter.circle(head, frame.len(0.13), look.accent, look.edge);
            painter.circle_filled(head, frame.len(0.05), WHITE);
        }
        Tool::Lighting => {
            // A part with the light inside it: a glowing bulb in its middle.
            cube(painter, &look, frame.rect(0.06, 0.12, 0.94, 1.0));
            let at = frame.at(0.5, 0.58);
            painter.circle_filled(at, frame.len(0.28), look.accent.gamma_multiply(0.25));
            painter.circle(at, frame.len(0.13), look.glass, look.edge);
        }
        Tool::Emission => {
            // A part that glows: its faces in the accent, rays out of it.
            let mut scene = metal_scene(&look);
            tinted(
                &mut scene,
                &look,
                p(-1.0, 0.0, -1.0),
                p(1.0, 2.0, 1.0),
                crate::theme::mix(look.accent, Color32::WHITE, 0.25),
            );
            let inner = frame.rect(0.26, 0.26, 0.74, 0.74);
            scene.paint(painter, inner);
            let centre = frame.at(0.5, 0.5);
            for k in 0..8 {
                let t = std::f32::consts::TAU * k as f32 / 8.0 + 0.39;
                let d = vec2(t.cos(), t.sin());
                painter.line_segment(
                    [centre + d * frame.len(0.33), centre + d * frame.len(0.48)],
                    Stroke::new(1.5, look.accent),
                );
            }
        }
        Tool::Angular => {
            // Two arms of a part's edge and the accent's angle between them.
            let corner = frame.at(0.12, 0.88);
            thin(
                painter,
                &[corner, frame.at(0.96, 0.88)],
                look.line,
                1.7,
                false,
            );
            thin(
                painter,
                &[corner, frame.at(0.7, 0.1)],
                look.line,
                1.7,
                false,
            );
            let radius = frame.len(0.46);
            let arc: Vec<Pos2> = (0..=12)
                .map(|k| {
                    let t = -1.24 * k as f32 / 12.0;
                    corner + vec2(t.cos(), t.sin()) * radius
                })
                .collect();
            thin(painter, &arc, look.accent, 1.6, false);
            painter.circle_filled(corner, 2.0, look.accent);
        }
        _ => {}
    }
}

/// A falling drop of the accent, its point up, `size` tall.
fn drop(painter: &Painter, look: &Look, top: Pos2, size: f32) {
    let r = size * 0.32;
    let centre = top + vec2(0.0, size - r);
    let mut points = vec![top];
    for k in 0..=12 {
        let t = -0.35 + (std::f32::consts::PI + 0.7) * k as f32 / 12.0;
        points.push(centre + vec2(t.cos(), t.sin()) * r);
    }
    painter.add(Shape::convex_polygon(points, look.accent, look.edge));
}

/// `which` button's picture, fitted into `rect`.
pub(crate) fn draw_build(painter: &Painter, rect: Rect, which: BuildPicture) {
    use BuildPicture as B;
    let look = look(painter);
    let frame = Frame::new(rect);
    let mut scene = metal_scene(&look);
    match which {
        B::NewSketch => {
            plane(&mut scene, &look);
            drawn(
                &mut scene,
                &look,
                vec![on(-1.3, 0.4), on(-1.3, -1.0), on(0.4, -1.0)],
            );
            scene.paint(painter, rect);
            // A pencil drawing on it.
            let tip = frame.at(0.56, 0.62);
            let back = frame.at(0.96, 0.08);
            thin(painter, &[tip, back], look.line, 3.2, false);
            thin(
                painter,
                &[tip, tip.lerp(back, 0.18)],
                look.accent,
                3.2,
                false,
            );
        }
        B::Pull => {
            plane(&mut scene, &look);
            scene.layer = 1.0;
            metal(&mut scene, &look, p(-0.8, 0.0, -0.7), p(0.8, 0.9, 0.7));
            scene.layer = 2.0;
            scene.arrow(vec![p(0.0, 0.95, 0.0), p(0.0, 2.3, 0.0)], mark(&look, 1.8));
            scene.paint(painter, rect);
        }
        B::Line => {
            plane(&mut scene, &look);
            let points = vec![on(-1.3, 0.9), on(-0.4, -0.8), on(0.5, 0.6), on(1.3, -0.9)];
            drawn(&mut scene, &look, points.clone());
            let at = painted(scene, painter, rect);
            dots(painter, &at, &look, &points);
        }
        B::Rectangle => {
            plane(&mut scene, &look);
            let corners = [on(-1.2, -0.9), on(1.2, -0.9), on(1.2, 0.9), on(-1.2, 0.9)];
            let mut ring = corners.to_vec();
            ring.push(corners[0]);
            drawn(&mut scene, &look, ring);
            let at = painted(scene, painter, rect);
            dots(painter, &at, &look, &corners);
        }
        B::Circle => {
            plane(&mut scene, &look);
            let ring: Vec<Vec3> = arc(on(0.0, 0.0), 1.0, 0.0, std::f32::consts::TAU, 32);
            drawn(&mut scene, &look, ring);
            let at = painted(scene, painter, rect);
            dots(painter, &at, &look, &[on(0.0, 0.0)]);
        }
        B::Arc => {
            plane(&mut scene, &look);
            let points: Vec<Vec3> = arc(on(0.0, 0.3), 1.15, 0.0, -std::f32::consts::PI, 20);
            let ends = [points[0], points[points.len() - 1]];
            drawn(&mut scene, &look, points);
            let at = painted(scene, painter, rect);
            dots(painter, &at, &look, &ends);
        }
        B::Offset => {
            plane(&mut scene, &look);
            let ring =
                |a: f32, b: f32| vec![on(-a, -b), on(a, -b), on(a, b), on(-a, b), on(-a, -b)];
            scene.layer = 1.0;
            scene.line(ring(1.35, 1.05), Stroke::new(1.2, look.line));
            drawn(&mut scene, &look, ring(0.8, 0.5));
            scene.paint(painter, rect);
        }
        B::Flip => {
            // A part, its mirror image dashed beyond the mirror line.
            cube(painter, &look, frame.rect(0.0, 0.3, 0.42, 0.76));
            let ghost = frame.rect(0.58, 0.3, 1.0, 0.76);
            painter.rect_stroke(
                ghost.shrink(frame.len(0.04)),
                1.0,
                Stroke::new(1.2, look.line),
                egui::StrokeKind::Middle,
            );
            for k in 0..5 {
                let y0 = 0.06 + k as f32 * 0.19;
                painter.line_segment(
                    [frame.at(0.5, y0), frame.at(0.5, y0 + 0.11)],
                    mark(&look, 1.4),
                );
            }
            let arc: Vec<Pos2> = (0..=10)
                .map(|k| {
                    let t = k as f32 / 10.0;
                    let x = 0.24 + 0.52 * t;
                    frame.at(x, 0.2 - 0.14 * (1.0 - (2.0 * t - 1.0).powi(2)))
                })
                .collect();
            thin(painter, &arc, look.line, 1.4, true);
        }
        B::Guides => {
            plane(&mut scene, &look);
            scene.layer = 1.0;
            metal(&mut scene, &look, p(-0.6, 0.0, -0.5), p(0.4, 0.6, 0.5));
            scene.layer = 2.0;
            for (a, b) in [(on(0.4, -1.4), on(0.4, 1.4)), (on(-1.7, 0.5), on(1.7, 0.5))] {
                for k in 0..6 {
                    let t0 = k as f32 / 6.0;
                    scene.line(vec![a.lerp(b, t0), a.lerp(b, t0 + 0.09)], mark(&look, 1.4));
                }
            }
            scene.paint(painter, rect);
        }
        B::Union => {
            // Two parts become one solid: no seam between them.
            metal(&mut scene, &look, p(-1.4, 0.0, -0.6), p(0.4, 1.0, 0.6));
            scene.layer = 1.0;
            metal(&mut scene, &look, p(-0.2, 0.0, -0.6), p(0.8, 2.0, 0.6));
            scene.layer = 2.0;
            scene.line(vec![p(-0.2, 1.0, 0.61), p(-0.2, 0.0, 0.61)], look.shine);
            scene.paint(painter, frame.rect(0.0, 0.1, 0.8, 1.0));
            plus(painter, &look, frame.at(0.86, 0.2), frame.len(0.12));
        }
        B::Negate => {
            // A part with a round hole where the accent's cutter goes.
            metal(&mut scene, &look, p(-1.2, 0.0, -1.0), p(1.2, 1.0, 1.0));
            scene.layer = 1.0;
            let hole: Vec<Vec3> = arc(p(0.0, 1.01, 0.0), 0.5, 0.0, std::f32::consts::TAU, 24);
            scene.mark(
                hole.clone(),
                p(0.0, 0.0, 0.0),
                crate::theme::mix(look.body, Color32::BLACK, 0.7),
            );
            scene.layer = 2.0;
            let top: Vec<Vec3> = arc(p(0.0, 2.0, 0.0), 0.5, 0.0, std::f32::consts::TAU, 24);
            scene.line(top, mark(&look, 1.3));
            for x in [-0.5, 0.5] {
                scene.line(vec![p(x, 2.0, 0.0), p(x, 1.01, 0.0)], mark(&look, 1.3));
            }
            scene.paint(painter, rect);
        }
        B::Intersect => {
            // Where two parts overlap is all that's left.
            let ghost = Stroke::new(1.1, look.line.gamma_multiply(0.8));
            box_edges(
                &mut scene,
                p(-1.4, 0.0, -0.8),
                p(0.4, 1.2, 0.8),
                ghost,
                true,
            );
            box_edges(
                &mut scene,
                p(-0.4, 0.0, -0.8),
                p(1.4, 1.6, 0.8),
                ghost,
                true,
            );
            scene.layer = 1.0;
            tinted(
                &mut scene,
                &look,
                p(-0.4, 0.0, -0.8),
                p(0.4, 1.2, 0.8),
                crate::theme::mix(look.body, look.accent, 0.55),
            );
            scene.paint(painter, rect);
        }
        B::Separate => {
            metal(&mut scene, &look, p(-1.6, 0.0, -0.6), p(-0.4, 1.2, 0.6));
            scene.layer = 1.0;
            metal(&mut scene, &look, p(0.4, 0.0, -0.6), p(1.6, 1.2, 0.6));
            scene.layer = 2.0;
            scene.arrow(vec![p(-0.3, 0.6, 0.7), p(-1.3, 0.6, 1.4)], mark(&look, 1.5));
            scene.arrow(vec![p(0.3, 0.6, -0.2), p(1.5, 0.6, -0.9)], mark(&look, 1.5));
            scene.paint(painter, rect);
        }
        B::GroupAsMesh | B::UngroupMesh => {
            let gap = if which == B::GroupAsMesh { 0.0 } else { 0.5 };
            metal(
                &mut scene,
                &look,
                p(-1.3 - gap, 0.0, -0.6),
                p(-0.1 - gap, 1.0, 0.6),
            );
            scene.layer = 1.0;
            metal(
                &mut scene,
                &look,
                p(0.1 + gap, 0.0, -0.4),
                p(1.1 + gap, 1.6, 0.4),
            );
            let inner = frame.rect(0.14, 0.18, 0.86, 0.82);
            scene.paint(painter, inner);
            if which == B::GroupAsMesh {
                brackets(
                    painter,
                    frame.rect(0.04, 0.06, 0.96, 0.94),
                    mark(&look, 1.6),
                );
            } else {
                brackets(
                    painter,
                    frame.rect(0.04, 0.06, 0.96, 0.94),
                    Stroke::new(1.1, look.line.gamma_multiply(0.6)),
                );
            }
        }
        B::ToTerrain => {
            cube(painter, &look, frame.rect(0.0, 0.3, 0.38, 0.7));
            thin(
                painter,
                &[frame.at(0.4, 0.5), frame.at(0.56, 0.5)],
                look.accent,
                1.7,
                true,
            );
            mound(painter, &look, frame.rect(0.56, 0.3, 1.0, 0.74));
        }
        B::ConformToTerrain => {
            // A part tilted to lie flat on a slope.
            let slope = crate::theme::mix(look.body, look.accent, 0.35);
            let inside = p(0.0, -1.0, 0.0);
            let (a, b) = ((-1.8, 0.0), (1.8, 1.6));
            {
                scene.face(
                    vec![
                        p(a.0, a.1, -1.2),
                        p(b.0, b.1, -1.2),
                        p(b.0, b.1, 1.2),
                        p(a.0, a.1, 1.2),
                    ],
                    inside,
                    slope,
                );
                scene.face(
                    vec![
                        p(a.0, a.1 - 0.3, 1.2),
                        p(b.0, b.1 - 0.3, 1.2),
                        p(b.0, b.1, 1.2),
                        p(a.0, a.1, 1.2),
                    ],
                    inside,
                    plane_color(&look),
                );
            }
            scene.layer = 1.0;
            let lift = |x: f32| 0.8 + x * 1.6 / 3.6;
            let (x0, x1, t) = (-0.6, 0.6, 0.8);
            let corners = |x: f32, y: f32| p(x - y * 0.4, lift(x) + y * 0.92, 0.0);
            let base = [
                corners(x0, 0.0),
                corners(x1, 0.0),
                corners(x1, t),
                corners(x0, t),
            ];
            for z in [-0.6f32, 0.6] {
                scene.face(
                    base.iter().map(|q| p(q.x, q.y, z)).collect(),
                    p(0.0, lift(0.0) + 0.4, 0.0),
                    look.body,
                );
            }
            for k in 0..4 {
                let (a, b) = (base[k], base[(k + 1) % 4]);
                scene.face(
                    vec![
                        p(a.x, a.y, -0.6),
                        p(b.x, b.y, -0.6),
                        p(b.x, b.y, 0.6),
                        p(a.x, a.y, 0.6),
                    ],
                    p(0.0, lift(0.0) + 0.4, 0.0),
                    look.body,
                );
            }
            scene.paint(painter, rect);
        }
        B::BlendIntoTerrain => {
            // A part sunk into the ground, the accent where they blend.
            plane(&mut scene, &look);
            scene.layer = 1.0;
            let ring: Vec<Vec3> = arc(on(0.0, 0.0), 1.2, 0.0, std::f32::consts::TAU, 28);
            scene.mark(
                ring,
                p(0.0, -1.0, 0.0),
                crate::theme::mix(plane_color(&look), look.accent, 0.5),
            );
            scene.layer = 2.0;
            metal(&mut scene, &look, p(-0.6, 0.0, -0.6), p(0.6, 1.0, 0.6));
            scene.paint(painter, rect);
        }
        B::MaterialEditor => {
            // A material ball fed by two nodes.
            let ball = frame.rect(0.42, 0.2, 1.0, 0.8);
            for (y, color) in [(0.26, look.accent), (0.66, look.line)] {
                let node = frame.rect(0.0, y, 0.24, y + 0.14);
                painter.rect(
                    node,
                    1.5,
                    crate::theme::mix(look.body, Color32::BLACK, 0.5),
                    look.edge,
                    egui::StrokeKind::Middle,
                );
                painter.circle_filled(node.right_center(), 1.8, color);
                thin(
                    painter,
                    &[
                        node.right_center(),
                        ball.left_center() + vec2(frame.len(0.06), 0.0),
                    ],
                    color,
                    1.2,
                    false,
                );
            }
            super::parts::draw_part(painter, ball, axcenity_core::PartType::Ball);
        }
        B::PhysicsDrop => {
            plane(&mut scene, &look);
            scene.layer = 1.0;
            metal(&mut scene, &look, p(-1.2, 0.0, -0.4), p(-0.4, 0.6, 0.4));
            scene.layer = 2.0;
            metal(&mut scene, &look, p(0.2, 1.4, -0.3), p(0.9, 2.1, 0.4));
            scene.layer = 3.0;
            for x in [0.35, 0.75] {
                scene.line(vec![p(x, 2.3, 0.4), p(x, 2.9, 0.4)], mark(&look, 1.3));
            }
            scene.arrow(
                vec![p(0.55, 1.3, 0.45), p(0.55, 0.4, 0.45)],
                mark(&look, 1.5),
            );
            scene.paint(painter, rect);
        }
        B::PaintSurfaces => {
            // A wall with the accent's brush stroke across it.
            metal(&mut scene, &look, p(-1.6, 0.0, -0.2), p(1.6, 2.0, 0.2));
            scene.layer = 1.0;
            let stroke: Vec<Vec3> = (0..=12)
                .map(|k| {
                    let t = k as f32 / 12.0;
                    p(
                        -1.3 + 2.4 * t,
                        0.7 + 0.5 * (t * 5.0).sin() * 0.5 + 0.4 * t,
                        0.21,
                    )
                })
                .collect();
            scene.line(stroke, Stroke::new(3.0, look.accent));
            scene.paint(painter, frame.rect(0.0, 0.18, 0.86, 1.0));
            thin(
                painter,
                &[frame.at(0.74, 0.42), frame.at(0.98, 0.04)],
                look.line,
                3.0,
                false,
            );
        }
        B::Measure => {
            // Two parts and the accent's dimension between them.
            metal(&mut scene, &look, p(-1.6, 0.0, -0.5), p(-0.8, 1.0, 0.5));
            scene.layer = 1.0;
            metal(&mut scene, &look, p(0.8, 0.0, -0.5), p(1.6, 1.0, 0.5));
            scene.layer = 2.0;
            let y = 1.5;
            scene.arrow(vec![p(0.0, y, 0.5), p(-0.8, y, 0.5)], mark(&look, 1.4));
            scene.arrow(vec![p(0.0, y, 0.5), p(0.8, y, 0.5)], mark(&look, 1.4));
            for x in [-0.8, 0.8] {
                scene.line(vec![p(x, 1.05, 0.5), p(x, 1.8, 0.5)], mark(&look, 1.0));
            }
            scene.paint(painter, rect);
        }
        B::Pin => {
            plane(&mut scene, &look);
            let at = painted(scene, painter, frame.rect(0.0, 0.4, 1.0, 1.0));
            let foot = at(on(0.0, 0.2));
            let head = foot - vec2(0.0, frame.len(0.5));
            let r = frame.len(0.17);
            painter.add(Shape::convex_polygon(
                vec![
                    foot,
                    head + vec2(r * 0.9, r * 0.45),
                    head - vec2(r * 0.9, -r * 0.45),
                ],
                look.accent,
                Stroke::NONE,
            ));
            painter.circle(head, r, look.accent, look.edge);
            painter.circle_filled(head, r * 0.4, WHITE);
        }
        B::Phases => {
            // A building going up in phases: footing, walls, then the roof.
            for (k, (h, color)) in [(0.3, look.body), (1.0, look.body), (1.8, look.accent)]
                .into_iter()
                .enumerate()
            {
                let x = -1.8 + k as f32 * 1.25;
                scene.layer = k as f32;
                let color = if k == 2 {
                    crate::theme::mix(look.body, color, 0.55)
                } else {
                    color
                };
                tinted(
                    &mut scene,
                    &look,
                    p(x, 0.0, -0.5),
                    p(x + 1.0, h, 0.5),
                    color,
                );
            }
            scene.paint(painter, rect);
        }
        B::KeepDimensions => {
            metal(&mut scene, &look, p(-1.0, 0.0, -0.7), p(1.0, 1.2, 0.7));
            scene.layer = 1.0;
            let z = 1.2;
            scene.arrow(vec![p(0.0, 0.0, z), p(-1.0, 0.0, z)], mark(&look, 1.3));
            scene.arrow(vec![p(0.0, 0.0, z), p(1.0, 0.0, z)], mark(&look, 1.3));
            scene.arrow(vec![p(1.5, 0.6, 0.7), p(1.5, 1.2, 0.7)], mark(&look, 1.3));
            scene.arrow(vec![p(1.5, 0.6, 0.7), p(1.5, 0.0, 0.7)], mark(&look, 1.3));
            scene.paint(painter, rect);
        }
        B::ReviewPanel => {
            // A list of what to check, ticked off.
            let sheet = frame.rect(0.14, 0.04, 0.86, 0.96);
            painter.rect(
                sheet,
                2.0,
                crate::theme::mix(look.body, Color32::BLACK, 0.6),
                look.edge,
                egui::StrokeKind::Middle,
            );
            for (k, done) in [true, true, false].into_iter().enumerate() {
                let y = 0.24 + k as f32 * 0.25;
                let boxy = frame.rect(0.24, y - 0.06, 0.36, y + 0.06);
                painter.rect_stroke(
                    boxy,
                    1.0,
                    Stroke::new(1.0, look.line),
                    egui::StrokeKind::Middle,
                );
                if done {
                    thin(
                        painter,
                        &[
                            frame.at(0.25, y),
                            frame.at(0.3, y + 0.05),
                            frame.at(0.38, y - 0.08),
                        ],
                        look.accent,
                        1.6,
                        false,
                    );
                }
                painter.line_segment(
                    [frame.at(0.44, y), frame.at(0.78, y)],
                    Stroke::new(2.0, look.line),
                );
            }
        }
        B::Section => {
            // A part cut by the accent's plane, its cut face showing.
            metal(&mut scene, &look, p(-1.2, 0.0, -1.0), p(0.2, 1.4, 1.0));
            scene.layer = 1.0;
            scene.mark(
                vec![
                    p(0.21, 0.0, -1.0),
                    p(0.21, 1.4, -1.0),
                    p(0.21, 1.4, 1.0),
                    p(0.21, 0.0, 1.0),
                ],
                p(0.0, 0.7, 0.0),
                crate::theme::mix(look.body, look.accent, 0.6),
            );
            scene.layer = 2.0;
            let edge = vec![
                p(0.3, -0.3, -1.4),
                p(0.3, 1.8, -1.4),
                p(0.3, 1.8, 1.4),
                p(0.3, -0.3, 1.4),
                p(0.3, -0.3, -1.4),
            ];
            scene.line(edge, mark(&look, 1.3));
            scene.paint(painter, rect);
        }
        B::Overlaps => {
            // Two parts pushed into each other, the overlap in warning red.
            metal(&mut scene, &look, p(-1.4, 0.0, -0.6), p(0.3, 1.2, 0.6));
            scene.layer = 1.0;
            metal(&mut scene, &look, p(-0.3, 0.0, -0.5), p(1.4, 1.0, 0.7));
            scene.layer = 2.0;
            tinted(
                &mut scene,
                &look,
                p(-0.3, 0.0, -0.5),
                p(0.3, 1.0, 0.6),
                Color32::from_rgb(232, 92, 92),
            );
            scene.paint(painter, rect);
        }
        B::Weld => {
            metal(&mut scene, &look, p(-1.5, 0.0, -0.6), p(0.0, 1.2, 0.6));
            scene.layer = 1.0;
            metal(&mut scene, &look, p(0.0, 0.0, -0.6), p(1.5, 1.2, 0.6));
            scene.layer = 2.0;
            let at = painted(scene, painter, rect);
            // The weld bead: a zigzag in the accent down the front seam
            // and across the top.
            let bead: Vec<Pos2> = (0..=8)
                .map(|k| {
                    let t = k as f32 / 8.0;
                    let wiggle = if k % 2 == 0 { -0.08 } else { 0.08 };
                    at(p(wiggle, 0.05 + 1.12 * t, 0.62))
                })
                .chain((0..=6).map(|k| {
                    let t = k as f32 / 6.0;
                    let wiggle = if k % 2 == 0 { 0.08 } else { -0.08 };
                    at(p(wiggle, 1.22, 0.6 - 1.2 * t))
                }))
                .collect();
            thin(painter, &bead, look.accent, 1.8, false);
        }
        B::Constraint => {
            // Two plates on a hinge, the pin in the accent.
            metal(&mut scene, &look, p(0.12, 0.0, -0.07), p(1.7, 1.6, 0.07));
            metal(&mut scene, &look, p(-0.07, 0.0, 0.12), p(0.07, 1.6, 1.7));
            scene.layer = 1.0;
            scene.line(
                vec![p(0.0, -0.3, 0.0), p(0.0, 1.9, 0.0)],
                Stroke::new(3.0, look.accent),
            );
            scene.paint(painter, rect);
        }
        B::Attachment => {
            cube(painter, &look, frame.rect(0.06, 0.12, 0.94, 1.0));
            super::tools::crosshair(painter, &look, frame.at(0.36, 0.64), frame.len(0.13));
        }
        B::Gear => gear(painter, &look, frame.at(0.5, 0.5), frame.len(0.44)),
        B::Import => {
            cube(painter, &look, frame.rect(0.18, 0.42, 0.82, 1.0));
            thin(
                painter,
                &[frame.at(0.5, 0.0), frame.at(0.5, 0.44)],
                look.accent,
                2.0,
                true,
            );
        }
        B::ModelStudio => {
            // A part being modelled: its corners as the accent's points.
            let (low, high) = (p(-1.0, 0.0, -1.0), p(1.0, 1.6, 1.0));
            metal(&mut scene, &look, low, high);
            let at = painted(scene, painter, frame.rect(0.06, 0.06, 0.94, 0.94));
            let c = corners(low, high);
            for k in [1, 2, 3, 4, 5, 6, 7] {
                painter.rect_filled(
                    Rect::from_center_size(at(c[k]), vec2(3.4, 3.4)),
                    0.5,
                    look.accent,
                );
            }
        }
        B::Depot => {
            // An open crate of ready-made models.
            tinted(
                &mut scene,
                &look,
                p(-1.6, 0.0, -1.1),
                p(1.6, 0.9, 1.1),
                crate::theme::mix(look.body, Color32::BLACK, 0.3),
            );
            scene.layer = 1.0;
            metal(&mut scene, &look, p(-1.2, 0.9, -0.6), p(-0.2, 1.7, 0.4));
            scene.layer = 2.0;
            tinted(
                &mut scene,
                &look,
                p(0.1, 0.9, -0.7),
                p(1.1, 1.4, 0.3),
                crate::theme::mix(look.body, look.accent, 0.55),
            );
            scene.paint(painter, rect);
        }
    }
}

/// A plus sign in the accent at `at`, `size` across.
fn plus(painter: &Painter, look: &Look, at: Pos2, size: f32) {
    let stroke = Stroke::new(2.0, look.accent);
    painter.line_segment([at - vec2(size, 0.0), at + vec2(size, 0.0)], stroke);
    painter.line_segment([at - vec2(0.0, size), at + vec2(0.0, size)], stroke);
}

/// Selection brackets at `rect`'s four corners.
fn brackets(painter: &Painter, rect: Rect, stroke: Stroke) {
    let arm = rect.width().min(rect.height()) * 0.22;
    for (corner, dx, dy) in [
        (rect.left_top(), 1.0, 1.0),
        (rect.right_top(), -1.0, 1.0),
        (rect.right_bottom(), -1.0, -1.0),
        (rect.left_bottom(), 1.0, -1.0),
    ] {
        painter.add(Shape::line(
            vec![
                corner + vec2(dx * arm, 0.0),
                corner,
                corner + vec2(0.0, dy * arm),
            ],
            stroke,
        ));
    }
}

/// A round hill of metal ground in `rect`.
fn mound(painter: &Painter, look: &Look, rect: Rect) {
    let n = 20;
    let mut points: Vec<Pos2> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let h = (std::f32::consts::PI * t).sin().max(0.0).powf(1.4);
            egui::pos2(
                rect.left() + rect.width() * t,
                rect.bottom() - rect.height() * 0.85 * h,
            )
        })
        .collect();
    points.push(rect.left_bottom());
    let fill = crate::theme::mix(look.body, look.accent, 0.3);
    let mut mesh = egui::Mesh::default();
    let base = rect.center_bottom();
    for point in &points {
        let t = (rect.bottom() - point.y) / rect.height();
        mesh.colored_vertex(*point, crate::theme::mix(fill, Color32::WHITE, t * 0.3));
    }
    mesh.colored_vertex(base, crate::theme::mix(fill, Color32::BLACK, 0.2));
    let middle = points.len() as u32;
    for k in 0..points.len() as u32 - 1 {
        mesh.add_triangle(middle, k, k + 1);
    }
    painter.add(Shape::mesh(mesh));
    painter.add(Shape::line(points, look.edge));
}

/// A metal gear with eight teeth round `centre`.
fn gear(painter: &Painter, look: &Look, centre: Pos2, radius: f32) {
    let teeth = 8;
    let inner = radius * 0.76;
    let ring: Vec<Pos2> = (0..teeth * 4)
        .map(|k| {
            let t = std::f32::consts::TAU * k as f32 / (teeth * 4) as f32;
            let r = if (k / 2) % 2 == 0 { radius } else { inner };
            centre + vec2(t.cos(), t.sin()) * r
        })
        .collect();
    extrude(
        painter,
        &ring,
        vec2(radius * 0.12, radius * 0.22),
        crate::theme::mix(look.body, Color32::BLACK, 0.4),
        look.edge,
    );
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(centre, crate::theme::mix(look.body, Color32::WHITE, 0.2));
    for point in &ring {
        let shade = 0.5 + 0.5 * ((point.y - centre.y) / radius);
        mesh.colored_vertex(
            *point,
            crate::theme::mix(look.body, Color32::BLACK, shade * 0.35),
        );
    }
    let n = ring.len() as u32;
    for k in 0..n {
        mesh.add_triangle(0, 1 + k, 1 + (k + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
    let mut closed = ring.clone();
    closed.push(ring[0]);
    painter.add(Shape::line(closed, look.edge));
    painter.circle(
        centre,
        radius * 0.3,
        crate::theme::mix(look.body, Color32::BLACK, 0.6),
        look.edge,
    );
    painter.circle_filled(centre, radius * 0.12, look.accent);
}
