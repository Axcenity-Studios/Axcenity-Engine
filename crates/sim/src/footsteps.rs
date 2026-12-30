//! Characters' footstep sounds: each time a foot lands, what it lands on
//! and the weather there decide what is heard, blended in layers
//! ([`axcenity_core::sound::footsteps`]), played at the foot as
//! [`SoundAction::PlayAt`]s that the host's audio plays next frame.
//!
//! A foot lands when its bone comes back down to the lowest it has been
//! over the character's feet after lifting: a skinned body's foot sockets
//! (Attachments whose `Bone` is `LeftFoot` and `RightFoot`, which the
//! Animators pose), so steps keep time with the walk. A character with no
//! posed feet, or whose feet don't lift as it walks, steps every stride
//! instead. Landing from a jump or fall is a step of both feet.
//!
//! Only a character that is really going somewhere steps: its pace is how
//! far it is from where it was a moment ago ([`PACE_TIME`]), so a body
//! that shakes on the spot isn't walking, and a stride is counted only
//! while it keeps moving. Standing, turning on the spot and short nudges
//! that don't lift a foot are silent (Paul, 2026-12-25: footsteps heard at
//! random, not when he moved).
//!
//! Each step casts one ray down for the ground (and one up for a roof when
//! it's wet or snowy), so a character standing still costs a look at its
//! sockets. Steps out of earshot of the camera aren't played.

use std::collections::HashMap;

use axcenity_assets::Assets;
use axcenity_character::Controllers;
use axcenity_core::sound::SoundAction;
use axcenity_core::sound::footsteps::{self, Bank, Gait, StepWeather, Surface};
use axcenity_core::weather::{WeatherTarget, weather_at};
use axcenity_core::{ClassName, Instance, InstanceId, Value, Vector3, World};
use axcenity_physics::{QueryParams, RayHit, raycast};
use glam::{EulerRot, Quat, Vec3};

/// Steps further than this from the camera (units) aren't played.
pub const EARSHOT: f32 = 100.0;
/// Full loudness within this many units of the camera, silent from the second.
const DISTANCES: (f32, f32) = (8.0, EARSHOT);
/// A foot is lifted once it's this share of the body's height over the
/// lowest it has been, and lands when it stops coming down within the
/// second share (2026-12-26: it landed once back within a fixed band, but
/// a slow walk's foot swings down for longer, and met the band 0.15 s
/// before it touched the ground; where it stops is where it lands, at any
/// pace).
const LIFTED: f32 = 0.05;
const LANDED: f32 = 0.05;
/// The lowest a foot has been rises by this share of the body's height a
/// second, so it follows the character onto a crouch or a slope. Slowly:
/// the brisk walk's heel rises through the stance before its low swing,
/// and at 0.08 the lowest followed it up so far that no foot ever lifted
/// (its steps were made up by stride, every 0.8 s; 2026-12-30).
const LOWEST_RISE: f32 = 0.02;
/// A foot coming down slower than this share of the body's height a second
/// has stopped: on the ground it still sinks a little as the body rides
/// over it, and waiting for that to end heard the default walk's steps up
/// to 0.3 s late, unevenly (2026-12-30).
const SETTLED: f32 = 0.1;
/// Slower than this (units a second across the ground) a landing foot is
/// shuffling, not stepping.
const MOVING: f32 = 1.5;
/// Pace is measured over about this many seconds: the body's place is
/// eased toward where it is over this time, and how far behind the eased
/// place is, over this time, is the pace. A steady walk's pace is its
/// speed; a body jittering on the spot has almost none.
const PACE_TIME: f32 = 0.1;
/// The least time between two steps of one foot, in seconds.
const FOOT_GAP: f32 = 0.18;
/// A stride, as a share of the body's height: how far a character without
/// posed feet walks between steps, and (times [`STRIDES_UNHEARD`]) how far
/// one with them walks without a step before one is made up.
const STRIDE: f32 = 0.4;
const STRIDES_UNHEARD: f32 = 2.0;
/// Posed feet that haven't lifted for this many seconds of moving aren't
/// walking (a pose with no walk in it), so its steps are made up by
/// stride. Feet that lift are heard only as they land: a run's stride is
/// longer than [`STRIDES_UNHEARD`], and a made-up step between two
/// landings sounded like galloping (2026-12-24). Time standing doesn't
/// count: it made a step up the moment a character set off again, before
/// its feet had moved (2026-12-25).
const FEET_STILL: f32 = 1.0;
/// Moving further than this in a frame is being put somewhere: no steps.
const TELEPORT: f32 = 20.0;
/// How loud a landing is next to a step.
const LANDING: f32 = 1.25;

