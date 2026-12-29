//! Every roof, checked by its geometry (Paul's 2026-12-25 roof pictures):
//! each roof shape with each covering, at low, usual and steep pitches,
//! with no, a usual and a wide overhang, on a rectangle and an L-shaped
//! house. No picture is needed to see that a roof:
//!
//! - lets no daylight into the attic (a ray from every way to points
//!   inside it is stopped by something);
//! - has caps that lie on the slopes, not over them (light under a ridge
//!   cap), and that stop where they meet another (no end poking out);
//! - has nothing standing proud of its slopes but what lies on them;
//! - has no piece that touches nothing holding it up;
//! - has no two pieces' faces in one plane where they show (flicker);
//! - has rake boards reaching the eaves' edge, however far the eaves reach;
//! - lays its covering up each slope the same way, with no jump where
//!   two of its pieces meet;
//! - has each trim (fascia, rakes, soffit, gutters, flashing) in one
//!   material and colour where its pieces meet, and its gables finished
//!   as the walls under them, raised bricks and courses and all.

use axcenity_core::{EnumItem, InstanceId, Value, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::building::{Block, Look};
use crate::floor_plan::{
    FaceKind, Layout, LineKind, Plan, RoofCovering, RoofFace, RoofLine, roof_blocks, roof_faces,
    roof_lines, wall_blocks,
};
use crate::floor_plan_tests::{floor_plan, room, wall};

/// The roof shapes built from slopes (all but flat and shed).
pub(crate) const SHAPES: [&str; 9] = [
    "Gable",
    "Hip",
    "Gambrel",
    "Mansard",
    "Saltbox",
    "ClippedGable",
    "DutchGable",
    "Pyramid",
    "Shed",
];

pub(crate) const COVERINGS: [&str; 11] = [
    "Plain",
    "AsphaltShingles",
    "ClayTiles",
    "ConcreteTiles",
    "Slate",
    "SyntheticSlate",
    "StandingSeam",
    "Corrugated",
    "CedarShakes",
    "Copper",
    "Gravel",
];

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// One house of the sweep.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Case {
    pub shape: &'static str,
    pub covering: &'static str,
    /// Degrees.
    pub pitch: f32,
    /// Units.
    pub overhang: f32,
    pub l_shaped: bool,
    /// The walls' outside finish (a PlanWallFinish); "" for none.
    pub finish: &'static str,
}

/// The walls of a 20 by 14 rectangle, or an L of it with a 10 by 10 wing.
fn outline(l_shaped: bool) -> Vec<(f32, f32)> {
    if l_shaped {
        vec![
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 24.0),
            (10.0, 24.0),
            (10.0, 14.0),
            (0.0, 14.0),
        ]
    } else {
        vec![(0.0, 0.0), (20.0, 0.0), (20.0, 14.0), (0.0, 14.0)]
    }
}

/// The world, plan and roof of `case`.
pub(crate) fn house(case: Case) -> (World, InstanceId, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let corners = outline(case.l_shaped);
    for i in 0..corners.len() {
        wall(
            &mut world,
            plan,
            corners[i],
            corners[(i + 1) % corners.len()],
        );
    }
    room(&mut world, plan, (5.0, 5.0));
    if !case.finish.is_empty() {
        world
            .set_property(plan, "OutsideFinish", item("PlanWallFinish", case.finish))
            .unwrap();
    }
    let roof = world.create(axcenity_core::ClassName::PlanRoof).unwrap();
    world
        .set_property(roof, "Shape", item("PlanRoofShape", case.shape))
        .unwrap();
    world
        .set_property(roof, "Covering", item("PlanRoofCovering", case.covering))
        .unwrap();
    world
        .set_property(roof, "Pitch", Value::Number(case.pitch as f64))
        .unwrap();
    world
        .set_property(roof, "Overhang", Value::Number(case.overhang as f64))
        .unwrap();
    world.set_parent(roof, Some(plan)).unwrap();
    (world, plan, roof)
}

/// What `case` builds.
pub(crate) struct Built {
    pub roof: Vec<Block>,
    pub walls: Vec<Block>,
    /// The walls' top.
    pub base: f32,
    /// The roof's top surface and its lines, as the covering sees them.
    pub faces: Vec<RoofFace>,
    pub lines: Vec<RoofLine>,
    pub covering: RoofCovering,
}

pub(crate) fn build(case: Case) -> Built {
    let (world, plan, roof) = house(case);
    let read = Plan::of(&world, plan).unwrap();
    let layout = Layout::of(&read);
    let made = read.roofs.iter().find(|r| r.id == roof).unwrap();
    let outlines = layout.roof_outlines(&read, made);
    let faces = roof_faces(&read, &outlines, made);
    let lines = roof_lines(&read, &outlines, made);
    let covering = made.covering;
    let roof = roof_blocks(&read, &outlines, made);
    let walls: Vec<Block> = (0..read.walls.len())
        .flat_map(|i| wall_blocks(&read, &layout, i))
        .collect();
    // The walls' top: the highest corner of any of them.
    let base = walls
        .iter()
        .flat_map(triangles)
        .flatten()
        .map(|p| p.y)
        .fold(f32::MIN, f32::max);
    Built {
        roof,
        walls,
        base,
        faces,
        lines,
        covering,
    }
}

/// `block`'s triangles in the plan's space, each facing out (anticlockwise
/// seen from outside); none for a model.
pub(crate) fn triangles(block: &Block) -> Vec<[Vec3; 3]> {
    match &block.look {
        Look::Part { wedge, .. } => {
            let half = block.size / 2.0;
            let p = |x: f32, y: f32, z: f32| {
                block.center + block.rotation * (Vec3::new(x, y, z) * half)
            };
            let quads: Vec<[(f32, f32, f32); 4]> = if *wedge {
                // Its slope rises from the bottom front (-Z) to the top
                // back (+Z): solid where y <= z.
                vec![
                    [(-1., -1., 1.), (1., -1., 1.), (1., 1., 1.), (-1., 1., 1.)],
                    [
                        (-1., -1., -1.),
                        (1., -1., -1.),
                        (1., -1., 1.),
                        (-1., -1., 1.),
                    ],
                    [(-1., -1., -1.), (-1., 1., 1.), (1., 1., 1.), (1., -1., -1.)],
                ]
            } else {
                vec![
                    [(-1., -1., 1.), (1., -1., 1.), (1., 1., 1.), (-1., 1., 1.)],
                    [
                        (1., -1., -1.),
                        (-1., -1., -1.),
                        (-1., 1., -1.),
                        (1., 1., -1.),
                    ],
                    [(-1., 1., 1.), (1., 1., 1.), (1., 1., -1.), (-1., 1., -1.)],
                    [
                        (-1., -1., -1.),
                        (1., -1., -1.),
                        (1., -1., 1.),
                        (-1., -1., 1.),
                    ],
                    [(1., -1., 1.), (1., -1., -1.), (1., 1., -1.), (1., 1., 1.)],
                    [
                        (-1., -1., -1.),
                        (-1., -1., 1.),
                        (-1., 1., 1.),
                        (-1., 1., -1.),
                    ],
                ]
            };
            let mut out = Vec::new();
            for q in quads {
                let [a, b, c, d] = q.map(|(x, y, z)| p(x, y, z));
                out.push([a, b, c]);
                out.push([a, c, d]);
            }
            if *wedge {
                // Its two triangular ends.
                out.push([p(-1., -1., -1.), p(-1., -1., 1.), p(-1., 1., 1.)]);
                out.push([p(1., -1., -1.), p(1., 1., 1.), p(1., -1., 1.)]);
            }
            out
        }
        Look::Swept(swept) => {
            let body = &swept.body;
            let at =
                |i: u32| block.center + block.rotation * Vec3::from(body.positions[i as usize]);
            body.indices
                .chunks_exact(3)
                .map(|t| [at(t[0]), at(t[1]), at(t[2])])
                .collect()
        }
        _ => Vec::new(),
    }
}

