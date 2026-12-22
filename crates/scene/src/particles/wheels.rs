//! What a car's wheels throw up (Paul's showcase review, 2026-12-20: dust
//! clouds behind a vehicle): each VehicleWheel's `WheelPart` that rolls
//! over the ground fast enough throws up what that ground is made of. Sand
//! and dry earth go up in a cloud of dust that hangs and drifts on the wind,
//! gravel in a thinner one, grass in a few bits; lying snow is thrown up as
//! powder, a wet road as a fine spray and wet earth as clods of mud. The
//! ground is a ray down from the wheel's middle, its kind
//! [`axcenity_terrain::surfaces::ground_surfaces`] (what footsteps sound
//! like) and the Weather there.
//!
//! Like [`super::splashes`], it's seen from how the parts move, on each
//! device that draws (parts moved by this device's physics and by the
//! network's smoothing alike), and is cosmetic only: nothing here changes
//! the world.

use axcenity_core::sound::footsteps::Surface;
use axcenity_core::weather::{WeatherTarget, weather_at, weather_volumes};
use axcenity_core::{ClassName, InstanceId, ParticleType, Value, Vector3, World};
use axcenity_render::Sprite;
use axcenity_render::glam::Vec3;
use rustc_hash::FxHashMap;

use super::{Random, Surfaces, built_in, global_wind};

/// Slower than this along the ground (units a second), a wheel throws up
/// nothing; at [`FULL_SPEED`], all it throws, and faster still, more, up
/// to [`MOST_SHARE`] times that.
const LEAST_SPEED: f32 = 3.0;
const FULL_SPEED: f32 = 35.0;
const MOST_SHARE: f32 = 1.4;
/// Further than this between two looks is a teleport, not a roll.
const TELEPORT: f32 = 12.0;
/// The most wheels looked at in one update (a ray each), and the most
/// grains out at once over every wheel.
const WHEELS_AN_UPDATE: usize = 32;
pub(crate) const MOST_GRAINS: usize = 2400;
/// The ground counts as under a wheel when it's within this share of the
/// wheel's radius below its middle (a tyre squashes, and a spring is
/// longer in the air).
const CONTACT: f32 = 1.3;
/// How wet ground must be (`Weather.Wetness` there) for a wheel to throw
/// spray off a hard road or mud off soft ground instead of dust.
const WET_FROM: f32 = 0.35;
/// How much lying snow there must be (its cover times its depth over
/// [`SNOW_DEEP`]) for a wheel to throw it up.
const SNOW_FROM: f32 = 0.2;
const SNOW_DEEP: f32 = 0.1;

/// What a wheel throws up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Thrown {
    /// A cloud that grows, hangs and drifts: sand, dry earth, gravel.
    Dust,
    /// Fine bits of grass and leaves that fall again at once.
    Bits,
    /// Powder snow, thrown higher, settling in a second or so.
    Powder,
    /// Fine spray off a wet road, gone in under a second.
    Spray,
    /// Clods of wet earth, thrown up and falling.
    Mud,
}

/// How a kind of thing thrown up looks and moves.
#[derive(Clone, Copy, Debug)]
struct Look {
    /// Grains a second from one wheel at [`FULL_SPEED`].
    rate: f32,
    /// Units across when thrown, how many times that it grows to, and how
    /// soon (the power of `1 - age` its growth still has to come: higher
    /// swells sooner).
    size: f32,
    grow: f32,
    swell: i32,
    /// Seconds it lasts (±30%).
    life: f32,
    /// How solid it is when thrown.
    opacity: f32,
    /// Units a second up it's thrown at most, and how much of the wheel's
    /// own speed it keeps.
    rise: f32,
    carry: f32,
    /// How much faster than `rise`, at most, it's thrown out away from its
    /// car's middle (a dust cloud spreads out wide of the car).
    out: f32,
    /// How fast the air slows it (per second), and how much of gravity it
    /// feels (dust hardly any).
    drag: f32,
    fall: f32,
    /// How much the wind carries it.
    blown: f32,
    color: [f32; 3],
    smoke: bool,
}

