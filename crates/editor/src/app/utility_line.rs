//! The Utility line tool (Roads panel ▸ Draw ▸ Utility line;
//! `viewport/utility_line.rs`): a run of separate utility poles laid
//! along existing roads on the side the mouse was on, and a run's side
//! flipped with its handle. Each is one undo step, setting the roads'
//! pole settings; the roads stand the poles themselves
//! (`procedural::road_poles`).

use axcenity_locale::tr;
use axcenity_procedural::road_poles;
use axcenity_procedural::road_props::Poles;

use super::*;
use crate::history::PropertyEdit;
use crate::viewport::utility_line::{RoadSide, UtilityLineAction};
use crate::widgets::Tip;

fn enum_item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// From a road's middle to the outside of its sidewalks and verges.
fn half_width(road: &axcenity_core::Instance) -> f32 {
    let number = |name| {
        road.property(name)
            .and_then(Value::as_number)
            .unwrap_or(0.0)
    };
    let curbs = road.property("Curbs") == Some(&Value::Bool(true));
    let walks = if curbs { number("SidewalkWidth") } else { 0.0 };
    (number("Width") / 2.0 + walks + number("Verge")) as f32
}

/// The roads the tool can lay runs along: every TerrainPath with a line.
pub(in crate::app) fn road_sides(world: &World) -> Vec<RoadSide> {
    world
        .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
        .into_iter()
        .filter_map(|road| {
            let line = road_poles::road_line(world, road)?;
            Some(RoadSide {
                road,
                line: line.iter().map(|p| p.as_vec3()).collect(),
                half_width: half_width(world.get(road)?),
                poles: road_poles::standing_side(world, road),
            })
        })
        .collect()
}

impl EditorApp {
    /// Turns the Utility line tool on (putting the Draw Road tool away)
    /// or off.
    pub(in crate::app) fn toggle_utility_line(&mut self) {
        self.viewport.utility_line.stop();
        if self.utility_line.is_some() {
            self.utility_line = None;
            return;
        }
        if let Some(kind) = self.road_tool {
            self.toggle_road_tool(kind);
        }
        if self.hedge_tool.take().is_some() {
            self.viewport.road_tool.stop();
        }
        self.utility_line = Some(road_sides(&self.world));
    }

    /// The tool's roads as they are this frame, while it's on.
    pub(in crate::app) fn refresh_utility_line(&mut self) {
        if self.road_tool.is_some() {
            self.utility_line = None;
        }
        if self.utility_line.is_some() {
            self.utility_line = Some(road_sides(&self.world));
        }
    }

    pub(in crate::app) fn utility_line_action(&mut self, action: UtilityLineAction) {
        match action {
            UtilityLineAction::Stop => self.utility_line = None,
            UtilityLineAction::Run(roads) => self.lay_utility_line(&roads),
            UtilityLineAction::Flip(road) => self.flip_utility_line(road),
        }
        self.generate_frame();
        self.refresh_utility_line();
    }

    /// Separate poles along each of `roads` on its side (0 right, 1 left,
    /// from its first point), in the kind the Roads panel has picked
    /// (wooden with none), as one undo step. A road that has poles keeps
    /// their kind and spacing.
    pub(in crate::app) fn lay_utility_line(&mut self, roads: &[(InstanceId, usize)]) {
        if self.playing() || roads.is_empty() {
            return;
        }
        let kind = match self.road_options.poles {
            Poles::Concrete => "Concrete",
            _ => "Wood",
        };
        let mut edits = Vec::new();
        for &(road, _) in roads {
            let Some(instance) = self.world.get(road) else {
                continue;
            };
            let none = matches!(
                instance.property("UtilityPoles"),
                Some(Value::EnumItem(item)) if item.item == "None"
            );
            if none {
                edits.extend(set(
                    &mut self.world,
                    road,
                    "UtilityPoles",
                    enum_item("TerrainPathUtilityPoles", kind),
                ));
            }
            edits.extend(set(
                &mut self.world,
                road,
                "UtilityPoleSides",
                enum_item("TerrainPathSides", "Right"),
            ));
            edits.extend(set(
                &mut self.world,
                road,
                "UtilityPolesSeparate",
                Value::Bool(true),
            ));
        }
        // Once every road of the stroke has its poles, so the side each
        // picks by itself counts the others it joins.
        for &(road, side) in roads {
            let other = side != road_poles::auto_side(&self.world, road);
            edits.extend(set(
                &mut self.world,
                road,
                "UtilityPolesOtherSide",
                Value::Bool(other),
            ));
        }
        self.history.record_tree_and_properties(
            &mut self.world,
            tr("Lay utility line").to_owned(),
            Vec::new(),
            edits,
        );
    }

    /// `road`'s poles to its other side, as one undo step.
    pub(in crate::app) fn flip_utility_line(&mut self, road: InstanceId) {
        if self.playing() {
            return;
        }
        let other = self
            .world
            .get(road)
            .and_then(|i| i.property("UtilityPolesOtherSide"))
            == Some(&Value::Bool(true));
        let edits = set(
            &mut self.world,
            road,
            "UtilityPolesOtherSide",
            Value::Bool(!other),
        )
        .into_iter()
        .collect();
        self.history.record_tree_and_properties(
            &mut self.world,
            tr("Flip utility poles").to_owned(),
            Vec::new(),
            edits,
        );
    }

    /// The Roads panel's Utility line button, and what to do while it's on.
    pub(in crate::app) fn utility_line_row(&mut self, ui: &mut egui::Ui, playing: bool) {
        let on = self.utility_line.is_some();
        ui.add_space(4.0);
        let clicked = ui
            .add_enabled(
                !playing,
                egui::Button::selectable(
                    on,
                    theme::with_icon(icons::LIGHTNING, tr("Utility line")),
                ),
            )
            .tip(tr(
                "Lay utility poles along roads you've drawn: point at the side of a road and click, or drag along several. Each road's poles stand on their own, so each can be moved or deleted. Esc puts the tool away.",
            ))
            .clicked();
        if on {
            ui.label(tr(
                "Click the side of a road for its poles, or drag along roads. The round handle beside a road puts its poles on the other side.",
            ));
        }
        if clicked {
            self.toggle_utility_line();
        }
    }
}

/// Sets `id`'s `name` to `value`, done; the change, for its undo step,
/// unless it was already so.
fn set(
    world: &mut World,
    id: InstanceId,
    name: &'static str,
    value: Value,
) -> Option<PropertyEdit> {
    let before = world.get(id)?.property(name)?.clone();
    if before == value {
        return None;
    }
    world.set_property(id, name, value.clone()).ok()?;
    Some(PropertyEdit {
        id,
        field: Field::Property(name),
        before,
        after: value,
    })
}

/// Where `road`'s flip handle stands, for tests.
#[cfg(test)]
pub(in crate::app) fn handle_of(
    world: &World,
    road: InstanceId,
) -> Option<axcenity_render::glam::Vec3> {
    road_sides(world)
        .iter()
        .find(|side| side.road == road)
        .and_then(crate::viewport::utility_line::handle_spot)
}
