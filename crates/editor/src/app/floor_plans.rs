//! Floor plans in the editor (world building): Insert > Floor Plan, the
//! Floor Plan panel over the Scene view, what its tools do
//! (`viewport::floor_plan`), and Bake. Each change is one undo step: the
//! walls a click or a Room drag adds (with the rooms they close), a
//! corner's or wall's drag, an opening added or slid, a preset, Flip or
//! Swap Hinge on the selected openings.

use super::*;
use crate::viewport::floor_plan::{PlanAction, PlanTool};
use crate::widgets::Tip;
use axcenity_core::Vector2;
use axcenity_procedural::floor_plan::{
    Layout, Opening, OpeningKind, PRESETS, Plan, Preset, RoofShape, STYLES, StairShape, Style,
    inner_point, smallest_round,
};
use axcenity_procedural::paint_frame;
use axcenity_render::glam::Vec2;

/// A roof's default Pitch and a mansard's (its top): the shape row swaps
/// one for the other.
const MANSARD_SWAP: (f64, f64) = (30.0, 15.0);

/// Units a new floor plan's floors stand above the ground it's put on: a
/// floor level with the ground would flicker with it.
pub(crate) const GROUND_LIFT: f32 = 0.25;

impl EditorApp {
    /// The FloorPlan the selection edits, outside Play.
    pub(super) fn floor_plan_editing(&self) -> Option<InstanceId> {
        if self.playing() {
            return None;
        }
        crate::viewport::floor_plan::editing(&self.world, self.selected)
    }

    /// The ribbon's Architecture group: Floor Plan, the plan tools and
    /// Roof, so building doesn't need the Insert menu. A tool picked with
    /// no plan being edited inserts one first.
    pub(in crate::app) fn architecture_ribbon(
        &mut self,
        ui: &mut egui::Ui,
        hue: crate::theme::Hue,
    ) {
        use crate::ribbon::{self, RibbonButton};
        let can = self.project.is_some() && !self.playing();
        let why = if self.playing() {
            "Press Stop to edit."
        } else {
            "Open a project first."
        };
        let editing = self.floor_plan_editing();
        ribbon::group_tinted(ui, "Architecture", Some(hue), |ui| {
            let plan =
                RibbonButton::new(icons::BLUEPRINT, "Floor Plan").selected(editing.is_some());
            if ui
                .add_enabled(can, plan)
                .tip("Insert a floor plan where the view looks, and draw its walls, rooms, doors, windows, stairs, railings and roofs. Select a plan or anything in it to edit it.")
                .on_disabled_hover_text(why)
                .clicked()
            {
                self.insert_floor_plan();
            }
            for tool in [
                PlanTool::Wall,
                PlanTool::Room,
                PlanTool::Door,
                PlanTool::Window,
                PlanTool::Stairs,
                PlanTool::Ramp,
                PlanTool::Railing,
                PlanTool::Column,
                PlanTool::Beam,
                PlanTool::Porch,
                PlanTool::Skylight,
            ] {
                let button = RibbonButton::new(tool.icon(), tool.label())
                    .selected(editing.is_some() && self.viewport.plan.tool == tool);
                if ui
                    .add_enabled(can, button)
                    .tip(format!(
                        "{} With no floor plan selected, a new one is inserted first.",
                        tool.hint()
                    ))
                    .on_disabled_hover_text(why)
                    .clicked()
                {
                    self.pick_plan_tool(tool);
                }
            }
            let roof = RibbonButton::new(icons::HOUSE_LINE, "Roof");
            if ui
                .add_enabled(can && editing.is_some(), roof)
                .tip("Add a gable roof over the floor plan's walls. Change its shape and pitch in the Floor Plan panel.")
                .on_disabled_hover_text(if can { "Select a floor plan, or anything in one, first." } else { why })
                .clicked()
                && let Some(plan) = editing
            {
                self.add_plan_roof(plan);
            }
        });
    }

    /// Picks a Floor Plan tool from the ribbon, inserting a plan first if
    /// none is being edited.
    pub(super) fn pick_plan_tool(&mut self, tool: PlanTool) {
        if self.floor_plan_editing().is_none() {
            self.insert_floor_plan();
        }
        self.viewport.plan.stop();
        self.viewport.plan.tool = tool;
    }

    /// Insert > Floor Plan: an empty plan on what the view looks at, its
    /// floors lifted a step off the ground ([`GROUND_LIFT`]) so the ground
    /// doesn't flicker through them, selected, with the Wall tool picked so
    /// the first click starts a wall.
    pub(super) fn insert_floor_plan(&mut self) {
        let spot = self.viewport.spawn_spot(&self.world);
        let at = Vector3::new(
            tidy(self.snap.units(spot.point.x)),
            tidy(spot.point.y + GROUND_LIFT),
            tidy(self.snap.units(spot.point.z)),
        );
        self.insert_named(
            Insertable::FloorPlan,
            None,
            "Floor Plan",
            vec![("Position", Value::Vector3(at))],
        );
        self.viewport.plan.stop();
        self.viewport.plan.tool = PlanTool::Wall;
    }

