//! The Tools group's pictures: light line drawings with a little depth,
//! as a small metal part with what each tool does to it (arrows to move
//! it, a bigger outline to resize it to, a turning arrow round it), the
//! pointer for Select, and its pivot in the accent for the pivot buttons.

use super::*;
use crate::gizmo::Tool;

/// `tool`'s picture, fitted into `rect`.
pub(crate) fn draw_tool(painter: &Painter, rect: Rect, tool: Tool) {
    let look = look(painter);
    let frame = Frame::new(rect);
    match tool {
        Tool::Select => select(painter, &frame, &look),
        Tool::Move => moving(painter, &frame, &look),
        Tool::Scale => resize(painter, &frame, &look),
        Tool::Rotate => rotate(painter, &frame, &look),
        Tool::Transform => transform(painter, &frame, &look),
        // The Part Tools (Build tab) have pictures of their own.
        _ => {}
    }
}

/// A square in the middle of a picture's room, with points in it from
/// (0, 0) top left to (1, 1) bottom right.
pub(super) struct Frame {
    min: Pos2,
    side: f32,
}

impl Frame {
    pub(super) fn new(rect: Rect) -> Frame {
        let side = rect.width().min(rect.height());
        Frame {
            min: rect.center() - vec2(side, side) / 2.0,
            side,
        }
    }

    pub(super) fn at(&self, x: f32, y: f32) -> Pos2 {
        self.min + vec2(x, y) * self.side
    }

    /// The rect from `(x0, y0)` to `(x1, y1)`.
    pub(super) fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(self.at(x0, y0), self.at(x1, y1))
    }

    /// A length, as a share of the side.
    pub(super) fn len(&self, share: f32) -> f32 {
        share * self.side
    }
}

/// The small metal cube most tools act on, fitted into `rect`.
pub(super) fn cube(painter: &Painter, look: &Look, rect: Rect) {
    let mut scene = metal_scene(look);
    metal(&mut scene, look, Vec3::splat(-1.0), Vec3::splat(1.0));
    scene.paint(painter, rect);
}

/// The pointer: filled with the line colour and outlined in the edge, its
/// tip at `tip`, `size` points tall.
pub(super) fn pointer(painter: &Painter, look: &Look, tip: Pos2, size: f32) {
    let s = size / 16.0;
    let points = [
        (0.0, 0.0),
        (0.0, 14.0),
        (3.6, 10.6),
        (6.4, 16.0),
        (8.6, 15.0),
        (5.9, 9.8),
        (10.6, 9.8),
    ]
    .map(|(x, y)| tip + vec2(x * s, y * s));
    // Not convex: drawn as a fan from the tip, which every point sees.
    let mut mesh = egui::Mesh::default();
    for p in points {
        mesh.colored_vertex(p, look.line);
    }
    for k in 1..points.len() as u32 - 1 {
        mesh.add_triangle(0, k, k + 1);
    }
    painter.add(Shape::mesh(mesh));
    let mut ring = points.to_vec();
    ring.push(points[0]);
    painter.add(Shape::line(ring, look.edge));
}

/// `rect`'s outline in dashes, three to a side.
fn dashed_rect(painter: &Painter, rect: Rect, stroke: Stroke) {
    let sides = [
        (rect.left_top(), rect.right_top()),
        (rect.right_top(), rect.right_bottom()),
        (rect.right_bottom(), rect.left_bottom()),
        (rect.left_bottom(), rect.left_top()),
    ];
    for (a, b) in sides {
        for k in 0..3 {
            let t0 = (k as f32 + 0.2) / 3.0;
            let t1 = (k as f32 + 0.8) / 3.0;
            painter.line_segment([a.lerp(b, t0), a.lerp(b, t1)], stroke);
        }
    }
}

/// Select: the pointer clicking a part, with the accent's dashed box
/// round it.
fn select(painter: &Painter, frame: &Frame, look: &Look) {
    let around = frame.rect(0.04, 0.06, 0.62, 0.64);
    cube(painter, look, around.shrink(frame.len(0.1)));
    dashed_rect(painter, around, Stroke::new(1.3, look.accent));
    pointer(painter, look, frame.at(0.44, 0.38), frame.len(0.62));
}

