//! No two faces of a floor plan's walls lie in one plane over each other
//! where they can be seen: there they flicker against each other
//! (z-fighting). Checked on the parts the walls and their openings make
//! (`floor_plan::wall_blocks`, `opening_blocks`) round free ends, corners,
//! T-junctions, walls of other heights and thicknesses, doors and windows.

use axcenity_core::{EnumItem, InstanceId, Value, Vector2, World};
use glam::{Vec2, Vec3};

use crate::building::{Block, Look};
use crate::floor_plan::{self, Layout, Plan};
use crate::floor_plan_tests::{floor_plan, make, opening, square, wall};

fn finish(name: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "PlanWallFinish".to_owned(),
        item: name.to_owned(),
    })
}

/// The faces of a joint's bed of mortar behind a head or sill, a solid
/// drawn as a mesh of its own, if it's one convex solid: its corners,
/// each face's in order (a face's corners are its own, and share its
/// normal), and the way each faces. `None` for any other look.
fn convex_faces(block: &Block) -> Option<Vec<(Vec<Vec3>, Vec3)>> {
    let Look::Swept(swept) = &block.look else {
        return None;
    };
    let body = &swept.body;
    // Only the beds (other mesh trims, a wainscot's cap, aren't checked
    // here), and a box: anything bigger is many solids.
    if !block.name.ends_with("Mortar") || body.positions.len() > 48 {
        return None;
    }
    let world = |p: [f32; 3]| block.center + block.rotation * Vec3::from(p);
    let mut out: Vec<(Vec<Vec3>, Vec3)> = Vec::new();
    for (p, n) in body.positions.iter().zip(&body.normals) {
        let n = block.rotation * Vec3::from(*n);
        match out.last_mut() {
            Some((corners, way)) if way.distance(n) < 1e-5 => corners.push(world(*p)),
            _ => out.push((vec![world(*p)], n)),
        }
    }
    let convex = out.iter().all(|(corners, way)| {
        body.positions
            .iter()
            .all(|q| (world(*q) - corners[0]).dot(*way) <= 1e-4)
    });
    (convex && !out.is_empty()).then_some(out)
}

/// Each flat face of `block` (a block or a wedge, or a bed of mortar;
/// other meshes have none here): its corners in order and the way it
/// faces.
fn faces(block: &Block) -> Vec<(Vec<Vec3>, Vec3)> {
    let Look::Part { wedge, .. } = &block.look else {
        return convex_faces(block).unwrap_or_default();
    };
    let half = block.size / 2.0;
    let p = |x: f32, y: f32, z: f32| block.center + block.rotation * (Vec3::new(x, y, z) * half);
    let turn = |v: Vec3| block.rotation * v;
    let mut out = vec![
        (
            vec![
                p(-1., -1., 1.),
                p(1., -1., 1.),
                p(1., 1., 1.),
                p(-1., 1., 1.),
            ],
            turn(Vec3::Z),
        ),
        (
            vec![
                p(-1., -1., -1.),
                p(1., -1., -1.),
                p(1., -1., 1.),
                p(-1., -1., 1.),
            ],
            turn(-Vec3::Y),
        ),
    ];
    if *wedge {
        // Its slope rises from the bottom front to the top back.
        out.push((
            vec![p(-1., -1., -1.), p(-1., -1., 1.), p(-1., 1., 1.)],
            turn(-Vec3::X),
        ));
        out.push((
            vec![p(1., -1., -1.), p(1., -1., 1.), p(1., 1., 1.)],
            turn(Vec3::X),
        ));
        out.push((
            vec![
                p(-1., -1., -1.),
                p(1., -1., -1.),
                p(1., 1., 1.),
                p(-1., 1., 1.),
            ],
            turn(Vec3::new(0.0, half.z, -half.y).normalize()),
        ));
    } else {
        for (corners, way) in [
            (
                [(-1., 1., -1.), (1., 1., -1.), (1., 1., 1.), (-1., 1., 1.)],
                Vec3::Y,
            ),
            (
                [
                    (-1., -1., -1.),
                    (1., -1., -1.),
                    (1., 1., -1.),
                    (-1., 1., -1.),
                ],
                -Vec3::Z,
            ),
            (
                [
                    (-1., -1., -1.),
                    (-1., -1., 1.),
                    (-1., 1., 1.),
                    (-1., 1., -1.),
                ],
                -Vec3::X,
            ),
            (
                [(1., -1., -1.), (1., -1., 1.), (1., 1., 1.), (1., 1., -1.)],
                Vec3::X,
            ),
        ] {
            out.push((corners.map(|(x, y, z)| p(x, y, z)).to_vec(), turn(way)));
        }
    }
    out
}

fn area(polygon: &[Vec2]) -> f32 {
    let n = polygon.len();
    (0..n)
        .map(|i| polygon[i].perp_dot(polygon[(i + 1) % n]))
        .sum::<f32>()
        / 2.0
}

