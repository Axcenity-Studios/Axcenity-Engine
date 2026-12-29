//! Woven wire: the field fence that fences a highway's right of way, and
//! a farm's pasture. Galvanized fabric of ten line wires, closer together
//! near the ground (the 1047-6-11 pattern: 47 inches tall, stays 6 inches
//! apart), each crimped between the stays to take up the heat's stretch
//! and knotted to every stay it crosses; two strands of barbed wire
//! above it; studded steel T-posts at most 12 ft apart, painted green
//! with white tops, the wire clipped to their studs; and at each end of a
//! run a braced wooden end post, an H-brace (a second post, a rail
//! between their tops and a twisted wire across), the fabric wrapped
//! round the end post and tied back on itself.
//!
//! The wire is a `Wire` solid as chain link's is: a pixel wide far away,
//! then a haze. A gate is a galvanized tube farm gate of six rails on
//! heavier wooden posts.

use std::f32::consts::{PI, TAU};

use super::chain_link::tube;
use super::*;

/// Line wires' heights up the fabric, as shares of it from the bottom
/// wire to the top: 3, 3 1/2, 4, 4 1/2, 5, 5 1/2, 6, 7 and 8 inches apart.
const LINE_WIRES: [f32; 10] = [
    0.0,
    3.0 / 46.5,
    6.5 / 46.5,
    10.5 / 46.5,
    15.0 / 46.5,
    20.0 / 46.5,
    25.5 / 46.5,
    31.5 / 46.5,
    38.5 / 46.5,
    1.0,
];
/// Between stays.
const STAY: f32 = 152.4 * MM;
/// The top and bottom wires' radius (9 gauge), the rest's (11 gauge).
const EDGE_RADIUS: f32 = 1.9 * MM;
const FILL_RADIUS: f32 = 1.5 * MM;
/// The barbed wire's strands' radius (12 1/2 gauge, two twisted).
const STRAND_RADIUS: f32 = 1.25 * MM;
/// How far in front of and behind its middle a line wire's crimps go.
const CRIMP: f32 = 1.4 * MM;
/// The fabric's middle in front of the posts' line (the T-posts' studded
/// faces are on it).
const FACE: f32 = 4.0 * MM;
/// Barbed wire strands' heights over the fabric's top wire.
const BARBS: [f32; 2] = [102.0 * MM, 254.0 * MM];
/// Between barbs along a strand, and how far each barb's points reach out.
const BARB_PITCH: f32 = 127.0 * MM;
const BARB_REACH: f32 = 13.0 * MM;
/// Along a barbed strand, one full twist of its two wires.
const TWIST: f32 = 76.0 * MM;
/// A T-post's flange (across the fence) and stem: wide, thick.
const FLANGE: (f32, f32) = (38.0 * MM, 5.0 * MM);
const STEM: (f32, f32) = (5.0 * MM, 33.0 * MM);
/// A T-post's white painted top.
const POST_TIP: f32 = 110.0 * MM;
/// A wooden end post's, brace post's and gate post's radius.
const END_RADIUS: f32 = 76.0 * MM;
const BRACE_RADIUS: f32 = 64.0 * MM;
const GATE_RADIUS: f32 = 89.0 * MM;
/// An H-brace: from the end post to its brace post, and its rail's
/// radius and height.
const BRACE: f32 = 2438.0 * MM;
const BRACE_RAIL: (f32, f32) = (51.0 * MM, 1000.0 * MM);
/// Sides round a near wire, a far one.
const NEAR_SIDES: usize = 3;
const FAR_SIDES: usize = 3;
/// Green enamel, white paint, weathered treated pine.
const POST_GREEN: Color3 = Color3::new(0.17, 0.3, 0.2);
const POST_WHITE: Color3 = Color3::new(0.88, 0.88, 0.85);
const PINE: Color3 = Color3::new(0.55, 0.5, 0.42);

/// What a post of a woven wire run is.
#[derive(Clone, Copy, PartialEq)]
enum Post {
    /// A run's end: a wooden post the fabric wraps round.
    End,
    /// An H-brace's second wooden post, a brace in from an end.
    Brace,
    /// A studded steel T-post.
    Line,
}

