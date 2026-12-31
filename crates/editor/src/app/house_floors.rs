//! A house's floors, as someone building one thinks of them (coordinator
//! 2026-12-31, from the beginner house walk): the ground floor is the
//! outermost FloorPlan, and each level above is a FloorPlan inside the one
//! under it. The Floor Plan panel and pill name the floor being edited and
//! switch between them; Add Roof goes on the top floor whatever is
//! selected; porches and fences go on the ground floor; and a house's
//! first stairs start on the ground floor.

use axcenity_core::{ClassName, InstanceId};
use axcenity_locale::{tr, tr_args};

use super::*;
use crate::viewport::floor_plan::PlanTool;

impl EditorApp {
    /// The ground floor of the house `plan` is in: its outermost FloorPlan.
    pub(in crate::app) fn ground_floor_of(&self, plan: InstanceId) -> InstanceId {
        std::iter::successors(Some(plan), |&id| self.world.get(id)?.parent())
            .filter(|&id| self.is_floor_plan(id))
            .last()
            .unwrap_or(plan)
    }

    /// The floors of the house `plan` is in, from the ground floor up:
    /// each one the first FloorPlan inside the one before.
    pub(in crate::app) fn floors_of(&self, plan: InstanceId) -> Vec<InstanceId> {
        std::iter::successors(Some(self.ground_floor_of(plan)), |&floor| {
            self.world
                .get(floor)?
                .children()
                .iter()
                .copied()
                .find(|&id| self.is_floor_plan(id))
        })
        .collect()
    }

    /// The top floor of the house `plan` is in.
    pub(in crate::app) fn top_floor_of(&self, plan: InstanceId) -> InstanceId {
        self.floors_of(plan).last().copied().unwrap_or(plan)
    }

    fn is_floor_plan(&self, id: InstanceId) -> bool {
        self.world
            .get(id)
            .is_some_and(|i| i.class() == ClassName::FloorPlan)
    }

    /// Whether any floor of the house `plan` is in has stairs.
    fn house_has_stairs(&self, plan: InstanceId) -> bool {
        self.floors_of(plan).iter().any(|&floor| {
            self.world.get(floor).is_some_and(|i| {
                i.children().iter().any(|&c| {
                    self.world
                        .get(c)
                        .is_some_and(|c| c.class() == ClassName::PlanStair)
                })
            })
        })
    }

    /// The floor `tool` draws on while `plan` is edited, when that's
    /// another one: porches and fences stand on the ground, and the first
    /// stairs of a house with a floor above climb from the ground floor.
    pub(in crate::app) fn floor_for_tool(
        &self,
        plan: InstanceId,
        tool: PlanTool,
    ) -> Option<InstanceId> {
        let floors = self.floors_of(plan);
        let ground = *floors.first()?;
        let wanted = match tool {
            PlanTool::Porch | PlanTool::Fence => ground,
            PlanTool::Stairs if floors.len() > 1 && !self.house_has_stairs(plan) => ground,
            _ => return None,
        };
        (wanted != plan).then_some(wanted)
    }

    /// Edits `floor` instead: selects it, so the panel, the pill and the
    /// drawing tools work on it.
    pub(in crate::app) fn go_to_floor(&mut self, floor: InstanceId) {
        if self.floor_plan_editing() == Some(floor) {
            return;
        }
        let tool = self.viewport.plan.tool;
        self.select_from_viewport(Some(floor));
        self.viewport.plan.tool = tool;
    }

    /// Before `tool` is picked: goes to the floor it draws on, saying so.
    pub(in crate::app) fn go_to_floor_for(&mut self, tool: PlanTool) {
        let Some(plan) = self.floor_plan_editing() else {
            return;
        };
        let Some(floor) = self.floor_for_tool(plan, tool) else {
            return;
        };
        let name = self.floor_name(floor);
        let why = match tool {
            PlanTool::Stairs => tr("The first stairs start on the ground floor"),
            PlanTool::Porch => tr("Porches go on the ground floor"),
            _ => tr("Fences go on the ground floor"),
        };
        self.go_to_floor(floor);
        self.output.info(tr_args(
            "{why}. Editing: {floor}.",
            &[("why", &why), ("floor", &name)],
        ));
    }

    /// The floors of the house `plan` is in with their names, for the
    /// panel's and the pill's floor switch.
    pub(in crate::app) fn floor_switch(&self, plan: InstanceId) -> Vec<(InstanceId, String)> {
        let floors = self.floors_of(plan);
        let count = floors.len();
        floors
            .into_iter()
            .enumerate()
            .map(|(index, floor)| (floor, floor_name(index, count)))
            .collect()
    }

    /// What a floor is called in the panel's switch: "Ground floor", then
    /// "Upper floor" for a house of two floors, else "Floor 2", "Floor 3".
    pub(in crate::app) fn floor_name(&self, floor: InstanceId) -> String {
        let floors = self.floors_of(floor);
        let index = floors.iter().position(|&f| f == floor).unwrap_or(0);
        floor_name(index, floors.len())
    }
}

/// The name of the floor `index` (0 the ground floor) of a house of
/// `count` floors.
pub(in crate::app) fn floor_name(index: usize, count: usize) -> String {
    match (index, count) {
        (0, _) => tr("Ground floor").to_owned(),
        (1, 2) => tr("Upper floor").to_owned(),
        (n, _) => tr_args("Floor {n}", &[("n", &(n + 1))]),
    }
}
