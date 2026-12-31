//! The Terrain Studio's four steps, in the order a landscape is made: Land
//! (its shape), Ground (what it's covered with), Plants, and Water. Each
//! holds a row of tools and the sections that go with them. The steps and
//! the shown step's tools are in the Scene View's bar, as the floor plan's
//! are (`app/terrain_pill.rs`); the panel shows the step's sections and the
//! held tool's options. Before 2026-12-29 they were
//! three tabs, Sculpt, Materials and Terrain, with Generate on the last
//! one, after the brushes that shape what it makes (Paul: "lack of clarity
//! behind the tools").
//!
//! The step shown is always the held tool's, however it was picked (a key,
//! the ribbon's Brush menu, universal search); with no tool held it's the
//! last one shown, remembered across restarts in egui's memory like the
//! sections' folds. Switching steps with a tool held picks that step's
//! last-used tool.

use super::*;
use axcenity_locale::tr;

/// One of the Terrain Studio's steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StudioTab {
    /// The landscape's shape: Generate, then the brushes that shape it.
    #[default]
    Land,
    /// Painting the ground, and its layers.
    Ground,
    /// Grass, biomes and scatter rules.
    Plants,
    /// Water, rivers and coasts.
    Water,
}

/// Where the step shown is remembered in egui's memory (saved with the
/// window). Not the three tabs' old key: their numbers meant other tabs.
const TAB_MEMORY: &str = "terrain studio step";

/// Land's tools: a new landscape first, then the brushes, the ones people
/// reach for first ahead of [`LAND_IN_BAR`].
const LAND: [TerrainTool; 12] = [
    TerrainTool::Generate,
    TerrainTool::Raise,
    TerrainTool::Smooth,
    TerrainTool::Flatten,
    TerrainTool::Grade,
    TerrainTool::Holes,
    TerrainTool::Sculpt,
    TerrainTool::Stamp,
    TerrainTool::Noise,
    TerrainTool::Erode,
    TerrainTool::Masks,
    TerrainTool::Mouth,
];

/// How many of Land's tools the Scene View's bar shows as buttons; the
/// rest are under its More.
pub const LAND_IN_BAR: usize = 6;
/// The Lake brush's size the first time it's held: a pond about 16 units
/// (5.6 m) across where it's clicked, dragged out from there.
pub const LAKE_BRUSH: f32 = 8.0;

const GROUND: [TerrainTool; 2] = [TerrainTool::Paint, TerrainTool::Auto];
const PLANTS: [TerrainTool; 1] = [TerrainTool::Grass];
const WATER: [TerrainTool; 3] = [TerrainTool::Water, TerrainTool::River, TerrainTool::Coast];

impl StudioTab {
    pub const ALL: [StudioTab; 4] = [
        StudioTab::Land,
        StudioTab::Ground,
        StudioTab::Plants,
        StudioTab::Water,
    ];

    /// Its tools, in palette order.
    pub fn tools(self) -> &'static [TerrainTool] {
        match self {
            StudioTab::Land => &LAND,
            StudioTab::Ground => &GROUND,
            StudioTab::Plants => &PLANTS,
            StudioTab::Water => &WATER,
        }
    }

    /// The step `tool` is on.
    pub fn of(tool: TerrainTool) -> StudioTab {
        Self::ALL
            .into_iter()
            .find(|tab| tab.tools().contains(&tool))
            .unwrap_or_default()
    }

    pub fn label(self) -> &'static str {
        match self {
            StudioTab::Land => tr("Land"),
            StudioTab::Ground => tr("Ground"),
            StudioTab::Plants => tr("Plants"),
            StudioTab::Water => tr("Water"),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            StudioTab::Land => icons::MOUNTAINS,
            StudioTab::Ground => icons::PAINT_BRUSH,
            StudioTab::Plants => icons::TREE,
            StudioTab::Water => icons::DROP,
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            StudioTab::Land => tr("Step 1: make a landscape, then shape it with the brushes"),
            StudioTab::Ground => tr("Step 2: grass, rock, sand and snow on the ground"),
            StudioTab::Plants => tr("Step 3: grass, trees and bushes"),
            StudioTab::Water => tr("Step 4: lakes, rivers and coasts"),
        }
    }

    /// What to do while none of its tools is picked.
    pub(super) fn pick_hint(self) -> &'static str {
        match self {
            StudioTab::Land => {
                tr("Pick Generate to make a new landscape, or a brush to shape this one by hand.")
            }
            StudioTab::Ground => tr("Pick a tool to paint the ground."),
            StudioTab::Plants => tr("Add grass and plants, or change the ones already there."),
            StudioTab::Water => tr("Pick a tool to add water, a river or a coast."),
        }
    }

    /// Its number, counted from 1, as its chip says.
    pub fn number(self) -> usize {
        self.index() + 1
    }

    fn index(self) -> usize {
        self as usize
    }
}