    /// Does what the Floor Plan tools did in the viewport.
    pub(super) fn plan_action(&mut self, action: PlanAction) {
        if self.playing() {
            return;
        }
        match action {
            PlanAction::Pick(id) => self.select_from_viewport(Some(id)),
            PlanAction::AddWalls {
                plan,
                corners,
                closed,
            } => self.add_plan_walls(plan, &corners, closed),
            PlanAction::SetEnds(moves) => {
                let mut edits: Vec<(InstanceId, Vec<Edit>)> = Vec::new();
                for ((wall, start), at) in moves {
                    let name = if start { "Start" } else { "End" };
                    let value = Value::Vector2(Vector2::new(tidy(at.x), tidy(at.y)));
                    match edits.iter_mut().find(|(id, _)| *id == wall) {
                        Some((_, list)) => list.push(Edit::Property(name, value)),
                        None => edits.push((wall, vec![Edit::Property(name, value)])),
                    }
                }
                let label = if edits.len() > 1 {
                    "Move Corner"
                } else {
                    "Move Wall End"
                };
                self.change_many(Field::Property("Start"), label.to_owned(), edits);
                self.generate_frame();
            }
            PlanAction::AddOpening {
                plan,
                wall,
                kind,
                offset,
            } => self.add_plan_opening(plan, wall, kind, offset),
            PlanAction::AddStair { plan, start, end } => self.add_plan_stair(plan, start, end),
            PlanAction::AddRamp { plan, start, end } => {
                let name = tree::unique_name(&self.world, plan, "Ramp");
                let point = |at: Vec2| Value::Vector2(Vector2::new(tidy(at.x), tidy(at.y)));
                let mut properties = vec![("Start", point(start)), ("End", point(end))];
                properties.extend(self.base_on_ground(plan, start));
                let ramp = self.new_plan_item(ClassName::PlanRamp, &name, properties);
                self.place_in_plan(plan, vec![ramp], format!("Add {name}"));
                self.select_from_viewport(Some(ramp));
            }
            PlanAction::AddColumn { plan, at } => {
                let name = tree::unique_name(&self.world, plan, "Column");
                let mut properties = vec![(
                    "Point",
                    Value::Vector2(Vector2::new(tidy(at.x), tidy(at.y))),
                )];
                properties.extend(self.base_on_ground(plan, at));
                let column = self.new_plan_item(ClassName::PlanColumn, &name, properties);
                self.place_in_plan(plan, vec![column], format!("Add {name}"));
                self.select_from_viewport(Some(column));
            }
            PlanAction::AddSkylight { plan, at } => {
                let name = tree::unique_name(&self.world, plan, "Skylight");
                let light = self.new_plan_item(
                    ClassName::PlanSkylight,
                    &name,
                    vec![(
                        "Point",
                        Value::Vector2(Vector2::new(tidy(at.x), tidy(at.y))),
                    )],
                );
                self.place_in_plan(plan, vec![light], format!("Add {name}"));
                self.select_from_viewport(Some(light));
            }
            PlanAction::AddBeam { plan, start, end } => {
                let name = tree::unique_name(&self.world, plan, "Beam");
                let point = |at: Vec2| Value::Vector2(Vector2::new(tidy(at.x), tidy(at.y)));
                let beam = self.new_plan_item(
                    ClassName::PlanBeam,
                    &name,
                    vec![("Start", point(start)), ("End", point(end))],
                );
                self.place_in_plan(plan, vec![beam], format!("Add {name}"));
                self.select_from_viewport(Some(beam));
            }
            PlanAction::AddPorch { plan, start, end } => {
                let name = tree::unique_name(&self.world, plan, "Porch");
                let point = |at: Vec2| Value::Vector2(Vector2::new(tidy(at.x), tidy(at.y)));
                let porch = self.new_plan_item(
                    ClassName::PlanPorch,
                    &name,
                    vec![("Start", point(start)), ("End", point(end))],
                );
                self.place_in_plan(plan, vec![porch], format!("Add {name}"));
                self.select_from_viewport(Some(porch));
            }
            PlanAction::AddRailing { plan, start, end } => {
                let name = tree::unique_name(&self.world, plan, "Railing");
                let point = |at: Vec2| Value::Vector2(Vector2::new(tidy(at.x), tidy(at.y)));
                let mut properties = vec![("Start", point(start)), ("End", point(end))];
                // Each end on the ground under it: the rail follows a slope.
                if let (Some(low), Some(high)) = (
                    plan_ground_under(&self.world, plan, start),
                    plan_ground_under(&self.world, plan, end),
                ) {
                    properties.push(("Base", Value::Number(f64::from(tidy(low)))));
                    properties.push(("Rise", Value::Number(f64::from(tidy(high - low)))));
                }
                let railing = self.new_plan_item(ClassName::PlanRailing, &name, properties);
                self.place_in_plan(plan, vec![railing], format!("Add {name}"));
                self.select_from_viewport(Some(railing));
            }
            PlanAction::SetStairPoints(moves) => {
                let mut edits: Vec<(InstanceId, Vec<Edit>)> = Vec::new();
                for ((stair, start), at) in moves {
                    let column = matches!(
                        self.world.get(stair).map(|i| i.class()),
                        Some(ClassName::PlanColumn | ClassName::PlanSkylight)
                    );
                    let name = match (column, start) {
                        (true, _) => "Point",
                        (false, true) => "Start",
                        (false, false) => "End",
                    };
                    let value = Value::Vector2(Vector2::new(tidy(at.x), tidy(at.y)));
                    match edits.iter_mut().find(|(id, _)| *id == stair) {
                        Some((_, list)) => list.push(Edit::Property(name, value)),
                        None => edits.push((stair, vec![Edit::Property(name, value)])),
                    }
                }
                let all = |class| {
                    edits
                        .iter()
                        .all(|(id, _)| self.world.get(*id).map(|i| i.class()) == Some(class))
                };
                let label = if all(ClassName::PlanRailing) {
                    "Move Railing Point"
                } else if all(ClassName::PlanRamp) {
                    "Move Ramp Point"
                } else if all(ClassName::PlanColumn) {
                    "Move Column"
                } else if all(ClassName::PlanBeam) {
                    "Move Beam Point"
                } else if all(ClassName::PlanPorch) {
                    "Move Porch End"
                } else if all(ClassName::PlanSkylight) {
                    "Move Skylight"
                } else {
                    "Move Stairs Point"
                };
                self.change_many(Field::Property("Start"), label.to_owned(), edits);
                self.generate_frame();
            }
            PlanAction::SetStairRise { stair, rise } => {
                let name = self.world.get(stair).map_or("", |i| i.name()).to_owned();
                self.change(
                    stair,
                    Field::Property("Rise"),
                    format!("Set Rise of {name}"),
                    vec![Edit::Property("Rise", Value::Number(f64::from(tidy(rise))))],
                );
                self.generate_frame();
            }
            PlanAction::SetNumbers { label, values } => {
                let mut edits: Vec<(InstanceId, Vec<Edit>)> = Vec::new();
                for (id, name, value) in values {
                    let edit = Edit::Property(name, Value::Number(f64::from(tidy(value))));
                    match edits.iter_mut().find(|(each, _)| *each == id) {
                        Some((_, list)) => list.push(edit),
                        None => edits.push((id, vec![edit])),
                    }
                }
                let first =
                    edits
                        .first()
                        .and_then(|(_, list)| list.first())
                        .map_or("Height", |edit| match edit {
                            Edit::Property(name, _) => name,
                            _ => "Height",
                        });
                self.change_many(Field::Property(first), label.to_owned(), edits);
                self.generate_frame();
            }
            PlanAction::MoveOpening { opening, offset } => {
                let name = self.world.get(opening).map_or("", |i| i.name()).to_owned();
                self.change(
                    opening,
                    Field::Property("Offset"),
                    format!("Move {name}"),
                    vec![Edit::Property(
                        "Offset",
                        Value::Number(f64::from(tidy(offset))),
                    )],
                );
                self.generate_frame();
            }
            // Shaped tops.
            PlanAction::SetOpeningRise { opening, rise } => {
                let name = self.world.get(opening).map_or("", |i| i.name()).to_owned();
                self.change(
                    opening,
                    Field::Property("TopRise"),
                    format!("Set the arch rise of {name}"),
                    vec![Edit::Property(
                        "TopRise",
                        Value::Number(f64::from(tidy(rise))),
                    )],
                );
                self.generate_frame();
            }
            PlanAction::SetOpeningShape {
                opening,
                points,
                what,
            } => {
                let name = self.world.get(opening).map_or("", |i| i.name()).to_owned();
                self.change(
                    opening,
                    Field::Property("ShapePoints"),
                    format!("{what} {name}"),
                    vec![Edit::Property("ShapePoints", Value::String(points))],
                );
                self.generate_frame();
            }
            PlanAction::ResizeOpening {
                opening,
                offset,
                width,
                sill,
                height,
            } => {
                let name = self.world.get(opening).map_or("", |i| i.name()).to_owned();
                let number = |value: f32| Value::Number(f64::from(tidy(value)));
                self.change(
                    opening,
                    Field::Property("Width"),
                    format!("Resize {name}"),
                    vec![
                        Edit::Property("Offset", number(offset)),
                        Edit::Property("Width", number(width)),
                        Edit::Property("Sill", number(sill)),
                        Edit::Property("Height", number(height)),
                    ],
                );
                self.generate_frame();
            }
        }
    }

