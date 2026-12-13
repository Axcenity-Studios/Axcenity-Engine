//! Firearm physics, in SI units (kilograms, metres, seconds): how hard a
//! shot pushes the gun ([`Recoil`]), how the gun and the shooter's hands
//! move after it ([`simulate`]), and how the bullet flies ([`Flight`]).
//! No Lua here: `firearm_service.rs` is the `FirearmService` scripts use,
//! and a tool can call these directly (the weapons project's per-gun
//! profiles are made with them).
//!
//! **The push** is momentum: the bullet's plus the powder gas's, the gas
//! leaving at [`GAS_VELOCITY_FACTOR`] times the bullet's speed (the factor
//! SAAMI's recoil formulae give for handguns). Free recoil is that momentum
//! over the gun's mass.
//!
//! **Where it goes** depends on the [`Action`]: a revolver's frame takes all
//! of it at once; a locked-breech pistol's slide and barrel take it and pass
//! it to the frame through the recoil spring, the barrel stopping against
//! the frame when it unlocks, the slide striking the frame at the end of its
//! travel and again when the spring slams it home (the forward dip); a
//! gas-operated pistol's fixed barrel gives most of it to the frame and the
//! gas drives the slide. The frame is held by a [`Shooter`]: the hands and
//! arms as a damped spring along the bore (kick back) and a damped
//! rotational spring about the wrists (muzzle flip). The force acts along
//! the bore, so the higher the bore sits above the wrists the more it
//! turns the gun.
//!
//! **The flight** is a point mass with gravity and the G1 standard drag
//! function scaled by the bullet's ballistic coefficient.

use std::f64::consts::PI;

/// Engine units per metre: the 1.75 m humanoid is 5 units tall (the
/// project crate's `STUDS_PER_METRE`).
pub const UNITS_PER_METRE: f64 = 5.0 / 1.75;

/// The powder gas leaves the muzzle at this many times the bullet's speed
/// (SAAMI's recoil formulae, handguns).
pub const GAS_VELOCITY_FACTOR: f64 = 1.5;

/// Air density at sea level, 15 °C (kg/m³).
pub const AIR_DENSITY: f64 = 1.225;

/// The speed of sound at 20 °C (m/s).
pub const SPEED_OF_SOUND: f64 = 343.0;

/// Gravity (m/s²). Bullets fall at the real rate, not the Workspace's.
pub const GRAVITY: f64 = 9.80665;

/// A cartridge's load: typical published factory figures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cartridge {
    /// Its usual name, such as `"9x19mm"`.
    pub name: &'static str,
    /// The bullet's mass (kg).
    pub bullet_mass: f64,
    /// The powder charge's mass (kg).
    pub charge_mass: f64,
    /// Muzzle velocity from [`Cartridge::reference_barrel`] (m/s).
    pub velocity: f64,
    /// The barrel length `velocity` is for (m).
    pub reference_barrel: f64,
    /// The bullet's diameter (m).
    pub diameter: f64,
    /// The bullet's length (m), for its crack.
    pub bullet_length: f64,
    /// G1 ballistic coefficient (lb/in²).
    pub ballistic_coefficient: f64,
}

const GRAIN: f64 = 0.064_798_91e-3;
const INCH: f64 = 0.0254;
const FPS: f64 = 0.3048;

