//! The extrude arrow: an arrow on the cap of the Extrude the Sketch panel
//! shows, to drag the solid longer or shorter in the scene
//! (`docs/editor/sketches.md`, In the editor).
//!
//! Drag the arrow (or click it, move, and click again): the cap follows
//! the mouse along its way, with the Extrude's new Distance shown by it.
//! Type a distance and press Enter for an exact pull; Escape clears what's
//! typed, then cancels. Distances snap to the sketch's Grid; Shift drags
//! freely. Letting go is one pull of the cap (`app/pull.rs`), one undo
//! step, so formulas, Symmetric and negative Distances work as they do for
//! the Pull tool.

use axcenity_core::{InstanceId, Value, World};
use axcenity_editor_tools::pull as math;
use axcenity_render::glam::Vec3;
use eframe::egui::{self, Color32, Stroke};

use super::super::pull::{self, Face};
use crate::screen::Screen;

/// The arrow's colour, and while it's under the mouse or dragged.
const ARROW_COLOR: Color32 = Color32::from_rgb(64, 156, 255);
const HOT_COLOR: Color32 = Color32::from_rgb(255, 196, 64);
/// A drag that turns the solid into a Cut.
const CUT_COLOR: Color32 = Color32::from_rgb(235, 72, 64);
const LABEL_COLOR: Color32 = crate::theme::overlay::MEASURE;
const LABEL_BACK: Color32 = crate::theme::overlay::LABEL_BACK;
/// The arrow's length on the screen, seen side on, in points.
const LENGTH: f32 = 72.0;
/// How near the mouse must be to take it, in points.
const REACH: f32 = 10.0;
/// A press that moves less than this is a click, in points.
const CLICK_POINTS: f32 = 4.0;

/// The arrow being dragged.
#[derive(Clone, Debug, PartialEq)]
struct Dragging {
    face: Face,
    /// How far the cap has been pulled, in units (in when less than 0).
    distance: f32,
    from: egui::Pos2,
    /// The button is held (a drag), not clicked and let go.
    held: bool,
}

/// The extrude arrow's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArrowInput {
    /// The cap the arrow stands on this frame.
    face: Option<Face>,
    hover: bool,
    dragging: Option<Dragging>,
    /// A distance being typed while the arrow is dragged, or (while a
    /// solid is being made, `shaping`) the depth it should have.
    pub typed: String,
    /// A solid is being made or changed (`app/shaping.rs`): the arrow
    /// shows its depth and takes a typed one.
    pub shaping: bool,
    /// Where the arrow stands when there's no Extrude: on the picked flat
    /// shape, to pull it into a solid (or push it into a cut).
    pub shape_face: Option<Face>,
}

/// The arrow's two ends on the screen, standing on `face`.
fn ends(screen: &Screen, face: &Face) -> Option<(egui::Pos2, egui::Pos2)> {
    let base = screen.point(face.anchor)?;
    // As long as LENGTH points would be across the view there, so the
    // arrow shortens as it turns toward the eye rather than vanishing.
    let across = face.normal.any_orthonormal_vector();
    let side = screen.point(face.anchor + across)?;
    let per_unit = base.distance(side).max(1e-3);
    let tip = screen.point(face.anchor + face.normal * (LENGTH / per_unit))?;
    Some((base, tip))
}

/// Whether `face` is a cap or side of Extrude `extrude`'s solid.
fn owns(face: &Face, extrude: InstanceId) -> bool {
    match face.target {
        pull::Target::Cap { extrude: e, .. } | pull::Target::Side { extrude: e, .. } => {
            e == extrude
        }
        _ => false,
    }
}

/// `face` with its anchor in the middle of its outline, so the arrow
/// stands still while the mouse moves over the face.
fn centred(face: Face) -> Face {
    let Some(outline) = face.loops.first().filter(|l| !l.is_empty()) else {
        return face;
    };
    let middle = outline.iter().copied().sum::<Vec3>() / outline.len() as f32;
    // On the face's plane through where the mouse met it.
    let anchor = middle + face.normal * (face.anchor - middle).dot(face.normal);
    Face { anchor, ..face }
}

