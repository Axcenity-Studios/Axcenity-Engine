//! The Place panel's Building group (`place_browser.rs`): each door,
//! window and opening preset, stair shape, porch kind, wall fixture and
//! lamp (a wall lantern or sconce, a ceiling light),
//! and the Floor Plan tools that place one thing (ramps, railings, fences,
//! columns, beams, skylights, chimneys, gutters and downspouts), as a
//! tile with the Floor Plan panel's own picture of it. A click picks that
//! Floor Plan tool with that choice ([`EditorApp::arm_plan`]; a plan is
//! inserted first when none is being edited), so placing is the tool's
//! own, with its ghost and snapping. Wall, Room and Roof are drawn, not
//! placed: they stay drawing tools.

use std::sync::OnceLock;

use axcenity_locale::{tr, tr_args, tr_ctx, tr_key};
use axcenity_procedural::floor_plan::{
    BalconyKind, BayShape, CeilingKind, DoorStyle, FixtureKind, Grille, OpeningKind, PRESETS,
    Preset, StairShape,
};
use egui::{Painter, Rect};

use super::door_styles::Pick as DoorPick;
use super::plan_presets::SavedKind;
use super::porch_options::PorchKind;
use super::*;
use crate::viewport::floor_plan::PlanTool;

/// One Building tile's choice: what the Floor Plan tool it picks makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum PlanPick {
    /// `PRESETS[index]`, a door, window or opening.
    Preset(usize),
    /// Stairs of this shape, turning left or not.
    Stairs(StairShape, bool),
    /// `PorchKind::ALL[index]`.
    Porch(usize),
    /// `FixtureKind::ALL[index]`.
    Fixture(usize),
    /// `CeilingKind::ALL[index]`.
    Ceiling(usize),
    /// `BayShape::ALL[index]`: a bay window.
    Bay(usize),
    /// `BalconyKind::ALL[index]`: a balcony in front of a door.
    Balcony(usize),
    /// A tool that makes one thing.
    Tool(PlanTool),
}

/// The tools that place one thing, by section, after the presets, stairs,
/// porches and fixtures.
const TOOLS: [(PlanTool, &str); 9] = [
    (PlanTool::Ramp, tr_key("Stairs and ramps")),
    (PlanTool::Railing, tr_key("Railings and fences")),
    (PlanTool::Fence, tr_key("Railings and fences")),
    (PlanTool::Column, tr_key("Structure")),
    (PlanTool::Beam, tr_key("Structure")),
    (PlanTool::Skylight, tr_key("Roof pieces")),
    (PlanTool::Chimney, tr_key("Roof pieces")),
    (PlanTool::Gutter, tr_key("Roof pieces")),
    (PlanTool::Downspout, tr_key("Roof pieces")),
];

/// The stair shapes, by name and what they are.
const STAIRS: [(StairShape, bool, &str, &str); 6] = [
    (
        StairShape::Straight,
        false,
        "Straight stairs",
        tr_key("One straight flight."),
    ),
    (
        StairShape::L,
        false,
        "L-shaped stairs",
        tr_key("Two flights at a quarter turn, a landing between them."),
    ),
    (
        StairShape::L,
        true,
        "L-shaped stairs, turning left",
        tr_key("Two flights at a quarter turn, a landing between them."),
    ),
    (
        StairShape::U,
        false,
        "U-shaped stairs",
        tr_key("Two flights side by side, turning back (a half turn) at a landing across both."),
    ),
    (
        StairShape::U,
        true,
        "U-shaped stairs, turning left",
        tr_key("Two flights side by side, turning back (a half turn) at a landing across both."),
    ),
    (
        StairShape::Spiral,
        false,
        "Spiral stairs",
        tr_key("Wedge treads winding round a pole."),
    ),
];

/// A Building tile: its choice, the id the panel knows it by (`plan:` and
/// its name), its section, name and what it is.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Tile {
    pub pick: PlanPick,
    pub id: &'static str,
    pub section: &'static str,
    pub name: &'static str,
    pub about: &'static str,
}

