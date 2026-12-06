//! The leaves' year (climate stage 3): deciduous leaves turn as autumn's
//! cold comes, fall as they turn (faster in storms and frost), lie on the
//! ground as litter that rots away, and come back in spring once enough
//! warmth has built up; low plants dry in the cold and in summer drought.
//! Like the ground's snow it builds up, so it's stepped with it
//! ([`super::ground::Ground::stepped`]).
//!
//! Rates are per day of a 28-day year ([`YEAR_DAYS`]): in a longer year
//! everything takes as many more days, so a climate tuned for its seasons'
//! lengths keeps its look.

use super::model::smoothstep;
use super::{ClimateConfig, ClimateState};

/// The year the leaves' rates are given for, in days (the biomes' year).
pub const YEAR_DAYS: f64 = 28.0;

/// The most of a tree's leaves that fall: a few brown ones hang on all
/// winter (scene's `YEAR` table has 0.95 too).
pub const MOST_FALLEN: f64 = 0.95;

/// How fast leaves come out once spring's warmth is there, and how fast
/// spring's fresh green fades into summer's, shares a (28-day year's) day.
const LEAF_OUT_RATE: f64 = 0.3;
const FRESH_FADES: f64 = 0.12;

/// Degrees above which spring's warmth builds up.
const BUD_BASE: f64 = 5.0;

/// How much faster a storm at full intensity strips leaves, and frost.
const STORM_STRIPS: f64 = 2.0;
const FROST_STRIPS: f64 = 1.0;

/// How much autumn's short days turn leaves by themselves, against 8
/// degrees of cold.
const SHORT_DAYS_TURN: f64 = 0.6;

/// How fast litter's colour browns, a share a day.
const LITTER_BROWNS: f64 = 0.15;

/// How the leaves keep the year: the Climate's leaf properties.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafConfig {
    /// Degrees below which deciduous leaves begin to turn (in the half of
    /// the year after midsummer).
    pub turn_temperature: f64,
    /// The share of their turn they make a day 8 degrees below it.
    pub turn_rate: f64,
    /// The share of a tree's leaves that falls a day once they've turned.
    pub fall_rate: f64,
    /// Degree-days above 5 degrees after midwinter before leaves come out.
    pub bud_warmth: f64,
    /// The share of a full litter that rots away a day (faster warm and
    /// wet, slowly frozen).
    pub litter_decay: f64,
}

impl Default for LeafConfig {
    fn default() -> Self {
        LeafConfig {
            turn_temperature: 10.0,
            turn_rate: 0.25,
            fall_rate: 0.25,
            bud_warmth: 15.0,
            litter_decay: 0.05,
        }
    }
}

/// Where the leaves are in their year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Leaves {
    /// How far deciduous leaves have turned to their autumn colours, 0 to
    /// 1.
    pub turned: f64,
    /// The share of them fallen, 0 to [`MOST_FALLEN`].
    pub fallen: f64,
    /// How fresh spring's new leaves are, 0 to 1.
    pub fresh: f64,
    /// How dry low plants and grass are, 0 to 1.
    pub dry: f64,
    /// How thickly fallen leaves cover the ground, 0 to 1, and the share
    /// of them still bright (the rest brown).
    pub litter: f64,
    pub litter_bright: f64,
    /// How fast leaves are falling now, 0 to 1 (1 at `LeafFallRate` and
    /// above): falling leaf sprites follow it.
    pub dropping: f64,
    /// Degree-days of spring warmth built up since midwinter.
    pub warmth: f64,
}

impl Leaves {
    /// `self` taken `t` of the way to `other`.
    pub fn mix(&self, other: &Leaves, t: f64) -> Leaves {
        let lerp = |a: f64, b: f64| a + (b - a) * t;
        Leaves {
            turned: lerp(self.turned, other.turned),
            fallen: lerp(self.fallen, other.fallen),
            fresh: lerp(self.fresh, other.fresh),
            dry: lerp(self.dry, other.dry),
            litter: lerp(self.litter, other.litter),
            litter_bright: lerp(self.litter_bright, other.litter_bright),
            dropping: lerp(self.dropping, other.dropping),
            warmth: lerp(self.warmth, other.warmth),
        }
    }

