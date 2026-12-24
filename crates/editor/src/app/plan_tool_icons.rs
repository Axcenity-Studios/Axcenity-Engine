//! The Floor Plan panel's tool row as picture cards, in the look of the
//! option pictures (`option_pictures.rs`, Paul's icon sheet): each tool
//! shows a small coloured drawing of what it makes, over its name.
//! Doors, windows, openings and stairs reuse the option pictures of their
//! first preset or shape; the rest are drawn here.

use axcenity_procedural::floor_plan::{PRESETS, StairShape};
use axcenity_render::glam::Vec3;
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, vec2};

use super::option_pictures::{
    GLASS_TOP, HOUSE, INK, RAIL, ROOF, Scene, TRIM, WOOD, WOOD_DARK, WOOD_LIGHT, card, draw_door,
    draw_opening, draw_stairs, draw_window,
};
use super::*;
use crate::viewport::floor_plan::PlanTool;

/// Points across and up a tool's picture: smaller than an option's, as
/// there are thirteen tools in the row.
const PICTURE: egui::Vec2 = egui::vec2(34.0, 26.0);

const CONCRETE: Color32 = Color32::from_rgb(196, 200, 206);

/// A tool's card, lit when `on`.
pub(crate) fn tool_button(ui: &mut egui::Ui, on: bool, tool: PlanTool) -> egui::Response {
    card(ui, on, tool.label(), PICTURE, |painter, rect, accent| {
        draw_tool(painter, rect, accent, tool);
    })
}

/// `tool`'s picture, fitted into `rect`.
pub(crate) fn draw_tool(painter: &Painter, rect: Rect, accent: Color32, tool: PlanTool) {
    let preset = |name: &str| PRESETS.iter().find(|p| p.name == name);
    match tool {
        PlanTool::Select => draw_select(painter, rect, accent),
        PlanTool::Door => {
            if let Some(door) = preset("Panel Door") {
                draw_door(painter, rect, door);
            }
        }
        PlanTool::Window => {
            if let Some(window) = preset("Single") {
                draw_window(painter, rect, window);
            }
        }
        PlanTool::Opening => {
            if let Some(opening) = preset("Opening") {
                draw_opening(painter, rect, opening);
            }
        }
        PlanTool::Stairs => draw_stairs(painter, rect, accent, StairShape::Straight, false),
        tool => {
            let mut scene = house_view();
            match tool {
                PlanTool::Wall => walls(&mut scene),
                PlanTool::Room => room(&mut scene),
                PlanTool::Ramp => ramp(&mut scene, accent),
                PlanTool::Railing => railing(&mut scene),
                PlanTool::Column => column(&mut scene),
                PlanTool::Beam => beam(&mut scene),
                PlanTool::Porch => porch(&mut scene),
                PlanTool::Skylight => skylight(&mut scene),
                _ => scene.cuboid(Vec3::ZERO, Vec3::ONE, HOUSE),
            }
            scene.paint(painter, rect);
        }
    }
}

/// Seen as the roof pictures are: from the front right, lit from the
/// front left.
fn house_view() -> Scene {
    Scene::new(Vec3::new(0.72, 0.62, 1.0), Vec3::new(-0.35, 1.0, 0.6))
}

/// A dashed selection box with the pointer over its corner.
fn draw_select(painter: &Painter, rect: Rect, accent: Color32) {
    let frame = Rect::from_min_max(
        rect.min + vec2(rect.width() * 0.12, rect.height() * 0.1),
        rect.min + vec2(rect.width() * 0.62, rect.height() * 0.62),
    );
    painter.rect_filled(frame, 1.0, accent.gamma_multiply(0.25));
    let corners = [
        frame.left_top(),
        frame.right_top(),
        frame.right_bottom(),
        frame.left_bottom(),
        frame.left_top(),
    ];
    painter.extend(Shape::dashed_line(
        &corners,
        Stroke::new(1.0, accent),
        2.5,
        1.5,
    ));
    // The pointer: an arrow with a tail, its tip on the box's corner.
    let tip = frame.center() + vec2(frame.width() * 0.2, 0.0);
    let size = (rect.max.y - tip.y) / 15.5;
    let at = |x: f32, y: f32| tip + vec2(x, y) * size;
    let points: [Pos2; 7] = [
        at(0.0, 0.0),
        at(0.0, 13.0),
        at(3.4, 10.0),
        at(5.8, 15.2),
        at(8.0, 14.2),
        at(5.6, 9.2),
        at(10.0, 9.2),
    ];
    // Not convex, so a mesh of triangles, then its outline.
    let mut mesh = egui::Mesh::default();
    for &p in &points {
        mesh.colored_vertex(p, Color32::WHITE);
    }
    for [a, b, c] in [[0, 1, 2], [0, 2, 5], [0, 5, 6], [2, 3, 4], [2, 4, 5]] {
        mesh.add_triangle(a, b, c);
    }
    painter.add(Shape::mesh(mesh));
    painter.add(Shape::closed_line(points.to_vec(), Stroke::new(0.9, INK)));
}

