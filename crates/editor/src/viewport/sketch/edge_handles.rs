//! The taper ring and the rounding arrow on a sketch solid's top.
//!
//! While the extrude arrow shows on a one-side Extrude's top, a **ring**
//! sits on the top's first corner: drag it in or out across the top and
//! the sides lean by that much (the Extrude's Taper, the angle whose
//! tangent is the corner's move over the solid's height). A small
//! **arrow** sits on the middle of the top's first edge, pointing in and
//! down: drag it in and the edges round and bottom get rounded that far
//! (Edges Round and EdgeSize; a Bevel stays a bevel), back to nothing and
//! they're sharp again. Each drag is one undo step; Shift drags without
//! the grid.

use axcenity_core::{InstanceId, Value, World};
use axcenity_editor_tools::pull as math;
use axcenity_render::glam::Vec3;
use eframe::egui::{self, Color32, Stroke};

use super::super::pull::Face;
use super::SketchAction;
use crate::screen::Screen;

const COLOR: Color32 = Color32::from_rgb(64, 156, 255);
const HOT_COLOR: Color32 = Color32::from_rgb(255, 196, 64);
const LABEL_COLOR: Color32 = crate::theme::overlay::MEASURE;
const LABEL_BACK: Color32 = crate::theme::overlay::LABEL_BACK;

/// Points from a handle the mouse takes it from.
const REACH: f32 = 10.0;

/// The rounding arrow's length, in points.
const ARROW_POINTS: f32 = 28.0;

/// The steepest taper, in degrees, as the panel allows.
const MOST_TAPER: f64 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Taper,
    Round,
}

/// A handle on the top, in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Handle {
    pub kind: Kind,
    /// Where it is now.
    pub at: Vec3,
    /// The way a drag moves it, one unit long.
    pub way: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
struct Dragging {
    handle: Handle,
    /// How far along its way it's been dragged.
    moved: f32,
}

/// The handles' state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EdgeHandles {
    hover: Option<Kind>,
    dragging: Option<Dragging>,
}

fn number(world: &World, id: InstanceId, name: &str, default: f64) -> f64 {
    world
        .get(id)
        .and_then(|i| i.property(name))
        .and_then(Value::as_number)
        .unwrap_or(default)
}

fn item(world: &World, id: InstanceId, name: &str) -> Option<String> {
    match world.get(id)?.property(name) {
        Some(Value::EnumItem(e)) => Some(e.item.clone()),
        _ => None,
    }
}

/// Extrude `id`'s taper ring and rounding arrow, standing on its top `cap`
/// (as `pull::far_cap` gives it). None for a Both ways Extrude.
pub fn handles(world: &World, id: InstanceId, cap: &Face) -> Vec<Handle> {
    if item(world, id, "Direction").as_deref() == Some("Symmetric") {
        return Vec::new();
    }
    let Some(outline) = cap.loops.first().filter(|l| l.len() >= 3) else {
        return Vec::new();
    };
    let middle = outline.iter().copied().sum::<Vec3>() / outline.len() as f32;
    let height = number(world, id, "Distance", 4.0).abs() as f32;
    let taper = number(world, id, "Taper", 0.0).to_radians() as f32;
    let inward = |p: Vec3| {
        let flat = middle - p;
        (flat - cap.normal * flat.dot(cap.normal)).normalize_or_zero()
    };
    // The corner moves in as the sides lean in.
    let corner = outline[0];
    let taper_way = inward(corner);
    let taper_at = corner + taper_way * (height * taper.tan());
    // The first edge's middle, rounded in by EdgeSize, pointing in and
    // down off the top.
    let (a, b) = (outline[0], outline[1]);
    let edge_middle = (a + b) / 2.0;
    let across = (b - a).cross(cap.normal).normalize_or_zero();
    let edge_in = if across.dot(middle - edge_middle) >= 0.0 {
        across
    } else {
        -across
    };
    let rounded = item(world, id, "Edges").is_some_and(|e| e != "Sharp");
    let size = if rounded {
        number(world, id, "EdgeSize", 0.0) as f32
    } else {
        0.0
    };
    let round_way = (edge_in - cap.normal).normalize_or_zero();
    vec![
        Handle {
            kind: Kind::Taper,
            at: taper_at,
            way: taper_way,
        },
        Handle {
            kind: Kind::Round,
            at: edge_middle + round_way * size * std::f32::consts::SQRT_2,
            way: round_way,
        },
    ]
}