impl Builder<'_> {
    /// A woven wire run through `posts` (see [`Builder::run`]): a braced
    /// wooden post at each end it's drawn to, T-posts between.
    pub(super) fn woven_run(&mut self, posts: &[Vec2], gated: (bool, bool), last: bool) {
        if posts.len() < 2 {
            return;
        }
        let drawn_last = last || gated.1;
        // A brace's length in from each braced end, a brace post.
        let mut posts = posts.to_vec();
        let mut kinds = vec![Post::Line; posts.len()];
        kinds[0] = Post::End;
        let n = posts.len();
        if drawn_last {
            kinds[n - 1] = Post::End;
        }
        let brace_at = |from: Vec2, to: Vec2| -> Option<Vec2> {
            let length = from.distance(to);
            (length > BRACE * 1.2).then(|| from.lerp(to, BRACE / length))
        };
        if let Some(p) = brace_at(posts[0], posts[1]) {
            posts.insert(1, p);
            kinds.insert(1, Post::Brace);
        } else if posts.len() > 2 {
            kinds[1] = Post::Brace;
        }
        let n = posts.len();
        if drawn_last && n > 3 {
            if let Some(p) = brace_at(posts[n - 1], posts[n - 2]) {
                posts.insert(n - 1, p);
                kinds.insert(n - 1, Post::Brace);
            } else if kinds[n - 2] == Post::Line {
                kinds[n - 2] = Post::Brace;
            }
        }
        let n = posts.len();
        let bays: Vec<(f32, f32)> = posts.windows(2).map(|w| self.bases(w[0], w[1])).collect();
        let top = self.height + BARBS[1] + 50.0 * MM;
        for (i, &at) in posts.iter().enumerate() {
            let gate = (i == 0 && gated.0) || (i + 1 == n && gated.1);
            if i + 1 == n && !last && !gate {
                continue;
            }
            let level = [
                i.checked_sub(1).map(|b| bays[b].1),
                bays.get(i).map(|b| b.0),
            ]
            .into_iter()
            .flatten()
            .fold(f32::MIN, f32::max);
            let along = if i + 1 < n {
                posts[i + 1] - at
            } else {
                at - posts[i - 1]
            };
            let ground = (self.ground)(at);
            let base = level.max(ground);
            match (kinds[i], gate) {
                (_, true) => {
                    let top = base + top + 50.0 * MM;
                    self.wooden_post("GatePost", at, ground, top, GATE_RADIUS, along)
                }
                (Post::End, false) => {
                    let top = base + top + 60.0 * MM;
                    self.wooden_post("FencePost", at, ground, top, END_RADIUS, along)
                }
                (Post::Brace, false) => {
                    self.wooden_post("FencePost", at, ground, base + top, BRACE_RADIUS, along)
                }
                (Post::Line, false) => self.t_post(at, ground, base + top, along),
            }
        }
        // The H-braces: a rail between each end post and its brace post,
        // and a twisted wire from the brace post's top down to the end
        // post's foot.
        for (end, brace) in [(0, 1), (n - 1, n - 2)] {
            if kinds[end] == Post::End && kinds[brace] == Post::Brace && end != brace {
                self.h_brace(posts[end], posts[brace]);
            }
        }
        for (j, (w, &bases)) in posts.windows(2).zip(&bays).enumerate() {
            let wrap = |i: usize| match kinds[i] {
                Post::End => Some(END_RADIUS),
                _ if (i == 0 && gated.0) || (i + 1 == n && gated.1) => Some(GATE_RADIUS),
                _ => None,
            };
            self.woven_bay(w[0], w[1], bases, (wrap(j), wrap(j + 1)));
        }
    }

    /// A post for a woven wire fence on its own (a gate's): a wooden
    /// gate post, or a T-post.
    pub(super) fn woven_post(
        &mut self,
        at: Vec2,
        ground: f32,
        level: Option<f32>,
        gate: bool,
        along: Vec2,
    ) {
        let base = level.unwrap_or(ground).max(ground);
        let top = base + self.height + BARBS[1] + 50.0 * MM;
        if gate {
            self.wooden_post("GatePost", at, ground, top + 50.0 * MM, GATE_RADIUS, along);
        } else {
            self.t_post(at, ground, top, along);
        }
    }

    /// A round wooden post `radius` round at `at`, from under `ground`
    /// up to `top`, its front on the fence's line (the fabric in front of
    /// it), its top cut to a low cone that sheds the rain.
    fn wooden_post(
        &mut self,
        name: &'static str,
        at: Vec2,
        ground: f32,
        top: f32,
        radius: f32,
        along: Vec2,
    ) {
        let d = along.try_normalize().unwrap_or(Vec2::X);
        let n = d.perp() * self.side;
        let foot = ground - BURY;
        let length = top - foot;
        let k = tone_index(at, 5);
        let key = (
            "WoodenPost",
            (length * 1000.0 + radius / MM).round() as i32,
            k,
        );
        let swept = match self.shared.get(&key) {
            Some(found) => found.clone(),
            None => {
                let body = chain_link::round_stack(&[
                    (radius, 0.0),
                    (radius, length - radius * 0.35),
                    (radius * 0.55, length),
                ]);
                let swept = Arc::new(Swept {
                    body,
                    path: vec![Vec3::ZERO, Vec3::Y],
                    closed: false,
                    material: Material::Wood,
                    color: shade(PINE, k, true),
                    variant: None,
                    transparency: 0.0,
                    wire: None,
                    dull: false,
                });
                self.shared.insert(key, swept.clone());
                swept
            }
        };
        let middle = at - n * radius;
        self.out.push(solid_block(
            name,
            &swept,
            Vec3::new(middle.x, foot, middle.y),
            turn(d),
        ));
    }

    /// A studded steel T-post at `at`, from under `ground` up to `top`:
    /// its flange's studded face on the fence's line toward its good
    /// side, the stem behind; green, its top white.
    fn t_post(&mut self, at: Vec2, ground: f32, top: f32, along: Vec2) {
        let d = along.try_normalize().unwrap_or(Vec2::X);
        let foot = ground - BURY;
        let length = top - foot;
        let side = self.side;
        for (name, from, to, color) in [
            ("FencePost", 0.0, length - POST_TIP, POST_GREEN),
            ("FencePostTop", length - POST_TIP, length, POST_WHITE),
        ] {
            let key = {
                let mut hasher = DefaultHasher::new();
                (name, ((to - from) / MM).round() as i64, side > 0.0).hash(&mut hasher);
                hasher.finish()
            };
            let (swept, middle) = match self.fabrics.get(&key) {
                Some(found) => found.clone(),
                None => {
                    // Studs up the face from a hand above the ground to
                    // under the tip.
                    let studs = (from < 1e-6).then_some((BURY + 150.0 * MM, to - from - 30.0 * MM));
                    let body = t_section(to - from, studs);
                    let body = if side < 0.0 {
                        chain_link::mirrored(body)
                    } else {
                        body
                    };
                    // Kept round its own middle; the block goes there.
                    let middle = chain_link::middle_of(&body);
                    let swept = Arc::new(Swept {
                        body: chain_link::moved_back(body, middle),
                        path: vec![Vec3::ZERO, Vec3::Y],
                        closed: false,
                        material: Material::Plastic,
                        color,
                        variant: None,
                        transparency: 0.0,
                        wire: None,
                        dull: false,
                    });
                    self.fabrics.insert(key, (swept.clone(), middle));
                    (swept, middle)
                }
            };
            let rotation = turn(d);
            let base = Vec3::new(at.x, foot + from, at.y);
            self.out.push(Block {
                name,
                center: base + rotation * middle,
                rotation,
                size: size_of(&swept.body),
                look: Look::Swept(swept),
            });
        }
    }

    /// An H-brace between the end post at `end` and its brace post at
    /// `brace`: a wooden rail between them near the top, and a doubled
    /// wire twisted tight from the brace post's top to the end post's
    /// foot.
    fn h_brace(&mut self, end: Vec2, brace: Vec2) {
        let Some(d) = (brace - end).try_normalize() else {
            return;
        };
        let n = d.perp() * self.side;
        // Both posts stand behind the line, their middles there.
        let (a, b) = (end - n * END_RADIUS, brace - n * BRACE_RADIUS);
        let (ga, gb) = ((self.ground)(end), (self.ground)(brace));
        let (radius, height) = BRACE_RAIL;
        let from = a + d * (END_RADIUS * 0.6);
        let to = b - d * (BRACE_RADIUS * 0.6);
        let rail = Vec3::new(from.x, ga + height, from.y);
        let rail_end = Vec3::new(to.x, gb + height, to.y);
        let long = rail.distance(rail_end);
        let k = tone_index(end, 3);
        let key = ("BraceRail", (long * 1000.0).round() as i32, k);
        let swept = match self.shared.get(&key) {
            Some(found) => found.clone(),
            None => {
                let swept = Arc::new(Swept {
                    body: chain_link::pipe(radius, long),
                    path: vec![Vec3::ZERO, Vec3::Z],
                    closed: false,
                    material: Material::Wood,
                    color: shade(PINE, k + 2, true),
                    variant: None,
                    transparency: 0.0,
                    wire: None,
                    dull: false,
                });
                self.shared.insert(key, swept.clone());
                swept
            }
        };
        let way = (rail_end - rail).normalize_or(Vec3::X);
        self.out.push(Block {
            name: "FenceRail",
            center: (rail + rail_end) / 2.0,
            rotation: Quat::from_rotation_arc(Vec3::Z, way),
            size: size_of(&swept.body),
            look: Look::Swept(swept),
        });
        // The brace wire: a loop round both posts, twisted.
        let top = Vec3::new(b.x, gb + height + radius, b.y);
        let foot = Vec3::new(a.x, ga + 120.0 * MM, a.y);
        let mut body = Body::default();
        let across = Vec3::new(n.x, 0.0, n.y);
        for strand in [-1.0f32, 1.0] {
            let points: Vec<Vec3> = (0..=24)
                .map(|i| {
                    let t = i as f32 / 24.0;
                    let twist = t * TAU * 6.0 + strand * PI / 2.0;
                    foot.lerp(top, t)
                        + across * (twist.sin() * 2.2 * MM)
                        + Vec3::Y * (twist.cos() * 2.2 * MM)
                })
                .collect();
            tube(&mut body, &points, 1.9 * MM, NEAR_SIDES);
        }
        let middle = chain_link::middle_of(&body);
        let size = size_of(&body);
        self.out.push(Block {
            name: "BraceWire",
            center: middle,
            rotation: Quat::IDENTITY,
            size,
            look: Look::Swept(Arc::new(Swept {
                body: chain_link::moved_back(body, middle),
                path: vec![Vec3::ZERO, Vec3::Y],
                closed: false,
                material: Material::Metal,
                color: self.color,
                variant: None,
                transparency: 0.0,
                wire: None,
                dull: true,
            })),
        });
    }

    /// A woven wire bay from the post at `a` to the one at `b`, its
    /// fabric and barbed wire standing on `bases`; `wraps` the radius of
    /// the wooden post at each end the wire wraps round (none for a
    /// T-post it's clipped to). One model for each size.
    pub(super) fn woven_bay(
        &mut self,
        a: Vec2,
        b: Vec2,
        bases: (f32, f32),
        wraps: (Option<f32>, Option<f32>),
    ) {
        let Some(d) = (b - a).try_normalize() else {
            return;
        };
        let length = a.distance(b);
        // Slopes a half percent apart share a model (a bay's far end
        // within ~9 mm of its post's), as do lengths a centimetre apart.
        let slope = ((bases.1 - bases.0) / length * 200.0).round() / 200.0;
        let length = (length / (10.0 * MM)).round() * 10.0 * MM;
        let key = {
            let mut hasher = DefaultHasher::new();
            "WovenWire".hash(&mut hasher);
            for v in [length / MM, slope * 1000.0, self.height / MM, self.side] {
                (v.round() as i64).hash(&mut hasher);
            }
            for wrap in [wraps.0, wraps.1] {
                wrap.map(|r| (r / MM).round() as i64).hash(&mut hasher);
            }
            hasher.finish()
        };
        let (swept, middle) = match self.fabrics.get(&key) {
            Some(found) => found.clone(),
            None => {
                let (near, far, (sheet, opacity)) = woven(length, self.height, slope, wraps);
                let (near, far, sheet) = if self.side < 0.0 {
                    (
                        chain_link::mirrored(near),
                        chain_link::mirrored(far),
                        chain_link::mirrored(sheet),
                    )
                } else {
                    (near, far, sheet)
                };
                let middle = chain_link::middle_of(&near);
                let swept = Arc::new(Swept {
                    body: chain_link::moved_back(near, middle),
                    path: vec![Vec3::ZERO, Vec3::X],
                    closed: false,
                    material: self.material,
                    color: self.color,
                    variant: None,
                    transparency: 0.0,
                    wire: Some(Wire {
                        radius: FILL_RADIUS,
                        simpler: vec![chain_link::moved_back(far, middle); 2],
                        haze: Some(Haze {
                            pattern: None,
                            sheet: chain_link::moved_back(sheet, middle),
                            opacity,
                        }),
                    }),
                    dull: true,
                });
                self.fabrics.insert(key, (swept.clone(), middle));
                (swept, middle)
            }
        };
        let rotation = turn(d);
        let origin = Vec3::new(a.x, bases.0, a.y);
        self.out.push(Block {
            name: "WovenWire",
            center: origin + rotation * middle,
            rotation,
            size: size_of(&swept.body),
            look: Look::Swept(swept),
        });
    }

    /// A galvanized tube gate's leaf from `start` along `d`, `width`
    /// wide, standing on `ground`, hinged at its start (its end if
    /// `mirrored`): six rails of 1 5/8 inch tube, closer near the ground,
    /// bent round into the ends, an upright brace across the middle, and
    /// a hinge pin's eye at the hinge end top and bottom.
    pub(super) fn tube_gate(
        &mut self,
        start: Vec2,
        d: Vec2,
        width: f32,
        ground: f32,
        mirrored: bool,
    ) {
        let n = d.perp() * self.side;
        let r = 21.0 * MM;
        let bottom = 100.0 * MM;
        let tall = self.height + 30.0 * MM - bottom;
        let at = |s: f32, y: f32| {
            let p = start + d * s - n * (GATE_RADIUS * 0.2);
            Vec3::new(p.x, ground + bottom + y, p.y)
        };
        let rails = [0.16, 0.32, 0.5, 0.72];
        let bend = r * 4.0;
        let mut body = Body::default();
        let (w, h) = (width - r * 2.0, tall - r * 2.0);
        // The frame: one tube bent round the four corners.
        let mut frame: Vec<Vec3> = Vec::new();
        let corners = [
            (Vec2::new(bend, bend), PI),
            (Vec2::new(w - bend, bend), PI * 1.5),
            (Vec2::new(w - bend, h - bend), 0.0),
            (Vec2::new(bend, h - bend), PI * 0.5),
        ];
        for (middle, from) in corners {
            for k in 0..=4 {
                let t = from + k as f32 / 4.0 * PI / 2.0;
                let p = middle + Vec2::new(t.cos(), t.sin()) * bend;
                frame.push(at(r + p.x, r + p.y));
            }
        }
        frame.push(frame[0]);
        tube(&mut body, &frame, r, 8);
        // The rails between, end to end inside the frame.
        for share in rails {
            let y = r + h * share;
            tube(&mut body, &[at(r, y), at(r + w, y)], r * 0.85, 8);
        }
        // An upright brace in the middle, and the hinge eyes.
        tube(
            &mut body,
            &[at(r + w / 2.0, r), at(r + w / 2.0, r + h)],
            r * 0.7,
            8,
        );
        // On each hinge pin (a bolt through the post, bent up), the
        // gate's eye; a chain from the latch post round its end.
        let (hinge_s, latch_s) = if mirrored { (width, 0.0) } else { (0.0, width) };
        let toward = (latch_s - hinge_s).signum();
        let iron = Self::iron();
        for y in [r + h * 0.16, r + h * 0.9] {
            self.out.extend(beam(
                "Hinge",
                at(hinge_s - toward * (GATE_RADIUS * 0.5 + SWING_GAP), y),
                at(hinge_s + toward * r, y),
                (14.0 * MM, 16.0 * MM),
                &iron,
            ));
        }
        self.out.extend(beam(
            "Latch",
            at(latch_s - toward * 60.0 * MM, r + h * 0.75),
            at(
                latch_s + toward * (GATE_RADIUS * 0.6 + SWING_GAP),
                r + h * 0.75,
            ),
            (10.0 * MM, 25.0 * MM),
            &iron,
        ));
        let middle = chain_link::middle_of(&body);
        let size = size_of(&body);
        self.out.push(Block {
            name: "Gate",
            center: middle,
            rotation: Quat::IDENTITY,
            size,
            look: Look::Swept(Arc::new(Swept {
                body: chain_link::moved_back(body, middle),
                path: vec![Vec3::ZERO, Vec3::X],
                closed: false,
                material: self.material,
                color: self.color,
                variant: None,
                transparency: 0.0,
                wire: None,
                dull: true,
            })),
        });
    }
}

