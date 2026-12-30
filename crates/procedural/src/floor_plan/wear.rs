//! Wear on buildings (the building gap list's group 7): the stains a
//! house picks up where water, rust, smoke and soil really leave them,
//! as projected decals on its walls. Dark streaks run down from under
//! window sills and copings, rust runs from under metal fixed to the
//! wall, soot blackens the top of a chimney stack and the wall round a
//! dryer vent, rain splashes soil up the foot of a wall, and white salt
//! blooms on brick and stone near the ground and under masonry sills.
//!
//! How much shows is the governing Weathering's (`core::weathering`): its
//! grime for streaks, soot and splash, its rust for rust and its damp for
//! salt. With no Weathering, nothing shows, so a house is new until one
//! ages it.

use axcenity_core::InstanceId;
use glam::{Quat, Vec2, Vec3};

use super::wall_sides::{Finish, outside_finish};
use super::{FixtureKind, Layout, Plan, inside};
use crate::building::{Block, Look};

/// What kind of stain, and so its picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StainKind {
    /// Dark streaks of dirty rain run down from an edge it drips off.
    Streaks,
    /// Orange-brown rust run down from metal.
    Rust,
    /// Black soot, darkest at its top.
    Soot,
    /// Soil splashed up the foot of a wall by rain off the ground.
    Splash,
    /// White salt (efflorescence) dried out of damp masonry.
    Salt,
    /// The grey haze of warm damp lint round a dryer's vent.
    Lint,
}

impl StainKind {
    pub const ALL: [StainKind; 6] = [
        StainKind::Streaks,
        StainKind::Rust,
        StainKind::Soot,
        StainKind::Splash,
        StainKind::Salt,
        StainKind::Lint,
    ];

    pub fn name(self) -> &'static str {
        match self {
            StainKind::Streaks => "Streaks",
            StainKind::Rust => "Rust",
            StainKind::Soot => "Soot",
            StainKind::Splash => "Splash",
            StainKind::Salt => "Salt",
            StainKind::Lint => "Lint",
        }
    }
}

/// How weathered what's stained is, 0 to 1 each (from the governing
/// Weathering: its Age's onset of each, times how much it comes to).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shares {
    pub grime: f32,
    pub rust: f32,
    pub damp: f32,
}

impl Shares {
    /// Feeds these into `hasher`, so what's stained is made again when
    /// they change.
    pub fn hash_into(self, hasher: &mut impl std::hash::Hasher) {
        for share in [self.grime, self.rust, self.damp] {
            hasher.write_u32(share.to_bits());
        }
    }

    fn of(self, kind: StainKind) -> f32 {
        match kind {
            StainKind::Streaks | StainKind::Soot | StainKind::Splash | StainKind::Lint => {
                self.grime
            }
            StainKind::Rust => self.rust,
            StainKind::Salt => self.damp,
        }
    }
}

/// One stain, on the plan: a projected decal's box standing on the
/// surface it's on.
#[derive(Clone, Debug, PartialEq)]
pub struct Stain {
    pub kind: StainKind,
    /// Which of its kind's [`PICTURES`] it shows.
    pub picture: usize,
    /// The middle of its box, on the plan (Y up from the plan's floor).
    pub middle: Vec3,
    /// The way the surface it's on faces, on the plan.
    pub facing: Vec2,
    /// Its picture's width and height, then how deep its box reaches.
    pub size: Vec3,
    /// How strong it is, 0 (none) to 1.
    pub strength: f32,
}

/// Pictures of each kind.
pub const PICTURES: usize = 2;

/// Weaker than this, a stain isn't made.
const FAINTEST: f32 = 0.03;

/// How deep a stain's box reaches, half each way through the face, so
/// a wall's cladding relief is inside it.
const DEPTH: f32 = 0.6;
/// The salt picture that rises from the ground, and the one that hangs
/// under a sill.
const SALT_RISING: usize = 0;
const SALT_HANGING: usize = 1;

