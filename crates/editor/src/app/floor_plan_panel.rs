//! The Floor Plan panel's layout (Paul's 2026-12-24 "simpler, easier to
//! grasp"): the work in the order a building goes up, one step at a time
//! (Walls and rooms, Doors and windows, Stairs and levels, Roof, Porch and
//! beams, Finishes), each showing only its own tools, the options for the
//! tool picked or the thing selected, and one line on what to do next.
//! The step follows what's selected and the tool the ribbon picks, so the
//! options for a selected door or roof are always in front. What the
//! buttons do is in `floor_plans.rs` and its neighbours; this file only
//! lays them out.

use super::floor_plans::OpeningChange;
use super::material_picker::PickedMaterial;
use super::plan_presets::{Row, SavedAsk, SavedKind, saved_presets_row};
use super::*;
use crate::viewport::floor_plan::PlanTool;
use crate::widgets::Tip;
use axcenity_procedural::floor_plan::{
    Opening, OpeningKind, Plan, Preset, Roof, RoofShape, Room, STYLES, StairShape, pyramid_fits,
};

/// A step of the panel: one part of the building's work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Step {
    #[default]
    Walls,
    Openings,
    Stairs,
    Roof,
    Structure,
    Finishes,
}

impl Step {
    pub(crate) const ALL: [Step; 6] = [
        Step::Walls,
        Step::Openings,
        Step::Stairs,
        Step::Roof,
        Step::Structure,
        Step::Finishes,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Step::Walls => "Walls & Rooms",
            Step::Openings => "Doors & Windows",
            Step::Stairs => "Stairs & Levels",
            Step::Roof => "Roof",
            Step::Structure => "Porch & Beams",
            Step::Finishes => "Finishes",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Step::Walls => icons::WALL,
            Step::Openings => icons::DOOR,
            Step::Stairs => icons::STAIRS,
            Step::Roof => icons::HOUSE_LINE,
            Step::Structure => icons::COLUMNS,
            Step::Finishes => icons::PAINT_ROLLER,
        }
    }

    fn number(self) -> usize {
        Step::ALL.iter().position(|&s| s == self).unwrap_or(0) + 1
    }

    /// Whether the plan has what this step adds yet, for its tick.
    fn has_any(self, plan: &Plan) -> bool {
        match self {
            Step::Walls => !plan.walls.is_empty(),
            Step::Openings => {
                !plan.openings.is_empty()
                    || !plan.fixtures.is_empty()
                    || !plan.ceiling_lights.is_empty()
            }
            Step::Stairs => !plan.stairs.is_empty() || !plan.ramps.is_empty(),
            Step::Roof => !plan.roofs.is_empty(),
            Step::Structure => {
                !plan.porches.is_empty() || !plan.columns.is_empty() || !plan.beams.is_empty()
            }
            Step::Finishes => false,
        }
    }

    fn tip(self) -> &'static str {
        match self {
            Step::Walls => "Draw the outside walls and the rooms inside them.",
            Step::Openings => {
                "Put doors, windows and plain openings in the walls, fixtures such as a meter, a hose tap or a lantern on them, and lights on the ceilings."
            }
            Step::Stairs => {
                "Add stairs, ramps and railings, and a level above for the stairs to reach."
            }
            Step::Roof => {
                "Put a roof over the walls, pick its shape and what covers it, and add skylights and chimneys."
            }
            Step::Structure => "Add a porch along a wall, and columns and beams.",
            Step::Finishes => {
                "Give the whole building a style, and pick what covers the walls and floors."
            }
        }
    }

    /// Its tip in the list of steps: what it's for and its tools.
    fn list_tip(self) -> String {
        let mut names: Vec<&str> = self.tools()[1..].iter().map(|t| t.label()).collect();
        names.extend(match self {
            Step::Stairs => &["Add Level"][..],
            Step::Roof => &["Roof"][..],
            Step::Finishes => &["Style", "Wall finishes", "Floor"][..],
            _ => &[][..],
        });
        format!("{} Here: {}.", self.tip(), names.join(", "))
    }

    /// The drawing tools it shows, Select first in every step.
    pub(crate) fn tools(self) -> &'static [PlanTool] {
        match self {
            Step::Walls => &[PlanTool::Select, PlanTool::Wall, PlanTool::Room],
            Step::Openings => &[
                PlanTool::Select,
                PlanTool::Door,
                PlanTool::Window,
                PlanTool::Opening,
                PlanTool::Fixture,
                PlanTool::CeilingLight,
                PlanTool::Bay,
                PlanTool::Balcony,
            ],
            Step::Stairs => &[
                PlanTool::Select,
                PlanTool::Stairs,
                PlanTool::Ramp,
                PlanTool::Railing,
            ],
            Step::Roof => &[
                PlanTool::Select,
                PlanTool::Roof,
                PlanTool::Skylight,
                PlanTool::Chimney,
                PlanTool::Gutter,
                PlanTool::Downspout,
            ],
            Step::Structure => &[
                PlanTool::Select,
                PlanTool::Porch,
                PlanTool::Fence,
                PlanTool::Column,
                PlanTool::Beam,
            ],
            Step::Finishes => &[PlanTool::Select],
        }
    }

    /// The step a drawing tool belongs to (Select belongs to every one).
    pub(crate) fn of_tool(tool: PlanTool) -> Option<Step> {
        if tool == PlanTool::Select {
            return None;
        }
        Step::ALL.into_iter().find(|s| s.tools().contains(&tool))
    }

    /// The step that edits a selected `class`, if it has one of its own.
    pub(crate) fn of_class(class: ClassName) -> Option<Step> {
        match class {
            ClassName::PlanOpening
            | ClassName::PlanFixture
            | ClassName::PlanCeilingLight
            | ClassName::PlanBay
            | ClassName::PlanBalcony => Some(Step::Openings),
            ClassName::PlanStair | ClassName::PlanRamp | ClassName::PlanRailing => {
                Some(Step::Stairs)
            }
            ClassName::PlanRoof
            | ClassName::PlanSkylight
            | ClassName::PlanChimney
            | ClassName::PlanGutter
            | ClassName::PlanDownspout => Some(Step::Roof),
            ClassName::PlanPorch
            | ClassName::PlanFence
            | ClassName::PlanColumn
            | ClassName::PlanBeam => Some(Step::Structure),
            ClassName::PlanWall | ClassName::PlanRoom => Some(Step::Walls),
            _ => None,
        }
    }

    /// What to do in it with Select picked, for the hint line.
    fn select_hint(self, selected: bool) -> &'static str {
        match (self, selected) {
            (Step::Walls, false) => {
                "Pick Wall or Room, then draw in the Scene view. With Select, click a corner to change its angles, or drag it (Point) or a wall's line (Edge) to move it."
            }
            (Step::Walls, true) => {
                "Drag a corner (Point) or the wall's line (Edge) to move it, or click a corner to change its angles. Its height and thickness are in Properties."
            }
            (Step::Openings, false) => {
                "Pick Door, Window or Opening and a style below, then click a wall. With Select, click one to change it."
            }
            (Step::Openings, true) => {
                "Drag it along its wall, or drag its edges to resize it. Pick a style below to rebuild it in that style."
            }
            (Step::Stairs, _) => {
                "Add a level first, so stairs have a floor to climb to. Drag the end of a flight to move it."
            }
            (Step::Roof, _) => {
                "Add a roof, then pick its shape and covering below. Drag its handles in the Scene view to change the pitch."
            }
            (Step::Structure, _) => {
                "Pick Porch, Column or Beam and draw in the Scene view. Sizes are in Properties."
            }
            (Step::Finishes, false) => {
                "Pick a style for the whole building, or select a room or a wall to change only its finish."
            }
            (Step::Finishes, true) => "These change only what's selected.",
        }
    }
}

