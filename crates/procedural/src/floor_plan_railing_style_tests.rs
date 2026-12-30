//! Railing styles (`floor_plan/railings/styles.rs`): each builds its own
//! parts, at real sizes, and `railing_along` (the ramps' and stairs'
//! shared railing) puts posts where a real railing has them.

use axcenity_core::{ClassName, Material, Value, Vector2, World};
use glam::Vec3;

use crate::building::{Block, Look};
use crate::floor_plan::{RailingLook, RailingStyle, railing_along, railing_blocks};
use crate::floor_plan_stair_tests::{floating_feet, railing_style};
use crate::floor_plan_tests::floor_plan;

const MM: f32 = 1.0 / 350.0;

/// A PlanRailing of `style` from (0, 0) to (`long`, 0), with its
/// `Spacing` if given, as blocks.
fn railing(style: RailingStyle, long: f32, spacing: Option<f32>) -> Vec<Block> {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let id = world.create(ClassName::PlanRailing).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    let mut properties = vec![
        ("End", Value::Vector2(Vector2::new(long, 0.0))),
        ("Style", railing_style(style)),
    ];
    if let Some(spacing) = spacing {
        properties.push(("Spacing", Value::Number(spacing.into())));
    }
    for (name, value) in properties {
        world.set_property(id, name, value).unwrap();
    }
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    railing_blocks(&read, &read.railings[0])
}

fn named<'a>(blocks: &'a [Block], name: &str) -> Vec<&'a Block> {
    blocks.iter().filter(|b| b.name == name).collect()
}

/// The material a block is drawn in.
fn material(block: &Block) -> Material {
    match &block.look {
        Look::Part { material, .. } => *material,
        Look::Swept(swept) => swept.material,
        Look::Model(_) => panic!("{block:?}"),
    }
}

