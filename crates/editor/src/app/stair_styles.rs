//! Stair styles and undersides in the Floor Plan panel (Paul's 2026-12-25
//! ask): cards to pick how stairs are built (Residential, Industrial,
//! Concrete, Stone, Modern, Deck, or the Basic look of older stairs) and
//! what's under them and under ramps (Solid, Supports, Open, Add your own),
//! for the Stairs tool's new stairs and for the selected ones; and the
//! selected stairs' treads, risers and sides, each with its own material
//! from the shared material picker.
//!
//! A style sets its pieces' materials (bringing its library files into
//! the project), colours, nosing and railing look, as one undo step;
//! sizes and places stay as they are.

use axcenity_procedural::floor_plan::{Plan, Stair, StairPart, StairStyle, Underside};

use super::architectural_materials;
use super::plan_materials::{Finish, Row, material_row};
use super::stair_pictures;
use super::*;
use crate::viewport::floor_plan::PlanTool;
use crate::widgets::Tip;

/// The cards that pick a stair style: the one clicked.
pub(super) fn style_cards(ui: &mut egui::Ui, current: Option<StairStyle>) -> Option<StairStyle> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        for style in StairStyle::ALL {
            if stair_pictures::style_button(ui, current == Some(style), style)
                .tip(style.tip())
                .clicked()
            {
                picked = Some(style);
            }
        }
    });
    picked
}

/// The cards that pick what's under stairs drawn in `style` (or a ramp):
/// the one clicked.
pub(super) fn underside_cards(
    ui: &mut egui::Ui,
    current: Option<Underside>,
    style: StairStyle,
) -> Option<Underside> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        for underside in Underside::ALL {
            if stair_pictures::underside_button(ui, current == Some(underside), style, underside)
                .tip(underside.tip())
                .clicked()
            {
                picked = Some(underside);
            }
        }
    });
    picked
}

/// A row's title over its cards.
fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).strong());
}

/// The Stairs tool's Style and Underneath rows, for new stairs.
pub(super) fn new_stair_rows(
    ui: &mut egui::Ui,
    input: &mut crate::viewport::floor_plan::PlanInput,
) {
    heading(ui, "Style");
    if let Some(style) = style_cards(ui, Some(input.stair_style)) {
        input.stair_style = style;
        // Stair handles and railings at creation: the style's own railing
        // in the Railing row, which can still be changed.
        if let Some(railing) = style.railing() {
            input.stair_railing_style = axcenity_procedural::floor_plan::RailingStyle::of(Some(
                &Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "PlanRailingStyle".to_owned(),
                    item: railing.to_owned(),
                }),
            ));
        }
    }
    heading(ui, "Underneath");
    if let Some(underside) = underside_cards(ui, Some(input.stair_underside), input.stair_style) {
        input.stair_underside = underside;
    }
}

/// What a style or underside pick asks for.
/// The architectural materials a stairs row offers after the project's
/// most used: wood treads, painted boards and concrete.
const STAIR_BASICS: [&str; 5] = [
    "light_oak_planks",
    "stained_oak",
    "dark_walnut",
    "painted_satin_wood",
    "polished_concrete",
];

enum Ask {
    Style(StairStyle),
    Underside(Vec<InstanceId>, Underside),
    Supports,
}

