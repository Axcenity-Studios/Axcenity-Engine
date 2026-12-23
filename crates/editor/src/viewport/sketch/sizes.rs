//! Sizes on the sketch: the picked shape's sizes drawn beside it as
//! dimension lines, each one a click away from being typed.
//!
//! A rectangle shows its width under it and its depth beside it, a circle
//! or polygon its radius, a slot its length and width, and a path the
//! length of each stretch. Clicking a size (with any sketch tool) puts it
//! in a box to type into: Enter sets it, one undo step, in the unit
//! lengths are shown in (`30cm`, `3' 6"`); Escape or a click elsewhere
//! leaves it. A path's typed length holds that stretch at it (the point's
//! `Length`, as the panel's Length box does).

use axcenity_core::{ClassName, InstanceId, Value, Vector2, World};
use axcenity_mesh_edit::profile::Shape;
use axcenity_procedural::sketch::{point_of, shape_of};
use axcenity_render::glam::DVec2;
use eframe::egui::{self, Color32};

use super::{Plane, SketchAction};
use crate::screen::Screen;

const LINE_COLOR: Color32 = Color32::from_rgb(200, 210, 225);
const TEXT_COLOR: Color32 = crate::theme::overlay::MEASURE;
const BACK_COLOR: Color32 = crate::theme::overlay::LABEL_BACK;
const TYPING_COLOR: Color32 = Color32::from_rgb(255, 196, 64);

/// Points from the shape's edge out to the middle of its size's label.
const LABEL_OUT: f32 = 18.0;

/// One size of a shape, as drawn on the sketch.
#[derive(Clone, Debug, PartialEq)]
pub struct Dimension {
    /// What the size is a setting of: the profile, or a path's point (its
    /// stretch to the next point).
    pub target: InstanceId,
    /// The setting: `Size` (with `axis`), `Radius`, `Length` or `Width`.
    pub property: &'static str,
    /// Which of a Vector2 setting's two numbers it is.
    pub axis: Option<usize>,
    /// The size now, in units.
    pub value: f64,
    /// The dimension line, on the sketch's plane.
    pub from: DVec2,
    pub to: DVec2,
    /// The way the label sits off the line, on the plane, one unit long.
    pub out: DVec2,
    /// Before the length, as `R` for a radius.
    pub prefix: &'static str,
}

impl Dimension {
    /// The setting's new value with this size set to `size`.
    pub fn value_with(&self, world: &World, size: f64) -> Value {
        match self.axis {
            Some(axis) => {
                let now = world
                    .get(self.target)
                    .and_then(|i| match i.property(self.property) {
                        Some(Value::Vector2(v)) => Some(*v),
                        _ => None,
                    })
                    .unwrap_or(Vector2::new(0.0, 0.0));
                let mut v = now;
                if axis == 0 {
                    v.x = size as f32;
                } else {
                    v.y = size as f32;
                }
                Value::Vector2(v)
            }
            None => Value::Number(size),
        }
    }
}

/// The size being typed.
#[derive(Clone, Debug, PartialEq)]
pub struct Sizing {
    pub dimension: Dimension,
    pub typed: String,
}

/// The profile whose sizes show: the selected shape of `sketch`, or the
/// shape of its selected point.
pub fn sized_profile(
    world: &World,
    sketch: InstanceId,
    selected: Option<InstanceId>,
) -> Option<InstanceId> {
    let id = selected?;
    let instance = world.get(id)?;
    let profile = match instance.class() {
        ClassName::SketchProfile => id,
        ClassName::SketchPoint => instance.parent()?,
        _ => return None,
    };
    let profile_instance = world.get(profile)?;
    (profile_instance.class() == ClassName::SketchProfile
        && profile_instance.parent() == Some(sketch))
    .then_some(profile)
}

