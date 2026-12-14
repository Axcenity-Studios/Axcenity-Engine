//! What a host leaves out of a frame (`TerrainCache::set_unseen`): the
//! player's own character while its follow camera is held inside it.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{Camera, DrawList};

use crate::retained::SETTLE_FRAMES;
use crate::{Poses, TerrainCache, build_draw_list_posed};

fn camera() -> Camera {
    Camera {
        position: Vec3::new(0.0, 20.0, 60.0),
        look_at: Vec3::ZERO,
        fov_y_degrees: 60.0,
    }
}

fn child(world: &mut World, class: ClassName, parent: InstanceId) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

fn part(world: &mut World, parent: InstanceId, x: f32) -> InstanceId {
    let id = child(world, ClassName::Part, parent);
    world
        .set_property(id, "Position", Value::Vector3(Vector3::new(x, 1.0, 0.0)))
        .unwrap();
    id
}

/// The same `assets` each frame: with others, a cache starts over.
fn draw(world: &World, assets: &Assets, cache: &mut TerrainCache) -> DrawList {
    build_draw_list_posed(world, assets, camera(), &Poses::new(), cache)
}

/// Everything drawn as parts' items: loose ones and grouped still ones.
fn items(list: &DrawList) -> usize {
    list.items.len()
        + list
            .chunks
            .iter()
            .map(|chunk| chunk.items.len())
            .sum::<usize>()
}

/// The ways a host draws: from scratch, keeping items between frames, and
/// (as the player does) with still parts in groups.
fn caches() -> [(TerrainCache, bool); 3] {
    let mut fresh = TerrainCache::new();
    fresh.set_retained_draw_list(false);
    let mut kept = TerrainCache::new();
    kept.set_retained_draw_list(true);
    let mut grouped = TerrainCache::new();
    grouped.set_retained_draw_list(true);
    grouped.set_group_still_parts(true);
    [(fresh, false), (kept, false), (grouped, true)]
}

#[test]
fn an_unseen_character_is_left_out_and_its_lamp_still_shines() {
    for (mut cache, groups) in caches() {
        let assets = Assets::default();
        let mut world = World::new();
        let workspace = world.workspace();
        part(&mut world, workspace, 10.0);
        let character = child(&mut world, ClassName::Model, workspace);
        let body = part(&mut world, character, 0.0);
        let hat = part(&mut world, body, 0.0);
        child(&mut world, ClassName::PointLight, hat);

        // Long enough that a host that groups still parts has grouped them.
        let mut seen = draw(&world, &assets, &mut cache);
        for _ in 0..SETTLE_FRAMES + 2 {
            seen = draw(&world, &assets, &mut cache);
        }
        assert_eq!(items(&seen), 3);
        assert_eq!(seen.lights.len(), 1);
        assert_eq!(!seen.chunks.is_empty(), groups, "grouped by now");

        cache.set_unseen(&world, Some(character));
        let without = draw(&world, &assets, &mut cache);
        assert_eq!(items(&without), 1, "only the part outside it is drawn");
        assert_eq!(without.lights.len(), 1, "its lamp still lights the room");

        // And back, the same as it was drawn before.
        cache.set_unseen(&world, None);
        let again = draw(&world, &assets, &mut cache);
        assert_eq!(items(&again), 3);
        assert_eq!(again.lights.len(), 1);
    }
}