impl EditorApp {
    /// The selected stairs' Style, Underneath and material rows, and the
    /// selected ramps' Underneath, in `plan`.
    pub(super) fn stair_look_rows(&mut self, ui: &mut egui::Ui, plan: InstanceId) {
        let Some(read) = Plan::of(&self.world, plan) else {
            return;
        };
        let stairs: Vec<&Stair> = read
            .stairs
            .iter()
            .filter(|s| self.selection.contains(&s.id))
            .collect();
        let ramps: Vec<InstanceId> = read
            .ramps
            .iter()
            .filter(|r| self.selection.contains(&r.id))
            .map(|r| r.id)
            .collect();
        let mut ask = None;
        if let Some(first) = stairs.first() {
            let style = stairs
                .iter()
                .all(|s| s.style == first.style)
                .then_some(first.style);
            let underside = stairs
                .iter()
                .all(|s| s.underside == first.underside)
                .then_some(first.underside);
            heading(ui, "Style");
            if let Some(style) = style_cards(ui, style) {
                ask = Some(Ask::Style(style));
            }
            heading(ui, "Underneath");
            let ids: Vec<InstanceId> = stairs.iter().map(|s| s.id).collect();
            if let Some(underside) = underside_cards(ui, underside, first.style) {
                ask = Some(Ask::Underside(ids.clone(), underside));
            }
            if underside == Some(Underside::Custom) && supports_button(ui) {
                ask = Some(Ask::Supports);
            }
            // Each piece's material, for the style the first one has.
            let parts = first.style.parts();
            for &part in parts {
                let (label, key, salt, current, paint): (
                    &str,
                    &'static str,
                    &'static str,
                    Option<Option<String>>,
                    axcenity_core::Color3,
                ) = match part {
                    StairPart::Treads => {
                        let label = if parts.len() == 1 { "Stairs" } else { "Treads" };
                        let all = stairs.iter().all(|s| s.variant == first.variant);
                        (
                            label,
                            "MaterialVariant",
                            "plan stair treads",
                            all.then(|| first.variant.clone()),
                            first.color,
                        )
                    }
                    StairPart::Risers => {
                        let all = stairs
                            .iter()
                            .all(|s| s.riser_variant == first.riser_variant);
                        (
                            "Risers",
                            "RiserMaterialVariant",
                            "plan stair risers",
                            all.then(|| first.riser_variant.clone()),
                            first.riser_color,
                        )
                    }
                    StairPart::Sides => {
                        let all = stairs.iter().all(|s| s.side_variant == first.side_variant);
                        (
                            "Sides",
                            "SideMaterialVariant",
                            "plan stair sides",
                            all.then(|| first.side_variant.clone()),
                            first.side_color,
                        )
                    }
                };
                let tip = match part {
                    StairPart::Treads => {
                        "Pick what the treads and landings are made of, drawn as pictured. Paint draws them in their Color."
                    }
                    StairPart::Risers => {
                        "Pick what the riser boards (or riser faces) are made of. Paint draws them in their RiserColor."
                    }
                    StairPart::Sides => {
                        "Pick what the sides are made of: the stringers, skirt boards, spine or core, and the supports under them. Paint draws them in their SideColor."
                    }
                };
                let row = Row {
                    label,
                    salt,
                    key,
                    paint,
                    basic: &STAIR_BASICS,
                    tip,
                };
                if let Some(finish) = material_row(self, ui, &row, current) {
                    self.set_stair_material(&ids, key, part, &finish);
                }
            }
        }
        if !ramps.is_empty() {
            let current = {
                let all: Vec<Underside> = ramps
                    .iter()
                    .filter_map(|&id| self.world.get(id))
                    .map(|i| Underside::of(i.property("Underside")))
                    .collect();
                all.first()
                    .copied()
                    .filter(|first| all.iter().all(|u| u == first))
            };
            heading(ui, "Under the ramp");
            if let Some(underside) = underside_cards(ui, current, StairStyle::Concrete) {
                ask = Some(Ask::Underside(ramps.clone(), underside));
            }
            if current == Some(Underside::Custom) && supports_button(ui) {
                ask = Some(Ask::Supports);
            }
        }
        match ask {
            Some(Ask::Style(style)) => {
                let ids: Vec<InstanceId> = stairs.iter().map(|s| s.id).collect();
                self.apply_stair_style(&ids, style);
            }
            Some(Ask::Underside(ids, underside)) => self.set_undersides(&ids, underside),
            Some(Ask::Supports) => self.pick_plan_tool(PlanTool::Column),
            None => {}
        }
    }