#[test]
fn every_railing_style_builds_its_own_parts() {
    for style in RailingStyle::ALL {
        let blocks = railing(style, 10.0, None);
        let count = |name: &str| named(&blocks, name).len();
        assert_eq!(count("Handrail"), 1, "{style:?}");
        // Posts at its ends (both its own: nothing else meets it), and
        // between, no more than the style's bay apart: 8 ft for wood and
        // pipe, 6 ft for metal, 5 ft for glass, 4 ft for cable.
        let posts = match style {
            RailingStyle::Cable | RailingStyle::Glass => 4,
            _ => 3,
        };
        assert_eq!(count("Post"), posts, "{style:?}");
        let (balusters, bottom) = match style {
            RailingStyle::Cable => (false, false),
            RailingStyle::Glass | RailingStyle::Pipe => (false, true),
            _ => (true, true),
        };
        assert_eq!(count("Baluster") > 0, balusters, "{style:?}");
        assert_eq!(count("BottomRail"), bottom as usize, "{style:?}");
        // Wood styles keep the railing's own Wood; metal ones are metal.
        let frame = material(named(&blocks, "Post")[0]);
        let wood = matches!(
            style,
            RailingStyle::Porch | RailingStyle::Turned | RailingStyle::Modern
        );
        assert_eq!(frame == Material::Wood, wood, "{style:?}");
        assert_eq!(count("RailSupport"), 0, "{style:?}: bays of 5");
        match style {
            RailingStyle::Modern => {
                // Slim black pickets under a wood cap.
                let picket = named(&blocks, "Baluster")[0];
                assert_eq!(material(picket), Material::Metal);
                assert!((picket.size.x - 19.0 * MM).abs() < 1e-4);
            }
            RailingStyle::Turned => {
                // One turned model for all its balusters (they're all as
                // tall), wider than a porch's at its square ends.
                let balusters = named(&blocks, "Baluster");
                let Look::Swept(first) = &balusters[0].look else {
                    panic!("turned balusters are solids");
                };
                for b in &balusters {
                    let Look::Swept(swept) = &b.look else {
                        panic!()
                    };
                    assert!(std::sync::Arc::ptr_eq(first, swept));
                }
                assert!((balusters[0].size.x - 57.0 * MM).abs() < 1e-3);
                // Its posts are turned round between square blocks, with a
                // ball on top about as wide as the post (140 mm).
                let post = named(&blocks, "Post")[0];
                let Look::Swept(swept) = &post.look else {
                    panic!("a turned post is a solid")
                };
                let half = post.size.y / 2.0;
                let widest = |from: f32, to: f32| {
                    swept
                        .body
                        .positions
                        .iter()
                        .filter(|p| p[1] + half >= from && p[1] + half <= to)
                        .map(|p| p[0].hypot(p[2]))
                        .fold(0.0f32, f32::max)
                };
                let ball = widest(post.size.y - 0.4, post.size.y);
                assert!((ball - 70.0 * MM).abs() < 3.0 * MM, "{}", ball / MM);
                // Round in the middle: no square corner out there.
                let middle = widest(1.2, 1.6);
                assert!(middle < 70.0 * MM, "{}", middle / MM);
            }
            RailingStyle::Cable => {
                // Stainless cables evenly from under the rail to the
                // floor, no more than 76 mm apart (3 in); each a run
                // through the posts.
                let cables = named(&blocks, "Cable");
                let mut heights: Vec<f32> = cables.iter().map(|c| c.center.y).collect();
                heights.sort_by(f32::total_cmp);
                assert!(cables.len() >= 10, "{}", cables.len());
                assert!(heights[0] <= 76.0 * MM + 1e-3, "{}", heights[0] / MM);
                for w in heights.windows(2) {
                    let gap = w[1] - w[0];
                    assert!((gap - heights[0]).abs() < 1e-3 && gap <= 76.0 * MM + 1e-4);
                }
                for c in &cables {
                    assert!((c.size.x - 10.0).abs() < 0.05, "{:?}", c.size);
                }
            }
            RailingStyle::Glass => {
                // A see-through pane in each bay, clear of the posts.
                let panes = named(&blocks, "Glass");
                assert_eq!(panes.len(), 3);
                for pane in panes {
                    let Look::Swept(swept) = &pane.look else {
                        panic!()
                    };
                    assert_eq!(swept.material, Material::Glass);
                    assert!(swept.transparency > 0.3 && swept.transparency < 0.8);
                    assert!(pane.size.z < 0.04, "{:?}", pane.size);
                    assert!(pane.size.y > 2.0, "{:?}", pane.size);
                }
            }
            RailingStyle::Pipe => {
                // A mid rail halfway up, and a toe board at the floor.
                let mid = named(&blocks, "MidRail");
                assert_eq!(mid.len(), 1);
                assert!((mid[0].center.y - 1.5).abs() < 0.1, "{}", mid[0].center);
                let toe = named(&blocks, "BottomRail")[0];
                assert!((toe.size.y - 89.0 * MM).abs() < 1e-3, "{:?}", toe.size);
            }
            _ => {}
        }
    }
}

#[test]
fn picket_gaps_stay_under_100_mm_even_at_a_wider_spacing() {
    for style in [RailingStyle::Modern, RailingStyle::Metal] {
        for spacing in [None, Some(0.5)] {
            let blocks = railing(style, 5.0, spacing);
            let mut xs: Vec<f32> = named(&blocks, "Baluster")
                .iter()
                .map(|b| b.center.x)
                .collect();
            xs.sort_by(f32::total_cmp);
            for w in xs.windows(2) {
                let gap = (w[1] - w[0]) / MM - 19.0;
                assert!(gap < 100.0, "{style:?} {spacing:?}: {gap} mm");
            }
        }
    }
    // A saved porch railing keeps its own wider spacing.
    let wide = named(&railing(RailingStyle::Porch, 5.0, Some(0.5)), "Baluster").len();
    let close = named(&railing(RailingStyle::Porch, 5.0, None), "Baluster").len();
    assert!(wide < close, "{wide} {close}");
}