impl Thrown {
    fn look(self, surface: Surface) -> Look {
        match self {
            // Until 2026-12-20 a third as many puffs, smaller, fainter,
            // lower and paler: a truck racing over the desert (the
            // showcase's round 5 shoot) left only a thin pale haze, where
            // a real one raises a thick cloud taller than itself. The
            // first fix was still "a light tan haze low behind the
            // wheels" on the re-shoot, so the puffs are bigger and more
            // solid again, last longer and keep rising (`fall` below 0:
            // the stirred-up air lifts them) rather than settling at the
            // height they were thrown to. On the next re-shoot (2026-12-21)
            // the cloud was still thin from the seated camera while the
            // truck drove, and thick only once it stopped: the puffs kept
            // 0.12 of its speed, so they were left behind at nearly all of
            // it and went past the camera before they had swelled. The
            // wake drags them along at half its speed now, and they swell
            // early (`swell` 4). The next re-shoot still saw only a light
            // haze from the seated camera, about 12 units behind the
            // wheels: bigger, more puffs, swelling sooner and kept along at
            // 0.65 of its speed fill five times as much of its view. The
            // next PC re-shoot (2026-12-21, C2c_r10) saw it thin while the
            // truck drove and a solid cloud hiding it for 3 s once it
            // stopped. The seated camera is closer than that (6 units
            // behind the rear axle, 9 up): the cloud behind the wheels is
            // under its view while the truck drives, and all round it once
            // the truck stops in it. Now the cloud is thrown out wide of
            // the truck (`out`), where the camera sees it, twice as many
            // puffs come (the oldest go past `MOST_GRAINS`), the wake
            // stops with the truck, and puffs close to a camera fade
            // (`sprite.wgsl`): beside the truck about twice as much cloud
            // while it drives, the truck seen through it about three
            // times as well, and never hidden once it stops (test
            // `the_seated_camera_sees_the_cloud_beside_the_truck_and_the_truck_through_it`).
            // Calibrated for light, airy sunlit dust by default (`DustIntensity = 1.0`)
            // so tires kick up a translucent dust trail without looking like thick
            // opaque smoke. Creators can dial `VehicleWheel.DustIntensity` from `0.0`
            // (off) up to `3.0` (heavy rally dust cloud).
            Thrown::Dust => Look {
                rate: match surface {
                    Surface::Sand => 120.0,
                    Surface::Gravel => 55.0,
                    _ => 85.0,
                },
                size: 1.75,
                grow: 5.5,
                swell: 5,
                life: 3.2,
                opacity: 0.26,
                rise: 6.2,
                carry: 0.60,
                out: 3.0,
                drag: 1.15,
                fall: -0.04,
                blown: 0.75,
                // Sunlit pale dust so the trail reads as airy sand/dirt
                // rather than dark smoke.
                color: match surface {
                    Surface::Sand => [0.84, 0.76, 0.64],
                    Surface::Gravel => [0.76, 0.74, 0.70],
                    _ => [0.72, 0.64, 0.54],
                },
                smoke: true,
            },
            Thrown::Bits => Look {
                rate: 10.0,
                size: 0.12,
                grow: 1.0,
                swell: 2,
                life: 0.7,
                opacity: 0.9,
                rise: 5.0,
                carry: 0.2,
                out: 0.0,
                drag: 1.0,
                fall: 1.0,
                blown: 0.2,
                color: [0.32, 0.36, 0.18],
                smoke: false,
            },
            Thrown::Powder => Look {
                rate: 34.0,
                size: 0.5,
                grow: 3.0,
                swell: 2,
                life: 1.3,
                opacity: 0.42,
                rise: 5.0,
                carry: 0.15,
                out: 0.0,
                drag: 2.2,
                fall: 0.15,
                blown: 0.5,
                color: [0.94, 0.96, 1.0],
                smoke: true,
            },
            Thrown::Spray => Look {
                rate: 30.0,
                size: 0.4,
                grow: 3.5,
                swell: 2,
                life: 0.7,
                opacity: 0.2,
                rise: 2.5,
                carry: 0.3,
                out: 0.0,
                drag: 2.5,
                fall: 0.1,
                blown: 0.4,
                color: [0.82, 0.86, 0.9],
                smoke: true,
            },
            Thrown::Mud => Look {
                rate: 8.0,
                size: 0.18,
                grow: 1.0,
                swell: 2,
                life: 0.9,
                opacity: 0.95,
                rise: 6.0,
                carry: 0.25,
                out: 0.0,
                drag: 0.5,
                fall: 1.0,
                blown: 0.0,
                color: [0.24, 0.18, 0.12],
                smoke: false,
            },
        }
    }
}