/// How far `p` is from the segment `a`-`b`, in points.
fn distance_to(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() > 0.0 {
        ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(a + ab * t)
}

impl ArrowInput {
    /// Forgets the arrow and anything being dragged or typed.
    pub fn stop(&mut self) {
        let (shaping, shape_face) = (self.shaping, self.shape_face.take());
        *self = Self {
            shaping,
            shape_face,
            ..Self::default()
        };
    }

    /// Whether the arrow is being dragged (it takes typed distances, Enter
    /// and Escape then).
    pub fn busy(&self) -> bool {
        self.dragging.is_some()
    }

    /// The mouse and keys on the arrow of `extrude`'s far cap this frame,
    /// or (when `any_face`, with the Select tool) of whichever of its faces
    /// the mouse is over: a side moves that edge of its shape. `None` when
    /// the arrow doesn't take them (the press goes on to the sketch's other
    /// handles); else what happened, if anything: a pull of the face by a
    /// distance.
    #[allow(clippy::too_many_arguments)]
    pub fn input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        extrude: Option<InstanceId>,
        step: f32,
        any_face: bool,
    ) -> Option<Option<(Face, f32)>> {
        let (pointer, modifiers) = ui.input(|input| (input.pointer.latest_pos(), input.modifiers));
        let pointer = pointer.filter(|_| response.contains_pointer());
        if self.dragging.is_none() {
            let before = self.face.take();
            let shape_face = self.shape_face.clone();
            self.face = extrude.and_then(|id| {
                let cap = pull::far_cap(world, id);
                if !any_face {
                    return cap;
                }
                let hovered = pointer
                    .and_then(|p| pull::face_under(world, screen.ray(p), None))
                    .filter(|face| owns(face, id))
                    .map(centred);
                // Still on the arrow of the face it was on, though off
                // that face: keep it.
                let kept = before.filter(|face| {
                    owns(face, id)
                        && pointer.is_some_and(|p| {
                            ends(screen, face)
                                .is_some_and(|(base, tip)| distance_to(p, base, tip) <= REACH * 1.5)
                        })
                });
                hovered.or(kept).or(cap)
            });
            if extrude.is_none() {
                self.face = shape_face;
            }
        }
        self.hover = false;
        let Some(face) = self.face.clone() else {
            self.dragging = None;
            self.typed.clear();
            return None;
        };
        let step = if modifiers.shift { 0.0 } else { step };
        if self.dragging.is_some() {
            if let Some(done) = self.keys(ui) {
                return Some(done);
            }
            let dragging = self.dragging.as_mut().expect("dragging");
            if let Some(pointer) = pointer {
                let ray = screen.ray(pointer);
                dragging.distance = math::along(
                    dragging.face.anchor,
                    dragging.face.normal,
                    ray.origin,
                    ray.direction,
                )
                .map_or(dragging.distance, |d| math::stepped(d, step));
            }
            let moved = pointer.is_some_and(|p| p.distance(dragging.from) > CLICK_POINTS);
            let done = if dragging.held {
                response.drag_stopped_by(egui::PointerButton::Primary)
            } else {
                response.clicked_by(egui::PointerButton::Primary)
            };
            if done {
                let dragging = self.dragging.take().expect("dragging");
                if !moved && dragging.held {
                    // Pressed and let go in place: follow the mouse until
                    // the next click.
                    self.dragging = Some(Dragging {
                        held: false,
                        ..dragging
                    });
                    return Some(None);
                }
                self.typed.clear();
                return Some(
                    (dragging.distance != 0.0).then_some((dragging.face, dragging.distance)),
                );
            }
            return Some(None);
        }
        // While a solid is being made, a depth typed (no drag needed) sets
        // how deep it goes.
        if self.shaping
            && let pull::Target::Cap { extrude, .. } = face.target
            && let Some(done) = self.typed_depth(ui, world, extrude, &face)
        {
            return Some(done);
        }
        if modifiers.alt {
            return None;
        }
        let (base, tip) = ends(screen, &face)?;
        // A drag starts a few points after the press: take the arrow where
        // the button went down.
        let press = ui.input(|input| input.pointer.press_origin());
        let near =
            |p: egui::Pos2| distance_to(p, base, tip) <= REACH || p.distance(tip) <= REACH * 1.5;
        self.hover = pointer.is_some_and(near);
        let held =
            if response.drag_started_by(egui::PointerButton::Primary) && press.is_some_and(near) {
                true
            } else if response.clicked_by(egui::PointerButton::Primary) && self.hover {
                false
            } else {
                // Keep the press from reaching what's behind the arrow.
                let down = ui.input(|input| input.pointer.primary_down());
                return (down && press.is_some_and(near)).then_some(None);
            };
        self.dragging = Some(Dragging {
            face,
            distance: 0.0,
            from: press.or(pointer).unwrap_or(base),
            held,
        });
        Some(None)
    }

    /// A depth typed for Extrude `extrude` with the arrow on `face`, not
    /// dragged: Enter pulls the cap so its Distance is that long (that
    /// deep, for a cut), Escape clears it. `None` when nothing is typed.
    fn typed_depth(
        &mut self,
        ui: &egui::Ui,
        world: &World,
        extrude: InstanceId,
        face: &Face,
    ) -> Option<Option<(Face, f32)>> {
        if ui.ctx().egui_wants_keyboard_input() {
            return None;
        }
        pull::take_typed(ui, &mut self.typed);
        if self.typed.is_empty() {
            return None;
        }
        let pressed = |key| ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
        if pressed(egui::Key::Escape) {
            self.typed.clear();
            return Some(None);
        }
        if !pressed(egui::Key::Enter) {
            return Some(None);
        }
        let wanted = math::typed_distance(&self.typed).map(f64::from);
        self.typed.clear();
        // The Distance is a straight line in how far the cap is pulled.
        let now = distance_after(world, extrude, 0.0)?;
        let per = distance_after(world, extrude, 1.0)? - now;
        // Typed as a length: a downward (or cut) Extrude stays downward.
        let wanted = wanted?.abs() * if now < 0.0 { -1.0 } else { 1.0 };
        if per.abs() < 1e-9 {
            return Some(None);
        }
        let by = ((wanted - now) / per) as f32;
        Some((by.abs() > 1e-6).then(|| (face.clone(), by)))
    }

    /// A distance typed while dragging: Enter pulls that far, Escape
    /// clears it, then cancels.
    fn keys(&mut self, ui: &egui::Ui) -> Option<Option<(Face, f32)>> {
        if ui.ctx().egui_wants_keyboard_input() {
            return None;
        }
        pull::take_typed(ui, &mut self.typed);
        let pressed = |key| ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
        if pressed(egui::Key::Escape) {
            if self.typed.is_empty() {
                self.dragging = None;
            }
            self.typed.clear();
            return Some(None);
        }
        if !self.typed.is_empty() && pressed(egui::Key::Enter) {
            let distance = math::typed_distance(&self.typed);
            self.typed.clear();
            let dragging = self.dragging.take()?;
            return Some(distance.map(|d| (dragging.face, d)));
        }
        None
    }
}

