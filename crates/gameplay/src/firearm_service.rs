//! `game:GetService("FirearmService")`: the engine's firearm physics
//! ([`crate::firearm`]) for scripts.
//!
//! - `GetCartridge(name)` and `GetCartridges()`: the loads it knows.
//! - `Simulate(spec)`: what one shot of a gun does: momentum, free recoil,
//!   the slide's cycle, the muzzle's flip and settle, the kick back.
//! - `CreateRecoil(spec)`: a `Recoil` that a weapon script fires and
//!   steps each frame and reads the gun's and camera's offsets from. Shots
//!   add up (the hands are a linear spring), so fast fire climbs.
//! - `Cast(origin, direction, cartridge, params?)`: flies a bullet with
//!   drag and real gravity through `workspace:Raycast` and returns the hit
//!   with its time, speed and energy. On the server, a bullet that hits a
//!   breakable part (one with a generated Fracture) breaks it as a hit with
//!   its energy would (destruction D3, [`break_hit`]).
//! - `PlayShot(folder, position, own?)`: plays a gunshot from a folder of
//!   layered Sounds (first person, near, mid, far) blended by the
//!   listener's distance; the host delays it by the sound's travel time
//!   and dulls it with distance through the air.
//!
//! A spec is a table in SI units: `{ Cartridge = "9x19mm", Mass = 0.905,
//! Barrel = 0.114, BoreHeight = 0.019, Action = "ShortRecoil", Hands =
//! "TwoHands" }`, with optional `SlideMass`, `BarrelMass`,
//! `SpringPreload`, `SpringFull`, `Travel`, `UnlockTravel`, `Velocity` and
//! `GasSlideShare`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use axcenity_core::sound::SoundAction;
use axcenity_core::{ClassName, InstanceId, Value as CoreValue, Vector3};
use axcenity_script::system::{self, GameSystem, LuaVector3, type_name};
use axcenity_script::{LuaInstance, Side, lent_world};
use mlua::{
    AnyUserData, FromLua, IntoLua, Lua, MetaMethod, ObjectLike, Table, UserData, UserDataFields,
    UserDataMethods, Value,
};

use crate::firearm::{
    Action, CARTRIDGES, Cartridge, Firearm, Flight, RESPONSE_SECONDS, Response, SPEED_OF_SOUND,
    Shooter, UNITS_PER_METRE, cartridge, pitch_spring, simulate,
};

/// The FirearmService system. Both sides have one.
#[derive(Default)]
pub struct FirearmService {
    seed: Rc<Cell<u64>>,
}

#[derive(Clone)]
struct LuaFirearmService {
    seed: Rc<Cell<u64>>,
}

impl GameSystem for FirearmService {
    fn services(&self) -> &'static [&'static str] {
        &["FirearmService"]
    }

    fn service(&self, lua: &Lua, _name: &str) -> mlua::Result<Value> {
        LuaFirearmService {
            seed: Rc::clone(&self.seed),
        }
        .into_lua(lua)
    }

    fn type_name(&self, data: &AnyUserData) -> Option<&'static str> {
        if data.is::<LuaRecoil>() {
            Some("Recoil")
        } else if data.is::<LuaFirearmService>() {
            Some("FirearmService")
        } else {
            None
        }
    }
}