/// What `surface` under a wheel throws up when the ground there is
/// `wetness` wet and has `snow` lying (cover times depth share): nothing
/// off a hard dry road.
pub(crate) fn thrown_by(surface: Surface, wetness: f32, snow: f32) -> Option<Thrown> {
    if snow >= SNOW_FROM || surface == Surface::Snow {
        return Some(Thrown::Powder);
    }
    let soft = matches!(
        surface,
        Surface::Sand | Surface::Dirt | Surface::Gravel | Surface::Grass
    );
    if wetness >= WET_FROM {
        return Some(match surface {
            Surface::Dirt | Surface::Grass => Thrown::Mud,
            _ => Thrown::Spray,
        });
    }
    soft.then_some(if surface == Surface::Grass {
        Thrown::Bits
    } else {
        Thrown::Dust
    })
}

/// A wheel's part when last seen.
#[derive(Clone, Copy, Debug)]
struct Seen {
    position: Vec3,
    at: f64,
    /// How fast it went then, along the ground: what its wake carries
    /// the grains it threw up at.
    velocity: Vec3,
    /// A share of a grain carried over to the next update.
    owed: f32,
}

/// One grain of dust, powder, spray or mud.
#[derive(Clone, Copy, Debug)]
struct Grain {
    position: Vec3,
    /// Its own velocity, from how it was thrown, and the wheel whose wake
    /// carries it (`Look::carry` of that wheel's speed now).
    velocity: Vec3,
    wheel: InstanceId,
    age: f32,
    life: f32,
    size: f32,
    look: Look,
    turn: f32,
}

/// Every wheel's dust and spray, and the wheels being followed.
#[derive(Debug)]
pub(crate) struct WheelSpray {
    on: bool,
    /// Each tracked VehicleWheel: `(wheel_id, wheel_part_id, radius, parent_id)`,
    /// and what the list was read from (the world's identity and the Workspace's
    /// structure version).
    wheels: Vec<(InstanceId, InstanceId, f32, Option<InstanceId>)>,
    read_from: Option<(u64, u64)>,
    seen: FxHashMap<InstanceId, Seen>,
    /// Which wheels the next update looks at first, when there are more
    /// than [`WHEELS_AN_UPDATE`].
    cursor: usize,
    clock: f64,
    grains: Vec<Grain>,
    random: Random,
}

impl Default for WheelSpray {
    fn default() -> Self {
        Self {
            on: true,
            wheels: Vec::new(),
            read_from: None,
            seen: FxHashMap::default(),
            cursor: 0,
            clock: 0.0,
            grains: Vec::new(),
            random: Random(0x0D57_C10D_5EED_7A11),
        }
    }
}

impl WheelSpray {
    pub(crate) fn set_on(&mut self, on: bool) {
        self.on = on;
        if !on {
            self.clear();
        }
    }

    pub(crate) fn clear(&mut self) {
        self.grains.clear();
        self.seen.clear();
        self.read_from = None;
    }

    pub(crate) fn count(&self) -> usize {
        self.grains.len()
    }