/// How far along `dir` from `from` the ray first meets `t`, edges
/// counted as met.
fn hit(from: Vec3, dir: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (e1, e2) = (b - a, c - a);
    let p = dir.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-9 {
        return None;
    }
    let inv = 1.0 / det;
    let s = from - a;
    let u = s.dot(p) * inv;
    let q = s.cross(e1);
    let v = dir.dot(q) * inv;
    let slack = 1e-3;
    if u < -slack || v < -slack || u + v > 1.0 + slack {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > 1e-4).then_some(t)
}

/// Directions over the whole sphere, about evenly spread.
fn directions(count: usize) -> Vec<Vec3> {
    let golden = std::f32::consts::PI * (3.0 - 5.0_f32.sqrt());
    (0..count)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
            let r = (1.0 - y * y).sqrt();
            let a = golden * i as f32;
            Vec3::new(r * a.cos(), y, r * a.sin())
        })
        .collect()
}

/// Points of the attic: just over the walls' top, well inside them.
fn attic(case: Case, base: f32) -> Vec<Vec3> {
    let mut points = vec![
        Vec3::new(5.0, base + 0.3, 5.0),
        Vec3::new(15.0, base + 0.3, 9.0),
        Vec3::new(10.0, base + 0.6, 7.0),
        Vec3::new(1.0, base + 0.15, 1.0),
        Vec3::new(19.0, base + 0.15, 13.0),
    ];
    if case.l_shaped {
        points.push(Vec3::new(15.0, base + 0.3, 20.0));
        points.push(Vec3::new(11.0, base + 0.15, 23.0));
    }
    points
}

/// Triangles grouped by block, each group with its box, so a ray tests
/// only the blocks it passes.
pub(crate) struct Scene {
    groups: Vec<(Vec3, Vec3, Vec<[Vec3; 3]>)>,
}

impl Scene {
    pub fn of<'a>(blocks: impl IntoIterator<Item = &'a Block>) -> Scene {
        let groups = blocks
            .into_iter()
            .map(triangles)
            .filter(|t| !t.is_empty())
            .map(|t| {
                let (lo, hi) = t.iter().flatten().fold(
                    (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                    |(lo, hi), p| (lo.min(*p), hi.max(*p)),
                );
                (lo - Vec3::splat(1e-3), hi + Vec3::splat(1e-3), t)
            })
            .collect();
        Scene { groups }
    }

    /// Whether a ray from `from` along `dir` meets anything.
    pub fn blocked(&self, from: Vec3, dir: Vec3) -> bool {
        let inv = dir.recip();
        self.groups.iter().any(|(lo, hi, tris)| {
            let (t0, t1) = ((*lo - from) * inv, (*hi - from) * inv);
            let near = t0.min(t1).max_element();
            let far = t0.max(t1).min_element();
            far >= near.max(0.0) && tris.iter().any(|&t| hit(from, dir, t).is_some())
        })
    }
}

/// Where daylight gets into the attic: each point and the way a ray from
/// it leaves the house without meeting anything.
fn daylight_in(built: &Built, case: Case) -> Vec<String> {
    let scene = Scene::of(built.roof.iter().chain(&built.walls));
    let mut out = Vec::new();
    for point in attic(case, built.base) {
        // Down through the room is the floor's (not made here).
        for dir in directions(400).into_iter().filter(|d| d.y > -0.15) {
            if !scene.blocked(point, dir) {
                out.push(format!(
                    "daylight into the attic from {point:.2} out {dir:.2}"
                ));
            }
        }
    }
    out
}

/// The roof's top over `p` (on the plan): the highest of its slopes'
/// faces there, if any covers it, with how upright that face's normal is
/// (its `y`, 1 on a flat roof), so a height over it can be measured
/// square to it.
fn surface_at(faces: &[RoofFace], p: Vec2) -> Option<(f32, f32)> {
    faces
        .iter()
        .filter(|f| f.kind != FaceKind::GableEnd)
        .filter_map(|f| {
            let [a, b, c] = f.corners;
            let (a2, b2, c2) = (a.xz(), b.xz(), c.xz());
            let det = (b2 - a2).perp_dot(c2 - a2);
            if det.abs() < 1e-9 {
                return None;
            }
            let u = (p - a2).perp_dot(c2 - a2) / det;
            let v = (b2 - a2).perp_dot(p - a2) / det;
            let e = 1e-3;
            let up = (b - a).cross(c - a).normalize_or_zero().y.abs();
            (u >= -e && v >= -e && u + v <= 1.0 + e)
                .then_some((a.y + (b.y - a.y) * u + (c.y - a.y) * v, up))
        })
        .reduce(|x, y| if y.0 > x.0 { y } else { x })
}

