//! The walls in front of sounds played once at a place
//! (`SoundAction::PlayAt`: footsteps, shots, impacts). Before Paul's
//! building acoustics ask (2026-12-23) only Sounds were muffled
//! ([`crate::Occlusion`]), so steps on the floor above played as if they
//! were in the listener's room. The host calls [`hear_one_shots`] on the
//! frame's actions just before audio plays them, and `audio` muffles each
//! by the `walls` written into it, as it does a spatial Sound.
//!
//! A one-shot's ray goes from the listener to just above where it was
//! played (a footstep's point is on the floor's top face), so the floor it
//! was played on is only crossed from the other side of it, and then by
//! the knock it carries ([`axcenity_core::sound::impact_weight`]): a
//! wooden floor drums, a concrete slab keeps steps back.

use axcenity_assets::Assets;
use axcenity_core::sound::SoundAction;
use axcenity_core::{Value, Vector3, World};

use crate::occlusion::walls_on_the_way;
use crate::portals::{Legs, Portal, through_portals};

/// The most one-shots checked in one call; past them, the rest play
/// unmuffled. A frame's steps and shots rarely come near it.
pub const MOST_ONE_SHOTS: usize = 16;

/// How far above where it's played a one-shot is heard from, in units: a
/// footstep's sound comes off the shoe, not out of the floor.
const LIFT: f32 = 0.2;