/// How tall a splash band is up a wall's foot (about 50 cm), and how far
/// under the ground it starts.
const SPLASH: f32 = 1.4;
const SPLASH_UNDER: f32 = 0.2;

/// The longest one splash decal runs along a wall.
const SPLASH_RUN: f32 = 8.0;

/// The blocks a streak runs down from: sills and copings.
const DRIP_EDGES: [&str; 4] = ["Ledge", "StoneSill", "BrickSill", "Coping"];

/// How wide the streaks beside a downspout are (about 75 cm).
const SPOUT_STREAKS: f32 = 2.2;

/// The most they run down (about 2.5 m): an overflowing gutter wets a
/// long way down.
const SPOUT_STREAK: f32 = 7.0;

/// The most a streak runs down (about 1.2 m).
const LONGEST_STREAK: f32 = 3.5;

/// A number from 0 to 1 that's the same for the same `seed`.
fn hash(seed: f32) -> f32 {
    let s = (seed * 12.9898).sin() * 43_758.547;
    s - s.floor()
}

fn seeded(p: Vec3, salt: f32) -> f32 {
    hash(p.x * 0.731 + p.y * 1.917 + p.z * 0.379 + salt * 3.31)
}

/// The corners of `block` on the plan.
fn corners(block: &Block) -> Vec<Vec3> {
    match &block.look {
        Look::Swept(swept) => swept
            .body
            .positions
            .iter()
            .map(|&p| block.center + block.rotation * Vec3::from(p))
            .collect(),
        _ => {
            let h = block.size / 2.0;
            (0..8)
                .map(|k| {
                    let s = Vec3::new(
                        if k & 1 == 0 { -h.x } else { h.x },
                        if k & 2 == 0 { -h.y } else { h.y },
                        if k & 4 == 0 { -h.z } else { h.z },
                    );
                    block.center + block.rotation * s
                })
                .collect()
        }
    }
}

fn bounds(points: impl IntoIterator<Item = Vec3>) -> Option<(Vec3, Vec3)> {
    points.into_iter().fold(None, |b, p| match b {
        None => Some((p, p)),
        Some((low, high)) => Some((low.min(p), high.max(p))),
    })
}

/// The outside face of a wall near `point` (on the plan): the wall's
/// index, the way out of it, and where along it `point` is. Only an
/// outside wall's (one with a space of the plan on its other side only).
struct OnWall {
    index: usize,
    out: Vec2,
    along: f32,
    /// How far its outside face stands from its middle line.
    face: f32,
}

fn on_wall(plan: &Plan, spaces: &[Vec<Vec2>], point: Vec2, reach: f32) -> Option<OnWall> {
    let (index, along, away) = plan
        .walls
        .iter()
        .enumerate()
        .filter(|(_, wall)| wall.length() > 0.1)
        .filter_map(|(index, wall)| {
            let d = wall.direction();
            let along = (point - wall.start).dot(d);
            if along < -0.1 || along > wall.length() + 0.1 {
                return None;
            }
            let away = (point - wall.start).perp_dot(d).abs();
            (away < wall.thickness / 2.0 + reach).then_some((index, along, away))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))?;
    let _ = away;
    let wall = &plan.walls[index];
    let d = wall.direction();
    let middle = wall.start + d * along.clamp(0.0, wall.length());
    let probe = d.perp() * (wall.thickness / 2.0 + 0.25);
    let closed = |p: Vec2| spaces.iter().any(|space| inside(space, p));
    let out = match (closed(middle + probe), closed(middle - probe)) {
        (true, false) => -d.perp(),
        (false, true) => d.perp(),
        _ => return None,
    };
    Some(OnWall {
        index,
        out,
        along,
        face: wall.thickness / 2.0 + super::cladding::outside_reach(plan, index),
    })
}

