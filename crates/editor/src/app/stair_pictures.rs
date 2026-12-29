//! Pictures on the stair Style and Underneath cards: a short flight
//! really built in each style (the generator's own blocks, painted in the
//! style's colours), seen from above and in front for a style and from
//! below for what's under it, so a card shows the stairs it makes.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::egui::{self, Color32, Painter, Rect, Stroke};
use axcenity_core::{ClassName, EnumItem, Value, Vector2, World};
use axcenity_procedural::building::{Block, Look};
use axcenity_procedural::floor_plan::{
    Plan, RailingStyle, StairStyle, Underside, railing_blocks, stair_blocks,
};
use axcenity_render::glam::Vec3;

use super::option_pictures::{CARD_WIDTH, PICTURE, Scene, card};

/// A style's card: a short flight built in it, from above.
pub(super) fn style_button(ui: &mut egui::Ui, on: bool, style: StairStyle) -> egui::Response {
    card(
        ui,
        on,
        style.name(),
        PICTURE,
        CARD_WIDTH,
        |painter, rect, _| {
            draw(painter, rect, style, Underside::Open, false);
        },
    )
}

/// An underside's card: a flight in `style` with it, from below.
pub(super) fn underside_button(
    ui: &mut egui::Ui,
    on: bool,
    style: StairStyle,
    underside: Underside,
) -> egui::Response {
    card(
        ui,
        on,
        underside.label(),
        PICTURE,
        CARD_WIDTH,
        |painter, rect, accent| {
            draw(painter, rect, style, underside, true);
            if underside == Underside::Custom {
                // A plus where your own post goes.
                let at = rect.right_bottom() + egui::vec2(-9.0, -9.0);
                let stroke = Stroke::new(2.0, accent);
                painter.line_segment(
                    [at - egui::vec2(5.0, 0.0), at + egui::vec2(5.0, 0.0)],
                    stroke,
                );
                painter.line_segment(
                    [at - egui::vec2(0.0, 5.0), at + egui::vec2(0.0, 5.0)],
                    stroke,
                );
            }
        },
    )
}

/// One drawn face of a picture.
struct Face {
    points: Vec<Vec3>,
    inside: Vec3,
    color: Color32,
    outline: bool,
}

/// Each card's faces, by the style and underside it draws.
type Cache = HashMap<(StairStyle, Underside), Rc<Vec<Face>>>;

thread_local! {
    /// Each picture's faces, made once: generating a flight costs more
    /// than a frame should spend on a card.
    static FACES: RefCell<Cache> = RefCell::new(HashMap::new());
}

fn draw(painter: &Painter, rect: Rect, style: StairStyle, underside: Underside, below: bool) {
    let faces = FACES.with(|cache| {
        cache
            .borrow_mut()
            .entry((style, underside))
            .or_insert_with(|| Rc::new(faces_of(&blocks(style, underside))))
            .clone()
    });
    // The flight climbs along +z: from in front and to the right, a
    // little above (to see the treads) or below (to see under them).
    let eye = if below {
        Vec3::new(1.0, -0.55, -0.35)
    } else {
        Vec3::new(1.0, 0.75, -0.45)
    };
    let light = Vec3::new(0.4, 1.0, -0.6);
    let mut scene = Scene::new(eye, light).seamless().hard_edged();
    if below {
        // Seen from under, the faces' light is the bounce off the ground.
        scene = Scene::new(eye, Vec3::new(0.5, -0.4, -0.6))
            .seamless()
            .hard_edged();
    }
    for face in faces.iter() {
        if face.outline {
            scene.face(face.points.clone(), face.inside, face.color);
        } else {
            scene.mark(face.points.clone(), face.inside, face.color);
        }
    }
    scene.paint(painter, rect);
}