/// How wide the convex `polygon` is at its narrowest.
fn width(polygon: &[Vec2]) -> f32 {
    let n = polygon.len();
    (0..n)
        .map(|i| {
            let (a, b) = (polygon[i], polygon[(i + 1) % n]);
            let along = (b - a).normalize_or_zero();
            polygon
                .iter()
                .map(|p| along.perp_dot(*p - a).abs())
                .fold(0.0, f32::max)
        })
        .fold(f32::INFINITY, f32::min)
}

/// `subject` cut to inside `clipper` (both convex).
fn clip(subject: &[Vec2], clipper: &[Vec2]) -> Vec<Vec2> {
    let sign = area(clipper).signum();
    let mut out = subject.to_vec();
    for i in 0..clipper.len() {
        let (a, b) = (clipper[i], clipper[(i + 1) % clipper.len()]);
        let side = |p: Vec2| (b - a).perp_dot(p - a) * sign;
        let input = std::mem::take(&mut out);
        for j in 0..input.len() {
            let (s, e) = (input[j], input[(j + 1) % input.len()]);
            let crossing = || s + (e - s) * (side(s) / (side(s) - side(e)));
            match (side(s) >= 0.0, side(e) >= 0.0) {
                (true, true) => out.push(e),
                (true, false) => out.push(crossing()),
                (false, true) => {
                    out.push(crossing());
                    out.push(e);
                }
                (false, false) => {}
            }
        }
    }
    out
}

/// Whether `p` is inside `block` (a block or a wedge, or a bed of
/// mortar).
fn inside(block: &Block, p: Vec3) -> bool {
    let Look::Part { wedge, .. } = &block.look else {
        return convex_faces(block).is_some_and(|faces| {
            faces
                .iter()
                .all(|(corners, way)| (p - corners[0]).dot(*way) < 2e-4)
        });
    };
    // (On its faces too, to a tenth of a millimetre: a point on the
    // edge between two blocks is in both, not in neither for rounding.)
    let half = block.size / 2.0 + 2e-4;
    let l = block.rotation.inverse() * (p - block.center) / half;
    l.abs().max_element() < 1.0 && (!*wedge || l.y <= l.z)
}

/// Each pair of faces of `blocks` lying in one plane, facing the same
/// way, over each other where nothing else covers them (their feet,
/// under the floor, aside): the area of it that shows.
fn flickers(blocks: &[(String, Block)]) -> Vec<String> {
    let all: Vec<(usize, Vec<Vec3>, Vec3)> = blocks
        .iter()
        .enumerate()
        .flat_map(|(i, (_, block))| faces(block).into_iter().map(move |(c, n)| (i, c, n)))
        .filter(|(_, _, n)| n.y > -0.5)
        .collect();
    let mut out = Vec::new();
    for (x, (i, a, way)) in all.iter().enumerate() {
        for (j, b, other) in &all[x + 1..] {
            if i == j || way.dot(*other) < 0.999 || way.dot(b[0] - a[0]).abs() > 1e-4 {
                continue;
            }
            // Both flat in the plane, and their overlap.
            let u = (a[1] - a[0]).normalize();
            let v = way.cross(u);
            let flat = |p: &Vec3| Vec2::new((*p - a[0]).dot(u), (*p - a[0]).dot(v));
            let a2: Vec<Vec2> = a.iter().map(flat).collect();
            let b2: Vec<Vec2> = b.iter().map(flat).collect();
            let both = clip(&a2, &b2);
            // A sliver thinner than half a millimetre (rounding where two
            // pieces meet) is far under a pixel: it can't show.
            if both.len() < 3 || area(&both).abs() < 1e-4 || width(&both) < 1.5e-3 {
                continue;
            }
            // How much of it is in the open, on a grid over it.
            let (low, high) = both
                .iter()
                .fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
            let steps = 40;
            let (mut open, mut total) = (0, 0);
            for gx in 0..steps {
                for gy in 0..steps {
                    let at = Vec2::new(gx as f32 + 0.5, gy as f32 + 0.5) / steps as f32;
                    let q = low + (high - low) * at;
                    let dot = [q, q + Vec2::new(1e-5, 0.0), q + Vec2::new(0.0, 1e-5)];
                    if clip(&dot, &both).is_empty() {
                        continue;
                    }
                    total += 1;
                    // Just out of the face, and a little further (past
                    // rounding where two pieces meet; a thin wedge's tip
                    // can be thinner than that).
                    let p = a[0] + u * q.x + v * q.y;
                    let covered = |out: f32| {
                        blocks
                            .iter()
                            .any(|(_, block)| inside(block, p + *way * out))
                    };
                    if !covered(5e-4) && !covered(2e-3) {
                        open += 1;
                    }
                }
            }
            let shows = area(&both).abs() * open as f32 / total.max(1) as f32;
            if shows > 1e-3 {
                out.push(format!(
                    "{} and {} facing {way:.2} at {:.3}: {shows:.4} shows",
                    blocks[*i].0, blocks[*j].0, a[0]
                ));
            }
        }
    }
    out
}

