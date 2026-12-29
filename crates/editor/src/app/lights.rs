//! Lights in the editor, as Unreal has them (Paul 2026-12-25): the
//! Lighting tool places a Point, Spot or Rect light where the Scene view is
//! clicked, on its own (`viewport/light_place.rs`); the selected light's
//! handles drag its reach, cone, size and bulb (`viewport/light_handles.rs`),
//! each drag one undo step; a small bar by it sets its brightness, color
//! temperature, color and shadows; and Attach to Part / Detach from Part
//! put it on the part it's nearest, or take it off, where it is (as
//! dragging it in the Explorer does, `tree_ops::free_placement_after_move`).

use super::*;
use axcenity_editor_kit::numeric;
use axcenity_locale::{tr, tr_args};
use axcenity_render::glam::Vec3;

/// The insertable for a light class.
fn insertable(class: ClassName) -> Insertable {
    match class {
        ClassName::SpotLight => Insertable::SpotLight,
        ClassName::RectLight => Insertable::RectLight,
        _ => Insertable::PointLight,
    }
}

/// What a light class is called on the Lighting menu and the bar.
pub(crate) fn light_name(class: ClassName) -> &'static str {
    match class {
        ClassName::SpotLight => tr("Spot Light"),
        ClassName::RectLight => tr("Rect Light"),
        _ => tr("Point Light"),
    }
}

/// The icon a light class has on its menu item and its bar.
pub(crate) fn light_icon(class: ClassName) -> &'static str {
    match class {
        ClassName::SpotLight => icons::FLASHLIGHT,
        ClassName::RectLight => icons::FRAME_CORNERS,
        _ => icons::LIGHTBULB,
    }
}

/// A number to 3 decimals, `-0` as `0`, so saved values stay tidy.
fn tidy(value: f32) -> f32 {
    (value * 1000.0).round() / 1000.0 + 0.0
}

impl EditorApp {
    /// The ribbon's Lighting menu picked `class`: the Lighting tool goes on
    /// to place one where the Scene view is clicked.
    pub(in crate::app) fn pick_light_to_place(&mut self, class: ClassName) {
        self.build.light = class;
        self.tool = Tool::Lighting;
        self.edit_pivot = false;
    }

    /// A click with the Lighting tool: a new light of the picked class on
    /// its own in the Workspace there ([`crate::viewport::light_placement_under`]),
    /// selected, as one undo step. The tool stays on to place another
    /// (Escape puts it down), and the new light's handles show at once.
    pub(in crate::app) fn place_light(&mut self, drop: crate::viewport::LightDrop) {
        if self.playing() {
            return;
        }
        let class = self.build.light;
        let (at, turn) = crate::viewport::light_placement_under(class, &drop, self.section);
        let at = Vector3::new(tidy(at.x), tidy(at.y), tidy(at.z));
        let orientation = axcenity_scene::orientation_from_rotation(turn);
        let orientation = Vector3::new(
            tidy(orientation.x),
            tidy(orientation.y),
            tidy(orientation.z),
        );
        // Workspace, whatever is selected: it stands on its own.
        let workspace = self.world.workspace();
        self.insert_named(
            insertable(class),
            Some(workspace),
            class.as_str(),
            vec![
                ("Position", Value::Vector3(at)),
                ("Orientation", Value::Vector3(orientation)),
            ],
        );
        self.history.seal();
        // On a house's roof: offer a ceiling lamp in a room instead.
        if let Some(light) = self.selected {
            self.offer_ceiling_lamp(light, drop.point);
        }
        self.viewport.light_placed = true;
    }

    /// Point at Here: turns a spot or rect light so its beam's middle meets
    /// `aim.target`, setting its `Direction` in the frame it's read in (its
    /// part's, or its own Orientation's), as one undo step.
    pub(in crate::app) fn aim_light(&mut self, aim: crate::viewport::LightAim) {
        if self.playing() {
            return;
        }
        let Some(instance) = self.world.get(aim.id) else {
            return;
        };
        let name = instance.name().to_owned();
        let Some(mount) = axcenity_scene::mount_of(&self.world, instance) else {
            return;
        };
        let Some(marker) = axcenity_scene::light_markers(&self.world)
            .into_iter()
            .find(|marker| marker.id == aim.id)
        else {
            return;
        };
        let Some(way) = (aim.target - marker.position).try_normalize() else {
            return;
        };
        let local = mount.rotation().inverse() * way;
        let direction = Vector3::new(tidy(local.x), tidy(local.y), tidy(local.z));
        self.change(
            aim.id,
            Field::Property("Direction"),
            format!("Point {name}"),
            vec![Edit::Property("Direction", Value::Vector3(direction))],
        );
        self.history.seal();
    }

