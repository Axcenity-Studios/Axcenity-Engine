//! Vaulting at a run (Paul's movement brief, 2026-12-25; coordinator,
//! 2026-12-29: "vaulting, then landings"). With `MantleHeight` on, a
//! character running at a thin wall (thinner than its body is wide) whose
//! top is over its step and no higher than [`HIGHEST`] of its height (and
//! `MantleHeight`) takes off before the wall and goes over it in one
//! movement at the speed it ran, as a person does a speed vault: its hand
//! on the top, its legs swung over, landing running on the far side.
//!
//! The way over is a set course of [`SECONDS`]: [`UP`] seconds rising
//! until its front is at the wall's face, [`OVER`] more while its middle
//! goes over the top (still rising, a little), then [`DOWN`] coming down
//! to the ground beyond. It takes off where the rise brings its front to
//! the wall at the speed it goes ([`starts`]), so the faster it runs, the
//! further out it leaves the ground (a metre at a sprint). Over the wall
//! its box sinks [`TUCK`] of its height below the top: what the box
//! stands for is the body, and the body's hips go over a little above
//! the top with the legs drawn up (the take, and animation's post-pass,
//! keep the legs out of the wall). The course is checked clear before it
//! starts (nothing on the wall's top, over it at head height, or where
//! it comes down), and walls aren't probed while it runs.
//!
//! **Stepping over** (2026-12-31): slower than that, or over a top too
//! deep for the run's course but no deeper than [`STEP_DEEPEST`] of its
//! height and no higher than [`STEP_HIGHEST`] (knee to chest high), it
//! steps over as a person walking does: about a metre before the face
//! (from [`STEP_REACH`]) it rises, the leading foot going onto the top a
//! little past its middle and a hand down beside it, its box at its
//! highest [`STEP_UNDER`] of its height below the top (the hips about
//! half a metre over it), sinks a little as the other leg swings over,
//! then the leading foot pushes off the top, the other comes down on the
//! far side and the leading one ahead of it, walking on. Its times come
//! from where those happen along the way at the speed it walks (no slower
//! than [`STEP_LEAST`]): [`Vault::on`], [`Vault::off`], [`Vault::down`]
//! and [`Vault::seconds`]. The timing and heights follow a
//! motion capture of a walking person stepping over a 0.99 m box 0.65 m
//! deep (a reference only, never shipped).
//!
//! Onto something thicker than that, higher, or with the way over
//! blocked, it mantles as before (`climb.rs`). A hit drops the vault; it
//! then falls from where it is.
//!
//! Its state ([`Vault`]) goes into a `CharacterState` and over the
//! network, so a prediction steps the same course. It goes no faster
//! across the ground than the run it came from (a server's budget for a
//! running character covers it), and it rises less than a jump would.

use axcenity_assets::Assets;
use axcenity_core::{Vector3, World};

use crate::climb::{self, Grip};
use crate::{Body, Fall, Limits, SKIN, solid_hit};