/// Every Building tile, in the panel's order: doors, windows, bay windows,
/// openings,
/// stairs and ramps, porches, railings and fences, structure, roof pieces,
/// wall fixtures.
pub(in crate::app) fn tiles() -> &'static [Tile] {
    static TILES: OnceLock<Vec<Tile>> = OnceLock::new();
    TILES.get_or_init(|| {
        let id =
            |name: &str| -> &'static str { Box::leak(format!("plan:{name}").into_boxed_str()) };
        let mut tiles = Vec::new();
        for (kind, section, tool) in [
            (OpeningKind::Door, tr_key("Doors"), PlanTool::Door),
            (OpeningKind::Window, tr_key("Windows"), PlanTool::Window),
            (OpeningKind::Opening, tr_key("Openings"), PlanTool::Opening),
        ] {
            for (index, preset) in Preset::of_kind(kind) {
                tiles.push(Tile {
                    pick: PlanPick::Preset(index),
                    id: id(preset.name),
                    section,
                    name: preset.name,
                    about: tool.hint(),
                });
            }
            // Bay windows: their own section, after the windows.
            if kind == OpeningKind::Window {
                for (index, shape) in BayShape::ALL.into_iter().enumerate() {
                    let name = super::bay_windows::kind_label(shape);
                    tiles.push(Tile {
                        pick: PlanPick::Bay(index),
                        id: id(name),
                        section: tr_key("Bay windows"),
                        name,
                        about: super::bay_windows::kind_tip(shape),
                    });
                }
                // Balconies: their own section, after the bay windows.
                for (index, kind) in BalconyKind::ALL.into_iter().enumerate() {
                    let name = super::balconies::kind_label(kind);
                    tiles.push(Tile {
                        pick: PlanPick::Balcony(index),
                        id: id(name),
                        section: tr_key("Balconies"),
                        name,
                        about: super::balconies::kind_tip(kind),
                    });
                }
            }
        }
        for (shape, left, name, about) in STAIRS {
            tiles.push(Tile {
                pick: PlanPick::Stairs(shape, left),
                id: id(name),
                section: tr_key("Stairs and ramps"),
                name,
                about,
            });
        }
        let tool_tile = |tool: PlanTool, section| Tile {
            pick: PlanPick::Tool(tool),
            id: id(tool.label()),
            section,
            name: tool.label(),
            about: tool.hint(),
        };
        tiles.push(tool_tile(PlanTool::Ramp, tr_key("Stairs and ramps")));
        for (index, kind) in PorchKind::ALL.into_iter().enumerate() {
            tiles.push(Tile {
                pick: PlanPick::Porch(index),
                id: id(kind.label()),
                section: tr_key("Porches"),
                name: kind.label(),
                about: kind.tip(),
            });
        }
        for (tool, section) in TOOLS.into_iter().skip(1) {
            tiles.push(tool_tile(tool, section));
        }
        // Lamps after the other fixtures, in a section of their own with
        // the ceiling lights.
        let (fittings, lamps): (Vec<_>, Vec<_>) = FixtureKind::ALL
            .into_iter()
            .enumerate()
            .partition(|(_, kind)| !kind.is_lamp());
        for (index, kind) in fittings.into_iter().chain(lamps) {
            let name = super::wall_fixtures::kind_label(kind);
            tiles.push(Tile {
                pick: PlanPick::Fixture(index),
                id: id(name),
                section: if kind.is_lamp() {
                    tr_key("Lights")
                } else {
                    tr_key("Wall fixtures")
                },
                name,
                about: super::wall_fixtures::kind_tip(kind),
            });
        }
        for (index, kind) in CeilingKind::ALL.into_iter().enumerate() {
            let name = super::ceiling_lights::kind_label(kind);
            tiles.push(Tile {
                pick: PlanPick::Ceiling(index),
                id: id(name),
                section: tr_key("Lights"),
                name,
                about: super::ceiling_lights::kind_tip(kind),
            });
        }
        tiles
    })
}