    /// Moves the grains on by `seconds`, and throws up new ones under each
    /// wheel rolling over the ground (found by `surfaces`) fast enough.
    pub(crate) fn update(&mut self, world: &World, seconds: f32, surfaces: &mut Surfaces) {
        if !self.on {
            return;
        }
        let wind = global_wind(world);
        let gravity = world
            .get(world.workspace())
            .and_then(|workspace| workspace.property("Gravity"))
            .and_then(Value::as_number)
            .map_or(196.2, |g| g as f32)
            // A grain is small against a unit: gravity on a 0.28 m unit.
            * 0.15;
        let seen = &self.seen;
        self.grains.retain_mut(|grain| {
            grain.age += seconds;
            let look = &grain.look;
            grain.velocity *= (-look.drag * seconds).exp();
            grain.velocity.y -= gravity * look.fall * seconds;
            // The wake goes as fast as the wheel goes now, and lets go of
            // the grain as the air slows it: a truck stopping leaves its
            // cloud behind it. Until 2026-12-21 a grain kept the share of
            // the wheel's speed it was thrown with, so a stopping truck's
            // cloud rolled on over it and hid it for 3 seconds (the
            // showcase's PC re-shoot).
            let wake = seen.get(&grain.wheel).map_or(Vec3::ZERO, |wheel| {
                wheel.velocity * look.carry * (-look.drag * grain.age).exp()
            });
            grain.position += (grain.velocity + wake + wind * look.blown) * seconds;
            grain.age < grain.life
        });
        self.clock += f64::from(seconds);
        if seconds <= 0.0 {
            return;
        }
        let key = (
            world.identity(),
            world.structure_version_of(world.workspace()),
        );
        if self.read_from != Some(key) {
            self.read_from = Some(key);
            self.wheels = wheel_parts(world);
            self.seen
                .retain(|id, _| self.wheels.iter().any(|(_, p, ..)| p == id));
        }
        if self.wheels.is_empty() {
            return;
        }
        // The wheels to look at this update, and where each is now.
        let count = self.wheels.len().min(WHEELS_AN_UPDATE);
        let mut rolling = Vec::with_capacity(count);
        for step in 0..count {
            let (wheel_id, part, radius, holder) =
                self.wheels[(self.cursor + step) % self.wheels.len()];
            let Some(position) = world
                .get(part)
                .and_then(|instance| instance.property("Position"))
                .and_then(Value::as_vector3)
                .map(|p| Vec3::new(p.x, p.y, p.z))
                .filter(|p| p.is_finite())
            else {
                continue;
            };
            let now = Seen {
                position,
                at: self.clock,
                velocity: Vec3::ZERO,
                owed: 0.0,
            };
            let Some(was) = self.seen.insert(part, now) else {
                continue;
            };
            let elapsed = (self.clock - was.at) as f32;
            let moved = position - was.position;
            if elapsed <= 0.0 || moved.length() > TELEPORT {
                continue;
            }
            let velocity = moved / elapsed;
            let along = Vec3::new(velocity.x, 0.0, velocity.z);
            let speed = along.length();
            if let Some(seen) = self.seen.get_mut(&part) {
                seen.velocity = along;
                seen.owed = was.owed;
            }
            if speed < LEAST_SPEED {
                continue;
            }
            let intensity = world
                .get(wheel_id)
                .and_then(|instance| instance.property("DustIntensity"))
                .and_then(Value::as_number)
                .map_or(1.0, |v| (v as f32).clamp(0.0, 3.0));
            if !intensity.is_finite() || intensity <= 1e-4 {
                continue;
            }
            // Which side of its car it's on, for throwing out that way.
            let middle = holder.and_then(|holder| {
                world
                    .get(holder)?
                    .property("Position")
                    .and_then(Value::as_vector3)
                    .map(|p| Vec3::new(p.x, p.y, p.z))
            });
            rolling.push((
                part, radius, position, velocity, speed, elapsed, middle, intensity,
            ));
        }
        self.cursor = (self.cursor + count) % self.wheels.len();
        if rolling.is_empty() {
            return;
        }
        let paths: Vec<(Vector3, Vector3)> = rolling
            .iter()
            .map(|&(_, radius, at, ..)| {
                let to = at - Vec3::Y * radius * CONTACT;
                (
                    Vector3::new(at.x, at.y, at.z),
                    Vector3::new(to.x, to.y, to.z),
                )
            })
            .collect();
        // Each ray passes the wheel's own part by.
        let mut hits = Vec::with_capacity(rolling.len());
        for (wheel, path) in rolling.iter().zip(&paths) {
            hits.push(
                surfaces(Some(wheel.0), std::slice::from_ref(path))
                    .pop()
                    .flatten(),
            );
        }
        let target = WeatherTarget::of(world);
        let boxed = !weather_volumes(world).is_empty();
        for (&(part, radius, _, velocity, speed, elapsed, middle, intensity), hit) in
            rolling.iter().zip(hits)
        {
            let Some(hit) = hit else {
                continue;
            };
            let ground = hit.part.map_or_else(
                || vec![(Surface::Concrete, 1.0)],
                |on| axcenity_terrain::surfaces::ground_surfaces(world, on, hit.position),
            );
            let surface = ground
                .iter()
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map_or(Surface::Concrete, |(surface, _)| *surface);
            let (wetness, snow) = if boxed {
                let here = weather_at(world, &target, hit.position);
                (
                    here.wetness,
                    here.snow * (here.snow_thickness / SNOW_DEEP).min(1.0),
                )
            } else {
                let [open, _] = target.snow_shares;
                (
                    target.wetness,
                    target.cover * (target.snow_thickness * open / SNOW_DEEP).min(1.0),
                )
            };
            let Some(thrown) = thrown_by(surface, wetness, snow) else {
                continue;
            };
            let mut look = thrown.look(surface);
            if look.smoke {
                look.opacity = (look.opacity * intensity.powf(0.55)).min(0.85);
                look.size *= 0.85 + 0.15 * intensity.min(2.0);
            }
            let fast = ((speed - LEAST_SPEED) / (FULL_SPEED - LEAST_SPEED)).clamp(0.0, MOST_SHARE);
            // A soaked spray is a heavier one; a dusty wheel in the wet
            // throws up less.
            let much = match thrown {
                Thrown::Spray => wetness,
                Thrown::Dust => 1.0 - wetness / WET_FROM,
                _ => 1.0,
            } * intensity;
            let owed = self.seen.get(&part).map_or(0.0, |seen| seen.owed);
            let wanted = owed + look.rate * fast * much * elapsed;
            let grains = wanted.floor();
            if let Some(seen) = self.seen.get_mut(&part) {
                seen.owed = (wanted - grains).min(1.0);
            }
            let at = Vec3::new(hit.position.x, hit.position.y, hit.position.z);
            let back = -Vec3::new(velocity.x, 0.0, velocity.z) / speed;
            let side = Vec3::new(-back.z, 0.0, back.x);
            // Out from the car's middle: +1 on this side, -1 on the other,
            // 0 if centered or unknown (avoid `0.0f32.signum() == 1.0`).
            let outward = middle.map_or(0.0, |middle| {
                let across = (at - middle).dot(side);
                if across.abs() < 0.1 {
                    0.0
                } else {
                    across.signum()
                }
            });
            for _ in 0..grains as usize {
                let r = &mut self.random;
                // Keep dust starting clear of the wheel arch and chassis so
                // plumes billow outward behind the fenders instead of phasing
                // up through the vehicle body or pickup bed.
                let spread = (r.next() - 0.5) * radius * 0.6 + outward * radius * 0.45;
                let behind = radius * (0.75 + 0.55 * r.next());
                let thrown_up = look.rise * fast.max(0.3) * (0.4 + 0.6 * r.next());
                let out = if outward.abs() > 0.5 && look.out > 0.0 {
                    outward * look.out * look.rise * (0.25 + 0.75 * r.next())
                } else {
                    (r.next() - 0.5) * 2.0 * look.rise * 0.4
                        + outward * look.out * look.rise * r.next()
                };
                let life = look.life * (0.7 + 0.6 * r.next());
                let size = look.size * radius.sqrt() * (0.7 + 0.6 * r.next());
                let turn = r.next() * 360.0;
                self.grains.push(Grain {
                    position: at + side * spread + back * behind + Vec3::Y * 0.05,
                    velocity: side * out + Vec3::Y * thrown_up,
                    wheel: part,
                    age: 0.0,
                    life,
                    size,
                    look,
                    turn,
                });
            }
        }
        // Past the most, the oldest go: until 2026-12-21 new grains were
        // refused, so a big cloud lost its newest puffs, the ones by the
        // wheels and in a chasing camera's view.
        let over = self.grains.len().saturating_sub(MOST_GRAINS);
        self.grains.drain(..over);
    }

