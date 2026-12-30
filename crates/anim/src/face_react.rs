//! The face answering the body in play (FaceControls `Reactions`): effort
//! while sprinting or climbing, breath that grows heavier the longer the
//! character runs and stays heavy a while after it stops, a wince on a hard
//! landing and on a hit that takes its Health.
//!
//! Reactions only read the character: where it is (so how fast it moves
//! and how hard it lands) and its Health. They show the built-in
//! expressions Straining, Panting, Wincing and Pain (or a project's
//! `*.expression.json` of the same name) under whatever scripts play on the
//! face, so a script's expression always wins where the two meet. The
//! breath also quickens the chest's breathing (Liveliness' Breathing).

use axcenity_assets::FaceExpressions;
use axcenity_core::face::{FACE_CONTROLS, face_control};
use axcenity_core::locomotion::MoveKind;
use glam::Vec3;

use crate::face_play::{LayerValues, find_expression};
use crate::pace::Pace;

/// A run grows into a sprint from a little over the character's walk
/// ([`Pace::running`]) to this share of its top speed (Classic: 18 to 30
/// units a second).
const RUN_FULL: f32 = 0.94;
/// Rising at least this share of the walk speed a second without slowing
/// as a jump does is a climb, full by `CLIMB_FULL` (Classic: 2.5 and 8).
const CLIMB_FROM: f32 = 0.16;
const CLIMB_FULL: f32 = 0.5;
/// Seconds effort takes to come and to go.
const EFFORT_IN: f64 = 0.4;
const EFFORT_OUT: f64 = 0.8;
/// Seconds of full effort that leave the character fully out of breath,
/// and of rest that bring it back.
const FILL_TIME: f64 = 10.0;
const REST_TIME: f64 = 9.0;
/// Falls shorter than this many of the character's jumps, and than
/// `LAND_LEAST` units (about 1.6 m), land without a wince; it is fullest
/// from `LAND_WORST` times that (Classic: 9 and 30 units).
const LAND_FROM: f32 = 1.25;
const LAND_LEAST: f32 = 4.5;
const LAND_WORST: f32 = 3.3;
/// Health lost in one hit for the full wince, and from which it hurts
/// (Pain) rather than stings (Wincing).
const HIT_WORST: f64 = 40.0;
const HIT_HARD: f64 = 25.0;
/// A wince's seconds held at its peak and to fade.
const WINCE_HOLD: f64 = 0.25;
const WINCE_FADE: f64 = 0.7;
const HIT_HOLD: f64 = 0.35;
const HIT_FADE: f64 = 0.9;
/// Pants a second, out of breath.
const PANT_RATE: f64 = 2.2;

/// What the face knows of its character this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Body {
    /// Where the character is, in the world.
    pub at: Option<Vec3>,
    /// Its Health, if it has one.
    pub health: Option<f64>,
    /// How fast its controller moves it and how hard it falls.
    pub pace: Pace,
    /// What its movement record says it does (`AnimatorState::movement`),
    /// if it has one: climbs and hangs strain whatever the speed.
    pub moving: Option<MoveKind>,
    /// How it moved itself, from the same record: riding a train or a lift
    /// isn't effort, though it moves the character fast.
    pub own_velocity: Option<Vec3>,
    /// It's a ragdoll: physics moves it, so it isn't running or climbing.
    pub ragdoll: bool,
}

/// A wince going on: how strong, how long since it started, and which
/// expression it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wince {
    strength: f32,
    time: f64,
    hold: f64,
    fade: f64,
    name: &'static str,
}

impl Wince {
    /// How much of it shows now: quickly in, held, then easing out.
    fn now(&self) -> f32 {
        let rise = (self.time / 0.06).min(1.0);
        let fall = ((self.time - self.hold) / self.fade).clamp(0.0, 1.0);
        (rise * (1.0 - smooth(fall))) as f32 * self.strength
    }

    fn over(&self) -> bool {
        self.time >= self.hold + self.fade
    }
}