/// Two walls meeting at a corner.
fn walls(scene: &mut Scene) {
    let (height, thick) = (0.9, 0.16);
    scene.cuboid(Vec3::ZERO, Vec3::new(2.0, height, thick), HOUSE);
    scene.cuboid(
        Vec3::new(0.0, 0.0, thick),
        Vec3::new(thick, height, 1.3),
        HOUSE,
    );
}

/// A wooden floor with walls along its back and left.
fn room(scene: &mut Scene) {
    let (w, d) = (1.6, 1.25);
    scene.cuboid(Vec3::new(0.0, -0.06, 0.0), Vec3::new(w, 0.0, d), WOOD_LIGHT);
    scene.layer = 1.0;
    scene.cuboid(Vec3::ZERO, Vec3::new(w, 0.55, 0.1), HOUSE);
    scene.cuboid(Vec3::new(0.0, 0.0, 0.1), Vec3::new(0.1, 0.55, d), HOUSE);
}

/// A concrete wedge rising away, an arrow up it.
fn ramp(scene: &mut Scene, accent: Color32) {
    let (w, h, l) = (0.9, 0.55, 1.6);
    let inside = Vec3::new(w / 2.0, h / 4.0, l / 3.0);
    let p = Vec3::new;
    for face in [
        vec![p(0.0, 0.0, l), p(w, 0.0, l), p(w, h, 0.0), p(0.0, h, 0.0)],
        vec![
            p(0.0, 0.0, 0.0),
            p(w, 0.0, 0.0),
            p(w, h, 0.0),
            p(0.0, h, 0.0),
        ],
        vec![p(w, 0.0, 0.0), p(w, 0.0, l), p(w, h, 0.0)],
        vec![p(0.0, 0.0, 0.0), p(0.0, 0.0, l), p(0.0, h, 0.0)],
        vec![
            p(0.0, 0.0, 0.0),
            p(w, 0.0, 0.0),
            p(w, 0.0, l),
            p(0.0, 0.0, l),
        ],
    ] {
        scene.face(face, inside, CONCRETE);
    }
    scene.layer = 1.0;
    let lift = 0.05;
    scene.arrow(
        vec![
            p(w / 2.0, lift + h * 0.12, l * 0.88),
            p(w / 2.0, h * 0.88 + lift, l * 0.12),
        ],
        Stroke::new(1.4, accent),
    );
}

/// Posts and a wooden handrail along a strip of floor.
fn railing(scene: &mut Scene) {
    let length = 2.0;
    scene.cuboid(
        Vec3::new(-0.1, -0.06, -0.15),
        Vec3::new(length + 0.1, 0.0, 0.35),
        CONCRETE,
    );
    scene.layer = 1.0;
    let (high, z) = (0.85, 0.1);
    let posts = 6;
    for i in 0..posts {
        let x = length * i as f32 / (posts - 1) as f32;
        let width = if i == 0 || i == posts - 1 { 1.6 } else { 0.9 };
        scene.line(
            vec![Vec3::new(x, 0.0, z), Vec3::new(x, high, z)],
            Stroke::new(width, RAIL),
        );
    }
    scene.line(
        vec![Vec3::new(0.0, 0.12, z), Vec3::new(length, 0.12, z)],
        Stroke::new(0.9, RAIL),
    );
    scene.line(
        vec![Vec3::new(-0.04, high, z), Vec3::new(length + 0.04, high, z)],
        Stroke::new(1.8, WOOD_DARK),
    );
}

/// A round white column on a square base, under a square cap.
fn column(scene: &mut Scene) {
    scene.cuboid(Vec3::new(-0.3, 0.0, -0.3), Vec3::new(0.3, 0.1, 0.3), TRIM);
    prism(scene, 0.2, 14, 0.1, 1.5, HOUSE);
    scene.layer = 1.0;
    scene.cuboid(Vec3::new(-0.3, 1.5, -0.3), Vec3::new(0.3, 1.62, 0.3), TRIM);
}

