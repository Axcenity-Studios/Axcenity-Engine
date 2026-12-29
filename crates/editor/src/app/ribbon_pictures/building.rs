//! The Architecture group's pictures: each piece the tool draws, as a
//! small metal model in the polished look (a plate with low walls for
//! Floor Plan, a wall, a corner of a room, a wall with a door or a window
//! in it, steps, a ramp with the accent's arrow up it, and so on). Glass
//! and floors take the accent, paler.

use super::*;
use crate::viewport::floor_plan::PlanTool;

fn p(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A Floor Plan tool's picture.
pub(crate) fn draw_plan_tool(painter: &Painter, rect: Rect, tool: PlanTool) {
    let look = look(painter);
    let mut scene = metal_scene(&look);
    match tool {
        PlanTool::Wall => wall(&mut scene, &look),
        PlanTool::Room => room(&mut scene, &look),
        PlanTool::Door => door(&mut scene, &look),
        PlanTool::Window => window(&mut scene, &look),
        PlanTool::Stairs => stairs(&mut scene, &look),
        PlanTool::Ramp => ramp(&mut scene, &look),
        PlanTool::Railing => railing(&mut scene, &look),
        PlanTool::Column => column(&mut scene, &look),
        PlanTool::Beam => beam(&mut scene, &look),
        PlanTool::Porch => porch(&mut scene, &look),
        PlanTool::Skylight => skylight(&mut scene, &look),
        // Not on the ribbon: the Floor Plan panel's own drawings.
        tool => {
            return super::super::plan_tool_icons::draw_tool(painter, rect, look.accent, tool);
        }
    }
    scene.paint(painter, rect);
}

/// The pale accent of floors.
fn floor_color(look: &Look) -> Color32 {
    crate::theme::mix(look.body, look.glass, 0.45)
}

/// A darker metal, for roofs and door leaves.
fn dark(look: &Look) -> Color32 {
    crate::theme::mix(look.body, Color32::BLACK, 0.3)
}

/// A flat rect on the face that looks toward +z at `z`, from `(x0, y0)`
/// to `(x1, y1)`, drawn over it.
fn on_front(scene: &mut Scene, (x0, y0): (f32, f32), (x1, y1): (f32, f32), z: f32, color: Color32) {
    let layer = scene.layer;
    scene.layer = layer + 0.2;
    let inside = p((x0 + x1) / 2.0, (y0 + y1) / 2.0, z - 1.0);
    scene.face(
        vec![p(x0, y0, z), p(x1, y0, z), p(x1, y1, z), p(x0, y1, z)],
        inside,
        color,
    );
    scene.layer = layer;
}

/// Wall: one straight length of wall standing on its footing.
fn wall(scene: &mut Scene, look: &Look) {
    tinted(
        scene,
        look,
        p(-1.5, 0.0, -0.45),
        p(1.5, 0.1, 0.45),
        floor_color(look),
    );
    scene.layer = 1.0;
    metal(scene, look, p(-1.35, 0.1, -0.15), p(1.35, 2.0, 0.15));
}

/// Room: a floor closed in by walls on its back and left.
fn room(scene: &mut Scene, look: &Look) {
    tinted(
        scene,
        look,
        p(-1.4, 0.0, -1.4),
        p(1.4, 0.12, 1.4),
        floor_color(look),
    );
    scene.layer = 1.0;
    metal(scene, look, p(-1.4, 0.12, -1.4), p(1.4, 1.5, -1.22));
    metal(scene, look, p(-1.4, 0.12, -1.22), p(-1.22, 1.5, 1.4));
}

/// Door: a wall with a door leaf in it and the accent's handle.
fn door(scene: &mut Scene, look: &Look) {
    metal(scene, look, p(-1.3, 0.0, -0.15), p(1.3, 2.2, 0.15));
    // The frame, the leaf and the handle.
    on_front(scene, (-0.6, 0.0), (0.6, 1.72), 0.15, look.body);
    scene.layer = 0.3;
    on_front(scene, (-0.5, 0.0), (0.5, 1.62), 0.15, dark(look));
    scene.layer = 0.6;
    on_front(scene, (0.26, 0.74), (0.38, 0.86), 0.15, look.accent);
    scene.layer = 0.0;
}

/// Window: a wall with a framed pane of glass and a sill.
fn window(scene: &mut Scene, look: &Look) {
    metal(scene, look, p(-1.3, 0.0, -0.15), p(1.3, 2.0, 0.15));
    on_front(scene, (-0.72, 0.62), (0.72, 1.6), 0.15, dark(look));
    scene.layer = 0.3;
    on_front(scene, (-0.62, 0.72), (-0.04, 1.5), 0.15, look.glass);
    on_front(scene, (0.04, 0.72), (0.62, 1.5), 0.15, look.glass);
    scene.layer = 1.0;
    metal(scene, look, p(-0.85, 0.5, -0.15), p(0.85, 0.62, 0.32));
    scene.layer = 0.0;
}

/// Stairs: four steps climbing away from us.
fn stairs(scene: &mut Scene, look: &Look) {
    for k in 0..4 {
        let (z0, z1) = (1.2 - (k + 1) as f32 * 0.6, 1.2 - k as f32 * 0.6);
        scene.layer = k as f32 * 0.1;
        metal(
            scene,
            look,
            p(-0.9, 0.0, z0),
            p(0.9, (k + 1) as f32 * 0.45, z1),
        );
    }
    scene.layer = 0.0;
}

/// Ramp: a sloping slab with the accent's arrow up it.
fn ramp(scene: &mut Scene, look: &Look) {
    let (x0, x1, z0, z1, top) = (-0.9, 0.9, -1.5, 1.5, 1.1);
    let inside = p(0.0, 0.3, -0.6);
    for x in [x0, x1] {
        scene.face(
            vec![p(x, 0.0, z0), p(x, top, z0), p(x, 0.0, z1)],
            inside,
            dark(look),
        );
    }
    scene.face(
        vec![
            p(x0, top, z0),
            p(x1, top, z0),
            p(x1, 0.0, z1),
            p(x0, 0.0, z1),
        ],
        inside,
        floor_color(look),
    );
    scene.face(
        vec![
            p(x0, 0.0, z0),
            p(x1, 0.0, z0),
            p(x1, top, z0),
            p(x0, top, z0),
        ],
        inside,
        dark(look),
    );
    scene.layer = 1.0;
    let on_slope = |t: f32| p(0.0, top * t + 0.03, z1 + (z0 - z1) * t);
    scene.arrow(
        vec![on_slope(0.12), on_slope(0.88)],
        Stroke::new(1.6, look.accent),
    );
    scene.layer = 0.0;
}

/// Railing: posts along a floor's edge under a top rail.
fn railing(scene: &mut Scene, look: &Look) {
    tinted(
        scene,
        look,
        p(-1.8, 0.0, -0.4),
        p(1.8, 0.12, 0.4),
        floor_color(look),
    );
    scene.layer = 1.0;
    for k in 0..6 {
        let x = -1.6 + k as f32 * 0.64;
        metal(
            scene,
            look,
            p(x - 0.06, 0.12, -0.06),
            p(x + 0.06, 1.3, 0.06),
        );
    }
    scene.layer = 2.0;
    metal(scene, look, p(-1.7, 1.3, -0.12), p(1.7, 1.46, 0.12));
    scene.layer = 0.0;
}

/// Column: a square shaft on its base, under its cap.
fn column(scene: &mut Scene, look: &Look) {
    metal(scene, look, p(-0.6, 0.0, -0.6), p(0.6, 0.25, 0.6));
    scene.layer = 1.0;
    metal(scene, look, p(-0.35, 0.25, -0.35), p(0.35, 2.6, 0.35));
    scene.layer = 2.0;
    metal(scene, look, p(-0.6, 2.6, -0.6), p(0.6, 2.85, 0.6));
    scene.layer = 0.0;
}

/// Beam: a steel I-beam lying along, its I showing at the near end.
fn beam(scene: &mut Scene, look: &Look) {
    let (x0, x1) = (-2.0, 2.0);
    metal(scene, look, p(x0, 0.0, -0.4), p(x1, 0.14, 0.4));
    scene.layer = 1.0;
    metal(scene, look, p(x0, 0.14, -0.08), p(x1, 0.76, 0.08));
    scene.layer = 2.0;
    metal(scene, look, p(x0, 0.76, -0.4), p(x1, 0.9, 0.4));
    scene.layer = 0.0;
}

/// Porch: a deck against a wall, its roof on two posts.
fn porch(scene: &mut Scene, look: &Look) {
    metal(scene, look, p(-1.5, 0.0, -1.1), p(1.5, 1.9, -0.9));
    scene.layer = 1.0;
    tinted(
        scene,
        look,
        p(-1.5, 0.0, -0.9),
        p(1.5, 0.16, 1.0),
        floor_color(look),
    );
    scene.layer = 2.0;
    for x in [-1.25, 1.25] {
        metal(scene, look, p(x - 0.08, 0.16, 0.7), p(x + 0.08, 1.7, 0.86));
    }
    scene.layer = 3.0;
    tinted(
        scene,
        look,
        p(-1.65, 1.7, -1.1),
        p(1.65, 1.86, 1.1),
        dark(look),
    );
    scene.layer = 0.0;
}

/// Skylight: a framed pane of the accent's glass set in a flat roof.
fn skylight(scene: &mut Scene, look: &Look) {
    tinted(
        scene,
        look,
        p(-1.3, 0.0, -1.2),
        p(1.3, 0.3, 1.2),
        dark(look),
    );
    scene.layer = 1.0;
    metal(scene, look, p(-0.8, 0.3, -0.7), p(0.8, 0.75, 0.7));
    let layer = scene.layer;
    scene.layer = layer + 0.2;
    let y = 0.75;
    scene.face(
        vec![
            p(-0.64, y, -0.54),
            p(0.64, y, -0.54),
            p(0.64, y, 0.54),
            p(-0.64, y, 0.54),
        ],
        p(0.0, 0.0, 0.0),
        look.glass,
    );
    scene.layer = 0.0;
}

/// Roof: a gable roof over a house's walls, its eaves overhanging.
pub(crate) fn draw_roof(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = metal_scene(&look);
    metal(&mut scene, &look, p(-1.2, 0.0, -1.0), p(1.2, 1.0, 1.0));
    scene.layer = 1.0;
    let roof = dark(&look);
    let (x0, x1, z0, z1, eave, ridge) = (-1.45, 1.45, -1.2, 1.2, 0.9, 2.0);
    let inside = p(0.0, 1.3, 0.0);
    // The two slopes, the ridge along z, then the gable ends.
    scene.face(
        vec![
            p(x0, eave, z0),
            p(0.0, ridge, z0),
            p(0.0, ridge, z1),
            p(x0, eave, z1),
        ],
        inside,
        roof,
    );
    scene.face(
        vec![
            p(x1, eave, z0),
            p(0.0, ridge, z0),
            p(0.0, ridge, z1),
            p(x1, eave, z1),
        ],
        inside,
        roof,
    );
    for z in [z0 + 0.2, z1 - 0.2] {
        scene.face(
            vec![p(-1.2, 1.0, z), p(1.2, 1.0, z), p(0.0, ridge - 0.12, z)],
            inside,
            look.body,
        );
    }
    scene.paint(painter, rect);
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
