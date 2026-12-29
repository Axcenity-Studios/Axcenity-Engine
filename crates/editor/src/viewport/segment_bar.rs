//! The buttons along the Spline being edited (Paul, 2026-12-29: the road's
//! curve and the line he clicked to pick a stretch lay on top of each
//! other, so "the line tool simply clickable buttons along the roadway").
//! The curve only shows the shape now. Each stretch between two points has
//! one small button beside its middle, the same size at any distance. It
//! picks the stretch (Shift or Ctrl adds it to the stretches picked, or
//! takes it away: shared rule 7) and opens what can be done to them: add a
//! point there, Curve or Straight, and Break here (Remove, for a stretch
//! at an end), done by `app/splines.rs` and `app/road_segments.rs`.
//!
//! A button gives way to the points, which win every click near them, and
//! to the Move, Resize and Turn handles: it isn't shown where it would sit
//! on one, nor when its stretch is too short on the screen to hold it.

use axcenity_core::{InstanceId, Value, World};
use axcenity_editor_tools::gizmo;
use axcenity_locale::tr;
use axcenity_render::glam::Vec3;
use eframe::egui;

use super::SplineAction;
use crate::screen::Screen;
use crate::theme::{self, icons};
use crate::widgets::Tip;

/// How far beside its stretch's middle a button sits, in points.
const BESIDE: f32 = 22.0;
/// How wide and tall a button is, in points.
pub(super) const SIZE: f32 = 22.0;
/// The shortest stretch on the screen, in points, that gets a button.
const SHORTEST: f32 = 64.0;
/// How far a button keeps from a point and from a handle, in points, past
/// what grabs them.
const CLEAR: f32 = 6.0;
/// How far from a handle a press still grabs it, in points (as
/// `gizmo`'s own reach).
const HANDLE_REACH: f32 = 8.0;

/// A stretch's button: the point the stretch starts at, where the button
/// goes on the screen, the middle of the stretch in the world (where Add a
/// point puts it), and whether it's at an end of an open Spline.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct StretchButton {
    pub(super) start: InstanceId,
    pub(super) at: egui::Pos2,
    pub(super) middle: Vec3,
    pub(super) end: bool,
}

/// The buttons the stretches of `editing` get in `rect`, keeping clear of
/// its points, of `clear_of` (more places to keep off, such as a raised
/// point's height knob) and of the transform `handles`.
pub(super) fn buttons(
    rect: egui::Rect,
    screen: &Screen,
    world: &World,
    editing: InstanceId,
    clear_of: &[egui::Pos2],
    handles: &[gizmo::Shape],
) -> Vec<StretchButton> {
    let ids = crate::splines::points(world, editing);
    let points: Vec<egui::Pos2> = ids
        .iter()
        .filter_map(|&id| {
            let p = world.get(id)?.property("Position")?.as_vector3()?;
            screen.point(Vec3::new(p.x, p.y, p.z))
        })
        .chain(clear_of.iter().copied())
        .collect();
    let closed =
        world.get(editing).and_then(|s| s.property("Closed")) == Some(&Value::Bool(true));
    let stretches = ids
        .iter()
        .filter(|&&start| crate::splines::stretch_ends(world, start).is_some())
        .count();
    let half = SIZE / 2.0;
    ids.iter()
        .enumerate()
        .filter_map(|(index, &start)| {
            crate::splines::stretch_ends(world, start)?;
            let line = crate::splines::stretch_line(world, start);
            let (middle, at, across) = middle_on_screen(screen, &line)?;
            // Beside the curve, on the side that's up on the screen.
            let side = if across.y > 0.0 { -across } else { across };
            let at = at + side * BESIDE;
            let fits = rect.shrink(half).contains(at)
                && points
                    .iter()
                    .all(|p| p.distance(at) > crate::splines::GRAB_POINTS + half + CLEAR)
                && handles
                    .iter()
                    .all(|shape| shape.distance_to(at) > HANDLE_REACH + half + CLEAR);
            fits.then_some(StretchButton {
                start,
                at,
                middle,
                end: !closed && (index == 0 || index + 1 == stretches),
            })
        })
        .collect()
}