    /// The dust, powder, spray and mud to draw now.
    pub(crate) fn sprites(&self) -> impl Iterator<Item = Sprite> + '_ {
        let smoke = built_in(ParticleType::Smoke);
        let grain = built_in(ParticleType::Circle);
        self.grains.iter().map(move |g| {
            let t = (g.age / g.life).clamp(0.0, 1.0);
            let look = &g.look;
            // Clouds swell, thin out and fade; clods hold until they land.
            let (size, opacity) = if look.smoke {
                let swell = 1.0 + (look.grow - 1.0) * (1.0 - (1.0 - t).powi(look.swell));
                // In over the first tenth, so a cloud doesn't pop in.
                let fade_in = (t / 0.1).min(1.0);
                (g.size * swell, look.opacity * fade_in * (1.0 - t).powf(1.4))
            } else {
                (g.size, look.opacity * (1.0 - t.powi(4)))
            };
            Sprite {
                position: g.position,
                size,
                rotation_degrees: g.turn,
                color: look.color,
                opacity,
                brightness: 1.0,
                light_emission: 0.0,
                light_influence: 1.0,
                texture: Some(if look.smoke {
                    smoke.clone()
                } else {
                    grain.clone()
                }),
                frame: None,
            }
        })
    }
}

/// Each VehicleWheel in the Workspace, with its `WheelPart`, `Radius`, and
/// what it's parented to (its car's chassis, usually).
fn wheel_parts(world: &World) -> Vec<(InstanceId, InstanceId, f32, Option<InstanceId>)> {
    world
        .all_below(world.workspace(), |class| class == ClassName::VehicleWheel)
        .into_iter()
        .filter_map(|wheel| {
            let instance = world.get(wheel)?;
            let part = instance
                .property("WheelPart")
                .and_then(Value::as_instance)?;
            world.get(part)?;
            let radius = instance
                .property("Radius")
                .and_then(Value::as_number)
                .map(|r| r as f32)
                .filter(|r| r.is_finite() && *r > 0.0)
                .unwrap_or(1.0);
            Some((wheel, part, radius, instance.parent()))
        })
        .collect()
}
