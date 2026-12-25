//! The floor plan Select tool's Point / Edge / Face switch, with Model
//! Studio's icons for its Vertex / Edge / Face (Paul asked for "point"). It's a switch in the panel, not number keys:
//! in the Scene view 1 to 5 stay the Select, Move, Resize, Rotate and
//! Transform tools (shared tool rule 12,
//! `/mnt/project-files/tools-ux-plan/shared-rules.md`).
//!
//! - **Point** picks corners and ends: drag one, or click it to see and
//!   change the angles and lengths meeting there
//!   (`viewport/floor_plan/corner_edit.rs`).
//! - **Edge** picks whole walls: drag one, or click it to type its length.
//! - **Face** is the Pull tool on the plan's walls: drag a wall's side or
//!   top (`viewport/pull.rs`, `Target::PlanWall`). Escape (or the
//!   switch) goes back.

use super::*;
use crate::viewport::floor_plan::PickMode;
use axcenity_locale::{tr, tr_ctx};

/// What the switch shows picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlanPick {
    Point,
    Edge,
    Face,
}

impl EditorApp {
    /// What plan Select's clicks pick now.
    pub(super) fn plan_pick(&self) -> PlanPick {
        if self.pull_tool.is_some() {
            return PlanPick::Face;
        }
        match self.viewport.plan.pick {
            PickMode::Point => PlanPick::Point,
            PickMode::Edge => PlanPick::Edge,
        }
    }

    /// Picks with `pick`: Face turns the Pull tool on, the others off.
    pub(super) fn set_plan_pick(&mut self, pick: PlanPick) {
        let face = pick == PlanPick::Face;
        if face != self.pull_tool.is_some() {
            self.toggle_pull_tool();
        }
        let plan = &mut self.viewport.plan;
        plan.stop();
        plan.point = None;
        match pick {
            PlanPick::Point => plan.pick = PickMode::Point,
            PlanPick::Edge => plan.pick = PickMode::Edge,
            PlanPick::Face => {}
        }
    }

    /// The switch, under the Floor Plan panel's Select hint.
    pub(super) fn plan_pick_switch(&mut self, ui: &mut egui::Ui) {
        let mut pick = self.plan_pick();
        let tips = [
            "Corners and ends: drag one, or click it to change the angles and lengths that meet there.",
            "Whole walls: drag one to move it, or click it and then its length to type a new one.",
            "Wall faces: drag a wall's side to move it or its top to change its height.",
        ];
        let (changed, _) = widgets::segmented_tips(
            ui,
            &mut pick,
            &[
                (PlanPick::Point, Some(icons::DOT_OUTLINE), tr("Point")),
                (PlanPick::Edge, Some(icons::LINE_SEGMENT), tr("Edge")),
                (
                    PlanPick::Face,
                    Some(icons::SELECTION),
                    tr_ctx("mesh", "Face"),
                ),
            ],
            &tips,
        );
        if changed {
            self.set_plan_pick(pick);
        }
    }
}
