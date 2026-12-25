//! Handles on the selected light, as Unreal has them: dots on its reach
//! gizmo (`overlays::paint_light_reach`) that drag its `Range`, a
//! SpotLight's cone (`Angle`) and inner cone (`ConeSoftness`), a
//! RectLight's `Width` and `Height`, and a bulb's `SourceRadius`. Each
//! slides along a line, from where it was grabbed (so it never jumps), and
//! shows its number beside it while it's hovered or dragged. A drag is one
//! undo step, made by the app from the [`LightEdit`]s.
//!
//! The light's place, turn and the rest come from `scene::light_markers`;
//! the numbers from the light itself.

use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_render::glam::Vec3;
use axcenity_scene::{LightMarker, MarkerKind, Ray};
use eframe::egui;

use super::Viewport;
use super::overlays::light_color;
use crate::screen::Screen;

/// How far from a dot a press still takes it, in points.
const GRAB: f32 = 8.0;
/// The dot's radius, in points (bigger while hovered or dragged).
const DOT: f32 = 5.0;
/// How far from the light a bulb's size handle sits at the least, in
/// points, so a bulb of size 0 can still be grabbed off the light's icon.
const RADIUS_MIN_POINTS: f32 = 22.0;
/// How far round a handle's number the mouse can stray and keep it, in
/// points, so it can go from the handle up to the number.
const LABEL_SLACK: f32 = 8.0;
/// The widest a spot's cone goes, in degrees, as the renderer takes it.
const MAX_ANGLE: f64 = 179.0;

/// A light's setting a handle changed: `ended` once the button is let go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightEdit {
    pub id: InstanceId,
    pub property: &'static str,
    pub value: f64,
    pub ended: bool,
}

/// What a handle sets, and how its dot's distance along its line turns
/// into the setting.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Measure {
    /// `Range`, the distance itself.
    Range,
    /// `SourceRadius`, the distance itself (never less than 0).
    Radius,
    /// `Width` or `Height`: twice the distance, from the middle to an edge.
    Side(&'static str),
    /// `Angle`: the cone's whole width for a rim `along` units out.
    Angle { along: f32 },
    /// `ConeSoftness`: where the inner cone's rim is, `along` units out,
    /// for a cone of `half` radians each side.
    Inner { along: f32, half: f32 },
}

impl Measure {
    fn property(self) -> &'static str {
        match self {
            Measure::Range => "Range",
            Measure::Radius => "SourceRadius",
            Measure::Side(name) => name,
            Measure::Angle { .. } => "Angle",
            Measure::Inner { .. } => "ConeSoftness",
        }
    }

    /// The setting for a dot `distance` along its line.
    fn value(self, distance: f32) -> f64 {
        let distance = f64::from(distance.max(0.0));
        match self {
            Measure::Range | Measure::Radius => distance,
            Measure::Side(_) => distance * 2.0,
            Measure::Angle { along } => (2.0 * distance.atan2(f64::from(along).max(1e-4)))
                .to_degrees()
                .clamp(1.0, MAX_ANGLE),
            Measure::Inner { along, half } => {
                let inner = distance.atan2(f64::from(along).max(1e-4));
                (1.0 - inner / f64::from(half).max(1e-4)).clamp(0.0, 1.0)
            }
        }
    }

    /// How the setting reads beside the dot.
    fn text(self, value: f64) -> String {
        let length = |value: f64| axcenity_editor_kit::lengths::text(value);
        match self {
            Measure::Range => format!("Reach {}", length(value)),
            Measure::Radius => format!("Bulb size {}", length(value)),
            Measure::Side("Width") => format!("Width {}", length(value)),
            Measure::Side(_) => format!("Height {}", length(value)),
            Measure::Angle { .. } => format!("Cone {:.0}°", value),
            Measure::Inner { half, .. } => format!(
                "Inner cone {:.0}° · softness {:.2}",
                (f64::from(half) * (1.0 - value) * 2.0).to_degrees(),
                value
            ),
        }
    }
}

impl Measure {
    /// The handle's look, by the shared rules for every tool and the
    /// building tools plan: a square sets a size (a rect's sides, the
    /// bulb), a round dot is a point to drag (on the reach's ring, on a
    /// cone's rim), and an arrow is kept for a spot or rect light's reach
    /// out along its beam, which pushes or pulls it.
    fn shape(self, kind: MarkerKind) -> Shape {
        match self {
            Measure::Range if kind == MarkerKind::Point => Shape::Dot,
            Measure::Range => Shape::Arrow,
            Measure::Radius | Measure::Side(_) => Shape::Square,
            Measure::Angle { .. } | Measure::Inner { .. } => Shape::Dot,
        }
    }

