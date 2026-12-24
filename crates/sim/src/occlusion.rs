//! Which walls stand between each spatial Sound and the listener (roadmap
//! G8). A few Sounds are checked each frame, in turn, so the cost stays
//! the same however many Sounds play; `audio` muffles each by how many
//! plain walls they count as ([`axcenity_core::sound::muffle`]): by each
//! wall's material and thickness ([`axcenity_core::sound::wall_weight`],
//! 2026-12-06; before, every wall counted one), or by its material file
//! (`soundInsulation`, 2026-12-23).

use std::collections::HashMap;

use axcenity_assets::Assets;
use axcenity_core::sound::{
    MAX_WALLS, absorption, emitter_part, emitter_position, impact_share, insulation_walls,
    wall_weight,
};
use axcenity_core::{ClassName, InstanceId, Material, Value, Vector3, World};
use axcenity_physics::{QueryParams, RayHit};

use crate::portals::{Legs, Portal, Portals, through_portals};

/// The most Sounds checked in one frame. With more playing, each is
/// checked every few frames; the audio glides between counts.
pub const SOUNDS_PER_FRAME: usize = 8;

/// The most rays one Sound's check casts: a ray for each wall, and a few
/// more to pass loose parts (characters, props) that don't count.
pub const RAYS_PER_SOUND: usize = MAX_WALLS as usize + 3;

/// The walls in front of each spatial Sound, kept between frames, and the
/// doorways and windows sound comes through ([`Portals`]).
#[derive(Debug, Default)]
pub struct Occlusion {
    walls: HashMap<InstanceId, f32>,
    /// Where each Sound heard through a portal seems to come from.
    from: HashMap<InstanceId, Vector3>,
    portals: Portals,
    legs: Legs,
    /// Where the next frame's checks start in the list of Sounds.
    next: usize,
    /// Rays cast in the last [`step`](Self::step), for tests and stats.
    rays: usize,
}

impl Occlusion {
    /// Brings the doorways and windows sound comes through up to date
    /// ([`Portals::refresh`]); hosts call it before [`step`](Self::step)
    /// with the script runtime's `door_openness`.
    pub fn refresh_portals(
        &mut self,
        world: &World,
        assets: &Assets,
        openness: impl Fn(InstanceId) -> Option<f32>,
    ) {
        self.portals.refresh(world, assets, openness);
    }

    /// The doorways and windows as last refreshed.
    pub fn portals(&self) -> &[Portal] {
        self.portals.list()
    }

    /// Where each spatial Sound heard through a doorway or window seems to
    /// come from, as the last [`step`](Self::step) found
    /// (`GameAudio::set_heard_from`).
    pub fn heard_from(&self) -> &HashMap<InstanceId, Vector3> {
        &self.from
    }

    /// Checks the next few spatial Sounds playing within earshot of
    /// `listener` (at most [`SOUNDS_PER_FRAME`]) and returns every Sound's
    /// walls: the fewest of straight through or round through a portal
    /// ([`through_portals`]). Empty while `SoundService.Occlusion` is off.
    pub fn step(
        &mut self,
        world: &World,
        assets: &Assets,
        listener: Vector3,
    ) -> &HashMap<InstanceId, f32> {
        self.rays = 0;
        let on = world
            .get(world.sound_service())
            .and_then(|service| service.property("Occlusion"))
            .is_none_or(|value| *value != Value::Bool(false));
        if !on {
            self.walls.clear();
            self.from.clear();
            return &self.walls;
        }
        let heard: Vec<(InstanceId, Vector3, f32)> = world
            .all_of(ClassName::Sound)
            .filter_map(|id| in_earshot(world, id, listener))
            .collect();
        self.walls
            .retain(|id, _| heard.iter().any(|(sound, ..)| sound == id));
        self.from
            .retain(|id, _| heard.iter().any(|(sound, ..)| sound == id));
        if heard.is_empty() {
            return &self.walls;
        }
        self.legs.clear();
        let start = self.next % heard.len();
        for &(sound, at, reach) in heard
            .iter()
            .cycle()
            .skip(start)
            .take(SOUNDS_PER_FRAME.min(heard.len()))
        {
            let own: Vec<InstanceId> = own_object(world, sound).into_iter().collect();
            let (direct, rays) = walls_on_the_way(world, assets, listener, at, &own, None);
            let (way, round) = through_portals(
                world,
                assets,
                self.portals.list(),
                &mut self.legs,
                (listener, at),
                (&own, None),
                direct,
                reach,
            );
            self.rays += rays + round;
            self.walls.insert(sound, way.walls);
            match way.from {
                Some(from) => self.from.insert(sound, from),
                None => self.from.remove(&sound),
            };
        }
        self.next = start + SOUNDS_PER_FRAME;
        &self.walls
    }

