//! A noise wall: the tall precast concrete wall between a highway and the
//! houses beside it. Steel H-posts (HP 10 x 42: 10 inches square) stand
//! at most 16 ft apart, their flanges along the wall, and precast panels
//! 7 inches thick are stacked between them, each end slid down into a
//! post's channel. The panels are courses about 5 ft tall, their joints
//! chamfered so each course reads; the wall is 14 ft tall unless its
//! height says otherwise.
//!
//! Its bays are always level, as precast panels are: each stands on the
//! lowest ground under it, buried a little, so down a slope the wall
//! steps down a bay at a time. An opening in it is left open between two
//! posts (walls are broken by overlapping offsets, not gates).

use super::woven_wire::cuboid;
use super::*;

/// A post's flange (along the wall) and depth (across it), and its
/// flange's and web's thickness.
const POST: (f32, f32) = (254.0 * MM, 254.0 * MM);
const FLANGE_THICK: f32 = 17.5 * MM;
const WEB_THICK: f32 = 10.5 * MM;
/// A panel's thickness.
const PANEL: f32 = 178.0 * MM;
/// The most a course of panels is tall.
const COURSE: f32 = 1600.0 * MM;
/// How far a panel's end goes into its post's channel, short of the web.
const SEATED: f32 = 90.0 * MM;
/// The chamfer along a panel's top and bottom edges on each face.
const CHAMFER: f32 = 25.0 * MM;
/// The form liner's ribs: apart, wide at the panel and at their face,
/// proud of the panel, how far in from its ends (clear of the posts'
/// flanges), and the plain border they leave along its top and bottom,
/// so each joint is a straight, even groove between two flat bands (ribs
/// run into it cast a notch of shadow each into it). Their ends slope at
/// 45° down to the border.
const RIB_PITCH: f32 = 305.0 * MM;
const RIB_BASE: f32 = 130.0 * MM;
const RIB_FACE: f32 = 70.0 * MM;
const RIB_DEEP: f32 = 38.0 * MM;
const RIB_END: f32 = 150.0 * MM;
const RIB_BORDER: f32 = 100.0 * MM;
/// A post's cap plate: its thickness and how far it overhangs.
const CAP: (f32, f32) = (10.0 * MM, 8.0 * MM);
/// How far panels reach down into the ground.
const SUNK: f32 = 300.0 * MM;
/// Painted steel, gone dull.
const POST_STEEL: Color3 = Color3::new(0.62, 0.62, 0.6);

