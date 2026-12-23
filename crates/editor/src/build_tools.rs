//! The building tools' options panel, modelled on F3X Building Tools: a
//! small panel floating at the top left of the viewport for the picked
//! tool, acting on every selected part (and the parts inside selected
//! Models).
//!
//! - **Move / Resize / Rotate**: the axes, directions or pivot (see
//!   `gizmo.rs`), and the step to snap to.
//! - **Transform**: the last selected part's Position, Rotation and Size to
//!   type in (a new Position moves the whole selection by as much), the
//!   axes and the pivot, and both steps.
//! - **Paint**: a palette of swatches and a color picker. Picking a color
//!   paints the selection; with this tool, clicking a part paints it.
//! - **Material**: the material, transparency, metalness, roughness and
//!   whether it casts a shadow.
//! - **Anchor**: switch `Anchored` for the selection (Enter toggles, as in
//!   F3X). Whether parts collide is in Properties, and the Create tab's
//!   Collision Groups.
//! - **Lighting**: add, change or remove a PointLight, SpotLight or
//!   RectLight in each selected part.
//! - **Emission**: a glow of any color (`EmissiveColor` and `Emission`),
//!   and particles: add a ParticleEmitter set up as one of the built-in
//!   types, remove them, or see a burst.
//! - **Angular**: copies of the last selected part at an angle, like
//!   Archimedes (see `angular.rs`); Enter or Extend places them.
//!
//! The panel only reads the world and returns [`ToolAction`]s; the app
//! applies each as one undo step. Values shown are the last selected part's.

use axcenity_core::{
    CFrame, ClassName, Color3, InstanceId, Material, ParticleType, Value, Vector3, World,
};
use axcenity_locale::{tr, tr_args, tr_key};
use axcenity_render::glam::Quat;
use axcenity_scene::{orientation_from_rotation, rotation_from_orientation};
use eframe::egui;

use crate::angular::AngularSettings;
use crate::gizmo::{Axis, Modes, MoveAxes, ResizeDirections, RotatePivot, Side, Snap, Tool};
use crate::theme::{self, icons};

/// The building tools' own settings, kept while the editor runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuildSettings {
    /// The Paint tool's color.
    pub paint_color: Color3,
    pub angular: AngularSettings,
    /// Which of the Material tool's sections is showing.
    pub material_section: MaterialSection,
    /// Which color family of prototype textures is showing.
    pub prototype_palette: usize,
}

/// The Material tool's sections.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MaterialSection {
    #[default]
    BuiltIn,
    Prototype,
    Custom,
}

impl Default for BuildSettings {
    fn default() -> Self {
        Self {
            paint_color: Color3::new(0.64, 0.64, 0.64),
            angular: AngularSettings::default(),
            material_section: MaterialSection::default(),
            prototype_palette: 0,
        }
    }
}

/// Something the panel asks the app to do to the selected parts.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolAction {
    /// Set a property on every selected part that has it.
    Set {
        property: &'static str,
        value: Value,
    },
    /// Put a new light of this class in each selected part without one.
    AddLight(ClassName),
    /// Take out the lights of this class in the selected parts.
    RemoveLights(ClassName),
    /// Set a property of every light of this class in the selected parts.
    SetLight {
        class: ClassName,
        property: &'static str,
        value: Value,
    },
    /// Place the Angular tool's copies of the last selected part.
    Extend,
    /// Put a ParticleEmitter set up as `kind` in each selected part.
    AddEmitter(ParticleType),
    /// Give off a burst from every emitter in the selected parts, to see it.
    Burst,
    /// Move every selected part by this much (the Transform panel's Position).
    MoveBy(Vector3),
    /// Draw the parts in a built-in material, leaving any material file.
    UseBuiltIn(Material),
    /// Draw the parts in a prototype texture (see `prototype.rs`).
    UsePrototype { palette: usize, number: usize },
    /// Draw the parts in the project's material file at `path`.
    UseMaterial { path: String, name: String },
    /// Open the New Custom Material window.
    NewCustomMaterial,
    /// Bring in a material file from anywhere on the computer.
    LoadMaterial,
    /// Toggle Edit Pivot mode on or off.
    ToggleEditPivot,
    /// Put the selected object's pivot back at its center.
    ResetPivot,
    /// Set `PivotOffset` directly on `target`.
    SetPivot { target: InstanceId, offset: CFrame },
}

/// What the panel shows: the world and the parts the tools act on.
pub struct PanelScene<'a> {
    pub world: &'a World,
    /// The parts, with the last selected one last.
    pub parts: &'a [InstanceId],
    /// The project's material files' paths.
    pub materials: &'a [String],
    /// The single selected BasePart or Model whose pivot can be edited.
    pub pivot_target: Option<InstanceId>,
    /// True while Edit Pivot mode is active.
    pub edit_pivot: bool,
}

impl PanelScene<'_> {
    fn last(&self) -> Option<&axcenity_core::Instance> {
        self.parts.last().and_then(|&id| self.world.get(id))
    }

    fn number(&self, property: &str) -> Option<f64> {
        self.last()?.property(property).and_then(Value::as_number)
    }

    fn color(&self, property: &str) -> Option<Color3> {
        self.last()?.property(property).and_then(Value::as_color3)
    }

    fn flag(&self, property: &str) -> Option<bool> {
        self.last()?.property(property).and_then(Value::as_bool)
    }

    /// How many of the parts have `property` set to true, and how many have it at all.
    fn count(&self, property: &str) -> (usize, usize) {
        let values: Vec<bool> = self
            .parts
            .iter()
            .filter_map(|&id| self.world.get(id)?.property(property)?.as_bool())
            .collect();
        (values.iter().filter(|on| **on).count(), values.len())
    }

    /// The first light of `class` in any of the parts.
    fn light(&self, class: ClassName) -> Option<&axcenity_core::Instance> {
        self.parts.iter().find_map(|&part| {
            self.world.get(part)?.children().iter().find_map(|&child| {
                self.world
                    .get(child)
                    .filter(|instance| instance.class() == class)
            })
        })
    }
}