/// The sizes of `profile`, to draw and type.
pub fn dimensions(world: &World, profile: InstanceId) -> Vec<Dimension> {
    let Some(shape) = shape_of(world, profile) else {
        return Vec::new();
    };
    let size = |property, axis, value: f64, (from, to): (DVec2, DVec2), out, prefix| Dimension {
        target: profile,
        property,
        axis,
        value,
        from,
        to,
        out,
        prefix,
    };
    match shape {
        Shape::Rectangle {
            center,
            size: across,
            rotation,
            ..
        } => {
            let turn = DVec2::from_angle(rotation.to_radians());
            let at = |x: f64, y: f64| center + turn.rotate(DVec2::new(x, y));
            let half = across.abs() / 2.0;
            vec![
                size(
                    "Size",
                    Some(0),
                    across.x.abs(),
                    (at(-half.x, -half.y), at(half.x, -half.y)),
                    turn.rotate(-DVec2::Y),
                    "",
                ),
                size(
                    "Size",
                    Some(1),
                    across.y.abs(),
                    (at(half.x, -half.y), at(half.x, half.y)),
                    turn.rotate(DVec2::X),
                    "",
                ),
            ]
        }
        Shape::Circle { center, radius } | Shape::Polygon { center, radius, .. } => {
            vec![size(
                "Radius",
                None,
                radius.abs(),
                (center, center + DVec2::X * radius.abs()),
                DVec2::Y,
                "R ",
            )]
        }
        Shape::Slot {
            center,
            length,
            width,
            rotation,
        } => {
            let turn = DVec2::from_angle(rotation.to_radians());
            let at = |x: f64, y: f64| center + turn.rotate(DVec2::new(x, y));
            let (length, width) = (length.abs().max(width.abs()), width.abs());
            vec![
                size(
                    "Length",
                    None,
                    length,
                    (
                        at(-length / 2.0, -width / 2.0),
                        at(length / 2.0, -width / 2.0),
                    ),
                    turn.rotate(-DVec2::Y),
                    "",
                ),
                size(
                    "Width",
                    None,
                    width,
                    (
                        at(length / 2.0, -width / 2.0),
                        at(length / 2.0, width / 2.0),
                    ),
                    turn.rotate(DVec2::X),
                    "",
                ),
            ]
        }
        Shape::Path(_) => path_dimensions(world, profile),
    }
}

/// A path's stretches, each from its point to the next, labelled outside
/// the shape.
fn path_dimensions(world: &World, profile: InstanceId) -> Vec<Dimension> {
    let points: Vec<(InstanceId, DVec2)> = world
        .get(profile)
        .map(|p| p.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| Some((id, point_of(world, id)?.position)))
        .collect();
    if points.len() < 2 {
        return Vec::new();
    }
    // Anticlockwise shapes have their outside on each stretch's right.
    let n = points.len();
    let area: f64 = (0..n)
        .map(|k| points[k].1.perp_dot(points[(k + 1) % n].1))
        .sum();
    let outside = if area >= 0.0 { -1.0 } else { 1.0 };
    (0..n)
        .filter_map(|k| {
            let (id, from) = points[k];
            let to = points[(k + 1) % n].1;
            let along = (to - from).try_normalize()?;
            Some(Dimension {
                target: id,
                property: "Length",
                axis: None,
                value: from.distance(to),
                from,
                to,
                out: along.perp() * outside,
                prefix: "",
            })
        })
        .collect()
}

fn text_of(dimension: &Dimension, typing: Option<&str>) -> String {
    match typing {
        Some("") => format!("{}{}|", dimension.prefix, super::units(dimension.value)),
        Some(typed) => format!("{typed}| ⏎"),
        None => format!("{}{}", dimension.prefix, super::units(dimension.value)),
    }
}

/// Where `dimension`'s label is on the screen: off its line's middle,
/// [`LABEL_OUT`] points the way it faces out.
pub(super) fn label_center(
    screen: &Screen,
    plane: Plane,
    dimension: &Dimension,
) -> Option<egui::Pos2> {
    let middle = (dimension.from + dimension.to) / 2.0;
    let at = screen.point(plane.to_world(middle))?;
    let out = screen.point(plane.to_world(middle + dimension.out))?;
    let away = (out - at).normalized();
    let away = if away.is_finite() {
        away
    } else {
        egui::vec2(0.0, 1.0)
    };
    Some(at + away * LABEL_OUT)
}