impl Builder<'_> {
    /// A noise wall run through `posts` (see [`Builder::run`]).
    pub(super) fn noise_run(&mut self, posts: &[Vec2], gated: (bool, bool), last: bool) {
        if posts.len() < 2 {
            return;
        }
        // Each bay's level: the lowest ground under it.
        let lows: Vec<f32> = posts
            .windows(2)
            .map(|w| {
                [w[0], w[1], (w[0] + w[1]) / 2.0]
                    .into_iter()
                    .map(|p| (self.ground)(p))
                    .fold(f32::MAX, f32::min)
            })
            .collect();
        let n = posts.len();
        for (i, &at) in posts.iter().enumerate() {
            let gate = (i == 0 && gated.0) || (i + 1 == n && gated.1);
            if i + 1 == n && !last && !gate {
                continue;
            }
            // As tall as the higher bay it holds.
            let top = [i.checked_sub(1).map(|b| lows[b]), lows.get(i).copied()]
                .into_iter()
                .flatten()
                .fold(f32::MIN, f32::max)
                + self.height
                + 25.0 * MM;
            let along = if i + 1 < n {
                posts[i + 1] - at
            } else {
                at - posts[i - 1]
            };
            self.h_post(at, (self.ground)(at), top, along);
        }
        for (w, &low) in posts.windows(2).zip(&lows) {
            self.noise_bay(w[0], w[1], low);
        }
    }

    /// A noise wall's post standing on its own (a gate's): an H-post as
    /// tall as the wall over `level` (the ground if none).
    pub(super) fn noise_post(&mut self, at: Vec2, ground: f32, level: Option<f32>, along: Vec2) {
        let base = level.unwrap_or(ground).min(ground);
        self.h_post(at, ground, base + self.height + 25.0 * MM, along);
    }

    /// A steel H-post at `at`, from under `ground` up to `top`, its
    /// flanges along the wall.
    fn h_post(&mut self, at: Vec2, ground: f32, top: f32, along: Vec2) {
        let d = along.try_normalize().unwrap_or(Vec2::X);
        let foot = ground - SUNK - BURY;
        let length = top - foot;
        let key = ("HPost", (length / MM).round() as i32, 0);
        let swept = match self.shared.get(&key) {
            Some(found) => found.clone(),
            None => {
                let mut body = Body::default();
                let (wide, deep) = (POST.0 / 2.0, POST.1 / 2.0);
                for z in [deep - FLANGE_THICK / 2.0, -deep + FLANGE_THICK / 2.0] {
                    cuboid(
                        &mut body,
                        Vec3::new(-wide, 0.0, z - FLANGE_THICK / 2.0),
                        Vec3::new(wide, length, z + FLANGE_THICK / 2.0),
                    );
                }
                cuboid(
                    &mut body,
                    Vec3::new(-WEB_THICK / 2.0, 0.0, -deep + FLANGE_THICK),
                    Vec3::new(WEB_THICK / 2.0, length, deep - FLANGE_THICK),
                );
                // The cap plate welded over its top.
                let (cap, over) = CAP;
                cuboid(
                    &mut body,
                    Vec3::new(-wide - over, length, -deep - over),
                    Vec3::new(wide + over, length + cap, deep + over),
                );
                let swept = Arc::new(Swept {
                    body: centred(body),
                    path: vec![Vec3::ZERO, Vec3::Y],
                    closed: false,
                    material: Material::Metal,
                    color: POST_STEEL,
                    variant: None,
                    transparency: 0.0,
                    wire: None,
                    dull: true,
                });
                self.shared.insert(key, swept.clone());
                swept
            }
        };
        self.out.push(solid_block(
            "FencePost",
            &swept,
            Vec3::new(at.x, foot, at.y),
            turn(d),
        ));
    }

    /// The panels of a bay from the post at `a` to the one at `b`,
    /// standing on `low` (sunk into it), stacked in courses to the wall's
    /// height over it.
    fn noise_bay(&mut self, a: Vec2, b: Vec2, low: f32) {
        let Some(d) = (b - a).try_normalize() else {
            return;
        };
        // From a post's middle to the next's, short of each one's web by
        // what isn't seated in its channel.
        let long = (a.distance(b) - WEB_THICK - 2.0 * (POST.0 / 2.0 - SEATED)).max(0.3);
        let bottom = low - SUNK;
        let tall = self.height + SUNK;
        let courses = (tall / COURSE).ceil().max(1.0) as usize;
        let course = tall / courses as f32;
        let middle = a.lerp(b, 0.5);
        let k = tone_index(a, 3);
        let start = tone_index(a, 4);
        for c in 0..courses {
            // The bottom course is sunk into the ground; its ribs start
            // at the ground, so a model of its own.
            let buried = if c == 0 { SUNK } else { 0.0 };
            // Each course its own part of the picture (two apart, so up
            // to five courses never share one), every other one turned
            // round, so the courses stacked in a bay don't repeat the
            // same marks one over another.
            let cut = (start + 2 * c as u32) % TONES;
            let face = PanelFace {
                shift: k as f32 * 2.9 + cut as f32 * 1.13,
                mirrored: (start + c as u32) % 2 == 1,
            };
            let key = (
                "NoisePanel",
                (long / MM).round() as i32,
                (((course / MM).round() as u32 * 8 + k) * 8 + cut) * 4
                    + u32::from(face.mirrored) * 2
                    + u32::from(c == 0),
            );
            let swept = match self.shared.get(&key) {
                Some(found) => found.clone(),
                None => {
                    let swept = Arc::new(Swept {
                        body: panel(long, course, PANEL, CHAMFER, buried, face),
                        path: vec![Vec3::ZERO, Vec3::X],
                        closed: false,
                        material: self.material,
                        color: shade(self.color, k, false),
                        variant: self.variant.clone(),
                        transparency: 0.0,
                        wire: None,
                        dull: false,
                    });
                    self.shared.insert(key, swept.clone());
                    swept
                }
            };
            self.out.push(solid_block(
                "NoisePanel",
                &swept,
                Vec3::new(middle.x, bottom + course * c as f32, middle.y),
                turn(d),
            ));
        }
    }
}

/// Which part of the picture a panel's faces show: from `shift` units
/// along, and turned round (running the other way along it) if
/// `mirrored`.
#[derive(Clone, Copy)]
struct PanelFace {
    shift: f32,
    mirrored: bool,
}

impl PanelFace {
    /// The picture's U at `along` units along a panel.
    fn u(self, along: f32) -> f32 {
        if self.mirrored {
            self.shift - along
        } else {
            self.shift + along
        }
    }
}