/// Draws `tool`'s panel inside `ui`. Returns what it asks to be done.
pub fn panel(
    ui: &mut egui::Ui,
    tool: Tool,
    scene: &PanelScene,
    settings: &mut BuildSettings,
    modes: &mut Modes,
    snap: &mut Snap,
) -> Vec<ToolAction> {
    let mut actions = Vec::new();
    if scene.edit_pivot {
        edit_pivot_panel(ui, scene, snap, &mut actions);
        return actions;
    }
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(theme::with_icon(theme::tool_icon(tool), tool.label()))
                .family(theme::heading_family())
                .color(theme::palette(ui.ctx()).text_strong),
        );
        ui.weak(match scene.parts.len() {
            0 => tr("nothing selected").to_owned(),
            1 => tr("1 part").to_owned(),
            n => tr_args("{n} parts", &[("n", &n)]),
        });
    });
    ui.separator();
    match tool {
        Tool::Select => {}
        Tool::Move => {
            axes_choice(ui, modes);
            studs_step(ui, snap);
            pivot_controls(ui, scene, &mut actions);
        }
        Tool::Scale => {
            choice(
                ui,
                tr("Directions"),
                &mut modes.directions,
                &[
                    (
                        ResizeDirections::Normal,
                        tr("Normal"),
                        tr("Move the dragged face; the opposite one stays."),
                    ),
                    (
                        ResizeDirections::Both,
                        tr("Both"),
                        tr("Move both opposite faces; the center stays."),
                    ),
                ],
            );
            studs_step(ui, snap);
        }
        Tool::Rotate => {
            pivot_choice(ui, modes);
            turn_step(ui, snap);
            pivot_controls(ui, scene, &mut actions);
        }
        Tool::Transform => {
            transform(ui, scene, &mut actions);
            ui.separator();
            axes_choice(ui, modes);
            pivot_choice(ui, modes);
            studs_step(ui, snap);
            turn_step(ui, snap);
            pivot_controls(ui, scene, &mut actions);
        }
        Tool::Paint => paint(ui, scene, settings, &mut actions),
        Tool::Material => material(ui, scene, settings, &mut actions),
        Tool::Anchor => switch(
            ui,
            scene,
            tr("Anchored"),
            (
                tr("Anchor"),
                icons::ANCHOR,
                tr_key("{count} of {of} anchored"),
            ),
            (
                tr("Unanchor"),
                icons::ANCHOR_SIMPLE,
                tr("Unanchored parts fall and collide."),
            ),
            &mut actions,
        ),
        Tool::Lighting => {
            light(ui, scene, ClassName::PointLight, &mut actions);
            ui.separator();
            light(ui, scene, ClassName::SpotLight, &mut actions);
            ui.separator();
            light(ui, scene, ClassName::RectLight, &mut actions);
        }
        Tool::Emission => emission(ui, scene, &mut actions),
        Tool::Angular => angular(ui, scene, &mut settings.angular, &mut actions),
    }
    actions
}

fn angular(
    ui: &mut egui::Ui,
    scene: &PanelScene,
    settings: &mut AngularSettings,
    actions: &mut Vec<ToolAction>,
) {
    egui::Grid::new("angular tool")
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            ui.label(tr("Extend")).on_hover_text(tr(
                "The face of the part each copy goes against, on its own axes.",
            ));
            ui.horizontal(|ui| {
                for axis in [Axis::X, Axis::Y, Axis::Z] {
                    for (side, sign) in [(Side::Plus, "+"), (Side::Minus, "-")] {
                        let text = format!("{sign}{axis:?}");
                        if ui
                            .selectable_label(settings.extend == (axis, side), text)
                            .clicked()
                        {
                            settings.extend = (axis, side);
                        }
                    }
                }
            });
            ui.end_row();
            ui.label(tr("Bend around"))
                .on_hover_text(tr("The part's own axis the copies turn around."));
            ui.horizontal(|ui| {
                let bend = settings.bend_axis();
                for axis in [Axis::X, Axis::Y, Axis::Z] {
                    if axis == settings.extend.0 {
                        continue;
                    }
                    if ui
                        .selectable_label(bend == axis, format!("{axis:?}"))
                        .clicked()
                    {
                        settings.bend = axis;
                    }
                }
            });
            ui.end_row();
            ui.label(tr("Angle"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut settings.degrees)
                        .range(-180.0..=180.0)
                        .speed(0.5)
                        .max_decimals(2)
                        .suffix("°"),
                );
                if ui
                    .small_button(tr("Flip"))
                    .on_hover_text(tr("Bend the other way."))
                    .clicked()
                {
                    settings.degrees = -settings.degrees;
                }
            });
            ui.end_row();
            ui.label(tr("Copies"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut settings.count)
                        .range(1..=AngularSettings::MAX_COUNT)
                        .speed(0.2),
                );
                let close = settings.copies_to_close();
                if ui
                    .add_enabled(close.is_some(), egui::Button::new(tr("Close loop")).small())
                    .on_hover_text(tr("As many copies as close a full ring."))
                    .on_disabled_hover_text(tr(
                        "Pick an angle that divides 360°, such as 15° or 30°.",
                    ))
                    .clicked()
                    && let Some(close) = close
                {
                    settings.count = close;
                }
            });
            ui.end_row();
        });
    let can = scene
        .last()
        .is_some_and(|part| part.property("Size").is_some());
    if ui
        .add_enabled(can, egui::Button::new(theme::with_icon(icons::SPIRAL, tr("Extend"))))
        .on_hover_text(tr("Place the copies shown by the outline (Enter). The last copy is selected, so pressing again carries on."))
        .on_disabled_hover_text(tr("Select a part to extend."))
        .clicked()
    {
        actions.push(ToolAction::Extend);
    }
}

