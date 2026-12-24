//! Pictures on the Floor Plan panel's option buttons: each door, window
//! and opening preset drawn as it looks from outside (its leaves, glass,
//! panes and how it opens), each stair shape seen from above, and each
//! roof shape seen from the front left, so a choice shows what it makes
//! before it's clicked. They're drawn from the presets' own settings, so
//! a new preset gets its picture without a drawing of its own.

use axcenity_procedural::floor_plan::{
    DoorOperation, OpeningKind, Preset, RoofShape, StairShape, WindowType,
};

use super::*;

/// Points across and up a button's picture.
const PICTURE: egui::Vec2 = egui::vec2(46.0, 38.0);

/// A button with a picture over its name, lit when `on`.
fn tile(
    ui: &mut egui::Ui,
    on: bool,
    name: &str,
    draw: impl FnOnce(&egui::Painter, egui::Rect, egui::Stroke, egui::Color32),
) -> egui::Response {
    let colors = theme::palette(ui.ctx());
    let font = egui::FontId::proportional(10.5);
    let galley = ui
        .painter()
        .layout_no_wrap(name.to_owned(), font, colors.text);
    let width = galley.size().x.max(PICTURE.x) + 10.0;
    let size = egui::vec2(width, PICTURE.y + galley.size().y + 10.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let fill = if on {
        colors.accent_soft
    } else if response.hovered() {
        colors.control_hover
    } else {
        colors.control
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, fill);
    if on {
        painter.rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(1.5, colors.accent),
            egui::StrokeKind::Inside,
        );
    }
    let picture = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, rect.min.y + 4.0 + PICTURE.y / 2.0),
        PICTURE,
    );
    let ink = if on { colors.accent_text } else { colors.text };
    draw(
        &painter,
        picture,
        egui::Stroke::new(1.2, ink),
        colors.accent,
    );
    painter.galley(
        egui::pos2(rect.center().x - galley.size().x / 2.0, picture.max.y + 3.0),
        galley,
        ink,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A preset's button: a door, window or opening drawn as it looks.
pub(crate) fn preset_button(ui: &mut egui::Ui, on: bool, preset: &Preset) -> egui::Response {
    tile(ui, on, preset.name, |painter, rect, stroke, glass| {
        draw_preset(painter, rect, stroke, glass, preset);
    })
}

/// A stair shape's button: the stairs seen from above.
pub(crate) fn stair_button(
    ui: &mut egui::Ui,
    on: bool,
    shape: StairShape,
    label: &str,
    turn_left: bool,
) -> egui::Response {
    tile(ui, on, label, |painter, rect, stroke, _| {
        draw_stairs(painter, rect, stroke, shape, turn_left);
    })
}

/// A roof shape's button: a small house under that roof.
pub(crate) fn roof_button(ui: &mut egui::Ui, on: bool, shape: RoofShape) -> egui::Response {
    tile(ui, on, shape.label(), |painter, rect, stroke, _| {
        draw_roof(painter, rect, stroke, shape);
    })
}

/// `preset` from outside, fitted into `rect` by its width and height,
/// standing on the rect's bottom (a window on its sill).
pub(crate) fn draw_preset(
    painter: &egui::Painter,
    rect: egui::Rect,
    stroke: egui::Stroke,
    glass: egui::Color32,
    preset: &Preset,
) {
    let floor_to_top = (preset.sill + preset.height).max(0.1);
    let scale = (rect.width() / preset.width.max(0.1)).min(rect.height() / floor_to_top);
    let size = egui::vec2(preset.width * scale, preset.height * scale);
    let bottom = rect.max.y - preset.sill * scale;
    let frame = egui::Rect::from_min_max(
        egui::pos2(rect.center().x - size.x / 2.0, bottom - size.y),
        egui::pos2(rect.center().x + size.x / 2.0, bottom),
    );
    let glass_fill = glass.gamma_multiply(0.35);
    let thin = egui::Stroke::new(stroke.width * 0.7, stroke.color);
    // The floor line, so a window reads as standing off it.
    painter.line_segment(
        [
            egui::pos2(rect.min.x, rect.max.y),
            egui::pos2(rect.max.x, rect.max.y),
        ],
        thin,
    );
    // A door with no leaf (a doorway) is drawn as its frame round a
    // hole.
    let kind = if preset.kind == OpeningKind::Door && preset.leaves == 0 {
        None
    } else {
        Some(preset.kind)
    };
    match kind {
        None => {
            painter.rect_stroke(frame, 0.0, stroke, egui::StrokeKind::Middle);
            painter.rect_stroke(
                frame.shrink(2.5).translate(egui::vec2(0.0, 2.5)),
                0.0,
                thin,
                egui::StrokeKind::Middle,
            );
        }
        Some(OpeningKind::Opening) => {
            // Just the hole: its edges, dashed across the top.
            painter.line_segment([frame.left_bottom(), frame.left_top()], stroke);
            painter.line_segment([frame.right_bottom(), frame.right_top()], stroke);
            painter.extend(egui::Shape::dashed_line(
                &[frame.left_top(), frame.right_top()],
                thin,
                3.0,
                2.0,
            ));
        }
        Some(OpeningKind::Window) => {
            painter.rect_filled(frame, 0.0, glass_fill);
            painter.rect_stroke(frame, 0.0, stroke, egui::StrokeKind::Middle);
            window_sashes(painter, frame, stroke, thin, preset);
        }
        Some(OpeningKind::Door) => {
            painter.rect_stroke(frame, 0.0, stroke, egui::StrokeKind::Middle);
            match preset.operation {
                DoorOperation::RollUp => {
                    // A curtain of slats.
                    let slats = 6;
                    for i in 1..slats {
                        let y = frame.min.y + frame.height() * i as f32 / slats as f32;
                        painter.line_segment(
                            [egui::pos2(frame.min.x, y), egui::pos2(frame.max.x, y)],
                            thin,
                        );
                    }
                }
                operation => {
                    let leaves = preset.leaves.max(1) as usize;
                    for i in 0..leaves {
                        let x0 = frame.min.x + frame.width() * i as f32 / leaves as f32;
                        let x1 = frame.min.x + frame.width() * (i + 1) as f32 / leaves as f32;
                        let leaf = egui::Rect::from_min_max(
                            egui::pos2(x0, frame.min.y),
                            egui::pos2(x1, frame.max.y),
                        );
                        door_leaf(painter, leaf, thin, glass_fill, preset);
                        if i > 0 {
                            painter.line_segment([leaf.left_top(), leaf.left_bottom()], stroke);
                        }
                        // A handle, by the meeting edge or the side away
                        // from the hinge.
                        let handle_x = if leaves == 1 {
                            leaf.max.x - leaf.width() * 0.14
                        } else if i == 0 {
                            leaf.max.x - leaf.width() * 0.12
                        } else {
                            leaf.min.x + leaf.width() * 0.12
                        };
                        painter.circle_filled(
                            egui::pos2(handle_x, leaf.center().y + leaf.height() * 0.05),
                            1.4,
                            stroke.color,
                        );
                    }
                    if operation == DoorOperation::Sliding {
                        sliding_arrows(painter, frame, thin);
                    }
                }
            }
        }
    }
}

/// A door leaf: glass panes when glazed, two raised panels when not.
fn door_leaf(
    painter: &egui::Painter,
    leaf: egui::Rect,
    thin: egui::Stroke,
    glass: egui::Color32,
    preset: &Preset,
) {
    let inset = (leaf.width() * 0.16).max(2.0);
    if preset.glazed {
        let pane = egui::Rect::from_min_max(
            leaf.min + egui::vec2(inset, inset),
            leaf.max - egui::vec2(inset, inset * 1.6),
        );
        painter.rect_filled(pane, 0.0, glass);
        painter.rect_stroke(pane, 0.0, thin, egui::StrokeKind::Middle);
        grid(painter, pane, preset.panes, thin);
    } else {
        let gap = inset * 0.7;
        let middle = leaf.min.y + leaf.height() * 0.45;
        for (top, bottom) in [
            (leaf.min.y + inset, middle - gap / 2.0),
            (middle + gap / 2.0, leaf.max.y - inset),
        ] {
            let panel = egui::Rect::from_min_max(
                egui::pos2(leaf.min.x + inset, top),
                egui::pos2(leaf.max.x - inset, bottom),
            );
            painter.rect_stroke(panel, 0.0, thin, egui::StrokeKind::Middle);
        }
    }
}

/// A window's sashes and their panes, and a mark for how it opens.
fn window_sashes(
    painter: &egui::Painter,
    frame: egui::Rect,
    stroke: egui::Stroke,
    thin: egui::Stroke,
    preset: &Preset,
) {
    match preset.window {
        WindowType::DoubleHung => {
            // Two sashes, one over the other, each with half the panes.
            let middle = frame.center().y;
            painter.line_segment(
                [
                    egui::pos2(frame.min.x, middle),
                    egui::pos2(frame.max.x, middle),
                ],
                stroke,
            );
            let rows = (preset.panes.1 / 2).max(1);
            for half in [
                egui::Rect::from_min_max(frame.min, egui::pos2(frame.max.x, middle)),
                egui::Rect::from_min_max(egui::pos2(frame.min.x, middle), frame.max),
            ] {
                grid(painter, half, (preset.panes.0, rows), thin);
            }
            // Up and down.
            let x = frame.max.x + 3.5;
            arrow(
                painter,
                egui::pos2(x, middle),
                egui::vec2(0.0, -1.0),
                5.0,
                thin,
            );
            arrow(
                painter,
                egui::pos2(x, middle),
                egui::vec2(0.0, 1.0),
                5.0,
                thin,
            );
        }
        WindowType::Sliding => {
            let middle = frame.center().x;
            painter.line_segment(
                [
                    egui::pos2(middle, frame.min.y),
                    egui::pos2(middle, frame.max.y),
                ],
                stroke,
            );
            sliding_arrows(painter, frame, thin);
        }
        WindowType::Casement => {
            let leaves = preset.leaves.max(1) as usize;
            for i in 0..leaves {
                let x0 = frame.min.x + frame.width() * i as f32 / leaves as f32;
                let x1 = frame.min.x + frame.width() * (i + 1) as f32 / leaves as f32;
                let sash = egui::Rect::from_min_max(
                    egui::pos2(x0, frame.min.y),
                    egui::pos2(x1, frame.max.y),
                );
                if i > 0 {
                    painter.line_segment([sash.left_top(), sash.left_bottom()], stroke);
                }
                grid(painter, sash, preset.panes, thin);
                // The swing mark: from the free side's corners to the
                // middle of the hinged side.
                let (hinge, free) = if i == 0 && leaves > 1 || leaves == 1 {
                    (sash.min.x, sash.max.x)
                } else {
                    (sash.max.x, sash.min.x)
                };
                let hinge = egui::pos2(hinge, sash.center().y);
                let marks = [
                    egui::pos2(free, sash.min.y),
                    hinge,
                    egui::pos2(free, sash.max.y),
                ];
                painter.extend(egui::Shape::dashed_line(&marks, thin, 2.5, 2.0));
            }
        }
        WindowType::Awning => {
            grid(painter, frame, preset.panes, thin);
            // Hinged at the top: the mark points up to it.
            let marks = [
                frame.left_bottom(),
                egui::pos2(frame.center().x, frame.min.y),
                frame.right_bottom(),
            ];
            painter.extend(egui::Shape::dashed_line(&marks, thin, 2.5, 2.0));
        }
        WindowType::Fixed => grid(painter, frame, preset.panes, thin),
    }
}

/// Muntins dividing `rect` into `panes` (across, up).
fn grid(painter: &egui::Painter, rect: egui::Rect, (across, up): (u32, u32), thin: egui::Stroke) {
    for i in 1..across.max(1) {
        let x = rect.min.x + rect.width() * i as f32 / across as f32;
        painter.line_segment([egui::pos2(x, rect.min.y), egui::pos2(x, rect.max.y)], thin);
    }
    for i in 1..up.max(1) {
        let y = rect.min.y + rect.height() * i as f32 / up as f32;
        painter.line_segment([egui::pos2(rect.min.x, y), egui::pos2(rect.max.x, y)], thin);
    }
}

/// Arrows left and right under `frame`: it slides.
fn sliding_arrows(painter: &egui::Painter, frame: egui::Rect, thin: egui::Stroke) {
    let y = frame.center().y;
    let middle = frame.center().x;
    let reach = frame.width() * 0.3;
    arrow(
        painter,
        egui::pos2(middle, y),
        egui::vec2(-1.0, 0.0),
        reach,
        thin,
    );
    arrow(
        painter,
        egui::pos2(middle, y),
        egui::vec2(1.0, 0.0),
        reach,
        thin,
    );
}

fn arrow(
    painter: &egui::Painter,
    from: egui::Pos2,
    direction: egui::Vec2,
    length: f32,
    stroke: egui::Stroke,
) {
    let tip = from + direction * length;
    let side = egui::vec2(-direction.y, direction.x);
    painter.line_segment([from, tip], stroke);
    painter.line_segment([tip, tip - direction * 3.0 + side * 2.2], stroke);
    painter.line_segment([tip, tip - direction * 3.0 - side * 2.2], stroke);
}

/// Stairs seen from above: their treads, the landing where they turn and
/// an arrow up, turning as `turn_left` says.
pub(crate) fn draw_stairs(
    painter: &egui::Painter,
    rect: egui::Rect,
    stroke: egui::Stroke,
    shape: StairShape,
    turn_left: bool,
) {
    let thin = egui::Stroke::new(stroke.width * 0.7, stroke.color);
    // Drawn going up the picture, turning right; a left turn mirrors it.
    let mirror = |p: egui::Pos2| {
        if turn_left {
            egui::pos2(rect.center().x * 2.0 - p.x, p.y)
        } else {
            p
        }
    };
    let at = |x: f32, y: f32| {
        mirror(egui::pos2(
            rect.min.x + rect.width() * x,
            rect.min.y + rect.height() * y,
        ))
    };
    let flight = |from: (f32, f32), to: (f32, f32), across: f32, steps: usize, vertical: bool| {
        // A flight from `from` to `to` (fractions of the picture), `across`
        // wide, with its treads.
        let (x0, y0, x1, y1) = if vertical {
            (from.0 - across / 2.0, from.1, from.0 + across / 2.0, to.1)
        } else {
            (from.0, from.1 - across / 2.0, to.0, from.1 + across / 2.0)
        };
        let corners = [at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1)];
        painter.add(egui::Shape::closed_line(corners.to_vec(), stroke));
        for i in 1..steps {
            let t = i as f32 / steps as f32;
            let line = if vertical {
                let y = y0 + (y1 - y0) * t;
                [at(x0, y), at(x1, y)]
            } else {
                let x = x0 + (x1 - x0) * t;
                [at(x, y0), at(x, y1)]
            };
            painter.line_segment(line, thin);
        }
    };
    let path = |points: &[(f32, f32)]| {
        let points: Vec<egui::Pos2> = points.iter().map(|&(x, y)| at(x, y)).collect();
        painter.add(egui::Shape::line(points.clone(), thin));
        if let [.., a, b] = points.as_slice() {
            let d = (*b - *a).normalized();
            let side = egui::vec2(-d.y, d.x);
            painter.line_segment([*b, *b - d * 3.5 + side * 2.5], thin);
            painter.line_segment([*b, *b - d * 3.5 - side * 2.5], thin);
        }
    };
    match shape {
        StairShape::Straight => {
            flight((0.5, 0.98), (0.5, 0.02), 0.4, 8, true);
            path(&[(0.5, 0.9), (0.5, 0.1)]);
        }
        StairShape::L => {
            // Up the left, a square landing at the top left, then right.
            flight((0.25, 0.98), (0.25, 0.42), 0.36, 4, true);
            let landing = [
                at(0.07, 0.42),
                at(0.43, 0.42),
                at(0.43, 0.02),
                at(0.07, 0.02),
            ];
            painter.add(egui::Shape::closed_line(landing.to_vec(), stroke));
            flight((0.43, 0.22), (0.98, 0.22), 0.4, 4, false);
            path(&[(0.25, 0.9), (0.25, 0.22), (0.9, 0.22)]);
        }
        StairShape::U => {
            // Up the left, a landing across the top, back down the right.
            flight((0.27, 0.98), (0.27, 0.36), 0.4, 4, true);
            let landing = [
                at(0.07, 0.36),
                at(0.93, 0.36),
                at(0.93, 0.02),
                at(0.07, 0.02),
            ];
            painter.add(egui::Shape::closed_line(landing.to_vec(), stroke));
            flight((0.73, 0.36), (0.73, 0.98), 0.4, 4, true);
            path(&[(0.27, 0.9), (0.27, 0.19), (0.73, 0.19), (0.73, 0.9)]);
        }
        StairShape::Spiral => {
            let centre = rect.center();
            let radius = rect.height().min(rect.width()) * 0.48;
            painter.circle_stroke(centre, radius, stroke);
            painter.circle_filled(centre, 2.0, stroke.color);
            for i in 0..10 {
                let angle = i as f32 / 10.0 * std::f32::consts::TAU;
                let edge = centre + egui::vec2(angle.cos(), angle.sin()) * radius;
                painter.line_segment([centre, mirror(edge)], thin);
            }
        }
        #[allow(unreachable_patterns)]
        _ => {
            painter.rect_stroke(rect.shrink(4.0), 0.0, stroke, egui::StrokeKind::Middle);
        }
    }
}