/// A stain of `kind` on the wall `on`, `width` wide from `top` down
/// `height`, its middle `along` the wall.
fn on_face(
    plan: &Plan,
    on: &OnWall,
    (kind, picture, strength): (StainKind, usize, f32),
    along: f32,
    (top, width, height): (f32, f32, f32),
) -> Stain {
    let wall = &plan.walls[on.index];
    let at = wall.start + wall.direction() * along + on.out * on.face;
    Stain {
        kind,
        picture,
        middle: Vec3::new(at.x, top - height / 2.0, at.y),
        facing: on.out,
        size: Vec3::new(width, height, DEPTH),
        strength,
    }
}

/// Whether masonry, where salt blooms: brick, stone, block, concrete,
/// earth.
fn masonry(finish: Finish) -> bool {
    matches!(
        finish,
        Finish::Brick
            | Finish::OldBrick
            | Finish::Fieldstone
            | Finish::Ashlar
            | Finish::Ledgestone
            | Finish::ConcreteBlock
            | Finish::LimewashedBrick
            | Finish::Concrete
            | Finish::Adobe
    )
}

/// What `item` (a PlanWall, PlanOpening, PlanChimney or PlanFixture of
/// `plan`, made of `blocks` on the plan) is stained with, as `shares`
/// weather it. Anything else, or a new house, has none.
pub fn wear_stains(
    plan: &Plan,
    layout: &Layout,
    item: InstanceId,
    blocks: &[Block],
    shares: Shares,
) -> Vec<Stain> {
    let mut out = Vec::new();
    if StainKind::ALL
        .iter()
        .all(|&kind| shares.of(kind) < FAINTEST)
    {
        return out;
    }
    let spaces = layout.spaces(plan);
    let strength = |kind: StainKind, p: Vec3, salt: f32| {
        let share = shares.of(kind);
        if share < FAINTEST {
            return None;
        }
        // Full by about two thirds of what the Weathering comes to, some a
        // little fainter than others, as no two stains are alike.
        Some((share * 1.5).min(1.0) * (0.75 + 0.25 * seeded(p, salt)))
    };
    // Streaks under sills and copings; salt under masonry sills too.
    for block in blocks.iter().filter(|b| DRIP_EDGES.contains(&b.name)) {
        let Some((low, high)) = bounds(corners(block)) else {
            continue;
        };
        let middle = (low + high) / 2.0;
        let Some(on) = on_wall(plan, &spaces, Vec2::new(middle.x, middle.z), 1.0) else {
            continue;
        };
        let wall = &plan.walls[on.index];
        let d = wall.direction();
        // Its length along the wall.
        let ends = [low, high].map(|p| (Vec2::new(p.x, p.z) - wall.start).dot(d));
        let (from, to) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        let ground = plan.ground_at(Vec2::new(middle.x, middle.z));
        let room = low.y - ground - 0.2;
        if room < 0.5 {
            continue;
        }
        let pieces: Vec<(f32, f32)> = if block.name == "Coping" {
            // A coping drips along its whole length: a streak every few
            // units, not all the same.
            let n = ((to - from) / 5.0).ceil().max(1.0) as usize;
            (0..n)
                .filter(|&k| seeded(middle, k as f32) < 0.75)
                .map(|k| {
                    let step = (to - from) / n as f32;
                    let w = step * (0.45 + 0.4 * seeded(middle, k as f32 + 0.5));
                    (from + step * (k as f32 + 0.5), w)
                })
                .collect()
        } else {
            vec![((from + to) / 2.0, (to - from) * 1.02)]
        };
        for (k, (along, width)) in pieces.into_iter().enumerate() {
            let salt = k as f32;
            let height = (LONGEST_STREAK * (0.55 + 0.45 * seeded(middle, salt + 1.0))).min(room);
            let picture = usize::from(seeded(middle, salt + 2.0) < 0.5);
            if let Some(s) = strength(StainKind::Streaks, middle, salt + 3.0) {
                out.push(on_face(
                    plan,
                    &on,
                    (StainKind::Streaks, picture, s),
                    along,
                    (low.y, width, height),
                ));
            }
            let masonry_sill = matches!(block.name, "StoneSill" | "BrickSill" | "Coping");
            if masonry_sill
                && seeded(middle, salt + 4.0) < 0.6
                && let Some(s) = strength(StainKind::Salt, middle, salt + 5.0)
            {
                out.push(on_face(
                    plan,
                    &on,
                    (StainKind::Salt, SALT_HANGING, s),
                    along,
                    (low.y - 0.05, width * 0.9, (height * 0.6).min(room)),
                ));
            }
        }
    }
    // Streaks down the wall from under the eave beside each downspout,
    // where its gutter's outlet leaks and overflows. (An eave without a
    // gutter drips clear of the wall, its overhang sheltering it.) A
    // downspout comes in two pieces when it has a head: one spout.
    let mut spouts: Vec<(Vec3, Vec3)> = Vec::new();
    for block in blocks.iter().filter(|b| b.name == "Downspout") {
        let Some((low, high)) = bounds(corners(block)) else {
            continue;
        };
        let near = |(l, h): &(Vec3, Vec3)| {
            l.x - 1.5 < high.x && low.x < h.x + 1.5 && l.z - 1.5 < high.z && low.z < h.z + 1.5
        };
        match spouts.iter_mut().find(|spout| near(spout)) {
            Some(spout) => *spout = (spout.0.min(low), spout.1.max(high)),
            None => spouts.push((low, high)),
        }
    }
    for (low, high) in spouts {
        // Where it runs down the wall: its foot.
        let foot = Vec2::new((low.x + high.x) / 2.0, (low.z + high.z) / 2.0);
        let Some(on) = on_wall(plan, &spaces, foot, 2.5) else {
            continue;
        };
        let seed = Vec3::new(foot.x, high.y, foot.y);
        let ground = plan.ground_at(foot);
        let room = high.y - ground - 0.3;
        if room < 1.0 {
            continue;
        }
        let width = SPOUT_STREAKS * (0.8 + 0.4 * seeded(seed, 11.0));
        let height = (SPOUT_STREAK * (0.6 + 0.4 * seeded(seed, 12.0))).min(room);
        let picture = usize::from(seeded(seed, 13.0) < 0.5);
        // Darker than a sill's: a gutter pours, a sill only drips.
        if let Some(s) = strength(StainKind::Streaks, seed, 14.0) {
            out.push(on_face(
                plan,
                &on,
                (StainKind::Streaks, picture, (s * 1.3).min(1.0)),
                on.along,
                (high.y, width, height),
            ));
        }
    }
    // Soot under a chimney's crown, round the top of its stack.
    if let Some(stack) = blocks
        .iter()
        .filter(|b| b.name == "ChimneyStack")
        .max_by(|a, b| a.center.y.total_cmp(&b.center.y))
    {
        let top = blocks
            .iter()
            .filter(|b| b.name == "ChimneyCrown")
            .filter_map(|b| bounds(corners(b)).map(|(low, _)| low.y))
            .fold(stack.center.y + stack.size.y / 2.0, f32::min);
        let height = (stack.size.y * 0.7).min(3.0);
        for (k, axis) in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]
            .into_iter()
            .enumerate()
        {
            let normal = stack.rotation * axis;
            let half = (stack.size * axis.abs()).length() / 2.0;
            let width = (stack.size
                * (Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * axis).abs())
            .length();
            let face = stack.center + normal * half;
            let Some(s) = strength(StainKind::Soot, face, k as f32) else {
                continue;
            };
            out.push(Stain {
                kind: StainKind::Soot,
                picture: k % PICTURES,
                middle: Vec3::new(face.x, top - height / 2.0, face.z),
                facing: Vec2::new(normal.x, normal.z).normalize_or_zero(),
                size: Vec3::new(width * 1.02, height, DEPTH),
                strength: s,
            });
        }
    }
    // Under (or round) what's fixed to the wall.
    if let Some(fixture) = plan.fixtures.iter().find(|f| f.id == item)
        && let Some((low, high)) = bounds(blocks.iter().flat_map(corners))
    {
        // A meter's box and an air conditioner's disconnect box on the
        // wall rust, not the conduit or the unit standing on the ground.
        // (The disconnect's first three pieces are its box, hood and
        // switch; its conduit down to the unit follows.)
        let boxed = |keep: &dyn Fn(&str) -> bool, pieces: usize| {
            bounds(
                blocks
                    .iter()
                    .filter(|b| keep(b.name))
                    .take(pieces)
                    .flat_map(corners),
            )
        };
        let (low, high) = match fixture.kind {
            FixtureKind::ElectricMeter => boxed(
                &|name| name.starts_with("Meter") && name != "MeterConduit",
                usize::MAX,
            ),
            FixtureKind::AirConditioner => boxed(&|name| name == "AcDisconnect", 3),
            _ => None,
        }
        .unwrap_or((low, high));
        let middle = (low + high) / 2.0;
        let width = {
            let wide = high - low;
            wide.x.max(wide.z)
        };
        if let Some(on) = on_wall(plan, &spaces, Vec2::new(middle.x, middle.z), 2.0) {
            let ground = plan.ground_at(Vec2::new(middle.x, middle.z));
            let room = low.y - ground - 0.1;
            let picture = usize::from(seeded(middle, 1.0) < 0.5);
            let made = match fixture.kind {
                // The meter's box and the air conditioner's disconnect.
                // As wide as the box, its runs either side of the
                // conduit out of its middle.
                FixtureKind::ElectricMeter | FixtureKind::AirConditioner => Some((
                    StainKind::Rust,
                    low.y,
                    width * 1.1,
                    (2.6 * (0.7 + 0.3 * seeded(middle, 2.0))).min(room),
                )),
                // A lamp's rusting bracket.
                FixtureKind::WallLantern | FixtureKind::WallSconce => Some((
                    StainKind::Rust,
                    low.y,
                    width * 0.5,
                    (1.4 * (0.7 + 0.3 * seeded(middle, 2.0))).min(room),
                )),
                // The tap drips down the wall under it.
                FixtureKind::HoseTap => {
                    Some((StainKind::Streaks, low.y, width * 1.4, room.min(2.0)))
                }
                // The dryer's warm damp lint greys the wall round it and
                // under it.
                FixtureKind::DryerVent => Some((
                    StainKind::Lint,
                    high.y + width * 0.5,
                    width * 2.4,
                    (high.y - low.y + width * 0.5 + 1.4).min(high.y + width * 0.5 - ground),
                )),
            };
            if let Some((kind, top, width, height)) = made
                && height > 0.3
                && let Some(s) = strength(kind, middle, 3.0)
            {
                out.push(on_face(
                    plan,
                    &on,
                    (kind, picture, s),
                    on.along,
                    (top, width, height),
                ));
            }
        }
    }
    // A wall's foot: soil splashed up it, and salt on masonry.
    if let Some(index) = plan.wall_index(item)
        && let wall = &plan.walls[index]
        && wall.length() > 1.0
        && let Some(on) = on_wall(plan, &spaces, (wall.start + wall.end) / 2.0, 0.1)
        && on.index == index
    {
        let d = wall.direction();
        let length = wall.length();
        // Doorways in it, the soil doesn't splash across.
        let doorways: Vec<(f32, f32)> = plan
            .openings
            .iter()
            .filter(|o| o.wall == Some(wall.id) && o.sill < 0.5)
            .filter_map(|o| plan.hole(o))
            .map(|h| (h.from - h.trim, h.to + h.trim))
            .collect();
        let mut runs = vec![(0.2, length - 0.2)];
        for &(a, b) in &doorways {
            runs = runs
                .into_iter()
                .flat_map(|(from, to)| {
                    if b <= from || a >= to {
                        vec![(from, to)]
                    } else {
                        vec![(from, a), (b, to)]
                    }
                })
                .filter(|(from, to)| to - from > 0.5)
                .collect();
        }
        let finish = outside_finish(plan, index).map(|side| side.finish);
        for (r, (from, to)) in runs.into_iter().enumerate() {
            let n = ((to - from) / SPLASH_RUN).ceil().max(1.0) as usize;
            let step = (to - from) / n as f32;
            for k in 0..n {
                let along = from + step * (k as f32 + 0.5);
                let point = wall.start + d * along;
                let ground = plan.ground_at(point);
                // Only where the wall stands on the ground (not an upper
                // floor's).
                if ground < -3.0 {
                    continue;
                }
                let seed = Vec3::new(point.x, r as f32, point.y);
                let picture = usize::from(seeded(seed, 1.0) < 0.5);
                if let Some(s) = strength(StainKind::Splash, seed, 2.0) {
                    let height = SPLASH * (0.8 + 0.4 * seeded(seed, 3.0));
                    out.push(on_face(
                        plan,
                        &on,
                        (StainKind::Splash, picture, s),
                        along,
                        (ground + height - SPLASH_UNDER, step * 1.04, height),
                    ));
                }
                // Salt above the splash on masonry, here and there.
                if finish.is_some_and(masonry)
                    && seeded(seed, 4.0) < 0.5
                    && let Some(s) = strength(StainKind::Salt, seed, 5.0)
                {
                    let height = 1.6 + 1.2 * seeded(seed, 6.0);
                    let width = (step * (0.5 + 0.4 * seeded(seed, 7.0))).max(2.5);
                    let shift = (seeded(seed, 8.0) - 0.5) * (step - width).max(0.0);
                    out.push(on_face(
                        plan,
                        &on,
                        (StainKind::Salt, SALT_RISING, s),
                        along + shift,
                        (ground - SPLASH_UNDER + height, width, height),
                    ));
                }
            }
        }
    }
    out
}