/// Compact Edit Pivot / Reset Pivot buttons inside the Move, Rotate and
/// Transform tool panels.
fn pivot_controls(ui: &mut egui::Ui, scene: &PanelScene, actions: &mut Vec<ToolAction>) {
    ui.separator();
    let has_target = scene.pivot_target.is_some();
    let has_custom = scene
        .pivot_target
        .and_then(|id| scene.world.get(id))
        .and_then(crate::gizmo::pivot_offset_of)
        .is_some();
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                has_target,
                egui::Button::new(theme::with_icon(icons::CROSSHAIR_SIMPLE, tr("Edit Pivot"))),
            )
            .on_hover_text(tr(
                "Move or angle the object's pivot without moving the object.",
            ))
            .clicked()
        {
            actions.push(ToolAction::ToggleEditPivot);
        }
        if ui
            .add_enabled(
                has_custom,
                egui::Button::new(theme::with_icon(
                    icons::ARROW_COUNTER_CLOCKWISE,
                    tr("Reset"),
                )),
            )
            .on_hover_text(tr("Put the pivot back at the center."))
            .clicked()
        {
            actions.push(ToolAction::ResetPivot);
        }
    });
}

/// The Edit Pivot options panel: drag or type the local offset and angle of
/// the selected object's pivot, snap it to common points, or reset it.
fn edit_pivot_panel(
    ui: &mut egui::Ui,
    scene: &PanelScene,
    snap: &mut Snap,
    actions: &mut Vec<ToolAction>,
) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(theme::with_icon(icons::CROSSHAIR_SIMPLE, tr("Edit Pivot")))
                .family(theme::heading_family())
                .color(theme::palette(ui.ctx()).text_strong),
        );
        let subtitle = scene
            .pivot_target
            .and_then(|id| scene.world.get(id))
            .map_or(tr("select a Part or Model"), |i| i.name());
        ui.weak(subtitle);
    });
    ui.separator();
    let Some(target) = scene.pivot_target else {
        ui.weak(tr(
            "Select one Part or Model to move or rotate its pivot point.",
        ));
        if ui.button(tr("Done")).clicked() {
            actions.push(ToolAction::ToggleEditPivot);
        }
        return;
    };
    let Some(instance) = scene.world.get(target) else {
        return;
    };
    let cf = match instance.property("PivotOffset") {
        Some(Value::CFrame(cf)) => *cf,
        _ => CFrame::IDENTITY,
    };
    let mut offset = cf.position;
    let start_rot = Quat::from_array(cf.rotation);
    let start_rot = if start_rot.length_squared() > 1e-8 {
        start_rot.normalize()
    } else {
        Quat::IDENTITY
    };
    let mut angle = orientation_from_rotation(start_rot);
    let orig_offset = offset;
    let orig_angle = angle;
    egui::Grid::new("edit pivot numbers")
        .num_columns(4)
        .spacing([4.0, 4.0])
        .show(ui, |ui| {
            ui.label(tr("Offset"));
            for (axis, value) in [
                ("X", &mut offset.x),
                ("Y", &mut offset.y),
                ("Z", &mut offset.z),
            ] {
                ui.add_sized(
                    [62.0, 20.0],
                    axcenity_editor_kit::lengths::drag(
                        egui::DragValue::new(value)
                            .speed(0.05)
                            .max_decimals(3)
                            .prefix(format!("{axis} ")),
                    ),
                );
            }
            ui.end_row();
            ui.label(tr("Angle"));
            for (axis, value) in [
                ("X", &mut angle.x),
                ("Y", &mut angle.y),
                ("Z", &mut angle.z),
            ] {
                ui.add_sized(
                    [62.0, 20.0],
                    egui::DragValue::new(value)
                        .speed(0.5)
                        .max_decimals(2)
                        .prefix(format!("{axis} "))
                        .suffix("°"),
                );
            }
            ui.end_row();
        });
    if offset != orig_offset || angle != orig_angle {
        let rot = if angle != orig_angle {
            rotation_from_orientation(angle)
        } else {
            start_rot
        };
        let next = CFrame {
            position: offset,
            rotation: rot.normalize().to_array(),
        };
        actions.push(ToolAction::SetPivot {
            target,
            offset: if next.is_identity() {
                CFrame::IDENTITY
            } else {
                next
            },
        });
    }
    if let Some(size) = instance.property("Size").and_then(Value::as_vector3) {
        ui.horizontal(|ui| {
            ui.label(tr("Place"));
            if ui
                .small_button(tr("Center"))
                .on_hover_text(tr("Center the pivot offset (keeps angle)."))
                .clicked()
            {
                actions.push(ToolAction::SetPivot {
                    target,
                    offset: CFrame {
                        position: Vector3::new(0.0, 0.0, 0.0),
                        rotation: start_rot.to_array(),
                    },
                });
            }
            if ui
                .small_button(tr("Bottom"))
                .on_hover_text(tr("Place pivot on the bottom face."))
                .clicked()
            {
                actions.push(ToolAction::SetPivot {
                    target,
                    offset: CFrame {
                        position: Vector3::new(0.0, -size.y * 0.5, 0.0),
                        rotation: start_rot.to_array(),
                    },
                });
            }
            if ui
                .small_button(tr("Top"))
                .on_hover_text(tr("Place pivot on the top face."))
                .clicked()
            {
                actions.push(ToolAction::SetPivot {
                    target,
                    offset: CFrame {
                        position: Vector3::new(0.0, size.y * 0.5, 0.0),
                        rotation: start_rot.to_array(),
                    },
                });
            }
        });
    }
    studs_step(ui, snap);
    turn_step(ui, snap);
    ui.separator();
    ui.horizontal(|ui| {
        if ui
            .button(theme::with_icon(
                icons::ARROW_COUNTER_CLOCKWISE,
                tr("Reset"),
            ))
            .on_hover_text(tr("Reset both pivot position and angle to the center."))
            .clicked()
        {
            actions.push(ToolAction::ResetPivot);
        }
        let palette = theme::palette(ui.ctx());
        if ui
            .add(crate::widgets::button(
                crate::widgets::Role::Primary,
                None,
                tr("Done"),
                &palette,
            ))
            .clicked()
        {
            actions.push(ToolAction::ToggleEditPivot);
        }
    });
}

