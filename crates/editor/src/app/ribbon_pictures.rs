//! The ribbon's button pictures, in the look of Paul's ribbon icon sheet
//! (2026-12-24) and the Floor Plan and Roads panels' cards: small coloured
//! 3D drawings, seen from the front right and above, of what each button
//! makes or does, so a button reads without its name. A tool shows a
//! grey part with what the tool does to it in the group's colour; an
//! insert button shows the thing it inserts.
//!
//! Each group's drawings are in a file of their own; this one has what
//! they share.

use axcenity_render::glam::Vec3;
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

use super::option_pictures::{INK, Scene};

mod build;
mod building;
mod code;
mod fx;
mod gameplay;
mod interface;
mod parts;
mod snapping;
mod tools;
mod world;

pub(crate) use build::{BuildPicture, draw_build, draw_part_tool};
pub(crate) use code::{CodePicture, draw_code};
pub(crate) use building::{draw_floor_plan, draw_plan_tool, draw_roof};
pub(crate) use interface::{
    draw_assets, draw_console, draw_explorer, draw_properties, draw_scene_panels,
};
pub(crate) use parts::draw_part;
pub(crate) use snapping::{SnapPicture, draw_snap};
pub(crate) use tools::{draw_edit_pivot, draw_reset_pivot, draw_tool};

/// The other tabs' pictures, drawn in their own colours and turned to the
/// polished look by [`silver`].
macro_rules! silvered {
    ($($name:ident => $draw:path),* $(,)?) => {
        $(
            pub(crate) fn $name(painter: &Painter, rect: Rect) {
                silver(painter, rect, $draw);
            }
        )*
    };
}

silvered! {
    draw_decals => fx::draw_decals,
    draw_effect => fx::draw_effect,
    draw_light => fx::draw_light,
    draw_particles => fx::draw_particles,
    draw_post_fx => fx::draw_post_fx,
    draw_sky => fx::draw_sky,
    draw_sound => fx::draw_sound,
    draw_character => gameplay::draw_character,
    draw_interact => gameplay::draw_interact,
    draw_spawn => gameplay::draw_spawn,
    draw_vehicle => gameplay::draw_vehicle,
    draw_animation => interface::draw_animation,
    draw_character_studio => interface::draw_character_studio,
    draw_controls => interface::draw_controls,
    draw_elements => interface::draw_elements,
    draw_face_studio => interface::draw_face_studio,
    draw_game_menu => interface::draw_game_menu,
    draw_layout => interface::draw_layout,
    draw_screen => interface::draw_screen,
    draw_sequencer => interface::draw_sequencer,
    draw_ui_designer => interface::draw_ui_designer,
    draw_brush => world::draw_brush,
    draw_nature => world::draw_nature,
    draw_road => world::draw_road,
    draw_scatter => world::draw_scatter,
    draw_street_kit => world::draw_street_kit,
    draw_terrain => world::draw_terrain,
    draw_tree_studio => world::draw_tree_studio,
}

/// Draws `draw`'s picture, then turns its colours to the polished look:
/// greys and muted colours become metal by how light they are, strong
/// colours become the accent at the same lightness, dark outlines take the
/// look's edge, and bold lines are drawn thinner.
pub(super) fn silver(painter: &Painter, rect: Rect, draw: impl FnOnce(&Painter, Rect)) {
    let layer = painter.layer_id();
    let start = painter.ctx().graphics_mut(|g| g.entry(layer).next_idx());
    draw(painter, rect);
    let end = painter.ctx().graphics_mut(|g| g.entry(layer).next_idx());
    let look = look(painter);
    let tone = Tone::new(&look);
    painter.ctx().graphics_mut(|g| {
        let list = g.entry(layer);
        for index in start.0..end.0 {
            list.mutate_shape(egui::layers::ShapeIdx(index), |clipped| {
                tone.shape(&mut clipped.shape);
            });
        }
    });
}

/// The colours [`silver`] turns a picture to.
struct Tone {
    dark: Color32,
    light: Color32,
    accent: Color32,
    edge: Color32,
}

impl Tone {
    fn new(look: &Look) -> Tone {
        let mix = crate::theme::mix;
        Tone {
            dark: mix(look.body, Color32::BLACK, 0.7),
            light: mix(look.body, Color32::WHITE, 0.35),
            accent: look.accent,
            edge: look.edge.color,
        }
    }

