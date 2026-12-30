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
mod panels;
mod parts;
mod places;
mod sketch;
mod snapping;
mod tools;
mod transport;
mod world;

pub(crate) use build::{BuildPicture, draw_build, draw_part_tool};
pub(crate) use building::{draw_floor_plan, draw_quick_building};
pub(crate) use code::{CodePicture, draw_code};
pub(crate) use interface::{
    draw_assets, draw_console, draw_explorer, draw_properties, draw_scene_panels,
};
pub(crate) use panels::{PanelPicture, draw_panel, draw_pivot_heading, draw_tool_heading};
pub(crate) use parts::draw_part;
pub(crate) use places::{
    draw_character_studio, draw_effect, draw_face_studio, draw_light, draw_road, draw_street_kit,
    draw_tree_studio,
};
pub(crate) use sketch::{SketchPicture, draw_sketch};
pub(crate) use snapping::{SnapPicture, draw_snap};
pub(crate) use tools::{draw_edit_pivot, draw_reset_pivot, draw_tool};
pub(crate) use transport::{
    draw_airliner, draw_bus, draw_bus_stop, draw_crossing, draw_ferry, draw_line, draw_metro,
    draw_metro_station, draw_signal, draw_slip, draw_station, draw_train, draw_wheel,
};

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
    draw_particles => fx::draw_particles,
    draw_post_fx => fx::draw_post_fx,
    draw_sky => fx::draw_sky,
    draw_sound => fx::draw_sound,
    draw_character => gameplay::draw_character,
    draw_interact => gameplay::draw_interact,
    draw_spawn => gameplay::draw_spawn,
    draw_vehicle => gameplay::draw_vehicle,
    draw_animation => interface::draw_animation,
    draw_controls => interface::draw_controls,
    draw_elements => interface::draw_elements,
    draw_game_menu => interface::draw_game_menu,
    draw_layout => interface::draw_layout,
    draw_screen => interface::draw_screen,
    draw_sequencer => interface::draw_sequencer,
    draw_title_screen => interface::draw_title_screen,
    draw_ui_designer => interface::draw_ui_designer,
    draw_win_or_lose => interface::draw_win_or_lose,
    draw_nature => world::draw_nature,
    draw_scatter => world::draw_scatter,
    draw_terrain => world::draw_terrain,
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
    painter.ctx().graphics_mut(|g| {
        let list = g.entry(layer);
        // First how much of the picture each bright colour covers, so the
        // accent goes only on the small bright bit that tells the story
        // (a road's centre line, a car's windows), never on the whole body.
        let mut areas = [0.0; BUCKETS];
        for index in start.0..end.0 {
            list.mutate_shape(egui::layers::ShapeIdx(index), |clipped| {
                measure(&clipped.shape, &mut areas);
            });
        }
        let tone = Tone::new(&look, areas, rect.area());
        for index in start.0..end.0 {
            list.mutate_shape(egui::layers::ShapeIdx(index), |clipped| {
                tone.shape(&mut clipped.shape);
            });
        }
    });
}

/// How many hues [`silver`] tells apart.
const BUCKETS: usize = 6;

/// Which hue a bright, strong colour has, or `None` for a grey, a dark
/// colour (a brown trunk reads as dark metal) or a see-through one.
fn bucket(color: Color32) -> Option<usize> {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    if a < 40 {
        return None;
    }
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let high = r.max(g).max(b);
    let low = r.min(g).min(b);
    if high < 0.55 || (high - low) / high < 0.45 {
        return None;
    }
    let d = high - low;
    let hue = if high == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if high == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    Some((hue as usize).min(BUCKETS - 1))
}