/// The Building section that lists `tool`'s choices, for a tool button
/// elsewhere (the floor plan's tool row) to open the Place panel on:
/// `open_place(section_of(tool).map(Shelf::Section))`. `None` for a drawing
/// tool (Select, Wall, Room, Draw Roof).
pub(in crate::app) fn section_of(tool: PlanTool) -> Option<&'static str> {
    tiles()
        .iter()
        .find(|tile| tile.pick.tool() == tool)
        .map(|tile| tile.section)
}

/// A Building tile's name, or its tool's, in the interface's language: as a
/// piece of a house ("Slider" is a window, "Column" a post), so each is
/// listed here for the catalogs.
pub(in crate::app) fn building_name(name: &'static str) -> &'static str {
    match name {
        "Panel Door" => tr_ctx("building", "Panel Door"),
        "Glazed Door" => tr_ctx("building", "Glazed Door"),
        "Double Doors" => tr_ctx("building", "Double Doors"),
        "French Doors" => tr_ctx("building", "French Doors"),
        "Sliding Patio Door" => tr_ctx("building", "Sliding Patio Door"),
        "Garage Door" => tr_ctx("building", "Garage Door"),
        "Doorway" => tr_ctx("building", "Doorway"),
        "Double Hung" => tr_ctx("building", "Double Hung"),
        "Single" => tr_ctx("building", "Single"),
        "Casement" => tr_ctx("building", "Casement"),
        "Six Panes" => tr_ctx("building", "Six Panes"),
        "Slider" => tr_ctx("building", "Slider"),
        "Awning" => tr_ctx("building", "Awning"),
        "Tall" => tr_ctx("building", "Tall"),
        "Picture" => tr_ctx("building", "Picture"),
        "Opening" => tr_ctx("building", "Opening"),
        "Wide Opening" => tr_ctx("building", "Wide Opening"),
        "Pass-Through" => tr_ctx("building", "Pass-Through"),
        "Straight stairs" => tr_ctx("building", "Straight stairs"),
        "L-shaped stairs" => tr_ctx("building", "L-shaped stairs"),
        "L-shaped stairs, turning left" => tr_ctx("building", "L-shaped stairs, turning left"),
        "U-shaped stairs" => tr_ctx("building", "U-shaped stairs"),
        "U-shaped stairs, turning left" => tr_ctx("building", "U-shaped stairs, turning left"),
        "Spiral stairs" => tr_ctx("building", "Spiral stairs"),
        "Ramp" => tr_ctx("building", "Ramp"),
        "Patio" => tr_ctx("building", "Patio"),
        "Deck" => tr_ctx("building", "Deck"),
        "Covered Porch" => tr_ctx("building", "Covered Porch"),
        "Porch" => tr_ctx("building", "Porch"),
        "Railing" => tr_ctx("building", "Railing"),
        "Fence" => tr_ctx("building", "Fence"),
        "Column" => tr_ctx("building", "Column"),
        "Beam" => tr_ctx("building", "Beam"),
        "Skylight" => tr_ctx("building", "Skylight"),
        "Chimney" => tr_ctx("building", "Chimney"),
        "Gutter" => tr_ctx("building", "Gutter"),
        "Downspout" => tr_ctx("building", "Downspout"),
        "Electric Meter" => tr_ctx("building", "Electric Meter"),
        "Hose Tap" => tr_ctx("building", "Hose Tap"),
        "Dryer Vent" => tr_ctx("building", "Dryer Vent"),
        "Air Conditioner" => tr_ctx("building", "Air Conditioner"),
        "Wall Lantern" => tr_ctx("building", "Wall Lantern"),
        "Wall Sconce" => tr_ctx("building", "Wall Sconce"),
        "Flush Light" => tr_ctx("building", "Flush Light"),
        "Pendant Light" => tr_ctx("building", "Pendant Light"),
        "Ceiling Light" => tr_ctx("building", "Ceiling Light"),
        "Door" => tr_ctx("building", "Door"),
        "Window" => tr_ctx("building", "Window"),
        "Stairs" => tr_ctx("building", "Stairs"),
        "Wall Fixture" => tr_ctx("building", "Wall Fixture"),
        "Angled Bay" => tr_ctx("building", "Angled Bay"),
        "Box Bay" => tr_ctx("building", "Box Bay"),
        "Bow Window" => tr_ctx("building", "Bow Window"),
        "Bay Window" => tr_ctx("building", "Bay Window"),
        "Slab Balcony" => tr_ctx("building", "Slab Balcony"),
        "Bracket Balcony" => tr_ctx("building", "Bracket Balcony"),
        "Juliet Balcony" => tr_ctx("building", "Juliet Balcony"),
        "Balcony" => tr_ctx("building", "Balcony"),
        other => other,
    }
}

impl PlanPick {
    /// The Floor Plan tool it picks.
    pub(in crate::app) fn tool(self) -> PlanTool {
        match self {
            PlanPick::Preset(index) => match PRESETS[index].kind {
                OpeningKind::Door => PlanTool::Door,
                OpeningKind::Window => PlanTool::Window,
                OpeningKind::Opening => PlanTool::Opening,
            },
            PlanPick::Stairs(..) => PlanTool::Stairs,
            PlanPick::Porch(_) => PlanTool::Porch,
            PlanPick::Fixture(_) => PlanTool::Fixture,
            PlanPick::Ceiling(_) => PlanTool::CeilingLight,
            PlanPick::Bay(_) => PlanTool::Bay,
            PlanPick::Balcony(_) => PlanTool::Balcony,
            PlanPick::Tool(tool) => tool,
        }
    }

    /// The saved preset kind its tool's new pieces can take instead.
    fn saved_kind(self) -> Option<SavedKind> {
        match self {
            PlanPick::Preset(index) => Some(SavedKind::of_opening(PRESETS[index].kind)),
            PlanPick::Stairs(..) => Some(SavedKind::Stairs),
            _ => None,
        }
    }

    /// Its picture, the Floor Plan panel's own, in `rect`.
    pub(in crate::app) fn draw(self, painter: &Painter, rect: Rect, accent: egui::Color32) {
        match self {
            PlanPick::Preset(index) => {
                super::option_pictures::draw_preset(painter, rect, &PRESETS[index])
            }
            PlanPick::Stairs(shape, left) => {
                super::option_pictures::draw_stairs(painter, rect, accent, shape, left)
            }
            PlanPick::Porch(index) => {
                super::porch_options::draw_kind(painter, rect, PorchKind::ALL[index])
            }
            PlanPick::Fixture(index) => {
                super::wall_fixtures::draw_kind(painter, rect, FixtureKind::ALL[index])
            }
            PlanPick::Ceiling(index) => {
                super::ceiling_lights::draw_kind(painter, rect, CeilingKind::ALL[index])
            }
            PlanPick::Bay(index) => {
                super::bay_windows::draw_kind(painter, rect, BayShape::ALL[index])
            }
            PlanPick::Balcony(index) => {
                super::balconies::draw_kind(painter, rect, BalconyKind::ALL[index])
            }
            PlanPick::Tool(tool) => super::plan_tool_icons::draw_tool(painter, rect, accent, tool),
        }
    }
}

impl EditorApp {
    /// Picks `pick`'s Floor Plan tool with its choice, inserting a plan
    /// first if none is being edited; or, picked already, puts it down
    /// (back to Select).
    pub(in crate::app) fn arm_plan(&mut self, pick: PlanPick) {
        if self.plan_armed(pick) {
            self.viewport.plan.stop();
            self.viewport.plan.tool = PlanTool::Select;
            return;
        }
        self.put_piece_down();
        self.put_left_button_tools_away();
        if self.tool == Tool::Lighting {
            self.tool = Tool::Select;
        }
        self.pick_plan_tool(pick.tool());
        let input = &mut self.viewport.plan;
        match pick {
            PlanPick::Preset(index) => input.pick_preset(PRESETS[index].kind, index),
            PlanPick::Stairs(shape, left) => {
                input.stair_shape = shape;
                input.stair_turn_left = left;
            }
            PlanPick::Porch(index) => input.porch_kind = index,
            PlanPick::Fixture(index) => input.fixture_kind = index,
            PlanPick::Ceiling(index) => input.ceiling_kind = index,
            PlanPick::Bay(index) => input.bay_kind = index,
            PlanPick::Balcony(index) => input.balcony_kind = index,
            PlanPick::Tool(_) => {}
        }
        // The tile's own choice, not a saved preset picked for new ones.
        if let Some(kind) = pick.saved_kind() {
            self.plan_presets.pick_for_new(kind, None);
        }
        self.output.info(tr_args(
            "{tool}: click in the Scene view, as the Floor Plan panel says. Esc stops.",
            &[(
                "tool",
                &building_name(super::wall_fixtures::tool_name(
                    pick.tool(),
                    self.viewport.plan.fixture_kind,
                )),
            )],
        ));
    }

    /// Whether `pick`'s tool is picked with its choice on a plan being
    /// edited.
    pub(in crate::app) fn plan_armed(&self, pick: PlanPick) -> bool {
        let input = &self.viewport.plan;
        if self.floor_plan_editing().is_none() || input.tool != pick.tool() {
            return false;
        }
        if pick
            .saved_kind()
            .is_some_and(|kind| self.plan_presets.picked_for_new(kind).is_some())
        {
            return false;
        }
        match pick {
            PlanPick::Preset(index) => {
                input.preset(PRESETS[index].kind).name == PRESETS[index].name
            }
            PlanPick::Stairs(shape, left) => {
                input.stair_shape == shape
                    && (shape == StairShape::Straight || input.stair_turn_left == left)
            }
            PlanPick::Porch(index) => input.porch_kind == index,
            PlanPick::Fixture(index) => input.fixture_kind == index,
            PlanPick::Ceiling(index) => input.ceiling_kind == index,
            PlanPick::Bay(index) => input.bay_kind == index,
            PlanPick::Balcony(index) => input.balcony_kind == index,
            PlanPick::Tool(_) => true,
        }
    }
}

/// The look new doors and windows take, picked in the Place panel's style
/// row while a door or window tile is: `None` is the preset's own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::app) struct NewLooks {
    /// Glass, or a style for leaves without it.
    pub door: Option<DoorPick>,
    /// How windows' glass is divided.
    pub grille: Option<Grille>,
}

