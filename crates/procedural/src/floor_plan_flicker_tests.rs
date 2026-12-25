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

/// Each flat face of `block` (a block or a wedge; a mesh has none here):
/// its corners in order and the way it faces.
fn faces(block: &Block) -> Vec<(Vec<Vec3>, Vec3)> {
    let Look::Part { wedge, .. } = &block.look else {
        return Vec::new();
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

/// Whether `p` is inside `block` (a block or a wedge).
fn inside(block: &Block, p: Vec3) -> bool {
    let Look::Part { wedge, .. } = &block.look else {
        return false;
    };
    let l = block.rotation.inverse() * (p - block.center) / (block.size / 2.0);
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
            if both.len() < 3 || area(&both).abs() < 1e-4 {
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
                    let p = a[0] + u * q.x + v * q.y + *way * 2e-3;
                    if !blocks.iter().any(|(_, block)| inside(block, p)) {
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
    let mut out = Vec::new();
    for (i, block) in blocks.iter().filter(|(_, b)| b.name == "Wall") {
        let top = block.center.y + block.size.y / 2.0;
        for (corners, way) in faces(block) {
            if way.y.abs() > 0.5 {
                continue;
            }
            let (low, high) = corners
                .iter()
                .fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
            let steps = 60;
            let mut open = 0;
            for gx in 0..steps {
                for gy in 0..steps {
                    let at = (Vec2::new(gx as f32, gy as f32) + 0.5) / steps as f32;
                    let across = Vec3::new(high.x - low.x, 0.0, high.z - low.z);
                    let p = low + across * at.x + Vec3::Y * (high.y - low.y) * at.y;
                    if p.y < 0.02 || p.y > top - 0.02 {
                        continue;
                    }
                    let p = p + way * 2e-3;
                    if !blocks.iter().any(|(_, other)| inside(other, p)) {
                        open += 1;
                    }
                }
            }
            let size = Vec3::new(high.x - low.x, 0.0, high.z - low.z).length() * (high.y - low.y);
            let shows = size * open as f32 / (steps * steps) as f32;
            if shows > at_least {
                out.push(format!(
                    "wall {i} facing {way:.2} at {low:.2}..{high:.2}: {shows:.3} bare"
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