    /// A handle on the selected light moved: its setting changes as it
    /// goes, one undo step for the whole drag.
    pub(in crate::app) fn drag_light_handle(&mut self, edit: crate::viewport::LightEdit) {
        if self.playing() {
            return;
        }
        let Some(name) = self.world.get(edit.id).map(|i| i.name().to_owned()) else {
            return;
        };
        let value = match edit.property {
            "Angle" => (edit.value * 10.0).round() / 10.0,
            "ConeSoftness" => (edit.value * 100.0).round() / 100.0,
            _ => f64::from(tidy(edit.value as f32)),
        };
        self.change(
            edit.id,
            Field::Property(edit.property),
            format!("Change {} of {name}", edit.property),
            vec![Edit::Property(edit.property, Value::Number(value))],
        );
        if edit.ended {
            self.history.seal();
        }
    }

    /// The one light the bar by it is for: the selected light, or the one
    /// light in the selected part. None while playing.
    pub(in crate::app) fn bar_light(&self) -> Option<InstanceId> {
        if self.playing() || self.selection.len() > 1 {
            return None;
        }
        let id = self.selected?;
        let instance = self.world.get(id)?;
        if instance.class().is_light() {
            return Some(id);
        }
        let mut lights = instance.children().iter().copied().filter(|&child| {
            self.world
                .get(child)
                .is_some_and(|child| child.class().is_light())
        });
        match (lights.next(), lights.next()) {
            (Some(only), None) => Some(only),
            _ => None,
        }
    }