/// A T-post's section, `tall`, standing on its foot: the flange's face on
/// Z = 0 (its back and the stem behind, toward -Z), studs up the face's
/// middle from `studs.0` to `studs.1`, every 2 inches.
fn t_section(tall: f32, studs: Option<(f32, f32)>) -> Body {
    let mut body = Body::default();
    let (fw, ft) = (FLANGE.0 / 2.0, FLANGE.1);
    let (sw, sd) = (STEM.0 / 2.0, STEM.1);
    cuboid(
        &mut body,
        Vec3::new(-fw, 0.0, -ft),
        Vec3::new(fw, tall, 0.0),
    );
    cuboid(
        &mut body,
        Vec3::new(-sw, 0.0, -ft - sd),
        Vec3::new(sw, tall, -ft),
    );
    // The stem's rolled bulb.
    cuboid(
        &mut body,
        Vec3::new(-sw * 1.8, 0.0, -ft - sd),
        Vec3::new(sw * 1.8, tall, -ft - sd + 4.0 * MM),
    );
    if let Some((from, to)) = studs {
        let pitch = 51.0 * MM;
        let count = ((to - from) / pitch).floor().max(0.0) as usize;
        for i in 0..=count {
            let y = from + pitch * i as f32;
            cuboid(
                &mut body,
                Vec3::new(-4.0 * MM, y, 0.0),
                Vec3::new(4.0 * MM, y + 9.0 * MM, 3.0 * MM),
            );
        }
    }
    body
}

