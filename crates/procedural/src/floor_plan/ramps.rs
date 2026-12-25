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
use super::ramp_chains;
use super::undersides::{self, Kit, Span, SupportKind, Underside};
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
    // Stair styles and undersides:
    /// What's under it: filled in (the default), on posts, or nothing.
    pub underside: Underside,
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
    /// A ramp as a new PlanRamp is (its class's defaults), `id`.
    pub fn standard(id: InstanceId) -> Ramp {
        Ramp {
            id,
            start: Vec2::ZERO,
            end: Vec2::new(0.0, 30.0),
            width: 4.0,
            base: 0.0,
            rise: 2.0,
            slope: 12.0,
            most_rise: 2.2,
            landing: 4.4,
            railing: Sides {
                left: true,
                right: true,
            },
            railing_height: 2.6,
            railing_style: railings::Style::Porch,
            material: Material::Concrete,
            variant: None,
            color: Color3::new(0.62, 0.62, 0.6),
            underside: Underside::Solid,
        }
    }

    /// How long its line is.
    pub fn length(&self) -> f32 {
        self.start.distance(self.end)
    }

    /// How many stretches climbing `climb` takes.
    fn stretch_count(&self, climb: f32) -> usize {
        ((climb / self.most_rise) - 1e-4).ceil().max(1.0) as usize
    }

    /// The most it can climb along `length` of its line at its slope,
    /// with the rest landings that would need.
    pub fn fits(&self, length: f32) -> f32 {
        let mut best = 0.0_f32;
        for n in 1..=100 {
            let sloped = length - (n - 1) as f32 * self.landing;
            if sloped <= 0.0 {
                break;
            }
            best = best.max((n as f32 * self.most_rise).min(sloped / self.slope));
        }
        best
    }

    /// How high it climbs: its `rise`, or as much as its line has room
    /// for at its slope with the landings it'd need.
    pub fn climb(&self) -> f32 {
        self.rise.min(self.fits(self.length())).max(0.0)
    }

    /// Its stretches up, landings between, from its foot to its top.
    pub fn stretches(&self) -> Vec<Stretch> {
        if self.length() < 0.1 {
            return Vec::new();
        }
        self.stretches_along((0.0, self.length()), self.climb())
    }

    /// The stretches climbing `climb` between `from` and `to` units along
    /// its line: as few as `MostRise` allows, equal, landings between.
    /// Nothing for no climb.
    pub(super) fn stretches_along(&self, (from, to): (f32, f32), climb: f32) -> Vec<Stretch> {
        let length = to - from;
        if climb < 0.01 || length < 0.1 {
            return Vec::new();
        }
        let n = self.stretch_count(climb);
        let run = (length - (n - 1) as f32 * self.landing) / n as f32;
        let up = climb / n as f32;
        let mut out = Vec::new();
        let mut at = from;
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
    pub fn direction(&self) -> Vec2 {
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

/// Units thick, square to its slope: a ramp's or landing's slab when
/// it isn't filled in underneath (a 6-inch concrete slab).
const RAMP_SLAB: f32 = 0.44;

/// Units a ramp's landings sit lower than the one before's, where the
/// two overlap round a turn: one top face seen, not two fighting.
const UNDER: f32 = 0.003;

/// What `ramp` makes, on the plan: each stretch solid down to the floor
/// (a wedge over its underside; a landing over its underside), its share
/// of the landings it shares with the ramps it joins, and, at the foot of
/// a run of them, the run's railings (see [`super::ramp_chains`]).
pub fn ramp_blocks(plan: &Plan, ramp: &Ramp) -> Vec<Block> {
    let d = ramp.direction();
    let mut out = Vec::new();
    let Some(index) = plan.ramps.iter().position(|r| r.id == ramp.id) else {
        return out;
    };
    if d == Vec2::ZERO {
        return out;
    }
    let pieces = ramp_chains::ramp_pieces(&plan.ramps);
    let piece = &pieces[index];
    let look = part(ramp.material, ramp.color, 0.0).with_variant(ramp.variant.as_deref());
    let frame = Frame {
        origin: ramp.start,
        x: d,
        z: d.perp(),
    };
    let w = ramp.width;
    // Solid down to the floor, or to the ground its run's foot stands on
    // below it.
    let run = ramp_chains::ramp_run(&pieces, index);
    let bottom = pieces[run[0]].foot.min(piece.foot).min(0.0);
    let lower = if piece.depth % 2 == 1 { UNDER } else { 0.0 };
    for s in &piece.stretches {
        let (low, high) = (piece.foot + s.low, piece.foot + s.high);
        let landing = high - low < 0.01;
        let name = if landing { "Landing" } else { "Ramp" };
        let top = if landing { low - lower } else { low };
        // Stair styles and undersides: a slab on posts, or on nothing.
        if ramp.underside != Underside::Solid {
            let at = |x: f32, up: f32| {
                let p = ramp.start + d * x;
                Vec3::new(p.x, up, p.y)
            };
            let (top_low, top_high) = if landing { (top, top) } else { (low, high) };
            out.extend(undersides::slab(
                name,
                at(s.from, top_low),
                at(s.to, top_high),
                w,
                RAMP_SLAB,
                &look,
            ));
            let span = Span {
                from: ramp.start + d * s.from,
                to: ramp.start + d * s.to,
                width: w,
                under: (top_low - RAMP_SLAB, top_high - RAMP_SLAB),
                ground: bottom,
            };
            let kit = Kit {
                kind: SupportKind::Concrete,
                look: look.clone(),
                middle: false,
            };
            undersides::under(&mut out, &span, ramp.underside, &kit);
            continue;
        }
        out.extend(ramp_underside(
            &frame,
            name,
            (s.from, s.to),
            (bottom, top),
            w,
            &look,
        ));
        if landing {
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
    if let Some(run) = ramp_chains::railed_run(&pieces, index) {
        let paths = ramp_chains::side_paths(&plan.ramps, &pieces, &run);
        let mut railing = Vec::new();
        let mut rails = railings::Rails::new(&mut railing, &look, ramp.railing_height);
        rails.style = ramp.railing_style;
        for path in ramp_chains::share_rails(&paths) {
            ramp_chains::edge_railing(&mut rails, &path);
        }
        drop(rails);
        out.append(&mut railing);
    }
    out.truncate(MAX_BLOCKS);
    out
}

/// What holds up a stretch of ramp or landing from `along.0` to
/// `along.1` (units along its line in `frame`), `width` wide, from
/// `bottom` up to `top`: solid, a box down to the ground.
fn ramp_underside(
    frame: &Frame,
    name: &'static str,
    along: (f32, f32),
    (bottom, top): (f32, f32),
    width: f32,
    look: &Look,
) -> Option<Block> {
    frame.block(
        name,
        along,
        (bottom, top),
        (-width / 2.0, width / 2.0),
        look,
    )
}