/// The footsteps of a game: each character's feet, the weather as it eases,
/// and the sounds to play.
#[derive(Debug, Default)]
pub struct Footsteps {
    /// By controller.
    walkers: HashMap<InstanceId, Walker>,
    actions: Vec<SoundAction>,
    /// The weather eased toward the world's over its `TransitionTime`, as
    /// the host's drawing does (`scene`'s `WeatherState`). `None` until the
    /// first step, which takes it as it is.
    weather: Option<WeatherTarget>,
    /// A small random number generator's state, for takes and their pitch.
    seed: u32,
    /// The take each set played last, so none plays twice running.
    last_take: HashMap<Bank, usize>,
    frame: u64,
    /// Steps heard so far (each may be several layers), for tests and stats.
    steps: u64,
}

/// One character's feet.
#[derive(Debug)]
struct Walker {
    feet: Option<Feet>,
    /// The structure version `feet` was found at.
    structure: u64,
    seen: u64,
    /// Each foot's height over the bottom of the body when lowest, whether
    /// it's lifted since it last landed, and seconds since it last stepped.
    lowest: [Option<f32>; 2],
    lifted: [bool; 2],
    since: [f32; 2],
    /// Each foot's height over the bottom of the body last frame, and
    /// whether it's coming down since it lifted.
    last: [Option<f32>; 2],
    falling: [bool; 2],
    /// Seconds of moving since either posed foot last lifted.
    still: f32,
    /// Where the body's middle was last frame, level.
    root: Option<Vec3>,
    /// That place eased over [`PACE_TIME`], for the pace.
    trail: Vec3,
    /// How far it has walked since its last step, while it kept moving,
    /// and which foot is next when steps are by stride.
    walked: f32,
    left_next: bool,
    airborne: bool,
}

impl Default for Walker {
    fn default() -> Self {
        Self {
            feet: None,
            structure: u64::MAX,
            seen: 0,
            lowest: [None; 2],
            lifted: [false; 2],
            since: [f32::MAX; 2],
            last: [None; 2],
            falling: [false; 2],
            still: 0.0,
            root: None,
            trail: Vec3::ZERO,
            walked: 0.0,
            left_next: true,
            airborne: false,
        }
    }
}

/// Where a character's body and feet are.
#[derive(Clone, Copy, Debug)]
struct Feet {
    /// The part whose box is the body (its `HumanoidRootPart`, else the
    /// part with the foot sockets, else its first part).
    root: InstanceId,
    /// A skinned body and its two foot sockets, when it has them.
    sockets: Option<(InstanceId, [InstanceId; 2])>,
}

/// A part's place, turn and size.
#[derive(Clone, Copy, Debug)]
struct Placed {
    centre: Vec3,
    turn: Quat,
    size: Vec3,
}

impl Placed {
    fn of(instance: &Instance) -> Option<Placed> {
        let vector = |name| {
            let v = instance.property(name).and_then(Value::as_vector3)?;
            Some(Vec3::new(v.x, v.y, v.z))
        };
        let centre = vector("Position")?;
        let size = vector("Size")?;
        let turn = vector("Orientation").map_or(Quat::IDENTITY, |degrees| {
            let [x, y, z] = degrees.to_array().map(f32::to_radians);
            Quat::from_euler(EulerRot::YXZ, y, x, z)
        });
        (centre.is_finite() && size.is_finite()).then_some(Placed { centre, turn, size })
    }
}

/// A step to sound: where the foot came down, and how.
struct Step {
    model: InstanceId,
    controller: InstanceId,
    foot: Vec3,
    height: f32,
    speed: f32,
    landing: bool,
}

