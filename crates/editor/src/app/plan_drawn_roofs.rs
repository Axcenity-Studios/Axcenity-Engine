//! Drawn roofs in the Floor Plan panel (Paul 2026-12-25: draw your own
//! roof of any type onto a structure, as in the Sims): the Roof step's
//! Draw Roof tool picks its roof type from pictures; a roof the tool
//! draws (`PlanAction::AddRoof`) is a PlanRoof with an `Outline`, in the
//! house's first roof's look; and Draw It By Hand turns the automatic
//! roof (over the walls or its rooms) into drawn ones with the same
//! outlines, each one undo step.

use axcenity_core::{EnumItem, Value};
use axcenity_procedural::floor_plan::{
    Layout, MANSARD_PITCH, Plan, RoofShape, drawn_outline, outline_text,
};
use axcenity_render::glam::Vec2;

use super::*;
use crate::viewport::floor_plan::PlanInput;
use crate::widgets::Tip;

/// What a drawn roof doesn't take from the house's first roof: its own
/// shape and outline, and what follows from them.
const OWN: [&str; 7] = [
    "Shape",
    "Outline",
    "Base",
    "Height",
    "LowerPitch",
    "BreakHeight",
    "GutterLayout",
];

/// A roof's default Pitch: the class's, and a new roof's.
const PITCHES: [f64; 2] = [30.0, super::roof_coverings::NEW_ROOF_PITCH];

/// The Draw Roof tool's roof types, as pictures: the one picked is lit.
pub(super) fn tool_shapes(ui: &mut egui::Ui, input: &mut PlanInput) {
    ui.label("Roof type");
    ui.horizontal_wrapped(|ui| {
        for shape in RoofShape::ALL {
            if super::option_pictures::roof_button(ui, input.roof_shape == shape, shape)
                .tip(super::floor_plan_panel::roof_tip(shape))
                .clicked()
            {
                input.roof_shape = shape;
            }
        }
    });
}

/// The Draw It By Hand button, for a roof over the walls or its rooms:
/// whether it was pressed.
pub(super) fn draw_it_button(ui: &mut egui::Ui) -> bool {
    ui.button(theme::with_icon(icons::PENCIL_SIMPLE, "Draw It By Hand"))
        .tip("Give this roof its own outline, the one it covers now, so it no longer follows the walls or rooms: move its corners or draw more roofs beside it. Undo puts it back.")
        .clicked()
}

/// The shape's enum value.
fn shape_value(shape: RoofShape) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "PlanRoofShape".to_owned(),
        item: shape.name().to_owned(),
    })
}

impl EditorApp {
    /// A roof of `shape` over `outline` in `plan` (the Draw Roof tool), in
    /// the look of the plan's first roof, as one step. Selects it.
    pub(super) fn add_drawn_roof(&mut self, plan: InstanceId, shape: RoofShape, outline: &[Vec2]) {
        if self.playing() {
            return;
        }
        let outline = drawn_outline(&outline_text(outline));
        if outline.is_empty() {
            return;
        }
        let first = Plan::of(&self.world, plan).and_then(|read| read.roofs.first().map(|r| r.id));
        let mut properties: Vec<(&'static str, Value)> = first
            .and_then(|id| self.world.get(id))
            .map(|roof| {
                roof.properties()
                    .filter(|(key, _)| !OWN.contains(key))
                    .map(|(key, value)| (key, value.clone()))
                    .collect()
            })
            .unwrap_or_else(|| self.new_roof_properties());
        // From or to a mansard, the default pitch swaps (as Shape does).
        let was_mansard = first
            .and_then(|id| self.world.get(id))
            .and_then(|roof| roof.property("Shape").cloned())
            .is_some_and(|v| v == shape_value(RoofShape::Mansard));
        let pitch = properties.iter_mut().find(|(key, _)| *key == "Pitch");
        let near = |v: &Value, to: f64| matches!(v, Value::Number(n) if (n - to).abs() < 1e-6);
        let usual = |v: &Value| PITCHES.iter().any(|&to| near(v, to));
        let is_mansard = shape == RoofShape::Mansard;
        let mansard_pitch = f64::from(MANSARD_PITCH);
        match pitch {
            Some((_, value)) if is_mansard && !was_mansard && usual(value) => {
                *value = Value::Number(mansard_pitch);
            }
            Some((_, value)) if !is_mansard && was_mansard && near(value, mansard_pitch) => {
                *value = Value::Number(super::roof_coverings::NEW_ROOF_PITCH);
            }
            None if is_mansard => properties.push(("Pitch", Value::Number(mansard_pitch))),
            _ => {}
        }
        properties.push(("Shape", shape_value(shape)));
        properties.push(("Outline", Value::String(outline_text(&outline))));
        let name = tree::unique_name(&self.world, plan, "Roof");
        let roof = self.new_plan_item(ClassName::PlanRoof, &name, properties);
        self.place_in_plan(plan, vec![roof], format!("Draw {name}"));
        self.select_from_viewport(Some(roof));
    }

    /// Gives `roof` in `plan` the outline it covers now (the walls' or its
    /// rooms'), and a copy of it over each other outline it covers, as one
    /// step.
    pub(super) fn draw_roof_by_hand(&mut self, plan: InstanceId, roof: InstanceId) {
        if self.playing() {
            return;
        }
        let Some(read) = Plan::of(&self.world, plan) else {
            return;
        };
        let Some(item) = read.roofs.iter().find(|r| r.id == roof) else {
            return;
        };
        if !item.outline.is_empty() {
            return;
        }
        let outlines: Vec<Vec<Vec2>> = Layout::of(&read)
            .roof_outlines(&read, item)
            .into_iter()
            .map(|outline| drawn_outline(&outline_text(&outline)))
            .filter(|outline| !outline.is_empty())
            .collect();
        let Some((first, rest)) = outlines.split_first() else {
            return;
        };
        let Some(instance) = self.world.get(roof) else {
            return;
        };
        let name = instance.name().to_owned();
        let settings: Vec<(&'static str, Value)> = instance
            .properties()
            .filter(|(key, _)| *key != "Outline")
            .map(|(key, value)| (key, value.clone()))
            .collect();
        let before = history::snapshot(&self.world, roof);
        let _ = self
            .world
            .set_property(roof, "Outline", Value::String(outline_text(first)));
        let properties = super::texture_set::property_changes(
            roof,
            before,
            history::snapshot(&self.world, roof),
        );
        let mut moves = Vec::new();
        for outline in rest {
            let mut copy = settings.clone();
            copy.push(("Outline", Value::String(outline_text(outline))));
            let new_name = tree::unique_name(&self.world, plan, &name);
            let id = self.new_plan_item(ClassName::PlanRoof, &new_name, copy);
            let index = self.world.get(plan).map_or(0, |p| p.children().len());
            let place = Place {
                parent: plan,
                index,
            };
            if history::put(&mut self.world, id, Some(place)).is_ok() {
                moves.push(Move {
                    id,
                    before: None,
                    after: Some(place),
                });
            } else {
                let _ = self.world.destroy(id);
            }
        }
        self.history.record_tree_and_properties(
            &mut self.world,
            format!("Draw {name} By Hand"),
            moves,
            properties,
        );
        self.generate_frame();
        self.select_from_viewport(Some(roof));
    }
}