/// The settings a handle dragged `moved` along its way gives Extrude `id`.
pub fn edits_after(
    world: &World,
    id: InstanceId,
    kind: Kind,
    moved: f32,
) -> Vec<(&'static str, Value)> {
    match kind {
        Kind::Taper => {
            let height = number(world, id, "Distance", 4.0).abs().max(1e-3);
            let now = number(world, id, "Taper", 0.0);
            let offset = height * now.to_radians().tan() + f64::from(moved);
            let taper = (offset / height)
                .atan()
                .to_degrees()
                .clamp(-MOST_TAPER, MOST_TAPER);
            vec![("Taper", Value::Number((taper * 100.0).round() / 100.0))]
        }
        Kind::Round => {
            let edges = item(world, id, "Edges").unwrap_or_else(|| "Sharp".into());
            let now = if edges == "Sharp" {
                0.0
            } else {
                number(world, id, "EdgeSize", 0.0)
            };
            let size = (now + f64::from(moved) / std::f64::consts::SQRT_2).max(0.0);
            let enum_item = |name: &str| {
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "ExtrudeEdges".into(),
                    item: name.into(),
                })
            };
            if size < 1e-3 {
                return vec![("Edges", enum_item("Sharp"))];
            }
            let kept = if edges == "Chamfer" {
                "Chamfer"
            } else {
                "Fillet"
            };
            vec![
                ("Edges", enum_item(kept)),
                ("EdgeSize", Value::Number((size * 1000.0).round() / 1000.0)),
            ]
        }
    }
}

impl EdgeHandles {
    pub fn stop(&mut self) {
        *self = Self::default();
    }

    pub fn busy(&self) -> bool {
        self.dragging.is_some()
    }

    /// The mouse on the handles of Extrude `extrude` (its top `cap`): `None`
    /// when they don't take it; else the change a drag let go made.
    #[allow(clippy::too_many_arguments)]
    pub fn input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        extrude: Option<InstanceId>,
        cap: Option<&Face>,
        step: f32,
    ) -> Option<Option<SketchAction>> {
        self.hover = None;
        let (Some(id), Some(cap)) = (extrude, cap) else {
            self.dragging = None;
            return None;
        };
        let (pointer, shift) = ui.input(|i| (i.pointer.latest_pos(), i.modifiers.shift));
        let pointer = pointer.filter(|_| response.contains_pointer());
        let step = if shift { 0.0 } else { step };
        if let Some(dragging) = self.dragging.as_mut() {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.dragging = None;
                return Some(None);
            }
            if let Some(p) = pointer {
                let ray = screen.ray(p);
                if let Some(d) = math::along(
                    dragging.handle.at,
                    dragging.handle.way,
                    ray.origin,
                    ray.direction,
                ) {
                    dragging.moved = math::stepped(d, step / 4.0);
                }
            }
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                let dragging = self.dragging.take()?;
                if dragging.moved == 0.0 {
                    return Some(None);
                }
                return Some(Some(SketchAction::SetExtrude {
                    extrude: id,
                    edits: edits_after(world, id, dragging.handle.kind, dragging.moved),
                }));
            }
            return Some(None);
        }
        let press = ui.input(|i| i.pointer.press_origin());
        let found = |p: egui::Pos2| {
            handles(world, id, cap).into_iter().find(|handle| {
                let Some(at) = screen.point(handle.at) else {
                    return false;
                };
                match handle.kind {
                    Kind::Taper => p.distance(at) <= REACH,
                    Kind::Round => tip(screen, handle)
                        .is_some_and(|end| distance_to(p, at, end) <= REACH * 0.8),
                }
            })
        };
        self.hover = pointer.and_then(found).map(|h| h.kind);
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(handle) = press.and_then(found)
        {
            self.dragging = Some(Dragging { handle, moved: 0.0 });
            return Some(None);
        }
        // Keep a press on a handle from reaching what's behind it.
        let down = ui.input(|i| i.pointer.primary_down());
        (down && press.and_then(found).is_some()).then_some(None)
    }
}

fn tip(screen: &Screen, handle: &Handle) -> Option<egui::Pos2> {
    let at = screen.point(handle.at)?;
    let a_unit = screen.point(handle.at + handle.way)?;
    let per_unit = at.distance(a_unit).max(1e-3);
    screen.point(handle.at + handle.way * (ARROW_POINTS / per_unit))
}

