//! Folding the Scene View's floating bars away (Paul 2026-12-30: "minimized
//! into a button on the edge and brought back or hidden with a click"). The
//! viewport's top bar, the view cube, the wind dial, the ray tracing bar and
//! each tool pill (terrain, floor plan, transit) have a small fold button;
//! folded, each is a small round button at the Scene View's edge where it
//! was, and a click on that brings it back.
//!
//! Which ones are folded lives in egui's memory (so the viewport and the
//! app's chrome read the same set without passing it about), and the app
//! keeps it between runs under [`STORAGE_KEY`].

use std::collections::BTreeSet;

use eframe::egui;

use crate::theme::{self, icons};

/// The app's storage key for the folded set: their names, one per line.
pub const STORAGE_KEY: &str = "folded scene bars";

/// The viewport's top bar (tools, snap, camera speed, frame rate).
pub const VIEWPORT_BAR: &str = "viewport bar";
/// The view cube at the top right.
pub const VIEW_CUBE: &str = "view cube";
/// The wind dial under the view cube.
pub const WIND_DIAL: &str = "wind dial";
/// The ray tracing bar at the bottom right.
pub const RAY_BADGE: &str = "ray tracing";

/// The name a tool pill folds under: `pill:<its name>`.
pub fn pill(name: &str) -> String {
    format!("pill:{name}")
}

/// Points across a folded bar's round button.
pub const TAB_SIZE: f32 = 26.0;

#[derive(Clone, Debug, Default)]
struct Folded(BTreeSet<String>);

fn id() -> egui::Id {
    egui::Id::new("folded scene bars")
}

/// Whether `name` is folded.
pub fn is_folded(ctx: &egui::Context, name: &str) -> bool {
    ctx.data(|data| {
        data.get_temp::<Folded>(id())
            .is_some_and(|folded| folded.0.contains(name))
    })
}

/// Folds `name` away, or (`folded` false) brings it back.
pub fn set_folded(ctx: &egui::Context, name: &str, folded: bool) {
    ctx.data_mut(|data| {
        let set = &mut data.get_temp_mut_or_default::<Folded>(id()).0;
        if folded {
            set.insert(name.to_owned());
        } else {
            set.remove(name);
        }
    });
}

/// The folded set as the app keeps it: one name per line.
pub fn to_text(ctx: &egui::Context) -> String {
    ctx.data(|data| {
        data.get_temp::<Folded>(id())
            .map(|folded| folded.0.iter().cloned().collect::<Vec<_>>().join("\n"))
            .unwrap_or_default()
    })
}

/// Folds what [`to_text`] wrote, and brings back the rest.
pub fn read_text(ctx: &egui::Context, text: &str) {
    let set = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect();
    ctx.data_mut(|data| data.insert_temp(id(), Folded(set)));
}

/// A small fold button for the end of a bar: a click folds `name` away.
pub fn fold_button(ui: &mut egui::Ui, name: &str, tip: impl Into<egui::WidgetText>) {
    let palette = theme::palette(ui.ctx());
    let button = egui::Button::new(
        egui::RichText::new(icons::MINUS)
            .size(theme::size::ICON_SMALL)
            .color(palette.text_weak),
    )
    .frame(false)
    .min_size(egui::vec2(18.0, 18.0));
    if ui.add(button).on_hover_text(tip).clicked() {
        set_folded(ui.ctx(), name, true);
    }
}

/// A fold button of its own at `at` (by `pivot`), for what has no bar to
/// put one in: the view cube and the wind dial.
pub fn fold_corner(
    ctx: &egui::Context,
    name: &str,
    at: egui::Pos2,
    pivot: egui::Align2,
    scene: egui::Rect,
    order: egui::Order,
    tip: impl Into<egui::WidgetText>,
) {
    egui::Area::new(egui::Id::new(("fold scene bar", name)))
        .order(order)
        .pivot(pivot)
        .fixed_pos(at)
        .constrain_to(scene)
        .interactable(true)
        .show(ctx, |ui| fold_button(ui, name, tip));
}

/// Where a folded bar's button sits.
pub struct Tab<'a> {
    /// The folded bar's name.
    pub name: &'a str,
    /// Its icon.
    pub icon: &'a str,
    /// What hovering says ("Show the …").
    pub tip: &'a str,
    /// The point the button is pinned to, by `pivot`.
    pub at: egui::Pos2,
    pub pivot: egui::Align2,
    /// The Scene View, which it stays inside.
    pub scene: egui::Rect,
    pub order: egui::Order,
}

/// Draws the round button a folded bar becomes; a click brings it back.
/// Returns the button's rect.
pub fn tab(ctx: &egui::Context, tab: Tab<'_>) -> egui::Rect {
    let palette = theme::palette(ctx);
    let response = egui::Area::new(egui::Id::new(("folded scene bar", tab.name)))
        .order(tab.order)
        .pivot(tab.pivot)
        .fixed_pos(tab.at)
        .constrain_to(tab.scene)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, response) =
                ui.allocate_exact_size(egui::Vec2::splat(TAB_SIZE), egui::Sense::click());
            let lit = response.hovered();
            let painter = ui.painter();
            painter.circle(
                rect.center(),
                TAB_SIZE / 2.0,
                if lit {
                    palette.elevated
                } else {
                    palette.elevated.gamma_multiply(0.86)
                },
                egui::Stroke::new(1.0_f32, palette.border),
            );
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                tab.icon,
                egui::FontId::proportional(theme::size::ICON_MEDIUM),
                if lit { palette.text } else { palette.text_weak },
            );
            response.on_hover_text(tab.tip)
        });
    if response.inner.clicked() {
        set_folded(ctx, tab.name, false);
    }
    response.response.rect
}

/// Where a tool pill (or its folded button) was drawn, with the pass it was
/// drawn in, for what else sits along the Scene View's bottom.
#[derive(Clone, Copy)]
struct Drawn(egui::Rect, u64);

fn drawn_id() -> egui::Id {
    egui::Id::new("scene pill drawn")
}

pub fn note_pill(ctx: &egui::Context, rect: egui::Rect) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| data.insert_temp(drawn_id(), Drawn(rect, pass)));
}

/// Where a pill (or a folded pill's button) is along the Scene View's
/// bottom, if one was drawn in this pass or the last: the ray tracing bar
/// stays above it.
pub fn pill_rect(ctx: &egui::Context) -> Option<egui::Rect> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|data| data.get_temp::<Drawn>(drawn_id()))
        .filter(|drawn| drawn.1 + 1 >= pass)
        .map(|drawn| drawn.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folded_set_survives_a_restart_as_text() {
        let ctx = egui::Context::default();
        assert!(!is_folded(&ctx, VIEW_CUBE));
        set_folded(&ctx, VIEW_CUBE, true);
        set_folded(&ctx, &pill("terrain"), true);
        set_folded(&ctx, WIND_DIAL, true);
        set_folded(&ctx, WIND_DIAL, false);
        let text = to_text(&ctx);
        let again = egui::Context::default();
        read_text(&again, &text);
        assert!(is_folded(&again, VIEW_CUBE));
        assert!(is_folded(&again, "pill:terrain"));
        assert!(!is_folded(&again, WIND_DIAL));
        assert!(!is_folded(&again, RAY_BADGE));
    }
}
