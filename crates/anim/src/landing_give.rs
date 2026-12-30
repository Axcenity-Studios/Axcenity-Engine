//! The knees give on landing (2026-12-30): coming down from a fall or a
//! jump, the body goes on down a little after the feet touch, the knees
//! bending, and comes back up, more the faster it came down. A small hop
//! barely shows it ([`GIVE_FROM`], [`GIVE_SHARE`]); the most is
//! [`MOST_GIVE`] of the leg.
//!
//! It is a spring on the hips' height, started at the body's speed into
//! the ground, slower the faster it came down so a high fall bends
//! deeper and longer ([`GIVE`], [`GIVE_SETTLE`]), and the hips go no higher than
//! it: where the clip plays a landing of its own (`Land`, `LandHard`) and
//! bends deeper, the clip's is kept, so the spring only fills the first
//! frames, where the hips stalled while the clip blended in. Going along,
//! the give is smaller ([`ALONG`]) and the feet step on through it: it
//! never moves the box, so it changes nothing of the player's control. A
//! landing roll is left to its clip.
//!
//! [`crate::feet::plant`] runs it with `FootPlacement` on and moves the
//! hips by it before the legs reach the ground, so the knees bend.

use axcenity_core::locomotion::{MoveFrame, MoveKind};

/// How quickly the body comes back up (radians a second, coming down at
/// [`GIVE_AT`] units a second; slower the faster it came down, between
/// [`SLOWEST_GIVE`] and [`GIVE`]) and how much of each bounce it keeps
/// (the damping ratio): from 1.4 m down, the lowest about 0.12 s after the
/// feet touch, back up within about 0.4 s.
pub(crate) const GIVE: f32 = 10.0;
pub(crate) const GIVE_AT: f32 = 15.0;
pub(crate) const SLOWEST_GIVE: f32 = 5.0;
pub(crate) const GIVE_SETTLE: f32 = 0.8;
/// Coming down slower than this (units a second: 3.5 m/s, a little under
/// the Natural preset's jump) the knees don't give; faster, the body goes
/// on down at this share of the speed over it.
pub(crate) const GIVE_FROM: f32 = 10.0;
pub(crate) const GIVE_SHARE: f32 = 0.8;
/// The most the knees give, as a share of the leg's length (about 36 cm,
/// from a fall that a hard landing would take).
pub(crate) const MOST_GIVE: f32 = 0.4;
/// Going along at this speed (units a second) the give is half as much.
pub(crate) const ALONG: f32 = 12.0;
/// How far a spring of [`GIVE_SETTLE`] goes for each unit a second it
/// starts at, times how quickly it swings.
const GIVE_PER_SPEED: f32 = 0.414;

/// How quickly the spring swings after coming down at `fall` units a second.
fn rate(fall: f32) -> f32 {
    (GIVE * GIVE_AT / fall.max(1e-3)).clamp(SLOWEST_GIVE, GIVE)
}

/// Where the give has got to.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Give {
    /// The box's height last frame, and how fast it came down (units a
    /// second, down positive) while it was in the air.
    was: Option<f32>,
    fall: f32,
    in_air: bool,
    /// The clip's hips over the box as the feet touched.
    from: Option<f32>,
    /// The spring: how far down (negative), how fast and how quickly it
    /// swings.
    dip: f32,
    speed: f32,
    rate: f32,
}

impl Give {
    pub(crate) fn busy(&self) -> bool {
        self.dip.abs() > 1e-4 || self.speed.abs() > 1e-3
    }