/// What flickers on the plan `plan`'s walls and openings make.
fn flickering(world: &World, plan: InstanceId) -> Vec<String> {
    let plan = Plan::of(world, plan).unwrap();
    let layout = Layout::of(&plan);
    let mut blocks = Vec::new();
    for i in 0..plan.walls.len() {
        for block in floor_plan::wall_blocks(&plan, &layout, i) {
            blocks.push((format!("wall {i} {}", block.name), block));
        }
    }
    for opening in &plan.openings {
        for block in floor_plan::opening_blocks(&plan, &layout, opening) {
            // A handle's pieces are one metal, so they don't show it.
            if block.name != "Handle" {
                blocks.push((format!("opening {}", block.name), block));
            }
        }
    }
    flickers(&blocks)
}

/// A square house (`square`) with brick outside and drywall inside, set
/// up further by `setup`, made: what flickers on it.
fn house(setup: impl Fn(&mut World, InstanceId, &[InstanceId])) -> Vec<String> {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    world
        .set_property(plan, "OutsideFinish", finish("Brick"))
        .unwrap();
    world
        .set_property(plan, "InsideFinish", finish("Drywall"))
        .unwrap();
    setup(&mut world, plan, &walls);
    make(&mut world);
    flickering(&world, plan)
}

/// How a case sets up its house (`house`).
type Setup = Box<dyn Fn(&mut World, InstanceId, &[InstanceId])>;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

#[test]
fn a_house_s_wall_faces_never_lie_over_each_other() {
    let cases: Vec<(&str, Setup)> = vec![
        ("plain", Box::new(|_, _, _| {})),
        (
            "free ends in and out, a T-junction, a door and a window",
            Box::new(|world, plan, walls| {
                wall(world, plan, (20.0, 10.0), (26.0, 10.0));
                wall(world, plan, (0.0, 10.0), (6.0, 10.0));
                wall(world, plan, (10.0, 0.0), (10.0, 20.0));
                let door = opening(world, plan, walls[0], "Door");
                set(world, door, "Offset", Value::Number(5.0));
                let window = opening(world, plan, walls[2], "Window");
                set(world, window, "Offset", Value::Number(5.0));
            }),
        ),
        (
            "a lower wall at a corner, the other running on over it",
            Box::new(|world, _, walls| set(world, walls[1], "Height", Value::Number(6.0))),
        ),
        (
            "a lower wall at a corner, running on over the other",
            Box::new(|world, _, walls| set(world, walls[0], "Height", Value::Number(6.0))),
        ),
        (
            "lap siding on a lower wall",
            Box::new(|world, _, walls| {
                set(world, walls[1], "OutsideFinish", finish("LapSiding"));
                set(world, walls[1], "Height", Value::Number(7.0));
            }),
        ),
        (
            "a plain wall beside brick",
            Box::new(|world, _, walls| set(world, walls[1], "OutsideFinish", finish("Plain"))),
        ),
        (
            "a plain wall inside",
            Box::new(|world, _, walls| set(world, walls[1], "InsideFinish", finish("Plain"))),
        ),
        (
            "a thinner wall running on straight, with a plinth",
            Box::new(|world, plan, walls| {
                set(
                    world,
                    walls[0],
                    "End",
                    Value::Vector2(Vector2::new(10.0, 0.0)),
                );
                let thinner = wall(world, plan, (10.0, 0.0), (20.0, 0.0));
                set(world, thinner, "Thickness", Value::Number(0.5));
                set(world, plan, "PlinthHeight", Value::Number(2.0));
            }),
        ),
        (
            "a thicker wall and a thinner one",
            Box::new(|world, _, walls| {
                set(world, walls[0], "Thickness", Value::Number(1.6));
                set(world, walls[1], "Thickness", Value::Number(0.5));
            }),
        ),
        (
            "a lower wall running on straight",
            Box::new(|world, plan, walls| {
                set(
                    world,
                    walls[0],
                    "End",
                    Value::Vector2(Vector2::new(10.0, 0.0)),
                );
                let lower = wall(world, plan, (10.0, 0.0), (20.0, 0.0));
                set(world, lower, "Height", Value::Number(6.0));
            }),
        ),
        (
            "an L-shaped house with a lower wing wall",
            Box::new(|world, plan, _| {
                wall(world, plan, (20.0, 10.0), (30.0, 10.0));
                let lower = wall(world, plan, (30.0, 10.0), (30.0, 20.0));
                wall(world, plan, (30.0, 20.0), (20.0, 20.0));
                set(world, lower, "Height", Value::Number(6.0));
            }),
        ),
        (
            "the plan's own cladding and plinth",
            Box::new(|world, plan, _| {
                set(world, plan, "OutsideFinish", finish("Default"));
                set(world, plan, "Cladding", Value::Bool(true));
                set(world, plan, "PlinthHeight", Value::Number(2.0));
            }),
        ),
    ];
    for (case, setup) in cases {
        let found = house(setup);
        assert!(found.is_empty(), "{case}:\n{}", found.join("\n"));
    }
}