#[test]
fn a_railing_along_a_path_has_posts_at_its_ends_and_turns_but_bends_where_only_its_slope_changes() {
    let look = RailingLook::new(
        2.6,
        Material::Wood,
        axcenity_core::Color3::new(0.5, 0.4, 0.3),
    );
    // Up a ramp 1 in 12 for 6, level for 4 (a landing), then turning
    // square and on up.
    let path = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, 0.5, 6.0),
        Vec3::new(0.0, 0.5, 10.0),
        Vec3::new(5.0, 0.5 + 5.0 / 12.0, 10.0),
    ];
    let blocks = railing_along(&path, &look);
    let posts: Vec<Vec3> = named(&blocks, "Post")
        .iter()
        .map(|p| p.center - Vec3::Y * p.size.y / 2.0)
        .collect();
    // At its start, the turn and its end, and none where the ramp meets
    // the landing (6 up it) nor between (no stretch is 8 ft).
    assert_eq!(posts.len(), 3, "{posts:?}");
    for at in [path[0], path[2], path[3]] {
        assert!(
            posts.iter().any(|p| p.distance(at) < 1e-3),
            "{at} {posts:?}"
        );
    }
    // One handrail and one bottom rail, bending over the landing and
    // turning at the post: the rail carries on, in two pieces mitred at
    // the turn (each straight on the plan, so each collides as a rail).
    for name in ["Handrail", "BottomRail"] {
        assert_eq!(named(&blocks, name).len(), 2, "{name}");
        let runs = crate::floor_plan_tests::rail_runs(&blocks, name);
        assert_eq!(runs.len(), 1, "{name}: {runs:?}");
    }
    // Every baluster stands on the bottom rail.
    let floating: Vec<_> = floating_feet(&blocks, 0.0)
        .into_iter()
        .filter(|(name, _)| *name == "Baluster")
        .collect();
    assert!(floating.is_empty(), "{floating:?}");
    // A path that comes back over its start higher up (a ramp turning
    // back above itself) gets a post of its own there.
    let back = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 12.0),
        Vec3::new(2.0, 1.0, 12.0),
        Vec3::new(2.0, 2.0, 0.0),
        Vec3::new(0.0, 2.0, 0.0),
    ];
    let blocks = railing_along(&back, &look);
    let at_start = named(&blocks, "Post")
        .iter()
        .filter(|p| p.center.x.abs() < 0.01 && p.center.z.abs() < 0.01)
        .count();
    assert_eq!(at_start, 2);
}

#[test]
fn turned_balusters_share_one_model_in_the_world() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let id = world.create(ClassName::PlanRailing).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    world
        .set_property(id, "Style", railing_style(RailingStyle::Turned))
        .unwrap();
    crate::floor_plan_tests::make(&mut world);
    let mut meshes: Vec<String> = Vec::new();
    for child in world.get(id).unwrap().children() {
        let part = world.get(*child).unwrap();
        if part.name() == "Baluster"
            && let Some(Value::String(mesh)) = part.property("MeshId")
        {
            meshes.push(mesh.clone());
        }
    }
    assert!(meshes.len() > 10, "{}", meshes.len());
    assert!(meshes.iter().all(|m| *m == meshes[0]), "{meshes:?}");
}

/// A swept piece collides as its model's hull: each rail piece of a
/// railing round corners is straight on the plan (no point more than
/// `sweeps::STRAY` off the line between its ends), the pieces of a run
/// meeting end to end; and an unseen `RailGuard` stands under every
/// stretch of handrail, from the floor to the rail.
#[test]
fn a_railing_round_corners_is_cut_into_straight_pieces_with_a_guard_under_each_stretch() {
    // Round three sides of a porch, and a ring of 24 points (a spiral's
    // outside, flattened), in every style.
    let porch = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(6.0, 0.0, 0.0),
        Vec3::new(6.0, 0.0, 16.0),
        Vec3::new(0.0, 0.0, 16.0),
    ];
    let ring: Vec<Vec3> = (0..=18)
        .map(|k| {
            let a = k as f32 / 24.0 * std::f32::consts::TAU;
            Vec3::new(5.0 * a.cos(), 0.1 * k as f32, 5.0 * a.sin())
        })
        .collect();
    for style in RailingStyle::ALL {
        for path in [&porch[..], &ring[..]] {
            let look = RailingLook {
                style,
                ..RailingLook::new(
                    3.0,
                    Material::Wood,
                    axcenity_core::Color3::new(0.5, 0.4, 0.3),
                )
            };
            let blocks = railing_along(path, &look);
            for block in &blocks {
                let Look::Swept(swept) = &block.look else {
                    continue;
                };
                if !matches!(block.name, "Handrail" | "BottomRail" | "MidRail" | "Cable") {
                    continue;
                }
                let flat = |p: Vec3| glam::Vec2::new(p.x, p.z);
                let (a, b) = (flat(swept.path[0]), flat(*swept.path.last().unwrap()));
                let along = (b - a).normalize_or_zero();
                for &p in &swept.path {
                    let off = flat(p) - a;
                    let stray = (off - along * off.dot(along)).length();
                    assert!(stray < 0.1 + 1e-4, "{style:?} {}: {stray}", block.name);
                }
            }
            let rails = named(&blocks, "Handrail");
            assert!(!rails.is_empty(), "{style:?}");
            let runs = crate::floor_plan_tests::rail_runs(&blocks, "Handrail");
            assert_eq!(runs.len(), 1, "{style:?}: one run, {} pieces", rails.len());
            // A guard under each stretch of the path, as high as the rail.
            let guards = named(&blocks, "RailGuard");
            assert_eq!(guards.len(), path.len() - 1, "{style:?}");
            for guard in guards {
                assert!(
                    (guard.size.y - 3.0).abs() < 1e-4,
                    "{style:?} {:?}",
                    guard.size
                );
                assert!(
                    matches!(guard.look, Look::Part { transparency, .. } if transparency >= 1.0)
                );
            }
        }
    }
}