/// The cartridges the engine knows. Loads are common factory ones; the
/// charge is a typical powder weight for that load.
pub const CARTRIDGES: &[Cartridge] = &[
    Cartridge {
        name: "9x19mm",
        bullet_mass: 115.0 * GRAIN,
        charge_mass: 5.5 * GRAIN,
        velocity: 1180.0 * FPS,
        reference_barrel: 4.0 * INCH,
        diameter: 9.01e-3,
        bullet_length: 15.5e-3,
        ballistic_coefficient: 0.145,
    },
    Cartridge {
        name: ".45 ACP",
        bullet_mass: 230.0 * GRAIN,
        charge_mass: 5.5 * GRAIN,
        velocity: 835.0 * FPS,
        reference_barrel: 5.0 * INCH,
        diameter: 11.48e-3,
        bullet_length: 17.0e-3,
        ballistic_coefficient: 0.160,
    },
    Cartridge {
        name: ".50 AE",
        bullet_mass: 300.0 * GRAIN,
        charge_mass: 26.0 * GRAIN,
        velocity: 1450.0 * FPS,
        reference_barrel: 6.0 * INCH,
        diameter: 12.7e-3,
        bullet_length: 22.0e-3,
        ballistic_coefficient: 0.180,
    },
    Cartridge {
        name: "5.7x28mm",
        bullet_mass: 31.0 * GRAIN,
        charge_mass: 6.5 * GRAIN,
        velocity: 2100.0 * FPS,
        reference_barrel: 4.8 * INCH,
        diameter: 5.7e-3,
        bullet_length: 21.6e-3,
        ballistic_coefficient: 0.180,
    },
    Cartridge {
        name: ".357 Magnum",
        bullet_mass: 158.0 * GRAIN,
        charge_mass: 14.0 * GRAIN,
        velocity: 1235.0 * FPS,
        reference_barrel: 4.0 * INCH,
        diameter: 9.07e-3,
        bullet_length: 17.0e-3,
        ballistic_coefficient: 0.165,
    },
    Cartridge {
        name: ".38 Special",
        bullet_mass: 158.0 * GRAIN,
        charge_mass: 3.8 * GRAIN,
        velocity: 755.0 * FPS,
        reference_barrel: 4.0 * INCH,
        diameter: 9.07e-3,
        bullet_length: 17.0e-3,
        ballistic_coefficient: 0.150,
    },
    Cartridge {
        name: ".380 ACP",
        bullet_mass: 95.0 * GRAIN,
        charge_mass: 3.5 * GRAIN,
        velocity: 955.0 * FPS,
        reference_barrel: 3.75 * INCH,
        diameter: 9.02e-3,
        bullet_length: 11.5e-3,
        ballistic_coefficient: 0.100,
    },
    Cartridge {
        name: ".40 S&W",
        bullet_mass: 180.0 * GRAIN,
        charge_mass: 5.5 * GRAIN,
        velocity: 985.0 * FPS,
        reference_barrel: 4.0 * INCH,
        diameter: 10.16e-3,
        bullet_length: 15.0e-3,
        ballistic_coefficient: 0.160,
    },
    Cartridge {
        name: ".44 Magnum",
        bullet_mass: 240.0 * GRAIN,
        charge_mass: 22.0 * GRAIN,
        velocity: 1350.0 * FPS,
        reference_barrel: 6.0 * INCH,
        diameter: 10.9e-3,
        bullet_length: 18.5e-3,
        ballistic_coefficient: 0.170,
    },
];

/// The cartridge named `name` (any case, spaces ignored).
pub fn cartridge(name: &str) -> Option<&'static Cartridge> {
    let key = |text: &str| -> String {
        text.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let wanted = key(name);
    CARTRIDGES.iter().find(|c| key(c.name) == wanted)
}

/// Muzzle velocity changes with barrel length roughly as the 0.15 power
/// for handgun loads (about 30 to 50 ft/s an inch near 4 to 6 inches).
const BARREL_EXPONENT: f64 = 0.15;

impl Cartridge {
    /// Its muzzle velocity from a `barrel` metres long.
    pub fn velocity_from(&self, barrel: f64) -> f64 {
        if !(barrel.is_finite() && barrel > 0.0) {
            return self.velocity;
        }
        let ratio = (barrel / self.reference_barrel).clamp(0.25, 4.0);
        self.velocity * ratio.powf(BARREL_EXPONENT)
    }
}

/// How a gun cycles, which decides how the shot's push reaches the frame
/// in the hands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// A revolver or single shot: the frame takes all of it at once.
    Fixed,
    /// Locked breech (Browning tilting barrel, locking block): slide and
    /// barrel recoil together until the barrel unlocks and stops against
    /// the frame.
    ShortRecoil,
    /// The slide alone takes it, held back by its spring and mass (also
    /// delayed blowback, whose short delay doesn't change the hands' push).
    Blowback,
    /// A fixed barrel gives the frame all but `slide_share` of it; gas
    /// drives the slide with the rest.
    Gas { slide_share: f64 },
}