impl Footsteps {
    /// Finds the feet that landed since the last step and queues their
    /// sounds. `listener` is the camera (steps out of earshot of it are
    /// skipped; `None` hears them all). Does nothing while
    /// `SoundService.Footsteps` is off.
    pub fn step(
        &mut self,
        world: &World,
        assets: &Assets,
        characters: &Controllers,
        listener: Option<Vector3>,
        seconds: f32,
    ) {
        self.frame += 1;
        let service = world.get(world.sound_service());
        let on = service
            .and_then(|service| service.property("Footsteps"))
            .is_none_or(|value| *value != Value::Bool(false));
        if !on {
            self.walkers.clear();
            return;
        }
        self.ease_weather(world, seconds);
        let seconds = seconds.max(0.0);
        let structure = world.structure_version();
        let mut steps = Vec::new();
        for controller in world.all_below(world.workspace(), ClassName::is_character_controller) {
            let Some(model) = world.get(controller).and_then(Instance::parent) else {
                continue;
            };
            let silent = world
                .get(model)
                .and_then(|model| model.attribute("Footsteps"))
                .is_some_and(|value| *value == Value::Bool(false));
            if silent {
                continue;
            }
            let walker = self.walkers.entry(controller).or_default();
            walker.seen = self.frame;
            if walker.structure != structure {
                walker.feet = find_feet(world, model);
                walker.structure = structure;
            }
            let Some(feet) = walker.feet else {
                continue;
            };
            walker.walk(
                world, characters, model, controller, feet, seconds, &mut steps,
            );
        }
        let frame = self.frame;
        self.walkers.retain(|_, walker| walker.seen == frame);
        for step in steps {
            let heard = listener
                .is_none_or(|at| step.foot.distance(Vec3::new(at.x, at.y, at.z)) <= EARSHOT);
            if heard {
                self.sound(world, assets, characters, &step);
            }
        }
    }

    /// The sounds queued since the last call, for the host's audio.
    pub fn take_actions(&mut self) -> Vec<SoundAction> {
        std::mem::take(&mut self.actions)
    }

    /// Steps heard so far.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Eases the weather toward the world's by `seconds`.
    fn ease_weather(&mut self, world: &World, seconds: f32) {
        let target = WeatherTarget::of(world);
        let eased = match self.weather {
            None => target,
            Some(now) => {
                let step = if target.transition > 0.0 {
                    seconds / target.transition
                } else {
                    1.0
                };
                let toward = |from: f32, to: f32| from + (to - from).clamp(-step, step);
                WeatherTarget {
                    rain: toward(now.rain, target.rain),
                    snowfall: toward(now.snowfall, target.snowfall),
                    wetness: toward(now.wetness, target.wetness),
                    cover: toward(now.cover, target.cover),
                    snow_thickness: toward(now.snow_thickness, target.snow_thickness),
                    ..target
                }
            }
        };
        self.weather = Some(eased);
    }

