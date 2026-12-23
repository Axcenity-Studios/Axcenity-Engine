//! The Guide and Angle Guide tools in the Scene View, and the guides drawn
//! while editing (`docs/editor/sketches.md`, Guides).
//!
//! - **Guide**: press on an edge of a flat face (or on a guide line) and
//!   drag away: a guide line follows the mouse, along that edge, the
//!   distance shown. Pressed on a corner or a guide point instead, the
//!   drag leaves a guide point that far from it. A click and a second
//!   click work as the drag does; type a distance and press Enter for an
//!   exact one.
//! - **Angle Guide**: click a corner (or anywhere on a face), then click
//!   again to set the angle from the edge leaving that corner, or type
//!   degrees and press Enter. The guide line goes through the corner, on
//!   the face.
//!
//! The app makes the `Guide` Instances (`app/guides.rs`).

use axcenity_core::World;
use axcenity_core::guides::{GuideShape, guides};
use axcenity_editor_tools::pull as pull_math;
use axcenity_render::glam::{Quat, Vec3};
use eframe::egui::{self, Color32, Stroke};

use super::pull;
use super::section::SectionCut;
use crate::screen::Screen;

/// The guides' colour: dashed lines and crosses.
pub const GUIDE_COLOR: Color32 = Color32::from_rgb(120, 200, 255);
const EDGE_COLOR: Color32 = crate::theme::overlay::HOVER;
/// How near the mouse must be, in points, to take a corner or an edge.
const POINT_REACH: f32 = 10.0;
const EDGE_REACH: f32 = 12.0;
/// A press that moves less than this is a click, in points.
const CLICK_POINTS: f32 = 4.0;
/// How far a guide line is drawn each way, in units.
const REACH: f32 = 4000.0;

/// Which guide tool is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GuideToolKind {
    Line,
    Angle,
}

/// What a guide tool did this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GuideAction {
    /// A new guide: a line through `point` along `direction`, or a guide
    /// point when `direction` is zero.
    Add { point: Vec3, direction: Vec3 },
    /// Escape with nothing to cancel: put the tool away.
    Stop,
}

/// What the mouse can take hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grab {
    /// An edge from `a` to `b` (or a guide line through them), on a plane
    /// facing `normal`.
    Edge { a: Vec3, b: Vec3, normal: Vec3 },
    /// A corner or a guide point, on a plane facing `normal`; `base` is
    /// the way an edge leaves it, if one does.
    Point {
        at: Vec3,
        normal: Vec3,
        base: Option<Vec3>,
    },
}

impl Grab {
    fn normal(&self) -> Vec3 {
        match *self {
            Grab::Edge { normal, .. } | Grab::Point { normal, .. } => normal,
        }
    }

    fn origin(&self) -> Vec3 {
        match *self {
            Grab::Edge { a, .. } => a,
            Grab::Point { at, .. } => at,
        }
    }
}

/// A guide being placed.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placing {
    grab: Grab,
    /// The kind it was started with.
    kind: GuideToolKind,
    /// The guide it would make now, and its distance (or angle, in
    /// degrees) to show.
    guide: Option<(Vec3, Vec3)>,
    shown: f32,
    from: egui::Pos2,
    /// The button is held (a drag), not clicked (click, move, click).
    held: bool,
}

/// The guide tools' state in the viewport.
#[derive(Clone, Debug, Default)]
pub struct GuideToolInput {
    pub hover: Option<Grab>,
    placing: Option<Placing>,
    /// A distance or an angle being typed.
    pub typed: String,
}

/// Where `ray` meets the plane through `origin` facing `normal`.
fn on_plane(origin: Vec3, normal: Vec3, ray: axcenity_scene::Ray) -> Option<Vec3> {
    let facing = ray.direction.dot(normal);
    if facing.abs() < 1e-5 {
        return None;
    }
    let distance = (origin - ray.origin).dot(normal) / facing;
    (distance > 0.0).then(|| ray.at(distance))
}

fn segment_distance(p: egui::Pos2, [a, b]: [egui::Pos2; 2]) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() > 0.0 {
        ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + ab * t).distance(p)
}

/// The plane a guide alone lies on, for dragging off it: level, unless
/// it stands upright.
fn guide_plane(direction: Vec3) -> Vec3 {
    if direction.cross(Vec3::Y).length() < 1e-3 {
        Vec3::X
    } else {
        Vec3::Y
    }
}

