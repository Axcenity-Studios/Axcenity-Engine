//! The Offset tool and Sweep Around in the Scene View
//! (`docs/editor/sketches.md`, Offset): tools that take a flat face. The
//! face under the mouse lights up, as for the Pull tool.
//!
//! - **Offset**: drag on a face (or click it, move, and click again) and
//!   a copy of its outline follows the mouse, moved in or out by the same
//!   distance all round; type a distance and press Enter for an exact one.
//!   The app draws the copy as a flat shape on the face (`app/face_tools.rs`).
//! - **Sweep Around**: click a face and the sketch's shapes are swept
//!   round its edge.

use axcenity_core::World;
use axcenity_editor_tools::pull as pull_math;
use axcenity_mesh_edit::profile::{self, contains, signed_area};
use axcenity_procedural::sketch as sketches;
use axcenity_render::glam::{DVec2, Vec3};
use eframe::egui::{self, Color32, Stroke};

use super::pull::{self, Face};
use super::section::SectionCut;
use super::sketch::{Surface, surface_under};
use crate::screen::Screen;

const FACE_COLOR: Color32 = crate::theme::overlay::HOVER;
const GHOST_COLOR: Color32 = crate::theme::overlay::PREVIEW;
/// A press that moves less than this is a click, in points.
const CLICK_POINTS: f32 = 4.0;

/// Which face tool is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceToolKind {
    Offset,
    SweepAround,
}

/// What a face tool did this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum FaceAction {
    /// `outer` (on `surface`'s plane) moved `distance` out, or in when
    /// less than 0.
    Offset {
        surface: Surface,
        outer: Vec<DVec2>,
        distance: f64,
    },
    /// Sweep round the edge of `face`.
    SweepAround { face: Face },
    /// Escape with nothing to cancel: put the tool away.
    Stop,
}

/// An outline being offset.
#[derive(Clone, Debug, PartialEq)]
struct Offsetting {
    surface: Surface,
    outer: Vec<DVec2>,
    /// How far in or out of the outline the press was.
    start: f64,
    distance: f64,
    from: egui::Pos2,
    /// The button is held (a drag), not clicked (click, move, click).
    held: bool,
}

/// The face tools' state in the viewport.
#[derive(Clone, Debug, Default)]
pub struct FaceToolInput {
    pub hover: Option<Face>,
    offsetting: Option<Offsetting>,
    /// A distance being typed.
    pub typed: String,
}

/// A surface's plane: points on it and in the world.
fn to_plane(surface: &Surface, at: Vec3) -> DVec2 {
    let local = surface.turn.inverse() * (at - surface.origin);
    DVec2::new(local.x.into(), local.z.into())
}

fn to_world(surface: &Surface, p: DVec2) -> Vec3 {
    surface.origin + surface.turn * Vec3::new(p.x as f32, 0.01, p.y as f32)
}

/// Where `ray` meets `surface`'s plane, on it.
fn under(surface: &Surface, ray: axcenity_scene::Ray) -> Option<DVec2> {
    let up = surface.turn * Vec3::Y;
    let facing = ray.direction.dot(up);
    if facing.abs() < 1e-5 {
        return None;
    }
    let distance = (surface.origin - ray.origin).dot(up) / facing;
    (distance > 0.0).then(|| to_plane(surface, ray.at(distance)))
}

/// How far `p` is outside the outline `points` (less than 0 inside).
pub fn outside_by(points: &[DVec2], p: DVec2) -> f64 {
    let n = points.len();
    let nearest = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            let ab = b - a;
            let t = if ab.length_squared() > 0.0 {
                ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (a + ab * t).distance(p)
        })
        .fold(f64::INFINITY, f64::min);
    if contains(points, p) {
        -nearest
    } else {
        nearest
    }
}

/// The outline of `surface` to offset from `at` on it: a flat sketch's
/// smallest shape round `at`, or the face's biggest outline.
fn outline_at(world: &World, surface: &Surface, at: DVec2) -> Option<Vec<DVec2>> {
    let loops: Vec<Vec<DVec2>> = match surface.sketch {
        Some(sketch) => sketches::outlines(world, sketch)
            .into_iter()
            .map(|(_, o)| o)
            .filter(|o| o.len() >= 3 && contains(o, at))
            .collect(),
        None => surface
            .loops
            .iter()
            .map(|l| l.iter().map(|&p| to_plane(surface, p)).collect::<Vec<_>>())
            .filter(|o: &Vec<DVec2>| o.len() >= 3)
            .collect(),
    };
    let area = |o: &Vec<DVec2>| signed_area(o).abs();
    if surface.sketch.is_some() {
        loops.into_iter().min_by(|a, b| area(a).total_cmp(&area(b)))
    } else {
        loops.into_iter().max_by(|a, b| area(a).total_cmp(&area(b)))
    }
}

impl FaceToolInput {
    /// Forgets the face being offset and anything typed.
    pub fn stop(&mut self) {
        self.hover = None;
        self.offsetting = None;
        self.typed.clear();
    }

