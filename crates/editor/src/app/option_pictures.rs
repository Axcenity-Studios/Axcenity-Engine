//! Pictures on the Floor Plan panel's option buttons, in the look of
//! Paul's icon sheet: coloured drawings on rounded cards. Doors are wood
//! with brass handles (plain hinged ones stand ajar, to show they swing),
//! windows have light frames, blue glass and a sill, openings are holes in
//! a grey wall, and stairs and roofs are small 3D views from the front
//! right. They're drawn from the presets' and shapes' own settings, so a
//! new preset gets its picture without a drawing of its own.

use axcenity_procedural::floor_plan::{
    DoorOperation, OpeningKind, Preset, RoofShape, StairShape, WindowType,
};
use axcenity_render::glam::Vec3;
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

use super::*;

/// Points across and up a button's picture.
pub(super) const PICTURE: egui::Vec2 = egui::vec2(56.0, 44.0);

// The pictures' own colours: they're illustrations, the same in either
// theme, outlined so they read on a light card too.
pub(super) const INK: Color32 = Color32::from_rgb(40, 45, 52);
pub(super) const WOOD: Color32 = Color32::from_rgb(176, 122, 78);
pub(super) const WOOD_DARK: Color32 = Color32::from_rgb(128, 86, 52);
pub(super) const WOOD_LIGHT: Color32 = Color32::from_rgb(196, 144, 98);
pub(super) const TRIM: Color32 = Color32::from_rgb(226, 230, 235);
pub(super) const TRIM_SHADE: Color32 = Color32::from_rgb(170, 178, 188);
pub(super) const GLASS_TOP: Color32 = Color32::from_rgb(186, 220, 240);
pub(super) const GLASS_BOTTOM: Color32 = Color32::from_rgb(112, 162, 204);
pub(super) const BRASS: Color32 = Color32::from_rgb(226, 188, 104);
pub(super) const WALL: Color32 = Color32::from_rgb(92, 99, 108);
pub(super) const HOLE: Color32 = Color32::from_rgb(38, 42, 48);
pub(super) const ARROW: Color32 = Color32::from_rgb(150, 160, 172);
pub(super) const HOUSE: Color32 = Color32::from_rgb(234, 236, 239);
pub(super) const ROOF: Color32 = Color32::from_rgb(92, 102, 118);
pub(super) const RAIL: Color32 = Color32::from_rgb(58, 62, 68);

/// Points across every option card: the same for all, so a row of them
/// lines up, with a long name wrapping onto a second line.
pub(super) const CARD_WIDTH: f32 = 76.0;

/// A card with a picture over its name, lit when `on`.
fn tile(
    ui: &mut egui::Ui,
    on: bool,
    name: &str,
    draw: impl FnOnce(&Painter, Rect, Color32),
) -> egui::Response {
    card(ui, on, name, PICTURE, CARD_WIDTH, draw)
}