    /// A new, unparented `class` named `name` with `properties`.
    fn new_plan_item(
        &mut self,
        class: ClassName,
        name: &str,
        properties: Vec<(&'static str, Value)>,
    ) -> InstanceId {
        let id = self.world.create(class).expect("plan items can be made");
        self.world.set_name(id, name).expect("just made");
        for (property, value) in properties {
            let _ = self.world.set_property(id, property, value);
        }
        id
    }

    /// `Base` on the ground under `at` ([`plan_ground_under`]), if it
    /// isn't the floor.
    fn base_on_ground(&self, plan: InstanceId, at: Vec2) -> Option<(&'static str, Value)> {
        let up = tidy(plan_ground_under(&self.world, plan, at)?);
        (up.abs() > 0.001).then_some(("Base", Value::Number(f64::from(up))))
    }

    /// Puts each of `items` at the end of `plan`, as one undo step.
    fn place_in_plan(&mut self, plan: InstanceId, items: Vec<InstanceId>, label: String) {
        let mut moves = Vec::new();
        for id in items {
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
        self.history.record_tree(&mut self.world, label, moves);
        self.generate_frame();
    }

    /// Walls from each of `corners` to the next (and back to the first if
    /// `closed`), and a room in every space they newly close, as one step.
    pub(super) fn add_plan_walls(&mut self, plan: InstanceId, corners: &[Vec2], closed: bool) {
        if corners.len() < 2 {
            return;
        }
        let count = if closed {
            corners.len()
        } else {
            corners.len() - 1
        };
        let before = Plan::of(&self.world, plan)
            .map(|p| Layout::of(&p).spaces(&p))
            .unwrap_or_default();
        let rooms_before: Vec<Vec2> = Plan::of(&self.world, plan)
            .map(|p| p.rooms.iter().map(|room| room.point).collect())
            .unwrap_or_default();
        let mut items = Vec::new();
        for i in 0..count {
            let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
            if a.distance(b) < 0.1 {
                continue;
            }
            let name = tree::unique_name(&self.world, plan, "Wall");
            let wall = self.new_plan_item(
                ClassName::PlanWall,
                &name,
                vec![
                    ("Start", Value::Vector2(Vector2::new(tidy(a.x), tidy(a.y)))),
                    ("End", Value::Vector2(Vector2::new(tidy(b.x), tidy(b.y)))),
                ],
            );
            // In the tree at once, so the next name and the rooms see it.
            let _ = self.world.set_parent(wall, Some(plan));
            items.push(wall);
        }
        if items.is_empty() {
            return;
        }
        // Rooms for the spaces the new walls close: each new space (one
        // that wasn't there before, such as half of a room a wall split)
        // that no room's point is in. A space left without a room on
        // purpose stays without one.
        let after = Plan::of(&self.world, plan)
            .map(|p| Layout::of(&p).spaces(&p))
            .unwrap_or_default();
        let mut rooms = Vec::new();
        for space in &after {
            let had_room = rooms_before
                .iter()
                .any(|&point| smallest_round(&after, point) == Some(space));
            let existed = before.iter().any(|old| old == space);
            if !had_room && !existed {
                rooms.push(inner_point(space));
            }
        }
        for item in &items {
            let _ = self.world.set_parent(*item, None);
        }
        let walls = items.len();
        for point in rooms {
            let name = tree::unique_name(&self.world, plan, "Room");
            let room = self.new_plan_item(
                ClassName::PlanRoom,
                &name,
                vec![(
                    "Point",
                    Value::Vector2(Vector2::new(tidy(point.x), tidy(point.y))),
                )],
            );
            items.push(room);
        }
        let label = if walls == 1 {
            "Add Wall".to_owned()
        } else {
            format!("Add {walls} Walls")
        };
        self.place_in_plan(plan, items, label);
    }

    /// A door, window or opening cut into `wall`, `offset` units along it,
    /// built as the tool's preset, as one step. It's selected, so its size
    /// can be changed.
    pub(super) fn add_plan_opening(
        &mut self,
        plan: InstanceId,
        wall: InstanceId,
        kind: OpeningKind,
        offset: f32,
    ) {
        let preset = self.viewport.plan.preset(kind);
        let name = tree::unique_name(&self.world, plan, kind.name());
        let mut properties = vec![
            ("Wall", Value::Instance(Some(wall))),
            ("Offset", Value::Number(f64::from(tidy(offset)))),
        ];
        properties.extend(preset.properties());
        let opening = self.new_plan_item(ClassName::PlanOpening, &name, properties);
        self.place_in_plan(plan, vec![opening], format!("Add {name}"));
        self.select_from_viewport(Some(opening));
    }

    /// New stairs in `plan` from `start` up their first flight to `end`,
    /// shaped as the Stairs tool says, as one step. They're selected.
    pub(super) fn add_plan_stair(&mut self, plan: InstanceId, start: Vec2, end: Vec2) {
        let input = &self.viewport.plan;
        let name = tree::unique_name(&self.world, plan, "Stairs");
        let enum_value = |enum_name: &str, item: &str| {
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: enum_name.to_owned(),
                item: item.to_owned(),
            })
        };
        let base = self.base_on_ground(plan, start);
        let mut stair_properties = vec![
            (
                "Start",
                Value::Vector2(Vector2::new(tidy(start.x), tidy(start.y))),
            ),
            (
                "End",
                Value::Vector2(Vector2::new(tidy(end.x), tidy(end.y))),
            ),
            (
                "Shape",
                enum_value("PlanStairShape", input.stair_shape.name()),
            ),
            (
                "Turn",
                enum_value(
                    "PlanStairTurn",
                    if input.stair_turn_left {
                        "Left"
                    } else {
                        "Right"
                    },
                ),
            ),
            (
                "Railing",
                enum_value(
                    "PlanStairRailing",
                    if input.stair_railings { "Both" } else { "None" },
                ),
            ),
        ];
        stair_properties.extend(base);
        let stair = self.new_plan_item(ClassName::PlanStair, &name, stair_properties);
        self.place_in_plan(plan, vec![stair], format!("Add {name}"));
        self.select_from_viewport(Some(stair));
    }