    fn color(&self, color: Color32) -> Color32 {
        let [r, g, b, a] = color.to_srgba_unmultiplied();
        if a == 0 {
            return color;
        }
        let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
        let high = r.max(g).max(b);
        let low = r.min(g).min(b);
        let light = 0.3 * r + 0.59 * g + 0.11 * b;
        let saturation = if high > 0.0 { (high - low) / high } else { 0.0 };
        let mix = crate::theme::mix;
        let out = if light < 0.13 && saturation < 0.5 {
            self.edge
        } else if saturation > 0.45 && high > 0.35 {
            // A strong colour: the accent, as light or dark as it was.
            let t = (light / 0.6).clamp(0.0, 1.6);
            if t < 1.0 {
                mix(mix(self.accent, Color32::BLACK, 0.55), self.accent, t)
            } else {
                mix(self.accent, Color32::WHITE, (t - 1.0) * 0.6)
            }
        } else {
            mix(self.dark, self.light, light.powf(0.8))
        };
        Color32::from_rgba_unmultiplied(out.r(), out.g(), out.b(), a)
    }

    /// A stroke's colour turned, and a bold one drawn thinner.
    fn stroke(&self, stroke: &mut Stroke) {
        stroke.color = self.color(stroke.color);
        if stroke.width > 2.0 {
            stroke.width *= 0.62;
        }
    }

    fn shape(&self, shape: &mut Shape) {
        match shape {
            Shape::Vec(shapes) => shapes.iter_mut().for_each(|shape| self.shape(shape)),
            Shape::Circle(circle) => {
                circle.fill = self.color(circle.fill);
                self.stroke(&mut circle.stroke);
            }
            Shape::Ellipse(ellipse) => {
                ellipse.fill = self.color(ellipse.fill);
                self.stroke(&mut ellipse.stroke);
            }
            Shape::LineSegment { stroke, .. } => self.stroke(stroke),
            Shape::Path(path) => {
                path.fill = self.color(path.fill);
                if let egui::epaint::ColorMode::Solid(color) = &mut path.stroke.color {
                    *color = self.color(*color);
                }
                if path.stroke.width > 2.0 {
                    path.stroke.width *= 0.62;
                }
            }
            Shape::Rect(rect) => {
                rect.fill = self.color(rect.fill);
                self.stroke(&mut rect.stroke);
            }
            Shape::Mesh(mesh) => {
                let mesh = std::sync::Arc::make_mut(mesh);
                for vertex in &mut mesh.vertices {
                    vertex.color = self.color(vertex.color);
                }
            }
            Shape::Text(text) => {
                text.fallback_color = self.color(text.fallback_color);
                if let Some(color) = &mut text.override_text_color {
                    *color = self.color(*color);
                }
            }
            _ => {}
        }
    }
}

/// The picture of a group folded into one button for want of room.
pub(crate) fn group_picture(group: crate::ribbon_tabs::RibbonGroup) -> Option<fn(&Painter, Rect)> {
    use crate::ribbon_tabs::RibbonGroup;
    Some(match group {
        RibbonGroup::Tools => |painter, rect| draw_tool(painter, rect, crate::gizmo::Tool::Select),
        RibbonGroup::Snapping => |painter, rect| draw_snap(painter, rect, SnapPicture::Move),
        RibbonGroup::Parts => {
            |painter, rect| draw_part(painter, rect, axcenity_core::PartType::Block)
        }
        RibbonGroup::Architecture => draw_floor_plan,
        RibbonGroup::Panels => draw_explorer,
        RibbonGroup::Terrain => draw_terrain,
        RibbonGroup::Nature => draw_nature,
        RibbonGroup::Lights => draw_light,
        RibbonGroup::Effects => draw_effect,
        RibbonGroup::Gameplay => draw_character,
        _ => return None,
    })
}

// Colours that mean the same in either theme: white, and the axes'.
pub(super) const WHITE: Color32 = Color32::from_rgb(246, 248, 250);
pub(super) const AXIS_X: Color32 = Color32::from_rgb(236, 92, 92);
pub(super) const AXIS_Y: Color32 = Color32::from_rgb(110, 214, 110);
pub(super) const AXIS_Z: Color32 = Color32::from_rgb(92, 140, 246);