/// The step shown, and what was selected and picked when the panel last
/// looked, so it can follow a new selection or tool.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct StepState {
    step: Step,
    seen: Option<(Option<InstanceId>, PlanTool)>,
}

fn step_id() -> egui::Id {
    egui::Id::new("floor plan panel step")
}

/// The step the panel shows now.
pub(crate) fn shown_step(ctx: &egui::Context) -> Step {
    ctx.data(|d| d.get_temp::<StepState>(step_id()))
        .unwrap_or_default()
        .step
}

/// Shows `step` and takes `selected` and `tool` as already seen, so a
/// plan just inserted (its selection and tool new) doesn't take it back to
/// the step they'd show: what search's Roof does.
pub(crate) fn show_step_with(
    ctx: &egui::Context,
    step: Step,
    selected: Option<InstanceId>,
    tool: PlanTool,
) {
    ctx.data_mut(|d| {
        let state = d.get_temp_mut_or_default::<StepState>(step_id());
        state.step = step;
        state.seen = Some((selected, tool));
    });
}

/// Shows `step`, as clicking it does.
pub(crate) fn show_step(ctx: &egui::Context, step: Step) {
    ctx.data_mut(|d| {
        let state = d.get_temp_mut_or_default::<StepState>(step_id());
        state.step = step;
    });
}

/// What the step-specific part of the panel asked for, done after it's
/// drawn.
#[derive(Default)]
struct Asks {
    top_view: bool,
    /// A new height for the level's walls, floor to ceiling.
    storey: Option<f64>,
    level_above: bool,
    roof_click: bool,
    /// A floor of the house picked in the floor switch, to edit instead.
    go_floor: Option<InstanceId>,
    style: Option<usize>,
    /// Your own presets' rows (`plan_presets.rs`).
    saved: Option<SavedAsk>,
    finish: Option<(&'static str, bool)>,
    own_roof: bool,
    // Drawn roofs:
    draw_by_hand: bool,
    roof_shape: Option<RoofShape>,
    roof_covering: Option<axcenity_procedural::floor_plan::RoofCovering>,
    change: Option<OpeningChange>,
    center_labels: bool,
    floor: Option<PickedMaterial>,
    // Gutter layout:
    fewer_gutters: bool,
    gutters: Option<super::plan_gutters::GutterChoice>,
    // Simple porches:
    porch: Option<super::porch_options::PorchAsk>,
    // Downspout pieces:
    gutter_pieces: Option<super::plan_gutter_pieces::PieceAsk>,
    // Wall fixtures:
    fixture: Option<super::wall_fixtures::FixtureAsk>,
    ceiling: Option<super::ceiling_lights::CeilingAsk>,
    // Bay windows:
    bay: Option<super::bay_windows::BayAsk>,
    balcony: Option<super::balconies::BalconyAsk>,
}

impl EditorApp {
    /// The Floor Plan panel's rows for `plan`, in the panel over the
    /// viewport or in its tab (`docked`).
    pub(super) fn floor_plan_controls(
        &mut self,
        ui: &mut egui::Ui,
        plan: InstanceId,
        docked: bool,
    ) {
        if !docked {
            ui.set_max_width(420.0);
        }
        let (chosen, rooms, roof) = self.plan_picks(plan);
        let step = self.shown_plan_step(ui.ctx());
        let mut asks = Asks::default();

        self.panel_header(ui, plan, &mut asks);
        ui.add_space(2.0);
        crate::widgets::divider(ui);
        ui.add_space(4.0);
        // The steps and their tools are in the pill along the Scene View's
        // bottom (`floor_plan_pill`); this menu has the step's settings.
        self.step_contents(ui, plan, step, &chosen, &rooms, roof.as_ref(), &mut asks);

        // The drawing, under it all.
        self.plan_drawing(ui, plan, docked);
        self.do_panel_asks(plan, asks, &chosen, &rooms, roof.as_ref());
    }