    /// The give this frame: how far to move the hips down (negative) from
    /// the clip's. `frame` is the movement record, `box_y` the box's height,
    /// `clip` the clip's hips' height over the box, `along` how fast the
    /// box goes along the ground and `leg` the leg's length.
    pub(crate) fn update(
        &mut self,
        frame: Option<MoveFrame>,
        box_y: f32,
        clip: f32,
        along: f32,
        leg: f32,
        seconds: f32,
    ) -> f32 {
        if seconds <= 0.0 {
            return self.offset(clip);
        }
        let falling = self.was.map_or(0.0, |was| (was - box_y) / seconds);
        self.was = Some(box_y);
        let in_air = frame.is_some_and(|frame| !frame.grounded);
        if in_air {
            // Put somewhere new isn't a fall.
            self.fall = if falling.abs() < 400.0 { falling } else { 0.0 };
            self.in_air = true;
        } else if self.in_air {
            self.in_air = false;
            // A roll goes down in its own way, from the first frame.
            let rolling = frame.is_some_and(|frame| frame.kind == MoveKind::Roll);
            let along = if along.is_finite() {
                along.max(0.0)
            } else {
                0.0
            };
            let rate = rate(self.fall);
            let most = leg * MOST_GIVE * rate / GIVE_PER_SPEED;
            let kick =
                ((self.fall - GIVE_FROM).max(0.0) * GIVE_SHARE).min(most) / (1.0 + along / ALONG);
            if kick > 0.0 && !rolling {
                self.speed = -kick;
                self.rate = rate;
                self.from = Some(clip);
            }
        }
        let (mut dip, mut speed) = (self.dip, self.speed);
        let steps = (seconds / (1.0 / 240.0)).ceil().clamp(1.0, 32.0);
        let dt = seconds / steps;
        for _ in 0..steps as usize {
            let rate = self.rate;
            let pull = -rate * rate * dip - 2.0 * GIVE_SETTLE * rate * speed;
            speed += pull * dt;
            dip += speed * dt;
        }
        (self.dip, self.speed) = (dip.min(0.0), speed);
        if !self.busy() {
            *self = Self {
                was: self.was,
                fall: self.fall,
                in_air: self.in_air,
                ..Self::default()
            };
        }
        self.offset(clip)
    }

    /// The hips go no higher than the spring has them, from where the
    /// clip's were as the feet touched, and no lower than the clip's own.
    fn offset(&self, clip: f32) -> f32 {
        let Some(from) = self.from else {
            return 0.0;
        };
        let bent = (clip - from).min(0.0);
        (self.dip - bent).min(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(grounded: bool) -> Option<MoveFrame> {
        Some(MoveFrame {
            kind: if grounded {
                MoveKind::Land
            } else {
                MoveKind::Fall
            },
            grounded,
            ..MoveFrame::default()
        })
    }

    /// Falls `speed` units a second onto the ground with a clip that
    /// doesn't bend, and gives the lowest the hips go (units) and when
    /// (seconds), and where they end.
    fn land(speed: f32, along: f32) -> (f32, f32, f32) {
        let mut give = Give::default();
        let dt = 1.0 / 60.0;
        let mut y = 10.0;
        for _ in 0..10 {
            y -= speed * dt;
            give.update(frame(false), y, 1.0, along, 2.6, dt);
        }
        let (mut lowest, mut when, mut last) = (0.0_f32, 0.0, 0.0);
        for i in 0..60 {
            last = give.update(frame(true), y, 1.0, along, 2.6, dt);
            if last < lowest {
                lowest = last;
                when = i as f32 * dt;
            }
        }
        (lowest, when, last)
    }

    /// A hop barely gives, a plain landing a little, a high one most, and
    /// each comes back up.
    #[test]
    fn the_knees_give_more_the_faster_it_comes_down() {
        let cm = 35.0;
        let (hop, _, _) = land(11.6, 0.0);
        let (plain, when, end) = land(19.2, 0.0);
        let (high, _, _) = land(27.4, 0.0);
        let (running, _, _) = land(19.2, 12.0);
        assert!(hop * cm > -3.0, "a hop gives {} cm", hop * cm);
        assert!(
            (-14.0..-7.0).contains(&(plain * cm)),
            "a plain landing gives {} cm",
            plain * cm
        );
        assert!((0.06..0.18).contains(&when), "lowest at {when} s");
        assert!(end.abs() * cm < 0.5, "comes back up: {} cm", end * cm);
        assert!(
            high < plain && high >= -2.6 * MOST_GIVE - 1e-3,
            "high {high}"
        );
        assert!(
            running > plain * 0.6 && running < plain * 0.4,
            "running gives {} of {}",
            running,
            plain
        );
    }

    /// Where the clip bends deeper than the spring, the clip's is kept.
    #[test]
    fn a_landing_clip_that_bends_deeper_is_kept() {
        let mut give = Give::default();
        let dt = 1.0 / 60.0;
        let mut y = 10.0;
        for _ in 0..10 {
            y -= 27.0 * dt;
            give.update(frame(false), y, 1.0, 0.0, 2.6, dt);
        }
        for i in 0..60 {
            // The clip goes down 1.4 units over 0.2 s and back.
            let t = i as f32 * dt;
            let clip = 1.0 - 1.4 * (t / 0.2).min(1.0) * (1.0 - ((t - 0.2) / 0.6).clamp(0.0, 1.0));
            let off = give.update(frame(true), y, clip, 0.0, 2.6, dt);
            assert!(off <= 0.0);
            let spring_alone = give.dip;
            assert!(
                (clip + off - (1.0 + spring_alone).min(clip)).abs() < 1e-4,
                "frame {i}: the lower of the two"
            );
        }
    }
}
