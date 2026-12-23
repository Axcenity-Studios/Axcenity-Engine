//! The room the listener is in, heard (Paul's Overgrown Street audit,
//! 2026-12-06: only a ReverbZone put reverb on anything, so a stone cellar
//! sounded like an open field). With `SoundService.AutoReverb` on, rays go
//! out from the listener in [`WAYS`] directions; how many meet something
//! (how closed in it is), how far they go (how big the room is) and what
//! they meet (`core::sound::absorption`: stone reflects, cloth takes it in)
//! give a reverb by Sabine's formula, for every spatial Sound while the
//! listener is in no ReverbZone (a zone still says what it sounds like).
//!
//! The same look tells how far out of doors the listener is: rays over a
//! half sphere ([`OPEN_WAYS`]) that reach open air, and which way most of
//! them go (a doorway, a window, the sky). A Sound with `Outdoors` on, an
//! ambience bed of wind and birds, is heard whole outside and indoors
//! comes in through the openings, quieter, duller and from their side
//! (`audio::GameAudio::set_outside`).
//!
//! Inside a floor plan room (`rooms.rs`), its walls say what it sounds
//! like instead of the rays: its real volume and surfaces, and its doors
//! and windows as open as they stand.

use axcenity_assets::Assets;
use axcenity_core::sound::Reverb;
use axcenity_core::{ClassName, Value, Vector3, World};
use axcenity_physics::QueryParams;

use crate::occlusion::{cast_past_plants, is_wall, wall_of};
use crate::portals::Portal;
use crate::rooms::PlanRooms;

/// The ways the rays go: along each axis and toward each corner of a cube.
pub const WAYS: usize = 14;
/// How many of them are cast a frame, in turn.
pub const RAYS_PER_FRAME: usize = 4;
/// The rays that look for open air: spread evenly over the upper half
/// sphere (the ground below doesn't let the outdoors in).
pub const OPEN_WAYS: usize = 32;
/// How many of them are cast a frame, in turn.
pub const OPEN_RAYS_PER_FRAME: usize = 6;
/// How far a ray looks, in units: past it, open air.
const REACH: f32 = 60.0;
/// Metres in a unit (the default humanoid's scale), for Sabine's formula.
const METRES: f32 = 0.35;
/// The reverb blends in from this share of the rays meeting something, and
/// is whole from this one: a porch has a little,
/// a closed room all of it.
const CLOSED: (f32, f32) = (0.4, 0.85);
/// An open-air ray steeper than this (its height, a unit long: 30° up)
/// looks for the sky overhead.
const STEEP: f32 = 0.5;
/// The reverb fades out as this share of the steep open-air rays reaches
/// open air, from the first to the second: a porch's roof or a room's
/// ceiling keeps it, a strip of sky between houses ends it.
const SKY: (f32, f32) = (0.1, 0.3);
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

/// How far out of doors the listener is: the share of the open-air rays
/// that reach it (1 in the open, about half under a porch, 0 in a shut
/// room), and the way most of them go, a unit long (up in the open, toward
/// the door from inside; up when none do).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outside {
    pub share: f32,
    pub way: Vector3,
}

impl Default for Outside {
    fn default() -> Self {
        Self {
            share: 1.0,
            way: Vector3::new(0.0, 1.0, 0.0),
        }
    }
}

/// What the listener hears round it: the room's reverb and the way out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surroundings {
    /// `None` with `SoundService.AutoReverb` off or in the open.
    pub room: Option<RoomReverb>,
    /// Looked for only while a Sound has `Outdoors` on; else the open.
    pub outside: Outside,
}

/// What each way's ray last met: how far, and how much the surface takes
/// in; `None` for open air.
#[derive(Debug)]
pub struct Acoustics {
    met: [Option<(f32, f32)>; WAYS],
    seen: [bool; WAYS],
    next: usize,
    /// Whether each open-air ray last reached open air.
    open: [bool; OPEN_WAYS],
    open_seen: [bool; OPEN_WAYS],
    open_next: usize,
    /// Rays cast in the last [`step`](Self::step).
    rays: usize,
    /// The floor plan rooms, as last refreshed.
    rooms: PlanRooms,
}

impl Default for Acoustics {
    fn default() -> Self {
        Self {
            met: [None; WAYS],
            seen: [false; WAYS],
            next: 0,
            open: [true; OPEN_WAYS],
            open_seen: [false; OPEN_WAYS],
            open_next: 0,
            rays: 0,
            rooms: PlanRooms::default(),
        }
    }
}