fn vec3(v: axcenity_core::Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

/// The corner, edge or guide nearest `pointer`: a face's corners and
/// edges first, then the guides.
pub fn grab_at(
    world: &World,
    screen: &Screen,
    pointer: egui::Pos2,
    cut: Option<SectionCut>,
) -> Option<Grab> {
    let face = pull::face_under(world, screen.ray(pointer), cut);
    let mut best_point: Option<(f32, Grab)> = None;
    let mut best_edge: Option<(f32, Grab)> = None;
    let keep = |best: &mut Option<(f32, Grab)>, d: f32, grab: Grab| {
        if best.is_none_or(|(old, _)| d < old) {
            *best = Some((d, grab));
        }
    };
    if let Some(face) = &face {
        for points in &face.loops {
            let n = points.len();
            for i in 0..n {
                let (a, b) = (points[i], points[(i + 1) % n]);
                if let Some(at) = screen.point(a) {
                    let d = at.distance(pointer);
                    if d <= POINT_REACH {
                        let base = (b - a).try_normalize();
                        keep(
                            &mut best_point,
                            d,
                            Grab::Point {
                                at: a,
                                normal: face.normal,
                                base,
                            },
                        );
                    }
                }
                if let Some(line) = screen.line(a, b) {
                    let d = segment_distance(pointer, line);
                    if d <= EDGE_REACH {
                        keep(
                            &mut best_edge,
                            d,
                            Grab::Edge {
                                a,
                                b,
                                normal: face.normal,
                            },
                        );
                    }
                }
            }
        }
    }
    for (_, guide) in guides(world) {
        match guide {
            GuideShape::Point(at) => {
                let at = vec3(at);
                if let Some(on) = screen.point(at) {
                    let d = on.distance(pointer);
                    if d <= POINT_REACH {
                        let normal = face.as_ref().map_or(Vec3::Y, |f| f.normal);
                        keep(
                            &mut best_point,
                            d,
                            Grab::Point {
                                at,
                                normal,
                                base: None,
                            },
                        );
                    }
                }
            }
            GuideShape::Line { point, direction } => {
                let (point, direction) = (vec3(point), vec3(direction));
                let (a, b) = (point - direction * REACH, point + direction * REACH);
                if let Some(line) = screen.line(a, b) {
                    let d = segment_distance(pointer, line);
                    if d <= EDGE_REACH {
                        let normal = face
                            .as_ref()
                            .map(|f| f.normal)
                            .filter(|n| n.dot(direction).abs() < 1e-3)
                            .unwrap_or_else(|| guide_plane(direction));
                        keep(
                            &mut best_edge,
                            d + 0.5,
                            Grab::Edge {
                                a: point,
                                b: point + direction,
                                normal,
                            },
                        );
                    }
                }
            }
        }
    }
    if let Some((_, point)) = best_point {
        return Some(point);
    }
    if let Some((_, edge)) = best_edge {
        return Some(edge);
    }
    // Anywhere on a face: an Angle Guide turns round that spot.
    face.map(|face| Grab::Point {
        at: face.anchor,
        normal: face.normal,
        base: None,
    })
}

/// The guide `grab` gives with the mouse at `at` (on its plane), and the
/// distance or angle to show. `step` rounds distances, `angle_step`
/// angles (degrees; 0 for none).
pub fn guide_from(
    kind: GuideToolKind,
    grab: Grab,
    at: Vec3,
    typed: Option<f32>,
    (step, angle_step): (f32, f32),
) -> Option<((Vec3, Vec3), f32)> {
    let round = |value: f32, step: f32| {
        if step > 0.0 {
            (value / step).round() * step
        } else {
            value
        }
    };
    match (kind, grab) {
        (GuideToolKind::Line, Grab::Edge { a, b, normal }) => {
            let along = (b - a).try_normalize()?;
            let off = (at - a) - along * (at - a).dot(along);
            // Straight out across the face, the mouse's side.
            let across = off
                .try_normalize()
                .or_else(|| normal.cross(along).try_normalize())?;
            let distance = typed.unwrap_or_else(|| round(off.length(), step));
            Some(((a + across * distance, along), distance))
        }
        (GuideToolKind::Line, Grab::Point { at: from, .. }) => {
            let way = (at - from).try_normalize()?;
            let distance = typed.unwrap_or_else(|| round((at - from).length(), step));
            Some(((from + way * distance, Vec3::ZERO), distance))
        }
        (GuideToolKind::Angle, grab) => {
            let normal = grab.normal();
            let center = grab.origin();
            let base = match grab {
                Grab::Edge { a, b, .. } => (b - a).try_normalize(),
                Grab::Point { base, .. } => base,
            }
            .or_else(|| plane_x(normal))?;
            let to = at - center;
            let to = to - normal * to.dot(normal);
            let angle = match typed {
                Some(degrees) => degrees,
                None => {
                    let to = to.try_normalize()?;
                    let degrees = base.cross(to).dot(normal).atan2(base.dot(to)).to_degrees();
                    round(degrees, angle_step)
                }
            };
            let way = Quat::from_axis_angle(normal, angle.to_radians()) * base;
            Some(((center, way), angle))
        }
    }
}

/// A level way across a plane facing `normal` (its X, as a sketch on it
/// would have).
fn plane_x(normal: Vec3) -> Option<Vec3> {
    let level = normal.cross(Vec3::Y);
    if level.length() > 1e-3 {
        level.try_normalize()
    } else {
        Some(Vec3::X)
    }
}

impl GuideToolInput {
    /// Forgets the guide being placed and anything typed.
    pub fn stop(&mut self) {
        self.hover = None;
        self.placing = None;
        self.typed.clear();
    }

    /// Whether a distance or angle is being typed, so Enter and Backspace
    /// are its.
    pub fn typing(&self) -> bool {
        !self.typed.is_empty() || self.placing.is_some()
    }

    /// What the mouse and keys do with `kind` on this frame. `steps` are
    /// the Move snap (units) and the Rotate snap (degrees); Shift places
    /// freely.
    #[allow(clippy::too_many_arguments)]
    pub fn input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        cut: Option<SectionCut>,
        kind: GuideToolKind,
        steps: (f32, f32),
    ) -> Option<GuideAction> {
        let (pointer, modifiers) = ui.input(|input| (input.pointer.latest_pos(), input.modifiers));
        let pointer = pointer.filter(|_| response.contains_pointer());
        let steps = if modifiers.shift { (0.0, 0.0) } else { steps };
        if let Some(action) = self.keys(ui, screen, pointer, steps) {
            return Some(action);
        }
        if modifiers.alt {
            return None;
        }
        if let Some(placing) = &mut self.placing {
            if let Some(at) = pointer
                .and_then(|p| on_plane(placing.grab.origin(), placing.grab.normal(), screen.ray(p)))
                && let Some((guide, shown)) =
                    guide_from(placing.kind, placing.grab, at, None, steps)
            {
                placing.guide = Some(guide);
                placing.shown = shown;
            }
            let moved = pointer.is_some_and(|p| p.distance(placing.from) > CLICK_POINTS);
            let done = if placing.held {
                response.drag_stopped_by(egui::PointerButton::Primary)
            } else {
                response.clicked_by(egui::PointerButton::Primary)
            };
            if done {
                let placing = self.placing.take().expect("placing");
                if !moved && placing.held {
                    self.placing = Some(Placing {
                        held: false,
                        ..placing
                    });
                    return None;
                }
                if let Some((point, direction)) = placing.guide {
                    return Some(GuideAction::Add { point, direction });
                }
            }
            return None;
        }
        self.hover = pointer.and_then(|p| grab_at(world, screen, p, cut));
        let held = if response.drag_started_by(egui::PointerButton::Primary) {
            true
        } else if response.clicked_by(egui::PointerButton::Primary) {
            false
        } else {
            return None;
        };
        // A drag starts once the mouse has moved a little: take hold where
        // the button went down.
        let from = match ui.input(|input| input.pointer.press_origin()) {
            Some(press) if held => press,
            _ => pointer?,
        };
        let grab = grab_at(world, screen, from, cut)?;
        self.placing = Some(Placing {
            grab,
            kind,
            guide: None,
            shown: 0.0,
            from,
            held,
        });
        None
    }

    /// The keys: a distance (or angle) typed, Enter to use it, Escape to
    /// forget it, cancel, or put the tool away.
    fn keys(
        &mut self,
        ui: &egui::Ui,
        screen: &Screen,
        pointer: Option<egui::Pos2>,
        steps: (f32, f32),
    ) -> Option<GuideAction> {
        if ui.ctx().egui_wants_keyboard_input() {
            return None;
        }
        let typed = &mut self.typed;
        let placing = self.placing.is_some();
        ui.input_mut(|input| {
            input.events.retain(|event| match event {
                egui::Event::Text(text) if placing => {
                    let starts = |c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | '(');
                    let before = typed.len();
                    for c in text.chars().filter(|c| !c.is_control()) {
                        if !typed.is_empty() || starts(c) {
                            typed.push(c);
                        }
                    }
                    typed.len() == before
                }
                egui::Event::Key {
                    key: egui::Key::Backspace,
                    pressed: true,
                    ..
                } if !typed.is_empty() => {
                    typed.pop();
                    false
                }
                _ => true,
            })
        });
        let pressed = |key| ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
        if pressed(egui::Key::Escape) {
            if !self.typed.is_empty() {
                self.typed.clear();
            } else if self.placing.take().is_none() {
                return Some(GuideAction::Stop);
            }
            return None;
        }
        if !self.typed.is_empty() && pressed(egui::Key::Enter) {
            let text = std::mem::take(&mut self.typed);
            let placing = self.placing.take()?;
            let value = match placing.kind {
                GuideToolKind::Line => pull_math::typed_distance(&text)?.abs(),
                GuideToolKind::Angle => text.trim().trim_end_matches('°').parse::<f32>().ok()?,
            };
            let at = pointer
                .and_then(|p| on_plane(placing.grab.origin(), placing.grab.normal(), screen.ray(p)))
                .unwrap_or_else(|| {
                    placing.grab.origin() + placing.grab.normal().any_orthonormal_vector()
                });
            let (point, direction) =
                guide_from(placing.kind, placing.grab, at, Some(value), steps)?.0;
            return Some(GuideAction::Add { point, direction });
        }
        None
    }
}