    /// Rays cast in the last [`step`](Self::step).
    pub fn rays(&self) -> usize {
        self.rays
    }
}

/// `sound`, where it's heard from and how far off it's heard at all, if
/// it's spatial, playing and close enough to `listener` to be heard.
fn in_earshot(
    world: &World,
    sound: InstanceId,
    listener: Vector3,
) -> Option<(InstanceId, Vector3, f32)> {
    let instance = world.get(sound)?;
    let flag = |name| instance.property(name) == Some(&Value::Bool(true));
    if !flag("Spatial") || !flag("Playing") || !world.is_descendant_of(sound, world.workspace()) {
        return None;
    }
    let max = match instance.property("RollOffMaxDistance") {
        Some(Value::Number(max)) => *max as f32,
        _ => 150.0,
    };
    let at = emitter_position(world, sound);
    let to = between(listener, at);
    (to.x * to.x + to.y * to.y + to.z * to.z < max * max).then_some((sound, at, max))
}

/// How many plain walls the anchored, solid parts a ray from `listener`
/// to `at` passes through count as (up to [`MAX_WALLS`] parts, each by its
/// material and thickness, [`wall_weight`]), passing by `skip`, loose
/// parts and characters, and the rays it took. `struck`, the part an
/// impact rang from, counts by [`impact_weight`] instead.
pub(crate) fn walls_on_the_way(
    world: &World,
    assets: &Assets,
    listener: Vector3,
    at: Vector3,
    skip: &[InstanceId],
    struck: Option<InstanceId>,
) -> (f32, usize) {
    let mut params = QueryParams {
        respect_can_collide: true,
        ..QueryParams::default()
    };
    params.filter.extend_from_slice(skip);
    let direction = between(listener, at);
    let mut walls = 0.0;
    let mut parts = 0;
    let mut rays = 0;
    while parts < MAX_WALLS && rays < RAYS_PER_SOUND {
        rays += 1;
        let Some(hit) = cast_past_plants(world, assets, listener, direction, &params) else {
            break;
        };
        if is_wall(world, hit.instance) {
            parts += 1;
            let wall = wall_of(world, assets, hit.instance);
            walls += if struck == Some(hit.instance) {
                wall.impact()
            } else {
                wall.weight
            };
        }
        params.filter.push(hit.instance);
    }
    (walls.min(MAX_WALLS as f32), rays)
}

/// How a part treats sound: what it's made of (`None` for terrain), how
/// many plain walls it counts as for sound through it ([`muffle`]'s scale)
/// and the share of the sound reaching it that it soaks up.
///
/// [`muffle`]: axcenity_core::sound::muffle
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Wall {
    pub material: Option<Material>,
    pub weight: f32,
    pub absorption: f32,
}

impl Wall {
    /// What it counts as for a knock on itself (a footstep on a floor),
    /// heard on its other side ([`impact_share`]).
    pub fn impact(&self) -> f32 {
        impact_share(self.material) * self.weight
    }
}

/// How `part` treats sound: by its `MaterialVariant`'s material file where
/// that says (`soundInsulation`, `soundAbsorption`), else by its
/// `Material` and thickness, its thinnest side ([`wall_weight`],
/// [`absorption`]).
pub(crate) fn wall_of(world: &World, assets: &Assets, part: InstanceId) -> Wall {
    let Some(instance) = world.get(part) else {
        return Wall {
            material: Some(Material::Plastic),
            weight: wall_weight(Some(Material::Plastic), 1.0),
            absorption: absorption(Some(Material::Plastic)),
        };
    };
    if instance.class() == ClassName::Terrain {
        return Wall {
            material: None,
            weight: wall_weight(None, 3.0),
            absorption: absorption(None),
        };
    }
    let material = match instance.property("Material") {
        Some(Value::Material(material)) => *material,
        _ => Material::Plastic,
    };
    let thickness = match instance.property("Size") {
        Some(Value::Vector3(size)) => size.x.abs().min(size.y.abs()).min(size.z.abs()),
        _ => 1.0,
    };
    let file = instance
        .property("MaterialVariant")
        .and_then(Value::as_str)
        .filter(|path| !path.is_empty())
        .and_then(|path| assets.material(path));
    let file = file.as_deref();
    Wall {
        material: Some(material),
        weight: file
            .and_then(|file| file.sound_insulation)
            .map_or_else(|| wall_weight(Some(material), thickness), insulation_walls),
        absorption: file
            .and_then(|file| file.sound_absorption)
            .unwrap_or_else(|| absorption(Some(material))),
    }
}