impl Action {
    /// Its name for scripts and files.
    pub fn name(self) -> &'static str {
        match self {
            Action::Fixed => "Fixed",
            Action::ShortRecoil => "ShortRecoil",
            Action::Blowback => "Blowback",
            Action::Gas { .. } => "Gas",
        }
    }

    /// The action named `name`; `Gas` drives the slide with a third.
    pub fn named(name: &str) -> Option<Action> {
        Some(match name {
            "Fixed" | "Revolver" => Action::Fixed,
            "ShortRecoil" => Action::ShortRecoil,
            "Blowback" | "DelayedBlowback" => Action::Blowback,
            "Gas" => Action::Gas { slide_share: 0.3 },
            _ => return None,
        })
    }
}

/// A gun: what it fires and how it's built.
#[derive(Clone, Debug, PartialEq)]
pub struct Firearm {
    pub cartridge: Cartridge,
    /// Loaded mass (kg).
    pub mass: f64,
    /// Barrel length (m).
    pub barrel: f64,
    /// The bore's height above the web of the hand, on top of the grip (m).
    pub bore_height: f64,
    pub action: Action,
    /// The slide's (or bolt's) mass (kg).
    pub slide_mass: f64,
    /// The barrel's mass (kg), moving with the slide until it unlocks
    /// ([`Action::ShortRecoil`]).
    pub barrel_mass: f64,
    /// The recoil spring's force with the slide home (N).
    pub spring_preload: f64,
    /// The recoil spring's force with the slide fully back (N).
    pub spring_full: f64,
    /// How far the slide travels back (m).
    pub travel: f64,
    /// How far slide and barrel move together before the barrel unlocks (m).
    pub unlock_travel: f64,
    /// Overrides the barrel-corrected cartridge velocity (m/s).
    pub velocity: Option<f64>,
}

impl Firearm {
    /// A gun with the usual parts of its kind sized from its mass.
    pub fn new(cartridge: Cartridge, mass: f64, barrel: f64, action: Action) -> Firearm {
        let reciprocating = match action {
            Action::Fixed => 0.0,
            _ => 0.3 * mass,
        };
        Firearm {
            cartridge,
            mass,
            barrel,
            bore_height: 0.022,
            action,
            slide_mass: reciprocating * 0.78,
            barrel_mass: reciprocating * 0.22,
            spring_preload: 40.0,
            spring_full: 75.0,
            travel: cartridge_travel(&cartridge),
            unlock_travel: 0.003,
            velocity: None,
        }
    }

    /// The bullet's muzzle velocity from this gun (m/s).
    pub fn muzzle_velocity(&self) -> f64 {
        self.velocity
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or_else(|| self.cartridge.velocity_from(self.barrel))
    }

    /// The shot's numbers.
    pub fn recoil(&self) -> Recoil {
        let v = self.muzzle_velocity();
        let bullet = self.cartridge.bullet_mass * v;
        let gas = self.cartridge.charge_mass * GAS_VELOCITY_FACTOR * v;
        let impulse = bullet + gas;
        let mass = self.mass.max(1e-3);
        let free_velocity = impulse / mass;
        Recoil {
            muzzle_velocity: v,
            muzzle_energy: 0.5 * self.cartridge.bullet_mass * v * v,
            impulse,
            bullet_impulse: bullet,
            free_velocity,
            free_energy: 0.5 * mass * free_velocity * free_velocity,
            // Bullet's time in the barrel at an even acceleration.
            bore_time: 2.0 * self.barrel.max(0.01) / v.max(1.0),
        }
    }
}

/// The slide travel a cartridge needs: its length plus room to feed.
fn cartridge_travel(cartridge: &Cartridge) -> f64 {
    // Overall length ~ bullet + case; cases are ~1.3x the bullet for pistols.
    (cartridge.bullet_length * 2.3 + 0.008).clamp(0.025, 0.06)
}