    /// The leaves after a step of `days` with the weather `state` and the
    /// ground's `wetness`.
    pub fn stepped(
        &self,
        config: &ClimateConfig,
        state: &ClimateState,
        wetness: f64,
        days: f64,
    ) -> Leaves {
        let leaf = &config.leaves;
        // Days of a 28-day year.
        let days = days * YEAR_DAYS / config.year_length().max(0.1);
        let t = state.temperature;
        // The year from 0 (spring's start) to 4: the days shorten from
        // midsummer (1.5) to midwinter (3.5).
        let year = state.place.season as f64 + state.place.progress;
        let shortening = (1.5..3.5).contains(&year);
        let mut next = *self;

        // Spring: warmth builds up from midwinter until the buds break, and
        // the leaves come out green (into early summer, in a late spring).
        // It's forgotten once autumn is well on, ready for next year.
        if shortening {
            if year >= 2.5 {
                next.warmth = 0.0;
            }
        } else {
            next.warmth += (t - BUD_BASE).max(0.0) * days;
        }
        let leafing = next.warmth >= leaf.bud_warmth.max(0.0) && !(2.0..3.5).contains(&year);
        if leafing && next.fallen > 0.0 {
            let out = LEAF_OUT_RATE * days;
            next.fallen = (next.fallen - out).max(0.0);
            next.turned = (next.turned - out * 2.0).max(0.0);
            next.fresh = (next.fresh + out * 3.0).min(1.0);
        } else {
            next.fresh = (next.fresh - FRESH_FADES * days).max(0.0);
        }
        if shortening {
            // Cold turns the leaves, frost faster, and the short days of
            // autumn turn them even in a mild one.
            let cold = ((leaf.turn_temperature - t) / 8.0).clamp(0.0, 1.5);
            let frost = if t < 0.0 { 0.5 } else { 0.0 };
            let short = SHORT_DAYS_TURN * smoothstep(1.75, 2.75, year);
            next.turned =
                (next.turned + leaf.turn_rate.max(0.0) * (cold + frost + short) * days).min(1.0);
            // Turned leaves fall, stripped faster by storms and frost.
            let ready = smoothstep(0.4, 1.0, next.turned);
            let storm = STORM_STRIPS * state.intensity;
            let frost = if t < -2.0 { FROST_STRIPS } else { 0.0 };
            let falls = leaf.fall_rate.max(0.0) * ready * (1.0 + storm + frost) * days;
            next.fallen = (next.fallen + falls).min(MOST_FALLEN);
        }
        let fell = (next.fallen - self.fallen).max(0.0);
        next.dropping = if days > 0.0 && leaf.fall_rate > 0.0 {
            (fell / days / leaf.fall_rate).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // Low plants dry in the cold and in summer heat without rain, and
        // green again when it's mild and wet.
        let cold = 0.75 * smoothstep(12.0, 0.0, t);
        let drought = 0.5 * smoothstep(22.0, 32.0, t) * (1.0 - wetness);
        let wants = cold.max(drought);
        let toward = 0.3 * days;
        next.dry += (wants - next.dry).clamp(-toward, toward);

        // Litter: what falls lies bright and browns; it rots away, faster
        // warm and wet, slowly frozen.
        let added = fell.min(1.0 - next.litter);
        if next.litter + added > 0.0 {
            next.litter_bright = (next.litter_bright * next.litter + added) / (next.litter + added);
        }
        next.litter += added;
        next.litter_bright = (next.litter_bright - LITTER_BROWNS * days).max(0.0);
        let rots = if t <= 0.0 {
            0.2
        } else {
            (0.5 + t / 15.0) * (0.5 + wetness)
        };
        next.litter = (next.litter - leaf.litter_decay.max(0.0) * rots * days).max(0.0);
        if next.litter <= 0.0 {
            next.litter_bright = 0.0;
        }
        next
    }
}
