//! The one kind of panel every tool menu over the Scene view is (Paul
//! 2026-12-25: "make it to where all menus are alike there aren't any
//! special menus"; `docs/editor/shell.md`, Tool menus). The building tools'
//! settings, the Sketch, Floor Plan, Physics Drop and Section menus
//! all have the same header: their name (drag it to move the menu), a Dock
//! button that makes the menu a tab beside Properties, and × to close it.
//! The right edge resizes it. Dropping it on a panel while dragging docks
//! it there. Where it was put, how wide it is and whether it's closed are
//! kept with the layout ([`crate::layout::MenuPlace`]), so it opens there again, also after
//! a restart. Closed, it comes back when its tool starts again, or from
//! View > Panels > Tool Menus. Docked, its tab shows the same rows; closing
//! the tab puts it back over the Scene view.
//!
//! While Properties shows, the menu isn't over the Scene view at all: its
//! rows are at the top of Properties, with the selection's own properties
//! under them, and go when the tool is put down (coordinator 2026-12-29:
//! one rule for every mode, tools in the bar at the bottom, their options
//! in Properties; [`EditorApp::tool_options_section`]). A menu docked as
//! its own tab stays there, and with Properties hidden it floats as
//! before. A tool with a panel of its own (Roads, Transit, Terrain) moves
//! to the same place by being added to [`TOOL_OPTIONS`] and noting in
//! `tool_menus_wanted` each frame it's in use, with its tab left closed.
//!
//! A new menu over the Scene view goes through [`EditorApp::tool_menu`];
//! `tool_panel_tests.rs` fails on an `egui::Area` or `egui::Window` that
//! doesn't.

use eframe::egui;

use axcenity_locale::tr;

use super::*;
use crate::widgets::Tip;

/// The tools whose options can show at the top of Properties: every tool
/// menu, the Draw Road tool's Roads panel, the Transit panel while a
/// line is edited, and the Terrain Studio.
/// Egui memory: whether the selected Terrain's own rows are shown under
/// the Terrain Studio ([`EditorApp::terrain_properties_folded`]).
const TERRAIN_PROPERTIES_OPEN: &str = "terrain own properties open";

pub(super) const TOOL_OPTIONS: &[Pane] = &[
    Pane::ToolOptions,
    Pane::Sketch,
    Pane::FloorPlan,
    Pane::PhysicsDrop,
    Pane::Section,
    Pane::LaneLines,
    Pane::Roads,
    Pane::Lines,
    Pane::Terrain,
];

/// The narrowest a menu can be made, in points.
pub(super) const MIN_WIDTH: f32 = 220.0;

/// Where a menu first opens over the Scene view, before it's moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Start {
    /// Its top-left corner at the Scene view's, below the viewport bar.
    TopLeft,
    /// Centred at the top.
    TopCenter,
    /// Its bottom-left corner at the Scene view's.
    BottomLeft,
    /// Centred at the bottom.
    BottomCenter,
}

/// One tool menu: which tab it docks as, and how it first opens.
pub(super) struct ToolMenu {
    pub pane: Pane,
    /// How wide it opens, in points (it can be resized).
    pub width: f32,
    pub start: Start,
}

/// What the header's buttons asked for.
#[derive(Default)]
struct HeaderAsk {
    dock: bool,
    close: bool,
}