    /// The part a free-standing light is nearest to (by its box), within
    /// `MAX_ATTACH` units: what Attach to Part puts it on.
    pub(in crate::app) fn nearest_part(&self, light: InstanceId) -> Option<InstanceId> {
        /// The farthest a light is put on a part from, in units.
        const MAX_ATTACH: f32 = 20.0;
        let marker = axcenity_scene::light_markers(&self.world)
            .into_iter()
            .find(|marker| marker.id == light)?;
        let at = marker.position;
        self.world
            .descendants(self.world.workspace())
            .into_iter()
            .filter(|&id| id != light && !self.world.is_locked(id))
            .filter_map(|id| {
                let instance = self.world.get(id)?;
                if !instance.class().is_base_part() || instance.class() == ClassName::Terrain {
                    return None;
                }
                let pose = crate::gizmo::Pose::of(instance)?;
                // The nearest point of its box to the light.
                let local = pose.rotation.inverse() * (at - pose.position);
                let half = pose.size.abs() * 0.5;
                let outside = (local.abs() - half).max(Vec3::ZERO);
                let distance = outside.length();
                (distance <= MAX_ATTACH).then_some((distance, id))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    }

    /// Puts `light` on `part` where it is, keeping its place there (its
    /// SitsOnPart off), as dragging it onto the part in the Explorer does.
    pub(in crate::app) fn attach_light(&mut self, light: InstanceId, part: InstanceId) -> bool {
        self.move_into(light, part)
    }

    /// Takes `light` off its part into the part's parent, standing free
    /// where it was.
    pub(in crate::app) fn detach_light(&mut self, light: InstanceId) -> bool {
        let Some(parent) = self
            .world
            .get(light)
            .and_then(|light| light.parent())
            .filter(|&parent| {
                self.world
                    .get(parent)
                    .is_some_and(|part| part.class().is_base_part())
            })
        else {
            return false;
        };
        let outside = self
            .world
            .get(parent)
            .and_then(|part| part.parent())
            .unwrap_or(self.world.workspace());
        self.move_into(light, outside)
    }

    /// The small bar under the Scene view while one light is selected (or
    /// a part with one light): its name, Brightness (Lumens in physical
    /// light units), color temperature on a warm-to-cool scale, Color and
    /// Shadows, each also in Properties, so it shows only while Properties
    /// doesn't. Typed numbers go in the boxes; a drag on a box is one undo
    /// step.
    pub(in crate::app) fn light_bar(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        // Only while Properties isn't showing (folded or closed): there
        // its rows are the same settings, so they show once (second-day
        // walk, 2026-12-29).
        let pass = ctx.cumulative_pass_nr();
        if self.properties_drawn > 0 && self.properties_drawn + 1 >= pass {
            return;
        }
        let Some(id) = self.bar_light() else {
            return;
        };
        let Some(light) = self.world.get(id) else {
            return;
        };
        let class = light.class();
        let name = light.name().to_owned();
        let number = |property: &str, default: f64| {
            light
                .property(property)
                .and_then(Value::as_number)
                .unwrap_or(default)
        };
        let physical = self
            .world
            .get(self.world.lighting())
            .is_some_and(|lighting| {
                axcenity_core::photometry::LightUnits::of_lighting(lighting)
                    == axcenity_core::photometry::LightUnits::Physical
            });
        let (strength_name, strength_range, strength_unit, strength_scale) = if physical {
            ("Lumens", [0.0, 100_000.0], "lm", numeric::Scale::Log)
        } else {
            ("Brightness", [0.0, 10.0], "", numeric::Scale::Linear)
        };
        let mut strength = number(strength_name, 1.0) as f32;
        let mut kelvin = number("Temperature", axcenity_core::photometry::NEUTRAL_KELVIN) as f32;
        let color = light
            .property("Color")
            .and_then(Value::as_color3)
            .unwrap_or(Color3::new(1.0, 1.0, 1.0));
        let mut shadows = light.property("Shadows").and_then(Value::as_bool) == Some(true);
        let mut edits: Vec<(&'static str, Value, bool)> = Vec::new();
        let bottom = rect.bottom() - 12.0;
        egui::Area::new(egui::Id::new("light bar"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(egui::pos2(rect.center().x, bottom))
            .constrain_to(rect)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(theme::with_icon(light_icon(class), &name));
                        ui.separator();
                        // Settled once the drag or the typing is done.
                        let settled = |response: &egui::Response| {
                            response.drag_stopped() || (response.changed() && !response.dragged())
                        };
                        ui.label(tr(if physical { "Lumens" } else { "Brightness" }));
                        ui.allocate_ui(egui::vec2(90.0, 20.0), |ui| {
                            let spec = numeric::Scrub {
                                range: strength_range,
                                unit: strength_unit,
                                default: Some(if physical {
                                    axcenity_core::photometry::DEFAULT_LUMENS as f32
                                } else {
                                    1.0
                                }),
                                scale: strength_scale,
                            };
                            let response =
                                numeric::scrub_with(ui, "light bar strength", &mut strength, &spec);
                            if response.changed() || response.drag_stopped() {
                                edits.push((
                                    strength_name,
                                    Value::Number(f64::from(strength)),
                                    settled(&response),
                                ));
                            }
                        });
                        ui.label(tr("Temperature")).on_hover_text(tr(
                            "Warm (low) to cool (high), tinting its Color: 6500 K is white, a \
                             household bulb is about 2700 K, a candle 1900 K, a clear sky \
                             over 10000 K.",
                        ));
                        // One row high, as the other boxes are: the warm-to-cool
                        // strip runs along the box's own bottom edge.
                        ui.allocate_ui(egui::vec2(130.0, 20.0), |ui| {
                            let spec = numeric::Scrub {
                                range: [
                                    axcenity_core::photometry::KELVIN_RANGE[0] as f32,
                                    axcenity_core::photometry::KELVIN_RANGE[1] as f32,
                                ],
                                unit: "K",
                                default: Some(axcenity_core::photometry::NEUTRAL_KELVIN as f32),
                                scale: numeric::Scale::Log,
                            };
                            let response = numeric::scrub_with(
                                ui,
                                "light bar temperature",
                                &mut kelvin,
                                &spec,
                            );
                            let strip = egui::Rect::from_min_max(
                                egui::pos2(
                                    response.rect.left() + 2.0,
                                    response.rect.bottom() - 3.0,
                                ),
                                egui::pos2(
                                    response.rect.right() - 2.0,
                                    response.rect.bottom() - 1.0,
                                ),
                            );
                            paint_warm_to_cool(ui.painter(), strip);
                            if response.changed() || response.drag_stopped() {
                                edits.push((
                                    "Temperature",
                                    Value::Number(f64::from(kelvin.round())),
                                    settled(&response),
                                ));
                            }
                        });
                        ui.label(tr("Color"));
                        if let Some(picked) = crate::properties::color_control(ui, color) {
                            edits.push(("Color", Value::Color3(picked), true));
                        }
                        ui.label(tr("Shadows"));
                        if widgets::toggle(ui, &mut shadows)
                            .on_hover_text(tr("Parts around it cast shadows from it."))
                            .changed()
                        {
                            edits.push(("Shadows", Value::Bool(shadows), true));
                        }
                    });
                });
            });
        for (property, value, settled) in edits {
            self.apply(id, Edit::Property(property, value));
            if settled {
                self.history.seal();
            }
        }
    }
}