/// Adds how much of the picture `shape` covers in each bright colour.
fn measure(shape: &Shape, areas: &mut [f32; BUCKETS]) {
    let mut add = |color: Color32, area: f32| {
        if let Some(k) = bucket(color) {
            areas[k] += area.abs();
        }
    };
    let polygon = |points: &[Pos2]| -> f32 {
        let n = points.len();
        (0..n)
            .map(|i| {
                let (a, b) = (points[i], points[(i + 1) % n]);
                a.x * b.y - b.x * a.y
            })
            .sum::<f32>()
            / 2.0
    };
    let length = |points: &[Pos2]| -> f32 { points.windows(2).map(|w| w[0].distance(w[1])).sum() };
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| measure(shape, areas)),
        Shape::Circle(circle) => {
            add(
                circle.fill,
                std::f32::consts::PI * circle.radius * circle.radius,
            );
            add(
                circle.stroke.color,
                std::f32::consts::TAU * circle.radius * circle.stroke.width,
            );
        }
        Shape::Ellipse(ellipse) => {
            add(
                ellipse.fill,
                std::f32::consts::PI * ellipse.radius.x * ellipse.radius.y,
            );
        }
        Shape::LineSegment { points, stroke } => {
            add(stroke.color, points[0].distance(points[1]) * stroke.width);
        }
        Shape::Path(path) => {
            if path.closed {
                add(path.fill, polygon(&path.points));
            }
            if let egui::epaint::ColorMode::Solid(color) = path.stroke.color {
                add(color, length(&path.points) * path.stroke.width);
            }
        }
        Shape::Rect(rect) => add(rect.fill, rect.rect.area()),
        Shape::Mesh(mesh) => {
            for tri in mesh.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|i| &mesh.vertices[tri[i] as usize]);
                add(
                    a.color,
                    (b.pos - a.pos).x * (c.pos - a.pos).y / 2.0
                        - (b.pos - a.pos).y * (c.pos - a.pos).x / 2.0,
                );
            }
        }
        _ => {}
    }
}

/// The colours [`silver`] turns a picture to.
struct Tone {
    dark: Color32,
    light: Color32,
    accent: Color32,
    edge: Color32,
    /// The bright hue that becomes the accent: the one covering least.
    accent_hue: Option<usize>,
    /// The bright hue that covers most, when it's the picture's body: kept
    /// silver, with a hint of the accent.
    body_hue: Option<usize>,
}

impl Tone {
    fn new(look: &Look, areas: [f32; BUCKETS], picture: f32) -> Tone {
        let mix = crate::theme::mix;
        let shown: Vec<usize> = (0..BUCKETS)
            .filter(|&k| areas[k] > picture * 0.004)
            .collect();
        let least = shown
            .iter()
            .copied()
            .min_by(|&a, &b| areas[a].total_cmp(&areas[b]));
        let most = shown
            .iter()
            .copied()
            .max_by(|&a, &b| areas[a].total_cmp(&areas[b]));
        // A colour covering a quarter of the picture is its body, not a mark.
        let accent_hue = least.filter(|&k| areas[k] < picture * 0.25);
        let body_hue = most.filter(|&k| Some(k) != accent_hue);
        Tone {
            dark: mix(look.body, Color32::BLACK, 0.58),
            light: mix(look.body, Color32::WHITE, 0.35),
            accent: look.accent,
            edge: look.edge.color,
            accent_hue,
            body_hue,
        }
    }