/// A small house under `shape`, seen from the front left: its front and
/// side walls and the roof over them.
pub(crate) fn draw_roof(
    painter: &egui::Painter,
    rect: egui::Rect,
    stroke: egui::Stroke,
    shape: RoofShape,
) {
    let thin = egui::Stroke::new(stroke.width * 0.7, stroke.color);
    let p = |x: f32, y: f32| {
        egui::pos2(
            rect.min.x + rect.width() * x,
            rect.min.y + rect.height() * y,
        )
    };
    // The walls: a front face and a side face going back to the right.
    let (fl, fr, sr) = (0.06, 0.58, 0.94);
    let (eave, ground, back) = (0.55, 0.98, 0.14);
    let wall = |points: [egui::Pos2; 4]| {
        painter.add(egui::Shape::closed_line(points.to_vec(), thin));
    };
    wall([p(fl, eave), p(fr, eave), p(fr, ground), p(fl, ground)]);
    wall([
        p(fr, eave),
        p(sr, eave - back),
        p(sr, ground - back),
        p(fr, ground),
    ]);
    let roof = |points: &[egui::Pos2]| {
        painter.add(egui::Shape::closed_line(points.to_vec(), stroke));
    };
    match shape {
        RoofShape::Flat => {
            let lift = 0.07;
            roof(&[
                p(fl - 0.03, eave),
                p(fr + 0.02, eave),
                p(sr + 0.03, eave - back),
                p(sr + 0.03, eave - back - lift),
                p(fr + 0.02, eave - lift),
                p(fl - 0.03, eave - lift),
            ]);
            painter.line_segment([p(fr + 0.02, eave), p(fr + 0.02, eave - lift)], thin);
        }
        RoofShape::Shed => {
            // One slope rising from the front to the back.
            let high = 0.12;
            roof(&[
                p(fl - 0.03, eave),
                p(fr + 0.02, eave),
                p(sr + 0.03, high),
                p(fl + (sr - fr) - 0.03, high - 0.0),
            ]);
        }
        RoofShape::Gable => {
            // The ridge runs back over the side; the front is a gable.
            let peak = 0.12;
            let mid = (fl + fr) / 2.0;
            roof(&[
                p(fl - 0.04, eave + 0.02),
                p(mid, peak),
                p(fr + 0.04, eave + 0.02),
            ]);
            roof(&[
                p(mid, peak),
                p(mid + (sr - fr), peak - back),
                p(sr + 0.04, eave - back + 0.02),
                p(fr + 0.04, eave + 0.02),
            ]);
        }
        RoofShape::Hip => {
            // Every side slopes in to a short ridge.
            let peak = 0.18;
            let (r0, r1) = (0.36, 0.68);
            roof(&[
                p(fl - 0.04, eave + 0.02),
                p(r0, peak),
                p(r1, peak - back * 0.5),
                p(fr + 0.04, eave + 0.02),
            ]);
            roof(&[
                p(fr + 0.04, eave + 0.02),
                p(r1, peak - back * 0.5),
                p(sr + 0.04, eave - back + 0.02),
            ]);
        }
        RoofShape::Gambrel => {
            // A gable whose sides bend: steep low slopes, shallow upper ones.
            let (peak, knee, d) = (0.12, 0.32, sr - fr);
            let mid = (fl + fr) / 2.0;
            let (kl, kr) = (fl + 0.06, fr - 0.06);
            roof(&[
                p(fl - 0.04, eave + 0.02),
                p(kl, knee),
                p(mid, peak),
                p(kr, knee),
                p(fr + 0.04, eave + 0.02),
            ]);
            roof(&[
                p(mid, peak),
                p(mid + d, peak - back),
                p(kr + d, knee - back),
                p(kr, knee),
            ]);
            roof(&[
                p(kr, knee),
                p(kr + d, knee - back),
                p(sr + 0.04, eave - back + 0.02),
                p(fr + 0.04, eave + 0.02),
            ]);
        }
        RoofShape::Mansard => {
            // Steep sides all round under a low, nearly flat top.
            let (top, rise) = (0.3, 0.04);
            let (l, r, s) = (fl + 0.06, fr - 0.04, sr - 0.06);
            roof(&[
                p(fl - 0.04, eave + 0.02),
                p(l, top),
                p(r, top),
                p(fr + 0.04, eave + 0.02),
            ]);
            roof(&[
                p(fr + 0.04, eave + 0.02),
                p(r, top),
                p(s, top - back),
                p(sr + 0.04, eave - back + 0.02),
            ]);
            roof(&[
                p(l, top),
                p(l + 0.1, top - rise - back * 0.5),
                p(s - 0.1, top - rise - back * 0.5),
                p(s, top - back),
                p(r, top),
            ]);
        }
        RoofShape::Saltbox => {
            // A gable with its ridge off centre: a short steep slope on
            // one side and a long shallow one on the other.
            let peak = 0.2;
            let ridge = fl + (fr - fl) * 0.66;
            roof(&[
                p(fl - 0.04, eave + 0.02),
                p(ridge, peak),
                p(fr + 0.04, eave + 0.02),
            ]);
            roof(&[
                p(ridge, peak),
                p(ridge + (sr - fr), peak - back),
                p(sr + 0.04, eave - back + 0.02),
                p(fr + 0.04, eave + 0.02),
            ]);
        }
        RoofShape::DutchGable => {
            // A hip roof with a small gable standing on top of each end.
            let (step, peak, d) = (0.34, 0.14, sr - fr);
            let mid = (fl + fr) / 2.0;
            let (gl, gr) = (mid - 0.1, mid + 0.1);
            roof(&[
                p(fl - 0.04, eave + 0.02),
                p(gl, step),
                p(gr, step),
                p(fr + 0.04, eave + 0.02),
            ]);
            painter.add(egui::Shape::closed_line(
                vec![p(gl, step), p(mid, peak), p(gr, step)],
                thin,
            ));
            roof(&[
                p(fr + 0.04, eave + 0.02),
                p(gr, step),
                p(mid, peak),
                p(mid + d * 0.85, peak - back * 0.85),
                p(sr + 0.04, eave - back + 0.02),
            ]);
        }
        RoofShape::ClippedGable => {
            // A gable whose peak is cut back by a small hip.
            let (clip, peak) = (0.22, 0.13);
            let mid = (fl + fr) / 2.0;
            let (cl, cr, top) = (mid - 0.08, mid + 0.08, mid + 0.04);
            roof(&[
                p(fl - 0.04, eave + 0.02),
                p(cl, clip),
                p(cr, clip),
                p(fr + 0.04, eave + 0.02),
            ]);
            roof(&[p(cl, clip), p(top, peak), p(cr, clip)]);
            roof(&[
                p(fr + 0.04, eave + 0.02),
                p(cr, clip),
                p(top, peak),
                p(top + (sr - fr), peak - back),
                p(sr + 0.04, eave - back + 0.02),
            ]);
        }
        RoofShape::Pyramid => {
            // Every side slopes in to one point over the middle.
            let apex = p((fl + sr) / 2.0, 0.1);
            roof(&[p(fl - 0.04, eave + 0.02), apex, p(fr + 0.04, eave + 0.02)]);
            roof(&[
                p(fr + 0.04, eave + 0.02),
                apex,
                p(sr + 0.04, eave - back + 0.02),
            ]);
        }
    }
}
