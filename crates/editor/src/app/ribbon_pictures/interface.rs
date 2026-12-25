//! The Interface and Animate tabs' pictures, in lavender: screens showing
//! the game UI each button makes (a health bar and button, panels laid
//! out, text and controls, a pause menu), a gamepad, the UI Designer's
//! selected box, and the studios: a figure running over its keys, the
//! Sequencer's lanes, a character and a face.

use super::gameplay::{Pose, figure};
use super::world::corner_marks;
use super::*;

pub(super) const LAVENDER: Color32 = Color32::from_rgb(158, 140, 255);
const BEZEL: Color32 = Color32::from_rgb(52, 56, 64);
const DISPLAY: Color32 = Color32::from_rgb(34, 40, 56);
const PANEL: Color32 = Color32::from_rgb(78, 86, 112);
const TEXT: Color32 = Color32::from_rgb(222, 226, 240);
const HEALTH: Color32 = Color32::from_rgb(92, 214, 120);
const SKIN: Color32 = Color32::from_rgb(232, 186, 150);
const CORAL: Color32 = Color32::from_rgb(235, 111, 111);

/// How far the monitors are turned toward the eye (radians round the
/// upright): nearly facing it, so their screens read, with a little of
/// their side showing.
const TURN: f32 = 0.42;

/// `p` turned round the upright by [`TURN`], so +z faces toward the eye.
fn turned(p: Vec3) -> Vec3 {
    let (sin, cos) = TURN.sin_cos();
    Vec3::new(p.x * cos + p.z * sin, p.y, -p.x * sin + p.z * cos)
}

/// The box from `low` to `high`, turned by [`TURN`].
fn turned_box(scene: &mut Scene, low: Vec3, high: Vec3, color: Color32) {
    let c = corners(low, high).map(turned);
    let inside = turned((low + high) / 2.0);
    for quad in [
        [0, 1, 3, 2],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
        [0, 2, 6, 4],
        [1, 3, 7, 5],
    ] {
        scene.face(quad.iter().map(|&i| c[i]).collect(), inside, color);
    }
}

/// A monitor on its stand, turned to face the eye, with `draw` putting
/// rects on its screen. Gives back where 3D points landed.
fn screen<F: FnOnce(&mut Face)>(
    painter: &Painter,
    rect: Rect,
    draw: F,
) -> impl Fn(Vec3) -> Pos2 + use<F> {
    let mut scene = scene();
    let (w, h) = (4.0, 2.8);
    // The stand, then the monitor on it.
    turned_box(
        &mut scene,
        Vec3::new(-0.8, 0.0, -0.6),
        Vec3::new(0.8, 0.12, 0.3),
        BEZEL,
    );
    turned_box(
        &mut scene,
        Vec3::new(-0.18, 0.12, -0.3),
        Vec3::new(0.18, 0.7, -0.1),
        BEZEL,
    );
    scene.layer = 1.0;
    turned_box(
        &mut scene,
        Vec3::new(-w / 2.0, 0.7, -0.24),
        Vec3::new(w / 2.0, 0.7 + h, 0.0),
        BEZEL,
    );
    let mut face = Face {
        scene,
        origin: Vec3::new(-w / 2.0 + 0.16, 0.7 + h - 0.16, 0.01),
        size: (w - 0.32, h - 0.32),
    };
    face.rect((0.0, 0.0), (1.0, 1.0), DISPLAY);
    draw(&mut face);
    let at = face.scene.projector(rect);
    face.scene.paint(painter, rect);
    at
}

/// A monitor's screen: rects on it from (0, 0) top left to (1, 1) bottom
/// right, each over the last.
pub(super) struct Face {
    scene: Scene,
    origin: Vec3,
    size: (f32, f32),
}

impl Face {
    fn point(&self, (u, v): (f32, f32)) -> Vec3 {
        turned(self.origin + Vec3::new(u * self.size.0, -v * self.size.1, 0.0))
    }

    pub(super) fn rect(&mut self, (u0, v0): (f32, f32), (u1, v1): (f32, f32), color: Color32) {
        self.scene.layer += 0.01;
        let points = vec![
            self.point((u0, v0)),
            self.point((u1, v0)),
            self.point((u1, v1)),
            self.point((u0, v1)),
        ];
        let inside = self.point(((u0 + u1) / 2.0, (v0 + v1) / 2.0)) - turned(Vec3::Z);
        self.scene.mark(points, inside, color);
    }

