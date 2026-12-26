//! Garden walls (building gap list item 9): the PlanFence styles built of
//! masonry instead of posts and rails.
//!
//! - **BrickWall**: a one brick (9 inch) wall in the wall finishes' brick
//!   (`Finish::Brick`, its bricks standing out of the mortar), piers a
//!   brick and a half square at most 10 ft apart, a double tile creasing
//!   under a brick-on-edge coping, stone caps on the piers and a ball on
//!   each gate pier.
//! - **StoneWall**: an 18 inch mortared fieldstone wall
//!   (`Finish::Fieldstone`), cope stones standing on edge along its top,
//!   square stone piers only at its ends, turns and gates.
//! - **StuccoWall**: rendered block (`Finish::Stucco`), 9 inches with its
//!   render, pilasters at most 10 ft apart, a precast cap along it and
//!   hipped caps on the pilasters.
//!
//! Each face is laid as the house's walls are ([`face_finish`]), so the
//! bricks and stones line up with the same texture and stop cut straight
//! at a pier, a step or the coping. A wall stands in the ground under it
//! (`BURY`), its bays follow the slope or step down it as a fence's do,
//! and a gate hangs between two heavier piers: boarded for brick, five
//! barred for stone, ornamental metal for stucco.

use super::*;
use std::f32::consts::TAU;
use std::sync::OnceLock;

use crate::floor_plan::wall_sides::{Finish, Units, face_finish};

/// Units deep each pier face's shell is: the four meet at its corners
/// without lying over each other (`pier`).
const SHELL: f32 = 0.03;

/// The stone of caps and copings: a pale limestone or precast.
const CAP_STONE: Color3 = Color3::new(0.76, 0.74, 0.69);
/// Clay creasing tiles.
const TILE_CLAY: Color3 = Color3::new(0.5, 0.29, 0.22);
/// Lime mortar.
const MORTAR: Color3 = Color3::new(0.7, 0.67, 0.6);
/// Clay brick, where the wall isn't in the brick finish's own file.
const CLAY: Color3 = Color3::new(0.6, 0.36, 0.26);
/// Weathered fieldstone, where the wall isn't in its finish's own file:
/// the photo's own average.
const FIELDSTONE: Color3 = Color3::new(0.51, 0.46, 0.36);
/// How each tone of a brick or stone tints its picture: clean, dirtier,
/// lichen green, sun-faded, darker.
const WEATHER: [(f32, f32, f32); TONES as usize] = [
    (1.0, 1.0, 1.0),
    (0.88, 0.87, 0.85),
    (0.9, 0.95, 0.86),
    (1.04, 1.03, 1.02),
    (0.8, 0.8, 0.79),
];
/// Cope stones, lit from above, read warmer than the wall's faces: a
/// little cooler and darker than its picture.
const COPE_TINT: (f32, f32, f32) = (0.86, 0.87, 0.92);
/// Sides round a stone ball.
const BALL_SIDES: usize = 28;

impl Style {
    /// Whether it's a garden wall (masonry), not a fence.
    pub fn is_wall(self) -> bool {
        matches!(
            self,
            Style::BrickWall | Style::StoneWall | Style::StuccoWall
        )
    }

    /// The wall finish a garden wall's faces are laid in.
    pub(super) fn wall_finish(self) -> Option<Finish> {
        match self {
            Style::BrickWall => Some(Finish::Brick),
            Style::StoneWall => Some(Finish::Fieldstone),
            Style::StuccoWall => Some(Finish::Stucco),
            _ => None,
        }
    }

    /// Half a garden wall's thickness.
    fn wall_half(self) -> f32 {
        MM * match self {
            Style::BrickWall => 107.5,
            Style::StoneWall => 225.0,
            _ => 115.0,
        }
    }

    /// Units its coping stands on its wall's top.
    fn coping(self) -> f32 {
        MM * match self {
            // Two tile courses, a bed and a brick on edge.
            Style::BrickWall => 146.0,
            // A bed and cope stones up to 220 mm.
            Style::StoneWall => 220.0,
            _ => 50.0,
        }
    }

    /// How far its piers rise over its wall's top, a gate pier's more,
    /// and how tall the cap on top is.
    fn pier_top(self, gate: bool) -> (f32, f32) {
        let (rise, cap) = match (self, gate) {
            (Style::BrickWall, false) => (180.0, 95.0),
            (Style::BrickWall, true) => (300.0, 95.0),
            (Style::StoneWall, false) => (100.0, 110.0),
            (Style::StoneWall, true) => (250.0, 110.0),
            (_, false) => (100.0, 150.0),
            (_, true) => (250.0, 150.0),
        };
        (rise * MM, cap * MM)
    }
}