/// One shot's push, from [`Firearm::recoil`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recoil {
    /// m/s.
    pub muzzle_velocity: f64,
    /// J.
    pub muzzle_energy: f64,
    /// The whole push, bullet and gas (N·s).
    pub impulse: f64,
    /// The bullet's part of it (N·s).
    pub bullet_impulse: f64,
    /// The gun's speed if nothing held it (m/s).
    pub free_velocity: f64,
    /// Its energy then (J).
    pub free_energy: f64,
    /// How long the bullet is in the barrel (s).
    pub bore_time: f64,
}

/// The hands and arms holding the gun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shooter {
    /// How far the wrists sit below the web of the hand (m): the flip's pivot.
    pub pivot_depth: f64,
    /// The hands' and forearms' moment of inertia about the wrists (kg·m²).
    pub inertia: f64,
    /// How stiffly the wrists hold the muzzle level (N·m/rad).
    pub wrist_stiffness: f64,
    /// Damping of the muzzle's swing, as a fraction of critical.
    pub wrist_damping: f64,
    /// The arms' mass that moves with the gun along the bore (kg).
    pub arm_mass: f64,
    /// The arms' natural frequency along the bore (Hz).
    pub arm_frequency: f64,
    /// Damping of the arms' kick, as a fraction of critical.
    pub arm_damping: f64,
}

impl Shooter {
    /// Two hands, firm grip, arms out (isosceles). Tuned so a full-size
    /// 9 mm service pistol flips about 7° and peaks in about 60 ms, as
    /// high-speed video of trained shooters shows.
    pub const TWO_HANDS: Shooter = Shooter {
        pivot_depth: 0.05,
        inertia: 0.035,
        wrist_stiffness: 15.6,
        wrist_damping: 0.6,
        arm_mass: 2.5,
        arm_frequency: 4.0,
        arm_damping: 0.7,
    };

    /// One hand: less mass behind the gun and a weaker wrist.
    pub const ONE_HAND: Shooter = Shooter {
        pivot_depth: 0.05,
        inertia: 0.018,
        wrist_stiffness: 6.5,
        wrist_damping: 0.45,
        arm_mass: 1.4,
        arm_frequency: 3.0,
        arm_damping: 0.6,
    };

    /// The shooter named `name`: `"TwoHands"` or `"OneHand"`.
    pub fn named(name: &str) -> Option<Shooter> {
        match name {
            "TwoHands" => Some(Shooter::TWO_HANDS),
            "OneHand" => Some(Shooter::ONE_HAND),
            _ => None,
        }
    }
}

/// The time step [`simulate`] uses (s): small enough for the bullet's
/// time in the barrel.
const STEP: f64 = 2e-5;
/// How long [`simulate`] runs (s).
pub const RESPONSE_SECONDS: f64 = 0.6;
/// How often [`Response`] keeps a sample (s).
pub const SAMPLE_SECONDS: f64 = 0.001;
/// Restitution when the slide strikes the frame at full travel: the
/// recoil spring is close to solid there, so it rebounds little.
const STOP_RESTITUTION: f64 = 0.1;
/// Restitution when the slide slams home.
const HOME_RESTITUTION: f64 = 0.05;
/// The slide's rails' friction (N).
const SLIDE_FRICTION: f64 = 6.0;
/// What the slide does on its way back besides the spring (N): cocking the
/// hammer or striker and pulling the case out of the chamber.
const COCK_DRAG: f64 = 12.0;
/// What it does on its way home (N): stripping the next round off the
/// magazine under the magazine spring and pushing it up the feed ramp.
const FEED_DRAG: f64 = 15.0;
/// The muzzle settles once it stays within this of where it started (rad).
const SETTLED: f64 = 0.5 * PI / 180.0;

/// How a gun and the hands holding it move after one shot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Response {
    /// Muzzle up, in radians, every [`SAMPLE_SECONDS`].
    pub pitch: Vec<f64>,
    /// The gun's travel back toward the shooter (m), every sample.
    pub back: Vec<f64>,
    /// The slide's travel back on the frame (m), every sample.
    pub slide: Vec<f64>,
    /// The highest the muzzle rises (rad) and when (s).
    pub flip: f64,
    pub flip_time: f64,
    /// The furthest the gun comes back (m) and when (s).
    pub kick: f64,
    pub kick_time: f64,
    /// The lowest the muzzle dips after the flip (rad; negative is below
    /// where it started).
    pub dip: f64,
    /// When the muzzle is back within half a degree for good (s).
    pub settle_time: f64,
    /// When the barrel unlocks, the slide reaches the end of its travel,
    /// and when it's home again (s); 0 for a gun with no slide.
    pub unlock_time: f64,
    pub slide_back_time: f64,
    pub slide_home_time: f64,
    /// The slide's fastest speed on the frame (m/s).
    pub slide_speed: f64,
    /// The highest force on the hands along the bore (N).
    pub peak_force: f64,
}