    /// Queues the layers of one step.
    fn sound(&mut self, world: &World, assets: &Assets, characters: &Controllers, step: &Step) {
        let reach = 0.5 * step.height;
        let skip = [step.model];
        let origin = step.foot + Vec3::Y * (0.2 * step.height);
        let Some(ground) = cast(
            world,
            assets,
            origin,
            Vec3::NEG_Y * (reach + 0.2 * step.height),
            &skip,
            false,
        ) else {
            return;
        };
        let at = vec3(ground.position);
        let surfaces = ground_surfaces(world, &ground);
        let weather = self.weather_at(world, assets, &ground, step, &skip);
        let controller = world.get(step.controller);
        let walk_speed = controller
            .and_then(|c| c.property("WalkSpeed"))
            .and_then(Value::as_number)
            .filter(|speed| speed.is_finite() && *speed > 0.0)
            .unwrap_or(16.0) as f32;
        let gait = Gait {
            speed: if step.landing {
                walk_speed * 2.0
            } else {
                step.speed
            },
            walk_speed,
            crouched: characters.crouched(step.controller),
        };
        let service = world.get(world.sound_service());
        let number = |instance: Option<&Instance>, name: &str, attribute: bool| {
            let value = instance.and_then(|i| {
                if attribute {
                    i.attribute(name)
                } else {
                    i.property(name)
                }
            });
            value
                .and_then(Value::as_number)
                .filter(|n| n.is_finite())
                .map_or(1.0, |n| n.max(0.0))
        };
        let loudness = number(service, "FootstepVolume", false)
            * number(world.get(step.model), "FootstepVolume", true)
            * if step.landing {
                f64::from(LANDING)
            } else {
                1.0
            };
        if loudness <= 0.0 {
            return;
        }
        let group = footstep_group(world);
        let custom = custom_banks(world);
        self.steps += 1;
        for layer in footsteps::layers(&surfaces, weather, gait) {
            let takes = custom
                .get(&layer.bank)
                .cloned()
                .unwrap_or_else(|| layer.bank.built_in());
            if takes.is_empty() {
                continue;
            }
            let take = self.pick(layer.bank, takes.len());
            let volume =
                f64::from(layer.volume) * loudness * f64::from(0.85 + 0.15 * self.random());
            let speed = f64::from(layer.speed) * f64::from(0.95 + 0.1 * self.random());
            self.actions.push(SoundAction::PlayAt {
                sound_id: takes[take].clone(),
                position: Vector3::new(at.x, at.y, at.z),
                volume,
                speed,
                min_distance: DISTANCES.0,
                max_distance: DISTANCES.1,
                group,
                walls: 0.0,
                struck: Some(ground.instance),
                reverb: None,
            });
        }
    }

    /// The weather where a foot came down on `ground`: the eased weather
    /// with the WeatherVolumes there ([`weather_at`]), no snow on what
    /// doesn't face up, none of either under a roof and less under a
    /// tree's crown, and the water the foot is in.
    fn weather_at(
        &self,
        world: &World,
        assets: &Assets,
        ground: &RayHit,
        step: &Step,
        skip: &[InstanceId],
    ) -> StepWeather {
        let at = ground.position;
        let target = self.weather.unwrap_or_default();
        let here = weather_at(world, &target, at);
        let facing_up = smoothstep(0.5, 0.85, ground.normal.y);
        let mut weather = StepWeather {
            wetness: here.wetness,
            snow: here.snow * facing_up,
            snow_thickness: here.snow_thickness,
            rain: here.rain,
            water_depth: 0.0,
        };
        if weather.wetness > 0.0 || weather.snow > 0.0 {
            // A roof over the step keeps it dry; a crown, only partly.
            let above = vec3(at) + Vec3::Y * (1.1 * step.height);
            if let Some(roof) = cast(world, assets, above, Vec3::Y * 256.0, skip, true) {
                if roof.plant.is_some() {
                    weather.wetness *= 0.6;
                    weather.snow *= 0.35;
                    weather.rain *= 0.4;
                } else {
                    weather = StepWeather::default();
                }
            }
        }
        let probe = Vector3::new(at.x, at.y + 0.01, at.z);
        if let Some(water) = axcenity_core::water::water_at(world, probe) {
            weather.water_depth = water.depth;
        }
        weather
    }

    /// A take of `count` from `bank`, never the one it played last.
    fn pick(&mut self, bank: Bank, count: usize) -> usize {
        let last = self.last_take.get(&bank).copied();
        let mut take = (self.random() * count as f32) as usize % count;
        if count > 1 && Some(take) == last {
            take = (take + 1) % count;
        }
        self.last_take.insert(bank, take);
        take
    }

