//! Shaped tops in the Scene view (world building): a selected arched
//! opening's arch handle, on its spring line (where the curve starts) in
//! the middle of the hole. Dragging it up or down moves the spring line
//! while the crown stays: up makes the arch flatter, down taller.

use super::*;
use axcenity_procedural::floor_plan::{Hole, Wall};

/// The arch handle of `opening` (with its `hole` in `wall`), in the world:
/// none unless it's an arch.
pub(super) fn arch_handle(plan: &Plan, wall: &Wall, hole: &Hole) -> Option<(Edge, Vec3)> {
    if !hole.shape.is_arch() || !hole.is_shaped() {
        return None;
    }
    let middle = wall.start + wall.direction() * (hole.from + hole.to) / 2.0;
    Some((Edge::Arch, plan.to_world(middle, hole.spring())))
}

/// `opening`'s arch with its spring line dragged to `y` up its wall (the
/// crown staying put): its new TopRise, no less than a little arch and no
/// more than its hole is tall.
pub(super) fn arch_dragged(opening: InstanceId, hole: &Hole, y: f32) -> PlanAction {
    let rise = (hole.top - y).clamp(SMALLEST_OPENING / 2.0, hole.top - hole.sill);
    PlanAction::SetOpeningRise { opening, rise }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_procedural::floor_plan::OpeningTop;

    fn hole(shape: OpeningTop, rise: f32) -> Hole {
        Hole {
            from: 2.0,
            to: 6.0,
            sill: 3.0,
            top: 9.0,
            trim: 0.0,
            shape,
            rise,
        }
    }

    #[test]
    fn dragging_the_spring_line_up_flattens_the_arch_and_down_raises_it() {
        let id = InstanceId::from_bits(1);
        let PlanAction::SetOpeningRise { rise, .. } =
            arch_dragged(id, &hole(OpeningTop::Round, 2.0), 8.0)
        else {
            unreachable!()
        };
        assert!((rise - 1.0).abs() < 1e-5);
        // Not below the sill, nor flat.
        let PlanAction::SetOpeningRise { rise, .. } =
            arch_dragged(id, &hole(OpeningTop::Round, 2.0), -5.0)
        else {
            unreachable!()
        };
        assert!((rise - 6.0).abs() < 1e-5);
        let PlanAction::SetOpeningRise { rise, .. } =
            arch_dragged(id, &hole(OpeningTop::Round, 2.0), 20.0)
        else {
            unreachable!()
        };
        assert!((rise - SMALLEST_OPENING / 2.0).abs() < 1e-5);
    }
}