/// A small, fast random number source (xorshift).
fn next_random(seed: &Cell<u64>) -> f64 {
    let mut x = seed.get();
    if x == 0 {
        x = 0x9E37_79B9_7F4A_7C15;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    seed.set(x);
    (x >> 11) as f64 / (1u64 << 53) as f64
}

/// A normal deviate (Box-Muller).
fn gaussian(seed: &Cell<u64>) -> f64 {
    let u = next_random(seed).max(1e-12);
    let v = next_random(seed);
    (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos()
}

fn bad(method: &str, why: impl std::fmt::Display) -> mlua::Error {
    mlua::Error::runtime(format!("FirearmService:{method}: {why}"))
}

fn cartridge_table(lua: &Lua, c: &Cartridge) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("Name", c.name)?;
    t.set("BulletMass", c.bullet_mass)?;
    t.set("ChargeMass", c.charge_mass)?;
    t.set("Velocity", c.velocity)?;
    t.set("ReferenceBarrel", c.reference_barrel)?;
    t.set("Diameter", c.diameter)?;
    t.set("BallisticCoefficient", c.ballistic_coefficient)?;
    Ok(t)
}

fn cartridge_arg(lua: &Lua, value: &Value, method: &str) -> mlua::Result<Cartridge> {
    match value {
        Value::String(name) => {
            let name = name.to_string_lossy();
            cartridge(&name)
                .copied()
                .ok_or_else(|| bad(method, format!("there is no cartridge named \"{name}\"")))
        }
        Value::Table(t) => {
            let name: Option<String> = t.get("Cartridge")?;
            let name = name.ok_or_else(|| bad(method, "the spec needs a Cartridge name"))?;
            cartridge_arg(lua, &name.into_lua(lua)?, method)
        }
        other => Err(bad(
            method,
            format!(
                "a cartridge is a name or a spec, not a {}",
                type_name(lua, other)
            ),
        )),
    }
}

/// A spec table as a gun and who holds it.
fn spec_arg(lua: &Lua, value: Value, method: &str) -> mlua::Result<(Firearm, Shooter)> {
    let Value::Table(t) = &value else {
        return Err(bad(
            method,
            format!("a gun's spec is a table, not a {}", type_name(lua, &value)),
        ));
    };
    let c = cartridge_arg(lua, &value, method)?;
    let positive = |key: &str| -> mlua::Result<Option<f64>> {
        match t.get::<Option<f64>>(key)? {
            Some(v) if !(v.is_finite() && v >= 0.0) => {
                Err(bad(method, format!("{key} must be a number 0 or more")))
            }
            other => Ok(other),
        }
    };
    let action_name: Option<String> = t.get("Action")?;
    let mut action = match action_name.as_deref() {
        None => Action::ShortRecoil,
        Some(name) => Action::named(name).ok_or_else(|| {
            bad(
                method,
                format!("Action is Fixed, ShortRecoil, Blowback or Gas, not \"{name}\""),
            )
        })?,
    };
    if let (Action::Gas { .. }, Some(share)) = (action, positive("GasSlideShare")?) {
        action = Action::Gas {
            slide_share: share.min(1.0),
        };
    }
    let mass = positive("Mass")?.ok_or_else(|| bad(method, "the spec needs a Mass (kg)"))?;
    let barrel = positive("Barrel")?.ok_or_else(|| bad(method, "the spec needs a Barrel (m)"))?;
    if mass <= 0.0 || barrel <= 0.0 {
        return Err(bad(method, "Mass and Barrel must be more than 0"));
    }
    let mut gun = Firearm::new(c, mass, barrel, action);
    let set = |field: &mut f64, key: &str| -> mlua::Result<()> {
        if let Some(v) = positive(key)? {
            *field = v;
        }
        Ok(())
    };
    set(&mut gun.bore_height, "BoreHeight")?;
    set(&mut gun.slide_mass, "SlideMass")?;
    set(&mut gun.barrel_mass, "BarrelMass")?;
    set(&mut gun.spring_preload, "SpringPreload")?;
    set(&mut gun.spring_full, "SpringFull")?;
    set(&mut gun.travel, "Travel")?;
    set(&mut gun.unlock_travel, "UnlockTravel")?;
    gun.velocity = positive("Velocity")?.filter(|v| *v > 0.0);
    let hands: Option<String> = t.get("Hands")?;
    let shooter = match hands.as_deref() {
        None => Shooter::TWO_HANDS,
        Some(name) => Shooter::named(name).ok_or_else(|| {
            bad(
                method,
                format!("Hands is TwoHands or OneHand, not \"{name}\""),
            )
        })?,
    };
    Ok((gun, shooter))
}

fn summary(lua: &Lua, gun: &Firearm, shooter: &Shooter, r: &Response) -> mlua::Result<Table> {
    let recoil = gun.recoil();
    let (hz, damping) = pitch_spring(gun, shooter);
    let t = lua.create_table()?;
    t.set("Cartridge", gun.cartridge.name)?;
    t.set("MuzzleVelocity", recoil.muzzle_velocity)?;
    t.set("MuzzleEnergy", recoil.muzzle_energy)?;
    t.set("Supersonic", recoil.muzzle_velocity > SPEED_OF_SOUND)?;
    t.set("Impulse", recoil.impulse)?;
    t.set("FreeRecoilVelocity", recoil.free_velocity)?;
    t.set("FreeRecoilEnergy", recoil.free_energy)?;
    t.set("Flip", r.flip.to_degrees())?;
    t.set("FlipTime", r.flip_time)?;
    t.set("Dip", r.dip.to_degrees())?;
    t.set("Kick", r.kick)?;
    t.set("KickTime", r.kick_time)?;
    t.set("SettleTime", r.settle_time)?;
    t.set("UnlockTime", r.unlock_time)?;
    t.set("SlideBackTime", r.slide_back_time)?;
    t.set("SlideHomeTime", r.slide_home_time)?;
    t.set("SlideSpeed", r.slide_speed)?;
    t.set("PeakForce", r.peak_force)?;
    t.set("SpringFrequency", hz)?;
    t.set("SpringDamping", damping)?;
    Ok(t)
}

/// One shot still moving the gun.
#[derive(Clone, Copy)]
struct Shot {
    age: f64,
    scale: f64,
    /// Sideways and roll, as shares of the flip.
    yaw: f64,
    roll: f64,
}

/// A gun's recoil as it plays out: shots fired and the time since each.
struct RecoilState {
    response: Response,
    travel: f64,
    flip: f64,
    shots: Vec<Shot>,
    seed: Rc<Cell<u64>>,
    /// Shares of the flip: sideways and roll spread per shot.
    yaw_spread: f64,
    roll_spread: f64,
    summary: Option<mlua::RegistryKey>,
}

impl RecoilState {
    /// (pitch, yaw, roll) in degrees, (back, up) in units, slide 0 to 1.
    fn now(&self) -> ([f64; 3], [f64; 2], f64) {
        let (mut pitch, mut yaw, mut roll, mut back) = (0.0, 0.0, 0.0, 0.0);
        let mut slide: f64 = 0.0;
        for shot in &self.shots {
            let (p, b, s) = self.response.at(shot.age);
            pitch += shot.scale * p;
            yaw += shot.scale * shot.yaw * p;
            roll += shot.scale * shot.roll * p;
            back += shot.scale * b;
            slide = slide.max(s);
        }
        let back = back * UNITS_PER_METRE;
        (
            [pitch.to_degrees(), yaw.to_degrees(), roll.to_degrees()],
            [back, 0.4 * back],
            if self.travel > 0.0 {
                (slide / self.travel).clamp(0.0, 1.0)
            } else {
                0.0
            },
        )
    }
}

#[derive(Clone)]
struct LuaRecoil(Rc<RefCell<RecoilState>>);

impl UserData for LuaRecoil {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("Pitch", |_, this| Ok(this.0.borrow().now().0[0]));
        fields.add_field_method_get("Yaw", |_, this| Ok(this.0.borrow().now().0[1]));
        fields.add_field_method_get("Roll", |_, this| Ok(this.0.borrow().now().0[2]));
        fields.add_field_method_get("Back", |_, this| Ok(this.0.borrow().now().1[0]));
        fields.add_field_method_get("Up", |_, this| Ok(this.0.borrow().now().1[1]));
        fields.add_field_method_get("Slide", |_, this| Ok(this.0.borrow().now().2));
        fields.add_field_method_get("CameraPitch", |_, this| {
            Ok(0.16 * this.0.borrow().now().0[0])
        });
        fields.add_field_method_get("CameraYaw", |_, this| Ok(0.3 * this.0.borrow().now().0[1]));
        fields.add_field_method_get("Moving", |_, this| Ok(!this.0.borrow().shots.is_empty()));
        fields.add_field_method_get("Flip", |_, this| Ok(this.0.borrow().flip.to_degrees()));
        fields.add_field_method_get("Stats", |lua, this| {
            let state = this.0.borrow();
            match &state.summary {
                Some(key) => lua.registry_value::<Value>(key),
                None => Ok(Value::Nil),
            }
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("Fire", |lua, this, scale: Option<f64>| {
            let scale = scale.unwrap_or(1.0);
            if !(scale.is_finite() && scale >= 0.0) {
                return Err(mlua::Error::runtime(format!(
                    "Recoil:Fire: the scale is a number 0 or more, not {}",
                    type_name(lua, &Value::Number(scale))
                )));
            }
            let mut state = this.0.borrow_mut();
            let seed = Rc::clone(&state.seed);
            let shot = Shot {
                age: 0.0,
                scale,
                yaw: state.yaw_spread * gaussian(&seed),
                roll: state.roll_spread * gaussian(&seed),
            };
            state.shots.push(shot);
            Ok(())
        });
        methods.add_method("Step", |_, this, dt: f64| {
            if !(dt.is_finite() && dt >= 0.0) {
                return Err(mlua::Error::runtime(
                    "Recoil:Step: the time is a number of seconds, 0 or more",
                ));
            }
            let mut state = this.0.borrow_mut();
            for shot in &mut state.shots {
                shot.age += dt;
            }
            state.shots.retain(|shot| shot.age < RESPONSE_SECONDS);
            Ok(())
        });
        methods.add_method("Reset", |_, this, ()| {
            this.0.borrow_mut().shots.clear();
            Ok(())
        });
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("Recoil"));
    }
}

impl UserData for LuaFirearmService {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("GetCartridge", |lua, _, name: Value| {
            let c = cartridge_arg(lua, &name, "GetCartridge")?;
            cartridge_table(lua, &c)
        });
        methods.add_method("GetCartridges", |lua, _, ()| {
            lua.create_sequence_from(CARTRIDGES.iter().map(|c| c.name))
        });
        methods.add_method("Simulate", |lua, _, spec: Value| {
            let (gun, shooter) = spec_arg(lua, spec, "Simulate")?;
            let response = simulate(&gun, &shooter);
            summary(lua, &gun, &shooter, &response)
        });
        methods.add_method("CreateRecoil", |lua, this, spec: Value| {
            let (gun, shooter) = spec_arg(lua, spec, "CreateRecoil")?;
            let response = simulate(&gun, &shooter);
            let stats = summary(lua, &gun, &shooter, &response)?;
            // A different stream of shots for each Recoil.
            let seed = Rc::new(Cell::new(
                this.seed.get() ^ (next_random(&this.seed) * u64::MAX as f64) as u64,
            ));
            let flip = response.flip;
            Ok(LuaRecoil(Rc::new(RefCell::new(RecoilState {
                travel: gun.travel,
                flip,
                response,
                shots: Vec::new(),
                seed,
                yaw_spread: 0.08,
                roll_spread: 0.16,
                summary: Some(lua.create_registry_value(stats)?),
            }))))
        });
        methods.add_method(
            "Cast",
            |lua, _, (origin, direction, load, params): (Value, Value, Value, Value)| {
                cast(lua, origin, direction, load, params)
            },
        );
        methods.add_method(
            "PlayShot",
            |lua, this, (folder, position, own): (Value, Value, Option<bool>)| {
                play_shot(lua, &this.seed, folder, position, own.unwrap_or(false))
            },
        );
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("FirearmService"));
    }
}