    /// A gable roof over `plan`'s walls, as one step. It's selected, so the
    /// panel shows its shapes.
    pub(super) fn add_plan_roof(&mut self, plan: InstanceId) {
        if self.playing() {
            return;
        }
        let name = tree::unique_name(&self.world, plan, "Roof");
        let roof = self.new_plan_item(ClassName::PlanRoof, &name, Vec::new());
        self.place_in_plan(plan, vec![roof], format!("Add {name}"));
        self.select_from_viewport(Some(roof));
    }

    /// A new roof of their own over `rooms` (a wing's): a PlanRoof in
    /// `plan` that each room's `Roof` names, so the main roof leaves them
    /// out and this one stands on their walls, as one step. Selects it.
    pub(super) fn give_rooms_a_roof(
        &mut self,
        plan: InstanceId,
        rooms: &[axcenity_procedural::floor_plan::Room],
    ) {
        if self.playing() || rooms.is_empty() {
            return;
        }
        let name = tree::unique_name(&self.world, plan, "Roof");
        let roof = self.new_plan_item(ClassName::PlanRoof, &name, Vec::new());
        let index = self.world.get(plan).map_or(0, |p| p.children().len());
        let place = Place {
            parent: plan,
            index,
        };
        if history::put(&mut self.world, roof, Some(place)).is_err() {
            let _ = self.world.destroy(roof);
            return;
        }
        let moves = vec![Move {
            id: roof,
            before: None,
            after: Some(place),
        }];
        let mut properties = Vec::new();
        for room in rooms {
            let before = history::snapshot(&self.world, room.id);
            let _ = self
                .world
                .set_property(room.id, "Roof", Value::Instance(Some(roof)));
            properties.extend(super::texture_set::property_changes(
                room.id,
                before,
                history::snapshot(&self.world, room.id),
            ));
        }
        let who = match rooms {
            [room] => self
                .world
                .get(room.id)
                .map_or(String::new(), |i| i.name().to_owned()),
            _ => format!("{} Rooms", rooms.len()),
        };
        self.history.record_tree_and_properties(
            &mut self.world,
            format!("Add {name} Over {who}"),
            moves,
            properties,
        );
        self.generate_frame();
        self.select_from_viewport(Some(roof));
    }

    /// Turns the room setting `key` (PaintWalls, Baseboard, Crown or
    /// Ceiling) on or off for `rooms`, as one step.
    pub(super) fn switch_rooms(
        &mut self,
        rooms: &[axcenity_procedural::floor_plan::Room],
        key: &'static str,
        on: bool,
    ) {
        let edits: Vec<(InstanceId, Vec<Edit>)> = rooms
            .iter()
            .map(|room| (room.id, vec![Edit::Property(key, Value::Bool(on))]))
            .collect();
        let Some(&(first, _)) = edits.first() else {
            return;
        };
        let who = if edits.len() == 1 {
            self.world
                .get(first)
                .map_or(String::new(), |i| i.name().to_owned())
        } else {
            format!("{} Rooms", edits.len())
        };
        let what = match key {
            "PaintWalls" => "Wall Paint",
            "Baseboard" => "Baseboards",
            "HasRoof" => "Roof",
            other => other,
        };
        let label = format!("{} {what} of {who}", if on { "Add" } else { "Remove" });
        self.change_many(Field::Property(key), label, edits);
        self.generate_frame();
    }

