//! A PlanStair's steps as the floor plan builds them: how many, how tall
//! each one is and how deep its tread, shown read-only under its settings.
//! Its own settings only give the most a step may be (StepHeight) and how
//! high it climbs, so this says what they make.

use axcenity_core::{ClassName, InstanceId, World};
use axcenity_procedural::floor_plan::{Plan, StairShape};

/// What a PlanStair's settings make.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steps {
    /// Risers: the steps you climb, the last one onto the floor or landing
    /// at its top.
    pub count: u32,
    /// Units each one rises.
    pub height: f32,
    /// Units deep each tread is, front to back. Only for straight stairs:
    /// an L's or U's flights and a spiral's wedges vary.
    pub tread: Option<f32>,
}

/// The steps of the PlanStair `id`, read from its floor plan, or `None` if
/// it isn't a PlanStair in one (or it's too short to have steps).
pub fn of(world: &World, id: InstanceId) -> Option<Steps> {
    let stair = world.get(id)?;
    if stair.class() != ClassName::PlanStair {
        return None;
    }
    let plan = Plan::of(world, stair.parent()?)?;
    let stair = plan.stairs.iter().find(|stair| stair.id == id)?;
    if stair.shape == StairShape::Straight {
        // Joined into a run of flights, as the plan builds it.
        let flight = &stair.flight;
        if flight.risers == 0 {
            return None;
        }
        let run = stair.start.distance(stair.end) - flight.trim.0 - flight.trim.1;
        let tread = (flight.risers >= 2).then(|| run.max(0.0) / (flight.risers - 1) as f32);
        return Some(Steps {
            count: flight.risers,
            height: flight.riser,
            tread,
        });
    }
    let count = stair.risers();
    Some(Steps {
        count,
        height: stair.rise / count as f32,
        tread: None,
    })
}

/// A number as Properties shows it, without trailing zeros.
pub fn number(value: f32) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{Value, Vector2};

    fn plan_with_stair(end: Vector2) -> (World, InstanceId) {
        let mut world = World::new();
        let plan = world.create(ClassName::FloorPlan).unwrap();
        let workspace = world.workspace();
        world.set_parent(plan, Some(workspace)).unwrap();
        let stair = world.create(ClassName::PlanStair).unwrap();
        world.set_parent(stair, Some(plan)).unwrap();
        world
            .set_property(stair, "End", Value::Vector2(end))
            .unwrap();
        (world, stair)
    }

    /// A straight flight up to the floor above (the plan's 10-unit walls
    /// and 1-unit floor, 11 units) in steps of at most 0.75: 15 risers of
    /// 11/15 each, its 14 treads sharing its 12-unit run.
    #[test]
    fn a_straight_flight_says_how_many_steps_and_how_deep_each_tread_is() {
        let (world, stair) = plan_with_stair(Vector2::new(0.0, 12.0));
        let steps = of(&world, stair).expect("a straight flight has steps");
        assert_eq!(steps.count, 15);
        assert!((steps.height - 11.0 / 15.0).abs() < 1e-4, "{steps:?}");
        let tread = steps.tread.expect("straight stairs have one tread depth");
        assert!((tread - 12.0 / 14.0).abs() < 1e-3, "{steps:?}");
    }

    #[test]
    fn a_spiral_has_a_count_but_no_single_tread_depth() {
        let (mut world, stair) = plan_with_stair(Vector2::new(0.0, 4.0));
        world
            .set_property(
                stair,
                "Shape",
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "PlanStairShape".to_owned(),
                    item: "Spiral".to_owned(),
                }),
            )
            .unwrap();
        let steps = of(&world, stair).expect("a spiral has steps");
        assert_eq!(steps.count, 15);
        assert_eq!(steps.tread, None);
    }

    #[test]
    fn something_that_isnt_a_plan_stair_has_none() {
        let mut world = World::new();
        let part = world.create(ClassName::Part).unwrap();
        assert_eq!(of(&world, part), None);
    }
}