    /// What the panel and the pill act on: the selected openings (which
    /// the presets and Flip change), the selected rooms (whose finishes and
    /// roof they switch) and the roof the Roof step changes (the selected
    /// one, else the plan's first).
    fn plan_picks(&self, plan: InstanceId) -> (Vec<Opening>, Vec<Room>, Option<Roof>) {
        let read = Plan::of(&self.world, plan);
        let selected = |id: &InstanceId| self.selection.contains(id);
        // The selected openings, which the presets and Flip change.
        let chosen: Vec<Opening> = read
            .as_ref()
            .map(|r| {
                r.openings
                    .iter()
                    .filter(|o| selected(&o.id))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        // The selected rooms, whose finishes and roof the panel switches.
        let rooms: Vec<Room> = read
            .as_ref()
            .map(|r| {
                r.rooms
                    .iter()
                    .filter(|o| selected(&o.id))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        // The roof the Roof step changes: the selected one, else the plan's
        // first.
        let roofs: Vec<Roof> = read.as_ref().map(|r| r.roofs.clone()).unwrap_or_default();
        // With none on this floor, the house's roof on the top floor, which
        // Add Roof makes from any floor.
        let roof = roofs
            .iter()
            .find(|r| selected(&r.id))
            .or(roofs.first())
            .cloned()
            .or_else(|| {
                let top = self.top_floor_of(plan);
                (top != plan)
                    .then(|| Plan::of(&self.world, top))
                    .flatten()
                    .and_then(|r| r.roofs.first().cloned())
            });
        (chosen, rooms, roof)
    }

    /// The Roof step's card, with `plan` edited and `roof` the one the step
    /// shows: selects that roof, or with none adds one on the house's top
    /// floor, whichever floor is edited.
    pub(super) fn click_roof_card(&mut self, plan: InstanceId, roof: Option<&Roof>) {
        self.viewport.plan.tool = PlanTool::Select;
        match roof {
            Some(roof) => self.select_from_viewport(Some(roof.id)),
            None => self.add_plan_roof(self.top_floor_of(plan)),
        }
    }

    /// The roof the Roof step shows while `plan` is edited.
    #[cfg(test)]
    pub(super) fn shown_roof(&self, plan: InstanceId) -> Option<Roof> {
        self.plan_picks(plan).2
    }

    /// The step shown; a step shown with another step's tool still picked
    /// (from the pill, or by selecting) goes back to Select, so the tool lit
    /// and the hint are always this step's.
    fn shown_plan_step(&mut self, ctx: &egui::Context) -> Step {
        let step = self.follow_step(ctx);
        if !step.tools().contains(&self.viewport.plan.tool) {
            self.viewport.plan.tool = PlanTool::Select;
        }
        step
    }

    /// The pill along the Scene View's bottom while `plan` is edited
    /// (Paul 2026-12-29: B's pill for in-view sub-tools): the six steps,
    /// then the shown step's tools and the cards that add what it's about.
    /// Their settings are in the Floor Plan menu.
    pub(super) fn floor_plan_pill(
        &mut self,
        ctx: &egui::Context,
        scene: egui::Rect,
        plan: InstanceId,
    ) {
        let (chosen, rooms, roof) = self.plan_picks(plan);
        let step = self.shown_plan_step(ctx);
        let done: Vec<Step> = Plan::of(&self.world, plan)
            .map(|r| Step::ALL.into_iter().filter(|s| s.has_any(&r)).collect())
            .unwrap_or_default();
        let mut asks = Asks::default();
        let floors = self.floor_switch(plan);
        let named = super::scene_pill::names_fit(ctx, scene, "floor plan", step.label());
        super::scene_pill::scene_pill(ctx, scene, "floor plan", |ui| {
            if let Some(pick) = floor_chip(ui, plan, &floors) {
                asks.go_floor = Some(pick);
            }
            step_chips(ui, step, &done, named);
            super::scene_pill::divider(ui);
            self.step_tools(ui, plan, step, roof.as_ref(), &mut asks);
            if named {
                let width = ui.min_rect().width();
                super::scene_pill::named_width(ui.ctx(), "floor plan", step.label(), width);
            }
        });
        self.do_panel_asks(plan, asks, &chosen, &rooms, roof.as_ref());
    }

    /// The shown step's tools, Select first, with the card that adds what
    /// the step is about (Add Level, the roof, Style) after it.
    fn step_tools(
        &mut self,
        ui: &mut egui::Ui,
        plan: InstanceId,
        step: Step,
        roof: Option<&Roof>,
        asks: &mut Asks,
    ) {
        let styles = (step == Step::Finishes).then(|| self.style_menu_state(ui.ctx(), plan));
        let input = &mut self.viewport.plan;
        let mut picked = None;
        // The tool that just placed one, a click away.
        let again = input
            .again
            .filter(|t| input.tool == PlanTool::Select && step.tools().contains(t));
        let again_name = again.map(|t| super::wall_fixtures::tool_name(t, input.fixture_kind));
        let mut another = false;
        ui.horizontal(|ui| {
            let (select, tools) = step.tools().split_at(1);
            let mut tool_card = |ui: &mut egui::Ui, tool: PlanTool| {
                let name = super::wall_fixtures::tool_name(tool, input.fixture_kind);
                if super::plan_tool_icons::tool_button(ui, input.tool == tool, tool, name)
                    .tip(tool.hint())
                    .clicked()
                {
                    input.stop();
                    input.tool = tool;
                    input.again = None;
                    picked = Some(tool);
                }
            };
            // Select, then what the step adds, then its drawing tools.
            tool_card(ui, select[0]);
            if let Some(name) = again_name {
                another = ui
                    .button(format!("{} Another {name}", icons::PLUS))
                    .tip("Place one more with the same tool. A tool goes back to Select after each piece, so the next click picks things again.")
                    .clicked();
            }
            match step {
                Step::Stairs => {
                    if super::plan_tool_icons::level_button(ui)
                        .tip("A new floor plan on top of this one, with the same walls, rooms and windows to change. Stairs here cut a stairwell in its floors.")
                        .clicked()
                    {
                        asks.level_above = true;
                    }
                }
                Step::Roof => {
                    let tip = if roof.is_some() {
                        "Select the roof, to see its handles in the Scene view and its settings in Properties."
                    } else {
                        "A roof over the outside of this plan's walls, whatever their shape."
                    };
                    if super::plan_tool_icons::roof_button(ui, roof.is_some())
                        .tip(tip)
                        .clicked()
                    {
                        asks.roof_click = true;
                    }
                }
                Step::Finishes => {
                    let style_card = super::plan_tool_icons::style_button(ui);
                    if let Some(styles) = &styles {
                        egui::Popup::menu(&style_card).show(|ui| {
                            if let Some(index) = super::style_pictures::style_menu(ui, styles) {
                                asks.style = Some(index);
                                ui.close();
                            }
                        });
                    }
                    style_card.tip("Give the whole building a look in one step: its walls' cladding, trim, roof, windows and floors, on every level. Sizes and places stay as they are; undo puts it back.");
                }
                _ => {}
            }
            for &tool in tools {
                tool_card(ui, tool);
            }
            // Stairs are drawn inside the house, which a view from outside
            // hides: the view from above is a click away.
            if input.tool == PlanTool::Stairs
                && ui
                    .button(theme::with_icon(icons::EYE, "Top view"))
                    .tip("Look straight down to draw the stairs inside: the floors above are left out of the view.")
                    .clicked()
            {
                asks.top_view = true;
            }
        });
        if let Some(tool) = again.filter(|_| another) {
            let input = &mut self.viewport.plan;
            input.stop();
            input.tool = tool;
            input.again = None;
            picked = Some(tool);
        }
        if let Some(tool) = picked {
            self.go_to_floor_for(tool);
            self.show_pieces_for(tool);
        }
    }

    /// A Floor Plan tool picked from the panel: one with pieces to pick
    /// (Door, Window, Stairs...) shows them in the Place panel, where
    /// their styles are; a drawing tool (Wall, Room) leaves it be.
    pub(in crate::app) fn show_pieces_for(&mut self, tool: PlanTool) {
        if let Some(section) = super::place_building::section_of(tool) {
            self.open_place(Some(super::place_browser::Shelf::Section(section)));
        }
    }

    /// One step's title, its options and the line on what to do next.
    #[allow(clippy::too_many_arguments)]
    fn step_contents(
        &mut self,
        ui: &mut egui::Ui,
        plan: InstanceId,
        step: Step,
        chosen: &[Opening],
        rooms: &[Room],
        roof: Option<&Roof>,
        asks: &mut Asks,
    ) {
        let older_gutters = step == Step::Roof && !self.roofs_with_every_gutter(plan).is_empty();
        ui.label(
            egui::RichText::new(format!("{}. {}", step.number(), step.label()))
                .strong()
                .color(theme::palette(ui.ctx()).text_strong),
        )
        .tip(step.tip());

        // What to do next: the picked tool's how-to, or the step's.
        let anything_selected = self.selection.iter().any(|&id| {
            id != plan
                && self
                    .world
                    .get(id)
                    .is_some_and(|i| Step::of_class(i.class()).is_some())
        });
        let tool = self.viewport.plan.tool;
        let hint = if tool == PlanTool::Select && step == Step::Walls && !rooms.is_empty() {
            "Double-click the room in the drawing to name it, and drag its name there to move the label. Its walls' and floor's finishes are in step 6."
        } else if tool == PlanTool::Select {
            step.select_hint(anything_selected)
        } else {
            tool.hint()
        };
        hint_line(ui, hint);
        if tool == PlanTool::Select {
            self.plan_pick_switch(ui);
        }
        // Your own presets, read again if their folder changed.
        self.refresh_plan_presets();
        let has_project = self.project.is_some();

        // The options for the tool picked or for what's selected.
        if matches!(step, Step::Openings) {
            asks.fixture = self.fixture_options(ui, plan);
            asks.ceiling = self.ceiling_light_options(ui, plan);
            asks.bay = self.bay_options(ui, plan);
            asks.balcony = self.balcony_options(ui, plan);
        }
        let input = &mut self.viewport.plan;
        match step {
            Step::Walls => {
                if input.tool == PlanTool::Select && !rooms.is_empty() {
                    options(
                        ui,
                        &selection_title(
                            "Room",
                            &rooms.iter().map(|r| r.id).collect::<Vec<_>>(),
                            &self.world,
                        ),
                        |ui| {
                            room_toggles(
                                ui,
                                rooms,
                                asks,
                                &[
                                    (
                                        "Ceiling",
                                        "Ceiling",
                                        "A ceiling under the walls' tops.",
                                        |r: &Room| r.ceiling,
                                    ),
                                    (
                                        "HasRoof",
                                        "Roof Over It",
                                        "A roof over the room. Off leaves it open to the sky: a courtyard, a walled yard or a garden.",
                                        |r: &Room| r.has_roof,
                                    ),
                                ],
                            );
                            let moved = rooms.iter().any(|r| label_moved(&self.world, r.id));
                            if moved
                                && ui
                                    .button(theme::with_icon(icons::CROSSHAIR, "Center Label"))
                                    .tip("Put the room's name and area back in the middle of the room in the drawing.")
                                    .clicked()
                            {
                                asks.center_labels = true;
                            }
                        },
                    );
                }
                // A DXF drawing to trace the walls over.
                self.underlay_section(ui, plan);
            }
            Step::Openings => {
                if input.tool == PlanTool::Select
                    && let Some(first) = chosen.first()
                {
                    let ids: Vec<InstanceId> = chosen.iter().map(|o| o.id).collect();
                    options(
                        ui,
                        &selection_title(kind_name(first.kind), &ids, &self.world),
                        |ui| {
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
                                        asks.change = Some(OpeningChange::Preset(index));
                                    }
                                }
                            });
                            let row = Row {
                                presets: &self.plan_presets,
                                world: &self.world,
                                has_project,
                            };
                            saved_presets_row(
                                ui,
                                row,
                                SavedKind::of_opening(first.kind),
                                &ids,
                                Some(first.id),
                                &mut asks.saved,
                            );
                            ui.horizontal_wrapped(|ui| {
                            if ui
                                .button(theme::with_icon(icons::ARROWS_DOWN_UP, "Flip"))
                                .tip("Swap inside and outside: which way a door opens, which side a window's ledge is on.")
                                .clicked()
                            {
                                asks.change = Some(OpeningChange::Flip);
                            }
                            if first.kind == OpeningKind::Door
                                && ui
                                    .button(theme::with_icon(icons::ARROWS_LEFT_RIGHT, "Swap Hinge"))
                                    .tip("Hang a single door leaf on its other side.")
                                    .clicked()
                            {
                                asks.change = Some(OpeningChange::SwapHinge);
                            }
                        });
                            // Shaped tops: arches, circles and free shapes.
                            self.opening_top_row(ui, chosen);
                            // Heads and sills outside: by the wall, or picked.
                            self.opening_surround_rows(ui, chosen);
                            // Awnings and canopies over them outside.
                            self.opening_canopy_rows(ui, chosen);
                            // How the doors' leaves are made: glass, panels,
                            // planks.
                            self.door_style_row(ui, chosen);
                            // Garage doors: how they open, their panels
                            // and window row.
                            self.garage_door_rows(ui, chosen);
                            // How their glass is divided: grids, diamonds,
                            // leaded and stained glass.
                            self.opening_grille_rows(ui, chosen);
                            // Architectural materials: the doors' leaves.
                            self.door_material_row(ui, chosen);
                            // What's by a door outside: its light, bell,
                            // number and mailbox.
                            self.door_detail_rows(ui, chosen);
                        },
                    );
                } else if let Some(kind) = input.tool.opening() {
                    options(
                        ui,
                        &format!("New {}", kind_name(kind).to_lowercase()),
                        |ui| {
                            ui.horizontal_wrapped(|ui| {
                            let saved = SavedKind::of_opening(kind);
                            let own = self.plan_presets.picked_for_new(saved).is_some();
                            for (index, preset) in Preset::of_kind(kind) {
                                let on = !own && std::ptr::eq(input.preset(kind), preset);
                                if super::option_pictures::preset_button(ui, on, preset)
                                    .tip("Doors or windows put in a wall from now on are built this way.")
                                    .clicked()
                                {
                                    input.pick_preset(kind, index);
                                    asks.saved = Some(SavedAsk::ForNew { kind: saved, file: None });
                                }
                            }
                        });
                            let row = Row {
                                presets: &self.plan_presets,
                                world: &self.world,
                                has_project,
                            };
                            saved_presets_row(
                                ui,
                                row,
                                SavedKind::of_opening(kind),
                                &[],
                                None,
                                &mut asks.saved,
                            );
                        },
                    );
                }
            }
            Step::Stairs => {
                let own = self
                    .plan_presets
                    .picked_for_new(SavedKind::Stairs)
                    .is_some();
                if input.tool == PlanTool::Stairs {
                    options(ui, "New stairs", |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for shape in StairShape::ALL {
                                let (label, tip) = match shape {
                                    StairShape::Straight => ("Straight", "One straight flight."),
                                    StairShape::L => ("L-Shape", "Two flights at a quarter turn, a landing between them."),
                                    StairShape::U => ("U-Shape", "Two flights side by side, turning back (a half turn) at a landing across both."),
                                    StairShape::Spiral => ("Spiral", "Wedge treads winding round a pole."),
                                };
                                let on = !own && input.stair_shape == shape;
                                if super::option_pictures::stair_button(ui, on, shape, label, input.stair_turn_left)
                                    .tip(tip)
                                    .clicked()
                                {
                                    input.stair_shape = shape;
                                    asks.saved = Some(SavedAsk::ForNew { kind: SavedKind::Stairs, file: None });
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            for (left, label) in [(true, "Turn Left"), (false, "Turn Right")] {
                                if ui
                                    .selectable_label(input.stair_turn_left == left, label)
                                    .tip("Which way L and U stairs turn, and a spiral winds, going up.")
                                    .clicked()
                                {
                                    input.stair_turn_left = left;
                                }
                            }
                        });
                        // Stair styles and undersides.
                        super::stair_styles::new_stair_rows(ui, input);
                        // Stair handles and railings at creation: after the
                        // style, which picks its own railing here.
                        super::new_railings::railing_switch_row(
                            ui,
                            (&mut input.stair_railings, &mut input.stair_railing_style),
                            "New stairs get no railing. Change a stair's railing in Properties.",
                        );
                        let row = Row {
                            presets: &self.plan_presets,
                            world: &self.world,
                            has_project,
                        };
                        saved_presets_row(ui, row, SavedKind::Stairs, &[], None, &mut asks.saved);
                    });
                } else if input.tool == PlanTool::Ramp {
                    // Stair handles and railings at creation. A ramp drawn
                    // on from another keeps that one's railing.
                    options(ui, "New ramp", |ui| {
                        super::new_railings::railing_switch_row(
                            ui,
                            (&mut input.ramp_railings, &mut input.ramp_railing_style),
                            "New ramps get no railing. Change a ramp's railing in Properties.",
                        );
                    });
                } else if input.tool == PlanTool::Select {
                    // Selected stairs: your presets build them, and Save
                    // as Preset keeps the first.
                    let stairs: Vec<InstanceId> = self
                        .selection
                        .iter()
                        .copied()
                        .filter(|&id| {
                            self.world
                                .get(id)
                                .is_some_and(|i| i.class() == ClassName::PlanStair)
                        })
                        .collect();
                    if let Some(&first) = stairs.first() {
                        options(ui, &selection_title("Stairs", &stairs, &self.world), |ui| {
                            let row = Row {
                                presets: &self.plan_presets,
                                world: &self.world,
                                has_project,
                            };
                            saved_presets_row(
                                ui,
                                row,
                                SavedKind::Stairs,
                                &stairs,
                                Some(first),
                                &mut asks.saved,
                            );
                            // Stair styles and undersides.
                            self.stair_look_rows(ui, plan);
                        });
                    } else {
                        // Stair styles and undersides: what's under ramps.
                        let ramps: Vec<InstanceId> = self
                            .selection
                            .iter()
                            .copied()
                            .filter(|&id| {
                                self.world
                                    .get(id)
                                    .is_some_and(|i| i.class() == ClassName::PlanRamp)
                            })
                            .collect();
                        if !ramps.is_empty() {
                            options(ui, &selection_title("Ramp", &ramps, &self.world), |ui| {
                                self.stair_look_rows(ui, plan);
                            });
                        }
                    }
                }
            }
            Step::Roof => {
                if input.tool == PlanTool::Roof {
                    options(ui, "Draw Roof", |ui| {
                        super::plan_drawn_roofs::tool_shapes(ui, input);
                    });
                }
                if let Some(roof) = roof {
                    let title = selection_title("Roof", &[roof.id], &self.world);
                    options(ui, &title, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for shape in RoofShape::ALL {
                                if super::option_pictures::roof_button(
                                    ui,
                                    roof.shape == shape,
                                    shape,
                                )
                                .tip(roof_tip(shape))
                                .clicked()
                                {
                                    asks.roof_shape = Some(shape);
                                }
                            }
                        });
                        if roof.shape == RoofShape::Pyramid
                            && Plan::of(&self.world, plan)
                                .is_some_and(|read| !pyramid_fits(&read, roof))
                        {
                            hint_line(
                                ui,
                                "This plan has an inside corner, so its slopes can't all meet in one point: it's built as a hip roof.",
                            );
                        }
                        asks.roof_covering =
                            super::roof_coverings::covering_menu(ui, roof.covering);
                        self.roof_trim_rows(ui, roof);
                        asks.gutters = super::plan_gutters::gutter_row(ui, roof);
                        self.plan_vent_rows(ui, plan, roof);
                        if roof.outline.is_empty() {
                            asks.draw_by_hand = super::plan_drawn_roofs::draw_it_button(ui);
                        }
                        asks.gutter_pieces = super::plan_gutter_pieces::Pieces {
                            browser: &mut self.asset_browser,
                            world: &self.world,
                            selection: &self.selection,
                        }
                        .rows(ui, roof);
                        if older_gutters {
                            asks.fewer_gutters = super::plan_gutters::fewer_gutters_button(ui);
                        }
                    });
                }
                if tool == PlanTool::Select && !rooms.is_empty() {
                    let ids: Vec<InstanceId> = rooms.iter().map(|r| r.id).collect();
                    options(ui, &selection_title("Room", &ids, &self.world), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .button(theme::with_icon(icons::HOUSE_LINE, "Own Roof"))
                                .tip("A roof of their own over the selected rooms, such as a lower wing's: it stands on their walls (lower those walls' Height for a lower roof), and the main roof leaves them out.")
                                .clicked()
                            {
                                asks.own_roof = true;
                            }
                        });
                    });
                }
            }
            Step::Structure => asks.porch = self.porch_options(ui, plan),
            Step::Finishes => {
                if input.tool == PlanTool::Select && !rooms.is_empty() {
                    let ids: Vec<InstanceId> = rooms.iter().map(|r| r.id).collect();
                    options(ui, &selection_title("Room", &ids, &self.world), |ui| {
                        room_toggles(
                            ui,
                            rooms,
                            asks,
                            &[
                                (
                                    "PaintWalls",
                                    "Paint Walls",
                                    "Paint the walls' faces round the room in its WallPaint, so each side of a wall can be its own color. Paint Surfaces brushes other materials over it.",
                                    |r: &Room| r.paint.is_some(),
                                ),
                                (
                                    "Baseboard",
                                    "Baseboards",
                                    "A trim along the walls' feet, round the doors, in the plan's TrimColor.",
                                    |r: &Room| r.baseboard,
                                ),
                                (
                                    "Crown",
                                    "Crown",
                                    "A moulding along the walls' tops, under the ceiling, in the plan's TrimColor.",
                                    |r: &Room| r.crown,
                                ),
                            ],
                        );
                        asks.floor = self.floor_picker(ui, rooms);
                    });
                }
                options(ui, "Wall finishes", |ui| self.wall_finish_row(ui, plan));
                // Architectural materials: the plan's trims.
                options(ui, "Trim", |ui| self.trim_material_row(ui, plan));
                options(ui, "Your styles", |ui| {
                    let row = Row {
                        presets: &self.plan_presets,
                        world: &self.world,
                        has_project,
                    };
                    saved_presets_row(
                        ui,
                        row,
                        SavedKind::Style,
                        &[plan],
                        Some(plan),
                        &mut asks.saved,
                    );
                });
            }
        }
    }

    /// The panel's top line: its level, the grid and the view buttons
    /// (its name, Dock and close are the shared header's).
    fn panel_header(&mut self, ui: &mut egui::Ui, plan: InstanceId, asks: &mut Asks) {
        let level = self
            .world
            .get(plan)
            .map(|i| i.name().to_owned())
            .unwrap_or_default();
        let floors = self.floor_switch(plan);
        if floors.len() > 1 {
            // The floor being edited, and the others a click away
            // (coordinator 2026-12-31: a beginner didn't see that Add
            // Level had left them on the upper floor).
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::with_icon(icons::STACK, "Editing"))
                    .tip("The floor of the house being edited. Pick another to draw on it.");
                for (floor, name) in &floors {
                    if ui
                        .selectable_label(*floor == plan, name.as_str())
                        .tip("Edit this floor.")
                        .clicked()
                    {
                        asks.go_floor = Some(*floor);
                    }
                }
                ui.checkbox(&mut self.viewport.plan.every_floor, "Walls on every floor")
                    .tip("Dragging an outside wall moves it on every floor it lines up with, so the house stays one shape. Off: only the floor being edited changes.");
            });
        }
        let to_review = self.clearances.as_ref().map(|cache| cache.to_review());
        let code_checks = &mut self.overlays.clearances;
        let input = &mut self.viewport.plan;
        ui.horizontal_wrapped(|ui| {
            let colors = theme::palette(ui.ctx());
            // The menu's name, Dock and close are in the shared header
            // (`app/tool_panel.rs`).
            if level != "Floor Plan" && floors.len() < 2 {
                ui.label(egui::RichText::new(level).color(colors.text_weak))
                    .tip("The level being edited. Select something on another level, or pick its tab over the drawing, to edit that one.");
            }
            ui.separator();
            ui.label(theme::with_icon(icons::GRID_FOUR, "Grid"))
                .tip("The units corners snap to; 0 for none. Shift while drawing snaps only to corners.");
            ui.add(
                axcenity_editor_kit::lengths::drag(
                    egui::DragValue::new(&mut input.grid)
                        .range(0.0..=64.0)
                        .speed(0.05)
                        .custom_formatter(|v, _| grid_text(v))
                        .custom_parser(|typed| {
                            typed
                                .trim()
                                .trim_end_matches("units")
                                .trim_end_matches("unit")
                                .trim()
                                .parse()
                                .ok()
                        }),
                ),
            )
            .tip("The units corners snap to; 0 for none. Shift while drawing snaps only to corners.");
            ui.separator();
            asks.storey = storey_box(ui, &self.world, plan);
            if ui
                .button(theme::with_icon(icons::EYE, "Top"))
                .tip("Look straight down at the plan.")
                .clicked()
            {
                asks.top_view = true;
            }
            super::plan_drawing::drawing_toggle(ui);
            super::clearances::code_checks::toggle(ui, code_checks, to_review);
        });
    }

    /// The step shown, following the tool picked (from the ribbon or a
    /// shortcut) and a new selection to the step that edits it.
    fn follow_step(&self, ctx: &egui::Context) -> Step {
        let tool = self.viewport.plan.tool;
        let now = (self.selected, tool);
        let class = self
            .selected
            .and_then(|id| self.world.get(id))
            .map(|i| i.class());
        ctx.data_mut(|d| {
            let state = d.get_temp_mut_or_default::<StepState>(step_id());
            if state.seen != Some(now) {
                let (was_selected, was_tool) = state.seen.unwrap_or((None, PlanTool::Select));
                if tool != was_tool
                    && let Some(step) = Step::of_tool(tool)
                {
                    state.step = step;
                } else if self.selected != was_selected
                    && let Some(step) = class.and_then(Step::of_class)
                {
                    // A room or wall keeps Finishes, where its finish is.
                    let keeps = state.step == Step::Finishes
                        && matches!(class, Some(ClassName::PlanRoom | ClassName::PlanWall));
                    if !keeps {
                        state.step = step;
                    }
                }
                state.seen = Some(now);
            }
            state.step
        })
    }

    /// Does what the panel's buttons asked for, after it's drawn.
    fn do_panel_asks(
        &mut self,
        plan: InstanceId,
        asks: Asks,
        chosen: &[Opening],
        rooms: &[Room],
        roof: Option<&Roof>,
    ) {
        if asks.top_view {
            self.look_down_at_plan(plan);
        }
        if let Some(height) = asks.storey {
            self.set_storey_height(plan, height);
        }
        if let Some(change) = asks.change {
            self.change_openings(chosen, change);
        }
        if let Some(ask) = asks.saved {
            self.do_saved_ask(ask);
        }
        if asks.level_above {
            self.add_level_above(self.top_floor_of(plan));
        }
        if let Some(floor) = asks.go_floor {
            self.go_to_floor(floor);
        }
        if let Some(index) = asks.style {
            self.apply_plan_style(plan, &STYLES[index]);
        }
        if asks.roof_click {
            self.click_roof_card(plan, roof);
        }
        if let Some((key, on)) = asks.finish {
            self.switch_rooms(rooms, key, on);
        }
        if asks.center_labels {
            self.center_room_labels(rooms);
        }
        if let Some(pick) = asks.floor {
            self.set_room_floors(rooms, &pick);
        }
        if asks.own_roof {
            self.give_rooms_a_roof(plan, rooms);
        }
        if let (true, Some(roof)) = (asks.draw_by_hand, roof) {
            self.draw_roof_by_hand(plan, roof.id);
        }
        if let (Some(shape), Some(roof)) = (asks.roof_shape, roof) {
            self.change_roof_shape(roof.id, shape);
        }
        if let (Some(covering), Some(roof)) = (asks.roof_covering, roof) {
            self.change_roof_covering(roof.id, covering);
        }
        if asks.fewer_gutters {
            self.use_fewer_gutters(plan);
        }
        if let (Some(choice), Some(roof)) = (asks.gutters, roof) {
            self.choose_gutters(plan, roof.id, choice);
        }
        if let Some(ask) = asks.porch {
            self.do_porch_ask(plan, ask);
        }
        if let Some(ask) = asks.fixture {
            self.do_fixture_ask(ask);
        }
        if let Some(ask) = asks.ceiling {
            self.do_ceiling_ask(ask);
        }
        if let Some(ask) = asks.bay {
            self.do_bay_ask(ask);
        }
        if let Some(ask) = asks.balcony {
            self.do_balcony_ask(ask);
        }
        if let (Some(ask), Some(roof)) = (asks.gutter_pieces, roof) {
            self.do_piece_ask(roof.id, ask);
        }
    }
}

