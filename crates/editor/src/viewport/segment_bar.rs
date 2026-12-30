//! The segment bar (Paul, 2026-12-25: adjust a road's segments without
//! breaking them, with Break segment as an option of its own). While
//! stretches of the Spline being edited are selected (click its curve;
//! Shift or Ctrl adds or takes away, shared rule 7), a small bar by the
//! last one makes them straight or curved, or breaks them out, splitting
//! a road in two there (`app/splines.rs` `straighten_segments`,
//! `break_segments`).

use axcenity_core::{InstanceId, Value, World};
use axcenity_locale::tr;
use eframe::egui;

use super::SplineAction;
use crate::screen::Screen;
use crate::widgets::Tip;

/// How far under the stretch's middle the bar sits, in points.
const BELOW: f32 = 18.0;

/// Shows the bar for the stretches starting at `starts`, and what was
/// clicked on it.
pub(super) fn show(
    ui: &egui::Ui,
    rect: egui::Rect,
    screen: &Screen,
    world: &World,
    starts: &[InstanceId],
) -> Option<SplineAction> {
    let &last = starts.last()?;
    let line = crate::splines::stretch_line(world, last);
    let middle = *line.get(line.len() / 2)?;
    let at = screen.point(middle)?;
    if !rect.contains(at) {
        return None;
    }
    let straight = |id: InstanceId| {
        world
            .get(id)
            .is_some_and(|point| point.property("Straight") == Some(&Value::Bool(true)))
    };
    let all_straight = starts.iter().all(|&id| straight(id));
    let none_straight = !starts.iter().any(|&id| straight(id));
    let mut action = None;
    egui::Area::new(egui::Id::new("spline segment bar"))
        .order(ui.layer_id().order)
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(at + egui::vec2(0.0, BELOW))
        .constrain_to(rect)
        .movable(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(none_straight, tr("Curve"))
                        .tip(tr("Bend smoothly through the points at its ends."))
                        .clicked()
                    {
                        action = Some(SplineAction::Straighten(false));
                    }
                    if ui
                        .selectable_label(all_straight, tr("Straight"))
                        .tip(tr(
                            "Run in a straight line between its points; the curves either side \
                             leave along it.",
                        ))
                        .clicked()
                    {
                        action = Some(SplineAction::Straighten(true));
                    }
                    ui.separator();
                    if ui
                        .button(tr("Break segment"))
                        .tip(tr(
                            "Take this stretch out: the road splits into two there, each keeping \
                             its settings.",
                        ))
                        .clicked()
                    {
                        action = Some(SplineAction::Break);
                    }
                });
            });
        });
    action
}

/// "Join these two tracks", standing at the gap `at` between the selected
/// railway's end and another's (`app/roads.rs` `track_join_for`): what a
/// click on it does.
pub(super) fn join_tracks_button(
    ui: &egui::Ui,
    rect: egui::Rect,
    screen: &Screen,
    at: axcenity_render::glam::Vec3,
) -> Option<SplineAction> {
    let at = screen.point(at)?;
    if !rect.contains(at) {
        return None;
    }
    let mut action = None;
    egui::Area::new(egui::Id::new("join two tracks"))
        .order(ui.layer_id().order)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(at - egui::vec2(0.0, BELOW))
        .constrain_to(rect)
        .movable(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                if ui
                    .button(tr("Join these two tracks"))
                    .tip(tr(
                        "Make the two tracks one: the gap closes, and the stations and trains on both stay on it. One undo step.",
                    ))
                    .clicked()
                {
                    action = Some(SplineAction::JoinTracks);
                }
            });
        });
    // A dot on the gap, so it's plain where the button joins them.
    ui.painter_at(rect).circle_stroke(
        at,
        6.0,
        egui::Stroke::new(2.0, ui.visuals().selection.stroke.color),
    );
    action
}