impl TerrainStudio {
    /// The step shown: the held tool's, or the last one shown.
    pub fn tab(&self) -> StudioTab {
        self.tool.map_or(self.tab, StudioTab::of)
    }

    /// Why `tool` can't be picked now, if it can't: while a new landscape
    /// waits to be used or cancelled, the brushes would shape the ground
    /// underneath it, which the preview then replaces.
    pub fn blocked(&self, tool: TerrainTool) -> Option<&'static str> {
        let waiting = self.preview.as_ref().is_some_and(|p| !p.erosion);
        (waiting && tool != TerrainTool::Generate && StudioTab::of(tool) == StudioTab::Land).then(
            || tr("Use this landscape or Cancel first: the brushes shape the ground you keep."),
        )
    }

    /// Picks `tool` (or puts the tool down), showing its step, unless it's
    /// [`Self::blocked`]. Every route that picks a tool goes through here,
    /// so its step is shown.
    pub fn pick(&mut self, tool: Option<TerrainTool>) {
        // A key or a menu can't pick a brush the buttons show greyed.
        if let Some(tool) = tool
            && self.tool != Some(tool)
            && self.blocked(tool).is_some()
        {
            return;
        }
        self.tab = self.tab();
        if let Some(tool) = tool {
            self.tab = StudioTab::of(tool);
        }
        if self.tool != tool {
            self.grade.start = None;
            self.river.points.clear();
            self.coast.points.clear();
            self.swap_brush_size(self.tool, tool);
        }
        self.tool = tool;
    }

    /// Each step keeps its own brush size: a brush picked in another step
    /// than the last one held starts at the size it had there (the step's
    /// own default the first time: [`LAKE_BRUSH`] for the Lake), and the
    /// last one's is kept for it (2026-12-30 beginner's walk: the Lake
    /// brush took Raise's 28-unit size, so the first lake came out 55
    /// units across). Before any brush is held the size is Land's.
    fn swap_brush_size(&mut self, from: Option<TerrainTool>, to: Option<TerrainTool>) {
        let step =
            |tool: Option<TerrainTool>| tool.filter(|tool| tool.is_brush()).map(StudioTab::of);
        let slot = |tab: StudioTab| StudioTab::ALL.iter().position(|&t| t == tab).unwrap_or(0);
        if let Some(tab) = step(from) {
            self.last_brush_step = tab;
        }
        let Some(tab) = step(to) else {
            return;
        };
        if tab == self.last_brush_step {
            return;
        }
        self.brush_sizes[slot(self.last_brush_step)] = Some(self.brush.radius);
        self.brush.radius = self.brush_sizes[slot(tab)].unwrap_or(match tab {
            StudioTab::Water => LAKE_BRUSH,
            _ => Brush::default().radius,
        });
        self.last_brush_step = tab;
    }

    /// Shows `tab` with no tool held, so its own buttons show (Paint the
    /// ground, Add plants, Add water): a held tool is put down. Until the
    /// 2026-12-29 beginner's pass it picked the step's last-used tool, so
    /// going through the steps with a brush in hand never showed them.
    pub fn switch_tab(&mut self, tab: StudioTab) {
        if tab == self.tab() {
            return;
        }
        if self.tool.is_some() {
            self.pick(None);
        }
        self.tab = tab;
    }

    /// Before drawing: shows the held tool's step (it may have been set
    /// directly), restores the step from the last run once, and
    /// shows Ground when a layer is newly selected, or Plants for a biome,
    /// scatter rule or grass, while no tool is held.
    pub(super) fn settle_tab(&mut self, ctx: &egui::Context, cx: &StudioContext) {
        let memory = egui::Id::new(TAB_MEMORY);
        if !self.tab_restored {
            self.tab_restored = true;
            if let Some(index) = ctx.data_mut(|data| data.get_persisted::<usize>(memory)) {
                self.tab = StudioTab::ALL.get(index).copied().unwrap_or_default();
            }
        }
        self.pick(self.tool);
        if cx.selected != self.last_selected {
            self.last_selected = cx.selected;
            let step = cx
                .selected
                .and_then(|id| cx.world.get(id))
                .and_then(|i| match i.class() {
                    ClassName::TerrainLayer => Some(StudioTab::Ground),
                    ClassName::Biome | ClassName::ScatterRule | ClassName::GrassLayer => {
                        Some(StudioTab::Plants)
                    }
                    _ => None,
                });
            if let Some(step) = step
                && self.tool.is_none()
            {
                self.tab = step;
            }
        }
        let index = self.tab().index();
        ctx.data_mut(|data| data.insert_persisted(memory, index));
    }
}