/// The middle of a stretch's `line` (its length halved as seen on the
/// screen): where it is in the world and on the screen, and the way across
/// the curve there on the screen. `None` when it's too short on the screen
/// or off it.
fn middle_on_screen(screen: &Screen, line: &[Vec3]) -> Option<(Vec3, egui::Pos2, egui::Vec2)> {
    let shown: Vec<(Vec3, egui::Pos2)> = line
        .iter()
        .filter_map(|&p| Some((p, screen.point(p)?)))
        .collect();
    let length: f32 = shown.windows(2).map(|w| w[0].1.distance(w[1].1)).sum();
    if shown.len() < 2 || length < SHORTEST {
        return None;
    }
    let mut left = length / 2.0;
    for pair in shown.windows(2) {
        let ((a, sa), (b, sb)) = (pair[0], pair[1]);
        let step = sa.distance(sb);
        if step >= left && step > 0.0 {
            let t = left / step;
            let along = (sb - sa) / step;
            return Some((a.lerp(b, t), sa + (sb - sa) * t, egui::vec2(-along.y, along.x)));
        }
        left -= step;
    }
    None
}

/// Shows the buttons of `editing`'s stretches, those in `picked` lit, and
/// what was clicked on them or their menus.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    ui: &egui::Ui,
    rect: egui::Rect,
    screen: &Screen,
    world: &World,
    editing: InstanceId,
    picked: &[InstanceId],
    clear_of: &[egui::Pos2],
    handles: &[gizmo::Shape],
) -> Option<SplineAction> {
    let straight = |id: InstanceId| {
        world
            .get(id)
            .is_some_and(|point| point.property("Straight") == Some(&Value::Bool(true)))
    };
    let mut action = None;
    for button in buttons(rect, screen, world, editing, clear_of, handles) {
        let lit = picked.contains(&button.start);
        let mut clicked = None;
        egui::Area::new(egui::Id::new(("spline stretch button", button.start)))
            .order(ui.layer_id().order)
            .pivot(egui::Align2::CENTER_CENTER)
            .fixed_pos(button.at)
            .constrain_to(rect)
            .movable(false)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                let response = ui
                    .add(
                        egui::Button::new(icons::DOTS_THREE)
                            .selected(lit)
                            .corner_radius(SIZE / 2.0)
                            .min_size(egui::vec2(SIZE, SIZE)),
                    )
                    .tip(tr(
                        "This stretch: add a point, curve it, straighten it or break it. Shift \
                         or Ctrl picks more than one.",
                    ));
                if response.clicked() {
                    let add = ui.input(|input| input.modifiers.shift || input.modifiers.command);
                    clicked = Some(SplineAction::Segment {
                        start: button.start,
                        add,
                    });
                }
                egui::Popup::menu(&response)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| {
                        let chosen = menu(ui, &button, picked, &straight);
                        if chosen.is_some() {
                            ui.close();
                            clicked = chosen;
                        }
                    });
            });
        action = action.or(clicked);
    }
    action
}

/// The menu of a stretch's button: what it does, for the stretches
/// `picked` (or this one).
fn menu(
    ui: &mut egui::Ui,
    button: &StretchButton,
    picked: &[InstanceId],
    straight: &dyn Fn(InstanceId) -> bool,
) -> Option<SplineAction> {
    let mut chosen = None;
    if ui
        .button(theme::with_icon(icons::PLUS_CIRCLE, tr("Add a point here")))
        .tip(tr("A new point in the middle of this stretch, to drag."))
        .clicked()
    {
        chosen = Some(SplineAction::Add {
            after: button.start,
            at: button.middle,
        });
    }
    ui.separator();
    let all = if picked.is_empty() {
        vec![button.start]
    } else {
        picked.to_vec()
    };
    let all_straight = all.iter().all(|&id| straight(id));
    let none_straight = !all.iter().any(|&id| straight(id));
    if ui
        .selectable_label(
            none_straight,
            theme::with_icon(icons::BEZIER_CURVE, tr("Curve")),
        )
        .tip(tr("Bend smoothly through the points at its ends."))
        .clicked()
    {
        chosen = Some(SplineAction::Straighten(false));
    }
    if ui
        .selectable_label(
            all_straight,
            theme::with_icon(icons::LINE_SEGMENT, tr("Straight")),
        )
        .tip(tr(
            "Run in a straight line between its points; the curves either side leave along it.",
        ))
        .clicked()
    {
        chosen = Some(SplineAction::Straighten(true));
    }
    ui.separator();
    let (icon, label, tip) = if button.end {
        (
            icons::TRASH,
            tr("Remove this stretch"),
            tr("Take this stretch off the end: the road gets shorter there."),
        )
    } else {
        (
            icons::SCISSORS,
            tr("Break here"),
            tr("Take this stretch out: the road splits into two there, each keeping its settings."),
        )
    };
    if ui.button(theme::with_icon(icon, label)).tip(tip).clicked() {
        chosen = Some(SplineAction::Break);
    }
    chosen
}