/// The Transform panel's numbers: the last selected part's Position,
/// Rotation (its Orientation, in degrees) and Size, each X, Y and Z.
fn transform(ui: &mut egui::Ui, scene: &PanelScene, actions: &mut Vec<ToolAction>) {
    if !needs_parts(ui, scene) {
        return;
    }
    let vector = |name| scene.last()?.property(name).and_then(Value::as_vector3);
    let rows: [(&str, &'static str, &str, f64); 3] = [
        ("Position", "Position", "", 0.05),
        ("Rotation", "Orientation", "°", 0.5),
        ("Size", "Size", "", 0.05),
    ];
    egui::Grid::new("transform numbers")
        .num_columns(4)
        .spacing([4.0, 4.0])
        .show(ui, |ui| {
            for (label, property, suffix, speed) in rows {
                let Some(before) = vector(property) else {
                    continue;
                };
                ui.label(label);
                let mut after = before;
                for (axis, value) in [
                    ("X", &mut after.x),
                    ("Y", &mut after.y),
                    ("Z", &mut after.z),
                ] {
                    let mut drag = egui::DragValue::new(value)
                        .speed(speed)
                        .max_decimals(3)
                        .prefix(format!("{axis} "))
                        .suffix(suffix);
                    if property == "Size" {
                        drag = drag.range(crate::properties::MIN_SIZE..=f32::MAX);
                    }
                    if property != "Orientation" {
                        drag = axcenity_editor_kit::lengths::drag(drag);
                    }
                    ui.add_sized([62.0, 20.0], drag);
                }
                ui.end_row();
                if after != before {
                    actions.push(if property == "Position" {
                        ToolAction::MoveBy(Vector3::new(
                            after.x - before.x,
                            after.y - before.y,
                            after.z - before.z,
                        ))
                    } else {
                        ToolAction::Set {
                            property,
                            value: Value::Vector3(after),
                        }
                    });
                }
            }
        });
    if scene.parts.len() > 1 {
        ui.weak(tr(
            "The last selected part's numbers. A new Position moves them all.",
        ));
    }
}

/// Which way the Move handles point.
fn axes_choice(ui: &mut egui::Ui, modes: &mut Modes) {
    choice(
        ui,
        tr("Axes"),
        &mut modes.axes,
        &[
            (
                MoveAxes::Global,
                tr("Global"),
                tr("The world's axes, from the middle of the selection."),
            ),
            (
                MoveAxes::Local,
                tr("Local"),
                tr("Each part moves along its own axes."),
            ),
            (
                MoveAxes::Last,
                tr("Last"),
                tr("Every part moves along the last selected part's axes."),
            ),
        ],
    );
}

/// What the Rotate rings turn parts around.
fn pivot_choice(ui: &mut egui::Ui, modes: &mut Modes) {
    choice(
        ui,
        tr("Pivot"),
        &mut modes.pivot,
        &[
            (
                RotatePivot::Center,
                tr("Center"),
                tr("Around the middle of the selection, on the world's axes."),
            ),
            (
                RotatePivot::Local,
                tr("Local"),
                tr("Each part around its own center and axes."),
            ),
            (
                RotatePivot::Last,
                tr("Last"),
                tr("Around the last selected part's center and axes."),
            ),
        ],
    );
}

/// The rotate snapping step.
fn turn_step(ui: &mut egui::Ui, snap: &mut Snap) {
    ui.horizontal(|ui| {
        ui.checkbox(&mut snap.rotate_on, tr("Turn"));
        ui.add_enabled(
            snap.rotate_on,
            egui::DragValue::new(&mut snap.rotate_step)
                .range(Snap::MIN_ROTATE_STEP..=180.0)
                .speed(0.5)
                .suffix("°"),
        );
    });
}

/// A row of buttons picking one of `options`.
fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut T,
    options: &[(T, &str, &str)],
) {
    ui.horizontal(|ui| {
        ui.label(label);
        for &(option, text, hover) in options {
            if ui
                .selectable_label(*value == option, text)
                .on_hover_text(hover)
                .clicked()
            {
                *value = option;
            }
        }
    });
}

fn studs_step(ui: &mut egui::Ui, snap: &mut Snap) {
    ui.horizontal(|ui| {
        ui.checkbox(&mut snap.move_on, tr("Increment"));
        ui.add_enabled(
            snap.move_on,
            axcenity_editor_kit::lengths::drag(
                egui::DragValue::new(&mut snap.move_step)
                    .range(Snap::MIN_MOVE_STEP..=1000.0)
                    .speed(0.05)
                    .max_decimals(3)
                    .suffix(axcenity_editor_kit::lengths::box_suffix()),
            ),
        );
    });
}

fn needs_parts(ui: &mut egui::Ui, scene: &PanelScene) -> bool {
    if scene.parts.is_empty() {
        ui.weak(tr("Select parts to change them."));
        return false;
    }
    true
}

