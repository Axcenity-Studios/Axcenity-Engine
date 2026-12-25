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
use crate::floor_plan::wall_sides::{Finish, face_finish};

/// Units deep each pier face's shell is: the four meet at its corners
/// without lying over each other (`pier`).
const SHELL: f32 = 0.03;

/// The stone of caps and copings: a pale limestone or precast.
const CAP_STONE: Color3 = Color3::new(0.76, 0.74, 0.69);
/// Clay creasing tiles.
const TILE_CLAY: Color3 = Color3::new(0.5, 0.29, 0.22);
/// Lime mortar.
const MORTAR: Color3 = Color3::new(0.7, 0.67, 0.6);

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
        let (low, high) = (ground - BURY, top - cap);
        let name = if gate { "GatePier" } else { "WallPier" };
        let stand = self.masonry_look().1.map_or(0.0, |r| r.out());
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
            for k in 0..=14 {
                let t = start + (FRAC_PI_2 - start) * k as f32 / 14.0;
                section.push((r * t.cos(), middle + r * t.sin()));
            }
            let ball = own_solid(
                chain_link::round_stack(&section),
                Material::Concrete,
                CAP_STONE,
            );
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
                        lay("Creasing", 0.0, (over, tile), TILE_CLAY),
                        lay("Coping", tile, (wall + 30.0 * MM, 10.0 * MM), MORTAR),
                        lay(
                            "Creasing",
                            tile + 10.0 * MM,
                            (over, tile),
                            shade(TILE_CLAY, 2, true),
                        ),
                        lay("Coping", 34.0 * MM, (wall - 20.0 * MM, 105.0 * MM), MORTAR),
                    ]
                    .into_iter()
                    .flatten(),
                );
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
        for i in 0..count {
            let s = from + step * (i as f32 + 0.5);
            let k = tone_index(a + d * s, i as u32) as usize;
            let middle = at(s, 44.0 * MM + tall / 2.0);
            let half = Vec3::new((step - joint) / 2.0, tall / 2.0, wide / 2.0 - 2.0 * MM);
            add_box(&mut tones[k], middle, half, rotation, |_| Vec3::ZERO);
        }
        let brick = Color3::new(0.56, 0.3, 0.22);
        for (k, body) in tones.into_iter().enumerate() {
            self.out.extend(mesh_block(
                "Coping",
                body,
                Material::Concrete,
                shade(brick, k as u32, true),
            ));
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
        let mut s = from;
        let mut i = 0u32;
        let bed = 30.0 * MM;
        while s < to - 40.0 * MM {
            let p = a + d * s;
            let pick = |k: u32| tone_index(p, 20 + k) as f32 / (TONES - 1) as f32;
            let thick = ((40.0 + 50.0 * pick(0)) * MM).min(to - s - 6.0 * MM);
            let tall = if i.is_multiple_of(2) { 185.0 } else { 150.0 } + 35.0 * pick(1) - 15.0;
            let tall = tall * MM;
            let across = wide - (20.0 + 35.0 * pick(2)) * MM;
            let middle = at(s + thick / 2.0, bed + tall / 2.0)
                + rotation * Vec3::Z * ((pick(3) - 0.5) * 20.0 * MM);
            let half = Vec3::new(thick / 2.0, tall / 2.0, across / 2.0);
            // Rough: each corner a little off square, the top more.
            let seed = p;
            add_box(
                &mut tones[tone_index(p, i) as usize],
                middle,
                half,
                rotation,
                |c| {
                    let r = |k: u32| tone_index(seed, 40 + c as u32 * 3 + k) as f32 / 4.0 - 0.5;
                    let top = if c & 2 != 0 { 3.0 } else { 0.6 };
                    Vec3::new(r(0) * 10.0, r(1) * 14.0 * top, r(2) * 22.0) * MM
                },
            );
            s += thick + (5.0 + 9.0 * pick(4)) * MM;
            i += 1;
        }
        let stone = Color3::new(0.58, 0.55, 0.48);
        for (k, body) in tones.into_iter().enumerate() {
            self.out.extend(mesh_block(
                "CopeStone",
                body,
                Material::Concrete,
                shade(stone, k as u32, true),
            ));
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
fn mesh_block(name: &'static str, body: Body, material: Material, color: Color3) -> Option<Block> {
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
        look: Look::Swept(own_solid(body, material, color)),
    })
}

/// Adds to `body` a box round `center`, `half` its half size along
/// `rotation`'s axes, each corner (`c`: bit 0 X, 1 Y, 2 Z) moved by
/// `jitter(c)` in its own axes; flat-shaded, a hull for its collision.
fn add_box(
    body: &mut Body,
    center: Vec3,
    half: Vec3,
    rotation: Quat,
    jitter: impl Fn(usize) -> Vec3,
) {
    let corner = |c: usize| {
        let sign = |bit: usize| if c & bit != 0 { 1.0 } else { -1.0 };
        let local = Vec3::new(sign(1) * half.x, sign(2) * half.y, sign(4) * half.z) + jitter(c);
        center + rotation * local
    };
    let corners: Vec<Vec3> = (0..8).map(corner).collect();
    let middle = corners.iter().copied().sum::<Vec3>() / 8.0;
    // Each side's four corners, round it.
    for quad in [
        [0, 2, 6, 4],
        [1, 5, 7, 3],
        [0, 4, 5, 1],
        [2, 3, 7, 6],
        [0, 1, 3, 2],
        [4, 6, 7, 5],
    ] {
        let mut q = quad.map(|c| corners[c]);
        let face = q.iter().copied().sum::<Vec3>() / 4.0;
        if (q[1] - q[0]).cross(q[2] - q[0]).dot(face - middle) < 0.0 {
            q.reverse();
        }
        let uv = |p: Vec3| Vec2::new(p.x + p.z, p.y);
        triangle(body, [q[0], q[1], q[2]], uv);
        triangle(body, [q[0], q[2], q[3]], uv);
    }
    body.pieces
        .push(corners.iter().map(|&p| p.into()).collect());
}