impl Builder<'_> {
    /// A run of garden wall through `posts`, as [`Builder::run`] makes a
    /// fence's: piers where its style has them (every post for brick and
    /// stucco; the ends, turns and gates for stone), its last left out
    /// unless `last`, the wall between them.
    pub(super) fn wall_run(&mut self, posts: &[Vec2], gated: (bool, bool), last: bool) {
        if posts.len() < 2 {
            return;
        }
        let count = posts.len();
        let bays: Vec<(f32, f32)> = posts.windows(2).map(|w| self.bases(w[0], w[1])).collect();
        // Half the pier at each post, if one stands there (drawn here, or
        // by the fence starting at its last).
        let mut piers = vec![None; count];
        for (i, &at) in posts.iter().enumerate() {
            let gate = (i == 0 && gated.0) || (i + 1 == count && gated.1);
            let end = i == 0 || i + 1 == count;
            let turn = !end && {
                let before = (at - posts[i - 1]).normalize_or_zero();
                let after = (posts[i + 1] - at).normalize_or_zero();
                before.dot(after) < 0.996
            };
            if !(gate || end || turn || self.style != Style::StoneWall) {
                continue;
            }
            let half = if gate {
                self.style.gate_post_half()
            } else {
                self.style.post_half()
            };
            piers[i] = Some(half);
            if i + 1 == count && !last && !gate {
                continue;
            }
            let level = [
                i.checked_sub(1).map(|b| bays[b].1),
                bays.get(i).map(|b| b.0),
            ]
            .into_iter()
            .flatten()
            .fold(f32::MIN, f32::max);
            let along = if i + 1 < count {
                posts[i + 1] - at
            } else {
                at - posts[i - 1]
            };
            self.pier(at, (self.ground)(at), Some(level), gate, along);
        }
        for (j, (w, &bases)) in posts.windows(2).zip(&bays).enumerate() {
            // Into the piers a little, so no seam shows at their faces.
            let into = |half: Option<f32>| half.map_or(0.0, |h| (h - 20.0 * MM).max(0.0));
            self.wall_bay(w[0], w[1], bases, (into(piers[j]), into(piers[j + 1])));
        }
    }

    /// The material its faces are laid in: the builder's (the style's
    /// finish unless the fence names its own), with the finish's bricks or
    /// stones standing out only where it's that finish's own file.
    /// The finish's bricks or stones, if its faces are in that finish's
    /// own file (so its picture can be cut up for copings).
    fn own_units(&self) -> Option<Units> {
        let finish = self.style.wall_finish()?;
        let own = finish.material_file();
        if own.is_none() || own != self.variant {
            return None;
        }
        match finish {
            Finish::Brick => Some(Units::Brick),
            Finish::Fieldstone => Some(Units::Fieldstone),
            _ => None,
        }
    }

    /// The look of a brick or stone cut from the wall's own picture in
    /// tone `k` (`WEATHER`), or else of `plain` in the builder's
    /// material, and the picture's spots to cut from (none for `plain`).
    fn unit_look(
        &self,
        k: u32,
        plain: Color3,
    ) -> (Material, Color3, Option<String>, Option<&'static [Spot]>) {
        match self.own_units() {
            Some(set) => {
                let (mut r, mut g, mut b) = WEATHER[k as usize];
                if set == Units::Fieldstone {
                    (r, g, b) = (r * COPE_TINT.0, g * COPE_TINT.1, b * COPE_TINT.2);
                }
                let c = self.color;
                let tint = Color3::new((c.r * r).min(1.0), (c.g * g).min(1.0), (c.b * b).min(1.0));
                (self.material, tint, self.variant.clone(), Some(spots(set)))
            }
            // In the wall's own material and colour, a tone each.
            None => {
                let color = if self.variant.is_none() && self.color == Color3::new(1.0, 1.0, 1.0) {
                    plain
                } else {
                    self.color
                };
                (
                    self.material,
                    shade(color, k, false),
                    self.variant.clone(),
                    None,
                )
            }
        }
    }

    fn masonry_look(&self) -> (Look, Option<super::super::wall_sides::Relief>) {
        let finish = self.style.wall_finish();
        let own = finish.and_then(Finish::material_file);
        let relief = finish
            .filter(|_| own.is_some() && own == self.variant)
            .and_then(Finish::relief);
        (self.part(0), relief)
    }

    /// One face of masonry along the line from `a` to `b`, looking out
    /// along `n` (level, unit): from `lows` up to `tops` at `a` and `b`,
    /// `near` to `far` out from the line.
    fn masonry(
        &mut self,
        name: &'static str,
        (a, b): (Vec2, Vec2),
        n: Vec2,
        (lows, tops): ((f32, f32), (f32, f32)),
        (near, far): (f32, f32),
    ) {
        // Across the face to its right seen from outside, as a wall's
        // skin is laid: X along it, Y up, out along Z.
        let u = Vec3::new(n.y, 0.0, -n.x);
        let across = |p: Vec2| p.x * n.y - p.y * n.x;
        let outline = [
            Vec2::new(across(a), lows.0),
            Vec2::new(across(b), lows.1),
            Vec2::new(across(b), tops.1),
            Vec2::new(across(a), tops.0),
        ];
        let base = a.dot(n);
        let (look, relief) = self.masonry_look();
        self.out.extend(face_finish(
            name,
            (u, Vec3::new(n.x, 0.0, n.y)),
            &outline,
            (base + near, base + far),
            relief,
            &look,
        ));
    }

    /// A pier (or a stone wall's end, turn or gate post) at `at` on
    /// `ground`, its top over a wall standing on `level` (the ground if
    /// none), its faces square to `along`: four masonry faces, each a
    /// thin shell (the two along the wall reaching past the two across it
    /// by their bricks' depth, so the corners close), a cap, and a ball
    /// on a brick gate pier.
    pub(super) fn pier(
        &mut self,
        at: Vec2,
        ground: f32,
        level: Option<f32>,
        gate: bool,
        along: Vec2,
    ) {
        let d = along.try_normalize().unwrap_or(Vec2::X);
        let n = d.perp();
        let half = if gate {
            self.style.gate_post_half()
        } else {
            self.style.post_half()
        };
        let (rise, cap) = self.style.pier_top(gate);
        let top = level.unwrap_or(ground).max(ground) + self.height + rise;
        let stand = self.masonry_look().1.map_or(0.0, |r| r.out());
        // Its foot under the ground at its lowest corner, on a slope too.
        let reach = half + stand;
        let lowest = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)]
            .into_iter()
            .map(|(i, j)| (self.ground)(at + (d * i + n * j) * reach))
            .fold(ground, f32::min);
        let (low, high) = (lowest - BURY, top - cap);
        let name = if gate { "GatePier" } else { "WallPier" };
        let heights = ((low, low), (high, high));
        for side in [1.0, -1.0] {
            // Along the wall's faces, past the corners.
            let reach = half + stand;
            let line = (at - d * reach, at + d * reach);
            self.masonry(name, line, n * side, heights, (half - SHELL, half));
            // Across its ends, between those.
            let reach = half - SHELL;
            let line = (at - n * reach, at + n * reach);
            self.masonry(name, line, d * side, heights, (half - SHELL, half));
        }
        // The cap: a slab over its faces with a weathered top.
        let over = half + stand + 40.0 * MM;
        let section: Vec<(f32, f32, f32)> = match self.style {
            // A flat slab, its top weathered a little to shed the rain.
            Style::BrickWall => vec![
                (over, over, 0.0),
                (over, over, cap - 25.0 * MM),
                (over - 15.0 * MM, over - 15.0 * MM, cap),
            ],
            Style::StoneWall => vec![
                (over, over, 0.0),
                (over, over, cap - 20.0 * MM),
                (over - 20.0 * MM, over - 20.0 * MM, cap),
            ],
            _ => vec![
                (over, over, 0.0),
                (over, over, 60.0 * MM),
                (over - 25.0 * MM, over - 25.0 * MM, 60.0 * MM),
                (over - 25.0 * MM, over - 25.0 * MM, 85.0 * MM),
                (half * 0.5, half * 0.5, cap),
            ],
        };
        let rotation = turn(d);
        let stone = own_solid(square_stack(&section), Material::Concrete, CAP_STONE);
        self.out.push(solid_block(
            "PierCap",
            &stone,
            Vec3::new(at.x, high, at.y),
            rotation,
        ));
        if gate && self.style == Style::BrickWall {
            // A stone ball on a square plinth and a round collar.
            let plinth = half * 0.62;
            let foot = Vec3::new(at.x, top, at.y);
            let block = own_solid(
                square_stack(&[(plinth, plinth, 0.0), (plinth, plinth, 45.0 * MM)]),
                Material::Concrete,
                CAP_STONE,
            );
            self.out
                .push(solid_block("PierFinial", &block, foot, rotation));
            let r = half * 0.5;
            let base = 45.0 * MM;
            let mut section = vec![(half * 0.46, base), (half * 0.46, base + 30.0 * MM)];
            let neck = base + 45.0 * MM;
            section.push((half * 0.24, neck));
            let middle = neck + r * 0.92;
            let start = (-0.92f32).asin();
            for k in 0..=24 {
                let t = start + (FRAC_PI_2 - start) * k as f32 / 24.0;
                section.push((r * t.cos(), middle + r * t.sin()));
            }
            let ball = own_solid(smooth_round(&section), Material::Concrete, CAP_STONE);
            self.out
                .push(solid_block("PierFinial", &ball, foot, rotation));
        }
    }

    /// The wall between the posts at `a` and `b`, standing on `bases` as
    /// a fence's bay does, its ends `trim` in from the posts (into the
    /// piers there): its two faces from under the ground up to its
    /// coping, and the coping.
    fn wall_bay(&mut self, a: Vec2, b: Vec2, bases: (f32, f32), trim: (f32, f32)) {
        let Some(d) = (b - a).try_normalize() else {
            return;
        };
        let n = d.perp();
        let length = a.distance(b);
        let (from, to) = (trim.0, length - trim.1);
        if to - from < 0.05 {
            return;
        }
        let (pa, pb) = (a + d * from, a + d * to);
        let base = |s: f32| bases.0 + (bases.1 - bases.0) * (s / length).clamp(0.0, 1.0);
        // Its foot a straight line under the ground all along.
        let (ga, gb) = ((self.ground)(pa), (self.ground)(pb));
        let dip = (1..8)
            .map(|k| {
                let t = k as f32 / 8.0;
                ga + (gb - ga) * t - (self.ground)(pa.lerp(pb, t))
            })
            .fold(0.0f32, f32::max);
        let lows = (ga - BURY - dip, gb - BURY - dip);
        let coping = self.style.coping();
        let tops = (
            base(from) + self.height - coping,
            base(to) + self.height - coping,
        );
        let half = self.style.wall_half();
        for side in [1.0, -1.0] {
            self.masonry("GardenWall", (pa, pb), n * side, (lows, tops), (0.0, half));
        }
        let stand = self.masonry_look().1.map_or(0.0, |r| r.out());
        // A point `s` along the bay, `y` over its wall's top there.
        let h = self.height;
        let at = |s: f32, y: f32| {
            let p = a + d * s;
            Vec3::new(p.x, base(s) + h - coping + y, p.y)
        };
        let lay = |name, y: f32, (across, tall): (f32, f32), color: Color3| {
            beam(
                name,
                at(from, y + tall / 2.0),
                at(to, y + tall / 2.0),
                (across, tall),
                &part(Material::Concrete, color, 0.0),
            )
        };
        let wall = half * 2.0 + stand * 2.0;
        match self.style {
            Style::BrickWall => {
                // A double tile creasing oversailing 40 mm, then a brick on
                // edge course on a bed of mortar.
                let tile = 12.0 * MM;
                let over = wall + 80.0 * MM;
                self.out.extend(
                    [
                        lay("Coping", tile, (wall + 30.0 * MM, 10.0 * MM), MORTAR),
                        lay("Coping", 34.0 * MM, (wall - 20.0 * MM, 105.0 * MM), MORTAR),
                    ]
                    .into_iter()
                    .flatten(),
                );
                self.creasing(a, d, (from, to), &at, (over, 0.0), 0);
                self.creasing(a, d, (from, to), &at, (over, tile + 10.0 * MM), 1);
                self.bricks_on_edge(a, d, (from, to), &at, wall);
            }
            Style::StoneWall => {
                // A mortar bed, a little in from the stones' faces.
                let bed = shade(MORTAR, 1, true);
                self.out
                    .extend(lay("Coping", 0.0, (half * 2.0 - 10.0 * MM, 30.0 * MM), bed));
                self.cope_stones(a, d, (from, to), &at, wall);
            }
            _ => {
                // A precast cap 2 inches thick, an inch over each face.
                self.out
                    .extend(lay("WallCap", 0.0, (wall + 50.0 * MM, coping), CAP_STONE));
            }
        }
    }

    /// The brick on edge course along a brick wall's top, `span` along
    /// from `a` the way `d`: bricks 3 inches thick standing across it,
    /// `wide` across, in a few tones, one model a tone.
    fn bricks_on_edge(
        &mut self,
        a: Vec2,
        d: Vec2,
        (from, to): (f32, f32),
        at: &dyn Fn(f32, f32) -> Vec3,
        wide: f32,
    ) {
        let (pitch, joint, tall) = (75.0 * MM, 10.0 * MM, 102.5 * MM);
        let count = ((to - from) / pitch).round().max(1.0) as usize;
        let step = (to - from) / count as f32;
        let rotation = turn(d);
        let mut tones: Vec<Body> = (0..TONES).map(|_| Body::default()).collect();
        let cut = self.unit_look(0, CLAY).3;
        for i in 0..count {
            let s = from + step * (i as f32 + 0.5);
            let p = a + d * s;
            let k = tone_index(p, i as u32) as usize;
            let middle = at(s, 44.0 * MM + tall / 2.0);
            let half = Vec3::new((step - joint) / 2.0, tall / 2.0, wide / 2.0 - 2.0 * MM);
            // Each its own brick of the picture.
            let spot = cut.map(|spots| spots[pick(p, i as u32, spots.len())]);
            add_box(&mut tones[k], middle, half, rotation, |_| Vec3::ZERO, spot);
        }
        for (k, body) in tones.into_iter().enumerate() {
            let (material, color, variant, _) = self.unit_look(k as u32, CLAY);
            self.out
                .extend(mesh_block("Coping", body, material, color, variant));
        }
    }

    /// A course of creasing tiles along a brick wall's top, `span` along
    /// from `a` the way `d`, `wide` across with their underside `y` over
    /// the wall's top: 265 mm clay tiles 12 mm thick with 5 mm joints,
    /// the `course`th of two laid half a tile on, each cut from one of
    /// the finish's bricks and darker than them.
    fn creasing(
        &mut self,
        a: Vec2,
        d: Vec2,
        (from, to): (f32, f32),
        at: &dyn Fn(f32, f32) -> Vec3,
        (wide, y): (f32, f32),
        course: u32,
    ) {
        let (length, joint, thick) = (265.0 * MM, 5.0 * MM, 12.0 * MM);
        let rotation = turn(d);
        let mut tones: Vec<Body> = (0..TONES).map(|_| Body::default()).collect();
        let cut = self.unit_look(0, TILE_CLAY).3;
        let mut s = from - course as f32 * length / 2.0;
        let mut i = 0u32;
        while s < to {
            let (start, end) = (s.max(from), (s + length - joint).min(to));
            if end - start > 0.01 {
                let middle = (start + end) / 2.0;
                let p = a + d * middle;
                let half = Vec3::new((end - start) / 2.0, thick / 2.0, wide / 2.0);
                let spot = cut.map(|spots| spots[pick(p, 100 + course + i, spots.len())]);
                let k = tone_index(p, 100 + i) as usize;
                add_box(
                    &mut tones[k],
                    at(middle, y + thick / 2.0),
                    half,
                    rotation,
                    |_| Vec3::ZERO,
                    spot,
                );
            }
            s += length;
            i += 1;
        }
        for (k, body) in tones.into_iter().enumerate() {
            let (material, color, variant, cut) = self.unit_look(k as u32, TILE_CLAY);
            // Fired darker than the bricks.
            let color = if cut.is_some() {
                Color3::new(color.r * 0.72, color.g * 0.68, color.b * 0.66)
            } else {
                color
            };
            self.out
                .extend(mesh_block("Creasing", body, material, color, variant));
        }
    }

    /// Cope stones standing on edge along a stone wall's top: rough slabs
    /// 1 1/2 to 3 1/2 inches thick and 5 to 8 tall, tight together, tall and short ones
    /// mixed (cock and hen), `wide` across.
    fn cope_stones(
        &mut self,
        a: Vec2,
        d: Vec2,
        (from, to): (f32, f32),
        at: &dyn Fn(f32, f32) -> Vec3,
        wide: f32,
    ) {
        let rotation = turn(d);
        let mut tones: Vec<Body> = (0..TONES).map(|_| Body::default()).collect();
        let cut = self.unit_look(0, FIELDSTONE).3;
        let mut s = from;
        let mut i = 0u32;
        let bed = 30.0 * MM;
        while s < to - 40.0 * MM {
            let p = a + d * s;
            let pick_of = |k: u32| tone_index(p, 20 + k) as f32 / (TONES - 1) as f32;
            let thick = ((40.0 + 50.0 * pick_of(0)) * MM).min(to - s - 6.0 * MM);
            let tall = if i.is_multiple_of(2) { 185.0 } else { 150.0 } + 35.0 * pick_of(1) - 15.0;
            let tall = tall * MM;
            let across = wide - (20.0 + 35.0 * pick_of(2)) * MM;
            let middle = at(s + thick / 2.0, bed + tall / 2.0)
                + rotation * Vec3::Z * ((pick_of(3) - 0.5) * 20.0 * MM);
            let faces = rough_stone(p, Vec3::new(thick / 2.0, tall / 2.0, across / 2.0));
            let spot = cut.map(|spots| spots[pick(p, i, spots.len())]);
            add_solid(
                &mut tones[tone_index(p, i) as usize],
                middle,
                rotation,
                &faces,
                spot,
            );
            s += thick + (5.0 + 9.0 * pick_of(4)) * MM;
            i += 1;
        }
        for (k, body) in tones.into_iter().enumerate() {
            let (material, color, variant, _) = self.unit_look(k as u32, FIELDSTONE);
            self.out
                .extend(mesh_block("CopeStone", body, material, color, variant));
        }
    }

    /// A gate in a garden wall between the posts at `hinge` and `latch`:
    /// its leaves between the gate piers' faces, as the fence style its
    /// wall is hung with builds them (boards for brick, five bars for
    /// stone, ornamental metal for stucco).
    pub(super) fn wall_gate(&mut self, hinge: Vec2, latch: Vec2, double: bool) {
        let Some(d) = (latch - hinge).try_normalize() else {
            return;
        };
        let post = self.style.gate_post_half();
        let span = hinge.distance(latch) - post * 2.0;
        if span < 0.3 {
            return;
        }
        let (style, color, height) = match self.style {
            Style::BrickWall => (
                Style::Privacy,
                Style::Privacy.finish().1,
                self.height - 100.0 * MM,
            ),
            Style::StoneWall => (
                Style::Ranch,
                Color3::new(0.62, 0.6, 0.56),
                self.height.min(Style::Ranch.height()),
            ),
            _ => (
                Style::Metal,
                Style::Metal.finish().1,
                self.height - 50.0 * MM,
            ),
        };
        let look = FenceLook {
            height: height.max(0.5),
            color,
            flip: self.side < 0.0,
            ..FenceLook::new(style)
        };
        let mut leaves = Vec::new();
        {
            let mut leaf = Builder::new(&mut leaves, self.ground, &look);
            let first = hinge + d * post;
            let parts: Vec<(Vec2, f32, bool)> = if double {
                let w = span / 2.0;
                vec![(first, w, false), (first + d * w, w, true)]
            } else {
                vec![(first, span, false)]
            };
            for (from, width, mirrored) in parts {
                let width = width - SWING_GAP * 1.5;
                let start = from + d * SWING_GAP;
                let ground = (0..=4)
                    .map(|k| (leaf.ground)(start + d * width * k as f32 / 4.0))
                    .fold(f32::MIN, f32::max);
                leaf.leaf(start, d, width, ground, (mirrored, double));
            }
        }
        self.out.extend(leaves);
    }
}