/// A card `width` across with a picture of `picture`'s size over `name`,
/// lit when `on`; `draw` gets the picture's rect and the accent colour.
/// Every card is as tall as a two-line name, so cards side by side line
/// up whatever their names.
pub(super) fn card(
    ui: &mut egui::Ui,
    on: bool,
    name: &str,
    picture: egui::Vec2,
    width: f32,
    draw: impl FnOnce(&Painter, Rect, Color32),
) -> egui::Response {
    let colors = theme::palette(ui.ctx());
    let font = egui::FontId::proportional(theme::type_scale::CAPTION);
    let mut job = egui::text::LayoutJob::simple(
        name.to_owned(),
        font.clone(),
        Color32::PLACEHOLDER,
        width - 8.0,
    );
    job.halign = egui::Align::Center;
    let galley = ui.painter().layout_job(job);
    let two_lines = ui
        .painter()
        .layout_no_wrap("Ag\nAg".to_owned(), font, Color32::PLACEHOLDER)
        .size()
        .y;
    let size = vec2(width.max(picture.x + 8.0), picture.y + two_lines + 12.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let fill = if on {
        colors.accent_soft
    } else if response.hovered() {
        colors.control_hover
    } else {
        colors.control
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, fill);
    let (edge, weight) = if on {
        (colors.accent, 1.5)
    } else {
        (colors.border, 1.0)
    };
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(weight, edge),
        egui::StrokeKind::Inside,
    );
    let picture = Rect::from_center_size(
        pos2(rect.center().x, rect.min.y + 5.0 + picture.y / 2.0),
        picture,
    );
    draw(&painter, picture, colors.accent);
    let ink = if on { colors.accent_text } else { colors.text };
    // The name in the middle of the room for two lines, so one-line and
    // two-line names line up along the row.
    let top = picture.max.y + 3.0 + (two_lines - galley.size().y) / 2.0;
    painter.galley(pos2(rect.center().x, top), galley, ink);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A preset's button: a door, window or opening drawn as it looks.
pub(crate) fn preset_button(ui: &mut egui::Ui, on: bool, preset: &Preset) -> egui::Response {
    tile(ui, on, preset.name, |painter, rect, _| {
        draw_preset(painter, rect, preset);
    })
}

/// A stair shape's button: the stairs in 3D, an arrow going up them.
pub(crate) fn stair_button(
    ui: &mut egui::Ui,
    on: bool,
    shape: StairShape,
    label: &str,
    turn_left: bool,
) -> egui::Response {
    tile(ui, on, label, |painter, rect, accent| {
        draw_stairs(painter, rect, accent, shape, turn_left);
    })
}

/// A roof shape's button: a small house under that roof, in 3D.
pub(crate) fn roof_button(ui: &mut egui::Ui, on: bool, shape: RoofShape) -> egui::Response {
    tile(ui, on, shape.label(), |painter, rect, _| {
        draw_roof(painter, rect, shape);
    })
}

/// `preset` from outside, fitted into `rect`.
pub(crate) fn draw_preset(painter: &Painter, rect: Rect, preset: &Preset) {
    match preset.kind {
        OpeningKind::Door if preset.leaves == 0 => draw_doorway(painter, rect, preset),
        OpeningKind::Door => draw_door(painter, rect, preset),
        OpeningKind::Window => draw_window(painter, rect, preset),
        OpeningKind::Opening => draw_opening(painter, rect, preset),
    }
}

// ---------------------------------------------------------------- 2D parts

/// The largest rect of `width` by `height` (in any unit) inside `area`,
/// centred across it and standing on its bottom when `stand`, else centred.
pub(super) fn fit(area: Rect, width: f32, height: f32, stand: bool) -> Rect {
    let scale = (area.width() / width.max(0.01)).min(area.height() / height.max(0.01));
    let size = vec2(width * scale, height * scale);
    let y = if stand {
        area.max.y - size.y
    } else {
        area.center().y - size.y / 2.0
    };
    Rect::from_min_size(pos2(area.center().x - size.x / 2.0, y), size)
}

pub(super) fn outline() -> Stroke {
    Stroke::new(0.8, INK)
}

pub(super) fn block(painter: &Painter, rect: Rect, fill: Color32) {
    painter.rect_filled(rect, 0.0, fill);
    painter.rect_stroke(rect, 0.0, outline(), egui::StrokeKind::Middle);
}

fn quad(painter: &Painter, corners: [Pos2; 4], fill: Color32, stroke: Stroke) {
    painter.add(Shape::convex_polygon(corners.to_vec(), fill, stroke));
}

/// The point `u` across and `v` down the four-sided `corners` (top left,
/// top right, bottom right, bottom left), for drawing on a leaf that
/// stands ajar.
fn on_quad(corners: &[Pos2; 4], u: f32, v: f32) -> Pos2 {
    let top = corners[0].lerp(corners[1], u);
    let bottom = corners[3].lerp(corners[2], u);
    top.lerp(bottom, v)
}

fn inset_quad(corners: &[Pos2; 4], (u0, v0): (f32, f32), (u1, v1): (f32, f32)) -> [Pos2; 4] {
    [
        on_quad(corners, u0, v0),
        on_quad(corners, u1, v0),
        on_quad(corners, u1, v1),
        on_quad(corners, u0, v1),
    ]
}

/// Glass: light at the top, deeper below, with a shine across it.
pub(super) fn glass(painter: &Painter, corners: [Pos2; 4]) {
    let mut mesh = egui::Mesh::default();
    for (i, &at) in corners.iter().enumerate() {
        mesh.colored_vertex(at, if i < 2 { GLASS_TOP } else { GLASS_BOTTOM });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
    let shine = Stroke::new(1.2, Color32::from_white_alpha(110));
    painter.line_segment(
        [on_quad(&corners, 0.18, 0.62), on_quad(&corners, 0.5, 0.16)],
        shine,
    );
    painter.line_segment(
        [on_quad(&corners, 0.32, 0.7), on_quad(&corners, 0.6, 0.3)],
        Stroke::new(0.8, Color32::from_white_alpha(70)),
    );
    painter.add(Shape::closed_line(
        corners.to_vec(),
        Stroke::new(0.6, INK.gamma_multiply(0.8)),
    ));
}

pub(super) fn glass_rect(painter: &Painter, rect: Rect) {
    glass(
        painter,
        [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ],
    );
}

/// Muntins dividing `rect` into `panes` (across, up).
fn muntins(painter: &Painter, rect: Rect, (across, up): (u32, u32), width: f32) {
    let bar = Stroke::new(width, TRIM);
    for i in 1..across.max(1) {
        let x = rect.min.x + rect.width() * i as f32 / across as f32;
        painter.line_segment([pos2(x, rect.min.y), pos2(x, rect.max.y)], bar);
    }
    for i in 1..up.max(1) {
        let y = rect.min.y + rect.height() * i as f32 / up as f32;
        painter.line_segment([pos2(rect.min.x, y), pos2(rect.max.x, y)], bar);
    }
}

pub(super) fn arrow(painter: &Painter, from: Pos2, to: Pos2, stroke: Stroke) {
    painter.line_segment([from, to], stroke);
    head(painter, from, to, stroke);
}

pub(super) fn head(painter: &Painter, from: Pos2, to: Pos2, stroke: Stroke) {
    let d = (to - from).normalized();
    let side = vec2(-d.y, d.x);
    let size = 2.0 + stroke.width;
    painter.add(Shape::convex_polygon(
        vec![
            to + d * 1.0,
            to - d * size + side * size * 0.7,
            to - d * size - side * size * 0.7,
        ],
        stroke.color,
        Stroke::NONE,
    ));
}

/// A curved arrow round `centre`, from `start` to `end` (radians, y down).
fn turn_arrow(painter: &Painter, centre: Pos2, radius: f32, start: f32, end: f32) {
    let stroke = Stroke::new(1.0, ARROW);
    let points: Vec<Pos2> = (0..=10)
        .map(|i| {
            let a = start + (end - start) * i as f32 / 10.0;
            centre + vec2(a.cos(), a.sin()) * radius
        })
        .collect();
    painter.add(Shape::line(points.clone(), stroke));
    head(painter, points[8], points[10], stroke);
}

fn handle(painter: &Painter, at: Pos2, size: f32) {
    painter.circle_filled(at, size, BRASS);
    painter.circle_stroke(at, size, Stroke::new(0.5, WOOD_DARK));
}

// ------------------------------------------------------------------ doors

/// A door: its casing, then its leaves (ajar when plain and hinged), its
/// slats when it rolls up, or its glass panels when it slides.
pub(super) fn draw_door(painter: &Painter, area: Rect, preset: &Preset) {
    let hinged = preset.operation == DoorOperation::Hinged;
    let ajar = hinged && !preset.glazed;
    let leaves = preset.leaves.max(1) as f32;
    let leaf_width = preset.width / leaves;
    // A leaf ajar reaches out past the casing by about half its width, and
    // its free edge, nearer, looks a little taller.
    let reach = if ajar {
        leaf_width * 0.5 * leaves.min(2.0)
    } else {
        0.0
    };
    let lift = if ajar { preset.height * 0.05 } else { 0.0 };
    let casing = preset.height * 0.07;
    let whole = fit(
        area,
        preset.width + casing * 2.0 + reach,
        preset.height + casing + lift,
        true,
    );
    let unit = whole.height() / (preset.height + casing + lift);
    let t = casing * unit;
    // Where the opening sits: off to the left when one leaf swings out to
    // the right, in the middle when both do.
    let left = if ajar && preset.leaves < 2 {
        whole.min.x + t
    } else {
        whole.min.x + t + reach * unit / 2.0
    };
    let bottom = whole.max.y - lift * unit;
    let opening = Rect::from_min_max(
        pos2(left, bottom - preset.height * unit),
        pos2(left + preset.width * unit, bottom),
    );
    block(
        painter,
        Rect::from_min_max(
            opening.min - vec2(t, t),
            pos2(opening.max.x + t, opening.max.y),
        ),
        TRIM,
    );
    match preset.operation {
        DoorOperation::RollUp | DoorOperation::Sectional => garage(painter, opening),
        DoorOperation::Sliding => sliding_door(painter, opening, t),
        _ if ajar => {
            block(painter, opening, HOLE);
            let count = preset.leaves.max(1) as usize;
            for i in 0..count {
                // The only leaf hangs on the right; a pair on both sides.
                let right = count == 1 || i == 1;
                let hinge = if right { opening.max.x } else { opening.min.x };
                let out = if right { 1.0 } else { -1.0 } * leaf_width * 0.5 * unit;
                let rise = lift * unit;
                let corners = if right {
                    [
                        pos2(hinge, opening.min.y),
                        pos2(hinge + out, opening.min.y - rise),
                        pos2(hinge + out, opening.max.y + rise),
                        pos2(hinge, opening.max.y),
                    ]
                } else {
                    [
                        pos2(hinge + out, opening.min.y - rise),
                        pos2(hinge, opening.min.y),
                        pos2(hinge, opening.max.y),
                        pos2(hinge + out, opening.max.y + rise),
                    ]
                };
                quad(painter, corners, WOOD_LIGHT, outline());
                let panel = Stroke::new(0.7, WOOD_DARK);
                for (top, bottom) in [(0.08, 0.44), (0.52, 0.92)] {
                    let inner = inset_quad(&corners, (0.2, top), (0.8, bottom));
                    quad(painter, inner, WOOD, panel);
                }
                let free = if right { 0.84 } else { 0.16 };
                handle(painter, on_quad(&corners, free, 0.5), 1.4);
            }
        }
        _ => {
            let count = preset.leaves.max(1) as usize;
            // A pair of glazed doors is painted white; one door is wood.
            let (fill, edge) = if count > 1 {
                (TRIM, TRIM_SHADE)
            } else {
                (WOOD, WOOD_DARK)
            };
            for i in 0..count {
                let x0 = opening.min.x + opening.width() * i as f32 / count as f32;
                let x1 = opening.min.x + opening.width() * (i + 1) as f32 / count as f32;
                let leaf = Rect::from_min_max(pos2(x0, opening.min.y), pos2(x1, opening.max.y));
                block(painter, leaf, fill);
                let inset = (leaf.width() * 0.16).max(1.5);
                if preset.glazed {
                    let bottom = if count > 1 {
                        leaf.max.y - inset * 1.6
                    } else {
                        leaf.min.y + leaf.height() * 0.5
                    };
                    let pane = Rect::from_min_max(
                        leaf.min + vec2(inset, inset),
                        pos2(leaf.max.x - inset, bottom),
                    );
                    glass_rect(painter, pane);
                    let bars = if count > 1 { preset.panes } else { (1, 1) };
                    muntins(painter, pane, bars, (inset * 0.4).max(0.8));
                    if count == 1 {
                        let panel = Rect::from_min_max(
                            pos2(leaf.min.x + inset, bottom + inset),
                            leaf.max - vec2(inset, inset),
                        );
                        painter.rect_stroke(
                            panel,
                            0.0,
                            Stroke::new(0.7, edge),
                            egui::StrokeKind::Middle,
                        );
                    }
                } else {
                    for (top, bottom) in [(0.08, 0.44), (0.52, 0.92)] {
                        let panel = Rect::from_min_max(
                            pos2(leaf.min.x + inset, leaf.min.y + leaf.height() * top),
                            pos2(leaf.max.x - inset, leaf.min.y + leaf.height() * bottom),
                        );
                        painter.rect_stroke(
                            panel,
                            0.0,
                            Stroke::new(0.7, edge),
                            egui::StrokeKind::Middle,
                        );
                    }
                }
                let x = if count == 1 || i == 0 {
                    leaf.max.x - inset * 0.8
                } else {
                    leaf.min.x + inset * 0.8
                };
                handle(
                    painter,
                    pos2(x, leaf.center().y + leaf.height() * 0.04),
                    1.3,
                );
            }
        }
    }
}

/// A sectional garage door: white panels with a row of windows on top.
fn garage(painter: &Painter, door: Rect) {
    block(painter, door, TRIM);
    let rows = 4;
    let row = door.height() / rows as f32;
    for i in 1..rows {
        let y = door.min.y + row * i as f32;
        painter.line_segment(
            [pos2(door.min.x, y), pos2(door.max.x, y)],
            Stroke::new(0.8, TRIM_SHADE),
        );
    }
    let windows = 4;
    let gap = door.width() * 0.05;
    let each = (door.width() - gap * (windows + 1) as f32) / windows as f32;
    for i in 0..windows {
        let x = door.min.x + gap + (each + gap) * i as f32;
        glass_rect(
            painter,
            Rect::from_min_size(pos2(x, door.min.y + row * 0.25), vec2(each, row * 0.5)),
        );
    }
    // Its handle, low in the middle.
    painter.line_segment(
        [
            pos2(
                door.center().x - door.width() * 0.06,
                door.max.y - row * 0.45,
            ),
            pos2(
                door.center().x + door.width() * 0.06,
                door.max.y - row * 0.45,
            ),
        ],
        Stroke::new(1.0, RAIL),
    );
}

/// A sliding patio door: two glass panels in a white frame, one sliding.
fn sliding_door(painter: &Painter, frame: Rect, t: f32) {
    block(painter, frame, TRIM);
    let inner = frame.shrink(t * 0.6);
    let middle = inner.center().x;
    for half in [
        Rect::from_min_max(inner.min, pos2(middle - t * 0.3, inner.max.y)),
        Rect::from_min_max(pos2(middle + t * 0.3, inner.min.y), inner.max),
    ] {
        glass_rect(painter, half);
    }
    let y = inner.center().y;
    arrow(
        painter,
        pos2(inner.min.x + inner.width() * 0.12, y),
        pos2(middle - t * 1.2, y),
        Stroke::new(1.0, Color32::from_gray(70)),
    );
    painter.line_segment(
        [
            pos2(middle + t * 0.9, y - t * 1.4),
            pos2(middle + t * 0.9, y + t * 1.4),
        ],
        Stroke::new(1.2, RAIL),
    );
}

/// A doorway: a cased hole in a wall.
fn draw_doorway(painter: &Painter, area: Rect, preset: &Preset) {
    painter.rect_filled(area, 2.0, WALL);
    let casing = preset.height * 0.07;
    let whole = fit(
        area.shrink2(vec2(4.0, 0.0)).with_min_y(area.min.y + 4.0),
        preset.width + casing * 2.0,
        preset.height + casing,
        true,
    );
    let t = whole.height() * casing / (preset.height + casing);
    block(painter, whole, TRIM);
    let hole = Rect::from_min_max(whole.min + vec2(t, t), pos2(whole.max.x - t, whole.max.y));
    block(painter, hole, HOLE);
    // The jamb's depth, lit on one side.
    painter.line_segment(
        [hole.left_top(), hole.left_bottom()],
        Stroke::new(1.4, TRIM_SHADE),
    );
}

// ---------------------------------------------------------------- windows

/// A window: its frame, glass and muntins, how it opens, and its sill.
pub(super) fn draw_window(painter: &Painter, area: Rect, preset: &Preset) {
    let (w, h) = (preset.width, preset.height);
    let t = w.min(h) * 0.09;
    let sill = t * 1.2;
    // Room beside the frame for a sash that stands open or a mark.
    let (left, right, below) = match preset.window {
        WindowType::Casement => (w / preset.leaves.max(1) as f32 * 0.5, 0.0, 0.0),
        WindowType::DoubleHung => (0.0, w * 0.22, 0.0),
        WindowType::Awning => (w * 0.12, w * 0.22, h * 0.3),
        _ => (0.0, 0.0, 0.0),
    };
    let whole = fit(area, w + left + right + t, h + sill + below, false);
    let unit = whole.height() / (h + sill + below);
    let frame = Rect::from_min_size(
        pos2(whole.min.x + (left + t / 2.0) * unit, whole.min.y),
        vec2(w * unit, h * unit),
    );
    let t = t * unit;
    block(painter, frame, TRIM);
    // The sill, a little wider than the frame.
    block(
        painter,
        Rect::from_min_max(
            pos2(frame.min.x - t * 0.7, frame.max.y),
            pos2(frame.max.x + t * 0.7, frame.max.y + sill * unit * 0.8),
        ),
        TRIM,
    );
    let inner = frame.shrink(t);
    let bar = (t * 0.45).max(0.8);
    match preset.window {
        WindowType::Fixed => {
            glass_rect(painter, inner);
            muntins(painter, inner, preset.panes, bar);
        }
        WindowType::DoubleHung => {
            // Two sashes, one over the other, each with half the panes.
            glass_rect(painter, inner);
            let middle = inner.center().y;
            let rows = (preset.panes.1 / 2).max(1);
            for half in [
                Rect::from_min_max(inner.min, pos2(inner.max.x, middle)),
                Rect::from_min_max(pos2(inner.min.x, middle), inner.max),
            ] {
                muntins(painter, half, (preset.panes.0, rows), bar);
            }
            block(
                painter,
                Rect::from_center_size(
                    pos2(inner.center().x, middle),
                    vec2(frame.width(), t * 0.8),
                ),
                TRIM,
            );
            let x = frame.max.x + right * unit * 0.5;
            let reach = frame.height() * 0.3;
            let stroke = Stroke::new(1.0, ARROW);
            arrow(painter, pos2(x, middle), pos2(x, middle - reach), stroke);
            arrow(painter, pos2(x, middle), pos2(x, middle + reach), stroke);
        }
        WindowType::Sliding => {
            let middle = inner.center().x;
            for half in [
                Rect::from_min_max(inner.min, pos2(middle - t * 0.3, inner.max.y)),
                Rect::from_min_max(pos2(middle + t * 0.3, inner.min.y), inner.max),
            ] {
                glass_rect(painter, half);
            }
            let y = inner.center().y;
            arrow(
                painter,
                pos2(inner.min.x + inner.width() * 0.1, y),
                pos2(middle - t * 1.3, y),
                Stroke::new(1.0, Color32::from_gray(70)),
            );
        }
        WindowType::Casement => {
            // The first sash stands open on its hinges at the left; any
            // other is shut.
            let count = preset.leaves.max(1) as usize;
            let sash_width = inner.width() / count as f32;
            for i in 1..count {
                let x0 = inner.min.x + sash_width * i as f32;
                let sash =
                    Rect::from_min_max(pos2(x0, inner.min.y), pos2(x0 + sash_width, inner.max.y));
                glass_rect(painter, sash);
                painter.line_segment(
                    [sash.left_top(), sash.left_bottom()],
                    Stroke::new(bar, TRIM),
                );
            }
            let opened = Rect::from_min_max(inner.min, pos2(inner.min.x + sash_width, inner.max.y));
            block(painter, opened, HOLE);
            let hinge = frame.min.x;
            let out = left * unit;
            let rise = frame.height() * 0.06;
            let corners = [
                pos2(hinge - out, frame.min.y - rise),
                pos2(hinge, frame.min.y),
                pos2(hinge, frame.max.y),
                pos2(hinge - out, frame.max.y + rise),
            ];
            quad(painter, corners, TRIM, outline());
            glass(painter, inset_quad(&corners, (0.18, 0.1), (0.82, 0.9)));
            turn_arrow(painter, pos2(hinge, frame.center().y), out * 0.75, 0.6, 2.2);
        }
        WindowType::Awning => {
            // Hinged at the top, its bottom swung out and up toward you.
            block(painter, inner, HOLE);
            let lean = left * unit;
            let drop = below * unit;
            let corners = [
                inner.left_top(),
                inner.right_top(),
                pos2(
                    inner.max.x - lean,
                    inner.max.y - inner.height() * 0.15 + drop * 0.3,
                ),
                pos2(
                    inner.min.x - lean,
                    inner.max.y - inner.height() * 0.15 + drop * 0.3,
                ),
            ];
            quad(painter, corners, TRIM, outline());
            glass(painter, inset_quad(&corners, (0.1, 0.14), (0.9, 0.86)));
            turn_arrow(
                painter,
                pos2(frame.max.x, frame.min.y + frame.height() * 0.2),
                right * unit * 0.8,
                -0.6,
                1.0,
            );
        }
    }
}

// --------------------------------------------------------------- openings

/// An opening: a hole in a grey wall, its header dashed over it, and a
/// ledge when it stands off the floor (a pass-through).
pub(super) fn draw_opening(painter: &Painter, area: Rect, preset: &Preset) {
    painter.rect_filled(area, 2.0, WALL);
    let room = area.shrink2(vec2(5.0, 0.0)).with_min_y(area.min.y + 6.0);
    let lifted = preset.sill > 0.0;
    let floor_to_top = preset.sill + preset.height;
    let whole = fit(room, preset.width, floor_to_top, true);
    let unit = whole.height() / floor_to_top;
    let hole = Rect::from_min_max(
        whole.min,
        pos2(whole.max.x, whole.max.y - preset.sill * unit),
    );
    block(painter, hole, HOLE);
    // Its sides' depth, lit from the left and over the top.
    let reveal = (hole.width() * 0.06).max(1.5);
    quad(
        painter,
        [
            hole.left_top(),
            hole.left_top() + vec2(reveal, reveal),
            hole.left_bottom() + vec2(reveal, if lifted { -reveal } else { 0.0 }),
            hole.left_bottom(),
        ],
        Color32::from_rgb(128, 136, 146),
        Stroke::NONE,
    );
    quad(
        painter,
        [
            hole.left_top(),
            hole.right_top(),
            hole.right_top() + vec2(-reveal, reveal),
            hole.left_top() + vec2(reveal, reveal),
        ],
        Color32::from_rgb(110, 118, 128),
        Stroke::NONE,
    );
    painter.rect_stroke(
        hole,
        0.0,
        Stroke::new(1.0, TRIM_SHADE),
        egui::StrokeKind::Middle,
    );
    painter.extend(Shape::dashed_line(
        &[
            pos2(hole.min.x - 2.0, hole.min.y - 3.0),
            pos2(hole.max.x + 2.0, hole.min.y - 3.0),
        ],
        Stroke::new(0.8, TRIM_SHADE),
        3.0,
        2.0,
    ));
    if lifted {
        block(
            painter,
            Rect::from_min_max(
                pos2(hole.min.x - 2.0, hole.max.y),
                pos2(hole.max.x + 2.0, hole.max.y + 2.5),
            ),
            TRIM,
        );
    }
}

// ---------------------------------------------------------------- 3D parts

/// A tiny 3D scene of flat faces and lines, seen from the front right and
/// a little above, fitted into a picture and drawn back to front.
pub(super) struct Scene {
    pieces: Vec<Piece>,
    /// Toward the eye.
    eye: Vec3,
    /// Toward the light.
    light: Vec3,
    /// Added to every piece's order: later layers draw over earlier ones.
    pub(super) layer: f32,
    /// When set, the order of the pieces added (instead of their depth),
    /// for things that must stay together, like a tread and its post.
    order: Option<f32>,
    /// Whether unoutlined faces are drawn a little bigger, so the many
    /// facets of a round thing don't show hairline seams between them.
    seamless: bool,
    /// Whether unoutlined faces are filled without egui's feathered edge:
    /// a long, thin facet of a cut-out side (a stair stringer's teeth)
    /// seen nearly edge-on spikes out past the picture when feathered.
    hard: bool,
    /// When set, faces are shaded softly instead of flat, and outlined
    /// with its edge instead of ink: the ribbon's polished metal look.
    finish: Option<Finish>,
}

/// A soft, polished finish for [`Scene::finish`].
#[derive(Clone, Copy)]
pub(super) struct Finish {
    /// The outline of each outlined face.
    pub(super) edge: Stroke,
    /// How much lighter a face is at its top than at its bottom, as a
    /// share of its colour.
    pub(super) sheen: f32,
}

struct Piece {
    order: f32,
    kind: Kind,
}

enum Kind {
    Face {
        points: Vec<Vec3>,
        normal: Vec3,
        color: Color32,
        /// Whether it's outlined, as a solid's face is (paint on a road
        /// isn't).
        outline: bool,
    },
    Line {
        points: Vec<Vec3>,
        stroke: Stroke,
        arrow: bool,
    },
}

impl Scene {
    /// Seen from `eye`'s way, lit from `light`'s (neither need be unit
    /// length).
    pub(super) fn new(eye: Vec3, light: Vec3) -> Scene {
        Scene {
            pieces: Vec::new(),
            eye: eye.normalize(),
            light: light.normalize(),
            layer: 0.0,
            order: None,
            seamless: false,
            hard: false,
            finish: None,
        }
    }

    /// Shades faces softly, a gradient over each, and outlines them with
    /// `finish`'s edge.
    pub(super) fn finish(mut self, finish: Finish) -> Scene {
        self.finish = Some(finish);
        self
    }

    /// Draws unoutlined faces ([`Scene::mark`]) a little bigger, so facets
    /// meet without seams.
    pub(super) fn seamless(mut self) -> Scene {
        self.seamless = true;
        self
    }

    /// Faces without outlines are filled hard-edged (see `hard`).
    pub(super) fn hard_edged(mut self) -> Scene {
        self.hard = true;
        self
    }

    fn order_of(&self, at: Vec3) -> f32 {
        let depth = self.order.unwrap_or_else(|| at.dot(self.eye));
        self.layer * 1000.0 + depth + self.pieces.len() as f32 * 1e-5
    }

    /// A flat face; `inside` is any point inside the solid it bounds, so
    /// it knows which way it faces.
    pub(super) fn face(&mut self, points: Vec<Vec3>, inside: Vec3, color: Color32) {
        self.add_face(points, inside, color, true);
    }

    /// A flat face drawn without an outline: a mark on another face, such
    /// as paint on a road.
    pub(super) fn mark(&mut self, points: Vec<Vec3>, inside: Vec3, color: Color32) {
        self.add_face(points, inside, color, false);
    }

    fn add_face(&mut self, points: Vec<Vec3>, inside: Vec3, color: Color32, outline: bool) {
        // Newell's normal, then turned to face away from `inside`.
        let mut normal = Vec3::ZERO;
        for (i, a) in points.iter().enumerate() {
            let b = points[(i + 1) % points.len()];
            normal += Vec3::new(
                (a.y - b.y) * (a.z + b.z),
                (a.z - b.z) * (a.x + b.x),
                (a.x - b.x) * (a.y + b.y),
            );
        }
        let centre = points.iter().copied().sum::<Vec3>() / points.len() as f32;
        let mut normal = normal.normalize_or_zero();
        if normal.dot(centre - inside) < 0.0 {
            normal = -normal;
        }
        let order = self.order_of(centre);
        self.pieces.push(Piece {
            order,
            kind: Kind::Face {
                points,
                normal,
                color,
                outline,
            },
        });
    }

    pub(super) fn cuboid(&mut self, low: Vec3, high: Vec3, color: Color32) {
        let inside = (low + high) / 2.0;
        let at = |x: bool, y: bool, z: bool| {
            Vec3::new(
                if x { high.x } else { low.x },
                if y { high.y } else { low.y },
                if z { high.z } else { low.z },
            )
        };
        for axis in 0..3 {
            for side in [false, true] {
                let corner = |a: bool, b: bool| match axis {
                    0 => at(side, a, b),
                    1 => at(a, side, b),
                    _ => at(a, b, side),
                };
                self.face(
                    vec![
                        corner(false, false),
                        corner(true, false),
                        corner(true, true),
                        corner(false, true),
                    ],
                    inside,
                    color,
                );
            }
        }
    }

    pub(super) fn line(&mut self, points: Vec<Vec3>, stroke: Stroke) {
        let middle = points.iter().copied().sum::<Vec3>() / points.len().max(1) as f32;
        let order = self.order_of(middle);
        self.pieces.push(Piece {
            order,
            kind: Kind::Line {
                points,
                stroke,
                arrow: false,
            },
        });
    }

    pub(super) fn arrow(&mut self, points: Vec<Vec3>, stroke: Stroke) {
        self.line(points, stroke);
        if let Some(Piece {
            kind: Kind::Line { arrow, .. },
            ..
        }) = self.pieces.last_mut()
        {
            *arrow = true;
        }
    }

    /// Every piece mirrored left to right (a stair turning the other way).
    pub(super) fn mirror(&mut self) {
        for piece in &mut self.pieces {
            match &mut piece.kind {
                Kind::Face { points, normal, .. } => {
                    for p in points.iter_mut() {
                        p.x = -p.x;
                    }
                    normal.x = -normal.x;
                }
                Kind::Line { points, .. } => {
                    for p in points.iter_mut() {
                        p.x = -p.x;
                    }
                }
            }
        }
    }

    /// Where each 3D point lands when the scene, as it is now, is fitted
    /// into `rect` by [`Scene::paint`]: for 2D marks drawn over it (a
    /// pointer, a glow).
    pub(super) fn projector(&self, rect: Rect) -> impl Fn(Vec3) -> Pos2 + use<> {
        let eye = self.eye;
        let right = Vec3::Y.cross(eye).normalize();
        let up = eye.cross(right);
        let flat = move |p: Vec3| (p.dot(right), -p.dot(up));
        let mut low = (f32::MAX, f32::MAX);
        let mut high = (f32::MIN, f32::MIN);
        for piece in &self.pieces {
            let points = match &piece.kind {
                Kind::Face { points, .. } | Kind::Line { points, .. } => points,
            };
            for &p in points {
                let (x, y) = flat(p);
                low = (low.0.min(x), low.1.min(y));
                high = (high.0.max(x), high.1.max(y));
            }
        }
        let size = (high.0 - low.0, high.1 - low.1);
        let area = fit(rect.shrink(1.0), size.0, size.1, true);
        let scale = area.width() / size.0.max(0.001);
        move |p: Vec3| {
            let (x, y) = flat(p);
            pos2(
                area.min.x + (x - low.0) * scale,
                area.min.y + (y - low.1) * scale,
            )
        }
    }

    /// Fitted into `rect`, standing on its bottom, back to front.
    pub(super) fn paint(mut self, painter: &Painter, rect: Rect) {
        let eye = self.eye;
        let screen = self.projector(rect);
        self.pieces.sort_by(|a, b| a.order.total_cmp(&b.order));
        let light = self.light;
        for piece in &self.pieces {
            match &piece.kind {
                Kind::Face {
                    points,
                    normal,
                    color,
                    outline,
                } => {
                    // Facing away, or so nearly edge-on that it is a sliver
                    // whose feathered edge would spike out past the picture.
                    if normal.dot(eye) <= 0.06 {
                        continue;
                    }
                    let lit = match self.finish {
                        Some(_) => 0.5 + 0.5 * normal.dot(light).max(0.0),
                        None => 0.62 + 0.38 * normal.dot(light).max(0.0),
                    };
                    let fill = Color32::from_rgb(
                        (color.r() as f32 * lit).min(255.0) as u8,
                        (color.g() as f32 * lit).min(255.0) as u8,
                        (color.b() as f32 * lit).min(255.0) as u8,
                    );
                    let mut points: Vec<Pos2> = points.iter().map(|&p| screen(p)).collect();
                    if self.seamless && !*outline {
                        // Each corner a little out from the middle, so the
                        // facets overlap where they meet.
                        let middle = points
                            .iter()
                            .fold(egui::Vec2::ZERO, |sum, p| sum + p.to_vec2())
                            / points.len() as f32;
                        for p in &mut points {
                            let out = (*p - middle.to_pos2()).normalized();
                            *p += out * 0.4;
                        }
                    }
                    if let Some(finish) = self.finish {
                        soft_face(painter, &points, fill, finish.sheen);
                        if *outline && !sliver(&points) {
                            painter.add(Shape::closed_line(points, finish.edge));
                        }
                        continue;
                    }
                    if self.hard && !*outline {
                        let mut mesh = egui::epaint::Mesh::default();
                        for &p in &points {
                            mesh.colored_vertex(p, fill);
                        }
                        for i in 1..points.len().saturating_sub(1) as u32 {
                            mesh.add_triangle(0, i, i + 1);
                        }
                        painter.add(Shape::mesh(mesh));
                        continue;
                    }
                    let edge = if *outline && !sliver(&points) {
                        Stroke::new(0.6, INK.gamma_multiply(0.75))
                    } else {
                        Stroke::NONE
                    };
                    painter.add(Shape::convex_polygon(points, fill, edge));
                }
                Kind::Line {
                    points,
                    stroke,
                    arrow,
                } => {
                    let points: Vec<Pos2> = points.iter().map(|&p| screen(p)).collect();
                    painter.add(Shape::line(points.clone(), *stroke));
                    if *arrow && let [.., a, b] = points.as_slice() {
                        head(painter, *a, *b, *stroke);
                    }
                }
            }
        }
    }
}

/// A convex face filled with `fill`, lighter at its top and darker at its
/// bottom by `sheen`, as a lit, slightly glossy surface.
fn soft_face(painter: &Painter, points: &[Pos2], fill: Color32, sheen: f32) {
    if points.len() < 3 {
        return;
    }
    let top = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let bottom = points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let tone = |y: f32| {
        let t = if bottom > top {
            (y - top) / (bottom - top)
        } else {
            0.5
        };
        let k = 1.0 + sheen * (0.5 - t);
        let channel = |c: u8| (c as f32 * k).clamp(0.0, 255.0) as u8;
        Color32::from_rgba_premultiplied(
            channel(fill.r()),
            channel(fill.g()),
            channel(fill.b()),
            fill.a(),
        )
    };
    let mut mesh = egui::Mesh::default();
    for &p in points {
        mesh.colored_vertex(p, tone(p.y));
    }
    for k in 1..points.len() as u32 - 1 {
        mesh.add_triangle(0, k, k + 1);
    }
    painter.add(Shape::mesh(mesh));
}

// ----------------------------------------------------------------- stairs

/// Stairs in 3D: solid wooden steps, a railing up their far side and an
/// arrow up them, turning as `turn_left` says.
pub(crate) fn draw_stairs(
    painter: &Painter,
    rect: Rect,
    accent: Color32,
    shape: StairShape,
    turn_left: bool,
) {
    // From the side more than a house, so the steps' profile shows; from
    // the side of the lower flight for a U, so the upper one doesn't hide
    // it. Turning left mirrors the stairs and where they're seen from, so
    // the picture is the right turn's mirror image.
    let turn_left = turn_left && shape != StairShape::Straight;
    let mut side = if turn_left { -1.0 } else { 1.0 };
    if shape == StairShape::U {
        side = -side;
    }
    let mut scene = Scene::new(Vec3::new(side, 0.8, 0.45), Vec3::new(0.2 * side, 1.0, 0.5));
    let (width, tread, rise) = (1.1, 0.42, 0.34);
    let post = 0.95;
    let baluster = Stroke::new(0.8, RAIL);
    let handrail = Stroke::new(1.4, WOOD_DARK);
    let up = Stroke::new(1.4, accent);
    // Steps going back (-z) or across (+x), each from the ground up.
    let step = |scene: &mut Scene, x0: f32, x1: f32, z0: f32, z1: f32, top: f32| {
        scene.cuboid(Vec3::new(x0, 0.0, z0), Vec3::new(x1, top, z1), WOOD);
    };
    // A railing along `path` (points on the treads): posts and a rail.
    let rail = |scene: &mut Scene, path: &[Vec3]| {
        for &p in path {
            scene.line(vec![p, p + Vec3::Y * post], baluster);
        }
        scene.line(path.iter().map(|&p| p + Vec3::Y * post).collect(), handrail);
    };
    match shape {
        StairShape::Spiral => {
            spiral(&mut scene, accent);
            if turn_left {
                scene.mirror();
            }
            scene.paint(painter, rect);
            return;
        }
        StairShape::Straight => {
            let steps = 8;
            let mut path = Vec::new();
            for i in 0..steps {
                let (z1, z0) = (-(i as f32) * tread, -(i as f32 + 1.0) * tread);
                let top = (i as f32 + 1.0) * rise;
                step(&mut scene, 0.0, width, z0, z1, top);
                path.push(Vec3::new(0.05, top, (z0 + z1) / 2.0));
            }
            scene.layer = 1.0;
            rail(&mut scene, &path);
            let end = steps as f32;
            scene.arrow(
                vec![
                    Vec3::new(width * 0.55, rise + 0.12, -tread * 0.5),
                    Vec3::new(width * 0.55, end * rise + 0.12, -tread * (end - 0.5)),
                ],
                up,
            );
        }
        StairShape::L => {
            // Up and back, a square landing, then off to the right.
            let first = 4;
            let back = -(first as f32) * tread;
            let mut path = Vec::new();
            for i in 0..first {
                let (z1, z0) = (-(i as f32) * tread, -(i as f32 + 1.0) * tread);
                let top = (i as f32 + 1.0) * rise;
                step(&mut scene, 0.0, width, z0, z1, top);
                path.push(Vec3::new(0.05, top, (z0 + z1) / 2.0));
            }
            let landing = (first as f32 + 1.0) * rise;
            step(&mut scene, 0.0, width, back - width, back, landing);
            path.push(Vec3::new(0.05, landing, back - width + 0.05));
            for j in 0..4 {
                let x0 = width + j as f32 * tread;
                let top = landing + (j as f32 + 1.0) * rise;
                step(&mut scene, x0, x0 + tread, back - width, back, top);
                path.push(Vec3::new(x0 + tread / 2.0, top, back - width + 0.05));
            }
            scene.layer = 1.0;
            rail(&mut scene, &path);
            let lift = 0.12;
            scene.arrow(
                vec![
                    Vec3::new(width * 0.55, rise + lift, -tread * 0.5),
                    Vec3::new(width * 0.55, landing + lift, back - width * 0.5),
                    Vec3::new(
                        width + tread * 3.5,
                        landing + 4.0 * rise + lift,
                        back - width * 0.5,
                    ),
                ],
                up,
            );
        }
        StairShape::U => {
            // Up and back, a landing across both, then back toward you.
            let first = 4;
            let gap = 0.12;
            let back = -(first as f32) * tread;
            let mut path = Vec::new();
            for i in 0..first {
                let (z1, z0) = (-(i as f32) * tread, -(i as f32 + 1.0) * tread);
                let top = (i as f32 + 1.0) * rise;
                step(&mut scene, 0.0, width, z0, z1, top);
                path.push(Vec3::new(0.05, top, (z0 + z1) / 2.0));
            }
            let landing = (first as f32 + 1.0) * rise;
            let far = width * 2.0 + gap;
            step(&mut scene, 0.0, far, back - width, back, landing);
            path.push(Vec3::new(0.05, landing, back - width + 0.05));
            path.push(Vec3::new(far - 0.05, landing, back - width + 0.05));
            let mut near = Vec::new();
            for j in 0..4 {
                let z0 = back + j as f32 * tread;
                let top = landing + (j as f32 + 1.0) * rise;
                step(&mut scene, width + gap, far, z0, z0 + tread, top);
                near.push(Vec3::new(far - 0.05, top, z0 + tread / 2.0));
            }
            scene.layer = 1.0;
            rail(&mut scene, &path);
            rail(&mut scene, &near);
            let lift = 0.12;
            let (a, b) = (width * 0.5, width + gap + width * 0.45);
            scene.arrow(
                vec![
                    Vec3::new(a, rise + lift, -tread * 0.5),
                    Vec3::new(a, landing + lift, back - width * 0.5),
                    Vec3::new(b, landing + lift, back - width * 0.5),
                    Vec3::new(b, landing + 4.0 * rise + lift, back + tread * 3.5),
                ],
                up,
            );
        }
        #[allow(unreachable_patterns)]
        _ => {
            for i in 0..6 {
                let top = (i as f32 + 1.0) * rise;
                step(
                    &mut scene,
                    0.0,
                    width,
                    -(i as f32 + 1.0) * tread,
                    -(i as f32) * tread,
                    top,
                );
            }
        }
    }
    if turn_left {
        scene.mirror();
    }
    scene.paint(painter, rect);
}

/// Wedge treads round a pole, each a little higher, a rail round their
/// outside.
fn spiral(scene: &mut Scene, accent: Color32) {
    let (count, rise, radius, thick) = (13, 0.2, 1.0, 0.06);
    let turn = std::f32::consts::TAU / 12.0;
    let height = count as f32 * rise;
    let eye = scene.eye;
    let flat_order = |p: Vec3| p.x * eye.x + p.z * eye.z;
    let ring = |a: f32, y: f32, r: f32| Vec3::new(a.cos() * r, y, -a.sin() * r);
    scene.order = Some(0.0);
    scene.line(
        vec![Vec3::ZERO, Vec3::Y * (height + 0.9)],
        Stroke::new(2.6, Color32::from_gray(150)),
    );
    let mut tops = Vec::new();
    for i in 0..count {
        let a0 = i as f32 * turn - 1.2;
        let a1 = a0 + turn;
        let top = (i as f32 + 1.0) * rise;
        let base = top - thick;
        let middle = (a0 + a1) / 2.0;
        let inside = ring(middle, top - thick / 2.0, radius * 0.5);
        scene.order = Some(flat_order(ring(middle, 0.0, radius * 0.6)));
        let arc: Vec<f32> = (0..=3).map(|k| a0 + (a1 - a0) * k as f32 / 3.0).collect();
        let mut upper = vec![Vec3::new(0.0, top, 0.0)];
        upper.extend(arc.iter().map(|&a| ring(a, top, radius)));
        let lower: Vec<Vec3> = upper.iter().map(|p| Vec3::new(p.x, base, p.z)).collect();
        scene.face(lower.clone(), inside, WOOD);
        for side in [(0, 1), (0, upper.len() - 1)] {
            scene.face(
                vec![upper[side.0], upper[side.1], lower[side.1], lower[side.0]],
                inside,
                WOOD,
            );
        }
        for k in 1..upper.len() - 1 {
            scene.face(
                vec![upper[k], upper[k + 1], lower[k + 1], lower[k]],
                inside,
                WOOD,
            );
        }
        scene.face(upper, inside, WOOD);
        let at = ring(middle, top, radius * 0.94);
        scene.line(vec![at, at + Vec3::Y * 0.85], Stroke::new(0.8, RAIL));
        tops.push(at + Vec3::Y * 0.85);
        if let [.., a, b] = tops.as_slice() {
            scene.line(vec![*a, *b], Stroke::new(1.4, WOOD_DARK));
        }
    }
    // Round and up, outside the treads at the bottom.
    scene.order = None;
    scene.layer = 1.0;
    let arrow: Vec<Vec3> = (0..=8)
        .map(|k| {
            let a = -1.2 + k as f32 * 0.22;
            ring(a, 0.05 + k as f32 * 0.05, radius * 1.25)
        })
        .collect();
    scene.arrow(arrow, Stroke::new(1.2, accent));
}

// ------------------------------------------------------------------ roofs

/// A small house under `shape`, in 3D from the front right: white walls,
/// grey roof planes, lit from the front left.
pub(crate) fn draw_roof(painter: &Painter, rect: Rect, shape: RoofShape) {
    let mut scene = Scene::new(Vec3::new(0.72, 0.62, 1.0), Vec3::new(-0.35, 1.0, 0.6));
    // The house: `w` across (x), `d` deep (z, the front at z = d), its walls
    // `h` high, its roof rising `r` over them.
    let (w, d, h, r) = (1.0, 1.3, 0.6, 0.5);
    let o = 0.08;
    let body = Vec3::new(w / 2.0, h / 2.0, d / 2.0);
    let roof_inside = Vec3::new(w / 2.0, h + 0.05, d / 2.0);
    // The roof's outline over the walls, out by the eaves.
    let (x0, x1, z0, z1) = (-o, w + o, -o, d + o);
    let eave = h - 0.02;
    let top = h + r;
    let xm = w / 2.0;
    // Walls: the sides and back square, the front following `gable` (its
    // outline left to right over the wall top, if it has one).
    let walls = |scene: &mut Scene, gable: &[(f32, f32)], side_high: f32| {
        scene.face(
            vec![
                Vec3::new(w, 0.0, 0.0),
                Vec3::new(w, 0.0, d),
                Vec3::new(w, side_high, d),
                Vec3::new(w, side_high, 0.0),
            ],
            body,
            HOUSE,
        );
        scene.face(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.0, 0.0, d),
                Vec3::new(0.0, h, d),
                Vec3::new(0.0, h, 0.0),
            ],
            body,
            HOUSE,
        );
        let mut front = vec![Vec3::new(0.0, 0.0, d), Vec3::new(w, 0.0, d)];
        front.push(Vec3::new(w, side_high, d));
        front.extend(gable.iter().rev().map(|&(x, y)| Vec3::new(x, y, d)));
        front.push(Vec3::new(0.0, h, d));
        scene.face(front.clone(), body, HOUSE);
        let back: Vec<Vec3> = front.iter().map(|p| Vec3::new(p.x, p.y, 0.0)).collect();
        scene.face(back, body, HOUSE);
        // A door and a window on the front, over it.
        scene.layer = 0.5;
        let door = [(0.18, 0.0), (0.34, 0.0), (0.34, 0.36), (0.18, 0.36)];
        scene.face(
            door.iter()
                .map(|&(x, y)| Vec3::new(x, y, d + 0.003))
                .collect(),
            body,
            WOOD,
        );
        let window = [(0.56, 0.2), (0.82, 0.2), (0.82, 0.42), (0.56, 0.42)];
        scene.face(
            window
                .iter()
                .map(|&(x, y)| Vec3::new(x, y, d + 0.003))
                .collect(),
            body,
            GLASS_BOTTOM,
        );
    };
    // A roof whose ridge runs front to back: the planes between `profile`'s
    // points (x, y) across, from eave to eave.
    let ridged = |scene: &mut Scene, profile: &[(f32, f32)]| {
        for pair in profile.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            scene.face(
                vec![
                    Vec3::new(a.0, a.1, z0),
                    Vec3::new(a.0, a.1, z1),
                    Vec3::new(b.0, b.1, z1),
                    Vec3::new(b.0, b.1, z0),
                ],
                roof_inside,
                ROOF,
            );
        }
    };
    // The same outline over the wall (x from 0 to w), for the front wall.
    let over_wall = |profile: &[(f32, f32)]| -> Vec<(f32, f32)> {
        profile
            .iter()
            .filter(|p| p.0 > 0.0 && p.0 < w)
            .copied()
            .collect()
    };
    match shape {
        RoofShape::Flat => {
            walls(&mut scene, &[], h);
            scene.layer = 1.0;
            scene.cuboid(Vec3::new(x0, h, z0), Vec3::new(x1, h + 0.08, z1), ROOF);
            scene.layer = 2.0;
            scene.cuboid(
                Vec3::new(0.35, h + 0.08, 0.45),
                Vec3::new(0.6, h + 0.13, 0.7),
                TRIM,
            );
        }
        RoofShape::Shed => {
            // Low on the left, high on the right.
            let high = h + r * 0.8;
            let slope = (high - h) / w;
            let profile = [(x0, h - o * slope), (x1, high + o * slope)];
            walls(&mut scene, &[(w, high)], high);
            scene.layer = 1.0;
            ridged(&mut scene, &profile);
        }
        RoofShape::Gable => {
            let profile = [(x0, eave - o * r / xm), (xm, top), (x1, eave - o * r / xm)];
            walls(&mut scene, &[(xm, top)], h);
            scene.layer = 1.0;
            ridged(&mut scene, &profile);
        }
        RoofShape::Saltbox => {
            // The ridge off centre: a short steep side, a long low one.
            let ridge = w * 0.35;
            let profile = [(x0, eave), (ridge, top), (x1, h - r * 0.45)];
            walls(&mut scene, &over_wall(&profile), h - r * 0.4);
            scene.layer = 1.0;
            ridged(&mut scene, &profile);
        }
        RoofShape::Gambrel => {
            // Steep low slopes under shallow upper ones.
            let knee = h + r * 0.7;
            let profile = [
                (x0, eave),
                (0.12, knee),
                (xm, top + 0.05),
                (w - 0.12, knee),
                (x1, eave),
            ];
            walls(&mut scene, &over_wall(&profile), h);
            scene.layer = 1.0;
            ridged(&mut scene, &profile);
        }
        RoofShape::Hip | RoofShape::Pyramid => {
            walls(&mut scene, &[], h);
            scene.layer = 1.0;
            let half = (x1 - x0) / 2.0;
            let (r0, r1) = if shape == RoofShape::Pyramid {
                ((z0 + z1) / 2.0, (z0 + z1) / 2.0)
            } else {
                (z0 + half, z1 - half)
            };
            hipped(
                &mut scene,
                (x0, x1, z0, z1),
                eave,
                (xm, r0, r1),
                top,
                roof_inside,
            );
        }
        RoofShape::Mansard => {
            // Steep sides all round under a low, nearly flat top.
            walls(&mut scene, &[], h);
            scene.layer = 1.0;
            let a = 0.16;
            let knee = h + r * 0.6;
            let outer = [
                Vec3::new(x0, eave, z1),
                Vec3::new(x1, eave, z1),
                Vec3::new(x1, eave, z0),
                Vec3::new(x0, eave, z0),
            ];
            let inner = [
                Vec3::new(x0 + a, knee, z1 - a),
                Vec3::new(x1 - a, knee, z1 - a),
                Vec3::new(x1 - a, knee, z0 + a),
                Vec3::new(x0 + a, knee, z0 + a),
            ];
            for i in 0..4 {
                let j = (i + 1) % 4;
                scene.face(
                    vec![outer[i], outer[j], inner[j], inner[i]],
                    roof_inside,
                    ROOF,
                );
            }
            scene.face(
                inner.to_vec(),
                roof_inside,
                Color32::from_rgb(112, 120, 134),
            );
        }
        RoofShape::DutchGable => {
            // A hip below, a small gable standing on top of it.
            walls(&mut scene, &[], h);
            scene.layer = 1.0;
            let a = 0.24;
            let step = h + r * 0.45;
            let outer = [
                Vec3::new(x0, eave, z1),
                Vec3::new(x1, eave, z1),
                Vec3::new(x1, eave, z0),
                Vec3::new(x0, eave, z0),
            ];
            let inner = [
                Vec3::new(x0 + a, step, z1 - a),
                Vec3::new(x1 - a, step, z1 - a),
                Vec3::new(x1 - a, step, z0 + a),
                Vec3::new(x0 + a, step, z0 + a),
            ];
            for i in 0..4 {
                let j = (i + 1) % 4;
                scene.face(
                    vec![outer[i], outer[j], inner[j], inner[i]],
                    roof_inside,
                    ROOF,
                );
            }
            scene.layer = 2.0;
            let peak = top + 0.05;
            let upper = Vec3::new(xm, step + 0.02, (z0 + z1) / 2.0);
            for z in [z1 - a, z0 + a] {
                scene.face(
                    vec![
                        Vec3::new(x0 + a, step, z),
                        Vec3::new(x1 - a, step, z),
                        Vec3::new(xm, peak, z),
                    ],
                    upper,
                    HOUSE,
                );
            }
            for x in [x0 + a - 0.03, x1 - a + 0.03] {
                scene.face(
                    vec![
                        Vec3::new(x, step - 0.02, z0 + a - 0.04),
                        Vec3::new(x, step - 0.02, z1 - a + 0.04),
                        Vec3::new(xm, peak, z1 - a + 0.04),
                        Vec3::new(xm, peak, z0 + a - 0.04),
                    ],
                    upper,
                    ROOF,
                );
            }
        }
        RoofShape::ClippedGable => {
            // A gable whose peak at each end is cut back by a small hip.
            let clip = h + r * 0.62;
            let c = 0.18;
            let slope_at = |y: f32, from: f32| from + (xm - from) * (y - eave) / (top - eave);
            let (cl, cr) = (slope_at(clip, x0), w - slope_at(clip, x0));
            let wall_at = |y: f32| (y - h) / (top - h) * xm;
            walls(
                &mut scene,
                &[(wall_at(clip), clip), (w - wall_at(clip), clip)],
                h,
            );
            scene.layer = 1.0;
            for (edge, at) in [(x0, cl), (x1, cr)] {
                scene.face(
                    vec![
                        Vec3::new(edge, eave, z0),
                        Vec3::new(edge, eave, z1),
                        Vec3::new(at, clip, z1),
                        Vec3::new(xm, top, z1 - c),
                        Vec3::new(xm, top, z0 + c),
                        Vec3::new(at, clip, z0),
                    ],
                    roof_inside,
                    ROOF,
                );
            }
            for (z, ridge) in [(z1, z1 - c), (z0, z0 + c)] {
                scene.face(
                    vec![
                        Vec3::new(cl, clip, z),
                        Vec3::new(cr, clip, z),
                        Vec3::new(xm, top, ridge),
                    ],
                    roof_inside,
                    ROOF,
                );
            }
        }
    }
    scene.paint(painter, rect);
}

