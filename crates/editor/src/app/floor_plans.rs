//! Floor plans in the editor (world building): Insert > Floor Plan, the
//! Floor Plan panel over the Scene view, what its tools do
//! (`viewport::floor_plan`), and Bake. Each change is one undo step: the
//! walls a click or a Room drag adds (with the rooms they close), a
//! corner's or wall's drag, an opening added or slid, a preset, Flip or
//! Swap Hinge on the selected openings.

use axcenity_locale::tr;

use super::plan_ghost::NewPiece;
use super::*;
use crate::viewport::floor_plan::{PlanAction, PlanTool};
use crate::widgets::Tip;
use axcenity_core::Vector2;
use axcenity_procedural::floor_plan::{
    DoorOperation, Layout, Opening, OpeningKind, PRESETS, Plan, Preset, RoofShape, Style, TRANSOM,
    inner_point, smallest_round,
};
use axcenity_procedural::paint_frame;
use axcenity_render::glam::Vec2;

/// A roof's default Pitch and a mansard's (its top): the shape row swaps
/// one for the other.
const MANSARD_SWAP: (f64, f64) = (30.0, 15.0);

/// The pitches a roof that becomes a mansard counts as its default: the
/// class's and a new roof's.
const USUAL_PITCHES: [f64; 2] = [MANSARD_SWAP.0, super::roof_coverings::NEW_ROOF_PITCH];

/// What new stairs start with, in units (0.35 m), so they come out at US
/// residential sizes (`docs/editor/floor-plans.md`): risers no taller than
/// 0.56 (196 mm, 7¾ in; IRC R318.7.5.1), a 0.08 nosing (28 mm, inside ¾ to
/// 1¼ in) and a handrail 2.6 above the nosings (910 mm, inside 34 to
/// 38 in; R318.7.8). Saved stairs keep their own; the class defaults
/// (0.75, 0.1 and 3) are unchanged, so nothing saved moves.
const NEW_STAIR: [(&str, f64); 3] = [
    ("StepHeight", 0.56),
    ("Nosing", 0.08),
    ("RailingHeight", 2.6),
];

/// A `PlanRailingStyle` property value (stair handles and railings at
/// creation).
fn railing_style_value(style: axcenity_procedural::floor_plan::RailingStyle) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: "PlanRailingStyle".to_owned(),
        item: style.name().to_owned(),
    })
}

/// Units a new floor plan's floors stand above the ground it's put on: a
/// floor level with the ground would flicker with it.
pub(crate) const GROUND_LIFT: f32 = 0.25;

/// Units a new floor plan's floors stand above the ground (56 cm), on a
/// foundation that shows a band of concrete under the walls, as a house's
/// does: its outside doors step down to the ground by a stoop
/// ([`new_door_entry`]). (Saved plans keep their own height.)
pub(super) const NEW_FLOOR_UP: f32 = 1.6;

/// Units a new floor plan's walls stand from floor to ceiling (2.7 m, a
/// house's storey; the class's 10, 3.5 m, read as a public building's):
/// with its floor, 3.06 m floor to floor. Saved plans keep theirs.
pub(crate) const NEW_WALL_HEIGHT: f64 = 7.75;

/// Units a new Pendant light hangs under a ceiling lower than
/// [`TALL_WALLS`](axcenity_procedural::floor_plan::TALL_WALLS), so its
/// shade clears a head (the class's 2.5 is for a 3.5 m ceiling).
pub(crate) const NEW_PENDANT_DROP: f64 = 1.5;

/// Units a window's, door's or opening's head stays under the ceiling
/// when its level's walls are made lower (a header and its trim).
const UNDER_CEILING: f32 = 0.75;

/// The lowest a window's sill comes down to when its level's walls are
/// made lower (18 cm), before it's made shorter instead.
const LOWEST_SILL: f32 = 0.5;

/// How tall the walls `wall` stands in are: its own Height, else its
/// floor plan's WallHeight (the class's 10 when it has none).
pub(super) fn wall_height(world: &World, wall: InstanceId) -> f32 {
    let number = |id: InstanceId, name: &str| match world.get(id)?.property(name) {
        Some(Value::Number(n)) if *n > 0.0 => Some(*n as f32),
        _ => None,
    };
    number(wall, "Height")
        .or_else(|| number(world.get(wall)?.parent()?, "WallHeight"))
        .unwrap_or(10.0)
}

/// A new chimney's settings after the class's (the whole-house pass,
/// 2026-12-30): a colonial's stack, about 1.5 by 0.8 m, plain, its crown
/// on the brick with no corbel courses flaring out under it and no pots.
/// The class's 0.9 by 0.6 m stack read thin over a two-storey house, and
/// so did 1.0 m across from the street. Saved chimneys keep theirs.
pub(super) const NEW_CHIMNEY: [(&str, f64); 2] = [("Width", 4.3), ("Depth", 2.3)];

/// A new chimney's settings: `NEW_CHIMNEY`, plain, at `point`.
pub(super) fn new_chimney(point: Value) -> Vec<(&'static str, Value)> {
    let mut properties = vec![("Point", point)];
    properties.extend(NEW_CHIMNEY.map(|(name, units)| (name, Value::Number(units))));
    properties.push(("Corbel", Value::Bool(false)));
    properties.push(("Pots", Value::Number(0.0)));
    properties
}

/// The architectural material a new floor plan's trims are made of.
pub(super) const NEW_TRIM: &str = "painted_satin_wood";

/// A new floor plan's TrimColor: white paint, for what's painted in it
/// rather than drawn from [`NEW_TRIM`].
pub(super) const NEW_TRIM_COLOR: Color3 = Color3::new(0.95, 0.95, 0.94);