    /// What a click on the number puts in the box to type over: the
    /// number as it reads (a length in the unit chosen for lengths, an
    /// inner cone by its angle).
    fn typing_text(self, value: f64) -> String {
        let degrees = |value: f64| {
            format!(
                "{}°",
                axcenity_editor_kit::numeric::trimmed(format!("{value:.1}"))
            )
        };
        match self {
            Measure::Range | Measure::Radius | Measure::Side(_) => {
                axcenity_editor_kit::lengths::text(value)
            }
            Measure::Angle { .. } => degrees(value),
            Measure::Inner { half, .. } => {
                degrees((f64::from(half) * (1.0 - value) * 2.0).to_degrees())
            }
        }
    }

    /// The setting `text` asks for, typed over the number of a setting
    /// that is `current` now: a value, or typed math (`+=2`, `*2`), a
    /// length in any unit. None when it isn't a number.
    fn typed(self, text: &str, current: f64) -> Option<f64> {
        use axcenity_editor_kit::number_math;
        let value = match self {
            Measure::Range | Measure::Radius | Measure::Side(_) => {
                number_math::parse_length(text, axcenity_editor_kit::lengths::shown())?
                    .apply(current)
                    .max(0.0)
            }
            Measure::Angle { .. } => number_math::parse(text)?
                .apply(current)
                .clamp(1.0, MAX_ANGLE),
            Measure::Inner { half, .. } => {
                let half = f64::from(half).max(1e-4);
                let inner = (half * (1.0 - current) * 2.0).to_degrees();
                let inner = number_math::parse(text)?.apply(inner);
                (1.0 - inner.to_radians() / 2.0 / half).clamp(0.0, 1.0)
            }
        };
        value.is_finite().then_some(value)
    }
}

/// How a handle is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Arrow,
    Square,
    Dot,
}

/// A handle's number being typed over, after a click on it.
#[derive(Clone, Debug)]
pub(super) struct LightTyping {
    handle: LightHandle,
    text: String,
    /// Where its number was, so the box opens over it.
    at: egui::Pos2,
    /// Whether the box has had the keyboard yet.
    focused: bool,
}

/// One dot on a light's gizmo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LightHandle {
    id: InstanceId,
    measure: Measure,
    /// Where its line starts (distance 0) and which way it runs, one unit long.
    origin: Vec3,
    axis: Vec3,
    /// How far along its line the dot is now.
    distance: f32,
}

impl LightHandle {
    fn at(&self) -> Vec3 {
        self.origin + self.axis * self.distance
    }
}

/// A handle being dragged.
#[derive(Clone, Copy, Debug)]
pub(super) struct LightHandleDrag {
    handle: LightHandle,
    /// Where along its line the press was, so it doesn't jump there.
    grab: f32,
    /// The setting now.
    value: f64,
}

fn number(world: &World, id: InstanceId, name: &str) -> f32 {
    world
        .get(id)
        .and_then(|light| light.property(name))
        .and_then(Value::as_number)
        .unwrap_or(0.0) as f32
}

/// The handles for `marker`, a light, seen by a camera looking along
/// `forward`. A point light's reach and bulb dots sit to the right of it
/// and above it on screen; a spot's reach at the tip of its beam, its cone
/// and inner cone on their rims, to the side; a rect's reach out of its
/// front, its width and height on its edges.
pub(super) fn handles_for(
    world: &World,
    marker: &LightMarker,
    forward: Vec3,
    studs_per_point: f32,
) -> Vec<LightHandle> {
    let id = marker.id;
    let Some(class) = world.get(id).map(|light| light.class()) else {
        return Vec::new();
    };
    // The camera's right and up, square to its view.
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(forward).normalize_or(Vec3::Y);
    let at = marker.position;
    let range = marker.range.max(0.0);
    let mut handles = Vec::new();
    let mut add = |measure: Measure, origin: Vec3, axis: Vec3, distance: f32| {
        handles.push(LightHandle {
            id,
            measure,
            origin,
            axis: axis.normalize_or(Vec3::X),
            distance,
        });
    };
    match (marker.kind, marker.cone, marker.rect) {
        (MarkerKind::Spot, Some((direction, angle)), _) => {
            add(Measure::Range, at, direction, range);
            let half = (angle.clamp(1.0, MAX_ANGLE as f32) * 0.5).to_radians();
            // Out to the cone's far rim, as the gizmo draws it.
            let along = (range * half.cos()).max(0.5);
            let center = at + direction * along;
            // The side of the beam toward the camera's right, or its up when
            // the beam points that way.
            let side = {
                let flat = right - direction * right.dot(direction);
                if flat.length() > 0.2 {
                    flat
                } else {
                    up - direction * up.dot(direction)
                }
            };
            add(Measure::Angle { along }, center, side, along * half.tan());
            let softness = number(world, id, "ConeSoftness").clamp(0.0, 1.0);
            let inner = half * (1.0 - softness);
            add(
                Measure::Inner { along, half },
                center,
                -side,
                along * inner.tan(),
            );
        }
        (MarkerKind::Rect, _, Some((facing, across, width, height))) => {
            add(Measure::Range, at, facing, range);
            let upward = facing.cross(across);
            add(Measure::Side("Width"), at, across, width.max(0.0) * 0.5);
            add(Measure::Side("Height"), at, upward, height.max(0.0) * 0.5);
        }
        (MarkerKind::Point, ..) => add(Measure::Range, at, right, range),
        _ => {}
    }
    // A bulb's size: Point and Spot lights have one.
    if matches!(class, ClassName::PointLight | ClassName::SpotLight) {
        let radius = number(world, id, "SourceRadius").max(0.0);
        let least = studs_per_point * RADIUS_MIN_POINTS;
        // Its dot never sits under the icon: off by `least` at the least,
        // and the setting counts from there.
        handles.push(LightHandle {
            id,
            measure: Measure::Radius,
            origin: at + up * least,
            axis: up,
            distance: radius,
        });
    }
    handles
}