impl NewLooks {
    /// What a new opening made from `preset` takes from them, after the
    /// preset's own properties.
    pub(in crate::app) fn properties(&self, preset: &Preset) -> Vec<(&'static str, Value)> {
        let mut properties = Vec::new();
        if has_leaves(preset) {
            match self.door {
                Some(DoorPick::Glass) => properties.push(("Glazed", Value::Bool(true))),
                Some(DoorPick::Style(style)) => {
                    properties.push(("Glazed", Value::Bool(false)));
                    properties.push(("DoorStyle", super::door_styles::item(style.name())));
                }
                None => {}
            }
        }
        if preset.kind == OpeningKind::Window
            && let Some(grille) = self.grille
        {
            properties.push((
                "Grille",
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "PlanGrille".to_owned(),
                    item: grille.name().to_owned(),
                }),
            ));
        }
        properties
    }

    /// The door look a new door from `preset` has: the one picked, else
    /// the preset's own.
    fn door_of(&self, preset: &Preset) -> DoorPick {
        self.door.unwrap_or(if preset.glazed {
            DoorPick::Glass
        } else {
            DoorPick::Style(DoorStyle::default())
        })
    }
}

/// Whether a door from `preset` has leaves the plan makes (not a doorway,
/// not one that rolls up), so it takes a door style.
fn has_leaves(preset: &Preset) -> bool {
    preset.kind == OpeningKind::Door && preset.leaves > 0 && !preset.operation.rises()
}