#[test]
fn a_thinner_wall_running_on_straight_gets_its_own_cladding() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    set(
        &mut world,
        walls[0],
        "End",
        Value::Vector2(Vector2::new(10.0, 0.0)),
    );
    let thinner = wall(&mut world, plan, (10.0, 0.0), (20.0, 0.0));
    set(&mut world, thinner, "Thickness", Value::Number(0.5));
    set(&mut world, plan, "OutsideFinish", finish("Brick"));
    make(&mut world);
    let plan = Plan::of(&world, plan).unwrap();
    let layout = Layout::of(&plan);
    let skins: Vec<Block> = floor_plan::wall_blocks(&plan, &layout, 4)
        .into_iter()
        .filter(|block| block.name == "Cladding" && block.size.x > 1.0)
        .collect();
    // 0.01 proud of its own outer face (z -0.25), from the step at x 10
    // (its inside corner, against the thicker wall's end) to the corner
    // at 20.5.
    assert_eq!(skins.len(), 1, "{skins:?}");
    let skin = &skins[0];
    assert!(
        (skin.center.z - skin.size.z / 2.0 + 0.26).abs() < 1e-3,
        "{skin:?}"
    );
    let (from, to) = (
        skin.center.x - skin.size.x / 2.0,
        skin.center.x + skin.size.x / 2.0,
    );
    assert!(
        (from - 10.01).abs() < 1e-3 && (to - 20.5).abs() < 1e-3,
        "{from} {to}"
    );
}

#[test]
fn a_thicker_wall_s_inside_finish_lies_on_its_own_inner_face() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    set(&mut world, walls[0], "Thickness", Value::Number(1.6));
    set(&mut world, plan, "InsideFinish", finish("Drywall"));
    make(&mut world);
    let plan = Plan::of(&world, plan).unwrap();
    let layout = Layout::of(&plan);
    let skins: Vec<Block> = floor_plan::wall_blocks(&plan, &layout, 0)
        .into_iter()
        .filter(|block| block.name == "Finish" && block.size.x > 1.0)
        .collect();
    // 0.01 proud of its inner face (z 0.8), not of where a wall of the
    // plan's thickness would have it.
    assert!(!skins.is_empty(), "no finish");
    for skin in &skins {
        assert!(
            (skin.center.z + skin.size.z / 2.0 - 0.81).abs() < 1e-3,
            "{skin:?}"
        );
    }
}

/// Where the walls' own faces show on the plan `plan` makes, up their
/// sides between 0.02 over the floor and 0.02 under their tops: each
/// wall face's bare area, where it's more than `at_least`.
fn bare(world: &World, plan: InstanceId, at_least: f32) -> Vec<String> {
    let plan = Plan::of(world, plan).unwrap();
    let layout = Layout::of(&plan);
    let mut blocks = Vec::new();
    for i in 0..plan.walls.len() {
        for block in floor_plan::wall_blocks(&plan, &layout, i) {
            blocks.push((i, block));
        }
    }
    for opening in &plan.openings {
        for block in floor_plan::opening_blocks(&plan, &layout, opening) {
            blocks.push((usize::MAX, block));
        }
    }
    let mut out = Vec::new();
    for (i, block) in blocks.iter().filter(|(_, b)| b.name == "Wall") {
        let top = block.center.y + block.size.y / 2.0;
        for (corners, way) in faces(block) {
            if way.y.abs() > 0.5 {
                continue;
            }
            // Over the face from its first corner along its two edges
            // from there (a rectangle, or the half of one a triangle is).
            let (c, u, v) = (
                corners[0],
                corners[1] - corners[0],
                corners[corners.len() - 1] - corners[0],
            );
            let triangle = corners.len() == 3;
            let size = u.cross(v).length() * if triangle { 0.5 } else { 1.0 };
            let steps = 60;
            let (mut open, mut total) = (0, 0);
            for gx in 0..steps {
                for gy in 0..steps {
                    // Off the round numbers walls end at, so no sample
                    // lies on an edge between two blocks.
                    let at = (Vec2::new(gx as f32, gy as f32) + 0.5371) / steps as f32;
                    if triangle && at.x + at.y > 1.0 {
                        continue;
                    }
                    total += 1;
                    let p = c + u * at.x + v * at.y;
                    if p.y < 0.02 || p.y > top - 0.02 {
                        continue;
                    }
                    // (Just out of the face and a little further, as
                    // `flickers` looks.)
                    let covered =
                        |out: f32| blocks.iter().any(|(_, other)| inside(other, p + way * out));
                    if !covered(5e-4) && !covered(2e-3) {
                        open += 1;
                    }
                }
            }
            let shows = size * open as f32 / total.max(1) as f32;
            if shows > at_least {
                out.push(format!(
                    "wall {i} facing {way:.2} at {c:.2}: {shows:.3} bare"
                ));
            }
        }
    }
    out
}