    /// A filled face's colour: as [`Tone::color`], but a black face (a
    /// screen, a panel) turns dark metal rather than the outline's ink, so
    /// it still reads on the dark ribbon.
    fn fill(&self, color: Color32) -> Color32 {
        let [r, g, b, a] = color.to_srgba_unmultiplied();
        if a > 0 && (r as u32 + g as u32 + b as u32) < 100 {
            let dark = self.dark;
            return Color32::from_rgba_unmultiplied(dark.r(), dark.g(), dark.b(), a);
        }
        self.color(color)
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
        let hue = bucket(color);
        // Strong colours are darker than greys of the same brightness;
        // lift them so a green hill isn't a dark one in silver.
        let metal_light = if saturation > 0.4 {
            (light * 1.25 + 0.1).min(1.0)
        } else {
            light
        };
        let metal = mix(self.dark, self.light, metal_light.powf(0.8));
        let out = if light < 0.13 && saturation < 0.5 {
            self.edge
        } else if hue.is_some() && hue == self.accent_hue {
            // The story's mark: the accent, as light or dark as it was.
            let t = (light / 0.6).clamp(0.0, 1.6);
            if t < 1.0 {
                mix(mix(self.accent, Color32::BLACK, 0.55), self.accent, t)
            } else {
                mix(self.accent, Color32::WHITE, (t - 1.0) * 0.6)
            }
        } else if hue.is_some() && hue == self.body_hue {
            mix(metal, self.accent, 0.18)
        } else {
            metal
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
                circle.fill = self.fill(circle.fill);
                self.stroke(&mut circle.stroke);
            }
            Shape::Ellipse(ellipse) => {
                ellipse.fill = self.fill(ellipse.fill);
                self.stroke(&mut ellipse.stroke);
            }
            Shape::LineSegment { stroke, .. } => self.stroke(stroke),
            Shape::Path(path) => {
                path.fill = self.fill(path.fill);
                if let egui::epaint::ColorMode::Solid(color) = &mut path.stroke.color {
                    *color = self.color(*color);
                }
                if path.stroke.width > 2.0 {
                    path.stroke.width *= 0.62;
                }
            }
            Shape::Rect(rect) => {
                rect.fill = self.fill(rect.fill);
                self.stroke(&mut rect.stroke);
            }
            Shape::Mesh(mesh) => {
                let mesh = std::sync::Arc::make_mut(mesh);
                for vertex in &mut mesh.vertices {
                    vertex.color = self.fill(vertex.color);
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

/// Gives a flat 2D outline (`points`, going round once) a thickness: its
/// sides stepped back by `depth`, the ones facing down or right drawn in
/// `side`, so the shape stands off the ribbon like the 3D pictures.
pub(super) fn extrude(
    painter: &Painter,
    points: &[Pos2],
    depth: egui::Vec2,
    side: Color32,
    edge: Stroke,
) {
    let n = points.len();
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        let along = b - a;
        // The outward normal of a clockwise (screen) outline.
        let out = vec2(along.y, -along.x);
        // Only the sides that face the depth, and not the slivers nearly
        // edge-on to it, whose feathered outline would spike.
        let facing = out.normalized().dot(depth.normalized()) * signed_area(points).signum();
        if facing <= 0.3 {
            continue;
        }
        painter.add(Shape::convex_polygon(
            vec![a, b, b + depth, a + depth],
            side,
            Stroke::NONE,
        ));
    }
    let back: Vec<Pos2> = points.iter().map(|&point| point + depth).collect();
    let mut outline = back.clone();
    outline.push(back[0]);
    painter.add(Shape::line(outline, edge));
}

/// Twice the signed area of a 2D outline: its sign says which way round
/// it goes.
fn signed_area(points: &[Pos2]) -> f32 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum()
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
        RibbonGroup::Build => {
            |painter, rect| draw_part_tool(painter, rect, crate::gizmo::Tool::Paint)
        }
        RibbonGroup::Solid => |painter, rect| draw_build(painter, rect, BuildPicture::Union),
        RibbonGroup::Sketch => |painter, rect| draw_build(painter, rect, BuildPicture::NewSketch),
        RibbonGroup::Measure => |painter, rect| draw_build(painter, rect, BuildPicture::Measure),
        RibbonGroup::Constraints => {
            |painter, rect| draw_build(painter, rect, BuildPicture::Constraint)
        }
        RibbonGroup::Import => |painter, rect| draw_build(painter, rect, BuildPicture::Import),
        RibbonGroup::Ui => draw_screen,
        RibbonGroup::Studios => draw_animation,
        RibbonGroup::Scripts => |painter, rect| draw_code(painter, rect, CodePicture::Script),
        RibbonGroup::Check => |painter, rect| draw_code(painter, rect, CodePicture::CheckAssets),
        RibbonGroup::Overlays => |painter, rect| draw_code(painter, rect, CodePicture::Overlays),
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