/// A picture's stairs: six risers up, raised a little for an underside
/// so what's under them shows, in `style`'s paint.
fn blocks(style: StairStyle, underside: Underside) -> Vec<Block> {
    let mut world = World::new();
    let Ok(plan) = world.create(ClassName::FloorPlan) else {
        return Vec::new();
    };
    let _ = world.set_parent(plan, Some(world.workspace()));
    let Ok(stair) = world.create(ClassName::PlanStair) else {
        return Vec::new();
    };
    let _ = world.set_parent(stair, Some(plan));
    let item = |enum_name: &str, item: &str| {
        Value::EnumItem(EnumItem {
            enum_name: enum_name.to_owned(),
            item: item.to_owned(),
        })
    };
    let mut properties = style.settings();
    properties.extend([
        ("Start", Value::Vector2(Vector2::new(0.0, 0.0))),
        ("End", Value::Vector2(Vector2::new(0.0, 7.0))),
        ("Width", Value::Number(3.0)),
        ("StepHeight", Value::Number(0.56)),
        ("Rise", Value::Number(0.56 * 8.0)),
        ("Railing", item("PlanStairRailing", "None")),
        ("WallHandrail", Value::Bool(false)),
        ("SmoothCollision", Value::Bool(false)),
        ("Underside", item("PlanUnderside", underside.name())),
    ]);
    for (name, value) in properties {
        let _ = world.set_property(stair, name, value);
    }
    let Some(read) = Plan::of(&world, plan) else {
        return Vec::new();
    };
    read.stairs.first().map(stair_blocks).unwrap_or_default()
}

fn color(look: &Look) -> Option<Color32> {
    let (color, transparency) = match look {
        Look::Part {
            color,
            transparency,
            ..
        } => (*color, *transparency),
        Look::Swept(swept) => (swept.color, swept.transparency),
        Look::Model(_) => return None,
    };
    // Unseen pieces (the smooth walking slope) aren't drawn.
    if transparency >= 0.99 {
        return None;
    }
    let channel = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(Color32::from_rgb(
        channel(color.r),
        channel(color.g),
        channel(color.b),
    ))
}

/// A solid underside's colour on a card: a dark one (Industrial's and
/// Modern's painted steel) is drawn most of the way to a light grey, or the fill
/// is a black wedge that hides the stairs' shape (the coordinator's
/// review, 2026-12-25).
fn lighter_fill(color: Color32) -> Color32 {
    let [r, g, b, _] = color.to_array();
    let light = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
    if light >= 90.0 {
        return color;
    }
    let mix = |c: u8| (c as f32 * 0.3 + 200.0 * 0.7).round() as u8;
    Color32::from_rgb(mix(r), mix(g), mix(b))
}

/// Every block's faces, in the world.
fn faces_of(blocks: &[Block]) -> Vec<Face> {
    faces_of_kept(blocks, false)
}

/// Every block's faces, keeping a swept piece's long thin ones when
/// `thin` (a railing's pipes and cables are nothing else; drawn hard
/// edged, they don't spike).
fn faces_of_kept(blocks: &[Block], thin: bool) -> Vec<Face> {
    let mut out = Vec::new();
    for block in blocks {
        let Some(mut color) = color(&block.look) else {
            continue;
        };
        if block.name == "Infill" {
            color = lighter_fill(color);
        }
        let place = |p: Vec3| block.center + block.rotation * p;
        let inside = block.center;
        match &block.look {
            Look::Swept(swept) => {
                let body = &swept.body;
                let at = |i: u32| place(Vec3::from(body.positions[i as usize]));
                for t in body.indices.chunks_exact(3) {
                    let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
                    if !thin && sliver(&[a, b, c]) {
                        continue;
                    }
                    // Its winding says which way it faces: a point just
                    // behind it is "inside".
                    let normal = (b - a).cross(c - a).normalize_or_zero();
                    let middle = (a + b + c) / 3.0;
                    out.push(Face {
                        points: vec![a, b, c],
                        inside: middle - normal * 0.01,
                        color,
                        outline: false,
                    });
                }
            }
            Look::Part { wedge, .. } => {
                let h = block.size / 2.0;
                let corner = |x: f32, y: f32, z: f32| place(Vec3::new(x * h.x, y * h.y, z * h.z));
                let mut face = |points: Vec<Vec3>| {
                    if sliver(&points) {
                        return;
                    }
                    out.push(Face {
                        points,
                        inside,
                        color,
                        outline: true,
                    });
                };
                if *wedge {
                    // Tall at its +z end, flat at -y, sloping between.
                    let low = |x, z| corner(x, -1.0, z);
                    let high = |x| corner(x, 1.0, 1.0);
                    face(vec![
                        low(-1.0, -1.0),
                        low(1.0, -1.0),
                        low(1.0, 1.0),
                        low(-1.0, 1.0),
                    ]);
                    face(vec![low(-1.0, 1.0), low(1.0, 1.0), high(1.0), high(-1.0)]);
                    face(vec![low(-1.0, -1.0), low(1.0, -1.0), high(1.0), high(-1.0)]);
                    face(vec![low(-1.0, -1.0), low(-1.0, 1.0), high(-1.0)]);
                    face(vec![low(1.0, -1.0), low(1.0, 1.0), high(1.0)]);
                } else {
                    for axis in 0..3 {
                        for side in [-1.0, 1.0] {
                            let at = |a: f32, b: f32| match axis {
                                0 => corner(side, a, b),
                                1 => corner(a, side, b),
                                _ => corner(a, b, side),
                            };
                            face(vec![
                                at(-1.0, -1.0),
                                at(1.0, -1.0),
                                at(1.0, 1.0),
                                at(-1.0, 1.0),
                            ]);
                        }
                    }
                }
            }
            Look::Model(_) => {}
        }
    }
    out
}

