//! A **PlanRamp** (world building; Paul's building list, item 3): a ramp
//! from `Start` up to `End` on the plan, `Width` wide, climbing `Rise`
//! from `Base`, never steeper than 1 up in `Slope` along (12, the usual
//! limit for a wheelchair ramp), with a flat rest landing `LandingLength`
//! long after every `MostRise` of climb.
//!
//! Its line is what it has: a line too short to climb `Rise` that gently
//! climbs only what fits ([`Ramp::climb`]). The climb is split into equal
//! stretches, as few as `MostRise` allows, each as long as the line less
//! the landings leaves it ([`Ramp::stretches`]). It's solid down to the
//! floor, a wedge over a box on each stretch, and railed on the sides
//! `Railing` asks (`PlanStairRailing`, seen walking up), the rail
//! following the slope with a post at each end of a stretch.

use super::railings::{self, Sides};
use super::*;

/// One PlanRamp, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Ramp {
    pub id: InstanceId,
    pub start: Vec2,
    pub end: Vec2,
    pub width: f32,
    /// Units up its foot stands, and units it's asked to climb.
    pub base: f32,
    pub rise: f32,
    /// The gentlest it may be: units along for each unit up.
    pub slope: f32,
    /// The most it climbs between rest landings, and how long they are.
    pub most_rise: f32,
    pub landing: f32,
    pub railing: Sides,
    pub railing_height: f32,
    pub railing_style: railings::Style,
    pub material: Material,
    /// A material file it's drawn with instead, if any.
    pub variant: Option<String>,
    pub color: Color3,
}

/// One stretch of a ramp: from `from` to `to` units along its line, from
/// `low` to `high` above its foot (the same for a landing).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub from: f32,
    pub to: f32,
    pub low: f32,
    pub high: f32,
}

impl Ramp {
    /// How long its line is.
    pub fn length(&self) -> f32 {
        self.start.distance(self.end)
    }

    /// How many stretches climbing `climb` takes.
    fn stretch_count(&self, climb: f32) -> usize {
        ((climb / self.most_rise) - 1e-4).ceil().max(1.0) as usize
    }

    /// How high it climbs: its `rise`, or as much as its line has room
    /// for at its slope with the landings it'd need.
    pub fn climb(&self) -> f32 {
        let length = self.length();
        let mut best = 0.0_f32;
        for n in 1..=100 {
            let sloped = length - (n - 1) as f32 * self.landing;
            if sloped <= 0.0 {
                break;
            }
            best = best.max((n as f32 * self.most_rise).min(sloped / self.slope));
        }
        self.rise.min(best).max(0.0)
    }

    /// Its stretches up, landings between, from its foot to its top.
    pub fn stretches(&self) -> Vec<Stretch> {
        let climb = self.climb();
        let length = self.length();
        if climb < 0.01 || length < 0.1 {
            return Vec::new();
        }
        let n = self.stretch_count(climb);
        let run = (length - (n - 1) as f32 * self.landing) / n as f32;
        let up = climb / n as f32;
        let mut out = Vec::new();
        let mut at = 0.0;
        for k in 0..n {
            let low = up * k as f32;
            if k > 0 {
                out.push(Stretch {
                    from: at,
                    to: at + self.landing,
                    low,
                    high: low,
                });
                at += self.landing;
            }
            out.push(Stretch {
                from: at,
                to: at + run,
                low,
                high: low + up,
            });
            at += run;
        }
        out
    }

    /// The way up it, on the plan.
    fn direction(&self) -> Vec2 {
        (self.end - self.start).normalize_or_zero()
    }

    /// What it covers on the plan, anticlockwise.
    pub fn outline(&self) -> Vec<Vec2> {
        let side = self.direction().perp() * self.width / 2.0;
        let mut corners = vec![
            self.start - side,
            self.end - side,
            self.end + side,
            self.start + side,
        ];
        if area(&corners) < 0.0 {
            corners.reverse();
        }
        corners
    }
}

/// What `ramp` makes, on the plan: each stretch solid down to the floor
/// (a wedge over a box; a landing a box), and its railings.
pub fn ramp_blocks(ramp: &Ramp) -> Vec<Block> {
    let d = ramp.direction();
    let mut out = Vec::new();
    if d == Vec2::ZERO {
        return out;
    }
    let look = part(ramp.material, ramp.color, 0.0).with_variant(ramp.variant.as_deref());
    let frame = Frame {
        origin: ramp.start,
        x: d,
        z: d.perp(),
    };
    let w = ramp.width;
    let stretches = ramp.stretches();
    for s in &stretches {
        let (low, high) = (ramp.base + s.low, ramp.base + s.high);
        let name = if s.high > s.low { "Ramp" } else { "Landing" };
        // Solid down to the floor, or to the ground its foot stands on
        // below it.
        let bottom = ramp.base.min(0.0);
        out.extend(frame.block(
            name,
            (s.from, s.to),
            (bottom, low),
            (-w / 2.0, w / 2.0),
            &look,
        ));
        if high - low < 0.01 {
            continue;
        }
        // A wedge is tall at its +Z end: up the ramp, X across so the
        // axes stay right-handed.
        let middle = ramp.start + d * (s.from + s.to) / 2.0;
        let along = Vec3::new(d.x, 0.0, d.y);
        out.push(Block {
            name: "Ramp",
            center: Vec3::new(middle.x, (low + high) / 2.0, middle.y),
            rotation: Quat::from_mat3(&glam::Mat3::from_cols(Vec3::Y.cross(along), Vec3::Y, along)),
            size: Vec3::new(w, high - low, s.to - s.from),
            look: as_wedge(&look),
        });
    }
    let mut railing = Vec::new();
    let mut rails = railings::Rails::new(&mut railing, &look, ramp.railing_height);
    rails.style = ramp.railing_style;
    let inset = w / 2.0 - railings::INSET;
    for left in [true, false] {
        if !ramp.railing.has(left) {
            continue;
        }
        let toward = if left { -d.perp() } else { d.perp() };
        let last = stretches.len().saturating_sub(1);
        for (k, s) in stretches.iter().enumerate() {
            // At the ramp's foot and top, its posts stand wholly on it.
            let grade = (s.high - s.low) / (s.to - s.from).max(0.01);
            let from = if k == 0 {
                s.from + railings::INSET
            } else {
                s.from
            };
            let to = if k == last {
                s.to - railings::INSET
            } else {
                s.to
            };
            let a = ramp.start + d * from + toward * inset;
            let b = ramp.start + d * to + toward * inset;
            let floors = (
                ramp.base + s.low + grade * (from - s.from),
                ramp.base + s.high - grade * (s.to - to),
            );
            rails.post(a, floors.0);
            rails.post(b, floors.1);
            rails.sloped(a, b, floors);
        }
    }
    drop(rails);
    out.append(&mut railing);
    out.truncate(MAX_BLOCKS);
    out
}