/// What a Sound belongs to: its emitter's top-level object in the
/// Workspace (a whole Model or a lone part), never a wall in front of it.
pub(crate) fn own_object(world: &World, sound: InstanceId) -> Option<InstanceId> {
    let workspace = world.workspace();
    let mut id = emitter_part(world, sound)?;
    while let Some(parent) = world.get(id)?.parent() {
        if parent == workspace {
            return Some(id);
        }
        id = parent;
    }
    None
}

/// The step from `from` to `to`.
/// The most plants a ray passes through before it gives up.
const MOST_PLANTS: usize = 8;

/// Casts `ray` (its length is how far it looks) from `from`, passing
/// through plants (trees and bushes, `RayHit::plant`): leaves and thin
/// trunks scatter sound, they don't stop or reflect it like a wall (Paul's
/// Overgrown Street feedback, 2026-12-07: a street lined with trees rang
/// like a room). The hit's distance is from `from`. A Terrain's plants
/// are passed by starting again past them, not by leaving the Terrain out,
/// so the ground under them is still met.
pub(crate) fn cast_past_plants(
    world: &World,
    assets: &Assets,
    from: Vector3,
    ray: Vector3,
    params: &QueryParams,
) -> Option<RayHit> {
    let length = (ray.x * ray.x + ray.y * ray.y + ray.z * ray.z).sqrt();
    if !length.is_finite() || length <= 1e-6 {
        return None;
    }
    let way = Vector3::new(ray.x / length, ray.y / length, ray.z / length);
    let mut gone = 0.0;
    for _ in 0..MOST_PLANTS {
        let left = length - gone;
        if left <= 0.0 {
            return None;
        }
        let start = Vector3::new(
            from.x + way.x * gone,
            from.y + way.y * gone,
            from.z + way.z * gone,
        );
        let mut hit = axcenity_physics::raycast(
            world,
            assets,
            start,
            Vector3::new(way.x * left, way.y * left, way.z * left),
            params,
        )?;
        if hit.plant.is_none() {
            hit.distance += gone;
            return Some(hit);
        }
        gone += hit.distance + PAST_PLANT;
    }
    None
}

/// How far past a plant's surface the next look starts, in units.
const PAST_PLANT: f32 = 0.05;

fn between(from: Vector3, to: Vector3) -> Vector3 {
    Vector3::new(to.x - from.x, to.y - from.y, to.z - from.z)
}

/// Whether `part` is a wall to sound: anchored (or terrain) and not part
/// of a character. A character controller anchors the parts it moves, so
/// a character reads as anchored while it walks about; it never muffles
/// or echoes, and least of all the listener's own, which the camera is
/// inside of in first person (found building the pistol showcase,
/// 2026-12-09: the player's own shot at the muzzle was muffled by the
/// player's body).
pub(crate) fn is_wall(world: &World, part: InstanceId) -> bool {
    anchored(world, part) && !in_a_character(world, part)
}

/// Whether `part` belongs to a character: it is, or is inside, a Model
/// that has a Humanoid or a character controller.
pub(crate) fn in_a_character(world: &World, part: InstanceId) -> bool {
    let mut at = Some(part);
    while let Some(id) = at {
        let Some(instance) = world.get(id) else {
            return false;
        };
        let is_character = instance.children().iter().any(|&child| {
            world.get(child).is_some_and(|child| {
                child.class() == ClassName::Humanoid || child.class().is_character_controller()
            })
        });
        if is_character {
            return true;
        }
        at = instance.parent();
    }
    false
}