/// How far `p` is from the triangle `[a, b, c]`.
fn distance_to(p: Vec3, [a, b, c]: [Vec3; 3]) -> f32 {
    let n = (b - a).cross(c - a);
    if n.length_squared() < 1e-12 {
        return f32::MAX;
    }
    let n = n.normalize();
    let q = p - n * (p - a).dot(n);
    let inside = [(a, b), (b, c), (c, a)]
        .iter()
        .all(|&(x, y)| (y - x).cross(q - x).dot(n) >= -1e-6);
    if inside {
        return (p - q).length();
    }
    [(a, b), (b, c), (c, a)]
        .iter()
        .map(|&(x, y)| {
            let d = y - x;
            let t = ((p - x).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
            p.distance(x + d * t)
        })
        .fold(f32::MAX, f32::min)
}

/// How far `p` is from the nearest of the roof's sloping faces.
fn off_roof(faces: &[RoofFace], p: Vec3) -> f32 {
    faces
        .iter()
        .filter(|f| f.kind != FaceKind::GableEnd)
        .map(|f| distance_to(p, f.corners))
        .fold(f32::MAX, f32::min)
}

/// How far off the roof's faces (on the plan) `p` is, and the roof's
/// height at the nearest point of them.
fn nearest_edge(faces: &[RoofFace], p: Vec2) -> (f32, f32) {
    let mut best = (f32::MAX, 0.0);
    for f in faces.iter().filter(|f| f.kind != FaceKind::GableEnd) {
        for k in 0..3 {
            let (a, b) = (f.corners[k], f.corners[(k + 1) % 3]);
            let (a2, b2) = (a.xz(), b.xz());
            let d = b2 - a2;
            let t = ((p - a2).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
            let q = a2 + d * t;
            let off = q.distance(p);
            if off < best.0 {
                best = (off, a.y + (b.y - a.y) * t);
            }
        }
    }
    best
}

/// The highest point of the roof's faces' edges within `reach` of `p`
/// on the plan.
fn highest_edge_near(faces: &[RoofFace], p: Vec2, reach: f32) -> f32 {
    let mut best = f32::MIN;
    for f in faces.iter().filter(|f| f.kind != FaceKind::GableEnd) {
        for k in 0..3 {
            let (a, b) = (f.corners[k], f.corners[(k + 1) % 3]);
            let (a2, b2) = (a.xz(), b.xz());
            let d = b2 - a2;
            let t = ((p - a2).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
            if (a2 + d * t).distance(p) < reach {
                best = best.max(a.y + (b.y - a.y) * t);
            }
        }
    }
    best
}

/// How far over the roof's top a piece named `name` may stand.
fn allowed(name: &str, covering: RoofCovering) -> f32 {
    let cap = covering.ridge_cap_size().map_or(0.0, |(_, h)| h);
    match name {
        "Roof" | "RoofLining" => 0.02,
        "RidgeCap" => 0.45,
        "Covering" => cap.max(0.15) + 0.25,
        "Rake" => 0.3,
        "Flashing" | "ValleyFlashing" => 0.1,
        // Over the ends of a standing seam's seams.
        "HighSideCap" => 0.2,
        _ => 0.05,
    }
}

/// Pieces standing off the roof: over its top by more than they may
/// (square to the slope under them, and farther than that from every
/// slope, so a Dutch gable's rake over its hips is fine), or out past its
/// edge and over it.
fn proud(built: &Built) -> Vec<String> {
    let mut out = Vec::new();
    let flat = built.faces.iter().all(|f| f.normal.y > 0.999);
    for block in &built.roof {
        let allow = allowed(block.name, built.covering);
        // Things hung under the eaves are under them anyway.
        if matches!(
            block.name,
            "Downspout" | "DownspoutStrap" | "SplashBlock" | "SplashBlockEnd"
        ) {
            continue;
        }
        // A flat roof's parapet is its walls carried on up round the deck
        // (with their finish, corner boards, coping and scupper), meant to
        // stand over it.
        if flat
            && matches!(
                block.name,
                "Parapet" | "Relief" | "CornerBoard" | "Coping" | "Scupper"
            )
        {
            continue;
        }
        let mut worst: Option<(f32, Vec3)> = None;
        for p in triangles(block).into_iter().flatten() {
            let over = match surface_at(&built.faces, p.xz()) {
                Some((top, up)) => (p.y - top) * up - allow,
                None => {
                    // Tiles and boards may run a little past the edge.
                    let (off, edge) = nearest_edge(&built.faces, p.xz());
                    if off < 0.3 {
                        p.y - edge - allow
                    } else {
                        p.y - edge - 0.05
                    }
                }
            };
            if over <= 0.0 {
                continue;
            }
            // Under the roof's edge beside it (a board hung under the
            // edge of a Dutch gable's upper slopes, over its hips).
            if p.y < highest_edge_near(&built.faces, p.xz(), 0.3) - 0.05 {
                continue;
            }
            let over = over.min(off_roof(&built.faces, p) - allow);
            if over > 0.0 && worst.is_none_or(|(w, _)| over > w) {
                worst = Some((over, p));
            }
        }
        if let Some((over, p)) = worst {
            out.push(format!(
                "{} stands {over:.3} too high at {p:.2}",
                block.name
            ));
        }
    }
    out
}

/// The corners of `block`'s box, a little grown.
fn bounds(block: &Block, grow: f32) -> Option<(Vec3, Vec3)> {
    let points: Vec<Vec3> = triangles(block).into_iter().flatten().collect();
    if points.is_empty() {
        return None;
    }
    let (lo, hi) = points.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    Some((lo - Vec3::splat(grow), hi + Vec3::splat(grow)))
}

/// Pieces of the roof that touch nothing the walls hold up, through
/// any chain of pieces (boxes, so a near miss counts as touching).
fn floating(built: &Built) -> Vec<String> {
    let boxes: Vec<Option<(Vec3, Vec3)>> = built
        .walls
        .iter()
        .chain(&built.roof)
        .map(|b| bounds(b, 0.02))
        .collect();
    let walls = built.walls.len();
    let touch = |a: (Vec3, Vec3), b: (Vec3, Vec3)| a.0.cmple(b.1).all() && b.0.cmple(a.1).all();
    let mut held: Vec<bool> = (0..boxes.len()).map(|i| i < walls).collect();
    let mut grew = true;
    while grew {
        grew = false;
        for i in walls..boxes.len() {
            let Some(me) = boxes[i] else {
                held[i] = true;
                continue;
            };
            if held[i] {
                continue;
            }
            if (0..boxes.len()).any(|k| held[k] && boxes[k].is_some_and(|other| touch(me, other))) {
                held[i] = true;
                grew = true;
            }
        }
    }
    (walls..boxes.len())
        .filter(|&i| !held[i])
        // On the ground, which isn't made here.
        .filter(|&i| boxes[i].is_none_or(|(lo, _)| lo.y > 0.05))
        .map(|i| {
            let block = &built.roof[i - walls];
            format!("{} floats at {:.2}", block.name, block.center)
        })
        .collect()
}

/// Faces of two pieces lying in one plane, facing the same way and
/// overlapping (they flicker as they fight to be drawn).
fn same_plane(built: &Built) -> Vec<String> {
    // Each triangle with its unit normal and its plane's offset, filed by
    // the plane rounded.
    type Entry = (usize, [Vec3; 3], Vec3, f32);
    let mut files: std::collections::HashMap<(i32, i32, i32, i32), Vec<Entry>> = Default::default();
    for (k, block) in built.roof.iter().chain(&built.walls).enumerate() {
        for t in triangles(block) {
            let n = (t[1] - t[0]).cross(t[2] - t[0]);
            // Under the ground (the plan's ground is at 0), unseen.
            if n.length() < 1e-4 || t.iter().all(|p| p.y <= 1e-3) {
                continue;
            }
            let n = n.normalize();
            let d = n.dot(t[0]);
            let key = (
                (n.x * 50.0).round() as i32,
                (n.y * 50.0).round() as i32,
                (n.z * 50.0).round() as i32,
                (d * 20.0).round() as i32,
            );
            files.entry(key).or_default().push((k, t, n, d));
        }
    }
    let names: Vec<&str> = built
        .roof
        .iter()
        .chain(&built.walls)
        .map(|b| b.name)
        .collect();
    // A face hidden behind something from every way it can be seen
    // doesn't show its flicker.
    let scene = Scene::of(built.roof.iter().chain(&built.walls));
    let seen = |t: [Vec3; 3], n: Vec3| {
        let from = (t[0] + t[1] + t[2]) / 3.0 + n * 0.003;
        let side = n.any_orthonormal_vector();
        let other = n.cross(side);
        let ways = [
            n,
            (n + side).normalize(),
            (n - side).normalize(),
            (n + other).normalize(),
            (n - other).normalize(),
        ];
        ways.iter().any(|&d| !scene.blocked(from, d))
    };
    let mut out = Vec::new();
    let keys: Vec<_> = files.keys().copied().collect();
    for key in keys {
        let mine = &files[&key];
        // Rounding may split one plane over neighbouring offsets.
        let mut near: Vec<&Entry> = Vec::new();
        for dd in [-1, 0, 1] {
            if let Some(list) = files.get(&(key.0, key.1, key.2, key.3 + dd)) {
                near.extend(list.iter());
            }
        }
        for a in mine {
            for b in &near {
                if b.0 <= a.0 || a.2.dot(b.2) < 0.9998 || (a.3 - b.3).abs() > 0.05 {
                    continue;
                }
                // Each of b's corners on a's plane.
                if b.1.iter().any(|&v| a.2.dot(v - a.1[0]).abs() > 0.004) {
                    continue;
                }
                let area = overlap(a.1, b.1, a.2);
                if area > 0.01 && seen(a.1, a.2) {
                    out.push(format!(
                        "{} and {} share a plane at {:.2} ({area:.3} square units)",
                        names[a.0],
                        names[b.0],
                        (a.1[0] + a.1[1] + a.1[2]) / 3.0
                    ));
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The area two triangles in one plane (normal `n`) share.
fn overlap(a: [Vec3; 3], b: [Vec3; 3], n: Vec3) -> f32 {
    let u = (a[1] - a[0]).normalize();
    let v = n.cross(u);
    let flat = |t: [Vec3; 3]| t.map(|p| Vec2::new(p.dot(u), p.dot(v)));
    let mut poly: Vec<Vec2> = flat(a).to_vec();
    let clip = flat(b);
    // Each anticlockwise (seen down the normal).
    let wind = |t: &[Vec2]| (t[1] - t[0]).perp_dot(t[2] - t[0]);
    if wind(&poly) < 0.0 {
        poly.reverse();
    }
    let mut clip = clip.to_vec();
    if wind(&clip) < 0.0 {
        clip.reverse();
    }
    for k in 0..3 {
        let (e0, e1) = (clip[k], clip[(k + 1) % 3]);
        let inside = |p: Vec2| (e1 - e0).perp_dot(p - e0) >= 0.0;
        let mut next = Vec::new();
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            if inside(p) {
                next.push(p);
            }
            if inside(p) != inside(q) {
                let (dp, dq) = ((e1 - e0).perp_dot(p - e0), (e1 - e0).perp_dot(q - e0));
                next.push(p + (q - p) * (dp / (dp - dq)));
            }
        }
        poly = next;
        if poly.len() < 3 {
            return 0.0;
        }
    }
    let mut area = 0.0;
    for i in 1..poly.len() - 1 {
        area += (poly[i] - poly[0]).perp_dot(poly[i + 1] - poly[0]) / 2.0;
    }
    area.abs()
}

/// Rake boards that stop short of the roof's edge they run along: each
/// must reach as far as the roof's faces do along its gable end (out to
/// the eaves' edge, however far the eaves reach), and at each end be as
/// high as the roof there.
fn rakes_short(built: &Built) -> Vec<String> {
    let mut out = Vec::new();
    let corners: Vec<Vec3> = built
        .faces
        .iter()
        .filter(|f| f.kind != FaceKind::GableEnd)
        .flat_map(|f| f.corners)
        .collect();
    for block in built.roof.iter().filter(|b| b.name == "Rake") {
        let points: Vec<Vec3> = triangles(block).into_iter().flatten().collect();
        if points.is_empty() {
            continue;
        }
        // Its way along on the plan: the way its points spread most.
        let spread = |d: Vec2| {
            let along: Vec<f32> = points.iter().map(|p| p.xz().dot(d)).collect();
            along.iter().cloned().fold(f32::MIN, f32::max)
                - along.iter().cloned().fold(f32::MAX, f32::min)
        };
        let d = if spread(Vec2::X) >= spread(Vec2::Y) {
            Vec2::X
        } else {
            Vec2::Y
        };
        let across = d.perp();
        let line: f32 =
            points.iter().map(|p| p.xz().dot(across)).sum::<f32>() / points.len() as f32;
        let mine: Vec<f32> = points.iter().map(|p| p.xz().dot(d)).collect();
        let (lo, hi) = (
            mine.iter().cloned().fold(f32::MAX, f32::min),
            mine.iter().cloned().fold(f32::MIN, f32::max),
        );
        // The roof's corners on that gable end, those the board runs
        // between.
        let roof: Vec<&Vec3> = corners
            .iter()
            .filter(|c| (c.xz().dot(across) - line).abs() < 0.6)
            .filter(|c| (lo - 3.5..=hi + 3.5).contains(&c.xz().dot(d)))
            .collect();
        if roof.is_empty() {
            continue;
        }
        let (rlo, rhi) = roof.iter().fold((f32::MAX, f32::MIN), |(a, b), c| {
            (a.min(c.xz().dot(d)), b.max(c.xz().dot(d)))
        });
        if lo > rlo + 0.15 || hi < rhi - 0.15 {
            out.push(format!(
                "Rake at {:.2} runs {lo:.2} to {hi:.2}, the roof's edge {rlo:.2} to {rhi:.2}",
                block.center
            ));
        }
        // At each end, its top is the roof's edge there.
        for (end, at) in [(lo, rlo), (hi, rhi)] {
            let top = points
                .iter()
                .filter(|p| (p.xz().dot(d) - end).abs() < 0.2)
                .map(|p| p.y)
                .fold(f32::MIN, f32::max);
            let edge = roof
                .iter()
                .filter(|c| (c.xz().dot(d) - at).abs() < 0.2)
                .map(|c| c.y)
                .fold(f32::MIN, f32::max);
            if edge > f32::MIN && (top - edge).abs() > 0.15 && (end - at).abs() < 0.2 {
                out.push(format!(
                    "Rake at {:.2} ends {:.2} off the roof's edge height at {end:.2}",
                    block.center,
                    top - edge
                ));
            }
        }
    }
    out
}

/// Light under the caps on ridges and hips: points just over the roof's
/// top under a cap, and a ray from one that leaves without meeting the
/// cap (or the roof).
fn light_under_caps(built: &Built) -> Vec<String> {
    let caps: Vec<&Block> = built
        .roof
        .iter()
        .filter(|b| matches!(b.name, "RidgeCap" | "Covering" | "Roof"))
        .collect();
    if !built.roof.iter().any(|b| b.name == "RidgeCap") && built.covering.ridge_cap_size().is_none()
    {
        return Vec::new();
    }
    let scene = Scene::of(caps);
    let ups: Vec<Vec3> = directions(300).into_iter().filter(|d| d.y > 0.02).collect();
    let mut out = Vec::new();
    for line in built
        .lines
        .iter()
        .filter(|l| matches!(l.kind, LineKind::Ridge | LineKind::Hip))
    {
        let (a, b) = (line.a.xz(), line.b.xz());
        let across = (b - a).normalize_or_zero().perp();
        for s in [0.02, 0.25, 0.5, 0.75, 0.98] {
            for side in [-0.12, 0.12] {
                let p = a + (b - a) * s + across * side;
                let Some((top, _)) = surface_at(&built.faces, p) else {
                    continue;
                };
                let from = Vec3::new(p.x, top + 0.01, p.y);
                if let Some(dir) = ups.iter().find(|&&d| !scene.blocked(from, d)) {
                    out.push(format!(
                        "light under the {:?} cap at {from:.2} along {dir:.2}",
                        line.kind
                    ));
                }
            }
        }
    }
    out
}

/// Slab tops whose textures don't run up their slope, or jump where two
/// slabs of one slope meet.
fn covering_runs(built: &Built) -> Vec<String> {
    let mut out = Vec::new();
    // Each plane's offset, from the first slab top found on it.
    let mut offsets: Vec<(&str, Vec3, f32, Vec2)> = Vec::new();
    for block in built
        .roof
        .iter()
        .filter(|b| matches!(b.name, "Roof" | "Covering"))
    {
        // A covering lies over the slab, its top up to a tile's height.
        let reach = if block.name == "Roof" { 0.05 } else { 0.6 };
        let Look::Swept(swept) = &block.look else {
            continue;
        };
        let body = &swept.body;
        let at = |i: u32| block.center + block.rotation * Vec3::from(body.positions[i as usize]);
        for t in body.indices.chunks_exact(3) {
            let [p, q, r] = [at(t[0]), at(t[1]), at(t[2])];
            let n = (q - p).cross(r - p);
            if n.length() < 1e-5 {
                continue;
            }
            let n = n.normalize();
            if n.y < 0.05 {
                continue;
            }
            // Its top only: on one of the roof's faces' planes, over that
            // face (a corrugation's or tile's side can be parallel to
            // another face of an L further off).
            let middle = (p + q + r) / 3.0;
            let on_face = built.faces.iter().find_map(|f| {
                let m = (f.corners[1] - f.corners[0])
                    .cross(f.corners[2] - f.corners[0])
                    .normalize_or_zero();
                let m = if m.y < 0.0 { -m } else { m };
                (m.dot(n) > 0.999
                    && (p - f.corners[0]).dot(m).abs() < reach
                    && distance_to(middle, f.corners) < reach + 0.3)
                    .then_some(m)
            });
            // Measured on the face's own plane: a facet tipped a little
            // across it (a corrugation's wave) carries the face's map
            // projected onto it, which is right.
            let Some(n) = on_face else {
                continue;
            };
            // A cap lays its maps along its ridge, hip or break.
            let by_cap = block.name == "Covering"
                && built.lines.iter().any(|l| {
                    matches!(l.kind, LineKind::Ridge | LineKind::Hip | LineKind::Break) && {
                        let (a, b) = (l.a.xz(), l.b.xz());
                        let d = b - a;
                        let t = ((middle.xz() - a).dot(d) / d.length_squared().max(1e-9))
                            .clamp(0.0, 1.0);
                        (a + d * t).distance(middle.xz()) < 1.2
                    }
                });
            if by_cap {
                continue;
            }
            let uv = |i: u32| Vec2::from(body.uvs[i as usize]);
            let [up, uq, ur] = [uv(t[0]), uv(t[1]), uv(t[2])];
            // The slope's own frame: up it, and level across it.
            let v = (Vec3::Y - n * n.y).normalize_or_zero();
            if v == Vec3::ZERO {
                continue;
            }
            let u = v.cross(n).normalize();
            let local = |x: Vec3| Vec2::new((x - p).dot(u), (x - p).dot(v));
            let (lq, lr) = (local(q), local(r));
            // The map from (along, up) to UV over the triangle.
            let det = lq.perp_dot(lr);
            if det.abs() < 1e-6 {
                continue;
            }
            let (dq, dr) = (uq - up, ur - up);
            let d_along = (dq * lr.y - dr * lq.y) / det;
            let d_up = (dr * lq.x - dq * lr.x) / det;
            let tile = crate::building::TILE_SIZE;
            let want_along = Vec2::new(1.0 / tile, 0.0);
            let want_up = Vec2::new(0.0, -1.0 / tile);
            if (d_along - want_along).length() > 1e-3 || (d_up - want_up).length() > 1e-3 {
                out.push(format!(
                    "{} at {p:.2} runs u {d_along:.3}, v {d_up:.3} (along, up) per unit",
                    block.name
                ));
                continue;
            }
            // Where the frame puts p's UV: its offset, the same (but for
            // whole copies) on every slab of the plane.
            let offset = up - Vec2::new(p.dot(u), -p.dot(v)) / tile;
            let d = n.dot(p);
            let name = block.name;
            match offsets
                .iter()
                .find(|(k, m, e, _)| *k == name && m.dot(n) > 0.9999 && (e - d).abs() < 0.02)
            {
                Some((_, _, _, first)) => {
                    let jump = offset - *first;
                    let jump = jump - jump.round();
                    if jump.length() > 0.01 {
                        out.push(format!("{name} jumps {jump:.3} at {p:.2}"));
                    }
                }
                None => offsets.push((name, n, d, offset)),
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Every fault the checks find on `case`.
/// What a block is drawn in: material, colour (to 1/1000) and file.
fn drawn_in(block: &Block) -> Option<String> {
    let (material, color, variant) = match &block.look {
        Look::Part {
            material,
            color,
            variant,
            ..
        } => (material, color, variant),
        Look::Swept(swept) => (&swept.material, &swept.color, &swept.variant),
        _ => return None,
    };
    Some(format!(
        "{material:?} {:.3} {:.3} {:.3} {variant:?}",
        color.r, color.g, color.b
    ))
}

/// The trims a piece is part of: pieces of one that touch must be drawn
/// alike (Paul's gambrel: "why is this section a different color").
/// A gable is its wall's outside finish, its relief the wall's relief.
const TRIMS: [&[&str]; 7] = [
    &["Fascia"],
    &["Rake"],
    &["Soffit", "RoofLining", "EaveReturn"],
    &[
        "Gutter",
        "GutterCap",
        "GutterHanger",
        "Downspout",
        "DownspoutStrap",
    ],
    &["Flashing", "ValleyFlashing", "DripEdge"],
    &["Gable", "Cladding"],
    &["Relief"],
];

/// Touching pieces of one trim drawn in different materials or colours.
fn mismatched_trim(built: &Built) -> Vec<String> {
    let mut faults = Vec::new();
    for trim in TRIMS {
        let pieces: Vec<(&Block, String, (Vec3, Vec3))> = built
            .roof
            .iter()
            .chain(&built.walls)
            .filter(|block| trim.contains(&block.name))
            .filter_map(|block| Some((block, drawn_in(block)?, bounds(block, 0.02)?)))
            .collect();
        for (i, (a, look_a, (lo_a, hi_a))) in pieces.iter().enumerate() {
            for (b, look_b, (lo_b, hi_b)) in &pieces[i + 1..] {
                let touch = lo_a.cmple(*hi_b).all() && lo_b.cmple(*hi_a).all();
                if touch && look_a != look_b {
                    faults.push(format!(
                        "{}/{} meet drawn unlike: {look_a} and {look_b}",
                        a.name, b.name
                    ));
                }
            }
        }
    }
    faults.sort();
    faults.dedup();
    faults
}

pub(crate) fn faults(case: Case, with_daylight: bool) -> Vec<String> {
    let built = build(case);
    let mut out = Vec::new();
    if with_daylight {
        out.extend(daylight_in(&built, case));
    }
    out.extend(proud(&built));
    out.extend(floating(&built));
    out.extend(same_plane(&built));
    out.extend(rakes_short(&built));
    out.extend(light_under_caps(&built));
    out.extend(covering_runs(&built));
    out.extend(mismatched_trim(&built));
    out
}

/// The faults of each case, one line of each kind with how many.
fn report(cases: impl IntoIterator<Item = Case>, with_daylight: bool) -> Vec<String> {
    let mut out = Vec::new();
    for case in cases {
        let found = faults(case, with_daylight);
        if found.is_empty() {
            continue;
        }
        let mut kinds: Vec<(String, usize, String)> = Vec::new();
        for f in found {
            let key: String = f
                .split(" at ")
                .next()
                .unwrap_or(&f)
                .chars()
                .filter(|c| !c.is_ascii_digit() && *c != '.' && *c != '-')
                .collect();
            match kinds.iter_mut().find(|(k, _, _)| *k == key) {
                Some(k) => k.1 += 1,
                None => kinds.push((key, 1, f)),
            }
        }
        for (_, count, example) in kinds {
            out.push(format!("{case:?}: {count} x {example}"));
        }
    }
    out
}

/// Every shape at each pitch and overhang, on a rectangle and an L.
fn shapes_sweep(covering: &'static str) -> Vec<Case> {
    let mut cases = Vec::new();
    for shape in SHAPES {
        for pitch in [15.0, 30.0, 50.0] {
            for overhang in [0.0, 1.5, 3.0] {
                for l_shaped in [false, true] {
                    cases.push(Case {
                        shape,
                        covering,
                        pitch,
                        overhang,
                        l_shaped,
                        finish: "",
                    });
                }
            }
        }
    }
    cases
}

/// Every covering on every shape, at the usual pitch and overhang.
fn coverings_sweep() -> Vec<Case> {
    let mut cases = Vec::new();
    for shape in SHAPES {
        for covering in COVERINGS {
            for l_shaped in [false, true] {
                cases.push(Case {
                    shape,
                    covering,
                    pitch: 30.0,
                    overhang: 1.5,
                    l_shaped,
                    finish: "",
                });
            }
        }
    }
    cases
}

/// Every roof shape at a low, usual and steep pitch with a usual and a
/// wide overhang on a rectangle: nothing to see through, loose, poking
/// out or flickering.
/// The outside finishes with depth of their own (bricks, courses,
/// battens, stones, ribs), each over every shape with gable ends.
const FINISHES: [&str; 6] = [
    "Brick",
    "LapSiding",
    "BoardAndBatten",
    "Fieldstone",
    "WoodShingles",
    "MetalCladding",
];

fn finishes_sweep() -> Vec<Case> {
    let mut cases = Vec::new();
    for shape in [
        "Gable",
        "Gambrel",
        "Saltbox",
        "ClippedGable",
        "DutchGable",
        "Shed",
        "Flat",
    ] {
        for finish in FINISHES {
            cases.push(Case {
                shape,
                covering: "Slate",
                pitch: 30.0,
                overhang: 1.5,
                l_shaped: false,
                finish,
            });
        }
    }
    // A flat roof's parapet over an L's inside corner too.
    for finish in FINISHES {
        cases.push(Case {
            shape: "Flat",
            covering: "Plain",
            pitch: 30.0,
            overhang: 1.5,
            l_shaped: true,
            finish,
        });
    }
    cases
}

/// A gable (or a flat roof's parapet) over a finished wall is finished as
/// the wall is (Paul's gambrel: flat brick over raised brick read as a
/// pale triangle): the same look, the finish's relief standing as far out of it as the
/// wall's, cut to the gable so none of it shows over the roof.
#[test]
fn every_gable_is_finished_as_the_wall_under_it() {
    for case in finishes_sweep() {
        let built = build(case);
        let found = mismatched_trim(&built);
        assert!(found.is_empty(), "{case:?}: {}", found.join("\n"));
        let farthest = |blocks: &[Block], name: &str| {
            blocks
                .iter()
                .filter(|b| b.name == name)
                .flat_map(triangles)
                .flatten()
                .map(|p| -p.x)
                .fold(f32::MIN, f32::max)
        };
        // The gable end over the wall at x = 0 (its face looking -x):
        // its skin in the plane of the wall's (but a Dutch gable's, set
        // back on its hips), its relief as far out of that.
        // (A flat roof's parapet is finished so too.)
        let skin = if case.shape == "Flat" {
            "Parapet"
        } else {
            "Gable"
        };
        let skins = (
            farthest(&built.walls, "Cladding"),
            farthest(&built.roof, skin),
        );
        let reliefs = (
            farthest(&built.walls, "Relief"),
            farthest(&built.roof, "Relief"),
        );
        assert!(reliefs.0 > skins.0, "{case:?}: the wall has no relief");
        if case.shape != "DutchGable" {
            assert!(
                (skins.0 - skins.1).abs() < 1e-3,
                "{case:?}: skins {skins:?}"
            );
        }
        assert!(
            ((reliefs.0 - skins.0) - (reliefs.1 - skins.1)).abs() < 1e-3,
            "{case:?}: the gable's relief stands {}, the wall's {}",
            reliefs.1 - skins.1,
            reliefs.0 - skins.0
        );
        // None of it past its gable's edges, seen square on to the
        // gable's face (each gable faces along x or z here).
        let gables: Vec<[Vec3; 3]> = built
            .roof
            .iter()
            .filter(|b| b.name == skin)
            .flat_map(triangles)
            .collect();
        let within = |p: Vec3| {
            gables.iter().any(|&[a, b, c]| {
                let n = (b - a).cross(c - a).normalize_or_zero();
                let flat = |q: Vec3| if n.x.abs() > 0.99 { q.zy() } else { q.xy() };
                if (n.x.abs() < 0.99 && n.z.abs() < 0.99) || (p - a).dot(n).abs() > 0.2 {
                    return false;
                }
                let (a, b, c, q) = (flat(a), flat(b), flat(c), flat(p));
                let det = (b - a).perp_dot(c - a);
                let u = (q - a).perp_dot(c - a) / det;
                let v = (b - a).perp_dot(q - a) / det;
                let e = 1e-3;
                u >= -e && v >= -e && u + v <= 1.0 + e
            })
        };
        for p in built
            .roof
            .iter()
            .filter(|b| b.name == "Relief")
            .flat_map(triangles)
            .flatten()
        {
            assert!(within(p), "{case:?}: relief at {p} past its gable");
        }
    }
}

#[test]
fn every_roof_shape_on_a_rectangle_is_built_whole() {
    let cases = shapes_sweep("Plain").into_iter().filter(|c| !c.l_shaped);
    let found = report(cases, true);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Every covering on every shape on a rectangle lies on its slopes, laid
/// up them, its caps stopping where they meet.
#[test]
fn every_covering_on_a_rectangle_lies_right() {
    let cases = coverings_sweep().into_iter().filter(|c| !c.l_shaped);
    let found = report(cases, false);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The rest of the sweep: L-shaped houses and roofs with no overhang
/// (`cargo nextest run -p axcenity-procedural --run-ignored only
/// whole_sweep --no-capture` prints what's still wrong with them).
#[test]
#[ignore = "slow: about a minute in release"]
fn whole_sweep() {
    let mut found = report(shapes_sweep("Plain"), true);
    found.extend(report(coverings_sweep(), false));
    found.extend(report(finishes_sweep(), false));
    for f in &found {
        println!("{f}");
    }
    assert!(found.is_empty(), "{} kinds of fault", found.len());
}

/// What's chosen for the roof's trim (`roof_trim.rs`) draws each of its
/// parts: the whole roof's choice all but the ridge caps, a part set
/// apart its own, and each trim still alike where its pieces meet.
#[test]
fn a_roof_s_trim_is_drawn_as_chosen() {
    // On an L, for its valleys' flashing (the slate caps the knee).
    let case = Case {
        shape: "Gambrel",
        covering: "Slate",
        pitch: 30.0,
        overhang: 1.5,
        l_shaped: true,
        finish: "Brick",
    };
    let (mut world, plan, roof) = house(case);
    world
        .set_property(
            roof,
            "Trim",
            Value::String(
                "Trim: Wood 0.9 0.8 0.7; Gutters: Metal 0.2 0.2 0.2; RidgeCaps: Metal 1 1 1".into(),
            ),
        )
        .unwrap();
    let read = Plan::of(&world, plan).unwrap();
    let layout = Layout::of(&read);
    let made = read.roofs.iter().find(|r| r.id == roof).unwrap();
    let outlines = layout.roof_outlines(&read, made);
    let blocks = roof_blocks(&read, &outlines, made);
    let looks = |name: &str| -> Vec<String> {
        let mut looks: Vec<String> = blocks
            .iter()
            .filter(|b| b.name == name)
            .filter_map(drawn_in)
            .collect();
        looks.sort();
        looks.dedup();
        looks
    };
    let wood = "Wood 0.900 0.800 0.700 None".to_owned();
    let metal = "Metal 0.200 0.200 0.200 None".to_owned();
    for name in [
        "Fascia",
        "Rake",
        "Soffit",
        "RoofLining",
        "Flashing",
        "DripEdge",
    ] {
        assert_eq!(looks(name), vec![wood.clone()], "{name}");
    }
    for name in ["Gutter", "Downspout"] {
        assert_eq!(looks(name), vec![metal.clone()], "{name}");
    }
    // The slate's caps set apart, as a model of their own.
    let covering = looks("Covering");
    assert!(
        covering.contains(&"Metal 1.000 1.000 1.000 None".to_owned()),
        "{covering:?}"
    );
    assert!(covering.iter().all(|look| !look.starts_with("Slate")) || covering.len() == 2);
}

#[test]
fn runs_of_two_speeds_meet_on_a_mitre_at_their_corner() {
    // On an L, a saltbox's long back (x = 20, twice as fast, so its eave
    // reaches twice as far) meets the front's eave at its corner by
    // (20, 0).
    let built = build(Case {
        shape: "Saltbox",
        covering: "Plain",
        pitch: 30.0,
        overhang: 1.5,
        l_shaped: true,
        finish: "",
    });
    // Each piece's least and most corner.
    let pieces = |name: &str| -> Vec<(Vec3, Vec3)> {
        built
            .roof
            .iter()
            .filter(|b| b.name == name)
            .map(|b| {
                let ts = triangles(b);
                let lo = ts.iter().flatten().fold(Vec3::MAX, |a, p| a.min(*p));
                let hi = ts.iter().flatten().fold(Vec3::MIN, |a, p| a.max(*p));
                (lo, hi)
            })
            .collect()
    };
    for name in ["Fascia", "Gutter"] {
        let all = pieces(name);
        // The front's run (along z < 0 from x < 0) and the back's (along
        // x > 20 up past z = 24).
        let front = all.iter().find(|(lo, hi)| lo.x < 0.0 && hi.z < 0.0);
        let back = all.iter().find(|(lo, hi)| lo.x > 20.0 && hi.z > 24.0);
        let (Some(front), Some(back)) = (front, back) else {
            panic!("{name}: no front or back run in {all:.2?}");
        };
        // Neither runs on out past the other's face, and both reach the
        // corner between them.
        assert!(
            (front.1.x - back.1.x).abs() < 0.05 && (back.0.z - front.0.z).abs() < 0.05,
            "{name}s don't meet at the corner: front {front:.2?}, back {back:.2?}"
        );
    }
    // No gutter cap or eave return there, and one downspout.
    let corner = Vec2::new(23.0, -1.5);
    let near = |name: &str, reach: f32| {
        built
            .roof
            .iter()
            .filter(|b| b.name == name)
            .filter(|b| {
                let ts = triangles(b);
                let mean = ts.iter().flatten().sum::<Vec3>() / (ts.len() * 3).max(1) as f32;
                let at = if ts.is_empty() { b.center } else { mean };
                at.xz().distance(corner) < reach
            })
            .count()
    };
    assert_eq!(near("GutterCap", 4.0), 0);
    assert_eq!(near("EaveReturn", 4.0), 0);
    assert_eq!(near("SplashBlock", 6.0), 1);
}

/// A pyramid can't meet in one point round an inside corner: on an L
/// it's built as a hip roof.
#[test]
fn a_pyramid_on_an_l_is_a_hip_roof() {
    let roof = |shape: &'static str| {
        let built = build(Case {
            shape,
            covering: "Plain",
            pitch: 30.0,
            overhang: 1.5,
            l_shaped: true,
            finish: "",
        });
        let mut tops: Vec<[i32; 3]> = built
            .faces
            .iter()
            .flat_map(|face| face.corners.iter())
            .map(|p| (*p * 100.0).round().as_ivec3().to_array())
            .collect();
        tops.sort();
        tops
    };
    assert_eq!(roof("Pyramid"), roof("Hip"));
    let (world, plan, made) = house(Case {
        shape: "Pyramid",
        covering: "Plain",
        pitch: 30.0,
        overhang: 1.5,
        l_shaped: true,
        finish: "",
    });
    let read = Plan::of(&world, plan).unwrap();
    let pyramid = read.roofs.iter().find(|r| r.id == made).unwrap();
    assert!(!crate::floor_plan::pyramid_fits(&read, pyramid));
    let (world, plan, made) = house(Case {
        shape: "Pyramid",
        covering: "Plain",
        pitch: 30.0,
        overhang: 1.5,
        l_shaped: false,
        finish: "",
    });
    let read = Plan::of(&world, plan).unwrap();
    let pyramid = read.roofs.iter().find(|r| r.id == made).unwrap();
    assert!(crate::floor_plan::pyramid_fits(&read, pyramid));
}

/// The highest and lowest points of every piece named `name`.
fn reach_of(built: &Built, name: &str) -> Vec<(Vec3, Vec3)> {
    built
        .roof
        .iter()
        .filter(|b| b.name == name)
        .filter_map(|b| bounds(b, 0.0))
        .collect()
}

/// A shed roof with no overhang ends its standing seams under a metal cap
/// along the high side, not as a row of stubs against the sky.
#[test]
fn a_shed_s_seams_end_under_a_cap_on_its_high_side() {
    let case = Case {
        shape: "Shed",
        covering: "StandingSeam",
        pitch: 30.0,
        overhang: 0.0,
        l_shaped: false,
        finish: "",
    };
    let built = build(case);
    let caps = reach_of(&built, "HighSideCap");
    assert_eq!(caps.len(), 1, "one cap along the high side");
    let (low, high) = caps[0];
    // Every seam's top end is under the cap where it reaches the edge.
    let seams_top = built
        .roof
        .iter()
        .filter(|b| b.name == "Covering")
        .flat_map(triangles)
        .flatten()
        .fold(f32::MIN, |a, p| a.max(p.y));
    assert!(seams_top < high.y, "seams {seams_top} over the cap {high}");
    assert!(
        high.y - low.y < 0.6,
        "a thin cap, not a wall: {low}..{high}"
    );
    assert_eq!(faults(case, false), Vec::<String>::new());
}

/// A flat roof's parapet carries the walls' corner boards on up to its
/// coping.
#[test]
fn a_parapet_s_corner_boards_run_up_to_its_coping() {
    let built = build(Case {
        shape: "Flat",
        covering: "Plain",
        pitch: 30.0,
        overhang: 0.0,
        l_shaped: false,
        finish: "LapSiding",
    });
    let coping = reach_of(&built, "Coping")
        .iter()
        .fold(f32::MAX, |a, (low, _)| a.min(low.y));
    let boards = reach_of(&built, "CornerBoard");
    // As on the walls under them: a board on each face at each outside
    // corner.
    assert_eq!(boards.len(), 8, "two at each outside corner");
    let under: Vec<(Vec3, Vec3)> = built
        .walls
        .iter()
        .filter(|b| b.name == "CornerBoard")
        .filter_map(|b| bounds(b, 0.0))
        .collect();
    for (low, high) in boards {
        assert!(low.y < built.base + 0.05, "starts down at the walls' top");
        // In line with the wall's own board under it.
        assert!(
            under.iter().any(|(l, h)| {
                (l.xz() - low.xz()).length() < 0.005 && (h.xz() - high.xz()).length() < 0.005
            }),
            "no wall board under the one at {low}..{high}"
        );
        assert!(
            (high.y - coping).abs() < 0.1,
            "ends under the coping ({coping}), not at {high}"
        );
    }
}

/// A gable's inner half, in the room's look, never makes part of the
/// walls' outside faces: at a shed's high corner it ran out to the corner
/// and showed there as a pale strip.
#[test]
fn a_gable_s_inside_never_shows_outside() {
    for shape in ["Gable", "Gambrel", "Saltbox", "Shed"] {
        for (l_shaped, overhang) in [(false, 0.0), (false, 1.5), (true, 0.0)] {
            let built = build(Case {
                shape,
                covering: "Plain",
                pitch: 30.0,
                overhang,
                l_shaped,
                finish: "LapSiding",
            });
            let middles: Vec<Vec2> = outline(l_shaped)
                .into_iter()
                .map(|(x, z)| Vec2::new(x, z))
                .collect();
            let n = middles.len();
            let turn: f32 = (0..n)
                .map(|k| middles[k].perp_dot(middles[(k + 1) % n]))
                .sum::<f32>()
                .signum();
            // Each wall's outer face: a point on it, its way out, and its
            // ends along it.
            let faces: Vec<(Vec2, Vec2, Vec2, Vec2)> = (0..n)
                .map(|k| {
                    let (a, b) = (middles[k], middles[(k + 1) % n]);
                    let out = -(b - a).normalize().perp() * turn;
                    (a + out * 0.5, out, a, b)
                })
                .collect();
            for block in built.roof.iter().filter(|b| b.name == "GableInside") {
                for t in triangles(block) {
                    let area = (t[1] - t[0]).cross(t[2] - t[0]).length() / 2.0;
                    if area < 1e-3 {
                        continue;
                    }
                    for &(on, out, a, b) in &faces {
                        let d = (b - a).normalize();
                        let lying = t.iter().all(|p| {
                            let along = (p.xz() - a).dot(d);
                            (p.xz() - on).dot(out).abs() < 0.02
                                && along > -0.6
                                && along < a.distance(b) + 0.6
                        });
                        assert!(
                            !lying,
                            "{shape} L {l_shaped} overhang {overhang}: GableInside on an \
                             outside face at {:?}",
                            t
                        );
                    }
                }
            }
        }
    }
}

/// Over a sided wall, a shed's walls carry their corner boards on up
/// their filled corners to the cap on its high side.
#[test]
fn a_shed_s_corner_boards_run_up_to_its_cap() {
    let built = build(Case {
        shape: "Shed",
        covering: "StandingSeam",
        pitch: 30.0,
        overhang: 0.0,
        l_shaped: false,
        finish: "LapSiding",
    });
    let (cap_low, _) = reach_of(&built, "HighSideCap")[0];
    let boards = reach_of(&built, "CornerBoard");
    // Two at each high corner; the low ones have no wall over the walls'
    // top to finish.
    assert_eq!(boards.len(), 4, "{boards:?}");
    for (low, high) in boards {
        assert!(low.y < built.base + 0.4, "starts at the walls' top or band");
        assert!(
            high.y < cap_low.y && high.y > cap_low.y - 0.05,
            "ends under the cap's lip ({}), not at {high}",
            cap_low.y
        );
    }
}

#[test]
fn a_hip_cap_is_trimmed_to_the_eaves_at_its_foot() {
    // A saltbox's hips are skewed on the plan, a steep wing out over the
    // long eave at the foot; a hip roof's are square.
    for shape in ["Saltbox", "Hip"] {
        for covering in ["Plain", "AsphaltShingles"] {
            let built = build(Case {
                shape,
                covering,
                pitch: 30.0,
                overhang: 1.5,
                l_shaped: true,
                finish: "",
            });
            let eaves: Vec<&RoofLine> = built
                .lines
                .iter()
                .filter(|l| l.kind == LineKind::Eave)
                .collect();
            let ends = eaves.iter().flat_map(|l| [l.a, l.b]);
            let low = ends.clone().fold(Vec3::MAX, Vec3::min);
            let high = ends.fold(Vec3::MIN, Vec3::max);
            let past = |p: Vec3| {
                (p.x < low.x - 0.02
                    || p.x > high.x + 0.02
                    || p.z < low.z - 0.02
                    || p.z > high.z + 0.02)
                    && p.y < low.y - 0.05
            };
            for name in ["RidgeCap", "Covering"] {
                let hanging = built
                    .roof
                    .iter()
                    .filter(|b| b.name == name)
                    .flat_map(triangles)
                    .flatten()
                    .filter(|&p| past(p))
                    .count();
                assert_eq!(
                    hanging, 0,
                    "{shape} {covering}: {name} hangs out past the eaves"
                );
            }
        }
    }
}