/// A solid of its own (not the builder's material): `body` in `material`
/// and `color`.
fn own_solid(body: Body, material: Material, color: Color3) -> Arc<Swept> {
    Arc::new(Swept {
        body,
        path: vec![Vec3::ZERO, Vec3::Y],
        closed: false,
        material,
        color,
        variant: None,
        transparency: 0.0,
        wire: None,
        dull: false,
    })
}

/// `body` (in the world's space) as one block round its middle, none if
/// it's empty.
fn mesh_block(
    name: &'static str,
    body: Body,
    material: Material,
    color: Color3,
    variant: Option<String>,
) -> Option<Block> {
    if body.indices.is_empty() {
        return None;
    }
    let size = size_of(&body);
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    );
    let center = (low + high) / 2.0;
    let body = centred(body);
    Some(Block {
        name,
        center,
        rotation: Quat::IDENTITY,
        size,
        look: Look::Swept(Arc::new(Swept {
            variant,
            ..(*own_solid(body, material, color)).clone()
        })),
    })
}

/// Adds to `body` a box round `center`, `half` its half size along
/// `rotation`'s axes, each corner (`c`: bit 0 X, 1 Y, 2 Z) moved by
/// `jitter(c)` in its own axes ([`add_solid`]).
fn add_box(
    body: &mut Body,
    center: Vec3,
    half: Vec3,
    rotation: Quat,
    jitter: impl Fn(usize) -> Vec3,
    spot: Option<Spot>,
) {
    let corner = |c: usize| {
        let sign = |bit: usize| if c & bit != 0 { 1.0 } else { -1.0 };
        Vec3::new(sign(1) * half.x, sign(2) * half.y, sign(4) * half.z) + jitter(c)
    };
    let faces: Vec<Vec<Vec3>> = [
        [0, 2, 6, 4],
        [1, 5, 7, 3],
        [0, 4, 5, 1],
        [2, 3, 7, 6],
        [0, 1, 3, 2],
        [4, 6, 7, 5],
    ]
    .iter()
    .map(|quad| quad.iter().map(|&c| corner(c)).collect())
    .collect();
    add_solid(body, center, rotation, &faces, spot);
}

