//! The Floor Plan panel's tool row as picture cards, in the look of the
//! option pictures (`option_pictures.rs`, Paul's icon sheet): each tool
//! shows a small coloured drawing of what it makes, over its name.
//! Doors, windows, openings and stairs reuse the option pictures of their
//! first preset or shape; the rest are drawn here.

use axcenity_procedural::floor_plan::{PRESETS, RoofShape, StairShape};
use axcenity_render::glam::Vec3;
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

use super::option_pictures::{
    GLASS_TOP, HOLE, HOUSE, INK, RAIL, ROOF, Scene, TRIM, TRIM_SHADE, WALL, WOOD, WOOD_DARK,
    WOOD_LIGHT, block, draw_door, draw_stairs, draw_window,
};
use super::*;
use crate::viewport::floor_plan::PlanTool;

/// Points across and up a tool's picture, beside its name: the floor
/// plan's pill is one row high.
const PICTURE: egui::Vec2 = egui::vec2(26.0, 20.0);

/// Points up every tool's button, as tall as the pill's row.
const ROW_HEIGHT: f32 = 30.0;

const CONCRETE: Color32 = Color32::from_rgb(196, 200, 206);
const GRASS: Color32 = Color32::from_rgb(120, 156, 92);

/// A tool's button in the floor plan's pill (its picture, then its name),
/// lit when `on`.
pub(crate) fn tool_button(ui: &mut egui::Ui, on: bool, tool: PlanTool) -> egui::Response {
    row_card(ui, on, tool.label(), |painter, rect, accent| {
        draw_tool(painter, rect, accent, tool);
    })
}

/// `tool`'s picture, fitted into `rect`.
pub(crate) fn draw_tool(painter: &Painter, rect: Rect, accent: Color32, tool: PlanTool) {
    let preset = |name: &str| PRESETS.iter().find(|p| p.name == name);
    match tool {
        PlanTool::Select => draw_select(painter, rect, accent),
        // Doors and windows stand in a piece of grey wall, as openings do,
        // so the row's 2D pictures look like one set.
        PlanTool::Door => {
            if let Some(door) = preset("Panel Door") {
                painter.rect_filled(rect, 2.0, WALL);
                draw_door(
                    painter,
                    rect.shrink2(vec2(5.0, 0.0)).with_min_y(rect.min.y + 4.0),
                    door,
                );
            }
        }
        PlanTool::Window => {
            if let Some(window) = preset("Single") {
                painter.rect_filled(rect, 2.0, WALL);
                draw_window(painter, rect.shrink(4.0), window);
            }
        }
        PlanTool::Opening => draw_openings(painter, rect),
        PlanTool::Stairs => draw_stairs(painter, rect, accent, StairShape::Straight, false),
        PlanTool::Roof => draw_drawn_roof(painter, rect, accent),
        PlanTool::Bay => super::bay_windows::draw_kind(
            painter,
            rect,
            axcenity_procedural::floor_plan::BayShape::Angled,
        ),
        PlanTool::Fixture => super::wall_fixtures::draw_kind(
            painter,
            rect,
            axcenity_procedural::floor_plan::FixtureKind::ElectricMeter,
        ),
        tool => {
            let mut scene = house_view();
            match tool {
                PlanTool::Wall => walls(&mut scene),
                PlanTool::Room => room(&mut scene),
                PlanTool::Ramp => ramp(&mut scene, accent),
                PlanTool::Railing => railing(&mut scene),
                PlanTool::Fence => fence(&mut scene),
                PlanTool::Column => column(&mut scene),
                PlanTool::Beam => beam(&mut scene),
                PlanTool::Porch => porch(&mut scene),
                PlanTool::Skylight => skylight(&mut scene),
                PlanTool::Chimney => chimney(&mut scene),
                PlanTool::Gutter => eaves(&mut scene, accent, false),
                PlanTool::Downspout => eaves(&mut scene, accent, true),
                _ => scene.cuboid(Vec3::ZERO, Vec3::ONE, HOUSE),
            }
            scene.paint(painter, rect);
        }
    }
}

