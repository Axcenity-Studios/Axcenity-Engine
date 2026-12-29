//! Splashes (advanced physics AP1e, `docs/architecture/water.md`): a part
//! or character that drops into water, or leaps out of it, throws up
//! droplets and a puff of foam where it crossed the surface. Seen from
//! how parts move, on each device that draws (the server draws nothing,
//! so it has none): parts moved by this device's physics, by its
//! character controller and by the network's smoothing all splash the
//! same. Cosmetic only: nothing here changes the world.
//!
//! What stands or floats in the water, through its surface, also sends
//! rings across it as it moves (Paul's showcase review, 2026-12-20: object
//! ripples, wakes, characters in water): one each time it has gone a
//! share of its width along the surface (a wading leg's ripples, a boat's
//! wake), or every half second while it bobs, and a bigger one where
//! something falls in. Drawn by the water's shader
//! (`render::WaterRipple`, water.wgsl's `water_ripples`).

use axcenity_core::water::WaterCache;
use axcenity_core::{ClassName, InstanceId, ParticleType, Value, Vector3, World};
use axcenity_render::glam::{Mat3, Vec3};
use axcenity_render::{Sprite, WATER_RIPPLE_LIFE, WaterRipple};
use rustc_hash::FxHashMap;

use super::wakes::Wakes;
use super::{Random, built_in};

/// Slower than this across the surface (units a second), nothing splashes.
pub(crate) const SPLASH_SPEED: f32 = 12.0;
/// Further than this between two looks is a teleport, not a dive: a part
/// falling from 100 units up goes about 3.3 a frame at 60 frames a second.
const TELEPORT: f32 = 10.0;
/// Most droplets and foam out at once, across every splash.
pub(crate) const MOST_DROPS: usize = 2048;
/// Parts not seen moving for this long are forgotten (seconds).
const FORGET_AFTER: f64 = 2.0;
/// The water's white, a little blue.
const SPRAY: [f32; 3] = [0.86, 0.93, 1.0];

/// Where a part was when last seen moving, and whether its bottom was in
/// water then; and where and when it last sent a ring across the water.
#[derive(Clone, Copy, Debug)]
struct Seen {
    position: Vector3,
    wet: bool,
    at: f64,
    rippled: Option<(Vector3, f64)>,
}

/// The most rings out at once (the shader draws the
/// `render::MAX_WATER_RIPPLES` nearest the camera).
pub(crate) const MOST_RIPPLES: usize = 256;
/// A ring each time something in the surface has moved this share of its
/// width along it (at least [`RIPPLE_STEP`] units), or every
/// [`BOB_SECONDS`] while it moves up and down faster than [`BOB_SPEED`].
const RIPPLE_SPACING: f32 = 0.4;
const RIPPLE_STEP: f32 = 0.25;
const BOB_SECONDS: f64 = 0.5;
const BOB_SPEED: f32 = 0.6;
/// Slower than this into the water (units a second), nothing falling in
/// sends a ring of its own.
const DROP_IN_SPEED: f32 = 2.0;

/// A ring spreading on the water.
#[derive(Clone, Copy, Debug)]
struct Ring {
    center: Vec3,
    born: f64,
    height: f32,
    size: f32,
}

/// One droplet or puff of foam.
#[derive(Clone, Copy, Debug)]
struct Drop {
    position: Vec3,
    velocity: Vec3,
    age: f32,
    life: f32,
    size: f32,
    /// Foam: a puff that spreads on the surface and fades, rather than a
    /// droplet that flies and falls.
    foam: bool,
}

/// Every splash's droplets, and what's needed to see the next.
#[derive(Debug)]
pub(crate) struct Splashes {
    on: bool,
    water: WaterCache,
    /// The world (its identity) and its `revision_version` at the last
    /// update: what moved since is looked at.
    read_from: Option<(u64, u64)>,
    parts: FxHashMap<InstanceId, Seen>,
    clock: f64,
    drops: Vec<Drop>,
    rings: Vec<Ring>,
    /// Boats' wakes, from the long parts through the surface.
    wakes: Wakes,
    random: Random,
}

impl Default for Splashes {
    fn default() -> Self {
        Self {
            on: true,
            water: WaterCache::default(),
            read_from: None,
            parts: FxHashMap::default(),
            clock: 0.0,
            drops: Vec::new(),
            rings: Vec::new(),
            wakes: Wakes::default(),
            random: Random(0x5EED_5A1A_D0D5_2D11),
        }
    }
}

impl Splashes {
    pub(crate) fn set_on(&mut self, on: bool) {
        self.on = on;
        if !on {
            self.clear();
        }
    }

    pub(crate) fn clear(&mut self) {
        self.drops.clear();
        self.rings.clear();
        self.wakes.clear();
        self.parts.clear();
        self.read_from = None;
    }

    pub(crate) fn count(&self) -> usize {
        self.drops.len()
    }

    /// Nothing out and no part followed.
    #[cfg(test)]
    pub(crate) fn is_idle(&self) -> bool {
        self.drops.is_empty()
            && self.parts.is_empty()
            && self.rings.is_empty()
            && self.wakes.count() == 0
    }