/// Seconds from leaving the ground until its front is at the wall.
pub const UP: f32 = 0.22;
/// Seconds after that while its middle goes over the top.
pub const OVER: f32 = 0.2;
/// Seconds coming down to the ground beyond.
pub const DOWN: f32 = 0.22;
/// The whole course, seconds (the `Vault` take's length).
pub const SECONDS: f32 = UP + OVER + DOWN;
/// The highest top it vaults, as a share of its height over its feet
/// (a little over hip height on the default body: 1.07 m of 1.75).
pub const HIGHEST: f32 = 0.62;
/// How far its box sinks below the top going over, as a share of its
/// height: the hips go over about a fifth of its height above it.
pub const TUCK: f32 = 0.33;
/// The least it rises, as a share of its height, over a wall so low the
/// tuck alone would clear it.
const HOP: f32 = 0.08;
/// How much higher it goes over the top than at the face, as a share of
/// its height: still rising as its middle passes over, never sinking
/// toward the wall until it's past it.
const CREST: f32 = 0.02;
/// How much higher it goes over a top for each unit the top is deep.
const DEEPER: f32 = 0.12;
/// The least share of its run that must go toward the wall (the cosine
/// of 45°): a run along a wall doesn't vault it.
const TOWARD: f32 = 0.7;
/// Stepping over, as shares of its height: how far its middle is from
/// the face as it starts to rise (0.93 m on the default body).
pub const STEP_REACH: f32 = 0.53;
/// How far ahead of its middle the leading foot goes onto the top (0.47
/// m), which it does a quarter of a metre past the near edge (or in the
/// middle of a top thinner than half a metre).
const STEP_FOOT: f32 = 0.27;
const STEP_IN: f32 = 0.143;
/// How far short of the far face its middle is as that foot pushes off
/// the top (0.15 m): over a deeper top it stays on it longer.
const STEP_BEFORE: f32 = 0.083;
/// How far past the far face its middle is as the other foot comes down
/// beyond (0.4 m), and at least its radius; and as the leading foot comes
/// down ahead of it, where it walks on (0.72 m).
const STEP_PAST: f32 = 0.23;
const STEP_AGAIN: f32 = 0.41;
/// How far its box is below the top at its highest (0.35 m: the default
/// walk's hips about half a metre over the top), and the least it rises
/// over a top so low that would leave it on the ground.
pub const STEP_UNDER: f32 = 0.2;
const STEP_RISE: f32 = 0.02;
/// How far it sinks as the other leg swings over, a share of its height
/// (8 cm), and at most half its rise.
const STEP_SAG: f32 = 0.047;
/// How far it has risen as the leading foot goes onto the top: up to
/// [`STEP_EARLY_UNDER`] of its height under the top (on the default body
/// 0.79 m under it: 11 cm under a 0.9 m top; over a chest high one the
/// other foot comes off the ground before), and at least [`STEP_EARLY`]
/// of it (3.5 cm), so the other foot is still on the ground pushing up to
/// there. It reaches the crest, the leading leg
/// standing it up, as its middle is [`STEP_PEAK_PAST`] of its height (7
/// cm) past the face, whatever the depth (the other knee comes through
/// over the edge then).
const STEP_EARLY: f32 = 0.02;
const STEP_EARLY_UNDER: f32 = 0.45;
const STEP_PEAK_PAST: f32 = 0.04;
/// The share of a step over after which the hand lets go of the top: as
/// the other foot comes down beyond (`anim` `hands.rs`, by the movement
/// record's [`Ledge::let_go`](axcenity_core::locomotion::Ledge)).
pub const STEP_LET_GO_PHASE: f32 = 0.8;
/// How far onto the top the hand goes, a share of the top's depth and at
/// most a share of
/// its height (0.35 m): most of the way across, so it stays on the top as
/// the body goes over and down beyond (`StepVault` plants it there).
const STEP_HAND_SHARE: f32 = 0.7;
const STEP_HAND_IN: f32 = 0.2;
/// The deepest top it steps over (0.88 m) and the highest (1.31 m, chest
/// high); deeper, it climbs onto it.
pub const STEP_DEEPEST: f32 = 0.5;
pub const STEP_HIGHEST: f32 = 0.75;
/// The least speed it steps over at, heights a second (1.05 m/s): from a
/// slower walk it goes over at that.
const STEP_LEAST: f32 = 0.6;
/// The share of a step over (its phase, as the take keys it) at which the
/// leading foot is on the top, at which it pushes off it and at which the
/// other comes down beyond: the times between are stretched to fit what
/// it steps over.
pub const STEP_ON_PHASE: f32 = 0.33;
pub const STEP_OFF_PHASE: f32 = 0.6;
pub const STEP_DOWN_PHASE: f32 = 0.85;
/// The longest a step over takes, seconds (a sane state's bound).
const STEP_LONGEST: f32 = 4.0;