/// The dashed line from `a` to `b` on the screen.
fn dashed(painter: &egui::Painter, screen: &Screen, a: Vec3, b: Vec3, stroke: Stroke) {
    if let Some([a, b]) = screen.line(a, b) {
        painter.extend(egui::Shape::dashed_line(&[a, b], stroke, 8.0, 5.0));
    }
}

fn cross(painter: &egui::Painter, screen: &Screen, at: Vec3, stroke: Stroke) {
    if let Some(p) = screen.point(at) {
        let r = 5.0;
        painter.line_segment([p + egui::vec2(-r, -r), p + egui::vec2(r, r)], stroke);
        painter.line_segment([p + egui::vec2(-r, r), p + egui::vec2(r, -r)], stroke);
    }
}

/// Draws every guide in the world: dashed lines, crosses for points.
pub fn paint_guides(painter: &egui::Painter, screen: &Screen, world: &World) {
    let stroke = Stroke::new(1.2_f32, GUIDE_COLOR.gamma_multiply(0.8));
    for (_, guide) in guides(world) {
        match guide {
            GuideShape::Line { point, direction } => {
                let (point, direction) = (vec3(point), vec3(direction));
                dashed(
                    painter,
                    screen,
                    point - direction * REACH,
                    point + direction * REACH,
                    stroke,
                );
            }
            GuideShape::Point(at) => cross(painter, screen, vec3(at), stroke),
        }
    }
}