fn paint(
    ui: &mut egui::Ui,
    scene: &PanelScene,
    settings: &mut BuildSettings,
    actions: &mut Vec<ToolAction>,
) {
    let mut picked = None;
    let mut chosen = to_bytes(settings.paint_color);
    if crate::color_palette::swatches(ui, &mut chosen) {
        picked = Some(from_bytes(chosen));
    }
    ui.horizontal(|ui| {
        let mut bytes = to_bytes(settings.paint_color);
        if crate::color_palette::edit_srgb(ui, &mut bytes).changed() {
            picked = Some(from_bytes(bytes));
        }
        ui.label(tr("Custom"));
        if ui
            .add_enabled(
                !scene.parts.is_empty(),
                egui::Button::new(tr("Paint selection")),
            )
            .clicked()
        {
            actions.push(ToolAction::Set {
                property: "Color",
                value: Value::Color3(settings.paint_color),
            });
        }
    });
    if let Some(color) = picked {
        settings.paint_color = color;
        if !scene.parts.is_empty() {
            actions.push(ToolAction::Set {
                property: "Color",
                value: Value::Color3(color),
            });
        }
    }
    ui.weak(tr("Click a part to paint it."));
}

/// A material's name for people: `SmoothPlastic` as "Smooth Plastic".
fn material_label(material: Material) -> String {
    let mut label = String::new();
    for (i, letter) in material.as_str().char_indices() {
        if i > 0 && letter.is_uppercase() {
            label.push(' ');
        }
        label.push(letter);
    }
    label
}

/// How many thumbnails fit across the tool's panel.
const PROTOTYPE_COLUMNS: usize = 5;
const PROTOTYPE_TILE: f32 = 40.0;

fn built_in_materials(
    ui: &mut egui::Ui,
    current: Option<Material>,
    variant: &str,
    actions: &mut Vec<ToolAction>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        for material in Material::ALL {
            // A material file hides the built-in material under it.
            let picked = variant.is_empty() && current == Some(material);
            if ui
                .selectable_label(picked, material_label(material))
                .clicked()
            {
                actions.push(ToolAction::UseBuiltIn(material));
            }
        }
    });
}

fn prototype_materials(
    ui: &mut egui::Ui,
    settings: &mut BuildSettings,
    variant: &str,
    actions: &mut Vec<ToolAction>,
) {
    use crate::prototype;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        for (i, name) in prototype::PALETTES.iter().enumerate() {
            if ui
                .selectable_label(settings.prototype_palette == i, *name)
                .clicked()
            {
                settings.prototype_palette = i;
            }
        }
    });
    let palette = settings.prototype_palette;
    let mut budget = 1;
    egui::Grid::new("prototype textures")
        .spacing([4.0, 4.0])
        .show(ui, |ui| {
            ui.spacing_mut().button_padding = egui::Vec2::splat(2.0);
            for number in 1..=prototype::COUNT {
                let picked = variant == prototype::material_path(palette, number);
                let thumbnail = prototype::thumbnail(ui.ctx(), palette, number, &mut budget);
                let size = egui::Vec2::splat(PROTOTYPE_TILE);
                let response = match thumbnail {
                    Some(id) => ui.add(
                        egui::Button::image(egui::Image::new((id, size)))
                            .selected(picked)
                            .corner_radius(0),
                    ),
                    None => ui.add_sized(size, egui::Button::new(number.to_string())),
                };
                if response
                    .on_hover_text(prototype::name(palette, number))
                    .clicked()
                {
                    actions.push(ToolAction::UsePrototype { palette, number });
                }
                if number % PROTOTYPE_COLUMNS == 0 {
                    ui.end_row();
                }
            }
        });
    ui.weak(tr("Kenney's prototype textures (CC0)."));
}

fn custom_materials(
    ui: &mut egui::Ui,
    scene: &PanelScene,
    variant: &str,
    actions: &mut Vec<ToolAction>,
) {
    ui.horizontal(|ui| {
        if ui
            .button(tr("New…"))
            .on_hover_text(tr(
                "Make a material from albedo, normal and roughness images.",
            ))
            .clicked()
        {
            actions.push(ToolAction::NewCustomMaterial);
        }
        if ui
            .button(tr("Load…"))
            .on_hover_text(tr(
                "Bring in a material file from anywhere on this computer.",
            ))
            .clicked()
        {
            actions.push(ToolAction::LoadMaterial);
        }
    });
    let customs = || {
        scene
            .materials
            .iter()
            .filter(|path| !path.contains("/prototype/"))
    };
    if customs().next().is_none() {
        ui.weak(tr("This project has no custom materials yet."));
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("custom materials")
        .max_height(160.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for path in customs() {
                let name = crate::asset_browser::display_name(path);
                if ui
                    .selectable_label(path == variant, &name)
                    .on_hover_text(path)
                    .clicked()
                {
                    actions.push(ToolAction::UseMaterial {
                        path: path.clone(),
                        name,
                    });
                }
            }
        });
}