    /// A line of "text": a light bar.
    fn text(&mut self, (u, v): (f32, f32), width: f32) {
        self.rect((u, v), (u + width, v + 0.07), TEXT);
    }
}

/// Screen: a game screen with a health bar and a button on it.
pub(super) fn draw_screen(painter: &Painter, rect: Rect) {
    let _ = screen(painter, rect, |face| {
        face.rect((0.06, 0.08), (0.5, 0.2), PANEL);
        face.rect((0.08, 0.11), (0.38, 0.17), HEALTH);
        face.rect((0.6, 0.72), (0.94, 0.92), LAVENDER);
        face.text((0.66, 0.79), 0.2);
    });
}

/// Layout: a screen split into panels: a bar along the top, a column and
/// a grid of tiles.
pub(super) fn draw_layout(painter: &Painter, rect: Rect) {
    let _ = screen(painter, rect, |face| {
        face.rect((0.04, 0.05), (0.96, 0.2), LAVENDER);
        face.rect((0.04, 0.27), (0.3, 0.95), PANEL);
        for (u, v) in [(0.37, 0.27), (0.67, 0.27), (0.37, 0.63), (0.67, 0.63)] {
            face.rect((u, v), (u + 0.26, v + 0.31), PANEL);
        }
    });
}

/// Elements: a title, text, a button and a slider on a screen.
pub(super) fn draw_elements(painter: &Painter, rect: Rect) {
    let _ = screen(painter, rect, |face| {
        face.rect((0.08, 0.08), (0.62, 0.22), TEXT);
        face.text((0.08, 0.32), 0.8);
        face.text((0.08, 0.44), 0.55);
        face.rect((0.08, 0.6), (0.5, 0.78), LAVENDER);
        face.rect((0.58, 0.67), (0.92, 0.72), PANEL);
        face.rect((0.72, 0.62), (0.78, 0.77), TEXT);
    });
}

/// Game Menu: the pause menu over a darkened game, its buttons in a
/// column.
pub(super) fn draw_game_menu(painter: &Painter, rect: Rect) {
    let _ = screen(painter, rect, |face| {
        face.rect((0.25, 0.08), (0.75, 0.92), PANEL);
        // The pause sign, then Resume, Settings and Quit.
        face.rect((0.43, 0.15), (0.48, 0.3), TEXT);
        face.rect((0.52, 0.15), (0.57, 0.3), TEXT);
        face.rect((0.32, 0.38), (0.68, 0.52), LAVENDER);
        face.rect((0.32, 0.57), (0.68, 0.69), TEXT);
        face.rect((0.32, 0.74), (0.68, 0.86), TEXT);
    });
}

/// UI Designer: a button on the screen picked, with its box's handles
/// and the pointer on it.
pub(super) fn draw_ui_designer(painter: &Painter, rect: Rect) {
    let room = rect.with_max_x(rect.max.x - rect.width() * 0.12);
    let tip = std::cell::Cell::new(None);
    let at = screen(painter, room, |face| {
        face.rect((0.06, 0.08), (0.5, 0.2), PANEL);
        face.rect((0.28, 0.42), (0.76, 0.68), LAVENDER);
        let stroke = Stroke::new(1.0, WHITE);
        let (u0, v0, u1, v1) = (0.24, 0.37, 0.8, 0.73);
        face.scene.layer += 1.0;
        let ring = vec![
            face.point((u0, v0)),
            face.point((u1, v0)),
            face.point((u1, v1)),
            face.point((u0, v1)),
            face.point((u0, v0)),
        ];
        face.scene.line(ring, stroke);
        face.scene.layer += 1.0;
        for corner in [(u0, v0), (u1, v0), (u1, v1), (u0, v1)] {
            let c = face.point(corner);
            let d = 0.09;
            face.scene.face(
                [(-d, -d), (d, -d), (d, d), (-d, d)]
                    .map(|(x, y)| c + turned(Vec3::new(x, y, 0.02)))
                    .to_vec(),
                c - turned(Vec3::Z),
                WHITE,
            );
        }
        tip.set(Some(face.point((0.62, 0.6))));
    });
    if let Some(tip) = tip.get() {
        cursor(painter, at(tip), rect.height() * 0.5);
    }
}