/// Draws what the mouse can take, or the guide being placed with its
/// distance or angle, and what's being typed.
pub fn paint(painter: &egui::Painter, screen: &Screen, input: &GuideToolInput) {
    let shadow = Stroke::new(4.5_f32, Color32::from_black_alpha(140));
    let mut label = None;
    if let Some(placing) = &input.placing {
        let from = placing.grab.origin();
        if let Some((point, direction)) = placing.guide {
            let stroke = Stroke::new(2.0_f32, GUIDE_COLOR);
            if direction == Vec3::ZERO {
                dashed(
                    painter,
                    screen,
                    from,
                    point,
                    Stroke::new(1.0_f32, GUIDE_COLOR),
                );
                cross(painter, screen, point, stroke);
            } else {
                dashed(
                    painter,
                    screen,
                    point - direction * REACH,
                    point + direction * REACH,
                    stroke,
                );
            }
            let text = match placing.kind {
                GuideToolKind::Line => axcenity_editor_kit::lengths::text(f64::from(placing.shown)),
                GuideToolKind::Angle => format!("{:.1}°", placing.shown),
            };
            label = screen.point(point).map(|at| (at, text));
        }
    } else if let Some(grab) = &input.hover {
        match *grab {
            Grab::Edge { a, b, .. } => {
                if let Some(line) = screen.line(a, b) {
                    painter.line_segment(line, shadow);
                    painter.line_segment(line, Stroke::new(3.0_f32, EDGE_COLOR));
                }
            }
            Grab::Point { at, .. } => {
                if let Some(p) = screen.point(at) {
                    painter.circle_filled(p, 5.0, Color32::from_black_alpha(140));
                    painter.circle_filled(p, 3.5, EDGE_COLOR);
                }
            }
        }
    }
    if !input.typed.is_empty() {
        let at = label.as_ref().map(|(at, _)| *at).or_else(|| {
            input
                .hover
                .as_ref()
                .and_then(|grab| screen.point(grab.origin()))
        });
        label = at.map(|at| (at, format!("{} ⏎", input.typed)));
    }
    if let Some((at, text)) = label {
        let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
        let galley = painter.layout_no_wrap(text, font, crate::theme::overlay::MEASURE);
        let place = at + egui::vec2(14.0, -14.0 - galley.size().y);
        let back = egui::Rect::from_min_size(place, galley.size()).expand2(egui::vec2(6.0, 3.0));
        painter.rect_filled(back, 4, crate::theme::overlay::LABEL_BACK);
        painter.galley(place, galley, crate::theme::overlay::MEASURE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use axcenity_core::{ClassName, Value, Vector3};
    use axcenity_render::Camera;

    const SIZE: egui::Vec2 = egui::vec2(800.0, 600.0);

    /// An 8 × 1 × 8 block whose top is at Y = 1, seen from straight above,
    /// with `kind` on, driven by real mouse and key events.
    struct Scene {
        world: World,
        screen: Screen,
        input: GuideToolInput,
        kind: GuideToolKind,
        ctx: egui::Context,
        time: f64,
    }

    impl Scene {
        fn new(kind: GuideToolKind) -> Self {
            let mut world = World::new();
            let part = world.create(ClassName::Part).unwrap();
            let vector = |x, y, z| Value::Vector3(Vector3::new(x, y, z));
            world
                .set_property(part, "Position", vector(0.0, 0.5, 0.0))
                .unwrap();
            world
                .set_property(part, "Size", vector(8.0, 1.0, 8.0))
                .unwrap();
            world.set_parent(part, Some(world.workspace())).unwrap();
            let camera = Camera {
                position: Vec3::new(0.0, 20.0, 0.001),
                look_at: Vec3::ZERO,
                fov_y_degrees: 50.0,
            };
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
            Self {
                world,
                screen: Screen::new(camera, rect),
                input: GuideToolInput::default(),
                kind,
                ctx: crate::theme::test_context(),
                time: 0.0,
            }
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> Option<GuideAction> {
            self.time += 0.05;
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
            let raw = egui::RawInput {
                events,
                screen_rect: Some(rect),
                time: Some(self.time),
                ..Default::default()
            };
            let mut action = None;
            let (input, screen, world, kind) =
                (&mut self.input, &self.screen, &self.world, self.kind);
            crate::theme::run(&self.ctx, raw, |ui| {
                let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                action = input.input(ui, &response, screen, world, None, kind, (0.5, 15.0));
            });
            action
        }

        fn at(&self, x: f32, z: f32) -> egui::Pos2 {
            self.screen.point(Vec3::new(x, 1.0, z)).unwrap()
        }

        fn moved(&mut self, x: f32, z: f32) -> Option<GuideAction> {
            let at = self.at(x, z);
            self.frame(vec![egui::Event::PointerMoved(at)])
        }

        fn button(&mut self, x: f32, z: f32, pressed: bool) -> Option<GuideAction> {
            let at = self.at(x, z);
            self.frame(vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ])
        }

        fn key(&mut self, key: egui::Key) -> Option<GuideAction> {
            self.frame(vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }])
        }
    }

    #[test]
    fn dragging_in_from_a_blocks_edge_leaves_a_guide_along_it() {
        let mut scene = Scene::new(GuideToolKind::Line);
        // The block's +Z edge runs along X at Z = 4.
        scene.moved(1.0, 3.95);
        scene.moved(1.0, 3.95);
        assert!(
            matches!(scene.input.hover, Some(Grab::Edge { .. })),
            "{:?}",
            scene.input.hover
        );
        scene.button(1.0, 3.95, true);
        scene.moved(1.0, 3.0);
        scene.moved(1.0, 2.6);
        match scene.button(1.0, 2.6, false) {
            Some(GuideAction::Add { point, direction }) => {
                assert!(direction.cross(Vec3::X).length() < 1e-4, "{direction}");
                // 1.4 in, rounded to the 0.5 snap: 1.5.
                assert!(
                    (point.z - 2.5).abs() < 1e-3 && (point.y - 1.0).abs() < 1e-3,
                    "{point}"
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn an_angle_typed_after_clicking_a_corner_turns_the_guide_that_far() {
        let mut scene = Scene::new(GuideToolKind::Angle);
        // Just inside the corner, as a hand would be.
        scene.moved(3.97, 3.97);
        scene.moved(3.97, 3.97);
        assert!(
            matches!(scene.input.hover, Some(Grab::Point { .. })),
            "{:?}",
            scene.input.hover
        );
        scene.button(3.97, 3.97, true);
        assert_eq!(scene.button(3.97, 3.97, false), None);
        assert!(scene.input.typing());
        scene.moved(2.0, 2.0);
        scene.frame(vec![egui::Event::Text("30".to_owned())]);
        match scene.key(egui::Key::Enter) {
            Some(GuideAction::Add { point, direction }) => {
                assert!(
                    (point - Vec3::new(4.0, 1.0, 4.0)).length() < 1e-3,
                    "{point}"
                );
                // On the top, and 30° off the corner's edge.
                assert!(direction.y.abs() < 1e-4);
                let edges = [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z];
                let off = edges
                    .iter()
                    .map(|e| e.dot(direction).clamp(-1.0, 1.0).acos().to_degrees())
                    .fold(f32::MAX, f32::min);
                assert!((off - 30.0).abs() < 1e-2, "{off}");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(scene.key(egui::Key::Escape), Some(GuideAction::Stop));
    }

    #[test]
    fn a_guide_from_an_edge_runs_along_it_the_set_distance_across() {
        let grab = Grab::Edge {
            a: Vec3::new(0.0, 1.0, 0.0),
            b: Vec3::new(4.0, 1.0, 0.0),
            normal: Vec3::Y,
        };
        let ((point, direction), shown) = guide_from(
            GuideToolKind::Line,
            grab,
            Vec3::new(2.0, 1.0, 1.3),
            None,
            (0.5, 15.0),
        )
        .unwrap();
        assert_eq!(shown, 1.5);
        assert!((direction - Vec3::X).length() < 1e-6);
        assert!((point - Vec3::new(0.0, 1.0, 1.5)).length() < 1e-5);
        // Typed: exact, on the mouse's side.
        let ((point, _), _) = guide_from(
            GuideToolKind::Line,
            grab,
            Vec3::new(2.0, 1.0, -0.2),
            Some(0.75),
            (0.5, 15.0),
        )
        .unwrap();
        assert!((point - Vec3::new(0.0, 1.0, -0.75)).length() < 1e-5);
    }

    #[test]
    fn a_guide_from_a_corner_is_a_point_that_far_along_the_drag() {
        let grab = Grab::Point {
            at: Vec3::ZERO,
            normal: Vec3::Y,
            base: Some(Vec3::X),
        };
        let ((point, direction), shown) = guide_from(
            GuideToolKind::Line,
            grab,
            Vec3::new(0.0, 0.0, 2.2),
            None,
            (1.0, 15.0),
        )
        .unwrap();
        assert_eq!(direction, Vec3::ZERO);
        assert_eq!(shown, 2.0);
        assert!((point - Vec3::new(0.0, 0.0, 2.0)).length() < 1e-5);
    }

    #[test]
    fn an_angle_guide_turns_from_the_corners_edge_in_snapped_steps() {
        let grab = Grab::Point {
            at: Vec3::new(1.0, 0.0, 1.0),
            normal: Vec3::Y,
            base: Some(Vec3::X),
        };
        // About 40° round from +X towards -Z (a turn about +Y): 45° at
        // 15° steps.
        let to = Vec3::new(1.0, 0.0, 1.0)
            + Quat::from_axis_angle(Vec3::Y, 40f32.to_radians()) * Vec3::X * 3.0;
        let ((point, direction), shown) =
            guide_from(GuideToolKind::Angle, grab, to, None, (1.0, 15.0)).unwrap();
        assert_eq!(point, Vec3::new(1.0, 0.0, 1.0));
        assert!((shown - 45.0).abs() < 1e-4, "{shown}");
        let want = Quat::from_axis_angle(Vec3::Y, 45f32.to_radians()) * Vec3::X;
        assert!((direction - want).length() < 1e-5);
        // Typed: that angle exactly.
        let ((_, direction), _) =
            guide_from(GuideToolKind::Angle, grab, to, Some(30.0), (1.0, 15.0)).unwrap();
        let want = Quat::from_axis_angle(Vec3::Y, 30f32.to_radians()) * Vec3::X;
        assert!((direction - want).length() < 1e-5);
    }
}