/// The label's box and its laid-out text.
fn label_box(
    painter: &egui::Painter,
    center: egui::Pos2,
    text: String,
    color: Color32,
) -> (egui::Rect, std::sync::Arc<egui::Galley>) {
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let galley = painter.layout_no_wrap(text, font, color);
    let rect = egui::Rect::from_center_size(center, galley.size() + egui::vec2(10.0, 4.0));
    (rect, galley)
}

/// The size whose label is under `pointer`.
pub fn under(
    painter: &egui::Painter,
    screen: &Screen,
    plane: Plane,
    dimensions: &[Dimension],
    pointer: egui::Pos2,
) -> Option<Dimension> {
    dimensions
        .iter()
        .find(|d| {
            label_center(screen, plane, d).is_some_and(|center| {
                let (rect, _) = label_box(painter, center, text_of(d, None), TEXT_COLOR);
                rect.expand(2.0).contains(pointer)
            })
        })
        .cloned()
}

/// Typing into a size: digits and the rest of a length go to `typed`;
/// Enter sets it (`Some(Some(action))`), Escape leaves it (`Some(None)`).
/// `None` while it goes on.
pub fn keys(ui: &egui::Ui, world: &World, sizing: &mut Sizing) -> Option<Option<SketchAction>> {
    super::pull::take_typed(ui, &mut sizing.typed);
    if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        return Some(None);
    }
    if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
        let size = axcenity_editor_tools::pull::typed_distance(&sizing.typed)
            .map(f64::from)
            .filter(|size| *size > 1e-4);
        return Some(size.map(|size| SketchAction::SetSize {
            target: sizing.dimension.target,
            property: sizing.dimension.property,
            value: sizing.dimension.value_with(world, size),
        }));
    }
    None
}

