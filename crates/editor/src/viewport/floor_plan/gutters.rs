//! The Gutter and Downspout tools (Paul 2026-12-24: place gutters by
//! hand): a click with the Gutter tool hangs or takes off the gutter on
//! the eave under it; a click with the Downspout tool adds or takes off
//! a downspout, a drag moves one. The app works out which eave from the
//! ray (`app/plan_gutters.rs`), at the eave's own height, so it works in
//! the 3D view as well as from above.

use axcenity_core::InstanceId;
use eframe::egui;

use super::{CLICK_POINTS, PlanAction, PlanInput, PlanTool};
use crate::screen::Screen;

/// What the mouse does with the Gutter or Downspout tool this frame, and
/// whether the left button is the plan's.
pub(super) fn input(
    input: &mut PlanInput,
    screen: &Screen,
    plan: InstanceId,
    over: Option<egui::Pos2>,
    pressed: bool,
    down: bool,
    clicked: bool,
) -> (Option<PlanAction>, bool) {
    if input.tool == PlanTool::Gutter {
        return match over.filter(|_| clicked) {
            Some(at) => (
                Some(PlanAction::Gutter {
                    plan,
                    ray: screen.ray(at),
                }),
                true,
            ),
            None => (None, over.is_some()),
        };
    }
    if pressed && let Some(at) = over {
        input.spout_press = Some(at);
    }
    if down {
        return (None, input.spout_press.is_some() || over.is_some());
    }
    let (Some(from), Some(to)) = (input.spout_press.take(), over) else {
        return (None, over.is_some());
    };
    let to = if from.distance(to) > CLICK_POINTS {
        to
    } else {
        from
    };
    (
        Some(PlanAction::Downspout {
            plan,
            from: screen.ray(from),
            to: screen.ray(to),
        }),
        true,
    )
}