/// A hip roof over the outline `(x0, x1, z0, z1)` from `eave` up to a
/// ridge at `top` along x = `ridge.0`, z from `ridge.1` to `ridge.2` (one
/// point when they meet: a pyramid).
fn hipped(
    scene: &mut Scene,
    (x0, x1, z0, z1): (f32, f32, f32, f32),
    eave: f32,
    (xm, r0, r1): (f32, f32, f32),
    top: f32,
    inside: Vec3,
) {
    let back = Vec3::new(xm, top, r0);
    let front = Vec3::new(xm, top, r1);
    let corner = |x: f32, z: f32| Vec3::new(x, eave, z);
    let mut sides = vec![
        vec![corner(x0, z1), corner(x1, z1), front],
        vec![corner(x1, z0), corner(x0, z0), back],
    ];
    if (r1 - r0).abs() < 1e-4 {
        sides.push(vec![corner(x1, z1), corner(x1, z0), front]);
        sides.push(vec![corner(x0, z0), corner(x0, z1), front]);
    } else {
        sides.push(vec![corner(x1, z1), corner(x1, z0), back, front]);
        sides.push(vec![corner(x0, z0), corner(x0, z1), front, back]);
    }
    for side in sides {
        scene.face(side, inside, ROOF);
    }
}

/// Whether a face drawn to the screen is a thin sliver (a round side seen
/// edge-on): outlining it would make the outline's sharp corners spike.
fn sliver(points: &[Pos2]) -> bool {
    let n = points.len();
    let area: f32 = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f32>()
        .abs()
        / 2.0;
    let perimeter: f32 = (0..n)
        .map(|i| points[i].distance(points[(i + 1) % n]))
        .sum();
    area < perimeter * perimeter * 0.012
}