/// What the ribbon's Lighting menu asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum LightMenu {
    /// Place one of these with a click in the Scene view.
    Place(ClassName),
    /// Put one in each selected part (sitting on it).
    AddToParts(ClassName),
    /// Take every light out of the selected parts.
    RemoveFromParts,
    /// Put the selected light on the part it's nearest, where it is.
    Attach,
    /// Take the selected light off its part, where it is.
    Detach,
    /// Pick the floor plan tool that makes this lamp.
    Lamp(super::building_lamps::Lamp),
}

/// What each light is like, on the Lighting menu.
fn light_hint(class: ClassName) -> &'static str {
    match class {
        ClassName::SpotLight => tr(
            "A cone of light, like a flashlight or a stage light. Click where it should shine: on a \
             floor it goes above the spot, on a wall or ceiling it shines out of it.",
        ),
        ClassName::RectLight => tr(
            "Light from a flat panel, like a window, a TV or a soft box. Click where it should \
             shine: on a floor it goes above the spot, on a wall or ceiling it shines out of it.",
        ),
        _ => tr(
            "Light shining every way from one point, like a bulb. Click where it should go: above a \
             floor, or just off a wall or ceiling.",
        ),
    }
}

/// A picture of a light of `class` filling `rect`: a bulb with rays, a
/// spot's cone, or a glowing panel.
pub(crate) fn draw_light_kind(painter: &egui::Painter, rect: egui::Rect, class: ClassName) {
    let warm = egui::Color32::from_rgb(255, 214, 140);
    let glow = warm.gamma_multiply(0.25);
    let edge = egui::Stroke::new(1.5_f32, egui::Color32::from_gray(40));
    let size = rect.width().min(rect.height());
    let c = rect.center();
    match class {
        ClassName::SpotLight => {
            let top = egui::pos2(c.x, rect.top() + size * 0.18);
            let left = egui::pos2(c.x - size * 0.38, rect.bottom() - size * 0.12);
            let right = egui::pos2(c.x + size * 0.38, rect.bottom() - size * 0.12);
            painter.add(egui::Shape::convex_polygon(
                vec![top, right, left],
                glow,
                egui::Stroke::NONE,
            ));
            painter.line_segment([top, left], egui::Stroke::new(1.0_f32, warm));
            painter.line_segment([top, right], egui::Stroke::new(1.0_f32, warm));
            let head = egui::Rect::from_center_size(top, egui::vec2(size * 0.26, size * 0.2));
            painter.rect(
                head,
                2.0,
                egui::Color32::from_gray(90),
                edge,
                egui::StrokeKind::Middle,
            );
            painter.circle_filled(egui::pos2(c.x, head.bottom()), size * 0.07, warm);
        }
        ClassName::RectLight => {
            let panel = egui::Rect::from_center_size(
                egui::pos2(c.x, rect.top() + size * 0.3),
                egui::vec2(size * 0.7, size * 0.18),
            );
            let floor = rect.bottom() - size * 0.12;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    panel.left_bottom(),
                    panel.right_bottom(),
                    egui::pos2(panel.right() + size * 0.1, floor),
                    egui::pos2(panel.left() - size * 0.1, floor),
                ],
                glow,
                egui::Stroke::NONE,
            ));
            painter.rect(panel, 2.0, warm, edge, egui::StrokeKind::Middle);
        }
        _ => {
            painter.circle_filled(c, size * 0.42, glow);
            for k in 0..8 {
                let turn = std::f32::consts::TAU * k as f32 / 8.0;
                let way = egui::vec2(turn.cos(), turn.sin());
                painter.line_segment(
                    [c + way * size * 0.24, c + way * size * 0.38],
                    egui::Stroke::new(1.5_f32, warm),
                );
            }
            painter.circle(c, size * 0.17, warm, edge);
        }
    }
}