fn vector_arg(lua: &Lua, value: Value, method: &str, what: &str) -> mlua::Result<Vector3> {
    LuaVector3::from_lua(value.clone(), lua)
        .map(|v| v.0)
        .map_err(|_| {
            bad(
                method,
                format!("{what} is a Vector3, not a {}", type_name(lua, &value)),
            )
        })
}

/// The longest a cast bullet flies (s), its slowest (m/s), its step (s).
const CAST_SECONDS: f64 = 6.0;
const CAST_SLOWEST: f64 = 20.0;
const CAST_STEP: f64 = 1.0 / 240.0;

fn cast(
    lua: &Lua,
    origin: Value,
    direction: Value,
    load: Value,
    params: Value,
) -> mlua::Result<Value> {
    let origin = vector_arg(lua, origin, "Cast", "the origin")?;
    let direction = vector_arg(lua, direction, "Cast", "the direction")?;
    let (c, speed) = match &load {
        Value::Table(_) => {
            let (gun, _) = spec_arg(lua, load.clone(), "Cast")?;
            (gun.cartridge, gun.muzzle_velocity())
        }
        _ => {
            let c = cartridge_arg(lua, &load, "Cast")?;
            (c, c.velocity)
        }
    };
    let env = system::engine_environment(lua)?;
    let workspace: AnyUserData = env.get("workspace")?;
    let metres = |v: Vector3| [v.x, v.y, v.z].map(|c| f64::from(c) / UNITS_PER_METRE);
    let units = |p: [f64; 3]| {
        Vector3::new(
            (p[0] * UNITS_PER_METRE) as f32,
            (p[1] * UNITS_PER_METRE) as f32,
            (p[2] * UNITS_PER_METRE) as f32,
        )
    };
    let mut flight = Flight::new(c, metres(origin), metres(direction), speed);
    while flight.time < CAST_SECONDS && flight.speed() > CAST_SLOWEST {
        let from = flight.position;
        let before = flight;
        flight.step(CAST_STEP);
        let a = units(from);
        let b = units(flight.position);
        let segment = Vector3::new(b.x - a.x, b.y - a.y, b.z - a.z);
        let hit: Value = workspace.call_method(
            "Raycast",
            (LuaVector3(a), LuaVector3(segment), params.clone()),
        )?;
        if let Value::Table(hit) = hit {
            // Where along the step it hit, for the time and speed there.
            let length = f64::from(
                (segment.x * segment.x + segment.y * segment.y + segment.z * segment.z).sqrt(),
            )
            .max(1e-9);
            let along: f64 = hit.get::<Option<f64>>("Distance")?.unwrap_or(length) / length;
            let time = before.time + along * CAST_STEP;
            let speed = before.speed() + (flight.speed() - before.speed()) * along;
            let velocity = Vector3::new(
                (flight.velocity[0] * UNITS_PER_METRE) as f32,
                (flight.velocity[1] * UNITS_PER_METRE) as f32,
                (flight.velocity[2] * UNITS_PER_METRE) as f32,
            );
            hit.set("Time", time)?;
            hit.set("Speed", speed)?;
            let energy = 0.5 * c.bullet_mass * speed * speed;
            hit.set("Energy", energy)?;
            hit.set("Velocity", LuaVector3(velocity))?;
            hit.set(
                "Travelled",
                before.distance + along * (flight.distance - before.distance),
            )?;
            if system::side(lua) == Side::Server {
                break_hit(lua, &hit, energy)?;
            }
            return Ok(Value::Table(hit));
        }
    }
    Ok(Value::Nil)
}