    /// A number from 0 to 1 (xorshift).
    fn random(&mut self) -> f32 {
        if self.seed == 0 {
            self.seed = 0x9E37_79B9;
        }
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
}

impl Walker {
    /// Moves the walker on a frame and adds the steps its feet took.
    #[allow(clippy::too_many_arguments)]
    fn walk(
        &mut self,
        world: &World,
        characters: &Controllers,
        model: InstanceId,
        controller: InstanceId,
        feet: Feet,
        seconds: f32,
        steps: &mut Vec<Step>,
    ) {
        let Some(root) = world.get(feet.root).and_then(Placed::of) else {
            return;
        };
        let height = root.size.y.max(0.5);
        let bottom = root.centre.y - 0.5 * root.size.y;
        let here = level(root.centre);
        let moved = self.root.map_or(0.0, |was| here.distance(was));
        let first = self.root.is_none();
        self.root = Some(here);
        if first || moved > TELEPORT {
            self.trail = here;
            self.walked = 0.0;
            self.still = 0.0;
            return;
        }
        let speed = self.pace(here, seconds);
        // Going somewhere, and still going this frame: a character stops
        // at once, and its feet settling into a stand aren't steps.
        let moving = speed >= MOVING && moved >= MOVING * seconds;
        for since in &mut self.since {
            *since += seconds;
        }
        if !moving {
            // Standing or shuffling on the spot: what it walked before it
            // stopped isn't a stride toward the next step.
            self.walked = 0.0;
            self.still = 0.0;
        } else {
            self.still += seconds;
        }
        let in_air = characters.in_air(controller).is_some();
        if in_air || characters.swimming(controller) || characters.climbing(controller) {
            self.airborne = in_air;
            self.walked = 0.0;
            self.lifted = [false; 2];
            return;
        }
        let step = |foot: Vec3, landing: bool| Step {
            model,
            controller,
            foot,
            height,
            speed,
            landing,
        };
        if std::mem::take(&mut self.airborne) {
            // Landed: both feet at once.
            steps.push(step(Vec3::new(root.centre.x, bottom, root.centre.z), true));
            self.since = [0.0; 2];
            self.walked = 0.0;
            return;
        }
        if moving {
            self.walked += moved;
        }

        let posed = feet.sockets.and_then(|(body, sockets)| {
            let body = world.get(body).and_then(Placed::of)?;
            let place = |socket: InstanceId| {
                let at = world.get(socket)?.property("Position")?.as_vector3()?;
                let place = body.centre + body.turn * Vec3::new(at.x, at.y, at.z);
                place.is_finite().then_some(place)
            };
            Some([place(sockets[0])?, place(sockets[1])?])
        });
        if let Some(posed) = posed {
            for (side, foot) in posed.into_iter().enumerate() {
                let over = foot.y - bottom;
                let lowest = self.lowest[side].map_or(over, |lowest| {
                    (lowest + LOWEST_RISE * height * seconds).min(over)
                });
                self.lowest[side] = Some(lowest);
                let up = over - lowest;
                // Coming down this frame, as against last frame's height,
                // faster than a foot settling on the ground.
                let coming_down =
                    self.last[side].is_some_and(|last| last - over > SETTLED * height * seconds);
                self.last[side] = Some(over);
                if up > LIFTED * height {
                    self.lifted[side] = true;
                    self.still = 0.0;
                }
                if self.lifted[side] && coming_down {
                    self.falling[side] = true;
                } else if self.falling[side] && up <= LANDED * height {
                    // It came down and stopped near the ground: landed.
                    self.falling[side] = false;
                    self.lifted[side] = false;
                    if moving && self.since[side] >= FOOT_GAP {
                        steps.push(step(foot, false));
                        self.since[side] = 0.0;
                        self.walked = 0.0;
                        self.left_next = side == 1;
                    }
                }
            }
        }
        // No posed feet, or feet that haven't lifted for a while as it
        // walks: a step each stride. Feet that lift step as they land.
        let feet_walk = posed.is_some() && self.still < FEET_STILL;
        let stride = STRIDE
            * height
            * if posed.is_some() {
                STRIDES_UNHEARD
            } else {
                1.0
            };
        if self.walked >= stride && !feet_walk {
            let side = if self.left_next { -1.0 } else { 1.0 };
            let foot = Vec3::new(root.centre.x, bottom, root.centre.z)
                + root.turn * Vec3::X * (side * 0.12 * height);
            steps.push(step(foot, false));
            self.walked = 0.0;
            self.left_next = !self.left_next;
        }
    }