/// Controls: a gamepad.
pub(super) fn draw_controls(painter: &Painter, rect: Rect) {
    let c = rect.center() + vec2(0.0, rect.height() * 0.05);
    let w = rect.width() * 0.4;
    let h = rect.height() * 0.3;
    let body = LAVENDER;
    let edge = Stroke::new(1.0, INK);
    // Grips, then the body between them.
    for side in [-1.0, 1.0] {
        let grip = c + vec2(side * w * 0.62, h * 0.35);
        painter.circle(grip, h * 0.62, body, edge);
    }
    let middle = Rect::from_center_size(c, vec2(w * 1.5, h * 1.25));
    painter.rect(middle, h * 0.6, body, edge, egui::StrokeKind::Inside);
    // Cover the grips' outlines inside the body.
    painter.rect_filled(middle.shrink(1.0), h * 0.58, body);
    // The cross pad.
    let pad = c + vec2(-w * 0.45, -h * 0.05);
    let s = h * 0.17;
    painter.rect_filled(Rect::from_center_size(pad, vec2(s * 3.0, s)), 1.0, INK);
    painter.rect_filled(Rect::from_center_size(pad, vec2(s, s * 3.0)), 1.0, INK);
    // Four buttons.
    let buttons = c + vec2(w * 0.45, -h * 0.05);
    for (d, color) in [
        (vec2(0.0, -1.0), HEALTH),
        (vec2(1.0, 0.0), CORAL),
        (vec2(0.0, 1.0), Color32::from_rgb(92, 140, 246)),
        (vec2(-1.0, 0.0), Color32::from_rgb(242, 201, 76)),
    ] {
        painter.circle(
            buttons + d * s * 1.3,
            s * 0.72,
            color,
            Stroke::new(0.6, INK),
        );
    }
    // Two sticks.
    for x in [-0.16, 0.16] {
        painter.circle(
            c + vec2(x * w, h * 0.32),
            s * 1.0,
            Color32::from_rgb(70, 74, 86),
            Stroke::new(0.6, INK),
        );
    }
}

// ---------------------------------------------------------------- studios

/// Animation: a figure running, over a timeline with its keys.
pub(super) fn draw_animation(painter: &Painter, rect: Rect) {
    let track_y = rect.max.y - rect.height() * 0.12;
    let room = rect.with_max_y(track_y - 3.0);
    let mut scene = scene();
    figure(
        &mut scene,
        Vec3::ZERO,
        LAVENDER,
        Pose {
            stride: 1.0,
            arms_out: 0.1,
        },
    );
    scene.paint(painter, room);
    // Motion lines behind it.
    for (k, dy) in [0.3, 0.5, 0.7].into_iter().enumerate() {
        let y = room.min.y + room.height() * dy;
        let x = room.center().x - room.width() * (0.22 + 0.04 * k as f32);
        painter.line_segment(
            [pos2(x - rect.width() * 0.16, y), pos2(x, y)],
            Stroke::new(1.1, LAVENDER.gamma_multiply(0.7)),
        );
    }
    // The timeline: a bar with key diamonds.
    let bar = Rect::from_min_max(
        pos2(rect.min.x + 2.0, track_y - 0.7),
        pos2(rect.max.x - 2.0, track_y + 0.7),
    );
    painter.rect_filled(bar, 0.5, Color32::from_rgb(120, 126, 140));
    for (k, t) in [0.12_f32, 0.42, 0.7, 0.9].into_iter().enumerate() {
        let at = pos2(bar.min.x + bar.width() * t, track_y);
        let s = 2.6;
        painter.add(Shape::convex_polygon(
            vec![
                at + vec2(0.0, -s),
                at + vec2(s, 0.0),
                at + vec2(0.0, s),
                at + vec2(-s, 0.0),
            ],
            if k == 1 { WHITE } else { LAVENDER },
            Stroke::new(0.6, INK),
        ));
    }
}