impl Response {
    /// The sample at `time` seconds, interpolated: (pitch rad, back m,
    /// slide m). After the end: the last one.
    pub fn at(&self, time: f64) -> (f64, f64, f64) {
        let n = self.pitch.len();
        if n == 0 || !time.is_finite() || time < 0.0 {
            return (0.0, 0.0, 0.0);
        }
        let x = time / SAMPLE_SECONDS;
        let i = (x.floor() as usize).min(n - 1);
        let j = (i + 1).min(n - 1);
        let f = (x - i as f64).clamp(0.0, 1.0);
        let lerp = |v: &[f64]| v[i] + (v[j] - v[i]) * f;
        (lerp(&self.pitch), lerp(&self.back), lerp(&self.slide))
    }
}

/// Runs one shot of `gun` held by `shooter`.
pub fn simulate(gun: &Firearm, shooter: &Shooter) -> Response {
    let recoil = gun.recoil();
    let reciprocating = match gun.action {
        Action::Fixed => 0.0,
        _ => (gun.slide_mass + gun.barrel_mass).clamp(0.0, gun.mass * 0.9),
    };
    let slide_mass = match gun.action {
        Action::Fixed => 0.0,
        Action::ShortRecoil => gun.slide_mass.max(1e-3),
        _ => reciprocating.max(1e-3),
    };
    let barrel_mass = match gun.action {
        Action::ShortRecoil => (reciprocating - slide_mass).max(0.0),
        _ => 0.0,
    };
    // What moves with the hands: the frame, what's stopped on it, the arms.
    let mut frame_mass = (gun.mass - reciprocating).max(0.05) + shooter.arm_mass;
    let omega_arm = 2.0 * PI * shooter.arm_frequency;
    let k_x = frame_mass * omega_arm * omega_arm;
    let c_x = 2.0 * shooter.arm_damping * (k_x * frame_mass).sqrt();
    // The force line (the bore) above the wrists, and the gun's turning mass.
    let lever = gun.bore_height.max(0.0) + shooter.pivot_depth;
    let inertia = turning_inertia(gun, shooter);
    let k_t = shooter.wrist_stiffness;
    let c_t = 2.0 * shooter.wrist_damping * (k_t * inertia).sqrt();

    // The push arrives as a half-sine over the bore time plus the gas's
    // millisecond after it.
    let pulse = recoil.bore_time + 0.001;
    let (to_frame, to_slide) = match gun.action {
        Action::Fixed => (recoil.impulse, 0.0),
        Action::ShortRecoil | Action::Blowback => (0.0, recoil.impulse),
        Action::Gas { slide_share } => {
            let share = slide_share.clamp(0.0, 1.0);
            (recoil.impulse * (1.0 - share), recoil.impulse * share)
        }
    };
    let push = |t: f64, total: f64| -> f64 {
        if t < 0.0 || t > pulse {
            0.0
        } else {
            total * PI / (2.0 * pulse) * (PI * t / pulse).sin()
        }
    };
    let spring = |s: f64| -> f64 {
        let rate = (gun.spring_full - gun.spring_preload) / gun.travel.max(1e-3);
        gun.spring_preload + rate * s.max(0.0)
    };

    // State: frame position/velocity rearward (x, v), muzzle angle (a, w),
    // slide travel on the frame and its absolute velocity (s, u).
    let (mut x, mut v, mut a, mut w) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    let (mut s, mut u) = (0.0_f64, 0.0_f64);
    let has_slide = !matches!(gun.action, Action::Fixed);
    let mut locked = matches!(gun.action, Action::ShortRecoil);
    let mut cycling = false;
    let mut returned = !has_slide;
    let mut out = Response::default();
    let steps = (RESPONSE_SECONDS / STEP).round() as usize;
    let every = (SAMPLE_SECONDS / STEP).round() as usize;
    for i in 0..=steps {
        let t = i as f64 * STEP;
        if i % every == 0 {
            out.pitch.push(a);
            out.back.push(x);
            out.slide.push(s);
        }
        // Forces along the bore on the frame (rearward +) and on the slide.
        let mut on_frame = push(t, to_frame);
        let mut on_slide = 0.0;
        if has_slide && !returned {
            let moving = if locked {
                slide_mass + barrel_mass
            } else {
                slide_mass
            };
            on_slide += push(t, to_slide);
            if cycling {
                let back = u > v;
                let drag = SLIDE_FRICTION + if back { COCK_DRAG } else { FEED_DRAG };
                let f = spring(s) + if back { drag } else { -drag };
                on_slide -= f;
                on_frame += f;
            } else if on_slide > spring(0.0) {
                cycling = true;
                u = v;
            } else {
                // Not moving yet: the frame holds it.
                on_frame += on_slide;
                on_slide = 0.0;
            }
            if cycling {
                u += on_slide / moving * STEP;
            }
        }
        out.peak_force = out.peak_force.max(on_frame);
        let acc = (on_frame - k_x * x - c_x * v) / frame_mass;
        let ang = (on_frame * lever - k_t * a - c_t * w) / inertia;
        v += acc * STEP;
        w += ang * STEP;
        x += v * STEP;
        a += w * STEP;
        if has_slide && cycling && !returned {
            s += (u - v) * STEP;
            out.slide_speed = out.slide_speed.max(u - v);
            // The barrel unlocks and stops on the frame.
            if locked && s >= gun.unlock_travel {
                locked = false;
                // Barrel and frame end at one speed (a stop, no bounce).
                let (_, v2, dp) = collide(barrel_mass, u, frame_mass, v, 0.0);
                frame_mass += barrel_mass;
                v = v2;
                w += dp * lever / inertia;
                out.unlock_time = t;
            }
            // The slide strikes the frame at the end of its travel.
            if s >= gun.travel && u > v {
                s = gun.travel;
                let (u2, v2, dp) = collide(slide_mass, u, frame_mass, v, STOP_RESTITUTION);
                u = u2;
                v = v2;
                w += dp * lever / inertia;
                if out.slide_back_time == 0.0 {
                    out.slide_back_time = t;
                }
            }
            // Home again: it slams into battery and rides with the frame.
            if s <= 0.0 && u < v && out.slide_back_time > 0.0 {
                let (_, v2, dp) = collide(slide_mass, u, frame_mass, v, HOME_RESTITUTION);
                // In battery, the slide rides with the frame.
                frame_mass += slide_mass;
                v = v2;
                w += dp * lever / inertia;
                s = 0.0;
                u = v;
                returned = true;
                out.slide_home_time = t;
            }
            // A slide that never reached the end (a strong spring) turns
            // back on its own.
            if out.slide_back_time == 0.0 && u <= v && s > 0.0 {
                out.slide_back_time = t;
            }
        }
    }
    summarise(&mut out, gun);
    out
}