impl EditorApp {
    /// The rooms' Floor row: what the floor is made of, then tiles (the
    /// project's most used floors, then a basic set) and More, which opens
    /// the material picker under them. Gives the material picked.
    fn floor_picker(&mut self, ui: &mut egui::Ui, rooms: &[Room]) -> Option<PickedMaterial> {
        use super::quick_tiles::{self, Clicked};
        let floor = |room: &Room| match &room.floor_variant {
            Some(path) => PickedMaterial::File(path.clone()),
            None => PickedMaterial::BuiltIn(room.floor_material),
        };
        let current = floor(&rooms[0]);
        let same = rooms.iter().all(|room| floor(room) == current);
        let ctx = ui.ctx().clone();
        let open = quick_tiles::is_open(&ctx, FLOOR_ROW);
        ui.horizontal(|ui| {
            ui.label("Floor").tip("Pick what the floor is made of: one of these, or under More a built-in material, one of the project's material files, or a new one from your own pictures.");
            let name = if same {
                current.name()
            } else {
                "Mixed".to_owned()
            };
            ui.label(egui::RichText::new(name).strong());
        });
        let basic: Vec<String> = FLOOR_BASICS
            .iter()
            .filter_map(|stem| super::architectural_materials::entry(stem))
            .map(|entry| entry.material_file())
            .collect();
        let files = quick_tiles::first_then(
            quick_tiles::most_used(&self.world, "FloorMaterialVariant", quick_tiles::MOST_USED),
            basic,
        );
        let mut picks: Vec<PickedMaterial> = files.into_iter().map(PickedMaterial::File).collect();
        if same && !picks.contains(&current) {
            picks.insert(0, current.clone());
        }
        let tiles: Vec<_> = picks
            .into_iter()
            .map(|pick| match pick.clone() {
                PickedMaterial::File(path) => self.file_tile(&ctx, &path, pick),
                PickedMaterial::BuiltIn(material) => quick_tiles::QuickTile {
                    name: pick.name(),
                    hover: "Built in: the floor's color tints it.".to_owned(),
                    picture: super::material_picker::built_in_tile_picture(&ctx, material),
                    key: pick,
                },
            })
            .collect();
        let mut picked = None;
        match quick_tiles::tile_row(ui, &tiles, same.then_some(&current), Some(open)) {
            Some(Clicked::Pick(pick)) => picked = Some(pick),
            Some(Clicked::More) => quick_tiles::set_open(&ctx, FLOOR_ROW, !open),
            None => {}
        }
        if open
            && let Some(pick) =
                self.material_picker(ui, "floor plan floors", same.then_some(&current), 300.0)
        {
            picked = Some(pick);
        }
        picked
    }