impl EditorApp {
    /// Draws `menu` over the Scene view `scene` (below the viewport bar)
    /// with the shared header, its `heading` at the left of the header
    /// (the menu's name, or a picture and name), and `body` under it,
    /// unless it's docked as its tab or closed. Call it every frame the
    /// menu's tool is in use. Returns what `body` returned, if it was drawn.
    pub(super) fn tool_menu<R>(
        &mut self,
        ctx: &egui::Context,
        scene: egui::Rect,
        menu: ToolMenu,
        heading: impl FnOnce(&mut Self, &mut egui::Ui),
        body: impl FnOnce(&mut Self, &mut egui::Ui) -> R,
    ) -> Option<R> {
        let pane = menu.pane;
        // A tool started again (its menu wasn't wanted last frame): a
        // closed menu comes back where it was.
        let pass = ctx.cumulative_pass_nr();
        let last = self.tool_menus_wanted.insert(pane, pass);
        if last.is_none_or(|last| last + 1 < pass) {
            self.layout.menu_place_mut(pane).closed = false;
        }
        if self.layout.is_open(pane)
            || self.layout.menu_place(pane).closed
            || self.options_in_properties(ctx, pane)
        {
            return None;
        }
        let area = super::viewport_bar::below_bar(scene, self.viewport_bar);
        let place = self.layout.menu_place(pane);
        let max_width = (area.width() - 16.0).max(MIN_WIDTH);
        let width = place
            .width
            .unwrap_or(menu.width)
            .clamp(MIN_WIDTH, max_width);
        let id = menu_id(pane);
        // Its size last frame, to keep it on the Scene view and to place
        // it by its bottom or middle.
        let size = ctx
            .data(|d| d.get_temp::<egui::Vec2>(id.with("size")))
            .unwrap_or(egui::vec2(width + 16.0, 120.0));
        let margin = 10.0;
        let wanted = match place.offset {
            Some([x, y]) => area.min + egui::vec2(x, y),
            None => match menu.start {
                Start::TopLeft => area.min + egui::vec2(margin, margin),
                Start::TopCenter => egui::pos2(area.center().x - size.x / 2.0, area.min.y + margin),
                Start::BottomLeft => egui::pos2(area.min.x + margin, area.max.y - margin - size.y),
                Start::BottomCenter => {
                    egui::pos2(area.center().x - size.x / 2.0, area.max.y - margin - size.y)
                }
            },
        };
        let pos = keep_on(area, wanted, size);
        let mut ask = HeaderAsk::default();
        let mut moved = egui::Vec2::ZERO;
        let mut dropped_at = None;
        let mut resized = 0.0;
        let shown = egui::Area::new(id)
            .fixed_pos(pos)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let frame = egui::Frame::popup(ui.style())
                    .corner_radius(0)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        let header = self.tool_menu_header(ui, id, width, heading, &mut ask);
                        if header.drag_started() {
                            // Docked by dropping it on a panel, it comes
                            // back where it was before the drag.
                            let from = self.layout.menu_place(pane).offset;
                            ui.ctx()
                                .data_mut(|d| d.insert_temp(id.with("drag from"), from));
                        }
                        if header.dragged() {
                            moved += header.drag_delta();
                        }
                        if header.drag_stopped() {
                            dropped_at = ui.ctx().pointer_interact_pos();
                        }
                        ui.separator();
                        body(self, ui)
                    });
                // The right edge resizes it.
                let edge = frame.response.rect;
                let grip = egui::Rect::from_min_max(
                    egui::pos2(edge.max.x - 4.0, edge.min.y + 24.0),
                    egui::pos2(edge.max.x + 3.0, edge.max.y),
                );
                let grip = ui
                    .interact(grip, id.with("resize"), egui::Sense::drag())
                    .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                if grip.dragged() {
                    resized += grip.drag_delta().x;
                }
                frame.inner
            });
        ctx.data_mut(|d| d.insert_temp(id.with("size"), shown.response.rect.size()));
        if moved != egui::Vec2::ZERO {
            let to = pos + moved - area.min;
            self.layout.menu_place_mut(pane).offset = Some([to.x, to.y]);
        }
        // Dragged over a panel: it docks there when let go.
        if let Some(at) = ctx.input(|i| i.pointer.hover_pos())
            && ctx.is_being_dragged(id.with("header"))
            && let Some(rect) = self.layout.panel_rect_at(at)
        {
            let paint = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                id.with("dock target"),
            ));
            let accent = theme::palette(ctx).accent;
            paint.rect_filled(rect, 0.0, accent.gamma_multiply(0.18));
            paint.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(2.0, accent),
                egui::StrokeKind::Inside,
            );
            paint.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                tr("Let go to dock it here"),
                egui::FontId::proportional(theme::type_scale::HEADING),
                theme::palette(ctx).text_strong,
            );
        }
        if let Some(at) = dropped_at
            && self.layout.dock_at(pane, at)
        {
            let from = ctx.data(|d| d.get_temp::<Option<[f32; 2]>>(id.with("drag from")));
            self.layout.menu_place_mut(pane).offset = from.flatten();
        }
        if resized != 0.0 {
            let width = (width + resized).clamp(MIN_WIDTH, max_width);
            self.layout.menu_place_mut(pane).width = Some(width);
        }
        if ask.dock {
            self.layout.open(pane);
        }
        if ask.close {
            self.layout.menu_place_mut(pane).closed = true;
            self.output.info(
                "Closed the tool menu. It comes back when its tool starts again, or from View > Panels > Tool Menus.",
            );
        }
        Some(shown.inner)
    }

    /// The shared header: `heading`, the rest of the row to drag the menu
    /// by, then Dock and ×. Returns the drag handle's response.
    fn tool_menu_header(
        &mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        width: f32,
        heading: impl FnOnce(&mut Self, &mut egui::Ui),
        ask: &mut HeaderAsk,
    ) -> egui::Response {
        // Its height last frame: the handle goes under the whole row, so
        // the name and the empty space both move the menu, while the
        // buttons drawn over it keep their clicks.
        let height = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(id.with("header height")))
            .unwrap_or(22.0);
        let row = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, height));
        let handle = ui
            .interact(row, id.with("header"), egui::Sense::drag())
            .on_hover_cursor(egui::CursorIcon::Grab);
        let mut row_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(row)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        // The name moves the menu: it isn't text to select.
        row_ui.style_mut().interaction.selectable_labels = false;
        heading(self, &mut row_ui);
        row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(egui::Button::new(icons::X).frame_when_inactive(false))
                .tip(tr("Close this menu. It comes back when its tool starts again, or from View > Panels > Tool Menus."))
                .clicked()
            {
                ask.close = true;
            }
            if ui
                .add(egui::Button::new(icons::SIDEBAR_SIMPLE).frame_when_inactive(false))
                .tip(tr("Dock this menu as a tab beside Properties. Close the tab to put it back over the Scene view. You can also drag the menu by its name onto any panel."))
                .clicked()
            {
                ask.dock = true;
            }
        });
        let used = row_ui.min_rect().union(row);
        ui.ctx()
            .data_mut(|d| d.insert_temp(id.with("header height"), used.height().max(18.0)));
        ui.allocate_rect(used, egui::Sense::hover());
        handle
    }

    /// Whether `pane`'s rows go at the top of Properties: Properties was
    /// drawn this frame or the one before, and `pane` isn't a tab of its
    /// own (where someone docked it, it stays).
    pub(super) fn options_in_properties(&self, ctx: &egui::Context, pane: Pane) -> bool {
        self.properties_drawn + 1 >= ctx.cumulative_pass_nr()
            && self.properties_drawn > 0
            && !self.layout.is_open(pane)
            && TOOL_OPTIONS.contains(&pane)
    }

    /// The tool whose options Properties shows now: the one wanted last,
    /// this frame or the one before.
    pub(super) fn tool_options_now(&self, ctx: &egui::Context) -> Option<Pane> {
        let pass = ctx.cumulative_pass_nr();
        TOOL_OPTIONS
            .iter()
            .copied()
            .filter_map(|pane| Some((pane, *self.tool_menus_wanted.get(&pane)?)))
            .filter(|&(pane, at)| at + 1 >= pass && !self.layout.is_open(pane))
            .max_by_key(|&(_, at)| at)
            .map(|(pane, _)| pane)
    }

    /// The top of Properties while a tool is in use: its options in a
    /// framed section (at most most of the panel's height, scrolling), the
    /// selection's properties under it. Returns whether it drew one. Called
    /// by Properties, which notes it was drawn.
    pub(super) fn tool_options_section(&mut self, ui: &mut egui::Ui) -> bool {
        let ctx = ui.ctx().clone();
        self.properties_drawn = ctx.cumulative_pass_nr();
        // The tools with a panel of their own, while they're on.
        self.want_tool_panels(&ctx);
        let shown = self.tool_options_now(&ctx);
        self.transit.in_properties = shown == Some(Pane::Lines);
        let Some(pane) = shown else {
            return false;
        };
        let palette = theme::palette(&ctx);
        // The Terrain Studio is a whole step's options (pictures, sliders,
        // its buttons): most of the column, the selection's rows under it.
        // Selected plants keep room for their own rows under it.
        let share = match pane {
            Pane::Terrain if !self.plants.picked.is_empty() => 0.45,
            // The terrain's own rows folded to their header under it.
            Pane::Terrain if self.terrain_properties_folded(&ctx) => 0.9,
            Pane::Terrain
                if self.terrain.tool == Some(crate::terrain_studio::TerrainTool::Generate) =>
            {
                0.92
            }
            _ => 0.6,
        };
        let most = (ui.available_height() * share).max(160.0);
        egui::Frame::new()
            .fill(palette.elevated)
            .stroke(egui::Stroke::new(1.0, palette.accent.gamma_multiply(0.5)))
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical(|ui| {
                    ui.set_max_height(most);
                    ui.push_id(("tool options in properties", pane), |ui| {
                        self.tool_options_body(ui, pane);
                    });
                });
            });
        ui.add_space(theme::space::S);
        true
    }

    /// Whether the Terrain Studio is in Properties with its own terrain
    /// selected, whose rows then sit folded to a header line under it
    /// ([`terrain_properties_line`](Self::terrain_properties_line)).
    pub(super) fn terrain_properties_foldable(&self, ctx: &egui::Context) -> bool {
        // Nothing selected too: the scene's own settings, which in a new
        // project hid the empty studio's Create terrain below them (the
        // 2026-12-29 beginner's pass).
        self.tool_options_now(ctx) == Some(Pane::Terrain)
            && self.selection.len() <= 1
            && self.selected.is_none_or(|id| {
                self.world
                    .get(id)
                    .is_some_and(|instance| instance.class() == axcenity_core::ClassName::Terrain)
            })
    }

    /// Whether the selected Terrain's own rows are folded under the
    /// Terrain Studio, so the studio has the column's height (2026-12-29
    /// review: Water already there was cut off).
    pub(super) fn terrain_properties_folded(&self, ctx: &egui::Context) -> bool {
        self.terrain_properties_foldable(ctx)
            && !ctx
                .data(|data| data.get_temp::<bool>(egui::Id::new(TERRAIN_PROPERTIES_OPEN)))
                .unwrap_or(false)
    }

    /// The header line the folded Terrain's rows sit under: a click opens
    /// them (or folds them again). True while they're open.
    pub(super) fn terrain_properties_line(&mut self, ui: &mut egui::Ui) -> bool {
        let id = egui::Id::new(TERRAIN_PROPERTIES_OPEN);
        let open = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(id))
            .unwrap_or(false);
        let name = self
            .selected
            .and_then(|id| self.world.get(id))
            .map(|instance| instance.name().to_owned());
        let palette = theme::palette(ui.ctx());
        let chevron = if open {
            icons::CARET_DOWN
        } else {
            icons::CARET_RIGHT
        };
        let response = ui
            .add(
                egui::Button::new(
                    egui::RichText::new(format!(
                        "{chevron}  {}",
                        match &name {
                            Some(name) => axcenity_locale::tr_args(
                                "{name}'s own properties",
                                &[("name", name)]
                            ),
                            None => axcenity_locale::tr("The scene's settings").to_owned(),
                        }
                    ))
                    .color(palette.text_secondary),
                )
                .frame(false),
            )
            .on_hover_text(axcenity_locale::tr(
                "Folded while Terrain Studio is open, so it has the room. Click to show them.",
            ));
        if response.clicked() {
            ui.ctx().data_mut(|data| data.insert_temp(id, !open));
        }
        open
    }

    /// Notes the tools with a panel of their own (not a tool menu) that
    /// are on, so Properties shows their options; also from the folded
    /// column's strip (`app/fold.rs`), which marks Properties then.
    pub(super) fn want_tool_panels(&mut self, ctx: &egui::Context) {
        let pass = ctx.cumulative_pass_nr();
        // A line's track is drawn with the road tool: the Transit panel
        // stays, as its step 1 says when the track is done.
        if self.road_tool.is_some() && !self.transit.drawing_track {
            self.tool_menus_wanted.insert(Pane::Roads, pass);
        }
        if self.transit_in_use() {
            self.tool_menus_wanted.insert(Pane::Lines, pass);
        }
    }

    /// `pane`'s rows, as its own tab draws them.
    fn tool_options_body(&mut self, ui: &mut egui::Ui, pane: Pane) {
        match pane {
            Pane::ToolOptions => self.tool_options_pane(ui),
            Pane::Sketch => self.sketch_pane(ui),
            Pane::FloorPlan => self.floor_plan_pane(ui),
            Pane::PhysicsDrop => self.physics_drop_pane(ui),
            Pane::Section => self.section_pane(ui),
            Pane::LaneLines => self.lane_lines_pane(ui),
            Pane::Roads => self.road_pane(ui),
            Pane::Lines => self.lines_pane(ui),
            Pane::Terrain => self.terrain_pane(ui),
            _ => {}
        }
    }

    /// The tab of a docked tool menu with nothing to show: what opens it.
    pub(super) fn tool_menu_waiting(ui: &mut egui::Ui, what: &str) {
        ui.add_space(8.0);
        ui.weak(what);
    }
}

/// The plain heading most menus have: an icon and the menu's name.
pub(super) fn heading(ui: &mut egui::Ui, icon: &str, title: &str) {
    ui.label(
        egui::RichText::new(theme::with_icon(icon, title))
            .strong()
            .color(theme::palette(ui.ctx()).text_strong),
    );
}

/// `wanted` moved so a menu `size` big stays inside `area` (its top left
/// corner first, when it's bigger than the area).
pub(super) fn keep_on(area: egui::Rect, wanted: egui::Pos2, size: egui::Vec2) -> egui::Pos2 {
    let max = (area.max - size).max(area.min);
    egui::pos2(
        wanted.x.clamp(area.min.x, max.x),
        wanted.y.clamp(area.min.y, max.y),
    )
}

/// The Area a tool menu is drawn in over the Scene view.
pub(super) fn menu_id(pane: Pane) -> egui::Id {
    egui::Id::new(("tool menu", pane))
}