/// The Distance `extrude` would have with its far cap pulled `by`.
fn distance_after(world: &World, extrude: InstanceId, by: f32) -> Option<f64> {
    let instance = world.get(extrude)?;
    let number = |name, default| {
        instance
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(default)
    };
    let symmetric = matches!(instance.property("Direction"),
        Some(Value::EnumItem(item)) if item.item == "Symmetric");
    let length = number("Distance", 4.0);
    let sign = if symmetric || length >= 0.0 {
        1.0
    } else {
        -1.0
    };
    math::pulled_cap(
        symmetric,
        (length, number("StartOffset", 0.0)),
        true,
        f64::from(by) * sign,
    )
    .map(|(distance, _)| distance)
}

/// From a Cut's far cap back up to where it starts, in the world.
fn cut_depth(world: &World, extrude: InstanceId) -> Vec3 {
    let Some(instance) = world.get(extrude) else {
        return Vec3::ZERO;
    };
    let number = |name, default| {
        instance
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(default)
    };
    let symmetric = matches!(instance.property("Direction"),
        Some(Value::EnumItem(item)) if item.item == "Symmetric");
    let distance = number("Distance", 4.0);
    let (low, high) = math::cap_heights(symmetric, distance, number("StartOffset", 0.0));
    let up = symmetric || distance >= 0.0;
    let (far, near) = if up {
        (low.max(high), low.min(high))
    } else {
        (low.min(high), low.max(high))
    };
    let Some(sketch) = axcenity_procedural::sketch::sketch_of(world, extrude) else {
        return Vec3::ZERO;
    };
    let (_, turn) = axcenity_procedural::sketch::frame(world, sketch);
    turn * Vec3::Y * (far - near) as f32
}