/// A face's reactions between frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Reactions {
    last: Option<Vec3>,
    velocity: Vec3,
    /// The fastest it has fallen (units a second) since it last stopped.
    falling: f32,
    /// How hard the character runs and climbs now, eased (0 to 1).
    run: f32,
    climb: f32,
    /// How out of breath it is, 0 to 1.
    breath: f32,
    pant_phase: f64,
    health: Option<f64>,
    wince: Option<Wince>,
}

impl Reactions {
    /// How out of breath the character is, 0 to 1: the chest's breathing
    /// quickens and deepens with it.
    pub fn out_of_breath(&self) -> f32 {
        self.breath
    }

    /// Moves on by `dt` seconds with the character as `body` is now, and
    /// returns the expressions to show and how much of each, at `amount`
    /// (Reactions, 0 to 1).
    pub fn step(&mut self, body: Body, amount: f32, dt: f64) -> Vec<(&'static str, f32)> {
        let amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if amount <= 0.0 || dt <= 0.0 || !dt.is_finite() {
            if amount <= 0.0 {
                *self = Self::default();
            }
            return Vec::new();
        }
        let pace = body.pace;
        let gravity = pace.gravity.max(1.0);
        let run_from = pace.running();
        let run_full = (pace.top * RUN_FULL).max(run_from + 1.0);
        let land_from = (pace.jump * LAND_FROM).max(LAND_LEAST);
        let land_worst = land_from * LAND_WORST;
        let seconds = dt as f32;

        // How it moves: by itself, as its movement record says, or else
        // from where it was.
        let was = self.velocity;
        let velocity = match (body.own_velocity, self.last, body.at) {
            (Some(own), _, _) if own.is_finite() => own,
            (Some(_), _, _) => Vec3::ZERO,
            (None, Some(last), Some(at)) if (at - last).length() < 100.0 * seconds.max(0.01) => {
                (at - last) / seconds
            }
            _ => Vec3::ZERO,
        };
        self.last = body.at;
        self.velocity = velocity;

        // A hard landing: falling fast, then stopped. The fall is the
        // fastest of it (the frame it lands in moves only part of a frame's
        // fall).
        if velocity.y < 0.0 {
            self.falling = self.falling.max(-velocity.y);
        }
        let falling = self.falling;
        if falling > 0.0 && velocity.y > -0.3 * falling {
            self.falling = 0.0;
            let height = falling * falling / (2.0 * gravity);
            if height > land_from {
                let strength = smoothstep((height - land_from) / (land_worst - land_from));
                self.start_wince(strength, WINCE_HOLD, WINCE_FADE, "Wincing");
            }
        }

        // A hit: Health lost since the last frame.
        if let Some(health) = body.health.filter(|health| health.is_finite()) {
            if let Some(lost) = self
                .health
                .map(|was| was - health)
                .filter(|&lost| lost > 0.0)
                && health > 0.0
            {
                let strength = (0.45 + 0.55 * (lost / HIT_WORST).min(1.0)) as f32;
                let name = if lost >= HIT_HARD { "Pain" } else { "Wincing" };
                self.start_wince(strength, HIT_HOLD, HIT_FADE, name);
            }
            self.health = Some(health);
        } else {
            self.health = None;
        }

        // Effort: running hard, or climbing (rising steadily, which a jump
        // doesn't: it slows at gravity's rate).
        let across = Vec3::new(velocity.x, 0.0, velocity.z).length();
        let rising = velocity.y;
        let slowing = (was.y - velocity.y) / seconds;
        // A ragdoll is moved by physics, and a seat (a train's, a car's)
        // carries the character: neither is running or climbing.
        let (run, climb) = if body.ragdoll || body.moving == Some(MoveKind::Seated) {
            (0.0, 0.0)
        } else {
            let run = smoothstep((across - run_from) / (run_full - run_from));
            let (from, full) = (CLIMB_FROM * pace.walk, CLIMB_FULL * pace.walk);
            let rose = if slowing < 0.4 * gravity && across < run_from {
                smoothstep((rising - from) / (full - from))
            } else {
                0.0
            };
            let held = match body.moving {
                Some(MoveKind::Climb | MoveKind::Mantle | MoveKind::ClimbUp) => 1.0,
                Some(MoveKind::Hang | MoveKind::Shimmy) => 0.8,
                _ => 0.0,
            };
            (run, rose.max(held))
        };
        let ease = |now: &mut f32, wanted: f32| {
            let time = if wanted > *now { EFFORT_IN } else { EFFORT_OUT };
            let follow = 1.0 - (-dt / time).exp() as f32;
            *now += (wanted - *now) * follow;
            if *now < 1e-3 {
                *now = 0.0;
            }
        };
        ease(&mut self.run, run);
        ease(&mut self.climb, climb);
        let effort = self.run.max(self.climb);
        // Out of breath with effort; back with rest.
        let fill = if effort > 0.3 {
            dt / FILL_TIME * effort as f64
        } else {
            0.0
        };
        let rest = dt / REST_TIME * (1.0 - effort as f64);
        self.breath = (self.breath + (fill - rest) as f32).clamp(0.0, 1.0);

        if let Some(wince) = &mut self.wince {
            wince.time += dt;
            if wince.over() {
                self.wince = None;
            }
        }

        let mut shown = Vec::new();
        let strain = (0.7 * self.climb).max(0.3 * self.run);
        if strain > 0.0 {
            shown.push(("Straining", strain * amount));
        }
        if self.breath > 0.0 {
            // A quick pant, deeper the more out of breath; less while it
            // still strains.
            let rate = PANT_RATE * (0.6 + 0.4 * self.breath as f64);
            self.pant_phase = (self.pant_phase + dt * rate).fract();
            let pant = 0.7 + 0.3 * (self.pant_phase * std::f64::consts::TAU).sin() as f32;
            let breath = smoothstep(self.breath / 0.6) * (1.0 - 0.5 * strain);
            shown.push(("Panting", 0.85 * breath * pant * amount));
        } else {
            self.pant_phase = 0.0;
        }
        if let Some(wince) = &self.wince {
            shown.push((wince.name, wince.now() * amount));
        }
        shown.retain(|&(_, amount)| amount > 1e-3);
        shown
    }