/// Move: a part with four arrows out across the ground.
fn moving(painter: &Painter, frame: &Frame, look: &Look) {
    cube(painter, look, frame.rect(0.33, 0.33, 0.67, 0.67));
    for (x, y) in [(0.5, 0.02), (0.5, 0.98), (0.02, 0.5), (0.98, 0.5)] {
        let from = frame.at(0.5 + (x - 0.5) * 0.42, 0.5 + (y - 0.5) * 0.42);
        thin(painter, &[from, frame.at(x, y)], look.line, 1.7, true);
    }
}

/// Resize: a small part, the dashed outline of the size it's pulled to,
/// and the accent's arrow from the part's corner past the outline's.
fn resize(painter: &Painter, frame: &Frame, look: &Look) {
    dashed_rect(
        painter,
        frame.rect(0.08, 0.06, 0.9, 0.88),
        Stroke::new(1.2, look.line),
    );
    cube(painter, look, frame.rect(0.08, 0.5, 0.46, 0.88));
    thin(
        painter,
        &[frame.at(0.44, 0.52), frame.at(0.95, 0.02)],
        look.accent,
        1.7,
        true,
    );
}

/// Rotate: a part with a turning arrow round it.
fn rotate(painter: &Painter, frame: &Frame, look: &Look) {
    cube(painter, look, frame.rect(0.3, 0.3, 0.7, 0.7));
    let centre = frame.at(0.5, 0.5);
    let radius = frame.len(0.42);
    // From the top right round the bottom to the top left, then up.
    let points: Vec<Pos2> = (0..=28)
        .map(|k| {
            let t = -1.2 + 5.0 * k as f32 / 28.0;
            centre + vec2(t.cos(), t.sin()) * radius
        })
        .collect();
    thin(painter, &points, look.line, 1.7, true);
}

/// Transform: a part with its three axes drawn out of it.
fn transform(painter: &Painter, frame: &Frame, look: &Look) {
    let origin = frame.at(0.46, 0.62);
    cube(painter, look, frame.rect(0.3, 0.46, 0.62, 0.78));
    for (end, color) in [
        (frame.at(0.46, 0.04), AXIS_Y),
        (frame.at(0.98, 0.84), AXIS_X),
        (frame.at(0.02, 0.92), AXIS_Z),
    ] {
        thin(painter, &[origin, end], color, 1.6, true);
    }
}

/// Edit Pivot: a part with its pivot, the accent's crosshair, moved out to
/// its top front corner.
pub(crate) fn draw_edit_pivot(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let frame = Frame::new(rect);
    cube(painter, &look, frame.rect(0.06, 0.2, 0.8, 0.94));
    crosshair(painter, &look, frame.at(0.68, 0.3), frame.len(0.17));
}

/// Reset Pivot: a curved arrow carrying the pivot from a corner back to
/// the part's middle, where the accent's dot is.
pub(crate) fn draw_reset_pivot(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let frame = Frame::new(rect);
    let room = frame.rect(0.02, 0.24, 0.74, 0.96);
    cube(painter, &look, room);
    let middle = room.center() + vec2(0.0, -frame.len(0.02));
    // A faint ring where the pivot was.
    let from = frame.at(0.86, 0.14);
    painter.circle_stroke(
        from,
        frame.len(0.08),
        Stroke::new(1.1, look.line.gamma_multiply(0.7)),
    );
    let bend = frame.at(0.5, -0.04);
    let end = middle - vec2(0.0, frame.len(0.1));
    let points: Vec<Pos2> = (0..=16)
        .map(|k| {
            let t = k as f32 / 16.0;
            from.lerp(bend, t).lerp(bend.lerp(end, t), t)
        })
        .collect();
    thin(painter, &points, look.line, 1.7, true);
    painter.circle(middle, frame.len(0.08), look.accent, look.edge);
}

/// The pivot: a ring with four ticks and a dot, in the accent.
pub(super) fn crosshair(painter: &Painter, look: &Look, at: Pos2, radius: f32) {
    let stroke = Stroke::new(1.6, look.accent);
    painter.circle_stroke(at, radius, stroke);
    for d in [
        vec2(1.0, 0.0),
        vec2(-1.0, 0.0),
        vec2(0.0, 1.0),
        vec2(0.0, -1.0),
    ] {
        painter.line_segment([at + d * (radius * 0.55), at + d * (radius * 1.5)], stroke);
    }
    painter.circle_filled(at, radius * 0.3, look.accent);
}