/// Damage a bullet does to a Progressive Fracture per joule it carries,
/// and the force a Shatter one's pieces fly with per joule: a 9 mm round
/// (~500 J) chips a piece or two out of wood, a rifle's (~3,500 J) knocks
/// a hole in brick, and either shatters glass.
const DAMAGE_PER_JOULE: f64 = 0.5;
const SHATTER_PER_JOULE: f64 = 0.05;

/// Breaks the part a cast bullet hit if it's breakable: a Progressive
/// Fracture takes `fracture:Damage` at the hit, a Shatter one shatters
/// from it. Parts with no Fracture, or whose pieces aren't generated, are
/// left alone.
fn break_hit(lua: &Lua, hit: &Table, energy: f64) -> mlua::Result<()> {
    let Ok(LuaInstance(part)) = hit.get::<LuaInstance>("Instance") else {
        return Ok(());
    };
    let found = {
        let world = lent_world(lua)?;
        world.get(part).and_then(|part| {
            part.children().iter().find_map(|&child| {
                let fracture = world.get(child)?;
                let generated = fracture
                    .property("PiecesId")
                    .and_then(CoreValue::as_str)
                    .is_some_and(|id| !id.is_empty());
                (fracture.class() == ClassName::Fracture && generated).then(|| {
                    let progressive = matches!(
                        fracture.property("DamageMode"),
                        Some(CoreValue::EnumItem(item)) if item.item == "Progressive"
                    );
                    (child, progressive)
                })
            })
        })
    };
    let Some((fracture, progressive)) = found else {
        return Ok(());
    };
    let position: Value = hit.get("Position")?;
    let fracture = LuaInstance(fracture).into_lua(lua)?;
    let Value::UserData(fracture) = fracture else {
        return Ok(());
    };
    if progressive {
        fracture.call_method::<()>("Damage", (position, energy * DAMAGE_PER_JOULE))
    } else {
        fracture.call_method::<()>("Shatter", (position, energy * SHATTER_PER_JOULE))
    }
}