/// Where along `handle`'s line `ray` passes closest, as a distance from
/// its origin. `None` when they're parallel.
fn along_line(handle: &LightHandle, ray: Ray) -> Option<f32> {
    let across = handle.axis.dot(ray.direction);
    let denominator = 1.0 - across * across;
    if denominator.abs() < 1e-5 {
        return None;
    }
    let w = handle.origin - ray.origin;
    Some((across * ray.direction.dot(w) - handle.axis.dot(w)) / denominator)
}

impl LightHandleDrag {
    /// The setting for `ray`, the dot moved along its line as far as the
    /// mouse has from where it was grabbed, and `None` if its line is
    /// edge on.
    fn update(&mut self, ray: Ray) -> Option<f64> {
        let now = along_line(&self.handle, ray)?;
        let distance = (self.handle.distance + now - self.grab).max(0.0);
        self.value = self.handle.measure.value(distance);
        Some(self.value)
    }
}

/// The handle under `pointer`, the nearest.
fn handle_under(
    screen: &Screen,
    handles: &[LightHandle],
    pointer: egui::Pos2,
) -> Option<LightHandle> {
    handles
        .iter()
        .filter_map(|handle| {
            let distance = screen.point(handle.at())?.distance(pointer);
            (distance <= GRAB).then_some((distance, *handle))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, handle)| handle)
}

/// The selected lights' handles: those of each light in `markers` that's
/// selected, or the one light in a selected part.
pub(super) fn selected_handles(
    world: &World,
    markers: &[LightMarker],
    selection: &[InstanceId],
    forward: Vec3,
    screen: &Screen,
) -> Vec<LightHandle> {
    let lights: Vec<&LightMarker> = markers
        .iter()
        .filter(|marker| {
            matches!(
                marker.kind,
                MarkerKind::Point | MarkerKind::Spot | MarkerKind::Rect
            )
        })
        .collect();
    let mut chosen: Vec<&LightMarker> = lights
        .iter()
        .copied()
        .filter(|marker| selection.contains(&marker.id))
        .collect();
    if chosen.is_empty() {
        // A selected lamp part with one light in it.
        for &part in selection {
            let mut inside = lights.iter().filter(|marker| marker.part == Some(part));
            if let (Some(only), None) = (inside.next(), inside.next()) {
                chosen.push(only);
            }
        }
    }
    chosen
        .into_iter()
        .take(4)
        .flat_map(|marker| {
            handles_for(
                world,
                marker,
                forward,
                screen.studs_per_point(marker.position),
            )
        })
        .collect()
}

impl Viewport {
    /// The selected light's handles take a press on a dot and follow the
    /// mouse until it's let go. Returns the change, and whether the left
    /// button is theirs this frame (so it neither selects nor drags).
    /// Alt+left-drag still orbits.
    pub(super) fn light_handle_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        handles: &[LightHandle],
    ) -> (Option<LightEdit>, bool) {
        let (pressed, down, pointer, alt) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.modifiers.alt,
            )
        });
        self.light_handle_hover = None;
        if let Some(drag) = self.light_handle_drag.as_mut() {
            let still_there = handles.iter().any(|handle| {
                handle.id == drag.handle.id
                    && handle.measure.property() == drag.handle.measure.property()
            });
            if !still_there {
                self.light_handle_drag = None;
                return (None, down);
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let edit = |drag: &LightHandleDrag, ended| LightEdit {
                id: drag.handle.id,
                property: drag.handle.measure.property(),
                value: drag.value,
                ended,
            };
            if !down {
                let ended = edit(drag, true);
                self.light_handle_drag = None;
                return (Some(ended), true);
            }
            let before = drag.value;
            let changed = pointer
                .and_then(|pointer| drag.update(screen.ray(pointer)))
                .filter(|value| *value != before);
            return (changed.map(|_| edit(drag, false)), true);
        }
        let Some(pointer) = pointer.filter(|_| response.contains_pointer()) else {
            return (None, false);
        };
        // The number beside a hovered handle stays while the mouse is on
        // it, and a click on it opens it for typing.
        let label = self
            .light_handle_label
            .filter(|(_, label)| label.expand(LABEL_SLACK).contains(pointer))
            .and_then(|(shown, _)| {
                handles.iter().copied().find(|handle| {
                    handle.id == shown.id && handle.measure.property() == shown.measure.property()
                })
            });
        if let Some(handle) = label {
            self.light_handle_hover = Some(handle);
            if pressed && !alt {
                self.start_typing(handle);
                return (None, true);
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
            return (None, false);
        }
        let Some(handle) = handle_under(screen, handles, pointer) else {
            return (None, false);
        };
        self.light_handle_hover = Some(handle);
        if !pressed || alt {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            return (None, false);
        }
        let grab = along_line(&handle, screen.ray(pointer)).unwrap_or(handle.distance);
        self.light_handle_drag = Some(LightHandleDrag {
            handle,
            grab,
            value: handle.measure.value(handle.distance),
        });
        (None, true)
    }
}