#[test]
fn a_wall_s_end_over_a_lower_or_thinner_wall_carries_its_finish() {
    // Brick outside and drywall inside cover every side of every wall
    // (no ceilings, no openings): nothing of the walls' own shows.
    let cases: Vec<(&str, Setup)> = vec![
        ("plain", Box::new(|_, _, _| {})),
        (
            "a lower wall at a corner, the other running on over it",
            Box::new(|world, _, walls| set(world, walls[1], "Height", Value::Number(6.0))),
        ),
        (
            "a lower wall at a corner, running on over the other",
            Box::new(|world, _, walls| set(world, walls[0], "Height", Value::Number(6.0))),
        ),
        (
            "a thinner wall running on straight",
            Box::new(|world, plan, walls| {
                set(
                    world,
                    walls[0],
                    "End",
                    Value::Vector2(Vector2::new(10.0, 0.0)),
                );
                let thinner = wall(world, plan, (10.0, 0.0), (20.0, 0.0));
                set(world, thinner, "Thickness", Value::Number(0.5));
            }),
        ),
        (
            "a lower wall running on straight",
            Box::new(|world, plan, walls| {
                set(
                    world,
                    walls[0],
                    "End",
                    Value::Vector2(Vector2::new(10.0, 0.0)),
                );
                let lower = wall(world, plan, (10.0, 0.0), (20.0, 0.0));
                set(world, lower, "Height", Value::Number(6.0));
            }),
        ),
        (
            "a thinner, lower wall running on straight",
            Box::new(|world, plan, walls| {
                set(
                    world,
                    walls[0],
                    "End",
                    Value::Vector2(Vector2::new(10.0, 0.0)),
                );
                let lower = wall(world, plan, (10.0, 0.0), (20.0, 0.0));
                set(world, lower, "Height", Value::Number(6.0));
                set(world, lower, "Thickness", Value::Number(0.5));
            }),
        ),
    ];
    for (case, setup) in cases {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        let walls = square(&mut world, plan);
        set(&mut world, plan, "OutsideFinish", finish("Brick"));
        set(&mut world, plan, "InsideFinish", finish("Drywall"));
        setup(&mut world, plan, &walls);
        make(&mut world);
        let found = bare(&world, plan, 0.01);
        assert!(found.is_empty(), "{case}:\n{}", found.join("\n"));
    }
}

/// A small random number source for the random layouts, the same on
/// every run (xorshift).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A whole number from `low` to `high`, both included.
    fn between(&mut self, low: i32, high: i32) -> i32 {
        low + (self.next() % (high - low + 1) as u64) as i32
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.next() as usize % from.len()]
    }
}