/// Adds the box from `low` to `high` to `body`, flat-shaded, a hull for
/// its collision.
pub(super) fn cuboid(body: &mut Body, low: Vec3, high: Vec3) {
    let c = |i: usize| {
        Vec3::new(
            if i & 1 != 0 { high.x } else { low.x },
            if i & 2 != 0 { high.y } else { low.y },
            if i & 4 != 0 { high.z } else { low.z },
        )
    };
    let middle = (low + high) / 2.0;
    for quad in [
        [0, 2, 6, 4],
        [1, 5, 7, 3],
        [0, 4, 5, 1],
        [2, 3, 7, 6],
        [0, 1, 3, 2],
        [4, 6, 7, 5],
    ] {
        let mut q = quad.map(c);
        let face = q.iter().copied().sum::<Vec3>() / 4.0;
        if (q[1] - q[0]).cross(q[2] - q[0]).dot(face - middle) < 0.0 {
            q.reverse();
        }
        let uv = |p: Vec3| Vec2::new(p.x + p.z, p.y);
        triangle(body, [q[0], q[1], q[2]], uv);
        triangle(body, [q[0], q[2], q[3]], uv);
    }
    body.pieces.push((0..8).map(|i| c(i).into()).collect());
}

/// A bay's woven wire, from X = 0 to `length` (its posts' middles), its
/// top wire `height` over a line rising `slope` a unit along X from 0, in
/// front of the posts (+Z): (near, far, haze), as chain link's
/// (`chain_link::fabric`). `wraps` the radius of a wooden post at each
/// end the wires wrap round, behind the line.
fn woven(
    length: f32,
    height: f32,
    slope: f32,
    wraps: (Option<f32>, Option<f32>),
) -> (Body, Body, (Body, f32)) {
    let mut near = Body::default();
    let mut far = Body::default();
    let mut wire = 0.0;
    let up = |x: f32, y: f32, z: f32| Vec3::new(x, y + slope * x, z);
    let bottom = CLEAR;
    let top = height.max(bottom + 0.3);
    let heights: Vec<f32> = LINE_WIRES
        .iter()
        .map(|&f| bottom + (top - bottom) * f)
        .collect();
    // The stays, a half stay in from each post so bays side by side keep
    // their spacing.
    let count = (length / STAY).round().max(1.0) as usize;
    let spacing = length / count as f32;
    let stays: Vec<f32> = (0..count).map(|i| spacing * (i as f32 + 0.5)).collect();
    // The line wires, crimped between the stays: forward of the middle
    // halfway between two stays, back at the next (a point at each, so a
    // bay stays near 10,000 triangles).
    let (start, end) = (0.0, length);
    for (i, &y) in heights.iter().enumerate() {
        let radius = if i == 0 || i + 1 == heights.len() {
            EDGE_RADIUS
        } else {
            FILL_RADIUS
        };
        let steps = (length / (spacing / 2.0)).round().max(1.0) as usize;
        let points: Vec<Vec3> = (0..=steps)
            .map(|k| {
                let x = start + (end - start) * k as f32 / steps as f32;
                let crimp = crimp_at(x, spacing);
                up(x, y, FACE + crimp)
            })
            .collect();
        wire += length;
        tube(&mut near, &points, radius, NEAR_SIDES);
        tube(
            &mut far,
            &[up(start, y, FACE), up(end, y, FACE)],
            radius,
            FAR_SIDES,
        );
        // Wrapped round a wooden end post and back on itself.
        for (wrap, x, way) in [(wraps.0, 0.0, 1.0f32), (wraps.1, length, -1.0)] {
            if let Some(post) = wrap {
                let points: Vec<Vec3> = (0..=10)
                    .map(|k| {
                        let t = k as f32 / 10.0 * PI * 1.6 - PI * 0.3;
                        let around = post + radius + 1.0 * MM;
                        up(x, y, 0.0)
                            + Vec3::new(
                                -way * t.sin() * around,
                                0.0,
                                t.cos() * around - post + FACE,
                            )
                    })
                    .collect();
                tube(&mut near, &points, radius, NEAR_SIDES);
                // Its end wrapped round the wire itself, a hand's width on.
                let tail: Vec<Vec3> = (0..=8)
                    .map(|k| {
                        let t = k as f32 / 8.0 * TAU * 2.0;
                        up(x + way * (60.0 * MM + k as f32 * 4.0 * MM), y, FACE)
                            + Vec3::new(0.0, t.sin() * radius * 2.0, t.cos() * radius * 2.0)
                    })
                    .collect();
                tube(&mut near, &tail, FILL_RADIUS * 0.8, NEAR_SIDES);
            }
        }
    }
    for &x in &stays {
        // Straight up behind the line wires, wrapped round each one it
        // crosses in a knot.
        let (low, high) = (heights[0], heights[heights.len() - 1]);
        let z = FACE - FILL_RADIUS * 1.6;
        tube(
            &mut near,
            &[up(x, low, z), up(x, high, z)],
            FILL_RADIUS,
            NEAR_SIDES,
        );
        tube(
            &mut far,
            &[up(x, low, z), up(x, high, z)],
            FILL_RADIUS,
            FAR_SIDES,
        );
        wire += high - low;
        for &y in &heights {
            // The knot: a turn and a quarter wrapped tight round the line
            // wire across the stay, 12 mm long, a lump a hand can feel.
            let around = FILL_RADIUS * 2.4;
            let crimp = crimp_at(x, spacing);
            let knot: Vec<Vec3> = (0..=4)
                .map(|k| {
                    let f = k as f32 / 4.0;
                    let t = f * TAU * 1.25 - PI / 2.0;
                    up(x + (f - 0.5) * 12.0 * MM, y, FACE + crimp)
                        + Vec3::new(0.0, t.sin() * around, t.cos() * around)
                })
                .collect();
            tube(&mut near, &knot, FILL_RADIUS * 1.1, NEAR_SIDES);
        }
    }
    // The barbed wire: two strands twisted together, a four point barb
    // wrapped on every 5 inches.
    for lift in BARBS {
        let y = top + lift;
        let twists = (length / TWIST * 4.0).round().max(2.0) as usize;
        for strand in [0.0, PI] {
            let points: Vec<Vec3> = (0..=twists)
                .map(|k| {
                    let x = length * k as f32 / twists as f32;
                    let t = x / TWIST * TAU + strand;
                    up(
                        x,
                        y + t.sin() * STRAND_RADIUS,
                        FACE + t.cos() * STRAND_RADIUS,
                    )
                })
                .collect();
            tube(&mut near, &points, STRAND_RADIUS, NEAR_SIDES);
        }
        tube(
            &mut far,
            &[up(0.0, y, FACE), up(length, y, FACE)],
            STRAND_RADIUS * 1.6,
            FAR_SIDES,
        );
        wire += length * 2.0;
        let barbs = (length / BARB_PITCH).floor().max(1.0) as usize;
        for k in 0..barbs {
            let x = (length - (barbs - 1) as f32 * BARB_PITCH) / 2.0 + k as f32 * BARB_PITCH;
            // Two short wires crossed through the strand, their cut ends
            // out at four points.
            let turn = x * 7.3;
            for (i, spin) in [0.0f32, PI / 2.0].into_iter().enumerate() {
                let a = turn + spin;
                let out = Vec3::new(0.25, a.sin(), a.cos()).normalize() * BARB_REACH;
                let back = Vec3::new(out.x, -out.y, -out.z);
                let c = up(x + i as f32 * 3.0 * MM, y, FACE);
                tube(
                    &mut near,
                    &[c + out, c, c + back],
                    STRAND_RADIUS,
                    NEAR_SIDES,
                );
            }
        }
    }
    // It collides as a thin slab, the fabric's and the barbed wire's.
    let thin = 2.0 * MM;
    let reach = top + BARBS[1];
    let corners = [
        up(0.0, bottom, FACE),
        up(length, bottom, FACE),
        up(length, reach, FACE),
        up(0.0, reach, FACE),
    ];
    near.pieces.push(
        corners
            .iter()
            .flat_map(|&p| [(p + Vec3::Z * thin).into(), (p - Vec3::Z * thin).into()])
            .collect(),
    );
    // Seen straight on, the share of the fabric its wire covers.
    let covered = (wire * FILL_RADIUS * 2.0 / (length * (reach - bottom)).max(1e-6)).min(1.0);
    let mut sheet = Body::default();
    for p in corners {
        sheet.positions.push(p.into());
        sheet.normals.push([0.0, 0.0, 1.0]);
        sheet.uvs.push([p.x, p.y]);
    }
    sheet.indices.extend([0, 1, 2, 0, 2, 3]);
    (near, far, (sheet, covered))
}

/// How far forward a crimped line wire is `x` along a bay whose stays are
/// `spacing` apart: back at each stay, forward halfway between, a sharp
/// kink as a crimp is.
fn crimp_at(x: f32, spacing: f32) -> f32 {
    let half = (x / spacing).fract();
    if half.abs() < 0.25 || half.abs() > 0.75 {
        CRIMP
    } else {
        -CRIMP
    }
}