fn material(
    ui: &mut egui::Ui,
    scene: &PanelScene,
    settings: &mut BuildSettings,
    actions: &mut Vec<ToolAction>,
) {
    if !needs_parts(ui, scene) {
        return;
    }
    let last = scene.last();
    let current = last
        .and_then(|part| part.property("Material"))
        .and_then(Value::as_material);
    let variant = last
        .and_then(|part| part.property("MaterialVariant"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    if current.is_some() {
        ui.horizontal(|ui| {
            for (section, name) in [
                (MaterialSection::BuiltIn, "Built-in"),
                (MaterialSection::Prototype, "Prototype"),
                (MaterialSection::Custom, "Custom"),
            ] {
                ui.selectable_value(&mut settings.material_section, section, name);
            }
        });
        ui.separator();
        match settings.material_section {
            MaterialSection::BuiltIn => built_in_materials(ui, current, &variant, actions),
            MaterialSection::Prototype => prototype_materials(ui, settings, &variant, actions),
            MaterialSection::Custom => custom_materials(ui, scene, &variant, actions),
        }
        ui.separator();
    }
    egui::Grid::new("material tool")
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            for (property, label) in [
                ("Transparency", "Transparency"),
                ("Metalness", "Metalness"),
                ("Roughness", "Roughness"),
            ] {
                let Some(mut value) = scene.number(property) else {
                    continue;
                };
                ui.label(label);
                if ui
                    .add(egui::Slider::new(&mut value, 0.0..=1.0).max_decimals(2))
                    .changed()
                {
                    actions.push(ToolAction::Set {
                        property,
                        value: Value::Number(value),
                    });
                }
                ui.end_row();
            }
            if let Some(mut casts) = scene.flag("CastShadow") {
                ui.label(tr("Shadow"));
                if ui.checkbox(&mut casts, tr("Casts a shadow")).changed() {
                    actions.push(ToolAction::Set {
                        property: "CastShadow",
                        value: Value::Bool(casts),
                    });
                }
                ui.end_row();
            }
        });
}

/// A yes/no property's panel: how many parts have it on, and buttons to
/// switch it on or off for them all.
fn switch(
    ui: &mut egui::Ui,
    scene: &PanelScene,
    property: &'static str,
    on: (&str, &str, &str),
    off: (&str, &str, &str),
    actions: &mut Vec<ToolAction>,
) {
    if !needs_parts(ui, scene) {
        return;
    }
    let (count, of) = scene.count(property);
    ui.label(tr_args(on.2, &[("count", &count), ("of", &of)]));
    ui.horizontal(|ui| {
        if ui
            .selectable_label(of > 0 && count == of, theme::with_icon(on.1, on.0))
            .clicked()
        {
            actions.push(ToolAction::Set {
                property,
                value: Value::Bool(true),
            });
        }
        if ui
            .selectable_label(of > 0 && count == 0, theme::with_icon(off.1, off.0))
            .on_hover_text(off.2)
            .clicked()
        {
            actions.push(ToolAction::Set {
                property,
                value: Value::Bool(false),
            });
        }
    });
    ui.weak(tr("Enter switches them all."));
}

fn light(ui: &mut egui::Ui, scene: &PanelScene, class: ClassName, actions: &mut Vec<ToolAction>) {
    let icon = theme::class_icon(class);
    let Some(light) = scene.light(class) else {
        ui.horizontal(|ui| {
            ui.label(theme::with_icon(icon, class.as_str()));
            if ui
                .add_enabled(!scene.parts.is_empty(), egui::Button::new(tr("Add")))
                .on_hover_text(tr_args(
                    "Put a {class} in each selected part.",
                    &[("class", &class)],
                ))
                .on_disabled_hover_text(tr("Select parts to light."))
                .clicked()
            {
                actions.push(ToolAction::AddLight(class));
            }
        });
        return;
    };
    ui.horizontal(|ui| {
        ui.label(theme::with_icon(icon, class.as_str()));
        if ui.button(tr("Add to all")).clicked() {
            actions.push(ToolAction::AddLight(class));
        }
        if ui
            .button(theme::with_icon(icons::TRASH, tr("Remove")))
            .clicked()
        {
            actions.push(ToolAction::RemoveLights(class));
        }
    });
    let number = |name| light.property(name).and_then(Value::as_number);
    let mut set = |property, value| {
        actions.push(ToolAction::SetLight {
            class,
            property,
            value,
        })
    };
    egui::Grid::new(("light tool", class.as_str()))
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            if let Some(color) = light.property("Color").and_then(Value::as_color3) {
                ui.label(tr("Color"));
                let mut bytes = to_bytes(color);
                if crate::color_palette::edit_srgb(ui, &mut bytes).changed() {
                    set("Color", Value::Color3(from_bytes(bytes)));
                }
                ui.end_row();
            }
            for (property, range) in [
                ("Brightness", 0.0..=10.0),
                ("Range", 0.0..=60.0),
                ("Angle", 1.0..=179.0),
                ("Width", 0.0..=40.0),
                ("Height", 0.0..=40.0),
            ] {
                let Some(mut value) = number(property) else {
                    continue;
                };
                ui.label(property);
                if ui.add(egui::Slider::new(&mut value, range)).changed() {
                    set(property, Value::Number(value));
                }
                ui.end_row();
            }
        });
}

fn emission(ui: &mut egui::Ui, scene: &PanelScene, actions: &mut Vec<ToolAction>) {
    if !needs_parts(ui, scene) {
        return;
    }
    glow(ui, scene, actions);
    ui.separator();
    ui.label(theme::with_icon(
        theme::class_icon(ClassName::ParticleEmitter),
        tr("Particles"),
    ));
    ui.horizontal_wrapped(|ui| {
        for kind in ParticleType::ALL {
            if ui
                .button(kind.as_str())
                .on_hover_text(format!(
                    "Put a ParticleEmitter set up as {} in each selected part.",
                    kind.as_str().to_lowercase()
                ))
                .clicked()
            {
                actions.push(ToolAction::AddEmitter(kind));
            }
        }
    });
    let emitters = lights_in(scene.world, scene.parts, ClassName::ParticleEmitter).len();
    if emitters > 0 {
        ui.horizontal(|ui| {
            ui.weak(match emitters {
                1 => "1 emitter".to_owned(),
                n => tr_args("{n} emitters", &[("n", &n)]),
            });
            if ui
                .button(tr("Burst"))
                .on_hover_text(tr("Give off 20 particles from each, to see them."))
                .clicked()
            {
                actions.push(ToolAction::Burst);
            }
            if ui
                .button(theme::with_icon(icons::TRASH, tr("Remove")))
                .clicked()
            {
                actions.push(ToolAction::RemoveLights(ClassName::ParticleEmitter));
            }
        });
        ui.weak(tr("Fine-tune them in Properties."));
    }
}