fn distance_to(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() > 0.0 {
        ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(a + ab * t)
}

/// Draws the handles of `extrude` on its top `cap`, a dragged one where
/// the drag has it, with what it would set.
pub fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    world: &World,
    extrude: InstanceId,
    cap: &Face,
    state: &EdgeHandles,
) {
    let shadow = Stroke::new(5.0_f32, Color32::from_black_alpha(140));
    for handle in handles(world, extrude, cap) {
        let dragged = state
            .dragging
            .as_ref()
            .filter(|d| d.handle.kind == handle.kind);
        let handle = match dragged {
            Some(d) => Handle {
                at: d.handle.at + d.handle.way * d.moved,
                ..d.handle.clone()
            },
            None => handle,
        };
        let hot = dragged.is_some() || state.hover == Some(handle.kind);
        let color = if hot { HOT_COLOR } else { COLOR };
        let Some(at) = screen.point(handle.at) else {
            continue;
        };
        match handle.kind {
            Kind::Taper => {
                painter.circle_stroke(at, 7.0, shadow);
                painter.circle_stroke(at, 7.0, Stroke::new(2.5_f32, color));
            }
            Kind::Round => {
                if let Some(end) = tip(screen, &handle) {
                    painter.line_segment([at, end], shadow);
                    painter.line_segment([at, end], Stroke::new(2.5_f32, color));
                    painter.circle_filled(end, 4.0, color);
                }
            }
        }
        let text = match (dragged, handle.kind) {
            (Some(d), kind) => {
                let edits = edits_after(world, extrude, kind, d.moved);
                let value = |name| {
                    edits
                        .iter()
                        .find(|(n, _)| *n == name)
                        .and_then(|(_, v)| v.as_number())
                };
                Some(match kind {
                    Kind::Taper => format!("Taper {:.1}°", value("Taper").unwrap_or(0.0)),
                    Kind::Round => match value("EdgeSize") {
                        Some(size) => format!("Round {}", axcenity_editor_kit::lengths::text(size)),
                        None => "Sharp".to_owned(),
                    },
                })
            }
            (None, Kind::Taper) if hot => Some("Drag to taper".to_owned()),
            (None, Kind::Round) if hot => Some("Drag to round the edges".to_owned()),
            _ => None,
        };
        if let Some(text) = text {
            let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
            let galley = painter.layout_no_wrap(text, font, LABEL_COLOR);
            let place = at + egui::vec2(12.0, -galley.size().y - 6.0);
            let back =
                egui::Rect::from_min_size(place, galley.size()).expand2(egui::vec2(6.0, 3.0));
            painter.rect_filled(back, 4, LABEL_BACK);
            painter.galley(place, galley, LABEL_COLOR);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::pull;
    use axcenity_core::{ClassName, EnumItem};

    fn solid() -> (World, InstanceId) {
        let mut world = World::new();
        let sketch = world.create(ClassName::Sketch).unwrap();
        world.set_parent(sketch, Some(world.workspace())).unwrap();
        let profile = world.create(ClassName::SketchProfile).unwrap();
        world.set_parent(profile, Some(sketch)).unwrap();
        let extrude = world.create(ClassName::Extrude).unwrap();
        world.set_parent(extrude, Some(sketch)).unwrap();
        (world, extrude)
    }

    #[test]
    fn dragging_the_ring_in_by_the_solids_height_leans_its_sides_45_degrees() {
        let (world, id) = solid();
        let edits = edits_after(&world, id, Kind::Taper, 4.0);
        assert_eq!(edits, vec![("Taper", Value::Number(45.0))]);
        // Out, they lean out; never past the panel's 60.
        let out = edits_after(&world, id, Kind::Taper, -400.0);
        assert_eq!(out, vec![("Taper", Value::Number(-60.0))]);
    }

    #[test]
    fn the_rounding_arrow_rounds_the_edges_and_back_to_nothing_leaves_them_sharp() {
        let (mut world, id) = solid();
        let round = edits_after(&world, id, Kind::Round, 0.5 * std::f32::consts::SQRT_2);
        assert_eq!(round.len(), 2);
        assert_eq!(round[1], ("EdgeSize", Value::Number(0.5)));
        assert!(matches!(&round[0].1, Value::EnumItem(e) if e.item == "Fillet"));
        // A bevel stays a bevel.
        world
            .set_property(
                id,
                "Edges",
                Value::EnumItem(EnumItem {
                    enum_name: "ExtrudeEdges".into(),
                    item: "Chamfer".into(),
                }),
            )
            .unwrap();
        world
            .set_property(id, "EdgeSize", Value::Number(0.5))
            .unwrap();
        let bevel = edits_after(&world, id, Kind::Round, 0.1);
        assert!(matches!(&bevel[0].1, Value::EnumItem(e) if e.item == "Chamfer"));
        let gone = edits_after(&world, id, Kind::Round, -10.0);
        assert_eq!(gone.len(), 1);
        assert!(matches!(&gone[0].1, Value::EnumItem(e) if e.item == "Sharp"));
    }

    #[test]
    fn the_handles_sit_on_the_top_corner_and_edge_and_none_on_a_both_ways_solid() {
        let (mut world, id) = solid();
        let cap = pull::far_cap(&world, id).expect("a top");
        let handles = handles(&world, id, &cap);
        assert_eq!(handles.len(), 2);
        let corner = cap.loops[0][0];
        assert!(handles[0].at.distance(corner) < 1e-4);
        // The ring moves in across the top, the arrow in and down.
        assert!(handles[0].way.dot(cap.normal).abs() < 1e-4);
        assert!(handles[1].way.dot(cap.normal) < -0.7);
        world
            .set_property(
                id,
                "Direction",
                Value::EnumItem(EnumItem {
                    enum_name: "ExtrudeDirection".into(),
                    item: "Symmetric".into(),
                }),
            )
            .unwrap();
        assert!(super::handles(&world, id, &cap).is_empty());
    }
}