/// A breakable plan's railings give way to a running push: no guards.
#[test]
fn a_breakable_plans_railing_keeps_its_guard_until_its_handrail_breaks() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    world
        .set_property(plan, "Breakable", Value::Bool(true))
        .unwrap();
    let id = world.create(ClassName::PlanRailing).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    let count = |world: &mut World, name: &str| {
        crate::floor_plan_tests::make(world);
        let made = crate::floor_plan_tests::parts(world, &[id]);
        made.iter().filter(|(made, ..)| made == name).count()
    };
    assert_eq!(count(&mut world, "RailGuard"), 1, "a guard while it stands");
    // A broken baluster leaves the handrail, and the guard under it.
    let broken = |world: &mut World, keys: &str| {
        world
            .set_attribute(
                id,
                axcenity_core::breakable::BROKEN_PIECES,
                Some(Value::String(keys.to_owned())),
            )
            .unwrap();
    };
    broken(&mut world, "Baluster#3");
    assert_eq!(count(&mut world, "RailGuard"), 1, "a baluster broke");
    broken(&mut world, "Baluster#3;Handrail#0");
    assert_eq!(count(&mut world, "Handrail"), 0);
    assert_eq!(count(&mut world, "RailGuard"), 0, "its handrail broke");
    assert!(count(&mut world, "Baluster") > 0, "the rest stands");
}

#[test]
fn only_the_guards_under_a_broken_handrail_piece_go() {
    // Round three sides of a porch: a handrail piece and a guard each.
    let porch = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(6.0, 0.0, 0.0),
        Vec3::new(6.0, 0.0, 16.0),
        Vec3::new(0.0, 0.0, 16.0),
    ];
    let look = RailingLook::new(
        3.0,
        Material::Wood,
        axcenity_core::Color3::new(0.5, 0.4, 0.3),
    );
    let blocks = railing_along(&porch, &look);
    let keys = crate::breakable::keys(&blocks);
    let key_of = |name: &str, near: Vec3| -> String {
        blocks
            .iter()
            .zip(&keys)
            .filter(|(block, _)| block.name == name)
            .min_by(|(a, _), (b, _)| {
                let off = |block: &Block| {
                    let mid = match &block.look {
                        Look::Swept(swept) => {
                            let (first, last) = (swept.path[0], *swept.path.last().unwrap());
                            block.center + block.rotation * ((first + last) / 2.0)
                        }
                        _ => block.center,
                    };
                    glam::Vec2::new(mid.x - near.x, mid.z - near.z).length()
                };
                off(a).total_cmp(&off(b))
            })
            .map(|(_, key)| key.clone())
            .unwrap()
    };
    // The porch's front, along x 6.
    let front = Vec3::new(6.0, 0.0, 8.0);
    let mut world = World::new();
    let item = world.create(ClassName::PlanRailing).unwrap();
    let fallen = |world: &World| crate::breakable::fallen_guards(world, item, &blocks);
    assert!(fallen(&world).is_empty());
    world
        .set_attribute(
            item,
            axcenity_core::breakable::BROKEN_PIECES,
            Some(Value::String(key_of("Handrail", front))),
        )
        .unwrap();
    assert_eq!(fallen(&world), vec![key_of("RailGuard", front)]);
}