    /// Moves the droplets on by `seconds`, and splashes where a part that
    /// moved since the last call crossed a body of water's surface fast
    /// enough.
    pub(crate) fn update(&mut self, world: &World, seconds: f32) {
        if !self.on {
            return;
        }
        let gravity = world
            .get(world.workspace())
            .and_then(|workspace| workspace.property("Gravity"))
            .and_then(Value::as_number)
            .map_or(196.2, |g| g as f32);
        self.drops.retain_mut(|drop| {
            drop.age += seconds;
            if !drop.foam {
                drop.velocity.y -= gravity * seconds;
            }
            drop.position += drop.velocity * seconds;
            drop.age < drop.life
        });
        self.clock += f64::from(seconds);
        let clock = self.clock;
        self.rings
            .retain(|ring| clock - ring.born < f64::from(WATER_RIPPLE_LIFE));
        self.wakes.age(clock, seconds);
        let (water, _) = self.water.update(world);
        let now = (world.identity(), world.revision_version());
        let since = match self.read_from {
            Some((identity, version)) if identity == now.0 => version,
            _ => {
                self.read_from = Some(now);
                self.parts.clear();
                return;
            }
        };
        self.read_from = Some(now);
        if water.is_empty() {
            self.parts.clear();
            return;
        }
        // Too much moved to list: looked at again from the next frame.
        let Some(moved) = world.revised_since(since) else {
            self.parts.clear();
            return;
        };
        let mut splashes = Vec::new();
        let mut rings = Vec::new();
        for id in moved {
            let Some(instance) = world.get(id) else {
                continue;
            };
            if !instance.class().is_base_part() || instance.class() == ClassName::WaterVolume {
                continue;
            }
            let (Some(position), Some(size)) = (
                instance.property("Position").and_then(Value::as_vector3),
                instance.property("Size").and_then(Value::as_vector3),
            ) else {
                continue;
            };
            let bottom = Vector3::new(position.x, position.y - size.y.abs() * 0.5, position.z);
            let found = water.at(bottom);
            let wet = found.is_some();
            let seen = Seen {
                position,
                wet,
                at: self.clock,
                rippled: None,
            };
            let Some(was) = self.parts.insert(id, seen) else {
                continue;
            };
            // Listed again (it changed twice since): looked at already.
            if was.at == self.clock {
                if let Some(seen) = self.parts.get_mut(&id) {
                    *seen = was;
                }
                continue;
            }
            let elapsed = (self.clock - was.at) as f32;
            let (dx, dy, dz) = (
                position.x - was.position.x,
                position.y - was.position.y,
                position.z - was.position.z,
            );
            if elapsed <= 0.0 || (dx * dx + dy * dy + dz * dz).sqrt() > TELEPORT {
                continue;
            }
            // Through the surface: rings as it goes along or bobs, or a
            // boat's wake.
            let width = (size.x.abs() * size.z.abs()).sqrt().clamp(0.2, 8.0);
            let mut rippled = was.rippled;
            let through = found.filter(|found| position.y + size.y.abs() * 0.5 > found.surface);
            let rotation = || {
                let orientation = instance
                    .property("Orientation")
                    .and_then(Value::as_vector3)
                    .unwrap_or_default();
                Mat3::from_quat(crate::rotation_from_orientation(orientation))
            };
            if let Some(found) = through
                && Wakes::is_boat(size, rotation())
            {
                self.wakes
                    .saw(id, position, size, rotation(), found.surface, self.clock);
                rippled = None;
            } else if let Some(found) = through {
                // Counted from where it was first seen in the surface.
                let (from, then) = was.rippled.unwrap_or((was.position, was.at));
                let along = (position.x - from.x).hypot(position.z - from.z);
                let since = self.clock - then;
                let level = dx.hypot(dz) / elapsed;
                let bob = dy.abs() / elapsed;
                if along >= (width * RIPPLE_SPACING).max(RIPPLE_STEP)
                    || (bob > BOB_SPEED && since >= BOB_SECONDS)
                {
                    let speed = level.max(bob);
                    let height = (0.012 + 0.004 * speed).min(0.12) * width.sqrt();
                    rings.push(Ring {
                        center: Vec3::new(position.x, found.surface, position.z),
                        born: self.clock,
                        height: height.min(0.25),
                        size: width,
                    });
                    rippled = Some((position, self.clock));
                } else if rippled.is_none() {
                    rippled = Some((was.position, was.at));
                }
            } else {
                rippled = None;
            }
            if let Some(seen) = self.parts.get_mut(&id) {
                seen.rippled = rippled;
            }
            if was.wet == wet {
                continue;
            }
            let speed = dy.abs() / elapsed;
            // Falling in sends a ring of its own, splash or not.
            if wet
                && speed >= DROP_IN_SPEED
                && let Some(found) = found
            {
                rings.push(Ring {
                    center: Vec3::new(position.x, found.surface, position.z),
                    born: self.clock,
                    height: (0.006 * speed * width.sqrt()).clamp(0.03, 0.3),
                    size: width,
                });
                if let Some(seen) = self.parts.get_mut(&id) {
                    seen.rippled = Some((position, self.clock));
                }
            }
            if speed < SPLASH_SPEED {
                continue;
            }
            // Where it crossed: on the surface over where it is now, in
            // or just out.
            let surface = match found {
                Some(found) => found.surface,
                None => water
                    .at(Vector3::new(
                        position.x,
                        was.position.y - size.y.abs() * 0.5,
                        position.z,
                    ))
                    .map_or(bottom.y, |found| found.surface),
            };
            let width = size.x.abs().max(size.z.abs());
            // Out of the water throws up less.
            let strength = if wet { speed } else { speed * 0.4 };
            splashes.push((Vec3::new(position.x, surface, position.z), strength, width));
        }
        for (at, speed, width) in splashes {
            self.splash(at, speed, width);
        }
        self.rings.extend(rings);
        if self.rings.len() > MOST_RIPPLES {
            let over = self.rings.len() - MOST_RIPPLES;
            self.rings.drain(..over);
        }
        if self.parts.len() > 4096 || self.clock.fract() < f64::from(seconds) {
            let clock = self.clock;
            self.parts.retain(|_, seen| clock - seen.at < FORGET_AFTER);
        }
    }

