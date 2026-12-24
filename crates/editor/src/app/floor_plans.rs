//! Floor plans in the editor (world building): Insert > Floor Plan, the
//! Floor Plan panel over the Scene view, what its tools do
//! (`viewport::floor_plan`), and Bake. Each change is one undo step: the
//! walls a click or a Room drag adds (with the rooms they close), a
//! corner's or wall's drag, an opening added or slid.

use super::*;
use crate::viewport::floor_plan::{PlanAction, PlanTool};
use crate::widgets::Tip;
use axcenity_core::Vector2;
use axcenity_procedural::floor_plan::{Layout, OpeningKind, Plan, inner_point, smallest_round};
use axcenity_render::glam::Vec2;

impl EditorApp {
    /// The FloorPlan the selection edits, outside Play.
    pub(super) fn floor_plan_editing(&self) -> Option<InstanceId> {
        if self.playing() {
            return None;
        }
        crate::viewport::floor_plan::editing(&self.world, self.selected)
    }

    /// Insert > Floor Plan: an empty plan on what the view looks at,
    /// selected, with the Wall tool picked so the first click starts a wall.
    pub(super) fn insert_floor_plan(&mut self) {
        let spot = self.viewport.spawn_spot(&self.world);
        let at = Vector3::new(
            tidy(self.snap.units(spot.point.x)),
            tidy(spot.point.y),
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
    /// as one step. It's selected, so its size can be changed.
    pub(super) fn add_plan_opening(
        &mut self,
        plan: InstanceId,
        wall: InstanceId,
        kind: OpeningKind,
        offset: f32,
    ) {
        let (width, height, sill) = kind.defaults();
        let name = tree::unique_name(&self.world, plan, kind.name());
        let opening = self.new_plan_item(
            ClassName::PlanOpening,
            &name,
            vec![
                ("Wall", Value::Instance(Some(wall))),
                (
                    "Kind",
                    Value::EnumItem(axcenity_core::EnumItem {
                        enum_name: "PlanOpeningKind".to_owned(),
                        item: kind.name().to_owned(),
                    }),
                ),
                ("Offset", Value::Number(f64::from(tidy(offset)))),
                ("Width", Value::Number(f64::from(width))),
                ("Height", Value::Number(f64::from(height))),
                ("Sill", Value::Number(f64::from(sill))),
            ],
        );
        self.place_in_plan(plan, vec![opening], format!("Add {name}"));
        self.select_from_viewport(Some(opening));
    }

    /// Bake for a FloorPlan or anything in one: every part its walls,
    /// openings and rooms made becomes ordinary parts in a Model where the
    /// plan was, and the plan is removed, as one undo step.
    pub(super) fn bake_floor_plan(&mut self, plan: InstanceId) {
        if self.playing() {
            return;
        }
        self.generate_frame();
        let Some(instance) = self.world.get(plan) else {
            return;
        };
        let name = instance.name().to_owned();
        let Some(parent) = instance.parent() else {
            return;
        };
        let results: Vec<InstanceId> = instance
            .children()
            .iter()
            .flat_map(|&item| self.world.get(item).map(|i| i.children().to_vec()))
            .flatten()
            .collect();
        if results.is_empty() {
            self.output.warning(format!(
                "{name} hasn't made anything to bake: draw some walls first."
            ));
            return;
        }
        let before = self.world.clone();
        let model = self
            .world
            .create(ClassName::Model)
            .expect("a Model can be made");
        for &id in &results {
            let _ = self.world.set_parent(id, Some(model));
        }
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
        self.output
            .info(format!("Baked {name}: {} parts.", results.len()));
    }

    /// The Floor Plan panel: the tools, the grid and a view from above, at
    /// the top of the viewport while a plan is edited.
    pub(super) fn floor_plan_panel(&mut self, ctx: &egui::Context, viewport: egui::Rect) {
        let Some(plan) = self.floor_plan_editing() else {
            return;
        };
        let below_bar = super::viewport_bar::below_bar(viewport, self.viewport_bar);
        let input = &mut self.viewport.plan;
        let mut top_view = false;
        egui::Area::new(egui::Id::new("floor plan panel"))
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(egui::pos2(below_bar.center().x, below_bar.min.y + 10.0))
            .constrain_to(below_bar)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .corner_radius(0)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(theme::with_icon(icons::BLUEPRINT, "Floor Plan"));
                            ui.separator();
                            for tool in PlanTool::ALL {
                                let icon = match tool {
                                    PlanTool::Select => icons::CURSOR,
                                    PlanTool::Wall => icons::LINE_SEGMENTS,
                                    PlanTool::Room => icons::SQUARE,
                                    PlanTool::Door => icons::DOOR,
                                    PlanTool::Window => icons::FRAME_CORNERS,
                                    PlanTool::Opening => icons::DOOR_OPEN,
                                };
                                if ui
                                    .selectable_label(
                                        input.tool == tool,
                                        theme::with_icon(icon, tool.label()),
                                    )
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
                            if ui
                                .button(theme::with_icon(icons::ARROW_LINE_DOWN, "Top"))
                                .tip("Look straight down at the plan.")
                                .clicked()
                            {
                                top_view = true;
                            }
                        });
                        ui.label(
                            egui::RichText::new(input.tool.hint())
                                .small()
                                .color(theme::palette(ui.ctx()).text_weak),
                        );
                    });
            });
        if top_view {
            self.look_down_at_plan(plan);
        }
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

fn tidy(value: f32) -> f32 {
    (value * 1000.0).round() / 1000.0 + 0.0
}