/// The glow half of the Emission tool.
fn glow(ui: &mut egui::Ui, scene: &PanelScene, actions: &mut Vec<ToolAction>) {
    let (Some(color), Some(mut strength)) =
        (scene.color("EmissiveColor"), scene.number("Emission"))
    else {
        ui.weak(tr(
            "Only Parts can glow. MeshParts glow through their textures.",
        ));
        return;
    };
    egui::Grid::new("emission tool")
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            ui.label(tr("Color"));
            let mut bytes = to_bytes(color);
            if crate::color_palette::edit_srgb(ui, &mut bytes).changed() {
                actions.push(ToolAction::Set {
                    property: "EmissiveColor",
                    value: Value::Color3(from_bytes(bytes)),
                });
            }
            ui.end_row();
            ui.label(tr("Strength"));
            if ui
                .add(egui::Slider::new(&mut strength, 0.0..=10.0).max_decimals(2))
                .on_hover_text(tr(
                    "0 is no glow. Above 1 it blooms (with bloom on in Lighting).",
                ))
                .changed()
            {
                actions.push(ToolAction::Set {
                    property: "Emission",
                    value: Value::Number(strength),
                });
            }
            ui.end_row();
        });
    if ui.button(tr("No glow")).clicked() {
        actions.push(ToolAction::Set {
            property: "Emission",
            value: Value::Number(0.0),
        });
    }
}

/// A ParticleEmitter's properties for a built-in look: `kind`'s picture,
/// with colors, sizes and motion to suit it.
pub fn particle_preset(kind: ParticleType) -> Vec<(&'static str, Value)> {
    let number = |value: f64| Value::Number(value);
    let color = |r: f32, g: f32, b: f32| Value::Color3(Color3::new(r, g, b));
    let vector = |x: f32, y: f32, z: f32| Value::Vector3(Vector3::new(x, y, z));
    let mut properties = vec![("ParticleType", Value::ParticleType(kind))];
    properties.extend(match kind {
        ParticleType::Circle => vec![
            ("Rate", number(15.0)),
            ("Lifetime", number(2.0)),
            ("Speed", number(3.0)),
            ("SpreadAngle", number(40.0)),
            ("Size", number(0.6)),
            ("SizeEnd", number(0.2)),
            ("Color", color(1.0, 1.0, 1.0)),
            ("ColorEnd", color(0.6, 0.8, 1.0)),
        ],
        ParticleType::Spark => vec![
            ("Rate", number(30.0)),
            ("Lifetime", number(0.8)),
            ("Speed", number(15.0)),
            ("SpreadAngle", number(70.0)),
            ("Acceleration", vector(0.0, -40.0, 0.0)),
            ("Size", number(0.4)),
            ("SizeEnd", number(0.1)),
            ("Color", color(1.0, 0.85, 0.4)),
            ("ColorEnd", color(1.0, 0.4, 0.1)),
            ("LightEmission", number(1.0)),
            ("Brightness", number(3.0)),
        ],
        ParticleType::Smoke => vec![
            ("Rate", number(8.0)),
            ("Lifetime", number(4.0)),
            ("Speed", number(2.0)),
            ("SpreadAngle", number(25.0)),
            ("Drag", number(0.5)),
            ("Size", number(1.5)),
            ("SizeEnd", number(5.0)),
            ("Color", color(0.55, 0.55, 0.55)),
            ("ColorEnd", color(0.35, 0.35, 0.35)),
            ("Transparency", number(0.4)),
            ("RotSpeed", number(20.0)),
        ],
        ParticleType::Fire => vec![
            ("Rate", number(40.0)),
            ("Lifetime", number(1.0)),
            ("Speed", number(3.0)),
            ("SpreadAngle", number(20.0)),
            ("Acceleration", vector(0.0, 6.0, 0.0)),
            ("Size", number(2.0)),
            ("SizeEnd", number(0.5)),
            ("Color", color(1.0, 0.75, 0.25)),
            ("ColorEnd", color(0.9, 0.15, 0.05)),
            ("LightEmission", number(1.0)),
            ("Brightness", number(2.0)),
        ],
        ParticleType::Star => vec![
            ("Rate", number(6.0)),
            ("Lifetime", number(3.0)),
            ("Speed", number(2.0)),
            ("SpreadAngle", number(90.0)),
            ("Size", number(0.8)),
            ("SizeEnd", number(0.8)),
            ("Color", color(1.0, 1.0, 0.8)),
            ("ColorEnd", color(1.0, 0.85, 0.3)),
            ("RotSpeed", number(90.0)),
            ("LightEmission", number(0.7)),
            ("Brightness", number(1.5)),
        ],
        ParticleType::Magic => vec![
            ("Rate", number(25.0)),
            ("Lifetime", number(1.5)),
            ("Speed", number(1.5)),
            ("SpreadAngle", number(360.0)),
            ("Size", number(0.7)),
            ("SizeEnd", number(0.0)),
            ("Color", color(0.75, 0.4, 1.0)),
            ("ColorEnd", color(0.3, 0.9, 1.0)),
            ("RotSpeed", number(45.0)),
            ("LightEmission", number(1.0)),
            ("Brightness", number(2.0)),
        ],
    });
    properties
}