/// Points wide that the pictures' lines and arrows are drawn, inside a
/// dark outline [`EDGE`] wider, as on the sheet, so they read at 100 %.
pub(super) const LINE: f32 = 2.4;
pub(super) const EDGE: f32 = 1.6;

/// From the front right and above, lit from the back left: as the Floor
/// Plan panel's roofs and the Roads panel's cards are.
pub(super) fn scene() -> Scene {
    Scene::new(Vec3::new(0.78, 0.8, 1.0), Vec3::new(-0.35, 1.0, 0.6)).seamless()
}

/// The polished look of the Create tab's pictures: brushed silver solids
/// faintly tinted by the accent picked in Settings › Appearance, light
/// line drawings, and small marks in the accent itself. Read from the
/// painter's theme each time, so a new accent or theme shows at once.
#[derive(Clone, Copy)]
pub(super) struct Look {
    /// The metal of a solid.
    pub(super) body: Color32,
    /// Its outline, and the outline of round things.
    pub(super) edge: Stroke,
    /// A thin light line along a solid's lit edges.
    pub(super) shine: Stroke,
    /// The lines of a line drawing (the tools' arrows and rings).
    pub(super) line: Color32,
    /// The accent: what a picture points out.
    pub(super) accent: Color32,
    /// Glass and blueprint marks: the accent, paler.
    pub(super) glass: Color32,
}

pub(super) fn look(painter: &Painter) -> Look {
    let palette = crate::theme::palette(painter.ctx());
    let accent = palette.accent;
    let mix = crate::theme::mix;
    if palette.dark {
        let body = mix(Color32::from_rgb(212, 219, 229), accent, 0.1);
        Look {
            body,
            edge: Stroke::new(0.7, mix(body, Color32::BLACK, 0.62)),
            shine: Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 255, 255, 120)),
            line: Color32::from_rgb(228, 232, 240),
            accent,
            glass: mix(accent, Color32::WHITE, 0.3),
        }
    } else {
        let body = mix(Color32::from_rgb(182, 192, 206), accent, 0.12);
        Look {
            body,
            edge: Stroke::new(0.8, mix(body, Color32::BLACK, 0.5)),
            shine: Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 255, 255, 150)),
            line: Color32::from_rgb(70, 78, 92),
            accent,
            glass: mix(accent, Color32::WHITE, 0.2),
        }
    }
}

/// A scene in the polished look: [`scene`]'s view, shaded softly and
/// outlined with `look`'s edge.
pub(super) fn metal_scene(look: &Look) -> Scene {
    scene().finish(super::option_pictures::Finish {
        edge: look.edge,
        sheen: 0.28,
    })
}

/// A metal block from `low` to `high`, its lit front edges shining.
pub(super) fn metal(scene: &mut Scene, look: &Look, low: Vec3, high: Vec3) {
    tinted(scene, look, low, high, look.body);
}

/// [`metal`] in `color`.
pub(super) fn tinted(scene: &mut Scene, look: &Look, low: Vec3, high: Vec3, color: Color32) {
    scene.cuboid(low, high, color);
    let layer = scene.layer;
    scene.layer = layer + 0.5;
    let c = corners(low, high);
    scene.line(vec![c[6], c[7], c[3]], look.shine);
    scene.line(vec![c[7], c[5]], look.shine);
    scene.layer = layer;
}

/// A thin line through `points` in 2D, ending in a small solid arrowhead
/// when `arrow`.
pub(super) fn thin(painter: &Painter, points: &[Pos2], color: Color32, width: f32, arrow: bool) {
    painter.add(Shape::line(points.to_vec(), Stroke::new(width, color)));
    if arrow && let [.., a, b] = points {
        tip(painter, *a, *b, color, width);
    }
}

/// A solid arrowhead at `to`, pointing away from `from`.
pub(super) fn tip(painter: &Painter, from: Pos2, to: Pos2, color: Color32, width: f32) {
    let along = (to - from).normalized();
    let across = along.rot90();
    let length = 2.2 + width * 1.9;
    let half = 1.6 + width * 1.2;
    let back = to - along * length;
    painter.add(Shape::convex_polygon(
        vec![to + along * 0.6, back + across * half, back - across * half],
        color,
        Stroke::NONE,
    ));
}