/// The gun's and hands' moment of inertia about the wrists (kg·m²): the
/// gun's mass sits a little above the web and forward over the barrel.
fn turning_inertia(gun: &Firearm, shooter: &Shooter) -> f64 {
    let cg_up = shooter.pivot_depth + 0.3 * gun.bore_height;
    let cg_forward = 0.4 * gun.barrel.max(0.05);
    shooter.inertia + gun.mass * (cg_up * cg_up + cg_forward * cg_forward)
}

/// The muzzle's swing with `shooter` holding `gun`, as a damped spring:
/// its natural frequency (Hz) and damping (fraction of critical). Content
/// that springs the weapon itself can use these.
pub fn pitch_spring(gun: &Firearm, shooter: &Shooter) -> (f64, f64) {
    let inertia = turning_inertia(gun, shooter);
    (
        (shooter.wrist_stiffness / inertia).sqrt() / (2.0 * PI),
        shooter.wrist_damping,
    )
}

/// A collision along one line between a body of mass `m1` at `u1` and one
/// of `m2` at `u2` with restitution `e`. Returns both new velocities and
/// the momentum the second one gained.
fn collide(m1: f64, u1: f64, m2: f64, u2: f64, e: f64) -> (f64, f64, f64) {
    let total = m1 * u1 + m2 * u2;
    let v1 = (total + m2 * e * (u2 - u1)) / (m1 + m2);
    let v2 = (total + m1 * e * (u1 - u2)) / (m1 + m2);
    (v1, v2, m2 * (v2 - u2))
}