    /// Droplets thrown up and out round `at` (on the surface), more and
    /// higher the faster and wider what crossed it, and puffs of foam.
    fn splash(&mut self, at: Vec3, speed: f32, width: f32) {
        let width = width.clamp(0.5, 12.0);
        let count = ((speed * width * 0.12) as usize).clamp(6, 64);
        let rise = (speed * 0.35).clamp(6.0, 45.0);
        let size = 0.12 * width.sqrt();
        for _ in 0..count {
            if self.drops.len() >= MOST_DROPS {
                return;
            }
            let angle = self.random.next() * std::f32::consts::TAU;
            let out = 0.3 + self.random.next() * 0.7;
            let (sin, cos) = angle.sin_cos();
            let spread = width * 0.5 * self.random.next().sqrt();
            self.drops.push(Drop {
                position: at + Vec3::new(cos * spread, 0.05, sin * spread),
                velocity: Vec3::new(
                    cos * out * rise * 0.35,
                    rise * (0.5 + 0.5 * self.random.next()),
                    sin * out * rise * 0.35,
                ),
                age: 0.0,
                life: 0.5 + 0.6 * self.random.next(),
                size: size * (0.6 + 0.8 * self.random.next()),
                foam: false,
            });
        }
        let puffs = (width as usize).clamp(2, 8);
        for _ in 0..puffs {
            if self.drops.len() >= MOST_DROPS {
                return;
            }
            let angle = self.random.next() * std::f32::consts::TAU;
            let (sin, cos) = angle.sin_cos();
            let spread = width * 0.35 * self.random.next();
            self.drops.push(Drop {
                position: at + Vec3::new(cos * spread, 0.1, sin * spread),
                velocity: Vec3::new(cos * width * 0.6, 0.0, sin * width * 0.6),
                age: 0.0,
                life: 0.8 + 0.4 * self.random.next(),
                size: width * (0.5 + 0.3 * self.random.next()),
                foam: true,
            });
        }
    }

    /// Every boat's wake now, for the water's shader.
    pub(crate) fn wakes(&self) -> impl Iterator<Item = axcenity_render::WaterWake> + '_ {
        self.wakes.wakes(self.clock)
    }

    /// How many boats' wakes are followed.
    pub(crate) fn wake_count(&self) -> usize {
        self.wakes.count()
    }

    /// How many rings are spreading on the water.
    pub(crate) fn ring_count(&self) -> usize {
        self.rings.len()
    }

    /// The rings on the water now, for its shader.
    pub(crate) fn ripples(&self) -> impl Iterator<Item = WaterRipple> + '_ {
        self.rings.iter().map(|ring| WaterRipple {
            center: ring.center,
            age: (self.clock - ring.born) as f32,
            height: ring.height,
            size: ring.size,
        })
    }

    /// The droplets and foam to draw now.
    pub(crate) fn sprites(&self) -> impl Iterator<Item = Sprite> + '_ {
        let drop = built_in(ParticleType::Circle);
        let foam = built_in(ParticleType::Smoke);
        self.drops.iter().map(move |d| {
            let t = (d.age / d.life).clamp(0.0, 1.0);
            let (texture, size, opacity) = if d.foam {
                (foam.clone(), d.size * (0.6 + 0.6 * t), 0.55 * (1.0 - t))
            } else {
                (drop.clone(), d.size, 0.9 * (1.0 - t * t))
            };
            Sprite {
                position: d.position,
                size,
                rotation_degrees: 0.0,
                color: SPRAY,
                opacity,
                brightness: 1.0,
                light_emission: 0.0,
                light_influence: 1.0,
                texture: Some(texture),
                frame: None,
            }
        })
    }
}
