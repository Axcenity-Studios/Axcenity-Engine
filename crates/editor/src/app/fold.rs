//! The folded right column (`layout/fold.rs`): a strip of tabs down the
//! right, and the tab clicked slid out over the Scene until it's done
//! with (a click elsewhere, Escape, or its tab again). Selecting never
//! slides one out; only its tab, a menu or a command that shows it does.

use axcenity_locale::tr;
use eframe::egui;

use super::{DockViewer, EditorApp, RenderState, ViewportOutput};
use crate::layout::Pane;
use crate::theme::{self, icons};

/// How wide the strip is, in points.
pub(super) const STRIP_WIDTH: f32 = 40.0;
/// How wide a slid-out panel is, at most.
const SLID_WIDTH: f32 = 360.0;
/// How long sliding takes, in seconds.
const SLIDE_TIME: f32 = 0.14;

impl EditorApp {
    /// The strip down the right while the column is folded: a button per
    /// folded tab, and one to unfold it. Drawn before the dock.
    pub(super) fn folded_strip(&mut self, ui: &mut egui::Ui) {
        if !self.layout.is_folded() {
            self.fold_strip = egui::Rect::NOTHING;
            return;
        }
        let palette = theme::palette(ui.ctx());
        // A tool's options wait in Properties while it's folded.
        self.want_tool_panels(ui.ctx());
        let waiting = self
            .tool_options_now(ui.ctx())
            .is_some_and(|pane| !pane.is_tool_menu());
        let response = egui::Panel::right("folded column")
            .exact_size(STRIP_WIDTH)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(palette.app_bg)
                    .inner_margin(egui::Margin::symmetric(2, 6)),
            )
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let slid = self.layout.slid();
                    for pane in self.layout.folded_panes().to_vec() {
                        let tip = match pane {
                            Pane::Properties if waiting => tr(
                                "Properties: the tool's options are here. Click to slide it out.",
                            ),
                            _ => tr("Click to slide it out over the Scene."),
                        };
                        let button = egui::Button::selectable(
                            slid == Some(pane),
                            egui::RichText::new(pane.icon()).size(theme::size::ICON_LARGE),
                        )
                        .min_size(egui::vec2(STRIP_WIDTH - 6.0, 34.0));
                        let clicked = ui.add(button);
                        if pane == Pane::Properties && waiting {
                            let dot = clicked.rect.right_top() + egui::vec2(-7.0, 7.0);
                            ui.painter().circle_filled(dot, 3.5, palette.accent);
                        }
                        if clicked
                            .on_hover_text(format!("{}\n{tip}", pane.label()))
                            .clicked()
                        {
                            let next = (slid != Some(pane)).then_some(pane);
                            self.layout.slide(next);
                        }
                    }
                    ui.add_space(6.0);
                    if crate::widgets::icon_button(
                        ui,
                        icons::CARET_DOUBLE_LEFT,
                        tr("Unfold the right column: show these panels beside the Scene again"),
                        false,
                    )
                    .clicked()
                    {
                        self.layout.unfold();
                    }
                });
            });
        self.fold_strip = response.response.rect;
    }

    /// The folded tab slid out over the Scene, at the right of `dock`
    /// (where the dock is drawn), sliding in and out.
    pub(super) fn slid_panel(
        &mut self,
        ctx: &egui::Context,
        render_state: Option<&RenderState>,
        viewport: &mut ViewportOutput,
        dock: egui::Rect,
    ) {
        let slid = self.layout.slid();
        if slid.is_some() {
            self.fold_last = slid;
        }
        let shown =
            ctx.animate_bool_with_time(egui::Id::new("slid panel"), slid.is_some(), SLIDE_TIME);
        let Some(pane) = self.fold_last.filter(|_| shown > 0.0 && dock.is_positive()) else {
            return;
        };
        let palette = theme::palette(ctx);
        let width = SLID_WIDTH.min(dock.width() * 0.7);
        let left = dock.right() - width * shown;
        let area = egui::Area::new(egui::Id::new("slid panel area"))
            .order(egui::Order::Middle)
            .fixed_pos(egui::pos2(left, dock.top()))
            .constrain(false)
            .interactable(slid.is_some())
            .show(ctx, |ui| {
                ui.set_clip_rect(dock);
                egui::Frame::new()
                    .fill(palette.panel)
                    .stroke(egui::Stroke::new(1.0, palette.border))
                    .shadow(ctx.global_style().visuals.popup_shadow)
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_width(width - 12.0);
                        ui.set_height(dock.height() - 12.0);
                        let mut close = false;
                        let mut keep = false;
                        ui.horizontal(|ui| {
                            super::tool_panel::heading(ui, pane.icon(), pane.label());
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    close = crate::widgets::icon_button(
                                        ui,
                                        icons::X,
                                        tr("Slide it back (Escape, or a click outside it)"),
                                        false,
                                    )
                                    .clicked();
                                    keep = crate::widgets::icon_button(
                                        ui,
                                        icons::PUSH_PIN,
                                        tr("Keep the right column open: unfold it"),
                                        false,
                                    )
                                    .clicked();
                                },
                            );
                        });
                        ui.separator();
                        let mut viewer = DockViewer {
                            app: self,
                            render_state,
                            viewport,
                            visuals: ctx.global_style().visuals.clone(),
                            ctx: ctx.clone(),
                            floating: None,
                            tab_rects: Vec::new(),
                        };
                        ui.push_id(("slid", pane), |ui| viewer.draw_pane(ui, pane));
                        if close {
                            self.layout.slide(None);
                        }
                        if keep {
                            self.layout.unfold();
                        }
                    });
            });
        if self.layout.slid().is_none() {
            return;
        }
        // Done with: Escape, or a press anywhere but on it, the strip or a
        // menu opened from it.
        let rect = area.response.rect;
        let layer = area.response.layer_id;
        let pressed = ctx.input(|i| {
            i.pointer
                .any_pressed()
                .then(|| i.pointer.interact_pos())
                .flatten()
        });
        let outside = pressed.is_some_and(|at| {
            let on = ctx.layer_id_at(at);
            !rect.contains(at)
                && !self.fold_strip.contains(at)
                && on.is_none_or(|on| {
                    on != layer
                        && !matches!(
                            on.order,
                            egui::Order::Foreground | egui::Order::Tooltip | egui::Order::Debug
                        )
                })
        });
        if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.layout.slide(None);
        }
    }

    /// A button at the right of the right column's top tab bar that folds
    /// it (drawn over the dock once it's drawn, like the collapse chevrons
    /// of `layout/dock_chrome.rs`).
    pub(super) fn fold_button(ui: &mut egui::Ui, dock: &egui_dock::DockState<Pane>) -> bool {
        let column = crate::layout::fold::right_column(dock);
        let Some(first) = column.first() else {
            return false;
        };
        let Some(bar) = dock
            .iter_leaves()
            .find(|(path, leaf)| path.surface.is_main() && leaf.tabs.contains(first))
            .map(|(_, leaf)| leaf.rect)
            .filter(|rect| rect.is_positive())
        else {
            return false;
        };
        let size = crate::layout::TAB_BAR_HEIGHT - 8.0;
        let button = egui::Rect::from_center_size(
            egui::pos2(
                bar.right() - 4.0 - size / 2.0,
                bar.top() + crate::layout::TAB_BAR_HEIGHT / 2.0,
            ),
            egui::vec2(size, size),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(button)
                .id_salt("fold the right column")
                .layout(egui::Layout::centered_and_justified(
                    egui::Direction::LeftToRight,
                )),
            |ui| {
                crate::widgets::icon_button(
                    ui,
                    icons::CARET_DOUBLE_RIGHT,
                    tr("Fold the right column to a strip of tabs, giving the Scene its room"),
                    false,
                )
                .clicked()
            },
        )
        .inner
    }
}