/// A new porch's posts and beam painted as `plan`'s trim is, not the
/// class's bare wood (the whole-house pass, 2026-12-30: grey wood posts
/// read wrong on a white house): its trim material file, pictured white,
/// or else its TrimColor. Saved porches keep theirs.
pub(super) fn new_porch_posts(world: &World, plan: InstanceId) -> Vec<(&'static str, Value)> {
    let Some(plan) = world.get(plan) else {
        return Vec::new();
    };
    match plan.property("TrimMaterialVariant") {
        Some(Value::String(file)) if !file.is_empty() => vec![
            ("PostMaterialVariant", Value::String(file.clone())),
            ("PostColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
        ],
        _ => match plan.property("TrimColor") {
            Some(&Value::Color3(color)) => vec![("PostColor", Value::Color3(color))],
            _ => Vec::new(),
        },
    }
}

/// Lights across a new front door's transom (the whole-house pass,
/// 2026-12-30: five over a 36 in door, as on the Colonial photo).
pub(super) const NEW_TRANSOM: f64 = 5.0;

/// A new door's surround, when `preset` (sized for its wall) is a single
/// hinged door in the outside wall `wall` with room over it: flat casing,
/// a row of `NEW_TRANSOM` lights over its leaves (its Height that much
/// taller) and a Cap head, as round a Colonial front door. None in an
/// inside wall, for a pair, a sliding or garage door, or where the wall
/// is too low for the transom and its cap.
pub(super) fn new_door_surround(
    world: &World,
    wall: InstanceId,
    preset: &Preset,
) -> Option<Vec<(&'static str, Value)>> {
    let tall = preset.sill + preset.height + TRANSOM;
    let fits = tall + SURROUND_ROOM <= wall_height(world, wall);
    let single = preset.leaves == 1 && preset.operation == DoorOperation::Hinged;
    (preset.kind == OpeningKind::Door
        && single
        && fits
        && axcenity_procedural::floor_plan::is_outside_wall(world, wall))
    .then(|| {
        let item = |enum_name: &str, item: &str| {
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: enum_name.to_owned(),
                item: item.to_owned(),
            })
        };
        vec![
            (
                "Height",
                Value::Number(f64::from(tidy(preset.height + TRANSOM))),
            ),
            ("Transom", Value::Number(NEW_TRANSOM)),
            ("Casing", item("PlanCasing", "Flat")),
            ("HeadStyle", item("PlanOpeningHead", "Cap")),
        ]
    })
}

/// Units a door's surround needs over its transom: its casing's head and
/// the cap on it.
const SURROUND_ROOM: f32 = 0.75;

/// What a door placed in `wall` has outside if the wall is an outside
/// wall: a stoop down to the ground and a lantern on the side it opens
/// from (none in a wall inside the house).
pub(super) fn new_door_entry(world: &World, wall: InstanceId) -> Vec<(&'static str, Value)> {
    if !axcenity_procedural::floor_plan::is_outside_wall(world, wall) {
        return Vec::new();
    }
    vec![
        ("Stoop", Value::Bool(true)),
        (
            "PorchLight",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "PlanPorchLight".to_owned(),
                item: "Lantern".to_owned(),
            }),
        ),
    ]
}

/// What a window placed in `wall` has inside if the wall is an outside
/// wall: curtains, a blind or neither, each window its own (`Mixed`), so
/// a new house's windows look lived in from the street.
pub(super) fn new_window_dressing(world: &World, wall: InstanceId) -> Vec<(&'static str, Value)> {
    if !axcenity_procedural::floor_plan::is_outside_wall(world, wall) {
        return Vec::new();
    }
    vec![(
        "Dressing",
        Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "PlanWindowDressing".to_owned(),
            item: "Mixed".to_owned(),
        }),
    )]
}

impl EditorApp {
    /// The FloorPlan the selection edits, outside Play.
    pub(super) fn floor_plan_editing(&self) -> Option<InstanceId> {
        if self.playing() {
            return None;
        }
        crate::viewport::floor_plan::editing(&self.world, self.selected)
    }

    /// Adds an edit for each point of stairs, a railing, ramp, beam or
    /// porch (its Start or End), or a column or skylight (its Point) moved.
    fn point_edits(
        &self,
        edits: &mut Vec<(InstanceId, Vec<Edit>)>,
        moves: Vec<((InstanceId, bool), Vec2)>,
    ) {
        for ((item, start), at) in moves {
            let column = matches!(
                self.world.get(item).map(|i| i.class()),
                Some(ClassName::PlanColumn | ClassName::PlanSkylight | ClassName::PlanChimney)
            );
            let name = match (column, start) {
                (true, _) => "Point",
                (false, true) => "Start",
                (false, false) => "End",
            };
            push_edit(edits, item, Edit::Property(name, plan_point(at)));
        }
    }