/// A vault under way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vault {
    /// The way it goes across the ground (x, z), of length 1.
    pub way: [f32; 2],
    /// The way the wall's face points across the ground (toward where it
    /// came from).
    pub wall: [f32; 2],
    /// How fast it goes across the ground, units a second.
    pub speed: f32,
    /// Its feet's height as it left the ground, the wall's top, its feet's
    /// height at the crest (over the top) and the ground beyond.
    pub from: f32,
    pub top: f32,
    pub crest: f32,
    pub land: f32,
    /// Stepping over, how far it sinks from the crest as the other leg
    /// swings over (0 at a run).
    pub sag: f32,
    /// Stepping over, its feet's height as the leading foot goes onto the
    /// top (the crest at a run), and the seconds in when it's at the crest.
    pub early: f32,
    pub peak: f32,
    /// Seconds since it left the ground.
    pub time: f32,
    /// Seconds in when its rise ends (stepping over: the leading foot is on
    /// the top), when it starts to come down (the foot pushes off it), when
    /// it's down (the other foot beyond) and when the course ends (the
    /// leading foot down ahead): [`UP`], `UP + OVER` and [`SECONDS`] twice
    /// at a run.
    pub on: f32,
    pub off: f32,
    pub down: f32,
    pub seconds: f32,
    /// Stepping over at a walk rather than vaulting at a run.
    pub steps: bool,
}

impl Vault {
    /// Its feet's height `time` seconds in. At a run: up quickly from the
    /// push off the ground and slowing to the crest as its middle passes
    /// over, then down, quickening, to the ground beyond. Stepping over: up
    /// smoothly onto the top, sinking a little while the other leg swings
    /// over, then down, quickening and slowing a little as the other foot
    /// takes it.
    pub fn feet_at(&self, time: f32) -> f32 {
        let down = |high: f32| {
            let u = ((time - self.off) / (self.down - self.off).max(1e-3)).clamp(0.0, 1.0);
            high + (self.land - high) * u * u
        };
        if !self.steps {
            if time <= self.off {
                let u = (time / self.off.max(1e-3)).clamp(0.0, 1.0);
                return self.from + (self.crest - self.from) * (1.0 - (1.0 - u).powi(3));
            }
            return down(self.crest);
        }
        let (sag, rest, peak) = (self.sag, self.crest - self.early, self.peak);
        if rest <= 1e-3 {
            // Over a low top it is at the crest as the foot goes on.
            if time <= self.on {
                let u = (time / self.on.max(1e-3)).clamp(0.0, 1.0);
                return self.from + (self.crest - self.from) * smooth(u);
            }
        } else if time <= self.on {
            // Quickening up while the other foot still pushes...
            let u = (time / self.on.max(1e-3)).clamp(0.0, 1.0);
            return self.from + (self.early - self.from) * u * u;
        } else if time <= peak {
            // ...and on up, slowing to the crest, standing on the top: at
            // the speed it was going (no quicker than twice the rest of the
            // rise over the time, so it never goes past the crest).
            let span = (peak - self.on).max(1e-3);
            let s = ((time - self.on) / span).clamp(0.0, 1.0);
            let speed = 2.0 * (self.early - self.from) / self.on.max(1e-3);
            let slope = (speed * span).min(2.0 * rest);
            return self.early
                + slope * (s * s * s - 2.0 * s * s + s)
                + rest * (3.0 * s * s - 2.0 * s * s * s);
        }
        if time <= self.off {
            let from = if rest <= 1e-3 { self.on } else { peak };
            let u = ((time - from) / (self.off - from).max(1e-3)).clamp(0.0, 1.0);
            return self.crest - sag * smooth(u);
        }
        // Down, quickest two thirds of the way and as quick as on average
        // as it comes down.
        let high = self.crest - sag;
        let u = ((time - self.off) / (self.down - self.off).max(1e-3)).clamp(0.0, 1.0);
        high + (self.land - high) * u * u * (2.0 - u)
    }

