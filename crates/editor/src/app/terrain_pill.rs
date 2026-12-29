//! The Terrain Studio's bar along the Scene View's bottom (layout A, Paul
//! 2026-12-29), the same pill as the floor plan's (`scene_pill.rs`): the
//! four steps, 1 Land, 2 Ground, 3 Plants, 4 Water, then the shown step's
//! tools. Their settings stay in the Terrain panel. Land's first few tools
//! are buttons and the rest are under More; Water says where roads are, so
//! it doesn't look like a second set of road tools. While a new landscape
//! waits to be used, Land's brushes are greyed and say why.

use super::scene_pill;
use super::*;
use crate::ribbon_tabs::modes::Mode;
use crate::ribbon_tabs::{ActiveTab, BuiltInTab};
use crate::terrain_studio::{LAND_IN_BAR, StudioTab};
use axcenity_editor_tools::terrain_tool::TerrainTool;
use axcenity_locale::tr;

/// What a click in the bar asked for.
#[derive(Default)]
struct Asks {
    step: Option<StudioTab>,
    /// A tool to pick, or `Some(None)` to put the held one down.
    tool: Option<Option<TerrainTool>>,
    roads: bool,
}

impl EditorApp {
    /// Draws the terrain bar over `scene` while the Terrain panel is open
    /// on a terrain in edit mode (not while a floor plan is edited: that
    /// has its own bar there).
    pub(super) fn terrain_pill(&mut self, ctx: &egui::Context, scene: egui::Rect) {
        let showing = !(self.playing()
            || self.project.is_none()
            || !self.terrain_in_use()
            || self.terrain.target.is_none()
            || self.floor_plan_editing().is_some()
            || self.transit_bar_shows());
        // As the bar comes up, or a terrain tool is picked, the rail and
        // ribbon go to World, the terrain's mode, so they don't say Build
        // while the terrain is shaped (2026-12-29 review). Only then: a
        // mode picked while the bar shows stays.
        let id = egui::Id::new("terrain bar was showing");
        let (was, was_held) = ctx
            .data(|data| data.get_temp::<(bool, Option<TerrainTool>)>(id))
            .unwrap_or_default();
        let held = showing.then_some(self.terrain.tool).flatten();
        ctx.data_mut(|data| data.insert_temp(id, (showing, held)));
        if showing && (!was || (held.is_some() && held != was_held)) {
            self.ribbon_tabs.set_mode(Mode::World);
        }
        if !showing {
            return;
        }
        let shown = self.terrain.tab();
        // Every step says its name: they're the only steps shown (the
        // panel has none), so a bare number would say nothing. On a narrow
        // Scene View, fewer of Land's tools are buttons.
        let wide = scene.width() >= scene_pill::NAMED_STEPS_FROM;
        let in_bar = if wide { LAND_IN_BAR } else { LAND_IN_BAR - 2 };
        let held = self.terrain.tool;
        let studio = &self.terrain;
        let mut asks = Asks::default();
        scene_pill::scene_pill(ctx, scene, "terrain", |ui| {
            for step in StudioTab::ALL {
                if scene_pill::step_chip(
                    ui,
                    step.number(),
                    step.icon(),
                    step.label(),
                    step == shown,
                    false,
                    true,
                )
                .on_hover_text(step.tip())
                .clicked()
                {
                    asks.step = Some(step);
                }
            }
            scene_pill::divider(ui);
            let tools = shown.tools();
            let (bar, more) = if shown == StudioTab::Land {
                tools.split_at(in_bar)
            } else {
                (tools, &[][..])
            };
            for &tool in bar {
                let on = held == Some(tool);
                let blocked = studio.blocked(tool);
                let button = ui
                    .add_enabled(blocked.is_none(), |ui: &mut egui::Ui| {
                        scene_pill::icon_tool(ui, on, tool.icon(), tool.label())
                    })
                    .on_hover_text(about(tool))
                    .on_disabled_hover_text(blocked.unwrap_or_default());
                if button.clicked() {
                    asks.tool = Some((!on).then_some(tool));
                }
            }
            if !more.is_empty() {
                let lit = held.is_some_and(|tool| more.contains(&tool));
                let label = theme::with_icon(icons::DOTS_THREE, tr("More"));
                let text = egui::RichText::new(label);
                let text = if lit { text.strong() } else { text };
                ui.menu_button(text, |ui| {
                    for &tool in more {
                        let blocked = studio.blocked(tool);
                        if ui
                            .add_enabled(
                                blocked.is_none(),
                                egui::Button::new(theme::with_icon(tool.icon(), tool.label()))
                                    .selected(held == Some(tool)),
                            )
                            .on_hover_text(about(tool))
                            .on_disabled_hover_text(blocked.unwrap_or_default())
                            .clicked()
                        {
                            asks.tool = Some(Some(tool));
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text(tr("More tools that shape the land"));
            }
            if shown == StudioTab::Water {
                scene_pill::divider(ui);
                if ui
                    .link(tr("Roads are in Transport"))
                    .on_hover_text(tr("Opens Transport ▸ Roads, where roads are drawn"))
                    .clicked()
                {
                    asks.roads = true;
                }
            }
        });
        if let Some(step) = asks.step {
            self.terrain.switch_tab(step);
        }
        if let Some(tool) = asks.tool {
            self.terrain.pick(tool);
        }
        if asks.roads {
            self.ribbon_tabs
                .set_active(ActiveTab::BuiltIn(BuiltInTab::Roads));
        }
    }
}

/// A tool's name, key and what it does, for its hover.
fn about(tool: TerrainTool) -> String {
    match tool.key() {
        Some(key) => format!("{} ({})\n{}", tool.label(), key.name(), tool.hint()),
        None => format!("{}\n{}", tool.label(), tool.hint()),
    }
}