impl EditorApp {
    /// World ▸ Lights & Sky's Lights button: a menu of the lights to place
    /// with a click (each with a picture), to add to the selected parts or
    /// take out of them, and to attach or detach the selected light; then
    /// `more` (the probes). One menu for lights since 2026-12-29: Part
    /// Tools' Lighting and World's Light were two (coordinator; the Place
    /// panel's Lights group uses the same names).
    pub(in crate::app) fn lighting_menu(
        &mut self,
        ui: &mut egui::Ui,
        more: impl FnOnce(&mut egui::Ui),
    ) {
        let playing = self.playing();
        let placing = self.tool == Tool::Lighting;
        let class = self.build.light;
        let key = Tool::Lighting
            .key()
            .map(|key| format!(" ({})", key.name()))
            .unwrap_or_default();
        let button = crate::ribbon::RibbonButton::new(icons::LIGHTBULB, tr("Lights"))
            .picture(move |painter, rect| draw_light_kind(painter, rect, class))
            .dropdown()
            .selected(placing);
        let response = ui
            .add_enabled(!playing, button)
            .on_hover_text(tr_args(
                "Place a Point, Spot or Rect light with a click in the Scene view, add one \
                 to the selected parts, attach the selected light to a part{key}, or add and \
                 bake light probes.",
                &[("key", &key)],
            ))
            .on_disabled_hover_text(tr("Press Stop to edit."));
        let parts = !self.tool_parts().is_empty();
        let light = self.bar_light().filter(|&id| {
            self.world
                .get(id)
                .is_some_and(|light| light.class().is_light())
                && self.selected == Some(id)
        });
        let on_part = light.is_some_and(|id| {
            self.world
                .get(id)
                .and_then(|light| light.parent())
                .and_then(|parent| self.world.get(parent))
                .is_some_and(|parent| parent.class().is_base_part())
        });
        let nearest = light
            .filter(|_| !on_part)
            .and_then(|id| self.nearest_part(id))
            .and_then(|part| self.world.get(part).map(|p| p.name().to_owned()));
        let mut asked = None;
        egui::Popup::menu(&response).show(|ui| {
            ui.set_min_width(300.0);
            ui.weak(tr("Click in the Scene view to place:"));
            for kind in [
                ClassName::PointLight,
                ClassName::SpotLight,
                ClassName::RectLight,
            ] {
                let row = ui
                    .horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
                        draw_light_kind(ui.painter(), rect, kind);
                        ui.vertical(|ui| {
                            ui.strong(light_name(kind));
                            ui.weak(match kind {
                                ClassName::SpotLight => tr("A cone, like a flashlight"),
                                ClassName::RectLight => tr("A panel, like a window"),
                                _ => tr("Every way, like a bulb"),
                            });
                        });
                    })
                    .response;
                let row = ui
                    .interact(row.rect, row.id.with("pick"), egui::Sense::click())
                    .on_hover_text(light_hint(kind));
                if row.hovered() {
                    ui.painter().rect_stroke(
                        row.rect.expand(2.0),
                        3.0,
                        egui::Stroke::new(1.0_f32, theme::palette(ui.ctx()).accent),
                        egui::StrokeKind::Outside,
                    );
                }
                if row.clicked() {
                    asked = Some(LightMenu::Place(kind));
                    ui.close();
                }
            }
            ui.weak(tr("It stays on to place more; Escape puts it down."));
            if let Some(lamp) = self.lamp_rows(ui) {
                asked = Some(LightMenu::Lamp(lamp));
            }
            ui.separator();
            ui.weak(tr("In each selected part:"));
            ui.horizontal(|ui| {
                for kind in [
                    ClassName::PointLight,
                    ClassName::SpotLight,
                    ClassName::RectLight,
                ] {
                    if ui
                        .add_enabled(
                            parts,
                            egui::Button::new(theme::with_icon(light_icon(kind), light_name(kind))),
                        )
                        .on_hover_text(tr_args(
                            "Put a {light} in each selected part, on top of it.",
                            &[("light", &light_name(kind))],
                        ))
                        .on_disabled_hover_text(tr("Select parts first."))
                        .clicked()
                    {
                        asked = Some(LightMenu::AddToParts(kind));
                        ui.close();
                    }
                }
            });
            if ui
                .add_enabled(
                    parts,
                    egui::Button::new(theme::with_icon(icons::TRASH, tr("Remove their lights"))),
                )
                .on_disabled_hover_text(tr("Select parts first."))
                .clicked()
            {
                asked = Some(LightMenu::RemoveFromParts);
                ui.close();
            }
            if light.is_some() {
                ui.separator();
                if on_part {
                    if ui
                        .button(theme::with_icon(icons::LINK_BREAK, tr("Detach from Part")))
                        .on_hover_text(tr("Take the light off its part; it stays where it is."))
                        .clicked()
                    {
                        asked = Some(LightMenu::Detach);
                        ui.close();
                    }
                } else {
                    let label = match &nearest {
                        Some(name) => tr_args("Attach to {part}", &[("part", name)]),
                        None => tr("Attach to Part").to_owned(),
                    };
                    if ui
                        .add_enabled(
                            nearest.is_some(),
                            egui::Button::new(theme::with_icon(icons::LINK, &label)),
                        )
                        .on_hover_text(tr(
                            "Put the light on the part it's nearest: it stays where it is and \
                             moves with the part. Or drag it onto a part in the Explorer.",
                        ))
                        .on_disabled_hover_text(tr("No part within 20 units of the light."))
                        .clicked()
                    {
                        asked = Some(LightMenu::Attach);
                        ui.close();
                    }
                }
            }
            more(ui);
        });
        if let Some(asked) = asked {
            self.lighting_menu_action(asked);
        }
    }

    /// Does what the Lighting menu asked.
    pub(in crate::app) fn lighting_menu_action(&mut self, asked: LightMenu) {
        match asked {
            LightMenu::Place(class) => self.pick_light_to_place(class),
            LightMenu::AddToParts(class) => {
                self.apply_tool_action(build_tools::ToolAction::AddLight(class));
            }
            LightMenu::RemoveFromParts => {
                for class in [
                    ClassName::PointLight,
                    ClassName::SpotLight,
                    ClassName::RectLight,
                ] {
                    self.apply_tool_action(build_tools::ToolAction::RemoveLights(class));
                }
            }
            LightMenu::Attach => {
                if let Some(light) = self.selected
                    && let Some(part) = self.nearest_part(light)
                {
                    self.attach_light(light, part);
                }
            }
            LightMenu::Detach => {
                if let Some(light) = self.selected {
                    self.detach_light(light);
                }
            }
            LightMenu::Lamp(lamp) => self.place_lamp(lamp),
        }
    }
}