    /// Builds `roof` as `shape`, as one step.
    pub(super) fn change_roof_shape(&mut self, roof: InstanceId, shape: RoofShape) {
        let who = self
            .world
            .get(roof)
            .map_or(String::new(), |i| i.name().to_owned());
        let value = Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "PlanRoofShape".to_owned(),
            item: shape.name().to_owned(),
        });
        let mut edits = vec![Edit::Property("Shape", value)];
        // A mansard's Pitch is its nearly flat top: going to or from one
        // swaps the default 30° for 15° (a pitch set by hand stays).
        let pitch = match self.world.get(roof).and_then(|i| i.property("Pitch")) {
            Some(Value::Number(pitch)) => *pitch,
            _ => 30.0,
        };
        let was_mansard = self
            .world
            .get(roof)
            .and_then(|i| i.property("Shape"))
            .is_some_and(
                |v| matches!(v, Value::EnumItem(item) if item.item == RoofShape::Mansard.name()),
            );
        let to_mansard = shape == RoofShape::Mansard;
        if to_mansard && !was_mansard && (pitch - MANSARD_SWAP.0).abs() < 1e-6 {
            edits.push(Edit::Property("Pitch", Value::Number(MANSARD_SWAP.1)));
        } else if was_mansard && !to_mansard && (pitch - MANSARD_SWAP.1).abs() < 1e-6 {
            edits.push(Edit::Property("Pitch", Value::Number(MANSARD_SWAP.0)));
        }
        self.change_many(
            Field::Property("Shape"),
            format!("Make {who} {}", shape.label()),
            vec![(roof, edits)],
        );
        self.generate_frame();
    }

    /// A level above `plan`: a FloorPlan inside it, standing on its walls
    /// (WallHeight and FloorThickness higher), with its settings and a
    /// copy of its walls, rooms and windows, as one step. It's selected,
    /// so the Floor Plan panel draws on it.
    pub(super) fn add_level_above(&mut self, plan: InstanceId) {
        if self.playing() {
            return;
        }
        let Some(read) = Plan::of(&self.world, plan) else {
            return;
        };
        let Some(instance) = self.world.get(plan) else {
            return;
        };
        let mut properties: Vec<(&'static str, Value)> = ClassName::FloorPlan
            .default_properties()
            .into_iter()
            .filter_map(|(name, _)| Some((name, instance.property(name)?.clone())))
            .collect();
        let up = read.settings.wall_height + read.settings.floor_thickness;
        let at = read.settings.origin + axcenity_render::glam::Vec3::Y * up;
        for (name, value) in &mut properties {
            if *name == "Position" {
                *value = Value::Vector3(Vector3::new(tidy(at.x), tidy(at.y), tidy(at.z)));
            }
        }
        // Its number counts the levels down to the ground floor.
        let mut number = 2;
        let mut below = instance.parent();
        while let Some(id) =
            below.filter(|&id| self.world.get(id).map(|i| i.class()) == Some(ClassName::FloorPlan))
        {
            number += 1;
            below = self.world.get(id).and_then(|i| i.parent());
        }
        let items: Vec<InstanceId> = instance.children().to_vec();
        let name = tree::unique_name(&self.world, plan, &format!("Level {number}"));
        let level = self.new_plan_item(ClassName::FloorPlan, &name, properties);
        let copy = |app: &mut EditorApp, from: InstanceId| -> Option<InstanceId> {
            let source = app.world.get(from)?;
            let (class, item_name) = (source.class(), source.name().to_owned());
            let values: Vec<(&'static str, Value)> = class
                .default_properties()
                .into_iter()
                .filter_map(|(name, _)| Some((name, source.property(name)?.clone())))
                .collect();
            let id = app.new_plan_item(class, &item_name, values);
            app.world.set_parent(id, Some(level)).ok()?;
            Some(id)
        };
        let mut walls = std::collections::HashMap::new();
        for &item in &items {
            let class = self.world.get(item).map(|i| i.class());
            if matches!(class, Some(ClassName::PlanWall | ClassName::PlanRoom))
                && let Some(id) = copy(self, item)
                && class == Some(ClassName::PlanWall)
            {
                walls.insert(item, id);
            }
        }
        for opening in read
            .openings
            .iter()
            .filter(|o| o.kind == OpeningKind::Window)
        {
            if let Some(&wall) = opening.wall.and_then(|w| walls.get(&w))
                && let Some(id) = copy(self, opening.id)
            {
                let _ = self
                    .world
                    .set_property(id, "Wall", Value::Instance(Some(wall)));
            }
        }
        self.place_in_plan(plan, vec![level], format!("Add {name}"));
        self.select_from_viewport(Some(level));
        self.viewport.plan.stop();
        self.viewport.plan.tool = PlanTool::Select;
    }

    /// Bake for a FloorPlan or anything in one: every part its walls,
    /// openings and rooms made becomes ordinary parts in a Model where the
    /// plan was, and the plan is removed, as one undo step.
    pub(super) fn bake_floor_plan(&mut self, plan: InstanceId) {
        if self.playing() {
            return;
        }
        self.generate_frame();
        // The whole building: from its ground floor up.
        let plan = self.building_of(plan);
        let Some(instance) = self.world.get(plan) else {
            return;
        };
        let name = instance.name().to_owned();
        let Some(parent) = instance.parent() else {
            return;
        };
        let count = made_count(&self.world, plan);
        if count == 0 {
            self.output.warning(format!(
                "{name} hasn't made anything to bake: draw some walls first."
            ));
            return;
        }
        // Trims drawn with a trim sheet have models made for them, which
        // go with the plan: they're saved in the project first.
        let trims = runtime_trims(&self.world, plan);
        let mut trims_file = None;
        if !trims.is_empty() {
            let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
                self.output
                    .warning("Open or save a project first: the trims' models are saved in it.");
                return;
            };
            let models: Vec<_> = trims
                .iter()
                .filter_map(|(_, mesh)| self.assets.model_blocking(mesh))
                .collect();
            if models.len() != trims.len() {
                self.output
                    .warning(format!("{name}'s trims aren't ready to bake yet."));
                return;
            }
            let models: Vec<&axcenity_assets::Model> =
                models.iter().map(std::sync::Arc::as_ref).collect();
            match axcenity_mesh_edit::save_pieces(&folder, &self.assets, &name, "trims", &models) {
                Ok(file) => trims_file = Some(file),
                Err(problem) => {
                    self.output.warning(problem);
                    return;
                }
            }
        }
        // So do the pieces of what can break (a breakable plan's glass,
        // doors and railings), cut in memory.
        let pieces = super::bake_breakable::pieces_in_memory(&self.world, plan);
        let before = self.world.clone();
        if !pieces.is_empty() {
            let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
                self.output
                    .warning("Open or save a project first: the breakable pieces are saved in it.");
                return;
            };
            if let Err(problem) =
                super::bake_breakable::save_pieces(&mut self.world, &self.assets, &folder, &pieces)
            {
                self.output.warning(problem);
                return;
            }
        }
        super::bake_breakable::own_groups(&mut self.world, plan);
        if let Some(file) = &trims_file {
            for (i, (id, _)) in trims.iter().enumerate() {
                let mesh = Value::String(format!("{file}#Piece{}", i + 1));
                let _ = self.world.set_property(*id, "MeshId", mesh);
            }
        }
        let model = self.bake_level(plan);
        let index = self
            .world
            .get(parent)
            .and_then(|p| p.children().iter().position(|&c| c == plan))
            .unwrap_or(0);
        let _ = self.world.destroy(plan);
        let unique = tree::unique_name(&self.world, parent, &name);
        self.world.set_name(model, unique).expect("just made");
        let _ = self.world.set_parent_at(model, parent, index);
        self.history
            .record_world(&mut self.world, format!("Bake {name}"), before);
        self.select_from_viewport(Some(model));
        self.output.info(match trims_file {
            Some(file) => {
                format!("Baked {name}: {count} parts, the trims' models saved in {file}.")
            }
            None => format!("Baked {name}: {count} parts."),
        });
    }

    /// A Model holding every part `plan`'s items made, and a Model of
    /// each level above it, named after it.
    fn bake_level(&mut self, plan: InstanceId) -> InstanceId {
        let model = self
            .world
            .create(ClassName::Model)
            .expect("a Model can be made");
        let items = self
            .world
            .get(plan)
            .map(|i| i.children().to_vec())
            .unwrap_or_default();
        for item in items {
            let Some(instance) = self.world.get(item) else {
                continue;
            };
            if instance.class() == ClassName::FloorPlan {
                let name = instance.name().to_owned();
                let level = self.bake_level(item);
                let _ = self.world.set_name(level, name);
                let _ = self.world.set_parent(level, Some(model));
            } else {
                // Only what the item made: its own paint is carried onto
                // each baked piece, in the piece's own frame.
                for part in axcenity_core::spline::made_children(&self.world, item) {
                    paint_frame::carry(&mut self.world, item, part);
                    let _ = self.world.set_parent(part, Some(model));
                }
            }
        }
        model
    }

    /// The Floor Plan panel: the tools, the grid and a view from above,
    /// over the viewport while a plan is edited, unless it's docked as a
    /// tab ([`Pane::FloorPlan`]). Drag it by its title to move it.
    pub(super) fn floor_plan_panel(&mut self, ctx: &egui::Context, viewport: egui::Rect) {
        if self.layout.is_open(Pane::FloorPlan) {
            return;
        }
        let Some(plan) = self.floor_plan_editing() else {
            return;
        };
        let below_bar = super::viewport_bar::below_bar(viewport, self.viewport_bar);
        egui::Area::new(egui::Id::new("floor plan panel"))
            .pivot(egui::Align2::CENTER_TOP)
            .default_pos(egui::pos2(below_bar.center().x, below_bar.min.y + 10.0))
            .constrain_to(below_bar)
            .movable(true)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .corner_radius(0)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| self.floor_plan_controls(ui, plan, false));
            });
    }

    /// The Floor Plan tab: the panel's tools for the plan being edited.
    pub(super) fn floor_plan_pane(&mut self, ui: &mut egui::Ui) {
        match self.floor_plan_editing() {
            Some(plan) => {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.floor_plan_controls(ui, plan, true);
                });
            }
            None => {
                ui.label("Select a floor plan, or anything in one, to draw on it here.");
            }
        }
    }

    /// The Floor Plan panel's rows for `plan`, in the panel over the
    /// viewport or in its tab (`docked`).
    fn floor_plan_controls(&mut self, ui: &mut egui::Ui, plan: InstanceId, docked: bool) {
        // The selected openings, which the presets and Flip change.
        let chosen: Vec<Opening> = Plan::of(&self.world, plan)
            .map(|read| {
                read.openings
                    .into_iter()
                    .filter(|opening| self.selection.contains(&opening.id))
                    .collect()
            })
            .unwrap_or_default();
        // The plan's roof, and whether it's selected.
        let roof = Plan::of(&self.world, plan).and_then(|read| read.roofs.first().cloned());
        let roof_selected = roof
            .as_ref()
            .is_some_and(|roof| self.selection.contains(&roof.id));
        // The selected rooms, whose finish the panel switches.
        let rooms: Vec<axcenity_procedural::floor_plan::Room> = Plan::of(&self.world, plan)
            .map(|read| {
                read.rooms
                    .into_iter()
                    .filter(|room| self.selection.contains(&room.id))
                    .collect()
            })
            .unwrap_or_default();
        let mut finish = None;
        let mut roof_click = false;
        let mut roof_shape = None;
        let mut roof_covering = None;
        let mut own_roof = false;
        let mut change = None;
        let mut show_tops = false;
        let styles = self.style_menu_state(ui.ctx(), plan);
        let input = &mut self.viewport.plan;
        let mut top_view = false;
        let mut level_above = false;
        let mut dock = false;
        let mut style = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::with_icon(icons::BLUEPRINT, "Floor Plan"));
            // Over the view it can be docked; as a tab it closes from its
            // tab, which puts it back over the view.
            if !docked
                && ui
                    .small_button(icons::SIDEBAR_SIMPLE)
                    .tip("Dock these tools as a tab beside Properties, to move like any panel. Drag this panel by its edge to move it over the view.")
                    .clicked()
            {
                dock = true;
            }
            ui.separator();
            for tool in PlanTool::ALL {
                if super::plan_tool_icons::tool_button(ui, input.tool == tool, tool)
                    .tip(tool.hint())
                    .clicked()
                {
                    input.stop();
                    input.tool = tool;
                }
            }
            ui.separator();
            ui.label("Grid");
            ui.add(
                egui::DragValue::new(&mut input.grid)
                    .range(0.0..=64.0)
                    .speed(0.05)
                    .max_decimals(2),
            )
            .tip("Units corners snap to; 0 for none. Shift while drawing snaps only to corners.");
            if super::plan_tool_icons::top_button(ui)
                .tip("Look straight down at the plan.")
                .clicked()
            {
                top_view = true;
            }
            if super::plan_tool_icons::level_button(ui)
                .tip("A new floor plan on top of this one, with the same walls, rooms and windows to change. Stairs here cut a stairwell in its floors.")
                .clicked()
            {
                level_above = true;
            }
            let tip = if roof.is_some() {
                "Select this plan's roof, to change its shape."
            } else {
                "A roof over the outside of this plan's walls, whatever their shape. Pick flat, shed, gable or hip once it's selected."
            };
            if super::plan_tool_icons::roof_button(ui, roof.is_some())
                .tip(tip)
                .clicked()
            {
                roof_click = true;
            }
            let style_card = super::plan_tool_icons::style_button(ui);
            egui::Popup::menu(&style_card).show(|ui| {
                if let Some(index) = super::style_pictures::style_menu(ui, &styles) {
                    style = Some(index);
                    ui.close();
                }
            });
            style_card.tip("Give the whole building a look in one step: its walls' cladding, trim, roof, windows and floors, on every level. Sizes and places stay as they are; undo puts it back.");
            super::plan_drawing::drawing_button(ui);
        });
        if input.tool == PlanTool::Stairs {
            ui.horizontal_wrapped(|ui| {
                for shape in StairShape::ALL {
                    let (label, tip) = match shape {
                        StairShape::Straight => ("Straight", "One straight flight."),
                        StairShape::L => ("L-Shape", "Two flights at a quarter turn, a landing between them."),
                        StairShape::U => ("U-Shape", "Two flights side by side, turning back (a half turn) at a landing across both."),
                        StairShape::Spiral => ("Spiral", "Wedge treads winding round a pole."),
                    };
                    if super::option_pictures::stair_button(ui, input.stair_shape == shape, shape, label, input.stair_turn_left)
                        .tip(tip)
                        .clicked()
                    {
                        input.stair_shape = shape;
                    }
                }
                ui.separator();
                for (left, label) in [(true, "Turn Left"), (false, "Turn Right")] {
                    if ui
                        .selectable_label(input.stair_turn_left == left, label)
                        .tip("Which way L and U stairs turn, and a spiral winds, going up.")
                        .clicked()
                    {
                        input.stair_turn_left = left;
                    }
                }
                ui.separator();
                ui.checkbox(&mut input.stair_railings, "Railings")
                    .tip("New stairs get a railing on both sides: a handrail, balusters and posts. Change a PlanStair's Railing in Properties.");
            });
        } else if let Some(kind) = input.tool.opening() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Make");
                for (index, preset) in Preset::of_kind(kind) {
                    let on = std::ptr::eq(input.preset(kind), preset);
                    if super::option_pictures::preset_button(ui, on, preset).clicked() {
                        input.pick_preset(kind, index);
                    }
                }
            });
        } else if input.tool == PlanTool::Select
            && roof_selected
            && let Some(roof) = &roof
        {
            ui.horizontal_wrapped(|ui| {
                ui.label("Roof");
                for shape in RoofShape::ALL {
                    let tip = match shape {
                        RoofShape::Flat => "One slab over the walls.",
                        RoofShape::Shed => "One slope, rising from the longest wall.",
                        RoofShape::Gable => {
                            "Slopes meeting at a ridge, with the short ends walled up."
                        }
                        RoofShape::Hip => "Every wall sloping in, meeting at hips and ridges.",
                        RoofShape::Gambrel => "A barn roof: a gable whose slopes bend, steep below and shallow above. Lower pitch and Break height set the bend.",
                        RoofShape::Mansard => "A hip roof whose slopes bend: steep sides (room for an attic storey) under a shallow top. Lower pitch and Break height set the bend.",
                        RoofShape::Saltbox => "A gable with its ridge two sevenths of the way back: a short steep front and a long shallow back over the longest wall.",
                        RoofShape::DutchGable => "A hip roof with a small gable on top at each short end. Break height sets where the gables start.",
                        RoofShape::ClippedGable => "A gable whose ends' tops are cut back by small hips. Break height sets where the hips start.",
                        RoofShape::Pyramid => "Every wall sloping in to one point over the middle.",
                    };
                    if super::option_pictures::roof_button(ui, roof.shape == shape, shape)
                        .tip(tip)
                        .clicked()
                    {
                        roof_shape = Some(shape);
                    }
                }
                ui.separator();
                roof_covering = super::roof_coverings::covering_menu(ui, roof.covering);
            });
        } else if input.tool == PlanTool::Select && !rooms.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Room");
                let all = |on: fn(&axcenity_procedural::floor_plan::Room) -> bool| {
                    rooms.iter().all(on)
                };
                for (key, label, tip, on) in [
                    ("PaintWalls", "Paint Walls", "Paint the walls' faces round the room in its WallPaint, so each side of a wall can be its own color. Paint Surfaces brushes other materials over it.", all(|r| r.paint.is_some())),
                    ("Baseboard", "Baseboards", "A trim along the walls' feet, round the doors, in the plan's TrimColor.", all(|r| r.baseboard)),
                    ("Crown", "Crown", "A moulding along the walls' tops, under the ceiling, in the plan's TrimColor.", all(|r| r.crown)),
                    ("Ceiling", "Ceiling", "A ceiling under the walls' tops.", all(|r| r.ceiling)),
                    ("HasRoof", "Roof", "A roof over the room. Off leaves it open to the sky: a courtyard, a walled yard or a garden.", all(|r| r.has_roof)),
                ] {
                    if ui.selectable_label(on, label).tip(tip).clicked() {
                        finish = Some((key, !on));
                    }
                }
                ui.separator();
                if ui
                    .button(theme::with_icon(icons::HOUSE_LINE, "Own Roof"))
                    .tip("A roof of their own over the selected rooms, such as a lower wing's: it stands on their walls (lower those walls' Height for a lower roof), and the main roof leaves them out.")
                    .clicked()
                {
                    own_roof = true;
                }
            });
        } else if input.tool == PlanTool::Select
            && let Some(first) = chosen.first()
        {
            ui.horizontal_wrapped(|ui| {
                for (index, preset) in Preset::of_kind(first.kind) {
                    let on = chosen
                        .iter()
                        .filter(|o| o.kind == first.kind)
                        .all(|o| preset.matches(o));
                    if super::option_pictures::preset_button(ui, on, preset)
                        .tip("Build the selected openings this way.")
                        .clicked()
                    {
                        change = Some(OpeningChange::Preset(index));
                    }
                }
                ui.separator();
                if ui
                    .button(theme::with_icon(icons::ARROWS_DOWN_UP, "Flip"))
                    .tip("Swap inside and outside: which way a door opens, which side a window's ledge is on.")
                    .clicked()
                {
                    change = Some(OpeningChange::Flip);
                }
                if first.kind == OpeningKind::Door
                    && ui
                        .button(theme::with_icon(icons::ARROWS_LEFT_RIGHT, "Swap Hinge"))
                        .tip("Hang a single door leaf on its other side.")
                        .clicked()
                {
                    change = Some(OpeningChange::SwapHinge);
                }
            });
            show_tops = true;
        }
        ui.label(
            egui::RichText::new(input.tool.hint())
                .small()
                .color(theme::palette(ui.ctx()).text_weak),
        );
        // Shaped tops: arches and circles, for the selected openings.
        if show_tops {
            self.opening_top_row(ui, &chosen);
        }
        self.plan_drawing(ui, plan, docked);
        if top_view {
            self.look_down_at_plan(plan);
        }
        if dock {
            self.layout.open(Pane::FloorPlan);
        }
        if let Some(change) = change {
            self.change_openings(&chosen, change);
        }
        if level_above {
            self.add_level_above(plan);
        }
        if let Some(index) = style {
            self.apply_plan_style(plan, &STYLES[index]);
        }
        if roof_click {
            match &roof {
                Some(roof) => {
                    self.viewport.plan.tool = PlanTool::Select;
                    self.select_from_viewport(Some(roof.id));
                }
                None => {
                    self.viewport.plan.tool = PlanTool::Select;
                    self.add_plan_roof(plan);
                }
            }
        }
        if let Some((key, on)) = finish {
            self.switch_rooms(&rooms, key, on);
        }
        if own_roof {
            self.give_rooms_a_roof(plan, &rooms);
        }
        if let (Some(shape), Some(roof)) = (roof_shape, &roof) {
            self.change_roof_shape(roof.id, shape);
        }
        if let (Some(covering), Some(roof)) = (roof_covering, &roof) {
            self.change_roof_covering(roof.id, covering);
        }
        self.wall_finish_row(ui, plan);
    }

    /// Builds `openings` as a preset, or flips them or swaps their hinge,
    /// as one undo step.
    pub(super) fn change_openings(&mut self, openings: &[Opening], change: OpeningChange) {
        let mut edits: Vec<(InstanceId, Vec<Edit>)> = Vec::new();
        for opening in openings {
            let list: Vec<Edit> = match change {
                OpeningChange::Preset(index) if PRESETS[index].kind == opening.kind => PRESETS
                    [index]
                    .properties()
                    .into_iter()
                    .map(|(name, value)| Edit::Property(name, value))
                    .collect(),
                OpeningChange::Preset(_) => continue,
                OpeningChange::Flip => vec![Edit::Property("Flip", Value::Bool(!opening.flip))],
                OpeningChange::SwapHinge => vec![Edit::Property(
                    "Hinge",
                    Value::EnumItem(axcenity_core::EnumItem {
                        enum_name: "PlanOpeningHinge".to_owned(),
                        item: if opening.hinge_right { "Left" } else { "Right" }.to_owned(),
                    }),
                )],
            };
            edits.push((opening.id, list));
        }
        let Some(&(first, _)) = edits.first() else {
            return;
        };
        let who = if edits.len() == 1 {
            self.world
                .get(first)
                .map_or(String::new(), |i| i.name().to_owned())
        } else {
            format!("{} Openings", edits.len())
        };
        let (key, label) = match change {
            OpeningChange::Preset(index) => ("Kind", format!("Make {who} {}", PRESETS[index].name)),
            OpeningChange::Flip => ("Flip", format!("Flip {who}")),
            OpeningChange::SwapHinge => ("Hinge", format!("Swap Hinge of {who}")),
        };
        self.change_many(Field::Property(key), label, edits);
        self.generate_frame();
    }

    /// Sets `style` on the whole building `plan` is part of: the ground
    /// floor's plan and every level, roof, window and room in it, as one
    /// undo step.
    pub(super) fn apply_plan_style(&mut self, plan: InstanceId, style: &Style) {
        if self.playing() {
            return;
        }
        let root = self.building_of(plan);
        let mut edits: Vec<(InstanceId, Vec<Edit>)> = Vec::new();
        for id in std::iter::once(root).chain(self.world.descendants(root)) {
            let Some(instance) = self.world.get(id) else {
                continue;
            };
            let list: Vec<Edit> = style
                .settings_of(instance)
                .into_iter()
                .filter(|(name, value)| instance.property(name) != Some(value))
                .map(|(name, value)| Edit::Property(name, value))
                .collect();
            if !list.is_empty() {
                edits.push((id, list));
            }
        }
        if edits.is_empty() {
            return;
        }
        let name = self
            .world
            .get(root)
            .map_or(String::new(), |i| i.name().to_owned());
        self.change_many(
            Field::Property("WallMaterial"),
            format!("Style {name} {}", style.name),
            edits,
        );
        self.generate_frame();
    }

    /// The ground floor's plan of the building `plan` is a level of.
    fn building_of(&self, plan: InstanceId) -> InstanceId {
        let mut plan = plan;
        while let Some(below) = self
            .world
            .get(plan)
            .and_then(|i| i.parent())
            .filter(|&p| self.world.get(p).map(|p| p.class()) == Some(ClassName::FloorPlan))
        {
            plan = below;
        }
        plan
    }

    /// Turns the camera to look straight down at all of `plan`.
    fn look_down_at_plan(&mut self, plan: InstanceId) {
        let Some(read) = Plan::of(&self.world, plan) else {
            return;
        };
        let points: Vec<Vec2> = read
            .walls
            .iter()
            .flat_map(|wall| [wall.start, wall.end])
            .collect();
        let (low, high) = points.iter().fold(
            (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
            |(low, high), p| (low.min(*p), high.max(*p)),
        );
        let (middle, size) = if points.is_empty() {
            (Vec2::ZERO, 40.0)
        } else {
            ((low + high) / 2.0, (high - low).max_element().max(20.0))
        };
        let center = read.to_world(middle, 0.0);
        let eye = center + axcenity_render::glam::Vec3::new(0.0, size * 1.2, 0.01);
        self.viewport.look_at(eye, center);
    }
}

