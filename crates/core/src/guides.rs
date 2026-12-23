//! Guides: the lines and points the editor's Guide tools leave to draw
//! and place against (`docs/editor/sketches.md`, Guides). Each is a
//! `Guide` Instance in the Workspace, saved with the world but never shown
//! in a game. This reads them for whatever snaps to them: the sketch
//! drawing tools, and the Measure tool.

use crate::{ClassName, InstanceId, Value, Vector3, World};

/// What one Guide is, in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GuideShape {
    /// An endless line through `point`, along `direction` (one unit long).
    Line { point: Vector3, direction: Vector3 },
    /// A guide point.
    Point(Vector3),
}

fn vector(world: &World, id: InstanceId, name: &str) -> Option<Vector3> {
    match world.get(id)?.property(name) {
        Some(Value::Vector3(v)) => Some(*v),
        _ => None,
    }
}

/// The guide `id` is, if it's a Guide.
pub fn guide_shape(world: &World, id: InstanceId) -> Option<GuideShape> {
    if world.get(id)?.class() != ClassName::Guide {
        return None;
    }
    let point = vector(world, id, "Point")?;
    let direction = vector(world, id, "Direction").unwrap_or(Vector3::new(0.0, 0.0, 0.0));
    let length =
        (direction.x * direction.x + direction.y * direction.y + direction.z * direction.z).sqrt();
    Some(if length < 1e-6 {
        GuideShape::Point(point)
    } else {
        GuideShape::Line {
            point,
            direction: Vector3::new(
                direction.x / length,
                direction.y / length,
                direction.z / length,
            ),
        }
    })
}

/// Every guide in the Workspace, with its Instance.
pub fn guides(world: &World) -> Vec<(InstanceId, GuideShape)> {
    world
        .all_below(world.workspace(), |class| class == ClassName::Guide)
        .into_iter()
        .filter_map(|id| Some((id, guide_shape(world, id)?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guide_is_a_line_or_with_no_direction_a_point() {
        let mut world = World::new();
        let workspace = world.workspace();
        let line = world.create(ClassName::Guide).unwrap();
        world
            .set_property(
                line,
                "Direction",
                Value::Vector3(Vector3::new(0.0, 0.0, 3.0)),
            )
            .unwrap();
        world.set_parent(line, Some(workspace)).unwrap();
        let point = world.create(ClassName::Guide).unwrap();
        world
            .set_property(point, "Point", Value::Vector3(Vector3::new(1.0, 2.0, 3.0)))
            .unwrap();
        world
            .set_property(
                point,
                "Direction",
                Value::Vector3(Vector3::new(0.0, 0.0, 0.0)),
            )
            .unwrap();
        world.set_parent(point, Some(workspace)).unwrap();
        let found = guides(&world);
        assert!(found.contains(&(
            line,
            GuideShape::Line {
                point: Vector3::new(0.0, 0.0, 0.0),
                direction: Vector3::new(0.0, 0.0, 1.0),
            }
        )));
        assert!(found.contains(&(point, GuideShape::Point(Vector3::new(1.0, 2.0, 3.0)))));
    }
}