impl PlanPick {
    /// Its picture as [`Self::draw`] draws it, but a door or window in the
    /// look picked for new ones (`looks`) when one is: the picked tile
    /// shows what its tool will make.
    pub(in crate::app) fn draw_as(
        self,
        painter: &Painter,
        rect: Rect,
        accent: egui::Color32,
        looks: &NewLooks,
    ) {
        if let PlanPick::Preset(index) = self {
            let preset = &PRESETS[index];
            if has_leaves(preset)
                && let Some(door) = looks.door
            {
                // A leaf each side for a pair, in halves of the picture.
                let leaves = preset.leaves.clamp(1, 2) as f32;
                let width = rect.width() / leaves;
                for leaf in 0..preset.leaves.clamp(1, 2) {
                    let left = rect.min.x + width * f32::from(leaf);
                    let half = Rect::from_min_max(
                        egui::pos2(left, rect.min.y),
                        egui::pos2(left + width, rect.max.y),
                    );
                    super::door_styles::draw_style(painter, half, door);
                }
                return;
            }
            if preset.kind == OpeningKind::Window
                && let Some(grille) = looks.grille
            {
                super::opening_grilles::draw_grille(
                    painter,
                    rect,
                    super::opening_grilles::Pick::Grille(grille),
                );
                return;
            }
        }
        self.draw(painter, rect, accent);
    }
}