/// What the Floor Plan panel does to the selected openings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum OpeningChange {
    /// Builds them as `PRESETS[index]` (those of its kind).
    Preset(usize),
    Flip,
    SwapHinge,
}

/// How many parts `plan`'s items (and its levels above) have made.
/// Every MeshPart `plan`'s items (and the levels above's) made with a
/// model made for it (a trim drawn with a trim sheet), and its model.
fn runtime_trims(world: &World, plan: InstanceId) -> Vec<(InstanceId, String)> {
    let Some(instance) = world.get(plan) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for &item in instance.children() {
        let Some(child) = world.get(item) else {
            continue;
        };
        if child.class() == ClassName::FloorPlan {
            out.extend(runtime_trims(world, item));
            continue;
        }
        for &part in child.children() {
            if let Some(Value::String(mesh)) = world.get(part).and_then(|p| p.property("MeshId"))
                && mesh.starts_with(":runtime/")
            {
                out.push((part, mesh.clone()));
            }
        }
    }
    out
}

fn made_count(world: &World, plan: InstanceId) -> usize {
    world.get(plan).map_or(0, |instance| {
        instance
            .children()
            .iter()
            .filter_map(|&id| Some((id, world.get(id)?)))
            .map(|(id, item)| {
                if item.class() == ClassName::FloorPlan {
                    made_count(world, id)
                } else {
                    item.children().len()
                }
            })
            .sum()
    })
}