    /// Starts a wince unless a stronger one is going on.
    fn start_wince(&mut self, strength: f32, hold: f64, fade: f64, name: &'static str) {
        if self.wince.is_some_and(|wince| wince.now() >= strength) {
            return;
        }
        self.wince = Some(Wince {
            strength,
            time: 0.0,
            hold,
            fade,
            name,
        });
    }
}

/// The expressions `shown` (name and amount, in order: later over earlier)
/// as a layer, from the project's `expressions` or the built-in ones.
pub(crate) fn layer_of(shown: &[(&str, f32)], expressions: &FaceExpressions) -> LayerValues {
    let mut layer = LayerValues::empty();
    for &(name, amount) in shown {
        let Some(expression) = find_expression(expressions, name) else {
            continue;
        };
        let amount = amount.clamp(0.0, 1.0);
        for (control, &value) in &expression.controls {
            let Some(control) = face_control(control) else {
                continue;
            };
            let value = value * expression.intensity;
            layer.value[control] = layer.value[control] * (1.0 - amount) + value * amount;
            layer.cover[control] = layer.cover[control] * (1.0 - amount) + amount;
        }
    }
    layer
}

/// `top` laid over `under`: where `top` covers a control it wins, and
/// `under` shows through the rest.
pub(crate) fn over(top: &LayerValues, under: &LayerValues) -> LayerValues {
    // A layer's values are already scaled by how much it covers.
    let mut layer = LayerValues::empty();
    for control in 0..FACE_CONTROLS.len() {
        let cover = top.cover[control].clamp(0.0, 1.0);
        layer.value[control] = under.value[control] * (1.0 - cover) + top.value[control];
        layer.cover[control] = under.cover[control] * (1.0 - cover) + cover;
    }
    layer
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn smoothstep(t: f32) -> f32 {
    smooth(t as f64) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 60.0;
    const GRAVITY: f32 = 196.2;

    fn body(at: Vec3) -> Body {
        Body {
            at: Some(at),
            health: Some(100.0),
            pace: Pace::default(),
            moving: None,
            own_velocity: None,
            ragdoll: false,
        }
    }

    fn amount(shown: &[(&str, f32)], name: &str) -> f32 {
        shown
            .iter()
            .filter(|(shown, _)| *shown == name)
            .map(|(_, amount)| *amount)
            .sum()
    }

    #[test]
    fn standing_still_shows_nothing() {
        let mut reactions = Reactions::default();
        for _ in 0..120 {
            assert!(reactions.step(body(Vec3::ZERO), 1.0, DT).is_empty());
        }
    }

    #[test]
    fn sprinting_strains_and_leaves_the_character_out_of_breath() {
        let mut reactions = Reactions::default();
        let mut at = Vec3::ZERO;
        let mut shown = Vec::new();
        for _ in 0..(8 * 60) {
            at.x += 32.0 * DT as f32;
            shown = reactions.step(body(at), 1.0, DT);
        }
        assert!(amount(&shown, "Straining") > 0.2, "{shown:?}");
        let running_breath = reactions.out_of_breath();
        assert!(running_breath > 0.6, "{running_breath}");
        // Stopped, it pants a good while, then gets its breath back.
        let mut most = 0.0_f32;
        for _ in 0..(2 * 60) {
            shown = reactions.step(body(at), 1.0, DT);
            most = most.max(amount(&shown, "Panting"));
        }
        assert!(most > 0.5, "{most}");
        assert!(amount(&shown, "Straining") < 0.05, "{shown:?}");
        for _ in 0..(12 * 60) {
            shown = reactions.step(body(at), 1.0, DT);
        }
        assert!(shown.is_empty(), "{shown:?}");
    }

    /// The Natural preset walks at 5, jogs at 12 and sprints at 17 units a
    /// second under a quarter of the gravity: its sprint strains and its
    /// jump lands without a wince, as Classic's do.
    #[test]
    fn reactions_follow_the_characters_own_pace() {
        let natural = Pace {
            walk: 5.0,
            top: 17.0,
            jump: 1.6,
            gravity: GRAVITY * 0.25,
        };
        let paced = |at: Vec3| Body {
            pace: natural,
            ..body(at)
        };
        let strain_at = |speed: f32| {
            let mut reactions = Reactions::default();
            let mut at = Vec3::ZERO;
            let mut shown = Vec::new();
            for _ in 0..(3 * 60) {
                at.x += speed * DT as f32;
                shown = reactions.step(paced(at), 1.0, DT);
            }
            amount(&shown, "Straining")
        };
        assert_eq!(strain_at(5.0), 0.0, "a walk");
        assert!(strain_at(17.0) > 0.25, "a sprint");
        let landing = |height: f32| {
            let mut reactions = Reactions::default();
            let mut at = Vec3::new(0.0, height, 0.0);
            let mut speed = 0.0;
            let mut most = 0.0_f32;
            for _ in 0..(4 * 60) {
                speed += natural.gravity * DT as f32;
                at.y = (at.y - speed * DT as f32).max(0.0);
                if at.y == 0.0 {
                    speed = 0.0;
                }
                most = most.max(amount(&reactions.step(paced(at), 1.0, DT), "Wincing"));
            }
            most
        };
        assert_eq!(landing(1.6), 0.0, "its own jump");
        assert!(landing(12.0) > 0.4, "a fall of over two of its heights");
    }

    /// Found in play (2026-12-30): a player standing in a metro train, or
    /// seated in one, was carried at the train's speed, which read as a
    /// sprint, so its face strained and then panted with its mouth
    /// opening and shutting twice a second, as if talking without a sound.
    /// Its movement record says how it moved itself, and that is what
    /// counts.
    #[test]
    fn riding_a_train_standing_or_seated_is_not_effort() {
        for (moving, own) in [
            (MoveKind::Idle, Vec3::ZERO),
            (MoveKind::Seated, Vec3::new(40.0, 0.0, 0.0)),
        ] {
            let mut reactions = Reactions::default();
            let mut at = Vec3::ZERO;
            for frame in 0..(20 * 60) {
                at.x += 40.0 * DT as f32;
                // A lift's rise too, standing.
                at.y += 4.0 * DT as f32;
                let shown = reactions.step(
                    Body {
                        moving: Some(moving),
                        own_velocity: Some(own),
                        ..body(at)
                    },
                    1.0,
                    DT,
                );
                assert!(shown.is_empty(), "{moving:?}, frame {frame}: {shown:?}");
            }
            assert_eq!(reactions.out_of_breath(), 0.0, "{moving:?}");
        }
        // Running along the train is still a run.
        let mut reactions = Reactions::default();
        let mut shown = Vec::new();
        for _ in 0..(8 * 60) {
            shown = reactions.step(
                Body {
                    moving: Some(MoveKind::Run),
                    own_velocity: Some(Vec3::new(0.0, 0.0, 32.0)),
                    ..body(Vec3::ZERO)
                },
                1.0,
                DT,
            );
        }
        assert!(amount(&shown, "Straining") > 0.2, "{shown:?}");
    }

    #[test]
    fn climbing_or_hanging_by_the_movement_record_strains_at_any_speed() {
        let mut reactions = Reactions::default();
        let mut shown = Vec::new();
        for _ in 0..60 {
            shown = reactions.step(
                Body {
                    moving: Some(MoveKind::Hang),
                    ..body(Vec3::ZERO)
                },
                1.0,
                DT,
            );
        }
        assert!(amount(&shown, "Straining") > 0.4, "{shown:?}");
    }

    #[test]
    fn walking_doesnt_tire() {
        let mut reactions = Reactions::default();
        let mut at = Vec3::ZERO;
        for _ in 0..(20 * 60) {
            at.z += 16.0 * DT as f32;
            assert!(reactions.step(body(at), 1.0, DT).is_empty());
        }
    }

    /// The most a fall from `height` (then stopping on the ground) winces.
    fn landing_wince(height: f32) -> f32 {
        let mut reactions = Reactions::default();
        let mut at = Vec3::new(0.0, height, 0.0);
        let mut speed = 0.0;
        let mut most = 0.0_f32;
        for _ in 0..(5 * 60) {
            speed += GRAVITY * DT as f32;
            at.y = (at.y - speed * DT as f32).max(0.0);
            if at.y == 0.0 {
                speed = 0.0;
            }
            let shown = reactions.step(body(at), 1.0, DT);
            most = most.max(amount(&shown, "Wincing"));
        }
        most
    }

    #[test]
    fn a_hard_landing_winces_and_a_jumps_doesnt() {
        assert_eq!(landing_wince(7.2), 0.0);
        let hard = landing_wince(40.0);
        assert!(hard > 0.8, "{hard}");
        let middling = landing_wince(18.0);
        assert!(middling > 0.1 && middling < hard, "{middling}");
    }

    #[test]
    fn a_hit_winces_and_a_big_one_hurts() {
        let mut reactions = Reactions::default();
        let mut hit = body(Vec3::ZERO);
        reactions.step(hit, 1.0, DT);
        let most = |reactions: &mut Reactions, hit: Body, name: &str| {
            (0..10)
                .map(|_| amount(&reactions.step(hit, 1.0, DT), name))
                .fold(0.0_f32, f32::max)
        };
        hit.health = Some(90.0);
        let stung = most(&mut reactions, hit, "Wincing");
        assert!(stung > 0.5, "{stung}");
        hit.health = Some(50.0);
        let hurt = most(&mut reactions, hit, "Pain");
        assert!(hurt > 0.9, "{hurt}");
        for _ in 0..(2 * 60) {
            reactions.step(hit, 1.0, DT);
        }
        assert!(reactions.step(hit, 1.0, DT).is_empty());
        // Healing doesn't hurt.
        hit.health = Some(100.0);
        assert!(reactions.step(hit, 1.0, DT).is_empty());
    }

    #[test]
    fn climbing_strains_but_a_jump_doesnt() {
        let mut reactions = Reactions::default();
        let mut at = Vec3::ZERO;
        let mut shown = Vec::new();
        for _ in 0..(2 * 60) {
            at.y += 6.0 * DT as f32;
            shown = reactions.step(body(at), 1.0, DT);
        }
        assert!(amount(&shown, "Straining") > 0.4, "{shown:?}");

        let mut reactions = Reactions::default();
        let mut at = Vec3::ZERO;
        let mut speed = (2.0 * GRAVITY * 7.2).sqrt();
        let mut most = 0.0_f32;
        for _ in 0..60 {
            at.y = (at.y + speed * DT as f32).max(0.0);
            speed -= GRAVITY * DT as f32;
            let shown = reactions.step(body(at), 1.0, DT);
            most = most.max(amount(&shown, "Straining"));
        }
        assert!(most < 0.05, "{most}");
    }

    #[test]
    fn off_shows_nothing_and_forgets() {
        let mut reactions = Reactions::default();
        let mut at = Vec3::ZERO;
        for _ in 0..(8 * 60) {
            at.x += 32.0 * DT as f32;
            reactions.step(body(at), 1.0, DT);
        }
        assert!(reactions.step(body(at), 0.0, DT).is_empty());
        assert_eq!(reactions.out_of_breath(), 0.0);
    }

    #[test]
    fn a_scripts_expression_wins_over_a_reaction() {
        let mut under = LayerValues::empty();
        let mut top = LayerValues::empty();
        under.value[0] = 0.8;
        under.cover[0] = 1.0;
        under.value[1] = 0.3;
        under.cover[1] = 0.5;
        top.value[0] = 0.2;
        top.cover[0] = 1.0;
        let mixed = over(&top, &under);
        assert_eq!((mixed.value[0], mixed.cover[0]), (0.2, 1.0));
        assert_eq!((mixed.value[1], mixed.cover[1]), (0.3, 0.5));
        // Half a script's 0.2 over a reaction's 0.8: half way.
        top.value[0] = 0.1;
        top.cover[0] = 0.5;
        let mixed = over(&top, &under);
        assert!((mixed.value[0] - 0.5).abs() < 1e-6, "{}", mixed.value[0]);
    }

    #[test]
    fn reactions_are_built_in_expressions() {
        let project = FaceExpressions::default();
        for name in ["Straining", "Panting", "Wincing", "Pain"] {
            let layer = layer_of(&[(name, 1.0)], &project);
            assert!(layer.cover.iter().any(|&cover| cover > 0.0), "{name}");
        }
    }

    #[test]
    fn out_of_breath_the_chest_breathes_quicker_and_deeper() {
        use crate::face_life::{Life, LifeSettings};
        let settings = LifeSettings {
            breathing: 1.0,
            body: true,
            ..Default::default()
        };
        // Breaths begun in a minute, and the deepest.
        let breaths = |pace: f32| {
            let mut life = Life::new(7);
            life.set_pace(pace);
            let (mut count, mut deepest, mut was) = (0, 0.0_f32, 0.0_f32);
            for _ in 0..(60 * 60) {
                let breath = life.step(&settings, None, DT).breath;
                if was == 0.0 && breath > 0.0 {
                    count += 1;
                }
                deepest = deepest.max(breath);
                was = breath;
            }
            (count, deepest)
        };
        let (calm, calm_depth) = breaths(0.0);
        let (panting, panting_depth) = breaths(1.0);
        assert!((12..=17).contains(&calm), "{calm}");
        assert!(panting > 2 * calm, "{panting} breaths against {calm}");
        assert!(panting_depth > 1.5 * calm_depth, "{panting_depth}");
    }

    /// A character's body (Character Studio's base) in the World: its
    /// face's Reactions answer it running about and being hit.
    mod in_the_world {
        use std::path::Path;

        use axcenity_assets::Assets;
        use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
        use glam::Quat;

        use crate::Animators;

        const MESH: &str = "human/HumanParts.glb#AxcenityHuman/Body";

        fn character(reactions: f64) -> (World, InstanceId, InstanceId) {
            let mut world = World::new();
            let model = world.create(ClassName::Model).unwrap();
            world.set_parent(model, Some(world.workspace())).unwrap();
            let body = world.create(ClassName::MeshPart).unwrap();
            world
                .set_property(body, "MeshId", Value::String(MESH.into()))
                .unwrap();
            world.set_parent(body, Some(model)).unwrap();
            let face = world.create(ClassName::FaceControls).unwrap();
            world
                .set_property(face, "Reactions", Value::Number(reactions))
                .unwrap();
            // No blinks or darts, so only the reactions move the face.
            world
                .set_property(face, "ProceduralEnabled", Value::Bool(false))
                .unwrap();
            world.set_parent(face, Some(body)).unwrap();
            let health = world.create(ClassName::Health).unwrap();
            world.set_parent(health, Some(model)).unwrap();
            (world, body, health)
        }

        /// How far the jaw is open (degrees from rest) and the shapes'
        /// weights.
        fn face_of(animators: &Animators, assets: &Assets, body: InstanceId) -> (f32, Vec<f32>) {
            let model = assets.model_blocking(MESH).unwrap();
            let rig = model.rig.clone().unwrap();
            let jaw = rig.bone("Jaw").unwrap();
            let joint = rig
                .joints
                .iter()
                .position(|joint| joint.bone == jaw)
                .unwrap();
            let posed = animators.poses().get(&body).expect("the face poses it");
            let before = rig.joint_matrices(&rig.rest_pose())[joint];
            let after = posed.joints()[joint];
            let turn = (rig.fit.inverse() * after * before.inverse() * rig.fit)
                .to_scale_rotation_translation()
                .1;
            (
                turn.angle_between(Quat::IDENTITY).to_degrees(),
                posed.morph_weights().to_vec(),
            )
        }

        fn assets() -> Assets {
            Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters"))
        }

        /// The jaw's opening after a sprint of `seconds` and a second's rest.
        fn after_a_sprint(reactions: f64, seconds: f64) -> f32 {
            let assets = assets();
            let (mut world, body, _) = character(reactions);
            let mut animators = Animators::new();
            let mut x = 0.0;
            for _ in 0..(seconds / super::DT) as usize {
                x += 32.0 * super::DT;
                world
                    .set_property(
                        body,
                        "Position",
                        Value::Vector3(Vector3::new(x as f32, 0.0, 0.0)),
                    )
                    .unwrap();
                animators.update(&mut world, &assets, super::DT);
            }
            let mut most = 0.0_f32;
            for _ in 0..60 {
                animators.update(&mut world, &assets, super::DT);
                most = most.max(face_of(&animators, &assets, body).0);
            }
            let errors = animators.take_errors();
            assert!(errors.is_empty(), "{errors:?}");
            most
        }

        #[test]
        fn a_sprint_leaves_the_mouth_open_panting_only_with_reactions_on() {
            let off = after_a_sprint(0.0, 8.0);
            assert!(off < 0.5, "{off}");
            let on = after_a_sprint(1.0, 8.0);
            assert!(on > off + 2.0, "the jaw opens panting: {on} degrees");
        }

        #[test]
        fn a_hit_shows_on_the_face() {
            let assets = assets();
            let (mut world, body, health) = character(1.0);
            let mut animators = Animators::new();
            for _ in 0..10 {
                animators.update(&mut world, &assets, super::DT);
            }
            let (_, before) = face_of(&animators, &assets, body);
            world
                .set_property(health, "Health", Value::Number(60.0))
                .unwrap();
            for _ in 0..8 {
                animators.update(&mut world, &assets, super::DT);
            }
            let (_, after) = face_of(&animators, &assets, body);
            let moved = before
                .iter()
                .zip(&after)
                .map(|(before, after)| (after - before).abs())
                .fold(0.0_f32, f32::max);
            assert!(moved > 0.3, "the face winces: {moved}");
        }
    }
}