    /// Whether a distance is being typed, so Enter and Backspace are its.
    pub fn typing(&self) -> bool {
        !self.typed.is_empty() || self.offsetting.is_some()
    }

    /// What the mouse and keys do with `kind` on this frame. `step`
    /// rounds distances (the Move snap); Shift offsets freely.
    #[allow(clippy::too_many_arguments)]
    pub fn input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        cut: Option<SectionCut>,
        kind: FaceToolKind,
        step: f32,
    ) -> Option<FaceAction> {
        let (pointer, modifiers) = ui.input(|input| (input.pointer.latest_pos(), input.modifiers));
        let pointer = pointer.filter(|_| response.contains_pointer());
        let step = if modifiers.shift {
            0.0
        } else {
            f64::from(step)
        };
        if let Some(action) = self.keys(ui) {
            return Some(action);
        }
        if modifiers.alt {
            return None;
        }
        if let Some(offsetting) = &mut self.offsetting {
            if let Some(at) = pointer.and_then(|p| under(&offsetting.surface, screen.ray(p))) {
                let distance = outside_by(&offsetting.outer, at) - offsetting.start;
                offsetting.distance = if step > 0.0 {
                    (distance / step).round() * step
                } else {
                    distance
                };
            }
            let moved = pointer.is_some_and(|p| p.distance(offsetting.from) > CLICK_POINTS);
            let done = if offsetting.held {
                response.drag_stopped_by(egui::PointerButton::Primary)
            } else {
                response.clicked_by(egui::PointerButton::Primary)
            };
            if done {
                let offsetting = self.offsetting.take().expect("offsetting");
                if !moved && offsetting.held {
                    self.offsetting = Some(Offsetting {
                        held: false,
                        ..offsetting
                    });
                    return None;
                }
                if offsetting.distance.abs() > 1e-4 {
                    return Some(FaceAction::Offset {
                        surface: offsetting.surface,
                        outer: offsetting.outer,
                        distance: offsetting.distance,
                    });
                }
            }
            return None;
        }
        self.hover = pointer.and_then(|p| pull::face_under(world, screen.ray(p), cut));
        let (Some(face), Some(from)) = (self.hover.clone(), pointer) else {
            return None;
        };
        match kind {
            FaceToolKind::SweepAround => response
                .clicked_by(egui::PointerButton::Primary)
                .then_some(FaceAction::SweepAround { face }),
            FaceToolKind::Offset => {
                let held = if response.drag_started_by(egui::PointerButton::Primary) {
                    true
                } else if response.clicked_by(egui::PointerButton::Primary) {
                    false
                } else {
                    return None;
                };
                // A drag starts once the mouse has moved a little: offset
                // from where the button went down.
                let from = if held {
                    ui.input(|input| input.pointer.press_origin())
                        .unwrap_or(from)
                } else {
                    from
                };
                let ray = screen.ray(from);
                let surface = surface_under(world, ray, cut, 0.0)?;
                let at = under(&surface, ray)?;
                let outer = outline_at(world, &surface, at)?;
                self.offsetting = Some(Offsetting {
                    start: outside_by(&outer, at),
                    surface,
                    outer,
                    distance: 0.0,
                    from,
                    held,
                });
                None
            }
        }
    }

    /// The keys: a distance typed, Enter to use it (in when the mouse is
    /// inside, out when outside), Escape to forget it, cancel, or put the
    /// tool away.
    fn keys(&mut self, ui: &egui::Ui) -> Option<FaceAction> {
        if ui.ctx().egui_wants_keyboard_input() {
            return None;
        }
        let typed = &mut self.typed;
        let offsetting = self.offsetting.is_some();
        ui.input_mut(|input| {
            input.events.retain(|event| match event {
                egui::Event::Text(text) if offsetting => {
                    let starts = |c: char| c.is_ascii_digit() || matches!(c, '.' | '(');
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
            } else if self.offsetting.take().is_none() {
                return Some(FaceAction::Stop);
            }
            return None;
        }
        if !self.typed.is_empty() && pressed(egui::Key::Enter) {
            let length = pull_math::typed_distance(&self.typed).map(f64::from);
            self.typed.clear();
            let length = length?.abs();
            let offsetting = self.offsetting.take()?;
            let way = if offsetting.distance > 0.0 { 1.0 } else { -1.0 };
            return Some(FaceAction::Offset {
                surface: offsetting.surface,
                outer: offsetting.outer,
                distance: way * length,
            });
        }
        None
    }
}

/// Draws the face under the mouse, or the outline being offset where it
/// would go, with the distance, and what's being typed.
pub fn paint(painter: &egui::Painter, screen: &Screen, input: &FaceToolInput) {
    let shadow = Stroke::new(4.5_f32, Color32::from_black_alpha(140));
    let draw = |points: &[Vec3], stroke: Stroke| {
        let n = points.len();
        for i in 0..n {
            if let Some(line) = screen.line(points[i], points[(i + 1) % n]) {
                painter.line_segment(line, shadow);
                painter.line_segment(line, stroke);
            }
        }
    };
    let mut label = None;
    if let Some(offsetting) = &input.offsetting {
        let surface = &offsetting.surface;
        let lift = |o: &[DVec2]| o.iter().map(|&p| to_world(surface, p)).collect::<Vec<_>>();
        draw(&lift(&offsetting.outer), Stroke::new(1.5_f32, FACE_COLOR));
        let moved = profile::offset(&offsetting.outer, offsetting.distance);
        if !moved.is_empty() {
            let points = lift(&moved);
            draw(&points, Stroke::new(2.5_f32, GHOST_COLOR));
            label = points.first().and_then(|&p| screen.point(p)).map(|at| {
                (
                    at,
                    axcenity_editor_kit::lengths::text(offsetting.distance.abs()),
                )
            });
        }
    } else if let Some(face) = &input.hover {
        for points in &face.loops {
            draw(points, Stroke::new(2.5_f32, FACE_COLOR));
        }
    }
    if !input.typed.is_empty() {
        let at = label.as_ref().map(|(at, _)| *at).or_else(|| {
            input
                .hover
                .as_ref()
                .and_then(|face| screen.point(face.anchor))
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

    #[test]
    fn how_far_outside_an_outline_a_point_is() {
        let square = [
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 4.0),
            DVec2::new(0.0, 4.0),
        ];
        assert!((outside_by(&square, DVec2::new(1.0, 2.0)) + 1.0).abs() < 1e-12);
        assert!((outside_by(&square, DVec2::new(6.0, 2.0)) - 2.0).abs() < 1e-12);
    }

    /// An 8 × 1 × 8 block whose top is at Y = 1, seen from straight above,
    /// with the Offset tool on.
    struct Scene {
        world: World,
        screen: Screen,
        input: FaceToolInput,
        ctx: egui::Context,
        time: f64,
    }

    impl Scene {
        fn new() -> Self {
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
                input: FaceToolInput::default(),
                ctx: crate::theme::test_context(),
                time: 0.0,
            }
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> Option<FaceAction> {
            self.time += 0.05;
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
            let raw = egui::RawInput {
                events,
                screen_rect: Some(rect),
                time: Some(self.time),
                ..Default::default()
            };
            let mut action = None;
            let (input, screen, world) = (&mut self.input, &self.screen, &self.world);
            crate::theme::run(&self.ctx, raw, |ui| {
                let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                action = input.input(
                    ui,
                    &response,
                    screen,
                    world,
                    None,
                    FaceToolKind::Offset,
                    0.0,
                );
            });
            action
        }

        fn at(&self, x: f32, z: f32) -> egui::Pos2 {
            self.screen.point(Vec3::new(x, 1.0, z)).unwrap()
        }

        fn moved(&mut self, x: f32, z: f32) -> Option<FaceAction> {
            let at = self.at(x, z);
            self.frame(vec![egui::Event::PointerMoved(at)])
        }

        fn button(&mut self, x: f32, z: f32, pressed: bool) -> Option<FaceAction> {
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

        fn key(&mut self, key: egui::Key) -> Option<FaceAction> {
            self.frame(vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }])
        }
    }

    fn offset_by(action: Option<FaceAction>) -> f64 {
        match action {
            Some(FaceAction::Offset {
                outer, distance, ..
            }) => {
                assert!((signed_area(&outer).abs() - 64.0).abs() < 1e-3);
                distance
            }
            other => panic!("did {other:?}"),
        }
    }

    #[test]
    fn dragging_in_from_a_faces_edge_offsets_its_outline_in() {
        let mut scene = Scene::new();
        scene.moved(3.5, 0.0);
        scene.moved(3.5, 0.0);
        assert!(scene.input.hover.is_some(), "the top lights up");
        scene.button(3.5, 0.0, true);
        scene.moved(3.0, 0.0);
        scene.moved(2.5, 0.0);
        let distance = offset_by(scene.button(2.5, 0.0, false));
        assert!((distance + 1.0).abs() < 1e-3, "{distance}");
    }

    #[test]
    fn a_click_a_move_and_a_typed_distance_offsets_exactly() {
        let mut scene = Scene::new();
        scene.moved(3.0, 1.0);
        scene.moved(3.0, 1.0);
        scene.button(3.0, 1.0, true);
        assert_eq!(scene.button(3.0, 1.0, false), None);
        assert!(scene.input.typing(), "Enter is the tool's now");
        // Out past the edge: the typed distance goes out too.
        scene.moved(4.5, 1.0);
        scene.frame(vec![egui::Event::Text("0.75".to_owned())]);
        let distance = offset_by(scene.key(egui::Key::Enter));
        assert!((distance - 0.75).abs() < 1e-9, "{distance}");
        // Escape with nothing going puts the tool away.
        assert_eq!(scene.key(egui::Key::Escape), Some(FaceAction::Stop));
    }
}
