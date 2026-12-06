//! The room the listener is in, heard (Paul's Overgrown Street audit,
//! 2026-12-06: only a ReverbZone put reverb on anything, so a stone cellar
//! sounded like an open field). With `SoundService.AutoReverb` on, rays go
//! out from the listener in [`WAYS`] directions; how many meet something
//! (how closed in it is), how far they go (how big the room is) and what
//! they meet (`core::sound::absorption`: stone reflects, cloth takes it in)
//! give a reverb by Sabine's formula, for every spatial Sound while the
//! listener is in no ReverbZone (a zone still says what it sounds like).

use axcenity_assets::Assets;
use axcenity_core::sound::{Reverb, absorption};
use axcenity_core::{Value, Vector3, World};
use axcenity_physics::QueryParams;

use crate::occlusion::{anchored, wall_of};

/// The ways the rays go: along each axis and toward each corner of a cube.
pub const WAYS: usize = 14;
/// How many of them are cast a frame, in turn.
pub const RAYS_PER_FRAME: usize = 4;
/// How far a ray looks, in units: past it, open air.
const REACH: f32 = 60.0;
/// Metres in a unit (the default humanoid's scale), for Sabine's formula.
const METRES: f32 = 0.35;
/// The reverb blends in from this share of the rays meeting something, and
/// is whole from this one: a porch or a lane between houses has a little,
/// a closed room all of it.
const CLOSED: (f32, f32) = (0.4, 0.85);
/// Absorption added to what the rays meet: the air, and what stands about
/// in a room that the rays miss (no lived-in room is bare concrete).
const CLUTTER: f32 = 0.03;
/// The longest and shortest reverb tail it gives, in seconds.
const DECAY: (f64, f64) = (0.15, 6.0);
/// The reverb of the room round the listener, and how far it's blended in
/// (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomReverb {
    pub reverb: Reverb,
    pub blend: f64,
}

/// What each way's ray last met: how far, and how much the surface takes
/// in; `None` for open air.
#[derive(Debug, Default)]
pub struct Acoustics {
    met: [Option<(f32, f32)>; WAYS],
    seen: [bool; WAYS],
    next: usize,
    /// Rays cast in the last [`step`](Self::step).
    rays: usize,
}

impl Acoustics {
    /// Casts the next few rays out from `listener` and gives the room's
    /// reverb, or `None` with `SoundService.AutoReverb` off or in the open.
    pub fn step(
        &mut self,
        world: &World,
        assets: &Assets,
        listener: Vector3,
    ) -> Option<RoomReverb> {
        self.rays = 0;
        let on = world
            .get(world.sound_service())
            .and_then(|service| service.property("AutoReverb"))
            .is_some_and(|value| *value == Value::Bool(true));
        if !on {
            self.seen = [false; WAYS];
            return None;
        }
        // At first, every way at once; then a few a frame.
        let count = if self.seen.iter().all(|&seen| seen) {
            RAYS_PER_FRAME
        } else {
            WAYS
        };
        for _ in 0..count {
            let way = self.next % WAYS;
            self.next = (way + 1) % WAYS;
            self.met[way] = met(world, assets, listener, ways()[way]);
            self.seen[way] = true;
            self.rays += 1;
        }
        room(&self.met)
    }

    /// Rays cast in the last [`step`](Self::step).
    pub fn rays(&self) -> usize {
        self.rays
    }
}