/// Writes into each [`SoundAction::PlayAt`] in `actions` the walls between
/// it and `listener` (up to [`MOST_ONE_SHOTS`] of them), and gives the rays
/// it cast. Where a way through one of `portals` (a doorway or window,
/// `Occlusion::portals`) costs fewer walls, it takes that, and plays from
/// the opening's side, as far off as the way round is long. Nothing while
/// `SoundService.Occlusion` is off; one out of earshot is left alone.
pub fn hear_one_shots(
    world: &World,
    assets: &Assets,
    listener: Vector3,
    portals: &[Portal],
    actions: &mut [SoundAction],
) -> usize {
    let on = world
        .get(world.sound_service())
        .and_then(|service| service.property("Occlusion"))
        .is_none_or(|value| *value != Value::Bool(false));
    if !on {
        return 0;
    }
    let mut checked = 0;
    let mut rays = 0;
    let mut legs = Legs::default();
    for action in actions {
        let SoundAction::PlayAt {
            position,
            max_distance,
            walls,
            struck,
            ..
        } = action
        else {
            continue;
        };
        if checked == MOST_ONE_SHOTS {
            break;
        }
        let at = Vector3::new(position.x, position.y + LIFT, position.z);
        let (dx, dy, dz) = (at.x - listener.x, at.y - listener.y, at.z - listener.z);
        let distance = (dx * dx + dy * dy + dz * dz).sqrt();
        if !distance.is_finite() || distance >= max_distance.max(0.0) {
            continue;
        }
        checked += 1;
        let (direct, cast) = walls_on_the_way(world, assets, listener, at, &[], *struck);
        let (way, round) = through_portals(
            world,
            assets,
            portals,
            &mut legs,
            (listener, at),
            (&[], *struck),
            direct,
            *max_distance,
        );
        *walls = way.walls;
        if let Some(from) = way.from {
            *position = Vector3::new(from.x, from.y - LIFT, from.z);
        }
        rays += cast + round;
    }
    rays
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::sound::{impact_weight, wall_weight};
    use axcenity_core::{ClassName, InstanceId, Material};

    fn part(world: &mut World, at: Vector3, size: Vector3, material: Material) -> InstanceId {
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        for (name, value) in [
            ("Position", Value::Vector3(at)),
            ("Size", Value::Vector3(size)),
            ("Anchored", Value::Bool(true)),
            ("Material", Value::Material(material)),
        ] {
            world.set_property(part, name, value).unwrap();
        }
        part
    }

    /// A step played on top of `floor` at `at`.
    fn step(at: Vector3, floor: Option<InstanceId>) -> SoundAction {
        SoundAction::PlayAt {
            sound_id: "builtin:footsteps/wood_01".into(),
            position: at,
            volume: 1.0,
            speed: 1.0,
            min_distance: 8.0,
            max_distance: 100.0,
            group: None,
            walls: 0.0,
            struck: floor,
            reverb: None,
        }
    }

    fn walls_of(action: &SoundAction) -> f32 {
        match action {
            SoundAction::PlayAt { walls, .. } => *walls,
            _ => unreachable!(),
        }
    }

    fn heard(world: &World, listener: Vector3, action: SoundAction) -> f32 {
        let mut actions = [action];
        hear_one_shots(world, &Assets::default(), listener, &[], &mut actions);
        walls_of(&actions[0])
    }

    #[test]
    fn a_step_behind_a_wall_is_muffled_and_one_in_the_room_is_not() {
        let mut world = World::new();
        let floor = part(
            &mut world,
            Vector3::new(0.0, -0.5, 0.0),
            Vector3::new(60.0, 1.0, 60.0),
            Material::Concrete,
        );
        part(
            &mut world,
            Vector3::new(10.0, 5.0, 0.0),
            Vector3::new(1.0, 10.0, 60.0),
            Material::Brick,
        );
        let ear = Vector3::new(0.0, 4.5, 0.0);
        let near = heard(&world, ear, step(Vector3::new(-6.0, 0.0, 2.0), Some(floor)));
        assert_eq!(near, 0.0, "a step in the same room comes straight through");
        let behind = heard(&world, ear, step(Vector3::new(16.0, 0.0, 2.0), Some(floor)));
        assert!(
            (behind - wall_weight(Some(Material::Brick), 1.0)).abs() < 1e-4,
            "{behind}"
        );
    }

    #[test]
    fn steps_upstairs_drum_through_a_wooden_floor_more_than_a_concrete_one() {
        let below = Vector3::new(0.0, 4.5, 0.0);
        let upstairs = |material| {
            let mut world = World::new();
            let ceiling = part(
                &mut world,
                Vector3::new(0.0, 10.25, 0.0),
                Vector3::new(40.0, 0.5, 40.0),
                material,
            );
            heard(
                &world,
                below,
                step(Vector3::new(3.0, 10.5, 1.0), Some(ceiling)),
            )
        };
        let wood = upstairs(Material::WoodPlanks);
        let concrete = upstairs(Material::Concrete);
        assert!(wood > 0.0 && concrete > wood * 2.0, "{wood} {concrete}");
        assert!(
            (wood - impact_weight(Some(Material::WoodPlanks), 0.5)).abs() < 1e-4,
            "{wood}"
        );
        // Talk up there (not a knock on the floor) gets the floor's whole
        // weight.
        let mut world = World::new();
        part(
            &mut world,
            Vector3::new(0.0, 10.25, 0.0),
            Vector3::new(40.0, 0.5, 40.0),
            Material::WoodPlanks,
        );
        let voice = heard(&world, below, step(Vector3::new(3.0, 10.5, 1.0), None));
        assert!(voice > wood * 2.0, "{voice} {wood}");
    }

    #[test]
    fn nothing_is_checked_with_occlusion_off_or_out_of_earshot() {
        let mut world = World::new();
        part(
            &mut world,
            Vector3::new(10.0, 5.0, 0.0),
            Vector3::new(1.0, 10.0, 60.0),
            Material::Brick,
        );
        let ear = Vector3::new(0.0, 4.5, 0.0);
        let mut far = [step(Vector3::new(200.0, 0.0, 0.0), None)];
        assert_eq!(
            hear_one_shots(&world, &Assets::default(), ear, &[], &mut far),
            0
        );
        assert_eq!(walls_of(&far[0]), 0.0);
        let service = world.sound_service();
        world
            .set_property(service, "Occlusion", Value::Bool(false))
            .unwrap();
        let mut off = [step(Vector3::new(16.0, 0.0, 0.0), None)];
        assert_eq!(
            hear_one_shots(&world, &Assets::default(), ear, &[], &mut off),
            0
        );
        assert_eq!(walls_of(&off[0]), 0.0);
    }

    #[test]
    fn only_so_many_are_checked_at_once() {
        let mut world = World::new();
        part(
            &mut world,
            Vector3::new(10.0, 5.0, 0.0),
            Vector3::new(1.0, 10.0, 60.0),
            Material::Brick,
        );
        let mut actions: Vec<SoundAction> = (0..MOST_ONE_SHOTS + 4)
            .map(|_| step(Vector3::new(16.0, 0.0, 0.0), None))
            .collect();
        hear_one_shots(
            &world,
            &Assets::default(),
            Vector3::new(0.0, 4.5, 0.0),
            &[],
            &mut actions,
        );
        let muffled = actions.iter().filter(|a| walls_of(a) > 0.0).count();
        assert_eq!(muffled, MOST_ONE_SHOTS);
    }
}