    /// Gives `rooms` floors of `pick`, as one undo step. A material file
    /// draws the floor white, since the file carries its colour; a built-in
    /// material keeps the floor's colour.
    pub(super) fn set_room_floors(&mut self, rooms: &[Room], pick: &PickedMaterial) {
        if let PickedMaterial::File(path) = pick {
            self.install_library_file(path);
        }
        let edits: Vec<(InstanceId, Vec<Edit>)> = rooms
            .iter()
            .map(|room| {
                let edits = match pick {
                    PickedMaterial::File(path) => vec![
                        Edit::Property("FloorMaterialVariant", Value::String(path.clone())),
                        Edit::Property(
                            "FloorColor",
                            Value::Color3(axcenity_core::Color3::new(1.0, 1.0, 1.0)),
                        ),
                    ],
                    PickedMaterial::BuiltIn(material) => vec![
                        Edit::Property("FloorMaterial", Value::Material(*material)),
                        Edit::Property("FloorMaterialVariant", Value::String(String::new())),
                    ],
                };
                (room.id, edits)
            })
            .collect();
        if edits.is_empty() {
            return;
        }
        let label = format!(
            "{} Floor of {}",
            pick.name(),
            rooms_name(&self.world, rooms)
        );
        self.change_many(Field::Property("FloorMaterial"), label, edits);
        self.history.seal();
        self.generate_frame();
    }