// Stair handles and railings at creation: the Railing row's cards.

/// Each railing card's faces, by its style's place in
/// `RailingStyle::ALL`.
type RailingCache = HashMap<usize, Rc<Vec<Face>>>;

thread_local! {
    static RAILING_FACES: RefCell<RailingCache> = RefCell::new(HashMap::new());
}

/// A Railing row's card: a short run of the railing `style` builds, from
/// in front, or for None the bare floor's edge with a dashed line where a
/// railing would be.
pub(super) fn railing_button(
    ui: &mut egui::Ui,
    on: bool,
    style: Option<RailingStyle>,
) -> egui::Response {
    let name = style.map_or("None", RailingStyle::name);
    card(
        ui,
        on,
        name,
        PICTURE,
        CARD_WIDTH,
        |painter, rect, _| match style {
            Some(style) => draw_railing(painter, rect, style),
            None => draw_no_railing(painter, rect),
        },
    )
}

fn draw_railing(painter: &Painter, rect: Rect, style: RailingStyle) {
    let key = RailingStyle::ALL
        .iter()
        .position(|s| *s == style)
        .unwrap_or(0);
    let faces = RAILING_FACES.with(|cache| {
        cache
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| Rc::new(faces_of_kept(&railing_blocks_of(style), true)))
            .clone()
    });
    // The railing runs along +x: from in front, a little above and to
    // the right, so its posts' sides and its rail's top show.
    let eye = Vec3::new(0.35, 0.3, -1.0);
    let mut scene = Scene::new(eye, Vec3::new(0.4, 1.0, -0.6))
        .seamless()
        .hard_edged();
    for face in faces.iter() {
        if face.outline {
            scene.face(face.points.clone(), face.inside, face.color);
        } else {
            scene.mark(face.points.clone(), face.inside, face.color);
        }
    }
    scene.paint(painter, rect);
}

/// No railing: the floor's edge, and a dashed outline where one would be.
fn draw_no_railing(painter: &Painter, rect: Rect) {
    let floor = rect.bottom() - rect.height() * 0.18;
    let edge = Rect::from_min_max(
        egui::pos2(rect.left() + 4.0, floor),
        egui::pos2(rect.right() - 4.0, floor + 5.0),
    );
    painter.rect_filled(edge, 1.0, Color32::from_gray(150));
    let top = rect.top() + rect.height() * 0.3;
    let dash = Stroke::new(1.0, Color32::from_gray(120));
    let (left, right) = (edge.left() + 4.0, edge.right() - 4.0);
    let dashes = |from: egui::Pos2, to: egui::Pos2| {
        painter.extend(egui::Shape::dashed_line(&[from, to], dash, 3.0, 3.0));
    };
    dashes(egui::pos2(left, floor), egui::pos2(left, top));
    dashes(egui::pos2(left, top), egui::pos2(right, top));
    dashes(egui::pos2(right, top), egui::pos2(right, floor));
}