    /// How fast the body at `here` is going across the ground, over about
    /// [`PACE_TIME`]: how far it is ahead of its eased place. Frame rate
    /// doesn't change it, and moving back and forth on the spot nets out.
    fn pace(&mut self, here: Vec3, seconds: f32) -> f32 {
        if seconds <= 0.0 {
            return 0.0;
        }
        let ease = 1.0 - (-seconds / PACE_TIME).exp();
        self.trail += (here - self.trail) * ease;
        // A steady speed v leaves the eased place v·T·(1 - ease)/ease
        // behind after each frame's easing (T a frame): dividing by that
        // gives v back at any frame rate.
        let lag = seconds * (1.0 - ease) / ease;
        here.distance(self.trail) / lag.max(1e-6)
    }
}

/// Which of a character's parts say where its body and feet are.
fn find_feet(world: &World, model: InstanceId) -> Option<Feet> {
    let children = world.get(model)?.children();
    let parts: Vec<InstanceId> = children
        .iter()
        .copied()
        .filter(|&id| world.get(id).is_some_and(|i| i.class().is_base_part()))
        .collect();
    let sockets = parts.iter().find_map(|&part| {
        let socket = |bone: &str| {
            world.get(part)?.children().iter().copied().find(|&id| {
                world.get(id).is_some_and(|socket| {
                    socket.class() == ClassName::Attachment
                        && socket
                            .attribute("Bone")
                            .and_then(Value::as_str)
                            .is_some_and(|name| name.eq_ignore_ascii_case(bone))
                })
            })
        };
        Some((part, [socket("LeftFoot")?, socket("RightFoot")?]))
    });
    let root = parts
        .iter()
        .copied()
        .find(|&id| {
            world
                .get(id)
                .is_some_and(|i| i.name() == "HumanoidRootPart")
        })
        .or(sockets.map(|(body, _)| body))
        .or(parts.first().copied())?;
    Some(Feet { root, sockets })
}

/// The first solid thing along a ray, passing by `skip` and what's inside it;
/// with `crowns`, a Terrain's trees' crowns too (a roof of leaves).
fn cast(
    world: &World,
    assets: &Assets,
    origin: Vec3,
    direction: Vec3,
    skip: &[InstanceId],
    crowns: bool,
) -> Option<RayHit> {
    let params = QueryParams {
        filter: skip.to_vec(),
        respect_can_collide: true,
        crowns,
        ..QueryParams::default()
    };
    raycast(
        world,
        assets,
        Vector3::new(origin.x, origin.y, origin.z),
        Vector3::new(direction.x, direction.y, direction.z),
        &params,
    )
}

/// What the ground a ray found is, as shares of surfaces
/// ([`axcenity_terrain::surfaces::ground_surfaces`]).
fn ground_surfaces(world: &World, hit: &RayHit) -> Vec<(Surface, f32)> {
    axcenity_terrain::surfaces::ground_surfaces(world, hit.instance, hit.position)
}

/// The SoundGroup named `Footsteps` in SoundService, if there is one.
fn footstep_group(world: &World) -> Option<InstanceId> {
    world.descendants_iter(world.sound_service()).find(|&id| {
        world
            .get(id)
            .is_some_and(|i| i.class() == ClassName::SoundGroup && i.name() == "Footsteps")
    })
}

/// The takes a game gives its own: the `SoundId`s of the Sounds in
/// SoundService's `Footsteps` Folder, by the set each is named after.
fn custom_banks(world: &World) -> HashMap<Bank, Vec<String>> {
    let mut banks: HashMap<Bank, Vec<String>> = HashMap::new();
    let Some(service) = world.get(world.sound_service()) else {
        return banks;
    };
    let folder = service.children().iter().copied().find(|&id| {
        world
            .get(id)
            .is_some_and(|i| i.class() == ClassName::Folder && i.name() == "Footsteps")
    });
    let Some(folder) = folder.and_then(|id| world.get(id)) else {
        return banks;
    };
    for &child in folder.children() {
        let Some(sound) = world.get(child).filter(|i| i.class() == ClassName::Sound) else {
            continue;
        };
        let Some(bank) = Bank::from_name(sound.name()) else {
            continue;
        };
        if let Some(id) = sound
            .property("SoundId")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
        {
            banks.entry(bank).or_default().push(id.to_owned());
        }
    }
    banks
}

fn vec3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

fn level(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