    /// Puts the labels of `rooms` back in their middles, as one undo step.
    fn center_room_labels(&mut self, rooms: &[Room]) {
        let middle = Value::Vector2(axcenity_core::Vector2::new(0.0, 0.0));
        let edits: Vec<(InstanceId, Vec<Edit>)> = rooms
            .iter()
            .filter(|room| label_moved(&self.world, room.id))
            .map(|room| (room.id, vec![Edit::Property("LabelOffset", middle.clone())]))
            .collect();
        if edits.is_empty() {
            return;
        }
        let label = if edits.len() == 1 {
            "Put Label in the Middle".to_owned()
        } else {
            format!("Put {} Labels in the Middle", edits.len())
        };
        self.change_many(Field::Property("LabelOffset"), label, edits);
        self.history.seal();
    }
}

/// The Floor row's name for whether its picker is open.
const FLOOR_ROW: &str = "floor plan floors";

/// The architectural floors the Floor row offers after the most used.
const FLOOR_BASICS: [&str; 6] = [
    "light_oak_planks",
    "dark_walnut_planks",
    "herringbone_parquet",
    "large_porcelain_tile",
    "low_pile_carpet",
    "polished_concrete",
];

/// Opens the floor picker, as its More tile does.
#[cfg(test)]
pub(super) fn open_floor_picker(ctx: &egui::Context) {
    super::quick_tiles::set_open(ctx, FLOOR_ROW, true);
}