    /// How far through it is, 0 to 1. Stepping over, the take's keys stay
    /// where the feet are: the leading foot is on the top from
    /// [`STEP_ON_PHASE`] and pushes off it at [`STEP_OFF_PHASE`], and the
    /// other comes down beyond at [`STEP_DOWN_PHASE`].
    pub fn phase(&self) -> f32 {
        if !self.steps {
            return (self.time / self.seconds.max(1e-3)).clamp(0.0, 1.0);
        }
        let bands = [
            (0.0, self.on, 0.0, STEP_ON_PHASE),
            (self.on, self.off, STEP_ON_PHASE, STEP_OFF_PHASE),
            (self.off, self.down, STEP_OFF_PHASE, STEP_DOWN_PHASE),
            (self.down, self.seconds, STEP_DOWN_PHASE, 1.0),
        ];
        let (a, b, from, to) = bands
            .into_iter()
            .find(|&(_, b, _, _)| self.time <= b)
            .unwrap_or(bands[3]);
        from + (to - from) * ((self.time - a) / (b - a).max(1e-3)).clamp(0.0, 1.0)
    }

    /// The values `net` sends, and back.
    pub fn to_array(&self) -> [f32; 18] {
        [
            self.way[0],
            self.way[1],
            self.wall[0],
            self.wall[1],
            self.speed,
            self.from,
            self.top,
            self.crest,
            self.land,
            self.sag,
            self.early,
            self.peak,
            self.time,
            self.on,
            self.off,
            self.down,
            self.seconds,
            f32::from(u8::from(self.steps)),
        ]
    }

    pub fn from_array(v: [f32; 18]) -> Self {
        Self {
            way: [v[0], v[1]],
            wall: [v[2], v[3]],
            speed: v[4],
            from: v[5],
            top: v[6],
            crest: v[7],
            land: v[8],
            sag: v[9],
            early: v[10],
            peak: v[11],
            time: v[12],
            on: v[13],
            off: v[14],
            down: v[15],
            seconds: v[16],
            steps: v[17] > 0.5,
        }
    }

    /// Whether every value is a number, its ways have length and its
    /// speed and times are sensible: what a `CharacterState` put back
    /// keeps.
    pub fn sane(&self) -> bool {
        self.to_array().iter().all(|v| v.is_finite())
            && (self.way[0].hypot(self.way[1]) - 1.0).abs() < 0.01
            && self.speed >= 0.0
            && 0.0 <= self.on
            && self.on <= self.off
            && self.off < self.down
            && self.down <= self.seconds
            && self.seconds <= STEP_LONGEST
            && (0.0..=self.seconds + 0.1).contains(&self.time)
    }
}

/// How far onto a top `depth` deep (`None`: deeper than a vault looks) a
/// body `height` tall stepping over it puts its hand, units.
pub fn step_hand_in(depth: Option<f32>, height: f32) -> f32 {
    (depth.unwrap_or(f32::INFINITY) * STEP_HAND_SHARE).min(STEP_HAND_IN * height)
}

/// 0 to 1, easing in and out.
fn smooth(u: f32) -> f32 {
    u * u * (3.0 - 2.0 * u)
}