impl Viewport {
    fn start_typing(&mut self, handle: LightHandle) {
        let at = self
            .light_handle_label
            .map_or(egui::Pos2::ZERO, |(_, label)| label.left_top());
        self.light_handle_typing = Some(LightTyping {
            handle,
            text: handle
                .measure
                .typing_text(handle.measure.value(handle.distance)),
            at,
            focused: false,
        });
    }

    /// The box a clicked handle number is typed in, over where it was:
    /// Enter sets it (one undo step), Escape or a click elsewhere leaves
    /// it as it was. Tab sets it and opens the light's next number, and
    /// Shift+Tab its previous one (shared tool rule 8). Returns the change
    /// on the frame it is set.
    pub(super) fn light_typing_box(
        &mut self,
        ui: &egui::Ui,
        screen: &Screen,
        handles: &[LightHandle],
    ) -> Option<LightEdit> {
        let typing = self.light_handle_typing.as_mut()?;
        let Some(handle) = handles.iter().copied().find(|handle| {
            handle.id == typing.handle.id
                && handle.measure.property() == typing.handle.measure.property()
        }) else {
            self.light_handle_typing = None;
            return None;
        };
        if typing.text.is_empty() && !typing.focused {
            // Opened by Tab: read the value now, after the last one was set.
            typing.text = handle
                .measure
                .typing_text(handle.measure.value(handle.distance));
        }
        let id = egui::Id::new("light handle typing");
        let mut done = None;
        egui::Area::new(id.with("area"))
            .order(egui::Order::Foreground)
            .fixed_pos(typing.at)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut typing.text)
                            .id(id)
                            .desired_width(96.0),
                    );
                    if !typing.focused {
                        edit.request_focus();
                        typing.focused = true;
                    } else if edit.has_focus() || edit.lost_focus() {
                        // A one-line box lets the keyboard go on Tab, in the
                        // same frame. Shift+Tab first: a plain Tab check
                        // matches it too.
                        let tab = ui.input_mut(|input| {
                            if input.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab) {
                                Some(Typed::Step(-1))
                            } else if input.consume_key(egui::Modifiers::NONE, egui::Key::Tab) {
                                Some(Typed::Step(1))
                            } else {
                                None
                            }
                        });
                        done = tab.or_else(|| {
                            edit.lost_focus().then(|| {
                                let entered = ui.input(|input| input.key_pressed(egui::Key::Enter));
                                if entered { Typed::Set } else { Typed::Leave }
                            })
                        });
                    }
                });
            });
        let step = match done? {
            Typed::Leave => {
                self.light_handle_typing = None;
                return None;
            }
            Typed::Set => None,
            Typed::Step(step) => Some(step),
        };
        let current = handle.measure.value(handle.distance);
        // A number it can't read stays open to be put right.
        let Some(value) = handle.measure.typed(&typing.text, current) else {
            typing.focused = false;
            return None;
        };
        let was_at = typing.at;
        self.light_handle_typing = None;
        if let Some(step) = step {
            let own: Vec<LightHandle> = handles
                .iter()
                .copied()
                .filter(|other| other.id == handle.id)
                .collect();
            let at = own
                .iter()
                .position(|other| other.measure.property() == handle.measure.property())
                .unwrap_or(0);
            let next = own[(at as isize + step).rem_euclid(own.len() as isize) as usize];
            let at = screen
                .point(next.at())
                .map_or(was_at, |point| point + egui::vec2(12.0, -12.0));
            self.light_handle_typing = Some(LightTyping {
                handle: next,
                text: String::new(),
                at,
                focused: false,
            });
        }
        Some(LightEdit {
            id: handle.id,
            property: handle.measure.property(),
            value,
            ended: true,
        })
    }
}

/// How typing in a handle's box ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Typed {
    /// Enter: set it.
    Set,
    /// Tab (1) or Shift+Tab (-1): set it and open the next or previous one.
    Step(isize),
    /// Escape or a click elsewhere: leave it as it was.
    Leave,
}