impl Acoustics {
    /// Casts the next few rays out from `listener` and gives what it hears
    /// round it: the room's reverb (with `SoundService.AutoReverb` on) and
    /// how far out of doors it is (while any Sound has `Outdoors` on).
    pub fn step(&mut self, world: &World, assets: &Assets, listener: Vector3) -> Surroundings {
        self.rays = 0;
        let reverb = auto_reverb(world);
        let outdoors = world.all_of(ClassName::Sound).any(|id| {
            world
                .get(id)
                .and_then(|sound| sound.property("Outdoors"))
                .is_some_and(|value| *value == Value::Bool(true))
        }) || crate::weather_sounds::weather_heard(world);
        // The open-air rays tell both how far out of doors the listener is
        // and whether there's sky overhead, which ends a room.
        if reverb || outdoors {
            self.look_out(world, assets, listener);
        } else {
            self.open_seen = [false; OPEN_WAYS];
        }
        let room = if reverb {
            self.room(world, assets, listener)
        } else {
            self.seen = [false; WAYS];
            None
        };
        Surroundings {
            room,
            outside: if outdoors {
                self.outside()
            } else {
                Outside::default()
            },
        }
    }

    /// Brings the floor plan rooms up to date, with each doorway and
    /// window as open as `portals` says (`Occlusion::portals`, refreshed
    /// first). Only with `SoundService.AutoReverb` on.
    pub fn refresh_rooms(&mut self, world: &World, assets: &Assets, portals: &[Portal]) {
        if auto_reverb(world) {
            self.rooms.refresh(world, assets, portals);
        } else {
            self.rooms = PlanRooms::default();
        }
    }

    /// The floor plan rooms, as last refreshed.
    pub fn rooms(&self) -> &PlanRooms {
        &self.rooms
    }

    /// The reverb each playing spatial Sound in another floor plan room
    /// than the listener's rings with: its own room's. Empty with
    /// `SoundService.AutoReverb` off.
    pub fn sound_rooms(
        &self,
        world: &World,
        listener: Vector3,
    ) -> std::collections::HashMap<axcenity_core::InstanceId, Reverb> {
        if auto_reverb(world) {
            self.rooms.sounds_elsewhere(world, listener)
        } else {
            std::collections::HashMap::new()
        }
    }