/// A precast panel `long` along X, `tall` up Y from its foot, `thick`
/// across Z, round its box's middle: its top and bottom edges chamfered
/// on both faces by `chamfer`, so stacked panels show their joints, and
/// ribbed on both faces ([`ribs`]) from `buried` up (a bottom course's
/// ribs start at the ground). Its texture runs along it from `shift`
/// units, or the other way if mirrored, and down it from its top (V
/// down the picture).
fn panel(long: f32, tall: f32, thick: f32, chamfer: f32, buried: f32, face: PanelFace) -> Body {
    let (h, t, c) = (tall, thick / 2.0, chamfer.min(tall / 4.0).min(thick / 4.0));
    // Its section, anticlockwise seen from +X: (z, y).
    let section = [
        Vec2::new(-t + c, 0.0),
        Vec2::new(t - c, 0.0),
        Vec2::new(t, c),
        Vec2::new(t, h - c),
        Vec2::new(t - c, h),
        Vec2::new(-t + c, h),
        Vec2::new(-t, h - c),
        Vec2::new(-t, c),
    ];
    let x = long / 2.0;
    let at = |p: Vec2, x: f32| Vec3::new(x, p.y, p.x);
    let mut body = Body::default();
    // Along its length: each face of the section, the texture laid in
    // the wall's own place (along it, and up).
    let middle = Vec3::new(0.0, h / 2.0, 0.0);
    for i in 0..section.len() {
        let (p, q) = (section[i], section[(i + 1) % section.len()]);
        let uv = |v: Vec3| Vec2::new(face.u(v.x + v.z), h - v.y);
        let quad = [at(p, -x), at(q, -x), at(q, x), at(p, x)];
        let out = (quad[0] + quad[2]) / 2.0 - middle;
        outward(&mut body, [quad[0], quad[1], quad[2]], out, uv);
        outward(&mut body, [quad[0], quad[2], quad[3]], out, uv);
    }
    // Its ends (in the posts' channels, but seen from above the wall's
    // ends).
    let uv = |v: Vec3| Vec2::new(v.z, h - v.y);
    for i in 1..section.len() - 1 {
        let (p, q, r) = (section[0], section[i], section[i + 1]);
        outward(&mut body, [at(p, x), at(q, x), at(r, x)], Vec3::X, uv);
        outward(&mut body, [at(p, -x), at(q, -x), at(r, -x)], -Vec3::X, uv);
    }
    for side in [1.0, -1.0] {
        ribs(&mut body, long, buried, h, t, side, face);
    }
    body.pieces.push(
        section
            .iter()
            .flat_map(|&p| [at(p, -x).into(), at(p, x).into()])
            .collect(),
    );
    centred(body)
}

/// The form liner's ribs on a panel's face at `z = side * face` (`side`
/// 1 or -1), `long` along X round 0 and from `from` to `tall` up: each a
/// tapering bar up the face between the plain borders, its ends sloped.
/// Five faces a rib (its back is on the panel), ten triangles.
fn ribs(body: &mut Body, long: f32, from: f32, tall: f32, face: f32, side: f32, look: PanelFace) {
    let room = long - 2.0 * RIB_END - RIB_BASE;
    let (low, high) = (from + RIB_BORDER, tall - RIB_BORDER);
    if room < 0.0 || high - low < 2.0 * RIB_DEEP + 0.05 {
        return;
    }
    let count = (room / RIB_PITCH).floor() as usize + 1;
    let first = -((count - 1) as f32) * RIB_PITCH / 2.0;
    // Along the wall only: across, a rib's sides would take one column of
    // the picture each and smear it into stripes.
    let uv = |v: Vec3| Vec2::new(look.u(v.x), tall - v.y);
    let out = Vec3::Z * side;
    for i in 0..count {
        let x = first + i as f32 * RIB_PITCH;
        let (b, f) = (RIB_BASE / 2.0, RIB_FACE / 2.0);
        let z0 = face * side;
        let z1 = (face + RIB_DEEP) * side;
        // At the panel: the rib's foot; at its face: inset by the taper
        // across and by its depth at each end (the 45° slopes).
        let foot = [
            Vec3::new(x - b, low, z0),
            Vec3::new(x + b, low, z0),
            Vec3::new(x + b, high, z0),
            Vec3::new(x - b, high, z0),
        ];
        let top = [
            Vec3::new(x - f, low + RIB_DEEP, z1),
            Vec3::new(x + f, low + RIB_DEEP, z1),
            Vec3::new(x + f, high - RIB_DEEP, z1),
            Vec3::new(x - f, high - RIB_DEEP, z1),
        ];
        let middle = Vec3::new(x, (low + high) / 2.0, z0);
        // Its face, then each side (bottom, right, top, left).
        outward(body, [top[0], top[1], top[2]], out, uv);
        outward(body, [top[0], top[2], top[3]], out, uv);
        for k in 0..4 {
            let j = (k + 1) % 4;
            let quad = [foot[k], foot[j], top[j], top[k]];
            let away = (quad[0] + quad[1] + quad[2] + quad[3]) / 4.0 - middle;
            let away = Vec3::new(away.x, away.y, 0.0).normalize_or_zero() + out * 0.5;
            outward(body, [quad[0], quad[1], quad[2]], away, uv);
            outward(body, [quad[0], quad[2], quad[3]], away, uv);
        }
    }
}

/// Adds the triangle `corners` to `body` (`triangle`), wound to face
/// `out`.
fn outward(body: &mut Body, [a, b, c]: [Vec3; 3], out: Vec3, uv: impl Fn(Vec3) -> Vec2) {
    if (b - a).cross(c - a).dot(out) < 0.0 {
        triangle(body, [a, c, b], uv);
    } else {
        triangle(body, [a, b, c], uv);
    }
}