/// Draws the arrow (lit under the mouse), and while it's dragged the cap
/// where it would go with the new Distance by it.
pub fn paint(painter: &egui::Painter, screen: &Screen, world: &World, input: &ArrowInput) {
    let (face, offset, hot) = match &input.dragging {
        Some(dragging) => (
            &dragging.face,
            dragging.face.normal * dragging.distance,
            true,
        ),
        None => match &input.face {
            Some(face) => (face, Vec3::ZERO, input.hover),
            None => return,
        },
    };
    // Pushed through the sketch into a solid: it becomes a Cut, shown red.
    let after = input
        .dragging
        .as_ref()
        .and_then(|dragging| match dragging.face.target {
            pull::Target::Cap { extrude, .. } => {
                let length = distance_after(world, extrude, dragging.distance)?;
                Some((length, pull::turns_into_cut(world, extrude, length)))
            }
            _ => None,
        });
    // A Cut's arrow is red too, and so is a flat shape pushed into the
    // part it's drawn on.
    let cut_extrude = match face.target {
        pull::Target::Cap { extrude, .. } => world
            .get(extrude)
            .is_some_and(axcenity_procedural::sketch::is_cut)
            .then_some(extrude),
        _ => None,
    };
    let pushed_in = input.dragging.as_ref().is_some_and(|dragging| {
        matches!(
            dragging.face.target,
            pull::Target::Shape { host: Some(_), .. }
        ) && dragging.distance < 0.0
    });
    let cutting = after.is_some_and(|(_, cuts)| cuts) || cut_extrude.is_some() || pushed_in;
    let drag_color = if cutting { CUT_COLOR } else { HOT_COLOR };
    // How deep the cut goes: its outline at the sketch and at the bottom,
    // joined at the corners, over whatever hides the hole.
    if let Some(extrude) = cut_extrude {
        let rim = Stroke::new(1.5_f32, CUT_COLOR);
        let depth = cut_depth(world, extrude) + offset;
        for points in &face.loops {
            let count = points.len();
            for i in 0..count {
                let (a, b) = (points[i] + offset, points[(i + 1) % count] + offset);
                for (a, b) in [(a, b), (a - depth, b - depth)] {
                    if let Some(line) = screen.line(a, b) {
                        painter.line_segment(line, rim);
                    }
                }
                // Corners only, not every point of a curve.
                if (count <= 8 || i % (count / 8).max(1) == 0)
                    && let Some(line) = screen.line(a, a - depth)
                {
                    painter.line_segment(line, rim);
                }
            }
        }
    }
    let shadow = Stroke::new(5.0_f32, Color32::from_black_alpha(140));
    if input.dragging.is_some() {
        for points in &face.loops {
            let count = points.len();
            for i in 0..count {
                let (a, b) = (points[i] + offset, points[(i + 1) % count] + offset);
                if let Some(line) = screen.line(a, b) {
                    painter.line_segment(line, Stroke::new(2.0_f32, drag_color));
                }
            }
        }
    }
    let moved = Face {
        anchor: face.anchor + offset,
        ..face.clone()
    };
    let Some((base, tip)) = ends(screen, &moved) else {
        return;
    };
    let color = match (hot, cutting) {
        (_, true) => CUT_COLOR,
        (true, false) => HOT_COLOR,
        (false, false) => ARROW_COLOR,
    };
    let way = (tip - base).normalized();
    // The head: a triangle at the tip, or a ring when the arrow points at
    // the eye.
    if (tip - base).length() > 18.0 {
        let neck = tip - way * 14.0;
        let side = egui::vec2(-way.y, way.x) * 7.0;
        painter.line_segment([base, neck], shadow);
        painter.line_segment([base, neck], Stroke::new(3.0_f32, color));
        let head = vec![tip, neck + side, neck - side];
        painter.add(egui::Shape::convex_polygon(
            head,
            color,
            Stroke::new(1.0_f32, Color32::from_black_alpha(160)),
        ));
    } else {
        painter.circle_stroke(tip, 9.0, shadow);
        painter.circle_stroke(tip, 9.0, Stroke::new(3.0_f32, color));
    }
    painter.circle_filled(base, 4.0, color);
    // A side the arrow stands on, lit.
    if input.dragging.is_none() && matches!(face.target, pull::Target::Side { .. }) {
        for points in &face.loops {
            let count = points.len();
            for i in 0..count {
                if let Some(line) = screen.line(points[i], points[(i + 1) % count]) {
                    painter.line_segment(line, Stroke::new(2.0_f32, ARROW_COLOR));
                }
            }
        }
    }
    let side_moved = input.dragging.as_ref().and_then(|dragging| {
        matches!(dragging.face.target, pull::Target::Side { .. }).then(|| {
            let text = axcenity_editor_kit::lengths::text(f64::from(dragging.distance.abs()));
            if dragging.distance < 0.0 {
                format!("−{text}")
            } else {
                format!("+{text}")
            }
        })
    });
    let shape_pull = input.dragging.as_ref().and_then(|dragging| {
        matches!(dragging.face.target, pull::Target::Shape { .. }).then(|| {
            let text = axcenity_editor_kit::lengths::text(f64::from(dragging.distance.abs()));
            if pushed_in {
                format!("Cut {text}")
            } else {
                text
            }
        })
    });
    // While a solid is being made its depth stays by the arrow, and so
    // does a Cut's, whose hole may hide it.
    let resting = match face.target {
        pull::Target::Cap { extrude, .. } if input.shaping || cut_extrude.is_some() => {
            distance_after(world, extrude, 0.0).map(|length| {
                let text = axcenity_editor_kit::lengths::text(length.abs());
                if cut_extrude.is_some() {
                    format!("Cut {text}")
                } else {
                    text
                }
            })
        }
        _ => None,
    };
    let text = match &input.dragging {
        _ if !input.typed.is_empty() => Some(format!("{} ⏎", input.typed)),
        Some(_) if side_moved.is_some() => side_moved,
        Some(_) if shape_pull.is_some() => shape_pull,
        Some(_) => after.map(|(length, cuts)| {
            let text = axcenity_editor_kit::lengths::text(length.abs());
            if cuts || cut_extrude.is_some() {
                format!("Cut {text}")
            } else {
                text
            }
        }),
        None => resting,
    };
    if let Some(text) = text {
        let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
        let galley = painter.layout_no_wrap(text, font, LABEL_COLOR);
        let place = tip + egui::vec2(12.0, -galley.size().y / 2.0);
        let back = egui::Rect::from_min_size(place, galley.size()).expand2(egui::vec2(6.0, 3.0));
        painter.rect_filled(back, 4, LABEL_BACK);
        painter.galley(place, galley, LABEL_COLOR);
    }
}