/// Adds to `body` the solid of `faces` (each a polygon round its middle,
/// in its own axes, round its middle), placed at `center` turned by
/// `rotation`: flat-shaded, its corners a hull for its collision. Each
/// face's texture is cut from `spot` on its finish's map at its real
/// size, the face's longer side along the spot's (so a brick shows a
/// brick's face, a stone a stone's); else laid along it in the world.
fn add_solid(
    body: &mut Body,
    center: Vec3,
    rotation: Quat,
    faces: &[Vec<Vec3>],
    spot: Option<Spot>,
) {
    let corners: Vec<Vec3> = faces.iter().flatten().copied().collect();
    if corners.is_empty() {
        return;
    }
    let middle = corners.iter().copied().sum::<Vec3>() / corners.len() as f32;
    let world = |p: Vec3| center + rotation * p;
    for face in faces {
        if face.len() < 3 {
            continue;
        }
        let mut q = face.clone();
        let mid = q.iter().copied().sum::<Vec3>() / q.len() as f32;
        let normal: Vec3 = (0..q.len())
            .map(|i| (q[i] - mid).cross(q[(i + 1) % q.len()] - mid))
            .sum();
        if normal.dot(mid - middle) < 0.0 {
            q.reverse();
        }
        // Its texture: the two of the solid's axes it lies most along.
        let n = normal.abs();
        let axes: (Axis, Axis) = if n.x >= n.y && n.x >= n.z {
            (|p| p.z, |p| p.y)
        } else if n.y >= n.z {
            (|p| p.z, |p| p.x)
        } else {
            (|p| p.x, |p| p.y)
        };
        let reach = |f: Axis| q.iter().map(|&p| f(p - mid).abs()).fold(0.0f32, f32::max);
        let (ra, rb) = (reach(axes.0), reach(axes.1));
        let local = |p: Vec3| rotation.inverse() * (p - center);
        let uv = |p: Vec3| -> Vec2 {
            let l = local(p);
            match spot {
                Some(spot) => {
                    let (mut a, mut b) = (axes.0(l - mid), axes.1(l - mid));
                    let (mut ea, mut eb) = (ra, rb);
                    if ea < eb {
                        (a, b, ea, eb) = (b, a, eb, ea);
                    }
                    let scale = (spot.half.x / ea.max(1e-4))
                        .min(spot.half.y / eb.max(1e-4))
                        .min(1.0);
                    let on = spot.middle + Vec2::new(a, b) * scale;
                    // The skin's V runs down the map.
                    Vec2::new(on.x, -on.y)
                }
                None => Vec2::new(p.x + p.z, p.y),
            }
        };
        let centre = world(mid);
        for i in 0..q.len() {
            let (p, r) = (world(q[i]), world(q[(i + 1) % q.len()]));
            triangle(body, [centre, p, r], uv);
        }
    }
    body.pieces
        .push(corners.iter().map(|&p| world(p).into()).collect());
}