/// Sequencer: a timeline of clips on lanes, with the playhead across them.
pub(super) fn draw_sequencer(painter: &Painter, rect: Rect) {
    let area = rect.shrink2(vec2(2.0, rect.height() * 0.08));
    painter.rect_filled(area, 2.5, DISPLAY);
    painter.rect_stroke(area, 2.5, Stroke::new(1.0, INK), egui::StrokeKind::Outside);
    let lanes = [
        (vec![(0.05, 0.45), (0.52, 0.9)], LAVENDER),
        (vec![(0.15, 0.7)], CORAL),
        (vec![(0.05, 0.3), (0.38, 0.62), (0.7, 0.95)], HEALTH),
    ];
    let top = area.min.y + area.height() * 0.2;
    let lane = area.height() * 0.26;
    for (row, (clips, color)) in lanes.iter().enumerate() {
        let y = top + row as f32 * lane;
        for &(a, b) in clips {
            let clip = Rect::from_min_max(
                pos2(area.min.x + area.width() * a, y),
                pos2(area.min.x + area.width() * b, y + lane * 0.7),
            );
            painter.rect_filled(clip, 1.5, *color);
        }
    }
    // The ruler along the top, then the playhead.
    let ruler = area.min.y + area.height() * 0.1;
    for k in 0..9 {
        let x = area.min.x + area.width() * (0.05 + 0.9 * k as f32 / 8.0);
        painter.line_segment(
            [pos2(x, ruler - 1.5), pos2(x, ruler + 1.0)],
            Stroke::new(0.8, TEXT.gamma_multiply(0.6)),
        );
    }
    let x = area.min.x + area.width() * 0.58;
    painter.line_segment(
        [pos2(x, area.min.y + 1.0), pos2(x, area.max.y - 1.0)],
        Stroke::new(1.3, WHITE),
    );
    painter.add(Shape::convex_polygon(
        vec![
            pos2(x - 3.0, area.min.y),
            pos2(x + 3.0, area.min.y),
            pos2(x, area.min.y + 4.0),
        ],
        WHITE,
        Stroke::NONE,
    ));
}

/// Character Studio: a character standing in a studio's frame.
pub(super) fn draw_character_studio(painter: &Painter, rect: Rect) {
    let inner = rect.shrink2(vec2(rect.width() * 0.2, rect.height() * 0.1));
    let mut scene = scene();
    figure(&mut scene, Vec3::ZERO, LAVENDER, super::gameplay::STANDING);
    scene.paint(painter, inner);
    corner_marks(painter, rect.shrink(1.5), LAVENDER);
}

/// Face Studio: a smiling face with its rig's control dots.
pub(super) fn draw_face_studio(painter: &Painter, rect: Rect) {
    let c = rect.center();
    let r = rect.height() * 0.42;
    painter.circle(c, r, SKIN, Stroke::new(1.0, INK));
    let eye = r * 0.13;
    for x in [-0.36, 0.36] {
        let at = c + vec2(x * r, -r * 0.15);
        painter.circle_filled(at, eye, INK);
        // Brows.
        painter.line_segment(
            [
                at + vec2(-r * 0.18, -r * 0.3),
                at + vec2(r * 0.18, -r * 0.36),
            ],
            Stroke::new(1.2, INK),
        );
    }
    let smile: Vec<Pos2> = (0..=10)
        .map(|k| {
            let t = std::f32::consts::PI * (0.15 + 0.7 * k as f32 / 10.0);
            c + vec2(t.cos() * r * 0.45, r * 0.12 + t.sin() * r * 0.32)
        })
        .collect();
    painter.add(Shape::line(smile, Stroke::new(1.3, INK)));
    // The rig's dots: brows and mouth corners.
    for d in [
        vec2(-0.55, -0.5),
        vec2(0.55, -0.5),
        vec2(-0.45, 0.3),
        vec2(0.45, 0.3),
        vec2(0.0, 0.62),
    ] {
        painter.circle(c + d * r, 1.9, LAVENDER, Stroke::new(0.7, INK));
    }
    corner_marks(painter, rect.shrink(1.5), LAVENDER);
}

// ------------------------------------------------------------- panels

/// One of the editor's panels as a standing metal board, turned to face
/// the eye, with an accent title bar and `draw` putting rects on its dark
/// face under it.
pub(super) fn board<F: FnOnce(&mut Face, &Look)>(painter: &Painter, rect: Rect, draw: F) {
    let look = look(painter);
    let mut scene = metal_scene(&look);
    let (w, h) = (2.6, 3.2);
    let low = Vec3::new(-w / 2.0, 0.0, -0.2);
    let high = Vec3::new(w / 2.0, h, 0.0);
    let c = corners(low, high).map(turned);
    let inside = turned((low + high) / 2.0);
    for quad in [
        [0, 1, 3, 2],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
        [0, 2, 6, 4],
        [1, 3, 7, 5],
    ] {
        scene.face(quad.iter().map(|&i| c[i]).collect(), inside, look.body);
    }
    let mut face = Face {
        scene,
        origin: Vec3::new(-w / 2.0 + 0.14, h - 0.14, 0.01),
        size: (w - 0.28, h - 0.28),
    };
    face.rect((0.0, 0.0), (1.0, 1.0), inset(&look));
    face.rect((0.0, 0.0), (1.0, 0.14), look.accent);
    draw(&mut face, &look);
    face.scene.paint(painter, rect);
}