/// A random house on `plan`: a rectangle, maybe with a corner cut out
/// (an L), its sides maybe split where a wall of another thickness or
/// height runs on, and inside walls meeting the outside ones and each
/// other at T-junctions; every wall of a random thickness and height.
/// What it made, for a failure's message.
fn random_house(world: &mut World, plan: InstanceId, dice: &mut Dice) -> String {
    let (w, d) = (dice.between(14, 26) as f32, dice.between(12, 22) as f32);
    // An L: the corner at (w, d) cut back to (cx, cy).
    let notch = (dice.between(0, 2) == 0)
        .then(|| (w - dice.between(5, 8) as f32, d - dice.between(5, 8) as f32));
    // Maybe the corner at (w, 0) cut off at an angle.
    let mut corners = vec![Vec2::new(0.0, 0.0)];
    let cut_off = dice.between(0, 2) == 0;
    if cut_off {
        let (along, up) = (dice.between(2, 5) as f32, dice.between(2, 5) as f32);
        corners.extend([Vec2::new(w - along, 0.0), Vec2::new(w, up)]);
    } else {
        corners.push(Vec2::new(w, 0.0));
    }
    // (Clear of the cut-off, so no wall is shorter than it's thick.)
    let notch = notch.filter(|&(_, cy)| !cut_off || cy >= 8.0);
    match notch {
        Some((cx, cy)) => corners.extend([Vec2::new(w, cy), Vec2::new(cx, cy), Vec2::new(cx, d)]),
        None => corners.push(Vec2::new(w, d)),
    }
    corners.push(Vec2::new(0.0, d));
    // (A notch as deep as the cut-off is high leaves a corner twice.)
    corners.dedup();
    // Maybe the whole plan leant over (its corners at other angles, from
    // 15 to 165 degrees), and later turned (not near 45 degrees, where
    // neither wall at a square corner runs more along X than the other).
    let lean: f32 = dice.pick(&[0.0, 0.0, 0.0, 0.27, -0.58, 1.0, -1.0, 1.73, 3.73, -3.73]);
    let mut lines = Vec::new();
    for k in 0..corners.len() {
        let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
        // Maybe two walls along this side, meeting on it.
        let length = a.distance(b) as i32;
        // (Not leant over as far as 15 degrees, where a corner's mitre
        // reaches further along than a short wall beside it is long.)
        if length >= 8 && lean.abs() < 2.0 && dice.between(0, 2) == 0 {
            let cut = a + (b - a).normalize() * dice.between(3, length - 3) as f32;
            lines.push((a, cut));
            lines.push((cut, b));
        } else {
            lines.push((a, b));
        }
    }
    // Inside walls: one across the house's width (clear of the notch),
    // and maybe one from a side to it.
    let reach = notch.map_or(w, |(cx, _)| cx);
    // Sometimes right on a joint of two walls along a side (a T-junction
    // whose two walls running on through it differ in thickness).
    let cuts: Vec<Vec2> = lines.iter().map(|&(a, _)| a).collect();
    // (Not leant that far with a corner cut off at an angle too, which
    // would make its corners sharper still.)
    let lean = if cut_off && lean.abs() > 1.0 {
        0.0
    } else {
        lean
    };
    // (A notch leant over to 15 degrees points a corner that sharp into
    // the house, its walls overlapping each other: not covered yet.)
    let lean = if notch.is_some() && lean.abs() > 2.0 {
        1.73 * lean.signum()
    } else {
        lean
    };
    // Clear of the joints along the sides by the width of a stem's foot
    // on them, leant over (a stem across a joint stands over a step).
    let clear = 3.0 * (1.0 + lean * lean).sqrt();
    let clear_of = |at: Vec2| {
        cuts.iter()
            .all(|c| c.distance(at) < 1e-3 || c.distance(at) >= clear)
    };
    // (None when leant over as far as 15 degrees, where the rooms
    // between walls along the lean are too narrow for one.)
    let low_x = (reach >= 9.0 && lean.abs() < 2.0).then_some((4.0, reach - 4.0));
    if let Some((from, to)) = low_x.filter(|_| dice.between(0, 3) > 0) {
        let on_joint = cuts
            .iter()
            .find(|c| c.y == 0.0 && c.x >= from && c.x <= to)
            .filter(|_| dice.between(0, 1) == 0);
        let across = on_joint.map_or_else(|| dice.between(from as i32, to as i32) as f32, |c| c.x);
        if clear_of(Vec2::new(across, 0.0)) && clear_of(Vec2::new(across, d)) {
            lines.push((Vec2::new(across, 0.0), Vec2::new(across, d)));
            let y = dice.between(3, d as i32 - 3) as f32;
            if dice.between(0, 1) == 0 && clear_of(Vec2::new(0.0, y)) {
                lines.push((Vec2::new(0.0, y), Vec2::new(across, y)));
            }
        }
    }
    let turn = dice.pick(&[0.0, 0.0, 0.3, -0.5]);
    let placed = |p: Vec2| Vec2::from_angle(turn).rotate(Vec2::new(p.x + p.y * lean, p.y));
    let lines: Vec<(Vec2, Vec2)> = lines
        .into_iter()
        .map(|(a, b)| (placed(a), placed(b)))
        .collect();
    let mut made = vec![format!("leant {lean} turned {turn}")];
    // Where other walls meet each one between its ends (a T-junction):
    // no opening goes over those.
    let meets: Vec<Vec<f32>> = lines
        .iter()
        .map(|&(a, b)| {
            let d = (b - a).normalize();
            lines
                .iter()
                .flat_map(|&(p, q)| [p, q])
                .filter(|&p| (p - a).perp_dot(d).abs() < 1e-3)
                .map(|p| (p - a).dot(d))
                .filter(|&s| s > 0.01 && s < a.distance(b) - 0.01)
                .collect()
        })
        .collect();
    let sizes: Vec<(f64, f64)> = lines
        .iter()
        .map(|_| {
            let thickness = dice.pick(&[0.5, 1.0, 1.0, 1.5]);
            (thickness, dice.pick(&[6.0, 8.0, 10.0, 10.0]))
        })
        .collect();
    let mut ids = Vec::new();
    for ((a, b), (thickness, height)) in lines.into_iter().zip(sizes) {
        let id = wall(world, plan, (a.x, a.y), (b.x, b.y));
        ids.push((id, a.distance(b)));
        set(world, id, "Thickness", Value::Number(thickness));
        set(world, id, "Height", Value::Number(height));
        made.push(format!(
            "({}, {}) to ({}, {}) {thickness} thick {height} high",
            a.x, a.y, b.x, b.y
        ));
    }
    // A door or a window in a few of the longer ones, clear of their
    // ends.
    for (k, &(id, length)) in ids.iter().enumerate() {
        let kind = dice.pick(&["", "", "", "Door", "Window"]);
        // Its first clear stretch between its ends and the walls meeting
        // it, the opening in its middle, clear of their joints (further on
        // leant over, where a joint reaches further along the wall).
        let mut stops = meets[k].clone();
        stops.extend([0.0, length]);
        stops.sort_by(f32::total_cmp);
        let clear = stops.windows(2).find(|w| w[1] - w[0] >= 4.0 + 2.0 * clear);
        if let (false, Some(w)) = (kind.is_empty(), clear) {
            let at = opening(world, plan, id, kind);
            set(
                world,
                at,
                "Offset",
                Value::Number(f64::from(w[0] + w[1]) / 2.0 - 2.0),
            );
            made.push(format!("a {kind} in wall {k}"));
        }
    }
    made.join("; ")
}

