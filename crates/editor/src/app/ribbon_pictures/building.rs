//! The Architecture group's pictures: Quick Building, a finished house
//! with an accent roof, and Floor Plan, a plate with low walls
//! standing on it, as a small metal model in the polished look; its floor
//! takes the accent, paler. (The plan tools' ribbon pictures went with
//! their buttons on 2026-12-29: the tools are in the floor plan's pill,
//! with the panel's own pictures, `plan_tool_icons.rs`.)

use super::*;

fn p(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The pale accent of floors.
fn floor_color(look: &Look) -> Color32 {
    crate::theme::mix(look.body, look.glass, 0.45)
}

/// Floor Plan: a plate with a plan's low walls standing on it, two rooms
/// and a door gap, as the plan is drawn before it's built up.
pub(crate) fn draw_floor_plan(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = metal_scene(&look);
    tinted(
        &mut scene,
        &look,
        p(-1.7, 0.0, -1.4),
        p(1.7, 0.1, 1.4),
        floor_color(&look),
    );
    scene.layer = 1.0;
    let (t, h) = (0.12, 0.75);
    let walls = [
        // Back and left, the full length.
        (p(-1.5, 0.1, -1.2), p(1.5, h, -1.2 + t)),
        (p(-1.5, 0.1, -1.2), p(-1.5 + t, h, 1.2)),
        // Right, and the front with its door gap.
        (p(1.5 - t, 0.1, -1.2), p(1.5, h, 1.2)),
        (p(-1.5, 0.1, 1.2 - t), p(-0.3, h, 1.2)),
        (p(0.4, 0.1, 1.2 - t), p(1.5, h, 1.2)),
        // The wall between the rooms.
        (p(0.2, 0.1, -1.2), p(0.2 + t, h, 0.5)),
    ];
    for (k, (low, high)) in walls.into_iter().enumerate() {
        scene.layer = 1.0 + k as f32 * 0.01;
        metal(&mut scene, &look, low, high);
    }
    scene.paint(painter, rect);
}

/// Quick Building: a finished house, made for you, as a solid metal block
/// with a gable roof in the accent and a sparkle at its corner, so it
/// reads apart from Floor Plan's low walls you draw yourself.
pub(crate) fn draw_quick_building(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = metal_scene(&look);
    // The walls, a box.
    let (x, z, h) = (1.3, 1.0, 1.0);
    metal(&mut scene, &look, p(-x, 0.0, -z), p(x, h, z));
    // The roof: two slopes meeting at a ridge along x, with gable ends.
    scene.layer = 1.0;
    let (eave, ridge) = (h, h + 0.85);
    let over = 0.12;
    let inside = p(0.0, h + 0.3, 0.0);
    let roof = crate::theme::mix(look.accent, look.body, 0.25);
    for side in [-1.0f32, 1.0] {
        scene.face(
            vec![
                p(-x - over, eave, side * (z + over)),
                p(x + over, eave, side * (z + over)),
                p(x + over, ridge, 0.0),
                p(-x - over, ridge, 0.0),
            ],
            inside,
            roof,
        );
    }
    for end in [-x, x] {
        scene.face(
            vec![p(end, eave, -z), p(end, eave, z), p(end, ridge - 0.08, 0.0)],
            inside,
            look.body,
        );
    }
    scene.paint(painter, rect);
    // A small sparkle at the top right: made for you.
    let at = rect.right_top() + egui::vec2(-rect.width() * 0.16, rect.height() * 0.18);
    let r = rect.width() * 0.11;
    let color = look.accent;
    for (dx, dy) in [(1.0, 0.0), (0.0, 1.0)] {
        painter.line_segment(
            [at - egui::vec2(dx, dy) * r, at + egui::vec2(dx, dy) * r],
            egui::Stroke::new(1.6, color),
        );
    }
}