/// "Point at Here" on the Scene view's right-click menu: turn the light so
/// its beam's middle meets `target`, a point in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightAim {
    pub id: InstanceId,
    pub target: Vec3,
}

impl Viewport {
    /// With one spot or rect light selected, a right click (not a drag,
    /// which looks round) opens a menu with Point at Here, which aims the
    /// light at the surface under the click. Returns the aim on the frame
    /// it's picked.
    pub(super) fn light_aim_menu(
        &mut self,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        markers: &[LightMarker],
        selection: &[InstanceId],
    ) -> Option<LightAim> {
        if response.secondary_clicked() {
            let aimable = match selection {
                [one] => markers.iter().find(|marker| {
                    marker.id == *one && matches!(marker.kind, MarkerKind::Spot | MarkerKind::Rect)
                }),
                _ => None,
            };
            self.light_aim_at = aimable.and_then(|marker| {
                let pointer = response.interact_pointer_pos()?;
                let ray = screen.ray(pointer);
                let hit = axcenity_scene::pick_hit(world, ray, None)?;
                Some(LightAim {
                    id: marker.id,
                    target: ray.at(hit.distance),
                })
            });
        }
        let aim = self.light_aim_at?;
        let mut picked = None;
        let open = response
            .context_menu(|ui| {
                if ui
                    .button(axcenity_locale::tr("Point at Here"))
                    .on_hover_text(axcenity_locale::tr(
                        "Turn the light so it shines on the spot you right-clicked.",
                    ))
                    .clicked()
                {
                    picked = Some(aim);
                    ui.close();
                }
            })
            .is_some();
        if picked.is_some() || !open {
            self.light_aim_at = None;
        }
        picked
    }
}

/// What the Scene view draws over the scene for the selected lights, on a
/// plain backdrop with the ground's grid, for pictures of the handles: a
/// software GPU hasn't the memory for the scene's renderer.
#[cfg(test)]
impl Viewport {
    pub fn paint_light_overlays(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        world: &World,
        selection: &[InstanceId],
        hovered: Option<&str>,
    ) {
        self.last_rect = rect;
        let screen = self.editing_screen(rect);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(30, 32, 38));
        let grid = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(52, 55, 64));
        // In short pieces, each drawn only with both ends in front of the
        // camera, so no line wraps round from behind it.
        for step in -20..=20 {
            let at = step as f32 * 2.0;
            for piece in -20..20 {
                let (from, to) = (piece as f32 * 2.0, piece as f32 * 2.0 + 2.0);
                for (a, b) in [
                    (Vec3::new(at, 0.0, from), Vec3::new(at, 0.0, to)),
                    (Vec3::new(from, 0.0, at), Vec3::new(to, 0.0, at)),
                ] {
                    if let (Some(a), Some(b)) = (screen.point(a), screen.point(b)) {
                        painter.line_segment([a, b], grid);
                    }
                }
            }
        }
        let markers = axcenity_scene::light_markers(world);
        for marker in markers
            .iter()
            .filter(|marker| selection.contains(&marker.id))
        {
            super::overlays::paint_light_reach(&painter, &screen, world, marker, true);
        }
        let icons: Vec<(LightMarker, egui::Pos2)> = markers
            .iter()
            .filter(|marker| marker.part.is_none() || marker.offset)
            .filter_map(|marker| Some((marker.clone(), screen.point(marker.position)?)))
            .collect();
        super::overlays::paint_lights(ui, rect, &icons, selection.first().copied(), None);
        let forward = self.camera.forward();
        let handles = selected_handles(world, &markers, selection, forward, &screen);
        let hover = hovered.and_then(|property| {
            handles
                .iter()
                .copied()
                .find(|handle| handle.measure.property() == property)
        });
        paint(
            &painter,
            &screen,
            rect,
            &markers,
            &handles,
            (hover, None),
            forward,
        );
    }
}