/// Draws `dimensions` on `plane`, the one being typed (`sizing`) as a
/// box with what's typed.
pub fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    plane: Plane,
    dimensions: &[Dimension],
    sizing: Option<&Sizing>,
) {
    for dimension in dimensions {
        let typing = sizing
            .filter(|s| {
                s.dimension.target == dimension.target
                    && s.dimension.property == dimension.property
                    && s.dimension.axis == dimension.axis
            })
            .map(|s| s.typed.as_str());
        // The line, with a short tick at each end.
        let ends = (
            screen.point(plane.to_world(dimension.from)),
            screen.point(plane.to_world(dimension.to)),
        );
        let (Some(a), Some(b)) = ends else {
            continue;
        };
        let stroke = egui::Stroke::new(1.0, LINE_COLOR);
        let lift = |p: egui::Pos2| {
            let out =
                screen
                    .point(plane.to_world(
                        if p == a { dimension.from } else { dimension.to } + dimension.out,
                    ))
                    .map(|o| (o - p).normalized())
                    .filter(|v| v.is_finite())
                    .unwrap_or(egui::vec2(0.0, 1.0));
            p + out * (LABEL_OUT * 0.5)
        };
        let (la, lb) = (lift(a), lift(b));
        painter.line_segment([la, lb], stroke);
        painter.line_segment([a, la], stroke);
        painter.line_segment([b, lb], stroke);
        let Some(center) = label_center(screen, plane, dimension) else {
            continue;
        };
        let color = if typing.is_some() {
            TYPING_COLOR
        } else {
            TEXT_COLOR
        };
        let (rect, galley) = label_box(painter, center, text_of(dimension, typing), color);
        painter.rect_filled(rect, 4, BACK_COLOR);
        if typing.is_some() {
            painter.rect_stroke(
                rect,
                4,
                egui::Stroke::new(1.5, TYPING_COLOR),
                egui::StrokeKind::Outside,
            );
        }
        painter.galley(rect.min + egui::vec2(5.0, 2.0), galley, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::EnumItem;

    fn profile(world: &mut World, shape: &str, props: &[(&str, Value)]) -> InstanceId {
        let sketch = world.create(ClassName::Sketch).unwrap();
        let profile = world.create(ClassName::SketchProfile).unwrap();
        world.set_parent(profile, Some(sketch)).unwrap();
        world
            .set_property(
                profile,
                "Shape",
                Value::EnumItem(EnumItem {
                    enum_name: "SketchShape".into(),
                    item: shape.into(),
                }),
            )
            .unwrap();
        for (name, value) in props {
            world.set_property(profile, name, value.clone()).unwrap();
        }
        profile
    }

    #[test]
    fn a_rectangle_shows_its_width_below_it_and_its_depth_beside_it() {
        let mut world = World::new();
        let id = profile(
            &mut world,
            "Rectangle",
            &[
                ("Center", Value::Vector2(Vector2::new(1.0, 0.0))),
                ("Size", Value::Vector2(Vector2::new(8.0, 6.0))),
            ],
        );
        let sizes = dimensions(&world, id);
        assert_eq!(sizes.len(), 2);
        let (width, depth) = (&sizes[0], &sizes[1]);
        assert_eq!((width.value, width.axis), (8.0, Some(0)));
        assert!(width.from.distance(DVec2::new(-3.0, -3.0)) < 1e-9);
        assert!(width.out.distance(-DVec2::Y) < 1e-9);
        assert_eq!((depth.value, depth.axis), (6.0, Some(1)));
        assert!(depth.to.distance(DVec2::new(5.0, 3.0)) < 1e-9);
        // Typing 10 into the width keeps the depth.
        assert_eq!(
            width.value_with(&world, 10.0),
            Value::Vector2(Vector2::new(10.0, 6.0))
        );
    }

    #[test]
    fn a_circle_shows_its_radius() {
        let mut world = World::new();
        let id = profile(&mut world, "Circle", &[("Radius", Value::Number(2.5))]);
        let sizes = dimensions(&world, id);
        assert_eq!(sizes.len(), 1);
        assert_eq!((sizes[0].property, sizes[0].value), ("Radius", 2.5));
        assert_eq!(sizes[0].prefix, "R ");
        assert_eq!(sizes[0].value_with(&world, 4.0), Value::Number(4.0));
    }

    #[test]
    fn a_paths_stretches_are_labelled_outside_it() {
        let mut world = World::new();
        let id = profile(&mut world, "Path", &[]);
        // Anticlockwise: 4 along X, then up 3, then back.
        for at in [(0.0, 0.0), (4.0, 0.0), (4.0, 3.0)] {
            let point = world.create(ClassName::SketchPoint).unwrap();
            world.set_parent(point, Some(id)).unwrap();
            world
                .set_property(point, "Position", Value::Vector2(Vector2::new(at.0, at.1)))
                .unwrap();
        }
        let sizes = dimensions(&world, id);
        assert_eq!(sizes.len(), 3);
        assert!((sizes[0].value - 4.0).abs() < 1e-6);
        assert_eq!(sizes[0].property, "Length");
        // The bottom stretch's label is below it, outside the triangle.
        assert!(
            sizes[0].out.distance(-DVec2::Y) < 1e-9,
            "{:?}",
            sizes[0].out
        );
        assert!((sizes[2].value - 5.0).abs() < 1e-6);
    }

    #[test]
    fn only_a_picked_shape_of_the_edited_sketch_shows_its_sizes() {
        let mut world = World::new();
        let id = profile(&mut world, "Circle", &[]);
        let sketch = world.get(id).unwrap().parent().unwrap();
        let point = world.create(ClassName::SketchPoint).unwrap();
        world.set_parent(point, Some(id)).unwrap();
        assert_eq!(sized_profile(&world, sketch, Some(id)), Some(id));
        assert_eq!(sized_profile(&world, sketch, Some(point)), Some(id));
        assert_eq!(sized_profile(&world, sketch, Some(sketch)), None);
        assert_eq!(sized_profile(&world, sketch, None), None);
        let other = world.create(ClassName::Sketch).unwrap();
        assert_eq!(sized_profile(&world, other, Some(id)), None);
    }
}