/// What an undo step calls `rooms`: the room's name, or "3 Rooms".
fn rooms_name(world: &World, rooms: &[Room]) -> String {
    match rooms {
        [room] => world
            .get(room.id)
            .map_or_else(|| "Room".to_owned(), |i| i.name().to_owned()),
        _ => format!("{} Rooms", rooms.len()),
    }
}

/// What the Ceiling box says (floor to ceiling, the level's WallHeight):
/// in the length unit chosen, or in metres when that's world units, as
/// people know a room's height; a typed length may name its unit ("9 ft").
const STOREY_TIP: &str = "How high this level's walls stand, floor to ceiling: 2.7 m (8 ft 10 in) is a house's, 3.5 m a public building's. The levels above move with it, and windows and doors too tall for it come down.";

/// The Ceiling box over `plan`'s WallHeight, with the height set when one
/// is typed or a drag lets go (not every frame of a drag).
fn storey_box(ui: &mut egui::Ui, world: &World, plan: InstanceId) -> Option<f64> {
    use axcenity_core::units::{LengthUnit, format_length};
    let saved = match world.get(plan)?.property("WallHeight") {
        Some(Value::Number(n)) => *n,
        _ => 10.0,
    };
    let unit = match axcenity_editor_kit::lengths::shown() {
        LengthUnit::Units => LengthUnit::Metres,
        unit => unit,
    };
    let id = egui::Id::new(("storey height", plan));
    let mut height = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(saved);
    ui.label(theme::with_icon(icons::ARROWS_VERTICAL, "Ceiling"))
        .tip(STOREY_TIP);
    let response = ui
        .add(
            egui::DragValue::new(&mut height)
                .range(4.0..=40.0)
                .speed(0.05)
                .custom_formatter(move |v, _| format_length(v, unit))
                .custom_parser(
                    move |typed| match axcenity_editor_kit::number_math::parse_length(typed, unit)?
                    {
                        axcenity_editor_kit::number_math::Change::Set(value) => Some(value),
                        _ => None,
                    },
                ),
        )
        .tip(STOREY_TIP);
    if response.dragged() {
        ui.data_mut(|d| d.insert_temp(id, height));
        return None;
    }
    ui.data_mut(|d| d.remove::<f64>(id));
    let height = (height * 1000.0).round() / 1000.0;
    ((response.changed() || response.drag_stopped()) && (height - saved).abs() > 1e-6)
        .then_some(height)
}