fn tidy(value: f32) -> f32 {
    (value * 1000.0).round() / 1000.0 + 0.0
}

/// How high the ground is under `at` on `plan` (0 is its floor), for a
/// new stairs, ramp, column or railing to stand on: the terrain or part
/// under it, the plan's own pieces left out. None inside its walls (that
/// stands on the floor), on a level above, or with nothing under it within
/// reach.
pub(crate) fn plan_ground_under(world: &World, plan: InstanceId, at: Vec2) -> Option<f32> {
    // Most a new piece reaches down or up to the ground under it.
    const REACH: f32 = 50.0;
    // A level above stands on the one below.
    let parent = world.get(plan)?.parent()?;
    if world.get(parent)?.class() == ClassName::FloorPlan {
        return None;
    }
    let drawn = Plan::of(world, plan)?;
    if Layout::of(&drawn)
        .outlines(&drawn)
        .iter()
        .any(|outline| axcenity_procedural::floor_plan::inside(outline, at))
    {
        return None;
    }
    let origin = drawn.to_world(at, REACH);
    let ray = axcenity_scene::Ray {
        origin,
        direction: -axcenity_render::glam::Vec3::Y,
    };
    let hit = axcenity_scene::pick_hit_where(world, ray, |id| {
        id == plan || world.is_descendant_of(id, plan)
    })?;
    let up = REACH - hit.distance;
    (up > -REACH).then_some(up)
}