    /// The ribbon's Architecture group: Floor Plan alone (layout A,
    /// 2026-12-29: its tools were here and in the plan's own pill too). It
    /// inserts a plan where the view looks; the pill along the Scene View's
    /// bottom has the steps and tools, the Floor Plan menu their settings.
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
            let plan = RibbonButton::new(icons::BLUEPRINT, "Floor Plan")
                .picture(super::ribbon_pictures::draw_floor_plan)
                .selected(editing.is_some());
            if ui
                .add_enabled(can, plan)
                .tip("Insert a floor plan where the view looks, and draw its walls, rooms, doors, windows, stairs, railings and roofs with the tools along the Scene View's bottom. Select a plan or anything in it to edit it.")
                .on_disabled_hover_text(why)
                .clicked()
            {
                self.insert_floor_plan();
            }
            // A house made for you, beside the one you draw (coordinator
            // 2026-12-29: it was a Building Generator in World's Splines
            // menu, where nobody making a house looked).
            self.quick_building_button(ui, can, why);
        });
    }

    /// Picks a Floor Plan tool from the ribbon, inserting a plan first if
    /// none is being edited.
    pub(super) fn pick_plan_tool(&mut self, tool: PlanTool) {
        if self.floor_plan_editing().is_none() {
            self.insert_floor_plan();
        }
        self.go_to_floor_for(tool);
        self.viewport.plan.stop();
        self.viewport.plan.tool = tool;
    }

    /// Search's Roof: a roof over the plan being edited, or with none a new
    /// plan to draw the walls of first; either way the pill shows step 4,
    /// Roof, with Select.
    pub(super) fn search_roof(&mut self, ctx: &egui::Context) {
        match self.floor_plan_editing() {
            Some(plan) => self.add_plan_roof(self.top_floor_of(plan)),
            None => {
                self.insert_floor_plan();
                self.viewport.plan.stop();
                self.viewport.plan.tool = PlanTool::Select;
            }
        }
        super::floor_plan_panel::show_step_with(
            ctx,
            super::floor_plan_panel::Step::Roof,
            self.selected,
            self.viewport.plan.tool,
        );
    }

    /// Insert > Floor Plan: an empty plan on what the view looks at, its
    /// floors [`NEW_FLOOR_UP`] over the ground on its Foundation, selected,
    /// with the Wall tool picked so the first click starts a wall. Its
    /// trims, inside and out, are
    /// white painted wood ([`NEW_TRIM`], added to the project): left to
    /// the class's built-in Wood, white paint showed its grain like marble.
    /// With no project open they keep the class's.
    pub(super) fn insert_floor_plan(&mut self) {
        let spot = self.viewport.spawn_spot(&self.world);
        let at = Vector3::new(
            tidy(self.snap.units(spot.point.x)),
            tidy(spot.point.y + NEW_FLOOR_UP),
            tidy(self.snap.units(spot.point.z)),
        );
        let mut properties = vec![
            ("Position", Value::Vector3(at)),
            ("Foundation", Value::Bool(true)),
            ("WallHeight", Value::Number(NEW_WALL_HEIGHT)),
        ];
        if let Some(file) = super::architectural_materials::entry(NEW_TRIM)
            .and_then(|entry| self.install_architectural_material(entry))
        {
            properties.push(("TrimMaterialVariant", Value::String(file)));
            // The fascia and the rest painted in TrimColor match it.
            properties.push(("TrimColor", Value::Color3(NEW_TRIM_COLOR)));
        }
        self.insert_named(Insertable::FloorPlan, None, "Floor Plan", properties);
        self.viewport.plan.stop();
        self.viewport.plan.tool = PlanTool::Wall;
    }

    /// Does what the Floor Plan tools did in the viewport.
    pub(super) fn plan_action(&mut self, action: PlanAction) {
        if self.playing() {
            return;
        }
        let placing = placing_tool(&action, self.viewport.plan.tool);
        let before = self.world.revision_version();
        self.plan_action_now(action);
        // Placed (the world changed), not refused.
        if let Some(tool) = placing
            && self.world.revision_version() != before
        {
            self.hand_back(tool);
        }
    }

    /// A tool that placed one thing goes back to Select (the beginner
    /// house walk, 2026-12-31: a click on a wall after drawing a porch did
    /// nothing, as the Porch tool was still on), and the pill offers
    /// another of it.
    fn hand_back(&mut self, tool: PlanTool) {
        if self.viewport.plan.tool == tool {
            self.viewport.plan.stop();
            self.viewport.plan.tool = PlanTool::Select;
            self.viewport.plan.again = Some(tool);
        }
    }

    fn plan_action_now(&mut self, action: PlanAction) {
        match action {
            PlanAction::Pick(id) => self.select_from_viewport(Some(id)),
            PlanAction::AddWalls {
                plan,
                corners,
                closed,
            } => {
                self.add_plan_walls(plan, &corners, closed);
                self.move_spawns_clear_of(plan);
            }
            // Drawn a little way out along a wall, a porch goes on it.
            PlanAction::AddPorch { plan, start, end } => {
                let (start, end) =
                    super::house_porch::porch_onto_wall(&self.world, plan, (start, end));
                self.add_plan_pieces(&PlanAction::AddPorch { plan, start, end });
                self.move_spawns_clear_of(plan);
            }
            PlanAction::SetEnds(moves) => {
                let moves = self.with_other_floors(moves);
                let mut edits = self.kept_in_place(&moves);
                let ends = moves.len();
                wall_end_edits(&mut edits, moves);
                let label = if ends > 1 {
                    "Move Corner"
                } else {
                    "Move Wall End"
                };
                self.change_many(Field::Property("Start"), label.to_owned(), edits);
                self.generate_frame();
            }
            PlanAction::MoveRoomWall(moves) => {
                let moves = self.with_other_floors(moves);
                let mut edits = self.kept_in_place(&moves);
                wall_end_edits(&mut edits, moves);
                self.change_many(Field::Property("Start"), "Move Room Wall".to_owned(), edits);
                self.generate_frame();
            }
            action @ (PlanAction::AddOpening { .. }
            | PlanAction::AddFixture { .. }
            | PlanAction::AddBay { .. }
            | PlanAction::AddBalcony { .. }
            | PlanAction::AddStair { .. }
            | PlanAction::AddColumn { .. }
            | PlanAction::AddSkylight { .. }
            | PlanAction::AddChimney { .. }
            | PlanAction::AddCeilingLight { .. }
            | PlanAction::AddBeam { .. }
            | PlanAction::AddRailing { .. }) => self.add_plan_pieces(&action),
            PlanAction::AddRamp { plan, start, end } => self.add_plan_ramp(plan, start, end),
            // Stair handles and railings at creation.
            PlanAction::BendRun { piece, at } => self.bend_plan_run(piece, at),
            PlanAction::SwingFoot { piece, start } => self.swing_plan_foot(piece, start),
            PlanAction::RemoveRamp(ramp) => {
                self.delete(ramp);
                self.generate_frame();
            }
            PlanAction::Gutter { plan, ray } => self.gutter_click(plan, ray),
            PlanAction::Downspout { plan, from, to } => self.downspout_click(plan, from, to),
            PlanAction::AddRoof {
                plan,
                shape,
                outline,
            } => self.add_drawn_roof(plan, shape, &outline),
            PlanAction::SetGableEnds {
                roof,
                points,
                shape,
                what,
            } => {
                let name = self.world.get(roof).map_or("", |i| i.name()).to_owned();
                let mut edits = vec![Edit::Property("GableEnds", Value::String(points))];
                if let Some(shape) = shape {
                    edits.push(Edit::Property(
                        "Shape",
                        Value::EnumItem(axcenity_core::EnumItem {
                            enum_name: "PlanRoofShape".to_owned(),
                            item: shape.name().to_owned(),
                        }),
                    ));
                }
                self.change_many(
                    Field::Property("GableEnds"),
                    format!("{what} {name}"),
                    vec![(roof, edits)],
                );
                self.generate_frame();
            }
            PlanAction::SetRoofOutline {
                roof,
                outline,
                what,
            } => {
                let name = self.world.get(roof).map_or("", |i| i.name()).to_owned();
                self.change(
                    roof,
                    Field::Property("Outline"),
                    format!("{what} {name}"),
                    vec![Edit::Property("Outline", Value::String(outline))],
                );
                self.generate_frame();
            }
            PlanAction::AddFence { plan, start, end } => self.add_plan_fence(plan, start, end),
            PlanAction::SetPoints {
                walls,
                others,
                label,
            } => {
                let mut edits = Vec::new();
                wall_end_edits(&mut edits, walls);
                self.point_edits(&mut edits, others);
                self.change_many(Field::Property("Start"), label.to_owned(), edits);
                self.generate_frame();
            }
            PlanAction::SetStairPoints(moves) => {
                let mut edits = Vec::new();
                self.point_edits(&mut edits, moves);
                let all = |class| {
                    edits
                        .iter()
                        .all(|(id, _)| self.world.get(*id).map(|i| i.class()) == Some(class))
                };
                let label = if all(ClassName::PlanRailing) {
                    "Move Railing Point"
                } else if all(ClassName::PlanFence) {
                    "Move Fence Point"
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
                } else if all(ClassName::PlanChimney) {
                    "Move Chimney"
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

    /// A fence from `start` to `end` on `plan`, as one step: built as the
    /// fence ending at `start` is (its style, height, slope and look, but
    /// not its gate), so a run of fences drawn click to click is one kind.
    fn add_plan_fence(&mut self, plan: InstanceId, start: Vec2, end: Vec2) {
        let Some(drawn) = Plan::of(&self.world, plan) else {
            return;
        };
        let name = tree::unique_name(&self.world, plan, "Fence");
        let point = |at: Vec2| Value::Vector2(Vector2::new(tidy(at.x), tidy(at.y)));
        let mut properties = vec![("Start", point(start)), ("End", point(end))];
        let before = drawn
            .fences
            .iter()
            .find(|f| f.end.distance(start) <= axcenity_procedural::floor_plan::JOIN)
            .map(|f| f.id);
        if let Some(before) = before {
            for property in [
                "Style",
                "Height",
                "Slope",
                "Material",
                "MaterialVariant",
                "Color",
            ] {
                if let Some(value) = self
                    .world
                    .get(before)
                    .and_then(|i| i.property(property))
                    .cloned()
                {
                    properties.push((property, value));
                }
            }
        }
        let fence = self.new_plan_item(ClassName::PlanFence, &name, properties);
        self.place_in_plan(plan, vec![fence], format!("Add {name}"));
        self.select_from_viewport(Some(fence));
    }

    /// A ramp from `start` up to `end` on `plan`, as one step: carrying
    /// on from a ramp ending at `start` (shaped as that one is), else on
    /// the ground there; climbing what fits, but stopping level with the
    /// floor when it comes up from below it.
    fn add_plan_ramp(&mut self, plan: InstanceId, start: Vec2, end: Vec2) {
        let Some(drawn) = Plan::of(&self.world, plan) else {
            return;
        };
        let name = tree::unique_name(&self.world, plan, "Ramp");
        let point = |at: Vec2| Value::Vector2(Vector2::new(tidy(at.x), tidy(at.y)));
        let mut properties = vec![("Start", point(start)), ("End", point(end))];
        let before = drawn
            .ramps
            .iter()
            .find(|r| r.end.distance(start) <= axcenity_procedural::floor_plan::JOIN)
            .map(|r| r.id);
        let mut base = 0.0;
        match before {
            // Its shape, look and railings from the ramp it carries on from.
            Some(before) => {
                for property in [
                    "Width",
                    "Slope",
                    "MostRise",
                    "LandingLength",
                    "Railing",
                    "RailingHeight",
                    "RailingStyle",
                    "Material",
                    "MaterialVariant",
                    "Color",
                    // Stair styles and undersides.
                    "Underside",
                ] {
                    if let Some(value) = self
                        .world
                        .get(before)
                        .and_then(|i| i.property(property))
                        .cloned()
                    {
                        properties.push((property, value));
                    }
                }
            }
            None => {
                // Stair handles and railings at creation: the Ramp tool's
                // Railing row.
                let input = &self.viewport.plan;
                let sides = if input.ramp_railings { "Both" } else { "None" };
                properties.push((
                    "Railing",
                    Value::EnumItem(axcenity_core::EnumItem {
                        enum_name: "PlanStairRailing".to_owned(),
                        item: sides.to_owned(),
                    }),
                ));
                properties.push((
                    "RailingStyle",
                    railing_style_value(input.ramp_railing_style),
                ));
                if let Some((name, value)) = self.base_on_ground(plan, start) {
                    if let Value::Number(up) = value {
                        base = up as f32;
                    }
                    properties.push((name, value));
                }
            }
        }
        let on = axcenity_procedural::floor_plan::draw_ramp_on(&drawn, plan, start, end, base);
        properties.push(("Rise", Value::Number(f64::from(tidy(on.rise)))));
        let ramp = self.new_plan_item(ClassName::PlanRamp, &name, properties);
        self.place_in_plan(plan, vec![ramp], format!("Add {name}"));
        self.select_from_viewport(Some(ramp));
    }

    /// A new, unparented `class` named `name` with `properties`.
    pub(super) fn new_plan_item(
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

    /// What `action` (a Floor Plan tool's click or drag) adds to its plan,
    /// as the tool's settings and presets say: the plan, and each new
    /// item. The click adds them ([`Self::add_plan_pieces`]); its ghost
    /// shows them first (`plan_ghost.rs`). Walls only for `AddWalls` (the
    /// click also adds rooms in the spaces they close).
    pub(super) fn new_plan_pieces(
        &self,
        action: &PlanAction,
    ) -> Option<(InstanceId, Vec<NewPiece>)> {
        // A ghost's stairs take the style's shape (its settings), not its
        // library files.
        let shape = match action {
            PlanAction::AddStair { .. } => self.viewport.plan.stair_style.settings(),
            _ => Vec::new(),
        };
        self.new_plan_pieces_styled(action, shape)
    }

    /// [`Self::new_plan_pieces`], new stairs taking `stair_style` (their
    /// style's settings, which may write material files: the click gets
    /// them, a ghost doesn't).
    fn new_plan_pieces_styled(
        &self,
        action: &PlanAction,
        stair_style: Vec<(&'static str, Value)>,
    ) -> Option<(InstanceId, Vec<NewPiece>)> {
        let point = |at: Vec2| Value::Vector2(Vector2::new(tidy(at.x), tidy(at.y)));
        let one = |plan, class, base: &str, properties| {
            Some((
                plan,
                vec![NewPiece {
                    class,
                    base: base.to_owned(),
                    properties,
                }],
            ))
        };
        match *action {
            PlanAction::AddOpening {
                plan,
                wall,
                kind,
                offset,
            } => one(
                plan,
                ClassName::PlanOpening,
                kind.name(),
                self.opening_properties(wall, kind, offset),
            ),
            PlanAction::AddFixture { plan, wall, offset } => {
                use axcenity_procedural::floor_plan::FixtureKind;
                let kind = FixtureKind::ALL[self
                    .viewport
                    .plan
                    .fixture_kind
                    .min(FixtureKind::ALL.len() - 1)];
                one(
                    plan,
                    ClassName::PlanFixture,
                    super::wall_fixtures::kind_label(kind),
                    vec![
                        ("Wall", Value::Instance(Some(wall))),
                        ("Offset", Value::Number(f64::from(tidy(offset)))),
                        (
                            "Kind",
                            Value::EnumItem(axcenity_core::EnumItem {
                                enum_name: "PlanFixtureKind".to_owned(),
                                item: kind.name().to_owned(),
                            }),
                        ),
                    ],
                )
            }
            PlanAction::AddBay { plan, wall, offset } => {
                use axcenity_procedural::floor_plan::BayShape;
                let kind = BayShape::ALL[self.viewport.plan.bay_kind.min(BayShape::ALL.len() - 1)];
                let mut properties = vec![
                    ("Wall", Value::Instance(Some(wall))),
                    ("Offset", Value::Number(f64::from(tidy(offset)))),
                ];
                properties.extend(super::bay_windows::kind_properties(kind));
                one(
                    plan,
                    ClassName::PlanBay,
                    super::bay_windows::kind_label(kind),
                    properties,
                )
            }
            PlanAction::AddBalcony {
                plan,
                wall,
                offset,
                door,
            } => {
                use axcenity_procedural::floor_plan::BalconyKind;
                let kind = BalconyKind::ALL[self
                    .viewport
                    .plan
                    .balcony_kind
                    .min(BalconyKind::ALL.len() - 1)];
                // As wide as the door's hole, plus a bit each side.
                let width = door.and_then(|door| {
                    let read = axcenity_procedural::floor_plan::Plan::of(&self.world, plan)?;
                    let item = read.openings.iter().find(|o| o.id == door)?;
                    let hole = read.hole(item)?;
                    Some(hole.to - hole.from)
                });
                let mut properties = vec![
                    ("Wall", Value::Instance(Some(wall))),
                    ("Offset", Value::Number(f64::from(tidy(offset)))),
                ];
                properties.extend(super::balconies::kind_properties(kind, width));
                one(
                    plan,
                    ClassName::PlanBalcony,
                    super::balconies::kind_label(kind),
                    properties,
                )
            }
            PlanAction::AddStair { plan, start, end } => one(
                plan,
                ClassName::PlanStair,
                "Stairs",
                self.stair_properties(plan, start, end, stair_style),
            ),
            PlanAction::AddColumn { plan, at } => {
                let mut properties = vec![("Point", point(at))];
                properties.extend(self.base_on_ground(plan, at));
                one(plan, ClassName::PlanColumn, "Column", properties)
            }
            PlanAction::AddSkylight { plan, at } => one(
                plan,
                ClassName::PlanSkylight,
                "Skylight",
                vec![("Point", point(at))],
            ),
            PlanAction::AddChimney { plan, at } => one(
                plan,
                ClassName::PlanChimney,
                "Chimney",
                new_chimney(point(at)),
            ),
            PlanAction::AddCeilingLight { plan, at } => {
                use axcenity_procedural::floor_plan::CeilingKind;
                let kind = CeilingKind::ALL[self
                    .viewport
                    .plan
                    .ceiling_kind
                    .min(CeilingKind::ALL.len() - 1)];
                let mut properties = vec![
                    ("Point", point(at)),
                    (
                        "Kind",
                        Value::EnumItem(axcenity_core::EnumItem {
                            enum_name: "PlanCeilingLightKind".to_owned(),
                            item: kind.name().to_owned(),
                        }),
                    ),
                ];
                // Under a house's lower ceiling a pendant hangs shorter, so
                // its shade clears a head (a Flush light keeps it for when
                // it's made a pendant).
                let walls = Plan::of(&self.world, plan).map_or(10.0, |p| p.settings.wall_height);
                if walls < axcenity_procedural::floor_plan::TALL_WALLS {
                    properties.push(("Drop", Value::Number(NEW_PENDANT_DROP)));
                }
                // One name for it everywhere ("Ceiling Light"), whatever
                // its Kind; lights named before keep theirs.
                one(
                    plan,
                    ClassName::PlanCeilingLight,
                    "Ceiling Light",
                    properties,
                )
            }
            PlanAction::AddBeam { plan, start, end } => one(
                plan,
                ClassName::PlanBeam,
                "Beam",
                vec![("Start", point(start)), ("End", point(end))],
            ),
            // Its kind's settings are added with it (`add_plan_pieces`):
            // they may write a material file, which a ghost mustn't.
            PlanAction::AddPorch { plan, start, end } => {
                // Where it will go: on the wall it's drawn along.
                let (start, end) =
                    super::house_porch::porch_onto_wall(&self.world, plan, (start, end));
                one(
                    plan,
                    ClassName::PlanPorch,
                    "Porch",
                    vec![("Start", point(start)), ("End", point(end))],
                )
            }
            PlanAction::AddRailing { plan, start, end } => {
                let mut properties = vec![("Start", point(start)), ("End", point(end))];
                // Each end on the ground under it: the rail follows a slope.
                if let (Some(low), Some(high)) = (
                    plan_ground_under(&self.world, plan, start),
                    plan_ground_under(&self.world, plan, end),
                ) {
                    properties.push(("Base", Value::Number(f64::from(tidy(low)))));
                    properties.push(("Rise", Value::Number(f64::from(tidy(high - low)))));
                }
                one(plan, ClassName::PlanRailing, "Railing", properties)
            }
            PlanAction::AddWalls {
                plan,
                ref corners,
                closed,
            } => {
                let count = if closed {
                    corners.len()
                } else {
                    corners.len().saturating_sub(1)
                };
                let walls = (0..count)
                    .map(|i| (corners[i], corners[(i + 1) % corners.len()]))
                    .filter(|(a, b)| a.distance(*b) >= 0.1)
                    .map(|(a, b)| NewPiece {
                        class: ClassName::PlanWall,
                        base: "Wall".to_owned(),
                        properties: vec![("Start", point(a)), ("End", point(b))],
                    })
                    .collect::<Vec<_>>();
                (!walls.is_empty()).then_some((plan, walls))
            }
            _ => None,
        }
    }

    /// Adds what `action` adds ([`Self::new_plan_pieces`]) to its plan, as
    /// one undo step, and selects the first; nothing where its ghost is
    /// red ([`Self::plan_verdict`]).
    pub(super) fn add_plan_pieces(&mut self, action: &PlanAction) {
        let stair_style = match action {
            // Stair styles and undersides: the style picked.
            PlanAction::AddStair { .. } => {
                self.stair_style_settings(self.viewport.plan.stair_style)
            }
            _ => Vec::new(),
        };
        let Some((plan, pieces)) = self.new_plan_pieces_styled(action, stair_style) else {
            return;
        };
        if let Some(reason) = self.plan_verdict(plan, &pieces).reason() {
            let mut said = format!("{}: {reason}", tr("Can't place it there"));
            // Stairs are wide: say how wide, as the drawn line is their
            // middle (the beginner house walk, 2026-12-31).
            if matches!(action, PlanAction::AddStair { .. }) {
                let width = new_stair_width(&pieces);
                said.push_str(". ");
                said.push_str(&axcenity_locale::tr_args(
                    "The stairs are {width} m wide, half of it each side of the line you draw.",
                    &[("width", &format!("{:.1}", width * 0.35))],
                ));
            }
            self.output.info(said);
            return;
        }
        let mut pieces = pieces;
        if matches!(action, PlanAction::AddPorch { .. }) {
            // Simple porches: the kind the panel's cards picked.
            let kind = super::porch_options::PorchKind::ALL[self.viewport.plan.porch_kind.min(3)];
            let mut settings = self.porch_kind_settings(kind);
            settings.extend(new_porch_posts(&self.world, plan));
            // Stair handles and railings at creation: the railing the
            // panel's Railing row picked, round a raised floor.
            if let Some(railing) = self.viewport.plan.porch_railing
                && kind.raised()
            {
                settings.retain(|(key, _)| *key != "Railings");
                settings.push(("Railings", Value::Bool(railing.is_some())));
                if let Some(style) = railing {
                    settings.push(("RailingStyle", railing_style_value(style)));
                }
            }
            for piece in &mut pieces {
                piece.properties.extend(settings.iter().cloned());
            }
        }
        let mut items = Vec::new();
        let mut names = Vec::new();
        for piece in pieces {
            let name = tree::unique_name(&self.world, plan, &piece.base);
            let id = self.new_plan_item(piece.class, &name, piece.properties);
            // In the tree at once, so the next name sees it.
            let _ = self.world.set_parent(id, Some(plan));
            items.push(id);
            names.push(name);
        }
        for &item in &items {
            let _ = self.world.set_parent(item, None);
        }
        let label = match names.as_slice() {
            [name] => format!("Add {name}"),
            _ => format!("Add {} items", names.len()),
        };
        let first = items.first().copied();
        self.place_in_plan(plan, items, label);
        self.select_from_viewport(first);
    }

    /// `Base` on the ground under `at` ([`plan_ground_under`]), if it
    /// isn't the floor.
    pub(super) fn base_on_ground(
        &self,
        plan: InstanceId,
        at: Vec2,
    ) -> Option<(&'static str, Value)> {
        let up = tidy(plan_ground_under(&self.world, plan, at)?);
        (up.abs() > 0.001).then_some(("Base", Value::Number(f64::from(up))))
    }

    /// Puts each of `items` at the end of `plan`, as one undo step.
    pub(super) fn place_in_plan(
        &mut self,
        plan: InstanceId,
        items: Vec<InstanceId>,
        label: String,
    ) {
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
        // A side along a wall the plan already has shares it, instead of
        // a second wall laid over it (`house_rooms.rs`).
        let drawn = Plan::of(&self.world, plan);
        let mut sides = Vec::new();
        let mut shared = Vec::new();
        for i in 0..count {
            let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
            match &drawn {
                Some(drawn) => {
                    let (pieces, along) = super::house_rooms::unshared(drawn, a, b);
                    sides.extend(pieces);
                    shared.extend(along);
                }
                None => sides.push((a, b)),
            }
        }
        let mut items = Vec::new();
        for (a, b) in sides {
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
        // A room added onto a house beside its floor above has a roof of
        // its own, against the house's wall: the house's roof is on the
        // floor above.
        let joins = !shared.is_empty() && !rooms.is_empty() && !rooms_before.is_empty();
        let own_roof = (joins && self.has_floor_above(plan)).then(|| {
            let name = tree::unique_name(&self.world, plan, "Roof");
            let properties = self.new_roof_properties();
            let roof = self.new_plan_item(ClassName::PlanRoof, &name, properties);
            items.push(roof);
            roof
        });
        for point in rooms {
            let name = tree::unique_name(&self.world, plan, "Room");
            let mut properties = vec![(
                "Point",
                Value::Vector2(Vector2::new(tidy(point.x), tidy(point.y))),
            )];
            if let Some(roof) = own_roof {
                properties.push(("Roof", Value::Instance(Some(roof))));
            }
            let room = self.new_plan_item(ClassName::PlanRoom, &name, properties);
            items.push(room);
        }
        let label = if walls == 1 {
            "Add Wall".to_owned()
        } else {
            format!("Add {walls} Walls")
        };
        self.place_in_plan(plan, items, label);
        if joins {
            self.offer_doorway(plan, &shared);
        }
    }

    /// A new door, window or opening's properties, cut into `wall`,
    /// `offset` units along it, built as the tool's preset (or your own,
    /// when one is picked for the tool).
    fn opening_properties(
        &self,
        wall: InstanceId,
        kind: OpeningKind,
        offset: f32,
    ) -> Vec<(&'static str, Value)> {
        // Sized for its walls: older, taller ones keep the old sizes.
        let preset = &self
            .viewport
            .plan
            .preset(kind)
            .for_walls(wall_height(&self.world, wall));
        let mut properties = vec![
            ("Wall", Value::Instance(Some(wall))),
            ("Offset", Value::Number(f64::from(tidy(offset)))),
        ];
        properties.extend(preset.properties());
        // The look picked for new ones in the Place panel.
        let looks = self.new_looks.properties(preset);
        properties.retain(|(key, _)| looks.iter().all(|(set, _)| set != key));
        properties.extend(looks);
        // A front door's surround: a transom, flat casing and a cap.
        if let Some(surround) = new_door_surround(&self.world, wall, preset) {
            properties.retain(|(key, _)| surround.iter().all(|(set, _)| set != key));
            properties.extend(surround);
        }
        // A door outdoors steps down to the ground, with a lantern by it.
        if kind == OpeningKind::Door && !preset.operation.rises() {
            for (key, value) in new_door_entry(&self.world, wall) {
                if properties.iter().all(|(set, _)| *set != key) {
                    properties.push((key, value));
                }
            }
        }
        // A window outdoors has curtains or a blind in some, as lived in.
        if kind == OpeningKind::Window {
            for (key, value) in new_window_dressing(&self.world, wall) {
                if properties.iter().all(|(set, _)| *set != key) {
                    properties.push((key, value));
                }
            }
        }
        // Your own preset, when one is picked for the tool.
        let kind_of = super::plan_presets::SavedKind::of_opening(kind);
        properties.extend(self.plan_presets.for_new(kind_of));
        properties
    }

    /// New stairs' properties, in `plan` from `start` up their first
    /// flight to `end`, shaped as the Stairs tool says.
    fn stair_properties(
        &self,
        plan: InstanceId,
        start: Vec2,
        end: Vec2,
        style: Vec<(&'static str, Value)>,
    ) -> Vec<(&'static str, Value)> {
        let input = &self.viewport.plan;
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
        stair_properties.extend(NEW_STAIR.map(|(name, n)| (name, Value::Number(n))));
        // Stair styles and undersides: the style picked, and what's under.
        let underside = input.stair_underside;
        stair_properties.extend(style);
        stair_properties.push(("Underside", enum_value("PlanUnderside", underside.name())));
        // Stair handles and railings at creation: the Railing row's style
        // (picking a stair style picks its own there first).
        stair_properties.retain(|(key, _)| *key != "RailingStyle");
        stair_properties.push((
            "RailingStyle",
            railing_style_value(self.viewport.plan.stair_railing_style),
        ));
        stair_properties.extend(base);
        stair_properties.extend(
            self.plan_presets
                .for_new(super::plan_presets::SavedKind::Stairs),
        );
        stair_properties
    }

    /// A gable roof over `plan`'s walls (`new_roof_properties`: 9 in 12,
    /// shingled), as one step. It's selected, so the panel shows its
    /// shapes.
    pub(super) fn add_plan_roof(&mut self, plan: InstanceId) {
        if self.playing() {
            return;
        }
        let name = tree::unique_name(&self.world, plan, "Roof");
        let properties = self.new_roof_properties();
        let roof = self.new_plan_item(ClassName::PlanRoof, &name, properties);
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
        let properties = self.new_roof_properties();
        let roof = self.new_plan_item(ClassName::PlanRoof, &name, properties);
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
        // A mansard's Pitch is its nearly flat top: going to one swaps the
        // default 30° (or a new roof's 9 in 12) for 15°, and coming back a
        // new roof's (a pitch set by hand stays).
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
        let usual = USUAL_PITCHES.iter().any(|to| (pitch - to).abs() < 1e-6);
        if to_mansard && !was_mansard && usual {
            edits.push(Edit::Property("Pitch", Value::Number(MANSARD_SWAP.1)));
        } else if was_mansard && !to_mansard && (pitch - MANSARD_SWAP.1).abs() < 1e-6 {
            let new = super::roof_coverings::NEW_ROOF_PITCH;
            edits.push(Edit::Property("Pitch", Value::Number(new)));
        }
        self.change_many(
            Field::Property("Shape"),
            format!("Make {who} {}", shape.label()),
            vec![(roof, edits)],
        );
        self.generate_frame();
    }

    /// Sets how high `plan`'s walls stand, floor to ceiling, as one
    /// step: every level above it (FloorPlans inside it, which stand where
    /// they're put) moves up or down with it, and its windows, doors and
    /// openings whose heads would come within [`UNDER_CEILING`] of the new
    /// top come down (a window's sill first, kept [`LOWEST_SILL`] up; then
    /// it's made shorter). Its porches, stairs and lamps follow on their
    /// own.
    pub(super) fn set_storey_height(&mut self, plan: InstanceId, height: f64) {
        if self.playing() {
            return;
        }
        let Some(instance) = self.world.get(plan) else {
            return;
        };
        let was = match instance.property("WallHeight") {
            Some(Value::Number(n)) => *n,
            _ => 10.0,
        };
        let by = height - was;
        let mut edits = vec![(
            plan,
            vec![Edit::Property("WallHeight", Value::Number(height))],
        )];
        for level in self.world.descendants(plan) {
            let Some(item) = self.world.get(level) else {
                continue;
            };
            if item.class() != ClassName::FloorPlan {
                continue;
            }
            if let Some(Value::Vector3(at)) = item.property("Position") {
                let moved = Vector3::new(at.x, tidy(at.y + by as f32), at.z);
                edits.push((
                    level,
                    vec![Edit::Property("Position", Value::Vector3(moved))],
                ));
            }
        }
        let top = height as f32 - UNDER_CEILING;
        for &child in instance.children() {
            let Some(item) = self.world.get(child) else {
                continue;
            };
            if item.class() != ClassName::PlanOpening {
                continue;
            }
            // In a wall of its own height, it's that wall's.
            if let Some(Value::Instance(Some(wall))) = item.property("Wall")
                && matches!(self.world.get(*wall).and_then(|w| w.property("Height")), Some(Value::Number(h)) if *h > 0.0)
            {
                continue;
            }
            let number = |name: &str| match item.property(name) {
                Some(Value::Number(n)) => *n as f32,
                _ => 0.0,
            };
            let (sill, tall) = (number("Sill"), number("Height"));
            if sill + tall <= top + 1e-3 {
                continue;
            }
            let lowest = if sill > 0.01 {
                LOWEST_SILL.min(sill)
            } else {
                0.0
            };
            let new_sill = (top - tall).max(lowest);
            let new_tall = (top - new_sill).max(1.0);
            let mut change = Vec::new();
            if (new_sill - sill).abs() > 1e-3 {
                change.push(Edit::Property(
                    "Sill",
                    Value::Number(f64::from(tidy(new_sill))),
                ));
            }
            if (new_tall - tall).abs() > 1e-3 {
                change.push(Edit::Property(
                    "Height",
                    Value::Number(f64::from(tidy(new_tall))),
                ));
            }
            if !change.is_empty() {
                edits.push((child, change));
            }
        }
        self.change_many(
            Field::Property("WallHeight"),
            "Change Ceiling Height".to_owned(),
            edits,
        );
        self.history.seal();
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
        // Wear stains' pictures are made in memory too: they're written
        // into the project, and the baked stains drawn from those files.
        let stains = runtime_stains(&self.world, plan);
        if !stains.is_empty() {
            let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
                self.output.warning(
                    "Open or save a project first: the wear stains' pictures are saved in it.",
                );
                return;
            };
            if let Err(problem) = save_stain_pictures(&folder, &stains) {
                self.output.warning(problem);
                return;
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
        for (id, texture) in &stains {
            let file = Value::String(stain_file(texture));
            let _ = self.world.set_property(*id, "Texture", file);
        }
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
                // Sketches drawn on it stay sketches, in the Model: their
                // cuts are in the baked parts now.
                for sketch in axcenity_procedural::plan_sketches::sketches_on(&self.world, item) {
                    let _ = self.world.set_parent(sketch, Some(model));
                }
            }
        }
        model
    }

    /// The Floor Plan pill (the steps and their tools, `floor_plan_pill`)
    /// and menu (the grid, a view from above and the step's settings), over
    /// the viewport while a plan is edited, the menu unless it's docked as a
    /// tab ([`Pane::FloorPlan`]); the shared tool menu (`app/tool_panel.rs`).
    /// It's in the windows' layer, so a window opened from it (Export as
    /// Model, Print Floor Plan) comes in front of it.
    pub(super) fn floor_plan_panel(&mut self, ctx: &egui::Context, viewport: egui::Rect) {
        let Some(plan) = self.floor_plan_editing() else {
            return;
        };
        // The steps and their tools, along the bottom, docked or not.
        self.floor_plan_pill(ctx, viewport, plan);
        let menu = super::tool_panel::ToolMenu {
            pane: Pane::FloorPlan,
            width: 420.0,
            start: super::tool_panel::Start::TopLeft,
        };
        self.tool_menu(
            ctx,
            viewport,
            menu,
            |_, ui| super::tool_panel::heading(ui, icons::BLUEPRINT, tr("Floor Plan")),
            |app, ui| app.floor_plan_controls(ui, plan, false),
        );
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

    /// Builds `openings` as a preset, or flips them or swaps their hinge,
    /// as one undo step.
    pub(super) fn change_openings(&mut self, openings: &[Opening], change: OpeningChange) {
        let mut edits: Vec<(InstanceId, Vec<Edit>)> = Vec::new();
        for opening in openings {
            let list: Vec<Edit> = match change {
                // Sized for its walls, as the tool would place it.
                OpeningChange::Preset(index) if PRESETS[index].kind == opening.kind => {
                    let walls = opening
                        .wall
                        .map_or(10.0, |wall| wall_height(&self.world, wall));
                    let preset = PRESETS[index].for_walls(walls);
                    let mut list: Vec<Edit> = preset
                        .properties()
                        .into_iter()
                        .map(|(name, value)| Edit::Property(name, value))
                        .collect();
                    // A transom stays over a door that can have one, its
                    // height added over the preset's; another loses it.
                    if opening.transom > 0 {
                        if preset.leaves > 0 && !preset.operation.rises() {
                            let tall = tidy(preset.height + TRANSOM);
                            list.push(Edit::Property("Height", Value::Number(f64::from(tall))));
                        } else {
                            list.push(Edit::Property("Transom", Value::Number(0.0)));
                        }
                    }
                    list
                }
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
            let list: Vec<Edit> =
                super::style_pictures::settings_in_building(&self.world, id, style)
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
        // The architectural materials it's drawn with, written into the
        // project first so the new parts find them.
        for file in style.material_files() {
            if let Some(entry) = architectural_materials::of_file(&file) {
                self.install_architectural_material(entry);
            }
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
    pub(super) fn building_of(&self, plan: InstanceId) -> InstanceId {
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
    pub(super) fn look_down_at_plan(&mut self, plan: InstanceId) {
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

/// Every wear stain (a ProjectedDecal) `plan`'s items (and the levels
/// above's) made with a picture made in memory, and that picture.
fn runtime_stains(world: &World, plan: InstanceId) -> Vec<(InstanceId, String)> {
    let Some(instance) = world.get(plan) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for &item in instance.children() {
        let Some(child) = world.get(item) else {
            continue;
        };
        if child.class() == ClassName::FloorPlan {
            out.extend(runtime_stains(world, item));
            continue;
        }
        for &id in child.children() {
            if let Some(decal) = world.get(id)
                && decal.class() == ClassName::ProjectedDecal
                && let Some(Value::String(texture)) = decal.property("Texture")
                && texture.starts_with(":runtime/wear/")
            {
                out.push((id, texture.clone()));
            }
        }
    }
    out
}

/// Where a baked wear stain's picture `texture` (`:runtime/wear/<name>`)
/// is kept in the project.
fn stain_file(texture: &str) -> String {
    let name = texture.rsplit('/').next().unwrap_or(texture);
    format!("assets/decals/wear/{name}")
}

/// Writes each of `stains`' pictures into the project's `folder` (made
/// again from its kind and number, as the floor plan made it); one
/// already there is kept.
fn save_stain_pictures(
    folder: &std::path::Path,
    stains: &[(InstanceId, String)],
) -> Result<(), String> {
    use axcenity_procedural::floor_plan::{
        STAIN_PICTURES, StainKind, stain_picture, stain_texture,
    };
    for kind in StainKind::ALL {
        for index in 0..STAIN_PICTURES {
            let texture = stain_texture(kind, index);
            if !stains.iter().any(|(_, t)| *t == texture) {
                continue;
            }
            let path = folder.join(stain_file(&texture));
            if path.is_file() {
                continue;
            }
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let (w, h, pixels) = stain_picture(kind, index);
            let picture =
                image::RgbaImage::from_raw(w, h, pixels).ok_or("a wear picture's size")?;
            picture.save(&path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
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

/// Adds a Start or End edit for each wall end moved, one list a wall.
/// How wide the new stairs among `pieces` are, in units (4, the class's,
/// when none says).
fn new_stair_width(pieces: &[NewPiece]) -> f32 {
    pieces
        .iter()
        .find(|p| p.class == ClassName::PlanStair)
        .and_then(|p| {
            p.properties
                .iter()
                .find_map(|(name, value)| match (*name, value) {
                    ("Width", Value::Number(w)) => Some(*w as f32),
                    _ => None,
                })
        })
        .unwrap_or(4.0)
}

/// The tool `action` placed one thing with, when `tool` is on and is one
/// that places one thing a click or a drag (not a chain of walls, a run
/// of railing or ramp, or a roof outline, which end their own way).
fn placing_tool(action: &PlanAction, tool: PlanTool) -> Option<PlanTool> {
    let placed = match action {
        PlanAction::AddOpening { .. } => {
            matches!(tool, PlanTool::Door | PlanTool::Window | PlanTool::Opening)
        }
        PlanAction::AddWalls { closed: true, .. } => tool == PlanTool::Room,
        PlanAction::AddFixture { .. } => tool == PlanTool::Fixture,
        PlanAction::AddBay { .. } => tool == PlanTool::Bay,
        PlanAction::AddBalcony { .. } => tool == PlanTool::Balcony,
        PlanAction::AddStair { .. } => tool == PlanTool::Stairs,
        PlanAction::AddColumn { .. } => tool == PlanTool::Column,
        PlanAction::AddSkylight { .. } => tool == PlanTool::Skylight,
        PlanAction::AddChimney { .. } => tool == PlanTool::Chimney,
        PlanAction::AddCeilingLight { .. } => tool == PlanTool::CeilingLight,
        PlanAction::AddBeam { .. } => tool == PlanTool::Beam,
        PlanAction::AddPorch { .. } => tool == PlanTool::Porch,
        _ => false,
    };
    placed.then_some(tool)
}

fn wall_end_edits(
    edits: &mut Vec<(InstanceId, Vec<Edit>)>,
    moves: Vec<(crate::viewport::floor_plan::WallEnd, Vec2)>,
) {
    for ((wall, start), at) in moves {
        let name = if start { "Start" } else { "End" };
        push_edit(edits, wall, Edit::Property(name, plan_point(at)));
    }
}

fn push_edit(edits: &mut Vec<(InstanceId, Vec<Edit>)>, id: InstanceId, edit: Edit) {
    match edits.iter_mut().find(|(i, _)| *i == id) {
        Some((_, list)) => list.push(edit),
        None => edits.push((id, vec![edit])),
    }
}

/// A point on the plan as a property value, tidied.
fn plan_point(at: Vec2) -> Value {
    Value::Vector2(Vector2::new(tidy(at.x), tidy(at.y)))
}

pub(super) fn tidy(value: f32) -> f32 {
    // A ten-thousandth, not a thousandth: rounding both ends of a slanted
    // wall to a thousandth moved its length by up to 0.0007, so one
    // snapped to 6 read 6.001.
    crate::viewport::floor_plan::tidy_point(value)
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