/// One of a solid's own axes: how far a point is along it.
type Axis = fn(Vec3) -> f32;

/// A rough cope stone `half` its half size (thick along X, tall up Y,
/// across the wall along Z) as faces round its middle: its two broad
/// faces split, its top uneven and broken at its corners, its sides a
/// little off square, by `seed`.
fn rough_stone(seed: Vec2, half: Vec3) -> Vec<Vec<Vec3>> {
    let r = |k: u32| tone_index(seed, 60 + k) as f32 / (TONES - 1) as f32 - 0.5;
    // Round its edge seen along the wall: up one side, over the top in
    // `TOP` steps, down the other; the same for both broad faces (split
    // flat, a little out of true) but for a few millimetres over the top.
    const TOP: u32 = 5;
    let profile: Vec<Vec2> = {
        let mut points = vec![
            Vec2::new(-half.z + r(1) * 6.0 * MM, -half.y),
            Vec2::new(half.z + r(3) * 6.0 * MM, -half.y),
            Vec2::new(half.z + r(6) * 8.0 * MM, r(5) * 16.0 * MM),
        ];
        for k in 0..TOP {
            let t = k as f32 / (TOP - 1) as f32;
            let z = half.z * (1.0 - 2.0 * t);
            // Broken back at the corners, the top wandering between.
            let (z, drop) = if k == 0 || k == TOP - 1 {
                (
                    z - z.signum() * (12.0 + 10.0 * r(10 + k)) * MM,
                    (16.0 + 16.0 * r(20 + k)) * MM,
                )
            } else {
                (z + r(30 + k) * 12.0 * MM, r(35 + k) * 22.0 * MM)
            };
            points.push(Vec2::new(z, half.y - drop));
        }
        points.push(Vec2::new(-half.z + r(15) * 8.0 * MM, r(14) * 16.0 * MM));
        points
    };
    let ring = |face: u32| -> Vec<Vec3> {
        let side = if face == 0 { -half.x } else { half.x };
        let (lean, skew) = (r(50 + face) * 0.08, r(52 + face) * 0.05);
        profile
            .iter()
            .enumerate()
            .map(|(k, p)| {
                let lift = if p.y > half.y * 0.5 {
                    r(54 + face * 10 + k as u32) * 8.0 * MM
                } else {
                    0.0
                };
                Vec3::new(side + lean * p.y + skew * p.x, p.y + lift, p.x)
            })
            .collect()
    };
    let (front, back) = (ring(0), ring(1));
    let mut faces = vec![front.clone(), back.clone()];
    let k = front.len();
    for i in 0..k {
        let j = (i + 1) % k;
        // Two triangles each: the quad's four corners needn't be flat.
        faces.push(vec![front[i], front[j], back[j]]);
        faces.push(vec![front[i], back[j], back[i]]);
    }
    faces
}

