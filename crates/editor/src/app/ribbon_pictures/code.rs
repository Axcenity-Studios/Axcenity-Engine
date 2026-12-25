//! The Code and Test tabs' pictures, in the polished metal look: scripts
//! as pages of code with where they run beside them, the graph editors,
//! the checking panels and the Scene View's view buttons. The accent marks
//! what the button is about.

use super::interface::{Face, board, line_bar};
use super::tools::{Frame, cube};
use super::*;
use std::f32::consts::{PI, TAU};

/// Which button a picture is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CodePicture {
    Script,
    ClientScript,
    ModuleScript,
    BehaviorTree,
    Dialogue,
    DataTable,
    CheckAssets,
    Profiler,
    PerformanceAdvisor,
    Mixer,
    Tests,
    LodInspector,
    ViewCube,
    Wind,
    Grid,
    Overlays,
    ViewMode,
    Network,
    PauseOnErrors,
}

impl CodePicture {
    /// Every Code and Test tab picture, for tests.
    #[cfg(test)]
    pub(crate) const ALL: [CodePicture; 19] = [
        CodePicture::Script,
        CodePicture::ClientScript,
        CodePicture::ModuleScript,
        CodePicture::BehaviorTree,
        CodePicture::Dialogue,
        CodePicture::DataTable,
        CodePicture::CheckAssets,
        CodePicture::Profiler,
        CodePicture::PerformanceAdvisor,
        CodePicture::Mixer,
        CodePicture::Tests,
        CodePicture::LodInspector,
        CodePicture::ViewCube,
        CodePicture::Wind,
        CodePicture::Grid,
        CodePicture::Overlays,
        CodePicture::ViewMode,
        CodePicture::Network,
        CodePicture::PauseOnErrors,
    ];
}

/// A darker metal, for the faces of little things drawn in 2D.
fn dark(look: &Look) -> Color32 {
    crate::theme::mix(look.body, Color32::BLACK, 0.45)
}

/// A page of code: indented lines, the first word of some in the accent.
fn code_lines(face: &mut Face, look: &Look) {
    for (k, (indent, width, keyword)) in [
        (0.0, 0.5, true),
        (0.14, 0.6, false),
        (0.14, 0.4, true),
        (0.28, 0.42, false),
        (0.0, 0.2, true),
    ]
    .into_iter()
    .enumerate()
    {
        let v = 0.24 + k as f32 * 0.15;
        let u = 0.08 + indent;
        if keyword {
            face.rect((u, v), (u + 0.18, v + 0.07), look.accent);
            line_bar(face, look, (u + 0.22, v), width - 0.22);
        } else {
            line_bar(face, look, (u, v), width);
        }
    }
}

/// A rounded 2D box with a soft metal fill and an edge.
fn plate(painter: &Painter, look: &Look, rect: Rect, fill: Color32) {
    painter.rect(rect, 1.5, fill, look.edge, egui::StrokeKind::Middle);
    painter.line_segment(
        [
            rect.left_top() + vec2(1.5, 0.8),
            rect.right_top() + vec2(-1.5, 0.8),
        ],
        look.shine,
    );
}