/// The vault that starts this step, if one does. `run` is how it moved
/// across the ground at its last step; `from` the least speed that's a
/// run (halfway from `WalkSpeed` to `RunSpeed`, as the Humanoid plays a
/// run from), and `wish` the move the keys ask for. It starts only on the ground, holding and sliding nothing,
/// running at least that fast toward a wall it may vault, at the distance
/// the rise takes it to the face.
#[allow(clippy::too_many_arguments)]
pub(crate) fn starts(
    world: &World,
    assets: &Assets,
    body: &Body,
    limits: &Limits,
    grip: &Grip,
    fall: &Fall,
    wish: (f32, f32),
    from: f32,
) -> Option<Vault> {
    if !fall.grounded
        || fall.climb.is_some()
        || fall.slide.is_some()
        || fall.run_slide.is_some()
        || fall.vault.is_some()
        || grip.mantle <= limits.step
    {
        return None;
    }
    let [vx, vz] = fall.run;
    let speed = vx.hypot(vz);
    // Walking at least (a creep or a shuffle doesn't step over).
    if !(speed.is_finite() && speed > 1.0) {
        return None;
    }
    let way = [vx / speed, vz / speed];
    // The keys still ask for that way: let go of, it doesn't vault.
    let asked = wish.0.hypot(wish.1);
    if asked <= 1e-6 || (wish.0 * way[0] + wish.1 * way[1]) / asked < TOWARD {
        return None;
    }
    let height = body.height;
    let run = speed > from.max(1.0);
    let highest = body.feet_y + grip.mantle.min(STEP_HIGHEST * height);
    let low = body.feet_y + limits.step;
    if highest <= low {
        return None;
    }
    // The wall's face, along the way it goes, low enough that any wall it
    // might go over is met, and no further than it rises from (the run's
    // rise ahead of its front, or a step over's reach).
    let reach = STEP_REACH * height;
    let ahead = if run {
        (body.radius + speed * UP).max(reach)
    } else {
        reach
    };
    let origin = Vector3::new(body.pivot_x, low + 2.0 * SKIN, body.pivot_z);
    let hit = solid_hit(
        world,
        assets,
        body,
        origin,
        Vector3::new(way[0] * ahead, 0.0, way[1] * ahead),
    )?;
    if hit.distance <= 0.0 || hit.normal.y.abs() >= 0.7 || limits.walkable(hit.normal) {
        return None;
    }
    let wall = climb::across(hit.normal)?;
    let facing = -(way[0] * wall[0] + way[1] * wall[1]);
    if facing < TOWARD {
        return None;
    }
    let top = climb::top_at(world, assets, body, limits, &hit, wall, low, highest)?;
    // How thick it is along the way it goes: the first point behind the
    // face where its top is gone, no further than it steps over.
    let edge = hit.position;
    let widest = 2.0 * body.radius;
    let deepest = widest.max(STEP_DEEPEST * height);
    let mut depth = None;
    let mut behind = 0.1;
    while behind <= deepest + 0.05 {
        let probe = Vector3::new(
            edge.x + way[0] * behind,
            top + SKIN + 0.05,
            edge.z + way[1] * behind,
        );
        if solid_hit(world, assets, body, probe, Vector3::new(0.0, -0.2, 0.0)).is_none() {
            depth = Some(behind);
            break;
        }
        behind += 0.1;
    }
    let depth = depth.filter(|depth| *depth < deepest)?;
    // At a run over a thin wall low enough, its middle past the far face by
    // the end of OVER: the run's vault. Otherwise it steps over.
    let to_face = hit.distance - body.radius;
    let vaults = run
        && depth < widest
        && top <= body.feet_y + HIGHEST * height
        && speed * OVER >= body.radius + depth;
    let course = if vaults {
        // It leaves the ground once the rise at this speed brings its front
        // to the face; further out, it runs on until then.
        if to_face > speed * UP {
            return None;
        }
        // Over a deeper top the hips are over it for longer, sitting lower
        // by the middle: it goes that much higher.
        let crest =
            (top - TUCK * height).max(body.feet_y + HOP * height) + CREST * height + DEEPER * depth;
        Vault {
            speed,
            crest,
            on: UP,
            off: UP + OVER,
            down: SECONDS,
            seconds: SECONDS,
            steps: false,
            ..Vault::default()
        }
    } else {
        if hit.distance > reach {
            return None;
        }
        // Where its middle is as the leading foot goes onto the top, as it
        // pushes off and as it comes down beyond, at the pace it walks.
        let speed = speed.max(STEP_LEAST * height);
        let d = hit.distance;
        let on = (d + (depth * 0.5).min(STEP_IN * height) - STEP_FOOT * height).max(0.3 * d);
        let off = (d + depth - STEP_BEFORE * height).max(on + 0.1);
        let down = d + depth + (STEP_PAST * height).max(body.radius + SKIN);
        let end = d + depth + (STEP_AGAIN * height).max(body.radius + SKIN);
        let crest = (top - STEP_UNDER * height).max(body.feet_y + STEP_RISE * height);
        // The same sink whatever it steps onto (the leading foot stays on
        // the top), and no more than half its rise over a low one.
        let sag = (STEP_SAG * height).min((crest - body.feet_y) * 0.5);
        let early = (top - STEP_EARLY_UNDER * height)
            .max(body.feet_y + STEP_EARLY * height)
            .min(crest);
        let peak = (d + STEP_PEAK_PAST * height) / speed;
        Vault {
            speed,
            crest,
            sag,
            early,
            peak: peak.max(on / speed + 0.05).min(off / speed),
            on: on / speed,
            off: off / speed,
            down: down / speed,
            seconds: end / speed,
            steps: true,
            ..Vault::default()
        }
    };
    if course.seconds > STEP_LONGEST {
        return None;
    }
    let crest = course.crest;
    // Where it comes down, and the ground there: no higher than the crest
    // leaves room for, no lower than a step below where it set off (a
    // drop beyond is left to an ordinary fall, which this isn't yet).
    let end = course.speed * course.seconds;
    let (ex, ez) = (body.pivot_x + way[0] * end, body.pivot_z + way[1] * end);
    let down = solid_hit(
        world,
        assets,
        body,
        Vector3::new(ex, crest + SKIN, ez),
        Vector3::new(0.0, -(crest - body.feet_y + limits.step + SKIN), 0.0),
    )?;
    if !limits.walkable(down.normal) || down.distance <= 0.0 {
        return None;
    }
    let land = down.position.y;
    if (land - body.feet_y).abs() > limits.step {
        return None;
    }
    // The way over is clear: nothing on the top, over it at head height or
    // where it comes down, all the way from here.
    let clear = |y: f32, from: f32, length: f32| {
        let origin = Vector3::new(
            body.pivot_x + way[0] * from,
            y,
            body.pivot_z + way[1] * from,
        );
        solid_hit(
            world,
            assets,
            body,
            origin,
            Vector3::new(way[0] * length, 0.0, way[1] * length),
        )
        .is_none()
    };
    let past = hit.distance + depth + 0.1;
    let span = end + body.radius;
    if !clear(top + SKIN, 0.0, span)
        || !clear(crest + 0.5 * height, 0.0, span)
        || !clear(crest + height - SKIN, 0.0, span)
        || !clear(land + limits.step + SKIN, past, (span - past).max(0.0))
    {
        return None;
    }
    Some(Vault {
        way,
        wall,
        from: body.feet_y,
        top,
        land,
        time: 0.0,
        ..course
    })
}