/// The eight corners of the box from `low` to `high`.
pub(super) fn corners(low: Vec3, high: Vec3) -> [Vec3; 8] {
    let mut out = [Vec3::ZERO; 8];
    for (i, c) in out.iter_mut().enumerate() {
        *c = Vec3::new(
            if i & 1 == 0 { low.x } else { high.x },
            if i & 2 == 0 { low.y } else { high.y },
            if i & 4 == 0 { low.z } else { high.z },
        );
    }
    out
}

/// The box's edges the eye sees from the front right and above (the nine
/// that aren't round the back bottom corner), as dashed lines when
/// `dashed`.
pub(super) fn box_edges(scene: &mut Scene, low: Vec3, high: Vec3, stroke: Stroke, dashed: bool) {
    let c = corners(low, high);
    // Corner 0 is low x, low y, low z: the back bottom left one, hidden.
    let edges = [
        (1, 3),
        (1, 5),
        (2, 3),
        (2, 6),
        (3, 7),
        (4, 5),
        (4, 6),
        (5, 7),
        (6, 7),
    ];
    for (a, b) in edges {
        if dashed {
            dashes(scene, c[a], c[b], stroke);
        } else {
            scene.line(vec![c[a], c[b]], stroke);
        }
    }
}

/// A dashed line from `a` to `b`: three dashes.
pub(super) fn dashes(scene: &mut Scene, a: Vec3, b: Vec3, stroke: Stroke) {
    let n = 3;
    for k in 0..n {
        let t0 = (k as f32 + 0.2) / n as f32;
        let t1 = t0 + 0.6 / n as f32;
        scene.line(vec![a.lerp(b, t0), a.lerp(b, t1)], stroke);
    }
}

/// A bold line through `points` in `color` over a dark outline, ending in
/// a solid arrowhead when `arrow`.
pub(super) fn bold(scene: &mut Scene, points: Vec<Vec3>, color: Color32, arrow: bool) {
    let under = Stroke::new(LINE + EDGE, INK);
    let over = Stroke::new(LINE, color);
    if arrow {
        scene.arrow(points.clone(), under);
        scene.arrow(points, over);
    } else {
        scene.line(points.clone(), under);
        scene.line(points, over);
    }
}

/// [`bold`] in 2D.
pub(super) fn bold_2d(painter: &Painter, points: Vec<Pos2>, color: Color32, arrow: bool) {
    for stroke in [Stroke::new(LINE + EDGE, INK), Stroke::new(LINE, color)] {
        painter.add(Shape::line(points.clone(), stroke));
        if arrow && let [.., a, b] = points.as_slice() {
            super::option_pictures::head(painter, *a, *b, stroke);
        }
    }
}

/// An arc round `centre` on the level plane at its height, from `start`
/// to `end` radians (0 = toward +x, turning toward +z), `radius` across,
/// as points.
pub(super) fn arc(centre: Vec3, radius: f32, start: f32, end: f32, steps: usize) -> Vec<Vec3> {
    (0..=steps)
        .map(|k| {
            let t = start + (end - start) * k as f32 / steps as f32;
            centre + Vec3::new(t.cos() * radius, 0.0, t.sin() * radius)
        })
        .collect()
}

/// The pointer: a white arrow outlined in ink, its tip at `tip`, `size`
/// points tall.
pub(super) fn cursor(painter: &Painter, tip: Pos2, size: f32) {
    // A soft shadow, then the arrow.
    let s = size / 16.0;
    painter.circle_filled(
        tip + vec2(6.0 * s, 10.0 * s),
        5.0 * s,
        INK.gamma_multiply(0.25),
    );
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
        mesh.colored_vertex(p, WHITE);
    }
    for k in 1..points.len() as u32 - 1 {
        mesh.add_triangle(0, k, k + 1);
    }
    painter.add(Shape::mesh(mesh));
    let mut ring = points.to_vec();
    ring.push(points[0]);
    painter.add(Shape::line(ring, Stroke::new(1.3, INK)));
}