/// `which` button's picture, fitted into `rect`.
pub(crate) fn draw_code(painter: &Painter, rect: Rect, which: CodePicture) {
    use CodePicture as C;
    let look = look(painter);
    let frame = Frame::new(rect);
    match which {
        C::Script => {
            // Code that runs on the server: a page and a server rack.
            board(painter, frame.rect(0.0, 0.0, 0.74, 1.0), code_lines);
            let rack = frame.rect(0.62, 0.38, 0.98, 1.0);
            for k in 0..3 {
                let h = rack.height() / 3.0;
                let unit = Rect::from_min_size(
                    rack.min + vec2(0.0, h * k as f32),
                    vec2(rack.width(), h - 0.8),
                );
                plate(painter, &look, unit, look.body);
                painter.circle_filled(unit.right_center() - vec2(2.6, 0.0), 1.2, look.accent);
            }
        }
        C::ClientScript => {
            // Code that runs on each player's computer: a page and a screen.
            board(painter, frame.rect(0.0, 0.0, 0.74, 1.0), code_lines);
            let screen = frame.rect(0.56, 0.44, 1.0, 0.84);
            plate(painter, &look, screen, look.body);
            painter.rect_filled(screen.shrink(1.8), 0.5, look.glass);
            let foot = frame.at(0.78, 0.84);
            painter.add(Shape::convex_polygon(
                vec![
                    foot - vec2(1.5, 0.0),
                    foot + vec2(1.5, 0.0),
                    foot + vec2(3.5, frame.len(0.12)),
                    foot + vec2(-3.5, frame.len(0.12)),
                ],
                dark(&look),
                look.edge,
            ));
        }
        C::ModuleScript => {
            // Code other scripts share: a page and a part handed out twice.
            board(painter, frame.rect(0.0, 0.0, 0.74, 1.0), code_lines);
            cube(painter, &look, frame.rect(0.6, 0.5, 0.92, 0.94));
            for (to, from) in [((0.98, 0.22), (0.82, 0.48)), ((0.56, 0.22), (0.7, 0.48))] {
                thin(
                    painter,
                    &[frame.at(from.0, from.1), frame.at(to.0, to.1)],
                    look.accent,
                    1.4,
                    true,
                );
            }
        }
        C::BehaviorTree => {
            // A root deciding between branches, the running path in the accent.
            let node = |at: Pos2, lit: bool| {
                let r = Rect::from_center_size(at, vec2(frame.len(0.26), frame.len(0.17)));
                plate(
                    painter,
                    &look,
                    r,
                    if lit {
                        crate::theme::mix(look.body, look.accent, 0.7)
                    } else {
                        look.body
                    },
                );
            };
            let root = frame.at(0.5, 0.14);
            let kids = [
                frame.at(0.17, 0.52),
                frame.at(0.5, 0.52),
                frame.at(0.83, 0.52),
            ];
            let leaves = [frame.at(0.34, 0.88), frame.at(0.66, 0.88)];
            for (k, kid) in kids.iter().enumerate() {
                let color = if k == 1 { look.accent } else { look.line };
                thin(painter, &[root, *kid], color, 1.2, false);
            }
            for (k, leaf) in leaves.iter().enumerate() {
                let color = if k == 0 { look.accent } else { look.line };
                thin(painter, &[kids[1], *leaf], color, 1.2, false);
            }
            node(root, true);
            for (k, kid) in kids.into_iter().enumerate() {
                node(kid, k == 1);
            }
            for (k, leaf) in leaves.into_iter().enumerate() {
                node(leaf, k == 0);
            }
        }
        C::Dialogue => {
            // Two people talking: a line, and the choices of answer.
            let bubble = |rect: Rect, fill: Color32, tail_left: bool| {
                let tail = if tail_left {
                    [
                        rect.left_bottom() + vec2(3.0, -0.5),
                        rect.left_bottom() + vec2(1.0, 4.0),
                        rect.left_bottom() + vec2(7.5, -0.5),
                    ]
                } else {
                    [
                        rect.right_bottom() + vec2(-3.0, -0.5),
                        rect.right_bottom() + vec2(-1.0, 4.0),
                        rect.right_bottom() + vec2(-7.5, -0.5),
                    ]
                };
                painter.add(Shape::convex_polygon(tail.to_vec(), fill, look.edge));
                painter.rect(rect, 3.0, fill, look.edge, egui::StrokeKind::Middle);
            };
            let first = frame.rect(0.0, 0.04, 0.66, 0.42);
            bubble(first, look.body, true);
            for k in 0..2 {
                let y = first.top() + first.height() * (0.34 + 0.32 * k as f32);
                painter.line_segment(
                    [
                        egui::pos2(first.left() + 3.0, y),
                        egui::pos2(first.right() - 3.0 - 4.0 * k as f32, y),
                    ],
                    Stroke::new(1.3, dark(&look)),
                );
            }
            let answer = frame.rect(0.34, 0.52, 1.0, 0.88);
            bubble(
                answer,
                crate::theme::mix(look.body, look.accent, 0.75),
                false,
            );
            for k in 0..2 {
                let y = answer.top() + answer.height() * (0.34 + 0.32 * k as f32);
                painter.circle_filled(egui::pos2(answer.left() + 3.6, y), 1.1, WHITE);
                painter.line_segment(
                    [
                        egui::pos2(answer.left() + 6.0, y),
                        egui::pos2(answer.right() - 3.0, y),
                    ],
                    Stroke::new(1.3, WHITE),
                );
            }
        }
        C::DataTable => board(painter, rect, |face, look| {
            // A spreadsheet: a header row and columns of cells.
            for row in 0..4 {
                let v = 0.2 + row as f32 * 0.19;
                for col in 0..3 {
                    let u = 0.06 + col as f32 * 0.31;
                    let color = if row == 0 {
                        crate::theme::mix(look.accent, Color32::WHITE, 0.2)
                    } else if col == 0 {
                        look.line
                    } else {
                        crate::theme::mix(look.line, look.body, 0.5)
                    };
                    face.rect((u, v), (u + 0.27, v + 0.14), color);
                }
            }
        }),
        C::CheckAssets => {
            // Looking through the project's parts with a magnifier.
            cube(painter, &look, frame.rect(0.0, 0.0, 0.66, 0.78));
            let lens = frame.at(0.62, 0.56);
            let r = frame.len(0.24);
            thin(
                painter,
                &[lens + vec2(r, r) * 0.7, frame.at(0.98, 0.98)],
                look.line,
                3.0,
                false,
            );
            painter.circle(
                lens,
                r,
                look.glass.gamma_multiply(0.55),
                Stroke::new(1.8, look.line),
            );
            thin(
                painter,
                &[
                    lens + vec2(-r * 0.45, 0.0),
                    lens + vec2(-r * 0.1, r * 0.35),
                    lens + vec2(r * 0.5, -r * 0.35),
                ],
                look.accent,
                1.6,
                false,
            );
        }
        C::Profiler => board(painter, rect, |face, look| {
            // Frame time as bars, one frame taking too long.
            for (k, h) in [0.3, 0.36, 0.28, 0.66, 0.32, 0.3].into_iter().enumerate() {
                let u = 0.08 + k as f32 * 0.145;
                let color = if k == 3 { look.accent } else { look.line };
                face.rect((u, 0.92 - h), (u + 0.1, 0.92), color);
            }
        }),
        C::PerformanceAdvisor => {
            // A speed dial, its needle in the accent.
            let centre = frame.at(0.5, 0.78);
            let r = frame.len(0.62);
            let arc: Vec<Pos2> = (0..=24)
                .map(|k| {
                    let t = PI + PI * k as f32 / 24.0;
                    centre + vec2(t.cos(), t.sin()) * r
                })
                .collect();
            let mut fan = arc.clone();
            fan.push(centre);
            painter.add(Shape::convex_polygon(fan, look.body, look.edge));
            for k in 0..=4 {
                let t = PI + PI * k as f32 / 4.0;
                let d = vec2(t.cos(), t.sin());
                painter.line_segment(
                    [centre + d * r * 0.72, centre + d * r * 0.9],
                    Stroke::new(1.2, dark(&look)),
                );
            }
            let t = PI * 1.72;
            thin(
                painter,
                &[centre, centre + vec2(t.cos(), t.sin()) * r * 0.82],
                look.accent,
                2.0,
                false,
            );
            painter.circle(centre, 2.4, look.accent, look.edge);
        }
        C::Mixer => {
            // Three faders at different levels.
            for (k, level) in [0.62, 0.3, 0.48].into_iter().enumerate() {
                let x = 0.2 + k as f32 * 0.3;
                painter.line_segment(
                    [frame.at(x, 0.06), frame.at(x, 0.94)],
                    Stroke::new(2.2, dark(&look)),
                );
                let knob = Rect::from_center_size(
                    frame.at(x, level),
                    vec2(frame.len(0.24), frame.len(0.13)),
                );
                plate(painter, &look, knob, look.body);
                painter.line_segment(
                    [
                        knob.left_center() + vec2(2.0, 0.0),
                        knob.right_center() - vec2(2.0, 0.0),
                    ],
                    Stroke::new(1.2, look.accent),
                );
            }
        }
        C::Tests => {
            // Game tests run: a page of them, a big tick for passing.
            board(painter, frame.rect(0.0, 0.0, 0.74, 1.0), |face, look| {
                for k in 0..4 {
                    let v = 0.24 + k as f32 * 0.17;
                    face.rect((0.08, v), (0.18, v + 0.09), look.accent);
                    line_bar(face, look, (0.26, v + 0.01), 0.58 - 0.08 * (k % 2) as f32);
                }
            });
            let centre = frame.at(0.76, 0.66);
            let r = frame.len(0.24);
            painter.circle(centre, r, look.accent, look.edge);
            thin(
                painter,
                &[
                    centre + vec2(-r * 0.45, 0.0),
                    centre + vec2(-r * 0.1, r * 0.38),
                    centre + vec2(r * 0.5, -r * 0.38),
                ],
                WHITE,
                1.7,
                false,
            );
        }
        C::LodInspector => {
            // One ball with less and less detail further away.
            for (k, sides) in [16usize, 7, 4].into_iter().enumerate() {
                let centre = frame.at(0.17 + 0.33 * k as f32, 0.55);
                let r = frame.len(0.32 - 0.05 * k as f32);
                let points: Vec<Pos2> = (0..sides)
                    .map(|i| {
                        let t = TAU * i as f32 / sides as f32 - PI / 2.0;
                        centre + vec2(t.cos(), t.sin()) * r
                    })
                    .collect();
                let fill = if k == 0 {
                    look.body
                } else {
                    crate::theme::mix(look.body, Color32::BLACK, 0.12 * k as f32)
                };
                painter.add(Shape::convex_polygon(points.clone(), fill, look.edge));
                if k > 0 {
                    for point in points {
                        painter.line_segment([centre, point], Stroke::new(0.7, look.accent));
                    }
                }
            }
        }
        C::ViewCube => {
            // The view cube, the face to look from in the accent.
            let mut scene = metal_scene(&look);
            metal(
                &mut scene,
                &look,
                Vec3::new(-1.0, 0.0, -1.0),
                Vec3::new(1.0, 2.0, 1.0),
            );
            scene.layer = 1.0;
            scene.mark(
                vec![
                    Vec3::new(-1.0, 2.01, -1.0),
                    Vec3::new(1.0, 2.01, -1.0),
                    Vec3::new(1.0, 2.01, 1.0),
                    Vec3::new(-1.0, 2.01, 1.0),
                ],
                Vec3::new(0.0, 1.0, 0.0),
                look.accent,
            );
            scene.paint(painter, frame.rect(0.16, 0.16, 0.84, 1.0));
            thin(
                painter,
                &[frame.at(0.5, 0.02), frame.at(0.5, 0.26)],
                look.accent,
                1.6,
                true,
            );
        }
        C::Wind => {
            // Gusts blowing across, curling at their ends.
            for (k, (y, length)) in [(0.24, 0.8), (0.5, 0.94), (0.76, 0.6)]
                .into_iter()
                .enumerate()
            {
                let start = 0.04;
                let end = start + length;
                let mut points: Vec<Pos2> = vec![frame.at(start, y), frame.at(end - 0.1, y)];
                let curl = frame.at(end - 0.1, y - 0.09);
                let r = frame.len(0.09);
                for i in 0..=10 {
                    let t = PI / 2.0 - 1.5 * PI * i as f32 / 10.0;
                    points.push(curl + vec2(t.cos(), t.sin()) * r);
                }
                let color = if k == 1 { look.accent } else { look.line };
                thin(painter, &points, color, 1.7, false);
            }
        }
        C::Grid => {
            // A grid over the ground, a part snapped to it.
            let mut scene = metal_scene(&look);
            tinted(
                &mut scene,
                &look,
                Vec3::new(-1.8, -0.2, -1.8),
                Vec3::new(1.8, 0.0, 1.8),
                crate::theme::mix(look.body, Color32::BLACK, 0.35),
            );
            scene.layer = 1.0;
            for k in 0..=4 {
                let a = -1.8 + 0.9 * k as f32;
                let stroke = Stroke::new(1.0, look.accent);
                scene.line(
                    vec![Vec3::new(a, 0.02, -1.8), Vec3::new(a, 0.02, 1.8)],
                    stroke,
                );
                scene.line(
                    vec![Vec3::new(-1.8, 0.02, a), Vec3::new(1.8, 0.02, a)],
                    stroke,
                );
            }
            scene.layer = 2.0;
            metal(
                &mut scene,
                &look,
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.9, 0.7, 0.9),
            );
            scene.paint(painter, rect);
        }
        C::Overlays => {
            // Layers drawn over the scene, the top one in the accent.
            let mut scene = metal_scene(&look);
            for (k, color) in [look.body, look.body, look.accent].into_iter().enumerate() {
                let y = k as f32 * 0.55;
                scene.layer = k as f32;
                let fill = if k == 2 {
                    crate::theme::mix(look.body, color, 0.7)
                } else {
                    color
                };
                tinted(
                    &mut scene,
                    &look,
                    Vec3::new(-1.4, y, -1.4),
                    Vec3::new(1.4, y + 0.16, 1.4),
                    fill,
                );
            }
            scene.paint(painter, rect);
        }
        C::ViewMode => {
            // How the scene is shown: a part half solid, half wireframe,
            // and an eye looking at it.
            let mut scene = metal_scene(&look);
            let (low, high) = (Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 1.8, 1.0));
            metal(&mut scene, &look, low, Vec3::new(0.0, 1.8, 1.0));
            scene.layer = 1.0;
            box_edges(&mut scene, low, high, Stroke::new(1.2, look.accent), false);
            scene.paint(painter, frame.rect(0.2, 0.28, 1.0, 1.0));
            eye(painter, &look, frame.at(0.24, 0.2), frame.len(0.22));
        }
        C::Network => {
            // The game played over a network: a server and a player's
            // screen, packets travelling between them, one held up.
            let server = frame.rect(0.0, 0.18, 0.26, 0.92);
            for k in 0..3 {
                let h = server.height() / 3.0;
                let unit = Rect::from_min_size(
                    server.min + vec2(0.0, h * k as f32),
                    vec2(server.width(), h - 0.8),
                );
                plate(painter, &look, unit, look.body);
                painter.circle_filled(unit.right_center() - vec2(2.4, 0.0), 1.1, look.accent);
            }
            let screen = frame.rect(0.66, 0.24, 1.0, 0.68);
            plate(painter, &look, screen, look.body);
            painter.rect_filled(screen.shrink(1.6), 0.5, look.glass);
            let foot = frame.at(0.83, 0.68);
            painter.add(Shape::convex_polygon(
                vec![
                    foot - vec2(1.2, 0.0),
                    foot + vec2(1.2, 0.0),
                    foot + vec2(3.0, frame.len(0.14)),
                    foot + vec2(-3.0, frame.len(0.14)),
                ],
                dark(&look),
                look.edge,
            ));
            let (from, to) = (frame.at(0.3, 0.5), frame.at(0.62, 0.5));
            painter.line_segment([from, to], Stroke::new(1.0, look.line.gamma_multiply(0.6)));
            for (t, lit) in [(0.15, false), (0.5, true), (0.85, false)] {
                let at = from.lerp(to, t);
                if lit {
                    painter.circle(at, 2.2, look.accent, look.edge);
                } else {
                    painter.circle_filled(at, 1.4, look.line);
                }
            }
        }
        C::PauseOnErrors => {
            // A script error stops the game: a warning sign and a pause badge.
            let (top, left, right) = (
                frame.at(0.42, 0.04),
                frame.at(0.0, 0.86),
                frame.at(0.84, 0.86),
            );
            extrude(
                painter,
                &[top, right, left],
                vec2(frame.len(0.06), frame.len(0.1)),
                dark(&look),
                look.edge,
            );
            painter.add(Shape::convex_polygon(
                vec![top, right, left],
                look.body,
                look.edge,
            ));
            painter.line_segment(
                [top + vec2(0.0, 2.0), top.lerp(left, 0.2) + vec2(1.0, 0.0)],
                look.shine,
            );
            let ink = Stroke::new(2.2, dark(&look));
            painter.line_segment([frame.at(0.42, 0.34), frame.at(0.42, 0.6)], ink);
            painter.circle_filled(frame.at(0.42, 0.72), 1.3, dark(&look));
            let badge = frame.at(0.8, 0.74);
            let r = frame.len(0.22);
            painter.circle(badge, r, look.accent, look.edge);
            for dx in [-0.32, 0.32] {
                painter.line_segment(
                    [
                        badge + vec2(dx * r, -r * 0.45),
                        badge + vec2(dx * r, r * 0.45),
                    ],
                    Stroke::new(1.6, WHITE),
                );
            }
        }
    }
}

/// An eye `size` wide at `centre`, its iris in the accent.
fn eye(painter: &Painter, look: &Look, centre: Pos2, size: f32) {
    let lid = |sign: f32| -> Vec<Pos2> {
        (0..=12)
            .map(|k| {
                let t = k as f32 / 12.0;
                centre + vec2((t - 0.5) * 2.0 * size, sign * (PI * t).sin() * size * 0.6)
            })
            .collect()
    };
    let mut outline = lid(-1.0);
    outline.extend(lid(1.0).into_iter().rev());
    painter.add(Shape::convex_polygon(outline.clone(), WHITE, look.edge));
    painter.circle(centre, size * 0.42, look.accent, look.edge);
    painter.circle_filled(centre, size * 0.16, look.edge.color);
}