#[test]
fn random_houses_never_flicker_or_show_bare_wall() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let mut failures = Vec::new();
    for round in 0..120 {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        let made = random_house(&mut world, plan, &mut dice);
        set(&mut world, plan, "OutsideFinish", finish("Brick"));
        set(&mut world, plan, "InsideFinish", finish("Drywall"));
        make(&mut world);
        let found: Vec<String> = flickering(&world, plan)
            .into_iter()
            // A skin stops 0.005 short of each hole's sides, which its
            // frame covers only where it stands: allow for that.
            .chain(bare(&world, plan, 0.05))
            .collect();
        if !found.is_empty() {
            failures.push(format!("house {round}: {made}\n  {}", found.join("\n  ")));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn random_houses_with_mixed_finishes_never_flicker() {
    // Each wall its own outside and inside finish, some plain, some with
    // the plan's cladding and plinth under them.
    let mut dice = Dice(0x2545_f491_4f6c_dd1d);
    let mut failures = Vec::new();
    for round in 0..80 {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        let mut made = random_house(&mut world, plan, &mut dice);
        if dice.between(0, 1) == 0 {
            set(&mut world, plan, "Cladding", Value::Bool(true));
            made.push_str("; cladding");
        }
        if dice.between(0, 1) == 0 {
            set(&mut world, plan, "PlinthHeight", Value::Number(2.0));
            made.push_str("; plinth");
        }
        let walls: Vec<InstanceId> = world.get(plan).unwrap().children().to_vec();
        for id in walls {
            if world.get(id).unwrap().class() != axcenity_core::ClassName::PlanWall {
                continue;
            }
            let outside = dice.pick(&["Default", "Plain", "Brick", "LapSiding", "Stucco"]);
            let inside = dice.pick(&["Default", "Plain", "Drywall", "Wainscoting", "SubwayTile"]);
            set(&mut world, id, "OutsideFinish", finish(outside));
            set(&mut world, id, "InsideFinish", finish(inside));
            made.push_str(&format!("; {outside}/{inside}"));
        }
        make(&mut world);
        let found = flickering(&world, plan);
        if !found.is_empty() {
            failures.push(format!("house {round}: {made}\n  {}", found.join("\n  ")));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_head_and_sill_on_brick_or_stone_never_flickers_or_leaves_bare_wall() {
    let item = |name: &str, item: &str| {
        Value::EnumItem(EnumItem {
            enum_name: name.to_owned(),
            item: item.to_owned(),
        })
    };
    let mut failures = Vec::new();
    for outside in ["Brick", "Fieldstone", "Stucco"] {
        for (head, sill) in [
            ("Soldier", "Brick"),
            ("FlatArch", "Stone"),
            ("Lintel", "Stone"),
            ("Keystone", "Brick"),
            ("Crown", "Ledge"),
            ("Pediment", "Stone"),
        ] {
            let mut world = World::new();
            let plan = floor_plan(&mut world);
            let walls = square(&mut world, plan);
            for (k, kind) in [(0, "Door"), (1, "Window"), (2, "Window")] {
                let id = opening(&mut world, plan, walls[k], kind);
                set(&mut world, id, "Offset", Value::Number(8.0));
                set(&mut world, id, "HeadStyle", item("PlanOpeningHead", head));
                set(&mut world, id, "SillStyle", item("PlanOpeningSill", sill));
            }
            set(&mut world, plan, "OutsideFinish", finish(outside));
            set(&mut world, plan, "InsideFinish", finish("Drywall"));
            make(&mut world);
            let found: Vec<String> = flickering(&world, plan)
                .into_iter()
                .chain(bare(&world, plan, 0.05))
                .collect();
            if !found.is_empty() {
                failures.push(format!(
                    "{head} and {sill} on {outside}:\n  {}",
                    found.join("\n  ")
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn cut_stone_ledgestone_block_painted_and_limewashed_brick_and_adobe_never_flicker() {
    // The gap list's masonry finishes, each over a few random houses,
    // with and without the plan's cladding under it.
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let mut failures = Vec::new();
    for name in [
        "Ashlar",
        "Ledgestone",
        "ConcreteBlock",
        "PaintedBrick",
        "LimewashedBrick",
        "Adobe",
    ] {
        for round in 0..6 {
            let mut world = World::new();
            let plan = floor_plan(&mut world);
            let made = random_house(&mut world, plan, &mut dice);
            set(&mut world, plan, "OutsideFinish", finish(name));
            if round % 2 == 1 {
                set(&mut world, plan, "Cladding", Value::Bool(true));
            }
            make(&mut world);
            let found = flickering(&world, plan);
            if !found.is_empty() {
                failures.push(format!("{name} {round}: {made}\n  {}", found.join("\n  ")));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn half_timber_shiplap_boards_fish_scales_and_logs_never_flicker() {
    // The gap list's wooden finishes, each over a few random houses, with
    // and without the plan's cladding under it.
    let mut dice = Dice(0x51_7cc1_b727_220a);
    let mut failures = Vec::new();
    for name in [
        "HalfTimber",
        "Shiplap",
        "TongueAndGroove",
        "FishScaleShingles",
        "Logs",
    ] {
        for round in 0..6 {
            let mut world = World::new();
            let plan = floor_plan(&mut world);
            let made = random_house(&mut world, plan, &mut dice);
            set(&mut world, plan, "OutsideFinish", finish(name));
            if round % 2 == 1 {
                set(&mut world, plan, "Cladding", Value::Bool(true));
            }
            make(&mut world);
            let found = flickering(&world, plan);
            if !found.is_empty() {
                failures.push(format!("{name} {round}: {made}\n  {}", found.join("\n  ")));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn corners_at_any_angle_never_flicker_or_show_bare_wall() {
    // A parallelogram of walls: two corners as sharp as the angle, two as
    // wide, with walls as thick and high as each other or not.
    let mut failures = Vec::new();
    for degrees in [
        15.0f32, 20.0, 30.0, 45.0, 60.0, 75.0, 89.0, 105.0, 120.0, 135.0, 150.0, 160.0,
    ] {
        for (t0, t1) in [(1.0, 1.0), (0.5, 1.5), (1.5, 0.5)] {
            for (h0, h1) in [(10.0, 10.0), (10.0, 6.0), (6.0, 10.0)] {
                let mut world = World::new();
                let plan = floor_plan(&mut world);
                let side = Vec2::from_angle(degrees.to_radians()) * 16.0;
                let corners = [
                    Vec2::ZERO,
                    Vec2::new(24.0, 0.0),
                    Vec2::new(24.0, 0.0) + side,
                    side,
                ];
                for k in 0..4 {
                    let (a, b) = (corners[k], corners[(k + 1) % 4]);
                    let id = wall(&mut world, plan, (a.x, a.y), (b.x, b.y));
                    let (t, h) = if k % 2 == 0 { (t0, h0) } else { (t1, h1) };
                    set(&mut world, id, "Thickness", Value::Number(t));
                    set(&mut world, id, "Height", Value::Number(h));
                }
                set(&mut world, plan, "OutsideFinish", finish("Brick"));
                set(&mut world, plan, "InsideFinish", finish("Drywall"));
                make(&mut world);
                let found: Vec<String> = flickering(&world, plan)
                    .into_iter()
                    .chain(bare(&world, plan, 0.01))
                    .collect();
                if !found.is_empty() {
                    failures.push(format!(
                        "{degrees} degrees, {t0} and {t1} thick, {h0} and {h1} high:\n  {}",
                        found.join("\n  ")
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_level_above_s_cladding_meets_the_level_below_s_with_no_seam() {
    // Two square levels, the upper on the lower's walls, both clad: along
    // the floor line the upper's brick comes down to where the lower's
    // stops (just under its walls' top), so no lit ledge or gap shows
    // between them, and the two don't overlap.
    let mut world = World::new();
    let lower = floor_plan(&mut world);
    square(&mut world, lower);
    let upper = floor_plan(&mut world);
    world.set_parent(upper, Some(lower)).unwrap();
    set(
        &mut world,
        upper,
        "Position",
        Value::Vector3(axcenity_core::Vector3::new(0.0, 11.0, 0.0)),
    );
    square(&mut world, upper);
    for plan in [lower, upper] {
        set(&mut world, plan, "Cladding", Value::Bool(true));
    }
    make(&mut world);
    let blocks_of = |id: InstanceId, lift: f32| {
        let plan = Plan::of(&world, id).unwrap();
        let layout = Layout::of(&plan);
        (0..plan.walls.len())
            .flat_map(|i| floor_plan::wall_blocks(&plan, &layout, i))
            .map(|mut block| {
                block.center.y += lift;
                block
            })
            .collect::<Vec<_>>()
    };
    let (below, above) = (blocks_of(lower, 0.0), blocks_of(upper, 11.0));
    let heights = |blocks: &[Block]| {
        blocks
            .iter()
            .filter(|b| b.name == "Cladding")
            .flat_map(|b| faces(b).into_iter().flat_map(|(c, _)| c))
            .map(|p| p.y)
            .fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)))
    };
    let ((_, top), (foot, _)) = (heights(&below), heights(&above));
    assert!(
        (foot - top).abs() < 1e-4,
        "below up to {top}, above from {foot}"
    );
    let all: Vec<(String, Block)> = below
        .into_iter()
        .map(|b| (format!("below {}", b.name), b))
        .chain(above.into_iter().map(|b| (format!("above {}", b.name), b)))
        .collect();
    let found = flickers(&all);
    assert!(found.is_empty(), "{}", found.join("\n"));
}