#[cfg(test)]
mod tests {
    use axcenity_core::{ClassName, World};
    use axcenity_render::Camera;

    use super::*;
    use crate::viewport::sketch::{SketchAction, SketchInput};

    const SIZE: egui::Vec2 = egui::vec2(800.0, 600.0);

    /// A sketch on the ground with the default rectangle (8 × 4) and
    /// Extrude (Distance 4), seen from the side at the height of its top.
    struct Scene {
        world: World,
        sketch: InstanceId,
        extrude: InstanceId,
        screen: Screen,
        input: SketchInput,
        ctx: egui::Context,
        time: f64,
    }

    impl Scene {
        fn new() -> Self {
            let mut world = World::new();
            let workspace = world.workspace();
            let sketch = world.create(ClassName::Sketch).unwrap();
            world.set_parent(sketch, Some(workspace)).unwrap();
            let profile = world.create(ClassName::SketchProfile).unwrap();
            world.set_parent(profile, Some(sketch)).unwrap();
            let extrude = world.create(ClassName::Extrude).unwrap();
            world.set_parent(extrude, Some(sketch)).unwrap();
            let camera = Camera {
                position: Vec3::new(0.0, 4.0, -30.0),
                look_at: Vec3::new(0.0, 4.0, 0.0),
                fov_y_degrees: 50.0,
            };
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
            Self {
                world,
                sketch,
                extrude,
                screen: Screen::new(camera, rect),
                input: SketchInput::default(),
                ctx: crate::theme::test_context(),
                time: 0.0,
            }
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> (Option<SketchAction>, bool) {
            self.time += 0.05;
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
            let raw = egui::RawInput {
                events,
                screen_rect: Some(rect),
                time: Some(self.time),
                ..Default::default()
            };
            let mut out = (None, false);
            self.input.extrude = Some(self.extrude);
            let (input, screen, world, sketch) =
                (&mut self.input, &self.screen, &self.world, self.sketch);
            crate::theme::run(&self.ctx, raw, |ui| {
                let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                out = input.input(ui, &response, screen, world, Some(sketch), None);
            });
            out
        }

        /// Where (0, y, 0), on the arrow's line, is on the screen.
        fn at(&self, y: f32) -> egui::Pos2 {
            self.screen.point(Vec3::new(0.0, y, 0.0)).unwrap()
        }

        fn moved(&mut self, y: f32) -> (Option<SketchAction>, bool) {
            let at = self.at(y);
            self.frame(vec![egui::Event::PointerMoved(at)])
        }

        fn button(&mut self, y: f32, pressed: bool) -> (Option<SketchAction>, bool) {
            let at = self.at(y);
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

        fn key(&mut self, key: egui::Key) -> (Option<SketchAction>, bool) {
            self.frame(vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }])
        }
    }