/// A picture's railing: 6 units of `style`, its posts at each end.
fn railing_blocks_of(style: RailingStyle) -> Vec<Block> {
    let mut world = World::new();
    let Ok(plan) = world.create(ClassName::FloorPlan) else {
        return Vec::new();
    };
    let _ = world.set_parent(plan, Some(world.workspace()));
    let Ok(railing) = world.create(ClassName::PlanRailing) else {
        return Vec::new();
    };
    let _ = world.set_parent(railing, Some(plan));
    for (name, value) in [
        ("Start", Value::Vector2(Vector2::new(0.0, 0.0))),
        ("End", Value::Vector2(Vector2::new(6.0, 0.0))),
        (
            "Style",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRailingStyle".to_owned(),
                item: style.name().to_owned(),
            }),
        ),
    ] {
        let _ = world.set_property(railing, name, value);
    }
    let Some(read) = Plan::of(&world, plan) else {
        return Vec::new();
    };
    read.railings
        .first()
        .map(|r| railing_blocks(&read, r))
        .unwrap_or_default()
}

/// Whether a face has a corner so sharp that its drawn, feathered edge
/// would spike out past the picture (a long thin triangle in a solid's
/// end, the end of a thin wedge); such faces are too thin to see anyway.
fn sliver(points: &[Vec3]) -> bool {
    let count = points.len();
    (0..count).any(|i| {
        let at = points[i];
        let before = (points[(i + count - 1) % count] - at).normalize_or_zero();
        let after = (points[(i + 1) % count] - at).normalize_or_zero();
        before.dot(after) > 0.9986 // within about 3 degrees
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_card_has_stairs_to_draw() {
        for style in StairStyle::ALL {
            for underside in Underside::ALL {
                let faces = faces_of(&blocks(style, underside));
                assert!(faces.len() >= 6 * 6, "{style:?} {underside:?}");
            }
        }
    }

    #[test]
    fn every_railing_card_has_a_railing_to_draw() {
        for style in RailingStyle::ALL {
            let faces = faces_of_kept(&railing_blocks_of(style), true);
            assert!(faces.len() >= 12, "{style:?}: {}", faces.len());
        }
    }

    #[test]
    fn the_cards_draw() {
        let show = |ui: &mut egui::Ui| {
            if std::env::var_os("STAIR_PICTURES_BIG").is_some() {
                ui.horizontal_wrapped(|ui| {
                    for style in StairStyle::ALL {
                        for (underside, below) in [
                            (Underside::Open, false),
                            (Underside::Solid, true),
                            (Underside::Supports, true),
                            (Underside::Open, true),
                        ] {
                            let (rect, _) = ui.allocate_exact_size(
                                egui::vec2(200.0, 150.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(rect, 4.0, Color32::from_gray(70));
                            draw(ui.painter(), rect.shrink(6.0), style, underside, below);
                        }
                    }
                });
                return;
            }
            for style in StairStyle::ALL {
                ui.horizontal(|ui| {
                    style_button(ui, style == StairStyle::Residential, style);
                    for underside in Underside::ALL {
                        underside_button(ui, underside == Underside::Supports, style, underside);
                    }
                });
            }
        };
        let ctx = crate::theme::test_context();
        let _ = crate::theme::run(&ctx, egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| show(ui));
        });
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            let path = std::path::PathBuf::from(folder).join("stair-style-cards.png");
            let size = if std::env::var_os("STAIR_PICTURES_BIG").is_some() {
                egui::vec2(840.0, 1150.0)
            } else {
                egui::vec2(440.0, 760.0)
            };
            crate::snapshot::snapshot(&path, size, vec![Vec::new(); 2], |ui| {
                egui::CentralPanel::default().show(ui, |ui| show(ui));
            });
        }
    }
}