/// A panel's dark face.
pub(super) fn inset(look: &Look) -> Color32 {
    crate::theme::mix(look.body, Color32::BLACK, 0.36)
}

/// A light bar of "text" in the look's line colour.
pub(super) fn line_bar(face: &mut Face, look: &Look, (u, v): (f32, f32), width: f32) {
    face.rect((u, v), (u + width, v + 0.07), look.line);
}

/// Explorer: the scene's tree, a folder with parts and a script under it,
/// joined by guide lines.
pub(crate) fn draw_explorer(painter: &Painter, rect: Rect) {
    board(painter, rect, |face, look| {
        let guide = crate::theme::mix(look.body, Color32::BLACK, 0.4);
        face.rect((0.13, 0.33), (0.17, 0.86), guide);
        for (k, (u, v, width)) in [
            (0.06, 0.22, 0.6),
            (0.24, 0.38, 0.5),
            (0.24, 0.54, 0.42),
            (0.24, 0.7, 0.46),
            (0.24, 0.86, 0.36),
        ]
        .into_iter()
        .enumerate()
        {
            if k > 0 {
                face.rect((0.15, v - 0.015), (u, v + 0.015), guide);
            }
            let mark = if k == 2 { look.accent } else { look.body };
            face.rect((u, v - 0.055), (u + 0.13, v + 0.055), mark);
            line_bar(face, look, (u + 0.18, v - 0.035), width);
        }
    });
}

/// Properties: rows of names and values, a slider and a colour swatch.
pub(crate) fn draw_properties(painter: &Painter, rect: Rect) {
    board(painter, rect, |face, look| {
        let well = crate::theme::mix(look.body, Color32::BLACK, 0.45);
        for v in [0.22, 0.4, 0.58, 0.76] {
            face.rect((0.06, v + 0.02), (0.36, v + 0.08), look.line);
            face.rect((0.44, v - 0.02), (0.94, v + 0.12), well);
        }
        // Size: a slider in the second value.
        face.rect((0.48, 0.44), (0.9, 0.48), look.line);
        face.rect((0.62, 0.41), (0.68, 0.51), look.accent);
        // Colour: a swatch in the third.
        face.rect((0.48, 0.59), (0.62, 0.69), look.accent);
    });
}

/// Console: printed lines after a prompt, one warning and one error.
pub(crate) fn draw_console(painter: &Painter, rect: Rect) {
    board(painter, rect, |face, look| {
        for (v, width) in [(0.24, 0.7), (0.38, 0.5), (0.52, 0.62)] {
            line_bar(face, look, (0.06, v), width);
        }
        face.rect((0.06, 0.66), (0.8, 0.74), CORAL);
        // The prompt: an accent ">" and the cursor.
        face.rect((0.06, 0.8), (0.14, 0.9), look.accent);
        face.rect((0.2, 0.8), (0.26, 0.9), look.line);
    });
}

/// Assets: a grid of tiles, each holding a small model.
pub(crate) fn draw_assets(painter: &Painter, rect: Rect) {
    board(painter, rect, |face, look| {
        let well = crate::theme::mix(look.body, Color32::BLACK, 0.45);
        for k in 0..6 {
            let (u, v) = (0.07 + (k % 2) as f32 * 0.46, 0.22 + (k / 2) as f32 * 0.26);
            face.rect((u, v), (u + 0.4, v + 0.22), well);
            let mark = if k == 0 { look.accent } else { look.body };
            face.rect((u + 0.12, v + 0.04), (u + 0.28, v + 0.18), mark);
        }
    });
}

/// Scene: three floors stacked apart, a level each, as Levels, Layers and
/// Tags sort the scene.
pub(crate) fn draw_scene_panels(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = metal_scene(&look);
    for k in 0..3 {
        let y = k as f32 * 0.9;
        scene.layer = k as f32;
        let color = if k == 2 {
            crate::theme::mix(look.body, look.accent, 0.6)
        } else {
            look.body
        };
        tinted(
            &mut scene,
            &look,
            Vec3::new(-1.4, y, -1.4),
            Vec3::new(1.4, y + 0.22, 1.4),
            color,
        );
    }
    scene.paint(painter, rect);
}