    /// What `style` sets on a stair, its library files brought into the
    /// project (a piece whose file can't be is painted instead).
    pub(super) fn stair_style_settings(&mut self, style: StairStyle) -> Vec<(&'static str, Value)> {
        let mut out = style.settings();
        out.extend(self.stair_style_files(style));
        if let Some(railing) = style.railing() {
            out.push((
                "RailingStyle",
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "PlanRailingStyle".to_owned(),
                    item: railing.to_owned(),
                }),
            ));
        }
        out
    }

    /// The library files `style` builds a stair's pieces of, brought into
    /// the project (a piece whose file can't be is painted instead): each
    /// piece's file, and white for a file drawn as pictured.
    pub(super) fn stair_style_files(&mut self, style: StairStyle) -> Vec<(&'static str, Value)> {
        let mut out = Vec::new();
        for file in style.files() {
            let path = file.file.and_then(|(stem, tinted)| {
                let entry = architectural_materials::entry(stem)?;
                let path = self.install_architectural_material(entry)?;
                Some((path, tinted))
            });
            let value = match &path {
                Some((path, _)) => path.clone(),
                None => String::new(),
            };
            out.push((file.key, Value::String(value)));
            // An untinted file is drawn as pictured.
            if let Some((_, false)) = path {
                out.retain(|(key, _)| *key != file.color);
                out.push((
                    file.color,
                    Value::Color3(axcenity_core::Color3::new(1.0, 1.0, 1.0)),
                ));
            }
        }
        out
    }

    /// Builds the stairs `ids` in `style`, as one undo step.
    pub(super) fn apply_stair_style(&mut self, ids: &[InstanceId], style: StairStyle) {
        if self.playing() || ids.is_empty() {
            return;
        }
        let settings = self.stair_style_settings(style);
        let edits: Vec<(InstanceId, Vec<Edit>)> = ids
            .iter()
            .filter_map(|&id| {
                let instance = self.world.get(id)?;
                let list: Vec<Edit> = settings
                    .iter()
                    // Only what it has (a railing look needs its railings'
                    // property), and only what changes.
                    .filter(|(name, value)| instance.property(name).is_some_and(|now| now != value))
                    .map(|(name, value)| Edit::Property(name, value.clone()))
                    .collect();
                (!list.is_empty()).then_some((id, list))
            })
            .collect();
        if edits.is_empty() {
            return;
        }
        self.change_many(
            Field::Property("Style"),
            format!("{} {}", style.name(), who(&self.world, ids, "Stairs")),
            edits,
        );
        self.history.seal();
        self.generate_frame();
    }

    /// Puts `underside` under the stairs and ramps `ids`, as one undo step.
    pub(super) fn set_undersides(&mut self, ids: &[InstanceId], underside: Underside) {
        if self.playing() || ids.is_empty() {
            return;
        }
        let value = Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "PlanUnderside".to_owned(),
            item: underside.name().to_owned(),
        });
        let edits: Vec<(InstanceId, Vec<Edit>)> = ids
            .iter()
            .filter_map(|&id| {
                let instance = self.world.get(id)?;
                let mut list = vec![Edit::Property("Underside", value.clone())];
                // Older open stairs said so with Solid off; this says it
                // now.
                if instance.property("Solid") == Some(&Value::Bool(false)) {
                    list.push(Edit::Property("Solid", Value::Bool(true)));
                }
                Some((id, list))
            })
            .collect();
        let label = format!(
            "{} Under {}",
            underside.label(),
            who(&self.world, ids, "Pieces")
        );
        self.change_many(Field::Property("Underside"), label, edits);
        self.history.seal();
        self.generate_frame();
    }

    /// Sets the stairs' `key` (a piece's material file) to `finish`, and
    /// its colour to white for a file (so it's drawn as pictured) or back
    /// to the style's paint, as one undo step.
    fn set_stair_material(
        &mut self,
        ids: &[InstanceId],
        key: &'static str,
        part: StairPart,
        finish: &Finish,
    ) {
        if let Finish::File(path) = finish {
            // A basic tile can offer one the project hasn't got yet.
            self.install_library_file(path);
        }
        let color_key = match part {
            StairPart::Treads => "Color",
            StairPart::Risers => "RiserColor",
            StairPart::Sides => "SideColor",
        };
        let edits: Vec<(InstanceId, Vec<Edit>)> = ids
            .iter()
            .filter_map(|&id| {
                let instance = self.world.get(id)?;
                let style = StairStyle::of(instance.property("Style"));
                let paint = style
                    .settings()
                    .into_iter()
                    .find(|(k, _)| *k == color_key)
                    .map(|(_, v)| v);
                let (file, color) = match finish {
                    Finish::File(path) => (
                        path.clone(),
                        Some(Value::Color3(axcenity_core::Color3::new(1.0, 1.0, 1.0))),
                    ),
                    Finish::Painted => (String::new(), paint),
                };
                let mut list = vec![Edit::Property(key, Value::String(file))];
                // A Basic stair keeps its own colour.
                if style != StairStyle::Basic
                    && let Some(color) = color
                {
                    list.push(Edit::Property(color_key, color));
                }
                Some((id, list))
            })
            .collect();
        if edits.is_empty() {
            return;
        }
        let what = match part {
            StairPart::Treads => "Treads",
            StairPart::Risers => "Risers",
            StairPart::Sides => "Sides",
        };
        let label = match finish {
            Finish::File(path) => format!(
                "{} {what}",
                super::material_picker::PickedMaterial::File(path.clone()).name()
            ),
            Finish::Painted => format!("Painted {what}"),
        };
        self.change_many(Field::Property(key), label, edits);
        self.history.seal();
        self.generate_frame();
    }
}