fn summarise(out: &mut Response, gun: &Firearm) {
    let at = |i: usize| i as f64 * SAMPLE_SECONDS;
    let (peak_i, peak) =
        out.pitch
            .iter()
            .copied()
            .enumerate()
            .fold(
                (0, f64::MIN),
                |best, (i, p)| if p > best.1 { (i, p) } else { best },
            );
    out.flip = peak.max(0.0);
    out.flip_time = at(peak_i);
    let (kick_i, kick) =
        out.back
            .iter()
            .copied()
            .enumerate()
            .fold(
                (0, f64::MIN),
                |best, (i, p)| if p > best.1 { (i, p) } else { best },
            );
    out.kick = kick.max(0.0);
    out.kick_time = at(kick_i);
    out.dip = out.pitch[peak_i..].iter().copied().fold(0.0, f64::min);
    let last_out = out.pitch.iter().rposition(|p| p.abs() > SETTLED);
    out.settle_time = last_out.map_or(0.0, |i| at(i + 1));
    if matches!(gun.action, Action::Fixed) {
        out.unlock_time = 0.0;
        out.slide_back_time = 0.0;
        out.slide_home_time = 0.0;
    }
}

/// The G1 standard projectile's drag coefficient against Mach number.
const G1: &[(f64, f64)] = &[
    (0.00, 0.2629),
    (0.05, 0.2558),
    (0.10, 0.2487),
    (0.15, 0.2413),
    (0.20, 0.2344),
    (0.25, 0.2278),
    (0.30, 0.2214),
    (0.35, 0.2155),
    (0.40, 0.2104),
    (0.45, 0.2061),
    (0.50, 0.2032),
    (0.55, 0.2020),
    (0.60, 0.2034),
    (0.70, 0.2165),
    (0.725, 0.2230),
    (0.75, 0.2313),
    (0.775, 0.2417),
    (0.80, 0.2546),
    (0.825, 0.2706),
    (0.85, 0.2901),
    (0.875, 0.3136),
    (0.90, 0.3415),
    (0.925, 0.3734),
    (0.95, 0.4084),
    (0.975, 0.4448),
    (1.0, 0.4805),
    (1.025, 0.5136),
    (1.05, 0.5427),
    (1.075, 0.5677),
    (1.10, 0.5883),
    (1.125, 0.6053),
    (1.15, 0.6191),
    (1.20, 0.6393),
    (1.25, 0.6518),
    (1.30, 0.6589),
    (1.35, 0.6621),
    (1.40, 0.6625),
    (1.45, 0.6607),
    (1.50, 0.6573),
    (1.55, 0.6528),
    (1.60, 0.6474),
    (1.65, 0.6413),
    (1.70, 0.6347),
    (1.75, 0.6280),
    (1.80, 0.6210),
    (1.85, 0.6141),
    (1.90, 0.6072),
    (1.95, 0.6003),
    (2.00, 0.5934),
    (2.05, 0.5867),
    (2.10, 0.5804),
    (2.15, 0.5743),
    (2.20, 0.5685),
    (2.25, 0.5630),
    (2.30, 0.5577),
    (2.35, 0.5527),
    (2.40, 0.5481),
    (2.45, 0.5438),
    (2.50, 0.5397),
    (2.60, 0.5325),
    (2.70, 0.5264),
    (2.80, 0.5211),
    (2.90, 0.5168),
    (3.00, 0.5133),
    (3.50, 0.5040),
    (4.00, 0.5006),
    (5.00, 0.4988),
];