/// A value 0 to 1 for the lattice point `(x, y)`, mixed as integers so no
/// two nearby points (nor lines of them) match.
fn lattice(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Value noise at `p` (repeating every `period` along x), 0 to 1.
fn noise(p: Vec2, period: f32) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let at = |dx: f32, dy: f32| {
        let x = (cell.x + dx).rem_euclid(period);
        lattice(x as i32, (cell.y + dy) as i32)
    };
    let s = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let top = at(0.0, 0.0) + (at(1.0, 0.0) - at(0.0, 0.0)) * s.x;
    let bottom = at(0.0, 1.0) + (at(1.0, 1.0) - at(0.0, 1.0)) * s.x;
    top + (bottom - top) * s.y
}

/// Noise over a few octaves, 0 to 1, repeating across every `period`.
fn fbm(p: Vec2, period: f32) -> f32 {
    let (mut sum, mut weight, mut scale) = (0.0, 0.5, 1.0);
    for _ in 0..4 {
        sum += weight * noise(p * scale, period * scale);
        weight *= 0.5;
        scale *= 2.0;
    }
    sum / 0.9375
}

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The picture of `kind` numbered `index` (below [`PICTURES`]): its width,
/// height and RGBA pixels, row by row from the top. Its alpha is the
/// stain's shape; its colour is the stain's own.
pub fn stain_picture(kind: StainKind, index: usize) -> (u32, u32, Vec<u8>) {
    let (w, h) = match kind {
        StainKind::Splash => (256u32, 128u32),
        StainKind::Salt => (192, 192),
        _ => (128, 256),
    };
    let seed = index as f32 * 31.7 + kind as usize as f32 * 7.3 + 1.0;
    let colour = match kind {
        StainKind::Streaks => [46.0, 42.0, 37.0],
        StainKind::Rust => [138.0, 66.0, 22.0],
        StainKind::Soot => [24.0, 22.0, 21.0],
        StainKind::Splash => [74.0, 60.0, 46.0],
        StainKind::Salt => [236.0, 233.0, 224.0],
        StainKind::Lint => [92.0, 88.0, 82.0],
    };
    // Runs down from its top edge: across (0 to 1), width (a share of the
    // picture's width), how far down (share) and how strong.
    let runs: Vec<(f32, f32, f32, f32)> = match kind {
        StainKind::Streaks => (0..14)
            .map(|i| {
                let r = |salt: f32| hash(seed + i as f32 * 5.1 + salt);
                (
                    0.04 + 0.92 * r(0.1),
                    0.015 + 0.06 * r(0.2),
                    0.25 + 0.75 * r(0.3),
                    0.35 + 0.65 * r(0.4),
                )
            })
            .collect(),
        StainKind::Rust => (0..5)
            .map(|i| {
                let r = |salt: f32| hash(seed + i as f32 * 5.1 + salt);
                // Off the box's sides and corners, either side of what
                // comes out of its middle (a meter's conduit).
                let side = if i % 2 == 0 { 0.1 } else { 0.62 };
                (
                    side + 0.26 * r(0.1),
                    0.1 + 0.1 * r(0.2),
                    0.35 + 0.65 * r(0.3),
                    0.7 + 0.3 * r(0.4),
                )
            })
            .collect(),
        StainKind::Soot => (0..10)
            .map(|i| {
                let r = |salt: f32| hash(seed + i as f32 * 5.1 + salt);
                (
                    0.03 + 0.94 * r(0.1),
                    0.03 + 0.08 * r(0.2),
                    0.4 + 0.6 * r(0.3),
                    0.4 + 0.5 * r(0.4),
                )
            })
            .collect(),
        _ => Vec::new(),
    };
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let grain = fbm(
                Vec2::new(u * 9.0, v * 9.0 * h as f32 / w as f32) + seed,
                9.0,
            );
            let fine = fbm(
                Vec2::new(u * 40.0, v * 40.0 * h as f32 / w as f32) + seed * 2.0,
                40.0,
            );
            // Its sides fade off, so it has no edge on the wall.
            let sides = smoothstep(0.0, 0.08, u) * smoothstep(0.0, 0.08, 1.0 - u);
            let streaked = |runs: &[(f32, f32, f32, f32)]| {
                runs.iter()
                    .fold(0.0f32, |most, &(at, width, length, strong)| {
                        // Wandering a little as it runs down, and wider low.
                        let middle = at + 0.015 * (v * 11.0 + at * 30.0).sin();
                        let spread = width * (1.0 + v * 0.6);
                        let across = ((u - middle) / spread).abs();
                        if across >= 1.0 || v >= length {
                            return most;
                        }
                        let fade = (1.0 - v / length).powf(1.3);
                        most.max(strong * fade * (1.0 - across * across))
                    })
            };
            let alpha = match kind {
                StainKind::Streaks => {
                    // A grey wash under the whole edge, the streaks below it.
                    let wash = 0.45 * (1.0 - smoothstep(0.0, 0.35 + 0.25 * grain, v));
                    let streaks = streaked(&runs);
                    (wash.max(streaks) * (0.8 + 0.3 * fine)).min(1.0) * sides
                }
                StainKind::Rust => {
                    // From a stain along its top (the box's lower edge),
                    // running down.
                    let source = 0.75
                        * smoothstep(0.0, 0.015, v)
                        * (1.0 - smoothstep(0.02, 0.08, v))
                        * (1.0 - smoothstep(0.2 + 0.1 * grain, 0.42, (u - 0.5).abs()));
                    // A paler orange wash spread under it all.
                    let wash = 0.3
                        * smoothstep(0.0, 0.04, v)
                        * (1.0 - smoothstep(0.0, 0.55 + 0.25 * grain, v))
                        * (1.0 - smoothstep(0.15 + 0.1 * grain, 0.42, (u - 0.5).abs()));
                    // Raised, so its thin runs and wash read as rust and not
                    // a faint line.
                    ((source.max(streaked(&runs)).max(wash) * (0.8 + 0.35 * fine)).min(1.0) * sides)
                        .powf(0.65)
                }
                StainKind::Soot => {
                    // Black under the crown, its lower edge ragged, smoke
                    // streaked down from it.
                    let edge = 0.3 + 0.35 * grain;
                    let band = 1.0 - smoothstep(edge - 0.2, edge, v);
                    (0.85 * band).max(0.6 * streaked(&runs)) * (0.88 + 0.15 * fine).min(1.0) * sides
                }
                StainKind::Splash => {
                    // Thickest at the ground, specks and patches above.
                    let up = 1.0 - v;
                    let body = (1.0 - smoothstep(0.0, 0.45 + 0.4 * grain, up)).powf(1.4);
                    let dots = fbm(Vec2::new(u * 110.0, v * 55.0) + seed * 3.0, 110.0);
                    let specks =
                        0.6 * smoothstep(0.66, 0.78, dots) * (1.0 - smoothstep(0.3, 0.9, up));
                    (0.75 * body).max(specks) * (0.85 + 0.25 * grain).min(1.0) * sides
                }
                StainKind::Lint => {
                    // A soft haze round the vent (about a third of the way
                    // down), reaching further below it than above.
                    let below = if v > 0.3 {
                        (v - 0.3) / 0.7
                    } else {
                        (0.3 - v) / 0.3
                    };
                    let d = Vec2::new((u - 0.5) / (0.42 + 0.08 * grain), below).length();
                    let haze = 1.0 - smoothstep(0.25, 1.0, d);
                    0.7 * haze * haze * (0.75 + 0.35 * fine)
                }
                StainKind::Salt => {
                    // A chalky haze risen from below: strongest low, a
                    // ragged top, soft sides, and denser blotches in it.
                    // The second hangs from above instead, under a sill.
                    let v = if index == 0 { v } else { 1.0 - v };
                    let top = 0.2 + 0.45 * fbm(Vec2::new(u * 3.0, seed), 3.0);
                    let rise = smoothstep(top, top + 0.45, v);
                    // Its sides wander in and out as it rises.
                    let ragged = 0.3 + 0.2 * fbm(Vec2::new(v * 4.0, seed + 7.0), 4.0);
                    let sides = smoothstep(0.0, ragged, u.min(1.0 - u));
                    // Patches longer than tall, as salt comes out brick by
                    // brick along the courses, on a turned grid so the
                    // noise's own squares don't show as diamonds.
                    let turned = |x: f32, y: f32| Vec2::new(x * 0.8 - y * 0.6, x * 0.6 + y * 0.8);
                    let bricks = fbm(turned(u * 5.0, v * 16.0) + seed * 3.0, 1000.0);
                    let speckle = fbm(turned(u * 23.0, v * 31.0) + seed * 5.0, 1000.0);
                    let blotch = smoothstep(0.35, 0.8, bricks * 0.7 + speckle * 0.3);
                    rise * sides * (0.25 + 0.6 * blotch) * (1.0 - 0.35 * v * v)
                }
            }
            .clamp(0.0, 1.0);
            // A little darker or lighter here and there.
            let shade = 0.85 + 0.3 * grain;
            for &c in &colour {
                pixels.push((c * shade).clamp(0.0, 255.0) as u8);
            }
            pixels.push((alpha * 255.0) as u8);
        }
    }
    (w, h, pixels)
}

/// Where stain picture `kind` `index` is kept (made in memory, never a
/// file).
pub fn stain_texture(kind: StainKind, index: usize) -> String {
    format!(":runtime/wear/{}-{index}.png", kind.name().to_lowercase())
}