/// A rectangle (units, as [`Units::shapes`]) inside one of a finish's
/// bricks or stones, to cut a small piece's texture from.
#[derive(Clone, Copy, Debug)]
struct Spot {
    middle: Vec2,
    half: Vec2,
}

/// The spots of `set`'s bricks or stones: each one's box, shrunk round
/// its middle until it lies inside it, a little in from its edges.
fn spots(set: Units) -> &'static [Spot] {
    static BRICK: OnceLock<Vec<Spot>> = OnceLock::new();
    static STONE: OnceLock<Vec<Spot>> = OnceLock::new();
    let make = || {
        set.shapes()
            .iter()
            .filter_map(|shape| {
                let (lo, hi) = shape.iter().fold(
                    (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
                    |(lo, hi), &p| (lo.min(p), hi.max(p)),
                );
                let middle = shape.iter().copied().sum::<Vec2>() / shape.len() as f32;
                let mut half = (hi - lo) / 2.0;
                for _ in 0..40 {
                    let corners = [
                        half,
                        Vec2::new(half.x, -half.y),
                        -half,
                        Vec2::new(-half.x, half.y),
                    ];
                    if corners.iter().all(|&c| inside(shape, middle + c)) {
                        break;
                    }
                    half *= 0.93;
                }
                let half = half - Vec2::splat(0.01);
                (half.min_element() > 0.03).then_some(Spot { middle, half })
            })
            .collect()
    };
    match set {
        Units::Fieldstone => STONE.get_or_init(make),
        _ => BRICK.get_or_init(make),
    }
}