/// A thin strip along the bottom of the temperature box (`rect`), from a
/// candle's orange through white to a clear sky's blue, so which way is
/// warmer reads at a glance.
fn paint_warm_to_cool(painter: &egui::Painter, rect: egui::Rect) {
    let steps = 24;
    let [low, high] = axcenity_core::photometry::KELVIN_RANGE;
    for step in 0..steps {
        let t = (step as f64 + 0.5) / steps as f64;
        // Spread as the box's log scale is.
        let kelvin = low * (high / low).powf(t);
        let tint = axcenity_core::photometry::temperature_tint(kelvin);
        let top = tint.iter().copied().fold(1.0, f64::max);
        let [r, g, b] = tint.map(|channel| {
            let linear = (channel / top).clamp(0.0, 1.0);
            (linear.powf(1.0 / 2.2) * 255.0) as u8
        });
        let x0 = rect.left() + rect.width() * step as f32 / steps as f32;
        let x1 = rect.left() + rect.width() * (step + 1) as f32 / steps as f32;
        painter.rect_filled(
            egui::Rect::from_x_y_ranges(x0..=x1, rect.y_range()),
            0.0,
            egui::Color32::from_rgb(r, g, b),
        );
    }
}

#[cfg(test)]
#[path = "lights_tests.rs"]
mod tests;