/// The ways, a unit long.
fn ways() -> [Vector3; WAYS] {
    let d = 1.0 / 3f32.sqrt();
    [
        Vector3::new(1.0, 0.0, 0.0),
        Vector3::new(-1.0, 0.0, 0.0),
        Vector3::new(0.0, 1.0, 0.0),
        Vector3::new(0.0, -1.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(0.0, 0.0, -1.0),
        Vector3::new(d, d, d),
        Vector3::new(d, d, -d),
        Vector3::new(d, -d, d),
        Vector3::new(d, -d, -d),
        Vector3::new(-d, d, d),
        Vector3::new(-d, d, -d),
        Vector3::new(-d, -d, d),
        Vector3::new(-d, -d, -d),
    ]
}

/// The first anchored solid a ray from `from` along `way` meets within
/// [`REACH`] (passing loose parts: characters and props move), as how far
/// and how much it takes in.
fn met(world: &World, assets: &Assets, from: Vector3, way: Vector3) -> Option<(f32, f32)> {
    let mut params = QueryParams {
        respect_can_collide: true,
        ..QueryParams::default()
    };
    let reach = Vector3::new(way.x * REACH, way.y * REACH, way.z * REACH);
    for _ in 0..3 {
        let hit = axcenity_physics::raycast(world, assets, from, reach, &params)?;
        if anchored(world, hit.instance) {
            let (material, _) = wall_of(world, hit.instance);
            return Some((hit.distance, absorption(material)));
        }
        params.filter.push(hit.instance);
    }
    None
}

/// The room's reverb from what each way met: a cube as wide as twice the
/// average way to a surface, its surfaces taking in what they do on
/// average and the open ways all of it, Sabine's `RT60 = 0.161 V / (S a)`
/// (for a cube, `0.0268 L / a` in metres). The more closed in, the louder
/// and more blended in.
fn room(met: &[Option<(f32, f32)>; WAYS]) -> Option<RoomReverb> {
    let hits: Vec<(f32, f32)> = met.iter().flatten().copied().collect();
    let closed = hits.len() as f32 / WAYS as f32;
    let blend = smooth(CLOSED.0, CLOSED.1, closed);
    if blend <= 0.0 {
        return None;
    }
    let distance = hits.iter().map(|(distance, _)| distance).sum::<f32>() / hits.len() as f32;
    // From the middle of a cube, the 14 rays go 0.71 of its side on
    // average, and sound's mean free path there is 2/3 of the side (4V/S).
    let side = distance * METRES / 0.71;
    let free_path = side * 2.0 / 3.0;
    let open = (WAYS - hits.len()) as f32;
    let taken = (hits.iter().map(|(_, taken)| taken).sum::<f32>() + open) / WAYS as f32 + CLUTTER;
    // Sabine: 0.161 V / (S a), with V / S = free path / 4.
    let decay = (0.161 / 4.0 * f64::from(free_path) / f64::from(taken)).clamp(DECAY.0, DECAY.1);
    Some(RoomReverb {
        reverb: Reverb {
            decay_time: decay,
            // A small room's reflections come thick and fast; a big hall's
            // sparser.
            density: f64::from((1.1 - side / 25.0).clamp(0.3, 1.0)),
            dry_level: 0.0,
            wet_level: f64::from(-14.0 + 12.0 * closed),
        },
        blend: f64::from(blend),
    })
}

/// 0 below `from`, 1 from `to`, eased between.
fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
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

    /// A closed box `half` units each way round the origin (inside), its
    /// walls a unit thick, of `material`.
    fn room_of(world: &mut World, half: f32, material: Material) {
        let wide = 2.0 * half + 2.0;
        for axis in 0..3 {
            for sign in [-1.0, 1.0] {
                let mut at = [0.0; 3];
                at[axis] = sign * (half + 0.5);
                let mut size = [wide; 3];
                size[axis] = 1.0;
                part(
                    world,
                    Vector3::new(at[0], at[1], at[2]),
                    Vector3::new(size[0], size[1], size[2]),
                    material,
                );
            }
        }
    }

    fn heard(world: &World) -> Option<RoomReverb> {
        let mut acoustics = Acoustics::default();
        acoustics.step(world, &Assets::default(), Vector3::new(0.0, 0.0, 0.0))
    }

    fn auto(world: &mut World) {
        let service = world.sound_service();
        world
            .set_property(service, "AutoReverb", Value::Bool(true))
            .unwrap();
    }

    #[test]
    fn a_closed_room_rings_longer_the_bigger_and_harder_it_is() {
        // Off, nothing.
        let mut world = World::new();
        room_of(&mut world, 6.0, Material::Concrete);
        let service = world.sound_service();
        world
            .set_property(service, "AutoReverb", Value::Bool(false))
            .unwrap();
        assert_eq!(heard(&world), None);
        auto(&mut world);
        let small_stone = heard(&world).expect("a closed room has reverb");
        assert!((small_stone.blend - 1.0).abs() < 1e-9);
        assert!(small_stone.reverb.wet_level > -4.0, "{small_stone:?}");

        let mut world = World::new();
        auto(&mut world);
        room_of(&mut world, 25.0, Material::Concrete);
        let big_stone = heard(&world).unwrap();
        let mut world = World::new();
        auto(&mut world);
        room_of(&mut world, 6.0, Material::Fabric);
        let small_soft = heard(&world).unwrap();
        eprintln!("{small_stone:?}\n{big_stone:?}\n{small_soft:?}");
        assert!(big_stone.reverb.decay_time > small_stone.reverb.decay_time * 2.0);
        assert!(small_soft.reverb.decay_time < small_stone.reverb.decay_time * 0.25);
        assert!(big_stone.reverb.density < small_stone.reverb.density);
    }

    #[test]
    fn the_open_air_has_none_and_a_porch_a_little() {
        let mut world = World::new();
        auto(&mut world);
        // Only ground.
        part(
            &mut world,
            Vector3::new(0.0, -2.5, 0.0),
            Vector3::new(200.0, 1.0, 200.0),
            Material::Concrete,
        );
        assert_eq!(heard(&world), None, "open air");
        // A porch: the ground, a roof and a back wall.
        part(
            &mut world,
            Vector3::new(0.0, 4.5, 0.0),
            Vector3::new(20.0, 1.0, 20.0),
            Material::Wood,
        );
        part(
            &mut world,
            Vector3::new(0.0, 0.0, 6.0),
            Vector3::new(20.0, 10.0, 1.0),
            Material::Brick,
        );
        let porch = heard(&world);
        eprintln!("{porch:?}");
        assert!(
            porch.is_some_and(|porch| porch.blend > 0.0 && porch.blend < 1.0),
            "{porch:?}"
        );
    }

    #[test]
    fn after_the_first_look_a_few_rays_a_frame() {
        let mut world = World::new();
        auto(&mut world);
        room_of(&mut world, 6.0, Material::Wood);
        let mut acoustics = Acoustics::default();
        let assets = Assets::default();
        acoustics.step(&world, &assets, Vector3::new(0.0, 0.0, 0.0));
        assert_eq!(acoustics.rays(), WAYS);
        acoustics.step(&world, &assets, Vector3::new(0.0, 0.0, 0.0));
        assert_eq!(acoustics.rays(), RAYS_PER_FRAME);
    }
}