/// Whether `p` is inside the polygon `shape`.
fn inside(shape: &[Vec2], p: Vec2) -> bool {
    let mut yes = false;
    for i in 0..shape.len() {
        let (a, b) = (shape[i], shape[(i + 1) % shape.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            yes = !yes;
        }
    }
    yes
}

/// Which of `count` spots the `i`th piece at `at` is cut from.
fn pick(at: Vec2, i: u32, count: usize) -> usize {
    let mut hash = DefaultHasher::new();
    (
        (at.x * 1000.0).round() as i32,
        (at.y * 1000.0).round() as i32,
        i,
    )
        .hash(&mut hash);
    (hash.finish() % count.max(1) as u64) as usize
}

/// A turned solid of `section` ((radius, height) up from its foot), its
/// rings' normals smooth where the outline bends gently (a ball reads
/// round, not as stacked discs) and sharp at its corners (a collar's
/// edge), its texture laid round it.
fn smooth_round(section: &[(f32, f32)]) -> Body {
    let mut body = Body::default();
    let k = section.len();
    if k < 2 {
        return body;
    }
    // Each stretch's normal in (out, up).
    let normals: Vec<Vec2> = section
        .windows(2)
        .map(|w| Vec2::new(w[1].1 - w[0].1, -(w[1].0 - w[0].0)).normalize_or(Vec2::Y))
        .collect();
    // At a point of stretch `j`: smooth with its neighbour if they bend
    // under 35 degrees.
    let at_point = |j: usize, point: usize| -> Vec2 {
        let other = if point == j {
            j.checked_sub(1)
        } else {
            (j + 1 < normals.len()).then_some(j + 1)
        };
        match other {
            Some(o) if normals[o].dot(normals[j]) > 35f32.to_radians().cos() => {
                (normals[o] + normals[j]).normalize()
            }
            _ => normals[j],
        }
    };
    let round = |r: f32| r * TAU;
    for j in 0..k - 1 {
        let first = body.positions.len() as u32;
        for i in 0..=BALL_SIDES {
            let t = i as f32 / BALL_SIDES as f32 * TAU;
            let out = Vec3::new(t.cos(), 0.0, -t.sin());
            for point in [j, j + 1] {
                let (r, y) = section[point];
                let n = at_point(j, point);
                body.positions.push((out * r + Vec3::Y * y).into());
                body.normals
                    .push((out * n.x + Vec3::Y * n.y).normalize().into());
                body.uvs.push([
                    i as f32 / BALL_SIDES as f32 * round(section[point].0.max(0.05)) / TILE,
                    -y / TILE,
                ]);
            }
        }
        for i in 0..BALL_SIDES as u32 {
            let (l, h) = (first + i * 2, first + i * 2 + 1);
            let (nl, nh) = (l + 2, h + 2);
            if section[j].0 > 1e-6 {
                body.indices.extend([l, nl, nh]);
            }
            if section[j + 1].0 > 1e-6 {
                body.indices.extend([l, nh, h]);
            }
        }
        let ring = |(r, y): (f32, f32)| {
            (0..BALL_SIDES).map(move |i| {
                let t = i as f32 / BALL_SIDES as f32 * TAU;
                [t.cos() * r, y, -t.sin() * r]
            })
        };
        let mut piece: Vec<[f32; 3]> = ring(section[j]).collect();
        piece.extend(ring(section[j + 1]));
        body.pieces.push(piece);
    }
    // A flat foot under it.
    let (r, y) = section[0];
    if r > 1e-6 {
        let centre = Vec3::new(0.0, y, 0.0);
        for i in 0..BALL_SIDES {
            let at = |i: usize| {
                let t = i as f32 / BALL_SIDES as f32 * TAU;
                Vec3::new(t.cos() * r, y, -t.sin() * r)
            };
            triangle(&mut body, [centre, at(i + 1), at(i)], |p| {
                Vec2::new(p.x, p.z)
            });
        }
    }
    body
}