/// Draws the handles: a dot in the light's color with a white rim on each,
/// a guide line through the one hovered or dragged, and its number beside
/// it. A point light also gets the ring its reach makes facing the camera
/// (its silhouette, where the reach dot sits), and a sized bulb its ring.
pub(super) fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    rect: egui::Rect,
    markers: &[LightMarker],
    handles: &[LightHandle],
    (hover, drag): (Option<LightHandle>, Option<LightHandleDrag>),
    forward: Vec3,
) -> Option<(LightHandle, egui::Rect)> {
    let mut label = None;
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(forward).normalize_or(Vec3::Y);
    let circle = |center: Vec3, radius: f32, stroke: egui::Stroke| {
        let points: Vec<egui::Pos2> = (0..=64)
            .filter_map(|i| {
                let turn = i as f32 / 64.0 * std::f32::consts::TAU;
                screen.point(center + (right * turn.cos() + up * turn.sin()) * radius)
            })
            .collect();
        painter.add(egui::Shape::line(points, stroke));
    };
    for handle in handles {
        let Some(marker) = markers.iter().find(|marker| marker.id == handle.id) else {
            continue;
        };
        let color = light_color(marker);
        let dragged = drag.filter(|drag| {
            drag.handle.id == handle.id
                && drag.handle.measure.property() == handle.measure.property()
        });
        // The handles are made from the light each frame, and a drag's
        // change is set on it as it goes, so the dot is where it should be.
        let distance = handle.distance;
        let at = handle.at();
        match handle.measure {
            Measure::Range if marker.kind == MarkerKind::Point => {
                circle(marker.position, distance, egui::Stroke::new(1.5_f32, color));
            }
            // The inner cone's own ring, dashed inside the cone's rim, so
            // what its dot changes shows: where the beam starts to fade.
            Measure::Inner { .. } => {
                if let Some((beam, _)) = marker.cone {
                    let u = handle.axis;
                    let v = beam.cross(u).normalize_or_zero();
                    let points: Vec<egui::Pos2> = (0..=64)
                        .filter_map(|i| {
                            let turn = i as f32 / 64.0 * std::f32::consts::TAU;
                            screen
                                .point(handle.origin + (u * turn.cos() + v * turn.sin()) * distance)
                        })
                        .collect();
                    painter.extend(egui::Shape::dashed_line(
                        &points,
                        egui::Stroke::new(1.0_f32, color.gamma_multiply(0.8)),
                        6.0,
                        4.0,
                    ));
                }
            }
            Measure::Radius if distance > 0.0 => {
                circle(
                    marker.position,
                    distance,
                    egui::Stroke::new(1.0_f32, egui::Color32::WHITE),
                );
            }
            _ => {}
        }
        let Some(dot) = screen.point(at) else {
            continue;
        };
        let lit = dragged.is_some()
            || hover.is_some_and(|hover| {
                hover.id == handle.id && hover.measure.property() == handle.measure.property()
            });
        if lit {
            let reach = screen.studs_per_point(at) * 60.0;
            if let Some(line) = screen.line(at - handle.axis * reach, at + handle.axis * reach) {
                painter.line_segment(line, egui::Stroke::new(1.0_f32, color.gamma_multiply(0.7)));
            }
        }
        let radius = if lit { DOT + 2.0 } else { DOT };
        let fill = match handle.measure {
            Measure::Radius => egui::Color32::WHITE,
            Measure::Inner { .. } => color.gamma_multiply(0.6),
            _ => color,
        };
        let rim = egui::Stroke::new(1.5_f32, egui::Color32::from_gray(30));
        match handle.measure.shape(marker.kind) {
            Shape::Dot => {
                painter.circle_filled(dot, radius, fill);
                painter.circle_stroke(dot, radius, rim);
            }
            Shape::Square => {
                let square = egui::Rect::from_center_size(dot, egui::Vec2::splat(radius * 1.8));
                painter.rect_filled(square, 1.0, fill);
                painter.rect_stroke(square, 1.0, rim, egui::StrokeKind::Middle);
            }
            Shape::Arrow => {
                // Pointing the way its line runs on screen.
                let ahead = screen
                    .point(at + handle.axis * screen.studs_per_point(at) * 10.0)
                    .map(|ahead| (ahead - dot).normalized())
                    .filter(|way| way.is_finite() && *way != egui::Vec2::ZERO)
                    .unwrap_or(egui::Vec2::X);
                let side = ahead.rot90();
                let size = radius * 1.6;
                let tip = dot + ahead * size;
                let back = dot - ahead * size * 0.7;
                let points = vec![tip, back + side * size, back - side * size];
                painter.add(egui::Shape::convex_polygon(points, fill, rim));
            }
        }
        if lit {
            let value = dragged.map_or_else(|| handle.measure.value(distance), |drag| drag.value);
            let shown = super::move_overlay::paint_number(
                painter,
                rect,
                dot + egui::vec2(0.0, -22.0),
                handle.measure.text(value),
            );
            label = Some((*handle, shown));
        }
    }
    label
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(world: &mut World, class: ClassName) -> InstanceId {
        let id = world.create(class).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        id
    }

    fn marker(world: &World, id: InstanceId) -> LightMarker {
        axcenity_scene::light_markers(world)
            .into_iter()
            .find(|marker| marker.id == id)
            .unwrap()
    }

    /// A drag of `handle` from its dot to `to`, seen down `ray`'s way.
    fn drag_to(handle: LightHandle, to: Vec3) -> f64 {
        let ray_at = |point: Vec3| Ray {
            origin: point + Vec3::new(0.0, 0.0, 50.0),
            direction: Vec3::NEG_Z,
        };
        let mut drag = LightHandleDrag {
            handle,
            grab: along_line(&handle, ray_at(handle.at())).unwrap(),
            value: 0.0,
        };
        drag.update(ray_at(to)).unwrap()
    }

    fn find(handles: &[LightHandle], property: &str) -> LightHandle {
        *handles
            .iter()
            .find(|handle| handle.measure.property() == property)
            .unwrap_or_else(|| panic!("no {property} handle in {handles:?}"))
    }

    #[test]
    fn a_handles_number_can_be_typed_as_a_value_math_or_a_length_in_any_unit() {
        let range = Measure::Range;
        assert_eq!(range.typed("+=4", 16.0), Some(20.0));
        assert_eq!(range.typed("abc", 16.0), None);
        let metres = range.typed("2 m", 16.0).unwrap();
        let per_metre = axcenity_core::units::LengthUnit::Metres.in_units();
        assert!((metres - 2.0 * per_metre).abs() < 1e-9, "{metres}");
        assert_eq!(Measure::Side("Width").typed("-3", 8.0), Some(0.0));
        let angle = Measure::Angle { along: 10.0 };
        assert_eq!(angle.typed("30°", 60.0), Some(30.0));
        assert_eq!(angle.typed("500", 60.0), Some(MAX_ANGLE));
        // A 45° cone has a half of 22.5°: a 20° inner cone fades over the
        // rest, 1 - 10 / 22.5 of it.
        let inner = Measure::Inner {
            along: 10.0,
            half: 22.5_f32.to_radians(),
        };
        let softness = inner.typed("20°", 0.2).unwrap();
        assert!((softness - (1.0 - 10.0 / 22.5)).abs() < 1e-6, "{softness}");
        assert_eq!(inner.typing_text(0.2), "36°");
    }

    #[test]
    fn handles_look_like_the_shared_handles_of_every_tool() {
        assert_eq!(Measure::Range.shape(MarkerKind::Point), Shape::Dot);
        assert_eq!(Measure::Range.shape(MarkerKind::Spot), Shape::Arrow);
        assert_eq!(
            Measure::Side("Height").shape(MarkerKind::Rect),
            Shape::Square
        );
        assert_eq!(Measure::Radius.shape(MarkerKind::Point), Shape::Square);
        assert_eq!(
            Measure::Angle { along: 1.0 }.shape(MarkerKind::Spot),
            Shape::Dot
        );
    }

    #[test]
    fn a_point_lights_reach_dot_sits_on_its_silhouette_and_drags_its_range() {
        let mut world = World::new();
        let id = light(&mut world, ClassName::PointLight);
        let handles = handles_for(&world, &marker(&world, id), Vec3::NEG_Z, 0.05);
        let reach = find(&handles, "Range");
        // Looking down -Z, the camera's right is +X: 16 units out.
        assert!(reach.at().abs_diff_eq(Vec3::new(16.0, 0.0, 0.0), 1e-5));
        assert_eq!(drag_to(reach, Vec3::new(20.0, 3.0, 0.0)), 20.0);
        // Never below 0, however far back it's pulled.
        assert_eq!(drag_to(reach, Vec3::new(-50.0, 0.0, 0.0)), 0.0);
        // The bulb's size starts off the icon, and grows from 0 as it's pulled.
        let bulb = find(&handles, "SourceRadius");
        assert!(bulb.at().y > 0.5, "{}", bulb.at());
        let pulled = drag_to(bulb, bulb.at() + Vec3::new(0.0, 0.75, 0.0));
        assert!((pulled - 0.75).abs() < 1e-5, "{pulled}");
    }

    #[test]
    fn a_spot_lights_rim_dots_drag_its_cone_and_inner_cone() {
        let mut world = World::new();
        let id = light(&mut world, ClassName::SpotLight);
        // Pointing down -Y from the origin, 32 units, 60° wide.
        let handles = handles_for(&world, &marker(&world, id), Vec3::NEG_Z, 0.05);
        let reach = find(&handles, "Range");
        assert!(reach.at().abs_diff_eq(Vec3::new(0.0, -32.0, 0.0), 1e-4));
        let cone = find(&handles, "Angle");
        let along = 32.0 * 30_f32.to_radians().cos();
        let rim = along * 30_f32.to_radians().tan();
        assert!(
            cone.at().abs_diff_eq(Vec3::new(rim, -along, 0.0), 1e-3),
            "{}",
            cone.at()
        );
        // Out to where the rim is as far off the beam as it is along it: 90°.
        let wide = drag_to(cone, Vec3::new(along, -along, 0.0));
        assert!((wide - 90.0).abs() < 1e-3, "{wide}");
        // The inner cone, the other side, starts at the outer fifth.
        let inner = find(&handles, "ConeSoftness");
        let start = inner.measure.value(inner.distance);
        assert!((start - 0.2).abs() < 1e-5, "{start}");
        // Pulled into the beam's middle, it fades all the way.
        assert_eq!(drag_to(inner, Vec3::new(0.0, -along, 0.0)), 1.0);
    }

    #[test]
    fn tab_sets_a_typed_number_and_opens_the_next_one_and_shift_tab_goes_back() {
        let mut world = World::new();
        let id = light(&mut world, ClassName::SpotLight);
        let handles = handles_for(&world, &marker(&world, id), Vec3::NEG_Z, 0.05);
        let own: Vec<&str> = handles.iter().map(|h| h.measure.property()).collect();
        let reach = own.iter().position(|&name| name == "Range").unwrap();
        let after = own[(reach + 1) % own.len()];
        let screen = Screen::new(
            axcenity_render::Camera {
                position: Vec3::new(0.0, -16.0, 60.0),
                look_at: Vec3::new(0.0, -16.0, 0.0),
                fov_y_degrees: 50.0,
            },
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0)),
        );
        let mut viewport = Viewport::new();
        viewport.start_typing(find(&handles, "Range"));
        let ctx = egui::Context::default();
        let key = |shift: bool| egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: if shift {
                egui::Modifiers::SHIFT
            } else {
                egui::Modifiers::NONE
            },
        };
        let frame = |viewport: &mut Viewport, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut edit = None;
            ctx.run_ui(input, |ui| {
                edit = viewport.light_typing_box(ui, &screen, &handles);
            })
            .textures_delta
            .clear();
            edit
        };
        // It opens, then has the keyboard.
        for _ in 0..2 {
            assert_eq!(frame(&mut viewport, Vec::new()), None);
        }
        viewport.light_handle_typing.as_mut().unwrap().text = "10".into();
        let edit = frame(&mut viewport, vec![key(false)]).expect("Tab sets it");
        assert_eq!((edit.property, edit.value), ("Range", 10.0));
        let next = viewport.light_handle_typing.as_ref().unwrap().handle;
        assert_eq!(next.measure.property(), after);
        // Opened empty, it reads its own value once shown.
        for _ in 0..2 {
            assert_eq!(frame(&mut viewport, Vec::new()), None);
        }
        let typing = viewport.light_handle_typing.as_ref().unwrap();
        assert_eq!(
            typing.text,
            next.measure.typing_text(next.measure.value(next.distance))
        );
        let back = frame(&mut viewport, vec![key(true)]).expect("Shift+Tab sets it");
        assert_eq!(back.property, after);
        let typing = viewport.light_handle_typing.as_ref().unwrap();
        assert_eq!(typing.handle.measure.property(), "Range");
    }

    #[test]
    fn a_rect_lights_edge_dots_drag_its_width_and_height() {
        let mut world = World::new();
        let id = light(&mut world, ClassName::RectLight);
        // Facing down, 4 by 4: its width along X, its height along Z.
        let handles = handles_for(&world, &marker(&world, id), Vec3::NEG_Y, 0.05);
        let width = find(&handles, "Width");
        assert!(
            width.at().abs_diff_eq(Vec3::new(2.0, 0.0, 0.0), 1e-5),
            "{}",
            width.at()
        );
        let ray = |at: Vec3| Ray {
            origin: at + Vec3::new(0.0, 50.0, 0.0),
            direction: Vec3::NEG_Y,
        };
        let mut drag = LightHandleDrag {
            handle: width,
            grab: along_line(&width, ray(width.at())).unwrap(),
            value: 0.0,
        };
        assert_eq!(drag.update(ray(Vec3::new(3.0, 0.0, 1.0))), Some(6.0));
        let height = find(&handles, "Height");
        assert!(
            height.axis.abs_diff_eq(Vec3::Z, 1e-5) || height.axis.abs_diff_eq(Vec3::NEG_Z, 1e-5)
        );
        assert!(
            handles
                .iter()
                .all(|handle| handle.measure.property() != "SourceRadius")
        );
    }

    #[test]
    fn a_selected_lamp_part_shows_the_handles_of_its_one_light() {
        let mut world = World::new();
        let lamp = world.create(ClassName::Part).unwrap();
        world.set_parent(lamp, Some(world.workspace())).unwrap();
        let bulb = world.create(ClassName::PointLight).unwrap();
        world.set_parent(bulb, Some(lamp)).unwrap();
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let screen = Viewport::new().editing_screen(rect);
        let markers = axcenity_scene::light_markers(&world);
        let shown = selected_handles(&world, &markers, &[lamp], Vec3::NEG_Z, &screen);
        assert!(shown.iter().all(|handle| handle.id == bulb));
        assert_eq!(shown.len(), 2, "its reach and its bulb");
        assert!(selected_handles(&world, &markers, &[], Vec3::NEG_Z, &screen).is_empty());
    }

    #[test]
    fn the_numbers_read_as_the_settings_they_set() {
        assert_eq!(Measure::Angle { along: 1.0 }.text(45.4), "Cone 45°");
        assert!(Measure::Range.text(12.0).starts_with("Reach 12"));
        assert_eq!(Measure::Side("Height").property(), "Height");
    }
}
