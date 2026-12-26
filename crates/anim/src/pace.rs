//! How fast a character moves and how hard it falls, from its own
//! controller: what the reactions to its surroundings (`lean.rs`,
//! `look_around.rs`, `hands.rs`, `face_react.rs`) measure speeds and
//! falls against, so a project's movement preset (Classic walks at 16 units
//! a second, Natural at 5 with a quarter of the gravity) gets the same
//! reactions at the same moments.

use axcenity_core::{InstanceId, Value, World};

/// Gravity when the Workspace doesn't say.
const GRAVITY: f32 = 196.2;

/// A character's own pace and fall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pace {
    /// `WalkSpeed`, units a second.
    pub walk: f32,
    /// The fastest it goes on its feet: `RunSpeed`, or `SprintSpeed` when
    /// that's faster.
    pub top: f32,
    /// `JumpHeight`, units.
    pub jump: f32,
    /// The Workspace's gravity times the controller's `GravityScale`.
    pub gravity: f32,
}

impl Default for Pace {
    /// The Classic preset's (a controller's own defaults).
    fn default() -> Self {
        Self {
            walk: 16.0,
            top: 32.0,
            jump: 7.2,
            gravity: GRAVITY,
        }
    }
}

impl Pace {
    /// The pace of the character the part `owner` is in: from the first
    /// character controller beside it or in a model around it.
    pub fn of(world: &World, owner: InstanceId) -> Self {
        let gravity = world
            .get(world.workspace())
            .and_then(|workspace| workspace.property("Gravity"))
            .and_then(Value::as_number)
            .map_or(GRAVITY, |gravity| gravity as f32);
        let controller = std::iter::successors(Some(owner), |&id| world.get(id)?.parent())
            .take_while(|&id| id != world.workspace())
            .find_map(|id| {
                world.get(id)?.children().iter().copied().find(|&child| {
                    world
                        .get(child)
                        .is_some_and(|child| child.class().is_character_controller())
                })
            });
        let classic = Self::default();
        let Some(controller) = controller.and_then(|id| world.get(id)) else {
            return Self { gravity, ..classic };
        };
        let number = |name: &str, default: f32| {
            controller
                .property(name)
                .and_then(Value::as_number)
                .map(|value| value as f32)
                .filter(|value| value.is_finite() && *value >= 0.0)
                .unwrap_or(default)
        };
        let walk = number("WalkSpeed", classic.walk).max(0.1);
        let run = number("RunSpeed", classic.top);
        let sprint = number("SprintSpeed", 0.0);
        let scale = number("GravityScale", 1.0);
        Self {
            walk,
            top: run.max(sprint).max(walk),
            jump: number("JumpHeight", classic.jump),
            gravity: (gravity * scale).max(1.0),
        }
    }

    /// The speed (units a second, across the ground) a run starts from:
    /// a little over the walk.
    pub fn running(&self) -> f32 {
        self.walk * 1.15
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::ClassName;
    use axcenity_core::movement_preset::movement_preset;

    #[test]
    fn a_characters_pace_is_its_controllers_with_its_presets_gravity() {
        let mut world = World::new();
        let model = world.create(ClassName::Model).unwrap();
        world.set_parent(model, Some(world.workspace())).unwrap();
        let part = world.create(ClassName::MeshPart).unwrap();
        world.set_parent(part, Some(model)).unwrap();
        assert_eq!(Pace::of(&world, part), Pace::default(), "no controller");
        let controller = world.create(ClassName::ThirdPersonController).unwrap();
        world.set_parent(controller, Some(model)).unwrap();
        assert_eq!(Pace::of(&world, part), Pace::default(), "Classic");
        for (name, value) in movement_preset("Natural").unwrap().properties() {
            world.set_property(controller, name, value).unwrap();
        }
        let natural = Pace::of(&world, part);
        assert_eq!((natural.walk, natural.top, natural.jump), (5.0, 17.0, 1.6));
        assert!((natural.gravity - 196.2 * 0.25).abs() < 1e-3, "{natural:?}");
    }
}