    fn room(&mut self, world: &World, assets: &Assets, listener: Vector3) -> Option<RoomReverb> {
        // In a floor plan room, its walls say; the sky overhead still ends
        // it (a plan with no roof yet).
        if let Some(room) = self.rooms.at(listener) {
            self.seen = [false; WAYS];
            let blend = 1.0 - smooth(SKY.0, SKY.1, self.sky());
            return (blend > 0.0).then_some(RoomReverb {
                reverb: room.reverb,
                blend: f64::from(blend),
            });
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
        room(&self.met, self.sky())
    }

    /// Casts the next open-air rays.
    fn look_out(&mut self, world: &World, assets: &Assets, listener: Vector3) {
        let count = if self.open_seen.iter().all(|&seen| seen) {
            OPEN_RAYS_PER_FRAME
        } else {
            OPEN_WAYS
        };
        let ways = open_ways();
        for _ in 0..count {
            let way = self.open_next % OPEN_WAYS;
            self.open_next = (way + 1) % OPEN_WAYS;
            self.open[way] = met(world, assets, listener, ways[way]).is_none();
            self.open_seen[way] = true;
            self.rays += 1;
        }
    }

    /// The share of the steep open-air rays (more than 30° up) that reach
    /// open air: the sky overhead.
    fn sky(&self) -> f32 {
        let (open, steep) = open_ways()
            .iter()
            .zip(self.open)
            .filter(|(way, _)| way.y > STEEP)
            .fold((0, 0), |(open, steep), (_, reached)| {
                (open + usize::from(reached), steep + 1)
            });
        open as f32 / steep as f32
    }

    /// How far out of doors the listener is, from the open-air rays.
    fn outside(&self) -> Outside {
        let ways = open_ways();
        let mut sum = Vector3::new(0.0, 0.0, 0.0);
        let mut reached = 0;
        for (way, _) in ways.iter().zip(self.open).filter(|(_, open)| *open) {
            sum = Vector3::new(sum.x + way.x, sum.y + way.y, sum.z + way.z);
            reached += 1;
        }
        let length = (sum.x * sum.x + sum.y * sum.y + sum.z * sum.z).sqrt();
        Outside {
            share: reached as f32 / OPEN_WAYS as f32,
            way: if length > 1e-3 {
                Vector3::new(sum.x / length, sum.y / length, sum.z / length)
            } else {
                Outside::default().way
            },
        }
    }

    /// Rays cast in the last [`step`](Self::step).
    pub fn rays(&self) -> usize {
        self.rays
    }
}

/// Whether SoundService's `AutoReverb` is on.
fn auto_reverb(world: &World) -> bool {
    world
        .get(world.sound_service())
        .and_then(|service| service.property("AutoReverb"))
        .is_some_and(|value| *value == Value::Bool(true))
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

/// [`OPEN_WAYS`] ways spread evenly over the upper half sphere, a unit
/// long: a Fibonacci spiral from the level ring up to the top.
fn open_ways() -> [Vector3; OPEN_WAYS] {
    let turn = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    std::array::from_fn(|i| {
        let y = i as f32 / OPEN_WAYS as f32;
        let ring = (1.0 - y * y).sqrt();
        let angle = turn * i as f32;
        Vector3::new(ring * angle.cos(), y, ring * angle.sin())
    })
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
        let hit = cast_past_plants(world, assets, from, reach, &params)?;
        if is_wall(world, hit.instance) {
            return Some((
                hit.distance,
                wall_of(world, assets, hit.instance).absorption,
            ));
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
fn room(met: &[Option<(f32, f32)>; WAYS], sky: f32) -> Option<RoomReverb> {
    let hits: Vec<(f32, f32)> = met.iter().flatten().copied().collect();
    let closed = hits.len() as f32 / WAYS as f32;
    // Under open sky it's outdoors, however much stands round: a street
    // between houses and trees has no ceiling to ring between (Paul's
    // Overgrown Street feedback, 2026-12-07).
    let blend = smooth(CLOSED.0, CLOSED.1, closed) * (1.0 - smooth(SKY.0, SKY.1, sky));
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
    use axcenity_core::{InstanceId, Material};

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
        acoustics
            .step(world, &Assets::default(), Vector3::new(0.0, 0.0, 0.0))
            .room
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
        // The room's rays and the open-air ones (for the sky overhead).
        acoustics.step(&world, &assets, Vector3::new(0.0, 0.0, 0.0));
        assert_eq!(acoustics.rays(), WAYS + OPEN_WAYS);
        acoustics.step(&world, &assets, Vector3::new(0.0, 0.0, 0.0));
        assert_eq!(acoustics.rays(), RAYS_PER_FRAME + OPEN_RAYS_PER_FRAME);
    }

    fn outdoors_sound(world: &mut World) {
        let sound = world.create(ClassName::Sound).unwrap();
        world.set_parent(sound, Some(world.workspace())).unwrap();
        world
            .set_property(sound, "Outdoors", Value::Bool(true))
            .unwrap();
    }

    fn outside(world: &World) -> Outside {
        let mut acoustics = Acoustics::default();
        acoustics
            .step(world, &Assets::default(), Vector3::new(0.0, 0.0, 0.0))
            .outside
    }

    /// Paul's Overgrown Street audit (2026-12-06): the forest's ambience
    /// played the same indoors. Out of doors all the open-air rays get
    /// out; in a shut room none; with a doorway in one wall a few, and the
    /// way out points at it.
    #[test]
    fn the_way_outdoors_is_through_the_door() {
        let mut world = World::new();
        part(
            &mut world,
            Vector3::new(0.0, -2.5, 0.0),
            Vector3::new(200.0, 1.0, 200.0),
            Material::Concrete,
        );
        // No Outdoors sound: the open.
        let mut acoustics = Acoustics::default();
        let heard = acoustics.step(&world, &Assets::default(), Vector3::new(0.0, 0.0, 0.0));
        assert_eq!(heard.outside, Outside::default());
        outdoors_sound(&mut world);
        let open = outside(&world);
        assert_eq!(open.share, 1.0, "{open:?}");
        assert!(open.way.y > 0.9, "{open:?}");

        let mut world = World::new();
        outdoors_sound(&mut world);
        room_of(&mut world, 6.0, Material::Wood);
        assert_eq!(outside(&world).share, 0.0);

        // The same room with the +X wall's middle 4 units open.
        let mut world = World::new();
        outdoors_sound(&mut world);
        room_of(&mut world, 6.0, Material::Wood);
        let wall = world
            .all_of(ClassName::Part)
            .find(|&id| {
                world
                    .get(id)
                    .and_then(|part| part.property("Position"))
                    .and_then(Value::as_vector3)
                    .is_some_and(|at| at.x > 6.0)
            })
            .unwrap();
        world.destroy(wall).unwrap();
        for z in [-5.0, 5.0] {
            part(
                &mut world,
                Vector3::new(6.5, 0.0, z),
                Vector3::new(1.0, 14.0, 6.0),
                Material::Wood,
            );
        }
        let door = outside(&world);
        eprintln!("{door:?}");
        assert!(door.share > 0.0 && door.share < 0.3, "{door:?}");
        assert!(door.way.x > 0.8, "out through the door: {door:?}");
    }

    /// Paul's Overgrown Street feedback (2026-12-07): standing in the
    /// street sounded like being indoors. Houses on both sides and the
    /// ground meet most of the rays, but with the sky open overhead
    /// there's no room.
    #[test]
    fn a_street_under_open_sky_has_no_room_reverb() {
        let mut world = World::new();
        auto(&mut world);
        part(
            &mut world,
            Vector3::new(0.0, -2.5, 0.0),
            Vector3::new(200.0, 1.0, 200.0),
            Material::Concrete,
        );
        for x in [-8.0, 8.0] {
            part(
                &mut world,
                Vector3::new(x, 4.0, 0.0),
                Vector3::new(1.0, 14.0, 120.0),
                Material::Wood,
            );
        }
        for z in [-12.0, 12.0] {
            part(
                &mut world,
                Vector3::new(0.0, 4.0, z),
                Vector3::new(16.0, 14.0, 1.0),
                Material::Wood,
            );
        }
        assert_eq!(heard(&world), None, "walled all round, open above");
    }
}