impl EditorApp {
    /// The style row over the Place panel's tiles while a door, window or
    /// stairs tile is picked: how new ones are made, as cards. Nothing for
    /// other tiles.
    pub(in crate::app) fn place_style_row(&mut self, ui: &mut egui::Ui) {
        let Some(pick) = tiles()
            .iter()
            .map(|tile| tile.pick)
            .find(|&pick| self.plan_armed(pick))
        else {
            return;
        };
        let styled = match pick {
            PlanPick::Preset(index) => {
                has_leaves(&PRESETS[index]) || PRESETS[index].kind == OpeningKind::Window
            }
            PlanPick::Stairs(..) => true,
            _ => false,
        };
        if !styled {
            return;
        }
        // On a panel of its own, so it reads as the picked tile's.
        let palette = theme::palette(ui.ctx());
        egui::Frame::new()
            .fill(palette.control_hover.gamma_multiply(0.6))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| self.place_style_cards(ui, pick));
        ui.add_space(8.0);
    }

    /// [`Self::place_style_row`]'s cards for `pick`.
    fn place_style_cards(&mut self, ui: &mut egui::Ui, pick: PlanPick) {
        match pick {
            PlanPick::Preset(index) if has_leaves(&PRESETS[index]) => {
                let preset = &PRESETS[index];
                crate::widgets::section_label(ui, tr("Style for new doors"));
                let mut picked = None;
                ui.horizontal_wrapped(|ui| {
                    let picks = std::iter::once(DoorPick::Glass)
                        .chain(DoorStyle::ALL.into_iter().map(DoorPick::Style));
                    for choice in picks {
                        let on = self.new_looks.door_of(preset) == choice;
                        if super::door_styles::style_button(ui, on, choice)
                            .on_hover_text(super::door_styles::tip(choice))
                            .clicked()
                        {
                            picked = Some(choice);
                        }
                    }
                });
                if let Some(choice) = picked {
                    self.new_looks.door = Some(choice);
                }
            }
            PlanPick::Preset(index) if PRESETS[index].kind == OpeningKind::Window => {
                crate::widgets::section_label(ui, tr("Glass of new windows"));
                let mut picked = None;
                ui.horizontal_wrapped(|ui| {
                    for grille in Grille::ALL {
                        let on = self.new_looks.grille.unwrap_or_default() == grille;
                        let choice = super::opening_grilles::Pick::Grille(grille);
                        if super::opening_grilles::grille_button(ui, on, choice)
                            .on_hover_text(grille.tip())
                            .clicked()
                        {
                            picked = Some(grille);
                        }
                    }
                });
                if let Some(grille) = picked {
                    self.new_looks.grille = Some(grille);
                }
            }
            PlanPick::Stairs(..) => {
                crate::widgets::section_label(ui, tr("New stairs"));
                super::stair_styles::new_stair_rows(ui, &mut self.viewport.plan);
            }
            _ => {}
        }
    }
}