/// "Add Supports": the Column tool, to place your own under them.
fn supports_button(ui: &mut egui::Ui) -> bool {
    ui.button(theme::with_icon(icons::CYLINDER, "Add Supports"))
        .tip("Place your own posts under it with the Column tool: click under its sides or anywhere under it. A column with no Height of its own reaches up to the underside. Beams go under it with the Beam tool.")
        .clicked()
}

/// The name an undo step gives `ids`: the one's name, or how many.
fn who(world: &World, ids: &[InstanceId], many: &str) -> String {
    match ids {
        [one] => world
            .get(*one)
            .map_or(String::new(), |i| i.name().to_owned()),
        _ => format!("{} {many}", ids.len()),
    }
}

#[cfg(test)]
mod tests {
    use axcenity_core::{InstanceId, Value};
    use axcenity_render::glam::Vec2;

    use super::super::tests::inserted;
    use super::*;
    use crate::viewport::floor_plan::PlanAction;

    fn item(app: &EditorApp, id: InstanceId, name: &str) -> String {
        match app.world.get(id).and_then(|i| i.property(name)) {
            Some(Value::EnumItem(item)) => item.item.clone(),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn a_picked_style_sets_its_look_and_railing_style_in_one_step() {
        let mut app = EditorApp::new(None);
        let plan = inserted(&mut app, Insertable::FloorPlan, None);
        app.plan_action(PlanAction::AddStair {
            plan,
            start: Vec2::new(2.0, 2.0),
            end: Vec2::new(2.0, 10.0),
        });
        app.history.seal();
        let stair = app.selected.unwrap();
        let railing = item(&app, stair, "RailingStyle");
        app.apply_stair_style(&[stair], StairStyle::Industrial);
        assert_eq!(item(&app, stair, "Style"), "Industrial");
        // The railings thread's styles: Industrial stairs get pipe rails.
        assert_eq!(item(&app, stair, "RailingStyle"), "Pipe");
        assert_eq!(app.history.undo_label(), Some("Industrial Stairs"));
        app.undo();
        assert_eq!(item(&app, stair, "RailingStyle"), railing);
        assert_ne!(item(&app, stair, "Style"), "Industrial");
    }
}