/// An upright prism round the y axis: a round column's shaft.
fn prism(scene: &mut Scene, radius: f32, sides: usize, low: f32, high: f32, color: Color32) {
    let inside = Vec3::new(0.0, (low + high) / 2.0, 0.0);
    let ring = |i: usize, y: f32| {
        let a = i as f32 / sides as f32 * std::f32::consts::TAU;
        Vec3::new(a.cos() * radius, y, a.sin() * radius)
    };
    for i in 0..sides {
        scene.face(
            vec![
                ring(i, low),
                ring(i + 1, low),
                ring(i + 1, high),
                ring(i, high),
            ],
            inside,
            color,
        );
    }
    scene.face((0..sides).map(|i| ring(i, high)).collect(), inside, color);
}

/// A wooden beam across two posts.
fn beam(scene: &mut Scene) {
    for x in [0.05, 1.75] {
        scene.cuboid(
            Vec3::new(x, 0.0, -0.08),
            Vec3::new(x + 0.16, 1.0, 0.08),
            WOOD_DARK,
        );
    }
    scene.layer = 1.0;
    scene.cuboid(
        Vec3::new(-0.12, 1.0, -0.1),
        Vec3::new(2.08, 1.24, 0.1),
        WOOD,
    );
}

/// A wooden deck against a wall, on two posts under a roof, a step up.
fn porch(scene: &mut Scene) {
    let (w, d) = (1.6, 1.0);
    scene.cuboid(Vec3::new(0.0, 0.0, -0.12), Vec3::new(w, 1.05, 0.0), HOUSE);
    scene.cuboid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(w, 0.12, d), WOOD_LIGHT);
    scene.cuboid(
        Vec3::new(0.55, 0.0, d),
        Vec3::new(1.05, 0.06, d + 0.2),
        WOOD,
    );
    scene.layer = 1.0;
    for x in [0.04, w - 0.12] {
        scene.cuboid(
            Vec3::new(x, 0.12, d - 0.12),
            Vec3::new(x + 0.08, 0.92, d - 0.04),
            TRIM,
        );
    }
    scene.layer = 2.0;
    scene.cuboid(
        Vec3::new(-0.08, 0.92, -0.12),
        Vec3::new(w + 0.08, 1.0, d + 0.06),
        ROOF,
    );
}

/// A roof slope with a skylight's frame and glass in it.
fn skylight(scene: &mut Scene) {
    let (w, h, d) = (1.6, 0.75, 1.3);
    // A point `u` across and `v` up the slope, `lift` off it.
    let normal = Vec3::new(0.0, d, h).normalize();
    let on = |u: f32, v: f32, lift: f32| Vec3::new(u * w, h * v, d * (1.0 - v)) + normal * lift;
    let inside = Vec3::new(w / 2.0, 0.0, d / 2.0);
    scene.face(
        vec![
            on(0.0, 0.0, 0.0),
            on(1.0, 0.0, 0.0),
            on(1.0, 1.0, 0.0),
            on(0.0, 1.0, 0.0),
        ],
        inside,
        ROOF,
    );
    // The house's gable end under it, in white.
    scene.face(
        vec![
            Vec3::new(w, -0.35, d),
            Vec3::new(w, -0.35, 0.0),
            Vec3::new(w, h, 0.0),
            Vec3::new(w, 0.0, d),
        ],
        inside,
        HOUSE,
    );
    scene.face(
        vec![
            Vec3::new(0.0, -0.35, d),
            Vec3::new(w, -0.35, d),
            Vec3::new(w, 0.0, d),
            Vec3::new(0.0, 0.0, d),
        ],
        inside,
        HOUSE,
    );
    scene.layer = 1.0;
    let frame = |a: f32, b: f32, lift: f32| {
        vec![
            on(0.32 + a, 0.28 + b, lift),
            on(0.68 - a, 0.28 + b, lift),
            on(0.68 - a, 0.74 - b, lift),
            on(0.32 + a, 0.74 - b, lift),
        ]
    };
    scene.face(frame(0.0, 0.0, 0.03), inside, Color32::from_rgb(70, 76, 86));
    scene.layer = 2.0;
    scene.face(frame(0.04, 0.05, 0.05), inside, GLASS_TOP);
    scene.layer = 3.0;
    scene.line(
        vec![on(0.42, 0.4, 0.06), on(0.5, 0.62, 0.06)],
        Stroke::new(1.0, Color32::from_white_alpha(140)),
    );
}