/// The grid's size as its box shows it: "1 unit", "0.5 units", or in the
/// length unit chosen ("0.35 m").
fn grid_text(units: f64) -> String {
    use axcenity_core::units::LengthUnit;
    let text = axcenity_editor_kit::lengths::text(units);
    match axcenity_editor_kit::lengths::shown() {
        LengthUnit::Units if units == 1.0 => "1 unit".to_owned(),
        LengthUnit::Units => format!("{text} units"),
        _ => text,
    }
}

/// The steps in the floor plan's pill: a chip each with its number, icon
/// and name (`named`, else only the shown one's), and a tick once the plan
/// has something from it, the shown one lit. Its tools on hover.
fn step_chips(ui: &mut egui::Ui, shown: Step, done: &[Step], named: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for step in Step::ALL {
            if super::scene_pill::step_chip(
                ui,
                step.number(),
                step.icon(),
                step.label(),
                step == shown,
                done.contains(&step),
                named,
            )
            .tip(format!(
                "{}. {}: {}",
                step.number(),
                step.label(),
                step.list_tip()
            ))
            .clicked()
            {
                show_step(ui.ctx(), step);
            }
        }
    });
}

/// The pill's floor chip, for a house of more than one floor: the floor
/// being edited, a click opening the others. Answers the one picked.
fn floor_chip(
    ui: &mut egui::Ui,
    plan: InstanceId,
    floors: &[(InstanceId, String)],
) -> Option<InstanceId> {
    if floors.len() < 2 {
        return None;
    }
    let shown = floors
        .iter()
        .find(|(floor, _)| *floor == plan)
        .map_or("", |(_, name)| name.as_str());
    let chip = ui
        .button(theme::with_icon(icons::STACK, shown))
        .tip("The floor being edited. Click to edit another.");
    let mut picked = None;
    egui::Popup::menu(&chip).show(|ui| {
        for (floor, name) in floors.iter().rev() {
            if ui.selectable_label(*floor == plan, name.as_str()).clicked() {
                picked = Some(*floor);
                ui.close();
            }
        }
    });
    super::scene_pill::divider(ui);
    picked
}

/// One line on what to do next, with a bulb.
fn hint_line(ui: &mut egui::Ui, hint: &str) {
    ui.horizontal(|ui| {
        let colors = theme::palette(ui.ctx());
        ui.label(egui::RichText::new(icons::LIGHTBULB).color(colors.text_weak));
        ui.add(egui::Label::new(egui::RichText::new(hint).small().color(colors.text_weak)).wrap());
    });
}

/// A box of options under a title, such as "Room: Kitchen" or "New door".
pub(super) fn options(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let colors = theme::palette(ui.ctx());
    ui.add_space(4.0);
    egui::Frame::new()
        .fill(colors.surface)
        .stroke(egui::Stroke::new(1.0, colors.border))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(title)
                    .size(theme::type_scale::SMALL)
                    .strong()
                    .color(colors.text_secondary),
            );
            add(ui);
        });
}

/// "Room: Kitchen", or "3 rooms" when several are selected.
pub(super) fn selection_title(kind: &str, ids: &[InstanceId], world: &World) -> String {
    match ids {
        [one] => match world.get(*one).map(|i| i.name()) {
            Some(name) if !name.is_empty() && name != kind => format!("{kind}: {name}"),
            _ => kind.to_owned(),
        },
        many => format!("{} {}s", many.len(), kind.to_lowercase()),
    }
}

/// On/off switches for the selected rooms: each lit when every room has
/// it, a click sets it on them all.
#[allow(clippy::type_complexity)]
fn room_toggles(
    ui: &mut egui::Ui,
    rooms: &[Room],
    asks: &mut Asks,
    toggles: &[(&'static str, &str, &str, fn(&Room) -> bool)],
) {
    ui.horizontal_wrapped(|ui| {
        for &(key, label, tip, on) in toggles {
            let on = rooms.iter().all(on);
            if toggle_pill(ui, label, on).tip(tip).clicked() {
                asks.finish = Some((key, !on));
            }
        }
    });
}

/// A switch for a room's finish or part, as a boxed button: a tick and
/// lit while it's on, plain with an outline while it's off, so it reads as
/// something to click either way.
pub(super) fn toggle_pill(ui: &mut egui::Ui, label: &str, on: bool) -> egui::Response {
    let colors = theme::palette(ui.ctx());
    let text = if on {
        format!("{} {label}", icons::CHECK)
    } else {
        label.to_owned()
    };
    let galley = ui.painter().layout_no_wrap(
        text,
        egui::FontId::proportional(theme::type_scale::BODY),
        egui::Color32::PLACEHOLDER,
    );
    let size = egui::vec2(galley.size().x + 18.0, 24.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, label));
    let hovered = response.hovered();
    let (fill, stroke, ink) = match (on, hovered) {
        (true, _) => (colors.accent_soft, colors.accent, colors.accent_text),
        (false, true) => (colors.control_hover, colors.border, colors.text_strong),
        (false, false) => (colors.control, colors.border, colors.text),
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, fill);
    painter.rect_stroke(
        rect,
        6.0,
        egui::Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.center() - galley.size() / 2.0, galley, ink);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Whether a room's label has been moved off its middle.
fn label_moved(world: &World, room: InstanceId) -> bool {
    matches!(
        world.get(room).and_then(|i| i.property("LabelOffset")),
        Some(Value::Vector2(v)) if v.x != 0.0 || v.y != 0.0
    )
}

fn kind_name(kind: OpeningKind) -> &'static str {
    match kind {
        OpeningKind::Door => "Door",
        OpeningKind::Window => "Window",
        OpeningKind::Opening => "Opening",
    }
}

pub(super) fn roof_tip(shape: RoofShape) -> &'static str {
    match shape {
        RoofShape::Flat => "One slab over the walls.",
        RoofShape::Shed => "One slope, rising from the longest wall.",
        RoofShape::Gable => "Slopes meeting at a ridge, with the short ends walled up.",
        RoofShape::Hip => "Every wall sloping in, meeting at hips and ridges.",
        RoofShape::Gambrel => {
            "A barn roof: a gable whose slopes bend, steep below and shallow above. Lower pitch and Break height set the bend."
        }
        RoofShape::Mansard => {
            "A hip roof whose slopes bend: steep sides (room for an attic storey) under a shallow top. Lower pitch and Break height set the bend."
        }
        RoofShape::Saltbox => {
            "A gable with its ridge two sevenths of the way back: a short steep front and a long shallow back over the longest wall."
        }
        RoofShape::DutchGable => {
            "A hip roof with a small gable on top at each short end. Break height sets where the gables start."
        }
        RoofShape::ClippedGable => {
            "A gable whose ends' tops are cut back by small hips. Break height sets where the hips start."
        }
        RoofShape::Pyramid => "Every wall sloping in to one point over the middle.",
    }
}