/// A shot's layers by name: file prefix and short name.
const LAYERS: [(&str, &str); 4] = [
    ("shot_fp", "firstperson"),
    ("shot_near", "near"),
    ("shot_mid", "mid"),
    ("shot_far", "far"),
];

/// How much of each of the near, mid and far layers is heard at `metres`
/// from the gun: near to 15 m, crossing to mid by 40 m, mid to 80 m,
/// crossing to far by 160 m. Equal-power crossfades.
pub fn shot_layer_weights(metres: f64) -> [f64; 3] {
    let ramp = |x: f64, a: f64, b: f64| ((x - a) / (b - a)).clamp(0.0, 1.0);
    let to_mid = ramp(metres, 15.0, 40.0);
    let to_far = ramp(metres, 80.0, 160.0);
    let half_pi = std::f64::consts::FRAC_PI_2;
    let near = (to_mid * half_pi).cos();
    let mid = (to_mid * half_pi).sin() * (to_far * half_pi).cos();
    let far = (to_far * half_pi).sin();
    [near, mid, far]
}

/// The layer a Sound's name puts it in (`shot_near_02`, `Near`): 0 first
/// person, 1 near, 2 mid, 3 far.
fn layer_of(name: &str) -> Option<usize> {
    let name = name.to_lowercase();
    LAYERS
        .iter()
        .position(|(file, word)| name.starts_with(file) || name.starts_with(word))
}