fn to_bytes(color: Color3) -> [u8; 3] {
    [color.r, color.g, color.b].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn from_bytes(bytes: [u8; 3]) -> Color3 {
    let [r, g, b] = bytes.map(|b| b as f32 / 255.0);
    Color3::new(r, g, b)
}

/// The light Instances of `class` directly inside `parts`.
pub fn lights_in(world: &World, parts: &[InstanceId], class: ClassName) -> Vec<InstanceId> {
    parts
        .iter()
        .filter_map(|&part| world.get(part))
        .flat_map(|part| part.children().iter().copied())
        .filter(|&child| world.get(child).is_some_and(|c| c.class() == class))
        .collect()
}

/// The undo step's name for setting `property` on `count` parts, the last
/// called `name`, such as "Paint Pad" or "Anchor 3 parts".
pub fn step_label(property: &str, value: &Value, count: usize, name: &str) -> String {
    let verb = match (property, value) {
        ("Color", _) => "Paint",
        ("Anchored", Value::Bool(true)) => "Anchor",
        ("Anchored", _) => "Unanchor",
        ("CanCollide", Value::Bool(true)) => "Make solid",
        ("CanCollide", _) => "Make passable",
        ("Emission" | "EmissiveColor", _) => "Change glow of",
        _ => return what(&format!("Change {property} of"), count, name),
    };
    what(verb, count, name)
}

fn what(verb: &str, count: usize, name: &str) -> String {
    match count {
        1 => format!("{verb} {name}"),
        n => format!("{verb} {n} parts"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_round_trip_through_bytes() {
        for rgb in crate::color_palette::PRESETS {
            assert_eq!(to_bytes(from_bytes(rgb)), rgb);
        }
    }

    #[test]
    fn steps_are_named_like_f3x_actions() {
        let yes = Value::Bool(true);
        assert_eq!(step_label("Color", &yes, 1, "Pad"), "Paint Pad");
        assert_eq!(step_label("Anchored", &yes, 3, "Pad"), "Anchor 3 parts");
        assert_eq!(
            step_label("Anchored", &Value::Bool(false), 1, "Pad"),
            "Unanchor Pad"
        );
        assert_eq!(
            step_label("Transparency", &Value::Number(0.5), 2, "Pad"),
            "Change Transparency of 2 parts"
        );
    }

    #[test]
    fn the_material_tool_lists_built_in_prototype_and_custom_materials_and_fits_its_panel() {
        let mut world = World::new();
        let part = world.create(ClassName::Part).unwrap();
        let workspace = world.workspace();
        world.set_parent(part, Some(workspace)).unwrap();
        let materials = [
            "assets/materials/Bricks.material.json".to_owned(),
            "assets/materials/prototype/Dark 01.material.json".to_owned(),
        ];
        let draw = |ctx: &egui::Context, section| {
            let mut settings = BuildSettings {
                material_section: section,
                ..Default::default()
            };
            let (mut modes, mut snap) = (Modes::default(), Snap::default());
            egui::Area::new(egui::Id::new("panel"))
                .fixed_pos(egui::pos2(10.0, 10.0))
                .show(ctx, |ui| {
                    ui.set_max_width(260.0);
                    let scene = PanelScene {
                        world: &world,
                        parts: &[part],
                        materials: &materials,
                        pivot_target: Some(part),
                        edit_pivot: false,
                    };
                    panel(
                        ui,
                        Tool::Material,
                        &scene,
                        &mut settings,
                        &mut modes,
                        &mut snap,
                    );
                })
                .response
                .rect
        };
        let ctx = crate::theme::test_context();
        for section in [
            MaterialSection::BuiltIn,
            MaterialSection::Prototype,
            MaterialSection::Custom,
        ] {
            let mut width = 0.0;
            for _ in 0..3 {
                let _ = crate::theme::run(&ctx, Default::default(), |ui| {
                    let ctx = &ui.ctx().clone();
                    width = draw(ctx, section).width();
                });
            }
            assert!(width <= 262.0, "{section:?} is {width} wide");
        }
        if let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            for (section, name) in [
                (MaterialSection::BuiltIn, "built-in"),
                (MaterialSection::Prototype, "prototype"),
                (MaterialSection::Custom, "custom"),
            ] {
                let path =
                    std::path::PathBuf::from(&snapshots).join(format!("material-tool-{name}.png"));
                crate::snapshot::snapshot(
                    &path,
                    egui::vec2(300.0, 420.0),
                    vec![Vec::new(); 20],
                    |ctx| {
                        draw(ctx, section);
                    },
                );
            }
        }
    }

    #[test]
    fn every_tool_panel_draws() {
        let mut world = World::new();
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        let light = world.create(ClassName::SpotLight).unwrap();
        world.set_parent(light, Some(part)).unwrap();
        let ctx = theme::test_context();
        let mut settings = BuildSettings::default();
        let mut modes = Modes::default();
        let mut snap = Snap::default();
        let _ = crate::theme::run(&ctx, Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                for tool in Tool::ALL {
                    let scene = PanelScene {
                        world: &world,
                        parts: &[part],
                        materials: &[],
                        pivot_target: Some(part),
                        edit_pivot: false,
                    };
                    let actions = panel(ui, tool, &scene, &mut settings, &mut modes, &mut snap);
                    assert!(actions.is_empty());
                }
            });
        });
        assert_eq!(lights_in(&world, &[part], ClassName::SpotLight), [light]);
        // Every preset only sets properties an emitter has.
        let emitter = world.create(ClassName::ParticleEmitter).unwrap();
        for kind in ParticleType::ALL {
            for (property, value) in particle_preset(kind) {
                world.set_property(emitter, property, value).unwrap();
            }
        }
        assert!(lights_in(&world, &[part], ClassName::PointLight).is_empty());
    }
}