/// One step of a vault under way: along the course, standing on the
/// ground beyond at its end. The way to face (a facing, 0 is -Z) when it
/// vaulted this step; `None` when no vault is under way.
pub(crate) fn step(world: &mut World, body: &mut Body, fall: &mut Fall, dt: f32) -> Option<f32> {
    let mut vault = fall.vault?;
    let time = (vault.time + dt).min(vault.seconds);
    // The whole step across the ground, the last one too: it runs on at
    // the same speed.
    let along = vault.speed * dt;
    let rise = vault.feet_at(time) - body.feet_y;
    body.shift(world, vault.way[0] * along, rise, vault.way[1] * along);
    vault.time = time;
    fall.run = [vault.way[0] * vault.speed, vault.way[1] * vault.speed];
    fall.velocity = 0.0;
    fall.grounded = false;
    fall.airborne = false;
    fall.landed = None;
    fall.since_ground = 0.0;
    fall.jumps = 0;
    fall.buffer = 0.0;
    fall.cut = false;
    if time >= vault.seconds {
        // Down on the far side: it runs on from the next step, which finds
        // the ground as any walk does.
        fall.vault = None;
        fall.grounded = true;
    } else {
        fall.vault = Some(vault);
    }
    Some((-vault.way[0]).atan2(-vault.way[1]))
}