/// The G1 drag coefficient at `mach`.
pub fn g1_drag(mach: f64) -> f64 {
    let mach = mach.max(0.0);
    match G1.iter().position(|&(m, _)| m >= mach) {
        None => G1[G1.len() - 1].1,
        Some(0) => G1[0].1,
        Some(i) => {
            let (m0, c0) = G1[i - 1];
            let (m1, c1) = G1[i];
            c0 + (c1 - c0) * (mach - m0) / (m1 - m0)
        }
    }
}

/// lb/in² in kg/m², for ballistic coefficients.
const LB_PER_SQUARE_INCH: f64 = 0.453_592_37 / (INCH * INCH);

/// A bullet's deceleration from drag (m/s²) at `speed` (m/s).
pub fn drag_deceleration(cartridge: &Cartridge, speed: f64) -> f64 {
    let bc = cartridge.ballistic_coefficient.max(0.01);
    AIR_DENSITY * speed * speed * g1_drag(speed / SPEED_OF_SOUND) * PI
        / (8.0 * bc * LB_PER_SQUARE_INCH)
}

/// A bullet in flight: position and velocity in metres, metres a second,
/// with y up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub cartridge: Cartridge,
    pub position: [f64; 3],
    pub velocity: [f64; 3],
    /// Seconds since it left the muzzle.
    pub time: f64,
    /// How far it has flown along its path (m).
    pub distance: f64,
}

impl Flight {
    /// A bullet leaving `position` toward `direction` at `speed`.
    pub fn new(
        cartridge: Cartridge,
        position: [f64; 3],
        direction: [f64; 3],
        speed: f64,
    ) -> Flight {
        let len = (direction[0].powi(2) + direction[1].powi(2) + direction[2].powi(2)).sqrt();
        let d = if len > 1e-12 {
            direction.map(|c| c / len)
        } else {
            [0.0, 0.0, -1.0]
        };
        Flight {
            cartridge,
            position,
            velocity: d.map(|c| c * speed),
            time: 0.0,
            distance: 0.0,
        }
    }

    pub fn speed(&self) -> f64 {
        (self.velocity[0].powi(2) + self.velocity[1].powi(2) + self.velocity[2].powi(2)).sqrt()
    }

    /// Its kinetic energy (J).
    pub fn energy(&self) -> f64 {
        0.5 * self.cartridge.bullet_mass * self.speed().powi(2)
    }

    /// Moves it on by `dt` seconds (midpoint method; keep `dt` at a
    /// millisecond or so).
    pub fn step(&mut self, dt: f64) {
        let accel = |vel: [f64; 3]| -> [f64; 3] {
            let speed = (vel[0].powi(2) + vel[1].powi(2) + vel[2].powi(2)).sqrt();
            let drag = if speed > 1e-9 {
                drag_deceleration(&self.cartridge, speed) / speed
            } else {
                0.0
            };
            [-vel[0] * drag, -vel[1] * drag - GRAVITY, -vel[2] * drag]
        };
        let a0 = accel(self.velocity);
        let mid = [0, 1, 2].map(|i| self.velocity[i] + a0[i] * dt * 0.5);
        let a1 = accel(mid);
        let before = self.position;
        for i in 0..3 {
            self.position[i] += mid[i] * dt;
            self.velocity[i] += a1[i] * dt;
        }
        self.time += dt;
        self.distance += ((self.position[0] - before[0]).powi(2)
            + (self.position[1] - before[1]).powi(2)
            + (self.position[2] - before[2]).powi(2))
        .sqrt();
    }
}

/// Where a level shot is at `range` metres downrange: (drop below the bore
/// line in metres, seconds, speed m/s, energy J).
pub fn downrange(cartridge: &Cartridge, speed: f64, range: f64) -> (f64, f64, f64, f64) {
    let mut flight = Flight::new(*cartridge, [0.0; 3], [1.0, 0.0, 0.0], speed);
    let dt = 1e-4;
    while flight.position[0] < range && flight.time < 10.0 {
        flight.step(dt);
    }
    (
        -flight.position[1],
        flight.time,
        flight.speed(),
        flight.energy(),
    )
}