struct LayerSound {
    sound_id: String,
    volume: f64,
    speed: f64,
    min: f32,
    max: f32,
    group: Option<InstanceId>,
}

fn play_shot(
    lua: &Lua,
    seed: &Cell<u64>,
    folder: Value,
    position: Value,
    own: bool,
) -> mlua::Result<()> {
    let LuaInstance(folder) = LuaInstance::from_lua(folder.clone(), lua).map_err(|_| {
        bad(
            "PlayShot",
            format!(
                "the sounds are in an Instance, not a {}",
                type_name(lua, &folder)
            ),
        )
    })?;
    let position = vector_arg(lua, position, "PlayShot", "the position")?;
    let listener = system::camera_position(lua).unwrap_or(position);
    let mut layers: [Vec<LayerSound>; 4] = Default::default();
    {
        let world = lent_world(lua)?;
        let Some(folder) = world.get(folder) else {
            return Err(system::destroyed());
        };
        for &child in folder.children() {
            let Some(sound) = world.get(child).filter(|i| i.class() == ClassName::Sound) else {
                continue;
            };
            let Some(layer) = layer_of(sound.name()) else {
                continue;
            };
            let Some(sound_id) = sound
                .property("SoundId")
                .and_then(CoreValue::as_str)
                .filter(|id| !id.is_empty())
            else {
                continue;
            };
            let number = |key: &str, default: f64| {
                sound
                    .property(key)
                    .and_then(CoreValue::as_number)
                    .unwrap_or(default)
            };
            layers[layer].push(LayerSound {
                sound_id: sound_id.to_owned(),
                volume: number("Volume", 1.0),
                speed: number("PlaybackSpeed", 1.0),
                min: number("RollOffMinDistance", 10.0) as f32,
                max: number("RollOffMaxDistance", 10_000.0) as f32,
                group: axcenity_core::sound::sound_group(&world, sound),
            });
        }
    }
    let distance = f64::from(
        ((position.x - listener.x).powi(2)
            + (position.y - listener.y).powi(2)
            + (position.z - listener.z).powi(2))
        .sqrt(),
    ) / UNITS_PER_METRE;
    let play = |layer: &[LayerSound], weight: f64, at: Vector3| {
        if layer.is_empty() || weight <= 1e-3 {
            return;
        }
        let pick = ((next_random(seed) * layer.len() as f64) as usize).min(layer.len() - 1);
        let sound = &layer[pick];
        // A little difference in every shot: ±3% speed, ±1.5 dB.
        let speed = sound.speed * (1.0 + 0.03 * (2.0 * next_random(seed) - 1.0));
        let gain = 10f64.powf(1.5 * (2.0 * next_random(seed) - 1.0) / 20.0);
        system::play_sound(
            lua,
            SoundAction::PlayAt {
                sound_id: sound.sound_id.clone(),
                position: at,
                volume: sound.volume * weight * gain,
                speed,
                min_distance: sound.min,
                max_distance: sound.max,
                group: sound.group,
                walls: 0.0,
                struck: None,
                reverb: None,
            },
        );
    };
    if own && !layers[0].is_empty() {
        // The shooter's own shot comes from the gun in their hands, so it
        // pans with the gun (right of a first-person view, beside the
        // character in third person) and arrives at once.
        play(&layers[0], 1.0, position);
        return Ok(());
    }
    let weights = shot_layer_weights(distance);
    // A missing layer is covered by its nearest neighbour.
    for (i, weight) in weights.iter().enumerate() {
        let wanted = i + 1;
        let layer = (1..=3)
            .filter(|&j| !layers[j].is_empty())
            .min_by_key(|&j| j.abs_diff(wanted));
        if let Some(layer) = layer {
            play(&layers[layer], *weight, position);
        }
    }
    Ok(())
}