fn anchored(world: &World, part: InstanceId) -> bool {
    world
        .get(part)
        .is_some_and(|instance| instance.property("Anchored") == Some(&Value::Bool(true)))
        // Terrain is always in place.
        || world.get(part).is_some_and(|instance| instance.class() == ClassName::Terrain)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scene {
        world: World,
        assets: Assets,
    }

    impl Scene {
        fn new() -> Self {
            Self {
                world: World::new(),
                assets: Assets::default(),
            }
        }

        fn part(&mut self, at: Vector3, size: Vector3, anchored: bool) -> InstanceId {
            let world = &mut self.world;
            let part = world.create(ClassName::Part).unwrap();
            world.set_parent(part, Some(world.workspace())).unwrap();
            world
                .set_property(part, "Position", Value::Vector3(at))
                .unwrap();
            world
                .set_property(part, "Size", Value::Vector3(size))
                .unwrap();
            world
                .set_property(part, "Anchored", Value::Bool(anchored))
                .unwrap();
            part
        }

        /// A wall across the x axis at `x`.
        fn wall(&mut self, x: f32) -> InstanceId {
            self.part(
                Vector3::new(x, 0.0, 0.0),
                Vector3::new(1.0, 20.0, 20.0),
                true,
            )
        }

        /// A playing spatial Sound inside a small part at `x`.
        fn sound(&mut self, x: f32) -> InstanceId {
            let speaker = self.part(Vector3::new(x, 0.0, 0.0), Vector3::new(2.0, 2.0, 2.0), true);
            let world = &mut self.world;
            let sound = world.create(ClassName::Sound).unwrap();
            world.set_parent(sound, Some(speaker)).unwrap();
            for name in ["Spatial", "Playing"] {
                world.set_property(sound, name, Value::Bool(true)).unwrap();
            }
            sound
        }

        fn walls(&mut self, occlusion: &mut Occlusion, sound: InstanceId) -> Option<f32> {
            occlusion
                .step(&self.world, &self.assets, Vector3::new(0.0, 0.0, 0.0))
                .get(&sound)
                .copied()
        }
    }

    #[test]
    fn each_anchored_wall_between_counts_up_to_the_most() {
        let mut scene = Scene::new();
        let sound = scene.sound(40.0);
        let mut occlusion = Occlusion::default();
        assert_eq!(scene.walls(&mut occlusion, sound), Some(0.0), "in the open");

        scene.wall(10.0);
        assert_eq!(scene.walls(&mut occlusion, sound), Some(1.0));
        scene.wall(20.0);
        assert_eq!(scene.walls(&mut occlusion, sound), Some(2.0));
        // A wall behind the listener or behind the sound doesn't count.
        scene.wall(-10.0);
        scene.wall(60.0);
        assert_eq!(scene.walls(&mut occlusion, sound), Some(2.0));
        for x in [25.0, 30.0, 35.0] {
            scene.wall(x);
        }
        assert_eq!(scene.walls(&mut occlusion, sound), Some(MAX_WALLS as f32));
    }

    #[test]
    fn loose_parts_and_walk_through_parts_do_not_muffle() {
        let mut scene = Scene::new();
        let sound = scene.sound(40.0);
        // A character-sized loose part, and a see-through zone.
        scene.part(
            Vector3::new(10.0, 0.0, 0.0),
            Vector3::new(2.0, 5.0, 2.0),
            false,
        );
        let zone = scene.wall(20.0);
        scene
            .world
            .set_property(zone, "CanCollide", Value::Bool(false))
            .unwrap();
        let mut occlusion = Occlusion::default();
        assert_eq!(scene.walls(&mut occlusion, sound), Some(0.0));
    }

    /// A character whose controller anchors its parts, as a moving
    /// character's are: a Model with a Humanoid.
    fn character(scene: &mut Scene, x: f32) -> InstanceId {
        let body = scene.part(Vector3::new(x, 0.0, 0.0), Vector3::new(2.0, 5.0, 2.0), true);
        let world = &mut scene.world;
        let model = world.create(ClassName::Model).unwrap();
        world.set_parent(model, Some(world.workspace())).unwrap();
        let humanoid = world.create(ClassName::Humanoid).unwrap();
        world.set_parent(humanoid, Some(model)).unwrap();
        world.set_parent(body, Some(model)).unwrap();
        model
    }

    /// The pistol showcase, 2026-12-09: a controller anchors its
    /// character's parts, and the player's own shot, a Sound at the muzzle
    /// of a pistol that isn't part of the character, was muffled by the
    /// player's own body round the camera.
    #[test]
    fn a_character_is_no_wall_even_with_its_parts_anchored() {
        let mut scene = Scene::new();
        let sound = scene.sound(40.0);
        // Another character between, and the listener's own round it.
        character(&mut scene, 10.0);
        character(&mut scene, 0.5);
        let mut occlusion = Occlusion::default();
        assert_eq!(scene.walls(&mut occlusion, sound), Some(0.0));
        // A wall behind them still counts.
        scene.wall(20.0);
        assert_eq!(scene.walls(&mut occlusion, sound), Some(1.0));
        // The same body outside a character is a wall.
        scene.part(
            Vector3::new(30.0, 0.0, 0.0),
            Vector3::new(2.0, 5.0, 2.0),
            true,
        );
        let with_a_block = scene.walls(&mut occlusion, sound).unwrap();
        assert!(with_a_block > 1.0, "{with_a_block}");
    }

    #[test]
    fn only_spatial_playing_sounds_in_earshot_are_checked() {
        let mut scene = Scene::new();
        scene.wall(10.0);
        let sound = scene.sound(40.0);
        let mut occlusion = Occlusion::default();
        assert_eq!(scene.walls(&mut occlusion, sound), Some(1.0));

        let world = &mut scene.world;
        world
            .set_property(sound, "RollOffMaxDistance", Value::Number(30.0))
            .unwrap();
        assert_eq!(scene.walls(&mut occlusion, sound), None, "out of earshot");
        let world = &mut scene.world;
        world
            .set_property(sound, "RollOffMaxDistance", Value::Number(150.0))
            .unwrap();
        world
            .set_property(sound, "Playing", Value::Bool(false))
            .unwrap();
        assert_eq!(scene.walls(&mut occlusion, sound), None, "stopped");
        let world = &mut scene.world;
        world
            .set_property(sound, "Playing", Value::Bool(true))
            .unwrap();
        let service = world.sound_service();
        world
            .set_property(service, "Occlusion", Value::Bool(false))
            .unwrap();
        assert_eq!(scene.walls(&mut occlusion, sound), None, "Occlusion off");
    }

    /// Paul's Overgrown Street audit (2026-12-06): a curtain muffled as
    /// much as a stone wall. A wall counts by its material and thickness.
    #[test]
    fn a_wall_muffles_by_its_material_and_thickness() {
        let mut scene = Scene::new();
        let sound = scene.sound(40.0);
        let wall = scene.wall(10.0);
        let mut occlusion = Occlusion::default();
        let material = |scene: &mut Scene, material: Material| {
            scene
                .world
                .set_property(wall, "Material", Value::Material(material))
                .unwrap();
        };
        material(&mut scene, Material::Concrete);
        let concrete = scene.walls(&mut occlusion, sound).unwrap();
        material(&mut scene, Material::Glass);
        let glass = scene.walls(&mut occlusion, sound).unwrap();
        material(&mut scene, Material::Fabric);
        let curtain = scene.walls(&mut occlusion, sound).unwrap();
        assert!(
            concrete > 1.0 && glass < 1.0 && curtain < glass,
            "{concrete} {glass} {curtain}"
        );
        // Four units of concrete stop more than one.
        material(&mut scene, Material::Concrete);
        scene
            .world
            .set_property(wall, "Size", Value::Vector3(Vector3::new(4.0, 20.0, 20.0)))
            .unwrap();
        let thick = scene.walls(&mut occlusion, sound).unwrap();
        assert!(thick > concrete, "{thick} against {concrete}");
    }

    #[test]
    fn many_sounds_share_a_fixed_ray_budget_and_each_gets_its_turn() {
        let mut scene = Scene::new();
        scene.wall(10.0);
        let sounds: Vec<InstanceId> = (0..50)
            .map(|i| scene.sound(20.0 + i as f32 * 0.5))
            .collect();
        let mut occlusion = Occlusion::default();
        let frames = sounds.len().div_ceil(SOUNDS_PER_FRAME);
        for _ in 0..frames {
            occlusion.step(&scene.world, &scene.assets, Vector3::new(0.0, 0.0, 0.0));
            assert!(
                occlusion.rays() <= SOUNDS_PER_FRAME * RAYS_PER_SOUND,
                "{} rays",
                occlusion.rays()
            );
        }
        let walls = occlusion.step(&scene.world, &scene.assets, Vector3::new(0.0, 0.0, 0.0));
        for sound in &sounds {
            // Each Sound's own speaker is passed by; the others' speakers
            // in front of it are anchored, so count as walls too.
            assert!(
                walls.get(sound).is_some_and(|&walls| walls >= 1.0),
                "{sound:?}"
            );
        }
    }
}