/// A hip roof over the dashed outline it was drawn on, in the accent.
fn draw_drawn_roof(painter: &Painter, rect: Rect, accent: Color32) {
    let outline = Rect::from_min_max(
        pos2(rect.min.x + 1.0, rect.center().y + 2.0),
        pos2(rect.max.x - 1.0, rect.max.y - 1.0),
    );
    let corners = [
        outline.left_top(),
        outline.right_top(),
        outline.right_bottom(),
        outline.left_bottom(),
        outline.left_top(),
    ];
    painter.extend(Shape::dashed_line(
        &corners,
        Stroke::new(1.2, accent),
        2.5,
        1.5,
    ));
    super::option_pictures::draw_roof(
        painter,
        rect.shrink2(vec2(4.0, 3.0)).translate(vec2(0.0, -2.0)),
        RoofShape::Hip,
    );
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

/// The Opening tool: one wall with both kinds of hole it makes, one down
/// to the floor and a pass-through on its ledge, so it doesn't look like
/// one of its own presets.
fn draw_openings(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, 2.0, WALL);
    let at = |x: f32, y: f32| {
        pos2(
            rect.min.x + rect.width() * x,
            rect.min.y + rect.height() * y,
        )
    };
    for hole in [
        Rect::from_min_max(at(0.1, 0.22), at(0.42, 1.0)),
        Rect::from_min_max(at(0.54, 0.22), at(0.9, 0.62)),
    ] {
        block(painter, hole, HOLE);
        painter.rect_stroke(
            hole,
            0.0,
            Stroke::new(1.0, TRIM_SHADE),
            egui::StrokeKind::Middle,
        );
        painter.extend(Shape::dashed_line(
            &[
                pos2(hole.min.x - 1.5, hole.min.y - 2.5),
                pos2(hole.max.x + 1.5, hole.min.y - 2.5),
            ],
            Stroke::new(0.8, TRIM_SHADE),
            2.5,
            1.5,
        ));
    }
    block(
        painter,
        Rect::from_min_max(at(0.52, 0.62), at(0.92, 0.62) + vec2(0.0, 2.2)),
        TRIM,
    );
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

/// A white picket fence on the grass: posts, two rails and pointed
/// pickets, stepping off to the right.
fn fence(scene: &mut Scene) {
    let length = 2.2;
    scene.cuboid(
        Vec3::new(-0.15, -0.06, -0.2),
        Vec3::new(length + 0.15, 0.0, 0.4),
        GRASS,
    );
    scene.layer = 1.0;
    let z = 0.1;
    for x in [0.0, length / 2.0, length] {
        scene.line(
            vec![Vec3::new(x, 0.0, z), Vec3::new(x, 0.8, z)],
            Stroke::new(2.2, TRIM_SHADE),
        );
    }
    for y in [0.2, 0.55] {
        scene.line(
            vec![Vec3::new(0.0, y, z), Vec3::new(length, y, z)],
            Stroke::new(1.0, TRIM_SHADE),
        );
    }
    scene.layer = 2.0;
    let pickets = 12;
    for i in 0..pickets {
        let x = length * (i as f32 + 0.5) / pickets as f32;
        scene.line(
            vec![
                Vec3::new(x, 0.06, z + 0.03),
                Vec3::new(x, 0.68, z + 0.03),
                Vec3::new(x, 0.74, z + 0.03),
            ],
            Stroke::new(1.4, TRIM),
        );
    }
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

/// A brick chimney standing up through a roof's slope, a corbelled
/// course at its top and two pots on it.
fn chimney(scene: &mut Scene) {
    let (w, h, d) = (1.6, 0.75, 1.3);
    let inside = Vec3::new(w / 2.0, 0.0, d / 2.0);
    // The slope, falling towards the viewer, and the gable end under it.
    scene.face(
        vec![
            Vec3::new(0.0, 0.0, d),
            Vec3::new(w, 0.0, d),
            Vec3::new(w, h, 0.0),
            Vec3::new(0.0, h, 0.0),
        ],
        inside,
        ROOF,
    );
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
    // The stack near the ridge, its foot under the slope.
    scene.layer = 1.0;
    let (x0, x1, z0, z1) = (0.95, 1.3, 0.2, 0.5);
    let foot = h * (1.0 - z1 / d) - 0.05;
    scene.cuboid(Vec3::new(x0, foot, z0), Vec3::new(x1, 1.45, z1), BRICK);
    scene.layer = 2.0;
    scene.cuboid(
        Vec3::new(x0 - 0.04, 1.45, z0 - 0.04),
        Vec3::new(x1 + 0.04, 1.53, z1 + 0.04),
        CONCRETE,
    );
    scene.layer = 3.0;
    for x in [x0 + 0.1, x1 - 0.1] {
        let r = 0.045;
        let z = (z0 + z1) / 2.0;
        scene.cuboid(
            Vec3::new(x - r, 1.53, z - r),
            Vec3::new(x + r, 1.68, z + r),
            POT,
        );
    }
}

/// A wall under a roof's eave, a gutter hung on the eave and a downspout
/// from its end to the ground, with an arrow in the accent along the
/// gutter, or down the downspout when `spout`.
fn eaves(scene: &mut Scene, accent: Color32, spout: bool) {
    let (w, h, d) = (1.6, 0.75, 1.3);
    let p = Vec3::new;
    scene.cuboid(p(0.1, -1.0, 0.0), p(1.5, 0.0, 1.1), HOUSE);
    scene.face(
        vec![p(0.0, 0.0, d), p(w, 0.0, d), p(w, h, 0.0), p(0.0, h, 0.0)],
        p(w / 2.0, -0.5, d / 2.0),
        ROOF,
    );
    scene.layer = 1.0;
    scene.cuboid(p(0.0, -0.13, 1.28), p(w, 0.0, 1.42), METAL);
    scene.layer = 2.0;
    let (x0, x1) = (1.3, 1.42);
    scene.cuboid(p(x0, -0.24, 1.14), p(x1, -0.13, 1.36), METAL);
    scene.cuboid(p(x0, -0.92, 1.12), p(x1, -0.24, 1.24), METAL);
    scene.cuboid(p(x0, -1.0, 1.12), p(x1, -0.92, 1.42), METAL);
    scene.layer = 3.0;
    let stroke = Stroke::new(1.4, accent);
    if spout {
        let x = (x0 + x1) / 2.0;
        scene.arrow(vec![p(x, -0.3, 1.34), p(x, -0.85, 1.34)], stroke);
    } else {
        scene.arrow(vec![p(0.2, 0.03, 1.35), p(1.15, 0.03, 1.35)], stroke);
    }
}

/// A gutter's and a downspout's painted metal.
const METAL: Color32 = Color32::from_rgb(222, 226, 232);

/// A chimney's brick and its clay pots.
const BRICK: Color32 = Color32::from_rgb(160, 84, 62);
const POT: Color32 = Color32::from_rgb(196, 120, 82);

// ---------------------------------------------------- the row's other buttons

/// A new floor plan on top of this one ("Add Level": the card has room
/// for two lines).
pub(crate) fn level_button(ui: &mut egui::Ui) -> egui::Response {
    row_card(ui, false, "Add Level", |painter, rect, accent| {
        let mut scene = house_view();
        scene.cuboid(Vec3::ZERO, Vec3::new(1.6, 0.6, 1.1), HOUSE);
        scene.layer = 1.0;
        let tint = mix(accent, Color32::WHITE, 0.55);
        scene.cuboid(Vec3::new(0.0, 0.66, 0.0), Vec3::new(1.6, 1.26, 1.1), tint);
        scene.paint(painter, rect.shrink2(vec2(2.0, 0.0)));
        plus(painter, rect, accent);
    })
}

/// The plan's roof: select it, or add one when there's none.
pub(crate) fn roof_button(ui: &mut egui::Ui, has_roof: bool) -> egui::Response {
    let name = if has_roof { "Roof" } else { "Add Roof" };
    row_card(ui, false, name, |painter, rect, accent| {
        super::option_pictures::draw_roof(painter, rect, RoofShape::Gable);
        if !has_roof {
            plus(painter, rect, accent);
        }
    })
}

/// The Style menu's card: paint chips fanned out.
pub(crate) fn style_button(ui: &mut egui::Ui) -> egui::Response {
    row_card(ui, false, "Style", |painter, rect, _| {
        let pivot = pos2(rect.center().x, rect.max.y - 1.0);
        let chips = [
            (-0.45, Color32::from_rgb(166, 76, 60)),
            (0.0, Color32::from_rgb(214, 205, 186)),
            (0.45, Color32::from_rgb(104, 128, 158)),
        ];
        for (turn, color) in chips {
            let (sin, cos) = (turn as f32).sin_cos();
            let at = |x: f32, y: f32| pivot + vec2(x * cos - y * sin, x * sin + y * cos);
            let (half, high) = (rect.height() * 0.2, rect.height() * 0.92);
            let chip = vec![
                at(-half, 0.0),
                at(half, 0.0),
                at(half, -high),
                at(-half, -high),
            ];
            painter.add(Shape::convex_polygon(chip, color, Stroke::new(0.8, INK)));
            // A light band across the chip's top, as on a paint card.
            let band = vec![
                at(-half, -high * 0.8),
                at(half, -high * 0.8),
                at(half, -high),
                at(-half, -high),
            ];
            painter.add(Shape::convex_polygon(
                band,
                Color32::from_white_alpha(70),
                Stroke::NONE,
            ));
        }
        painter.circle_filled(pivot - vec2(0.0, 3.0), 1.6, INK);
    })
}

/// A plus in an accent circle at the picture's top right: it adds one.
fn plus(painter: &Painter, rect: Rect, accent: Color32) {
    let centre = rect.right_top() + vec2(-4.5, 4.5);
    painter.circle_filled(centre, 4.5, accent);
    let white = Stroke::new(1.3, Color32::WHITE);
    painter.line_segment([centre - vec2(2.5, 0.0), centre + vec2(2.5, 0.0)], white);
    painter.line_segment([centre - vec2(0.0, 2.5), centre + vec2(0.0, 2.5)], white);
}

/// `a` moved toward `b` by `t`.
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

/// A button in the pill's row: `draw`'s picture at the left, then `name`
/// on one line, lit (the accent's soft fill and edge) when `on`.
fn row_card(
    ui: &mut egui::Ui,
    on: bool,
    name: &str,
    draw: impl FnOnce(&Painter, Rect, Color32),
) -> egui::Response {
    let colors = theme::palette(ui.ctx());
    let galley = ui.painter().layout_no_wrap(
        name.to_owned(),
        egui::FontId::proportional(theme::type_scale::SMALL),
        Color32::PLACEHOLDER,
    );
    let size = vec2(6.0 + PICTURE.x + 5.0 + galley.size().x + 9.0, ROW_HEIGHT);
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
    let picture = Rect::from_min_size(
        pos2(rect.min.x + 6.0, rect.center().y - PICTURE.y / 2.0),
        PICTURE,
    );
    draw(&painter, picture, colors.accent);
    let ink = if on { colors.accent_text } else { colors.text };
    painter.galley(
        pos2(picture.max.x + 5.0, rect.center().y - galley.size().y / 2.0),
        galley,
        ink,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