    fn pulled(action: Option<SketchAction>, extrude: InstanceId) -> f32 {
        match action {
            Some(SketchAction::PullCap { face, distance }) => {
                assert!(
                    matches!(face.target, pull::Target::Cap { extrude: e, end: true } if e == extrude)
                );
                assert!((face.normal - Vec3::Y).length() < 1e-4, "{}", face.normal);
                assert!((face.anchor - Vec3::new(0.0, 4.0, 0.0)).length() < 1e-4);
                distance
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn dragging_the_arrow_up_pulls_the_top_that_far_on_the_grid() {
        let mut scene = Scene::new();
        scene.moved(4.3);
        scene.moved(4.3);
        assert!(
            scene.input.arrow.hover,
            "the arrow lights up under the mouse"
        );
        assert!(scene.button(4.3, true).1, "the press is the arrow's");
        scene.moved(5.0);
        scene.moved(5.6);
        assert!(scene.input.arrow_busy());
        // 1.6 above the top, rounded to the 0.5 grid.
        let (action, taken) = scene.button(5.6, false);
        assert!(taken);
        assert_eq!(pulled(action, scene.extrude), 1.5);
        assert!(!scene.input.arrow_busy());
    }

    #[test]
    fn a_distance_typed_while_dragging_pulls_exactly_that_far() {
        let mut scene = Scene::new();
        scene.moved(4.3);
        scene.moved(4.3);
        scene.button(4.3, true);
        scene.moved(5.0);
        scene.moved(5.2);
        scene.frame(vec![egui::Event::Text("-1.25".to_owned())]);
        assert!(scene.input.typing());
        let (action, _) = scene.key(egui::Key::Enter);
        assert_eq!(pulled(action, scene.extrude), -1.25);
    }

    #[test]
    fn escape_cancels_and_a_press_away_from_the_arrow_goes_on_to_the_sketch() {
        let mut scene = Scene::new();
        scene.moved(4.3);
        scene.moved(4.3);
        scene.button(4.3, true);
        scene.moved(5.5);
        scene.moved(6.0);
        assert_eq!(scene.key(egui::Key::Escape), (None, true));
        assert!(!scene.input.arrow_busy());
        // Far from the arrow, the arrow doesn't take the press.
        let away = scene.screen.point(Vec3::new(3.5, 1.0, 0.0)).unwrap();
        scene.frame(vec![egui::Event::PointerMoved(away)]);
        scene.frame(vec![egui::Event::PointerMoved(away)]);
        assert!(!scene.input.arrow.hover);
    }

    #[test]
    fn a_negative_extrude_has_its_arrow_on_its_lower_cap_pointing_down() {
        let mut scene = Scene::new();
        scene
            .world
            .set_property(scene.extrude, "Distance", Value::Number(-3.0))
            .unwrap();
        let face = pull::far_cap(&scene.world, scene.extrude).unwrap();
        assert!((face.normal + Vec3::Y).length() < 1e-4);
        assert!((face.anchor.y + 3.0).abs() < 1e-4);
        assert_eq!(distance_after(&scene.world, scene.extrude, 1.0), Some(-4.0));
        // A Cut keeps its arrow on the same cap, pointing into the part.
        scene
            .world
            .set_property(
                scene.extrude,
                "Operation",
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "ExtrudeOperation".into(),
                    item: "Cut".into(),
                }),
            )
            .unwrap();
        let cut = pull::far_cap(&scene.world, scene.extrude).expect("a cut has an arrow");
        assert!(cut.normal.y < -0.9, "{:?}", cut.normal);
    }

    #[test]
    fn with_select_the_arrow_moves_to_the_side_under_the_mouse_and_back_to_the_top() {
        let mut scene = Scene::new();
        // Over the front of the solid (it faces the camera, -Z).
        scene.moved(2.0);
        scene.moved(2.0);
        let face = scene.input.arrow.face.clone().expect("an arrow");
        assert!(
            matches!(face.target, pull::Target::Side { .. }),
            "{:?}",
            face.target
        );
        assert!(face.normal.dot(-Vec3::Z) > 0.99);
        // Its arrow stands in the middle of that side.
        assert!((face.anchor.y - 2.0).abs() < 1e-3 && face.anchor.x.abs() < 1e-3);
        // Above the solid, off every face: back on the top.
        scene.moved(9.0);
        let face = scene.input.arrow.face.clone().expect("an arrow");
        assert!(matches!(face.target, pull::Target::Cap { .. }));
        // A drawing tool keeps it on the top.
        scene.input.tool = crate::viewport::sketch::SketchTool::Rectangle;
        scene.moved(2.0);
        let face = scene.input.arrow.face.clone().expect("an arrow");
        assert!(matches!(face.target, pull::Target::Cap { .. }));
    }
}
