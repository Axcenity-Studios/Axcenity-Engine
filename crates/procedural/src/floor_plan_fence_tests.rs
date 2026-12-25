//! Fences and gates (`floor_plan/fences.rs`): each style builds its own
//! parts at real sizes, posts stand in the ground on a slope, a fence
//! follows or steps down it, gates hang in their openings, and repeated
//! pieces share a few models.

use std::sync::Arc;

use axcenity_core::{ClassName, EnumItem, Value, Vector2, World};
use glam::{Vec2, Vec3};

use crate::building::{Block, Look};
use crate::floor_plan::{
    FenceGate, FenceLook, FenceOpening, FenceSlope, FenceStyle, fence_along, fence_blocks,
    gate_between,
};
use crate::floor_plan_tests::floor_plan;

const MM: f32 = 1.0 / 350.0;

fn named<'a>(blocks: &'a [Block], name: &str) -> Vec<&'a Block> {
    blocks.iter().filter(|b| b.name == name).collect()
}

/// The lowest and highest a block reaches (its turn is about Y only, or
/// a small pitch).
fn reach(block: &Block) -> (f32, f32) {
    let corners = [-0.5f32, 0.5].into_iter().flat_map(|x| {
        [-0.5f32, 0.5]
            .into_iter()
            .flat_map(move |y| [-0.5f32, 0.5].into_iter().map(move |z| Vec3::new(x, y, z)))
    });
    corners
        .map(|c| (block.center + block.rotation * (c * block.size)).y)
        .fold((f32::MAX, f32::MIN), |(low, high), y| {
            (low.min(y), high.max(y))
        })
}

fn flat(block: &Block) -> Vec2 {
    Vec2::new(block.center.x, block.center.z)
}

/// A slope rising 1 in 6 along X.
fn slope(p: Vec2) -> f32 {
    p.x / 6.0
}

#[test]
fn every_fence_style_builds_its_own_parts_with_posts_a_bay_apart() {
    for style in FenceStyle::ALL {
        let look = FenceLook::new(style);
        let blocks = fence_along(&[Vec2::ZERO, Vec2::new(20.0, 0.0)], &|_| 0.0, &look, &[]);
        let posts = named(&blocks, "FencePost");
        // At its ends and evenly between, no more than its bay apart.
        let bays = (20.0 / style.bay()).ceil() as usize;
        assert_eq!(posts.len(), bays + 1, "{style:?}");
        let mut xs: Vec<f32> = posts.iter().map(|p| p.center.x).collect();
        xs.sort_by(f32::total_cmp);
        for w in xs.windows(2) {
            assert!(w[1] - w[0] <= style.bay() + 1e-3, "{style:?} {xs:?}");
        }
        let count = |name: &str| named(&blocks, name).len();
        match style {
            FenceStyle::Picket => {
                // Two rails a bay, pickets 2 1/2 inches apart between
                // the posts' faces.
                assert_eq!(count("FenceRail"), bays * 2);
                let per_bay = count("Picket") / bays;
                let room = 20.0 / bays as f32 - 89.0 * MM;
                let gap = (room - per_bay as f32 * 89.0 * MM) / per_bay as f32;
                assert!(gap > 55.0 * MM && gap < 75.0 * MM, "{}", gap / MM);
            }
            FenceStyle::Privacy => {
                assert_eq!(count("FenceRail"), bays * 3);
                // Boards tight together: a 6 inch board every 6 1/4.
                let boards = count("FenceBoard") as f32;
                assert!(
                    (boards - 20.0 / (146.0 * MM)).abs() <= bays as f32,
                    "{boards}"
                );
            }
            FenceStyle::Ranch => assert_eq!(count("FenceBoard"), bays * 3),
            FenceStyle::SplitRail => assert_eq!(count("FenceRail"), bays * 3),
            FenceStyle::Metal => {
                assert_eq!(count("FenceRail"), bays * 3);
                // 5/8 inch pickets 4 1/2 inches apart: gaps under 4.
                let per_bay = count("Picket") as f32 / bays as f32;
                let room = 20.0 / bays as f32 - 51.0 * MM;
                assert!(room / per_bay - 16.0 * MM < 102.0 * MM, "{per_bay}");
            }
            FenceStyle::ChainLink => {
                // A top rail and a tension wire a bay, one sheet of woven
                // wire between them with its holes cut out.
                assert_eq!(count("FenceRail"), bays * 2);
                let sheets = named(&blocks, "ChainLink");
                assert_eq!(sheets.len(), bays);
                for sheet in sheets {
                    let Look::Swept(swept) = &sheet.look else {
                        panic!("a sheet is a model");
                    };
                    assert_eq!(swept.cutout, Some(crate::building::Cutout::ChainLink));
                    let (foot, top) = reach(sheet);
                    assert!(foot < 0.1 * look.height && top > 0.9 * look.height);
                }
            }
        }
        // As tall as it says.
        let top = blocks.iter().map(|b| reach(b).1).fold(f32::MIN, f32::max);
        assert!(
            top > look.height - 0.05 && top < look.height + 0.4,
            "{style:?} {top}"
        );
    }
}

#[test]
fn on_a_slope_posts_stand_in_the_ground_and_the_fence_follows_or_steps() {
    for style in FenceStyle::ALL {
        for way in [FenceSlope::Follow, FenceSlope::Step] {
            let look = FenceLook {
                slope: way,
                ..FenceLook::new(style)
            };
            let blocks = fence_along(&[Vec2::ZERO, Vec2::new(24.0, 0.0)], &slope, &look, &[]);
            for post in named(&blocks, "FencePost") {
                let ground = slope(flat(post));
                let (foot, top) = reach(post);
                assert!(foot < ground - 0.1, "{style:?} {way:?}: floats");
                assert!(top > ground + look.height * 0.8, "{style:?} {way:?}: short");
            }
            // Pickets and boards stand clear of the ground under them,
            // never far above it: a stepped bay's boards reach down to
            // it, so a step leaves no open wedge.
            for piece in ["Picket", "FenceBoard"]
                .into_iter()
                .flat_map(|name| named(&blocks, name))
                .filter(|b| matches!(b.look, Look::Swept(_)))
            {
                let ground = slope(flat(piece));
                let foot = reach(piece).0;
                assert!(foot > ground, "{style:?} {way:?}: in the ground");
                // (A stepped metal fence's panels leave their gaps.)
                let reaches = way == FenceSlope::Follow || style != FenceStyle::Metal;
                assert!(
                    !reaches || foot < ground + 0.25,
                    "{style:?} {way:?}: {} over",
                    foot - ground
                );
            }
            if way == FenceSlope::Step && style == FenceStyle::Picket {
                // Each bay level: its pickets' tops at one height.
                let mut tops: Vec<i32> = named(&blocks, "Picket")
                    .iter()
                    .map(|p| (reach(p).1 * 100.0).round() as i32)
                    .collect();
                tops.dedup();
                let bays = (24.0 / style.bay()).ceil() as usize;
                assert_eq!(tops.len(), bays, "{tops:?}");
            }
        }
    }
}

#[test]
fn a_gate_hangs_between_gate_posts_with_hinges_and_a_latch() {
    for style in FenceStyle::ALL {
        for (gate, leaves) in [(FenceGate::Walk, 1), (FenceGate::Drive, 2)] {
            let look = FenceLook::new(style);
            let opening = FenceOpening::gate(10.0, gate, style);
            let blocks = fence_along(
                &[Vec2::ZERO, Vec2::new(20.0, 0.0)],
                &|_| 0.0,
                &look,
                &[opening],
            );
            let posts = named(&blocks, "GatePost");
            assert_eq!(posts.len(), 2, "{style:?} {gate:?}");
            let clear = (posts[0].center.x - posts[1].center.x).abs()
                - posts[0].size.x / 2.0
                - posts[1].size.x / 2.0;
            assert!((clear - gate.width()).abs() < 0.1, "{style:?}: {clear}");
            assert_eq!(named(&blocks, "Hinge").len(), leaves * 2);
            assert_eq!(named(&blocks, "Latch").len(), leaves);
            // Its leaves fill the opening, clear of the ground and the
            // posts, and no fence stands in it.
            let leaf = named(&blocks, "Gate");
            assert!(!leaf.is_empty());
            for piece in &leaf {
                assert!(reach(piece).0 > 0.0, "{style:?}: drags");
                assert!((piece.center.x - 10.0).abs() < gate.width() / 2.0 + 0.05);
            }
            for name in ["Picket", "FenceBoard", "FenceRail"] {
                assert!(
                    named(&blocks, name)
                        .iter()
                        .all(|b| (b.center.x - 10.0).abs() > gate.width() / 2.0),
                    "{style:?} {name} in the gate"
                );
            }
        }
    }
    // On its own, as a field gate.
    let blocks = gate_between(
        Vec2::ZERO,
        Vec2::new(4.0, 0.0),
        &|_| 0.0,
        &FenceLook::new(FenceStyle::Ranch),
        false,
    );
    assert_eq!(named(&blocks, "GatePost").len(), 2);
    assert!(named(&blocks, "Gate").len() >= 7, "stiles, bars, a brace");
}

#[test]
fn a_gap_leaves_the_fence_open_with_a_post_each_side() {
    let look = FenceLook::new(FenceStyle::Ranch);
    let gap = FenceOpening {
        from: 8.0,
        to: 12.0,
        gate: FenceGate::None,
    };
    let blocks = fence_along(&[Vec2::ZERO, Vec2::new(20.0, 0.0)], &|_| 0.0, &look, &[gap]);
    let xs: Vec<f32> = named(&blocks, "FencePost")
        .iter()
        .map(|p| p.center.x)
        .collect();
    assert!(xs.iter().any(|&x| (x - 8.0).abs() < 1e-3), "{xs:?}");
    assert!(xs.iter().any(|&x| (x - 12.0).abs() < 1e-3), "{xs:?}");
    assert!(
        named(&blocks, "FenceBoard")
            .iter()
            .all(|b| b.center.x < 8.0 || b.center.x > 12.0)
    );
}

#[test]
fn a_fence_round_a_corner_posts_its_turn_and_shares_its_pieces_models() {
    let look = FenceLook::new(FenceStyle::Picket);
    let path = [Vec2::ZERO, Vec2::new(15.0, 0.0), Vec2::new(15.0, 15.0)];
    let blocks = fence_along(&path, &|_| 0.0, &look, &[]);
    let posts = named(&blocks, "FencePost");
    assert!(
        posts
            .iter()
            .any(|p| flat(p).distance(Vec2::new(15.0, 0.0)) < 1e-3)
    );
    // Every picket of one length shares one of a few models.
    let mut models: Vec<*const crate::building::Swept> = Vec::new();
    for picket in named(&blocks, "Picket") {
        let Look::Swept(swept) = &picket.look else {
            panic!("{picket:?}");
        };
        if !models.iter().any(|&m| std::ptr::eq(m, Arc::as_ptr(swept))) {
            models.push(Arc::as_ptr(swept));
        }
    }
    assert!(named(&blocks, "Picket").len() > 50);
    assert!(models.len() <= 5, "{}", models.len());
}

/// A PlanFence of `style` from (0, 0) to (20, 0) on a new plan, with a
/// `gate` in its middle, and one carrying on from its End to (20, 20),
/// as their blocks.
fn plan_fences(style: &str, gate: &str) -> (Vec<Block>, Vec<Block>) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let item = |name: &str, item: &str| {
        Value::EnumItem(EnumItem {
            enum_name: name.into(),
            item: item.into(),
        })
    };
    let mut ids = Vec::new();
    for (start, end) in [((0.0, 0.0), (20.0, 0.0)), ((20.0, 0.0), (20.0, 20.0))] {
        let id = world.create(ClassName::PlanFence).unwrap();
        world.set_parent(id, Some(plan)).unwrap();
        for (name, value) in [
            ("Start", Value::Vector2(Vector2::new(start.0, start.1))),
            ("End", Value::Vector2(Vector2::new(end.0, end.1))),
            ("Style", item("PlanFenceStyle", style)),
            ("Gate", item("PlanFenceGate", gate)),
        ] {
            world.set_property(id, name, value).unwrap();
        }
        ids.push(id);
    }
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    assert_eq!(read.fences.len(), 2);
    let find = |id| read.fences.iter().find(|f| f.id == id).unwrap();
    (
        fence_blocks(&read, find(ids[0])),
        fence_blocks(&read, find(ids[1])),
    )
}

#[test]
fn plan_fences_that_meet_share_the_post_there_and_keep_their_gates() {
    let (first, second) = plan_fences("Privacy", "Walk");
    // The first leaves its End's post to the second, which starts there.
    assert!(
        named(&first, "FencePost")
            .iter()
            .all(|p| flat(p).distance(Vec2::new(20.0, 0.0)) > 0.1)
    );
    assert!(
        named(&second, "FencePost")
            .iter()
            .any(|p| flat(p).distance(Vec2::new(20.0, 0.0)) < 1e-3)
    );
    for blocks in [&first, &second] {
        assert_eq!(named(blocks, "GatePost").len(), 2);
        assert!(!named(blocks, "FenceBoard").is_empty());
    }
    // A fence with no gate has none.
    let (plain, _) = plan_fences("Metal", "None");
    assert!(named(&plain, "Gate").is_empty());
    assert!(!named(&plain, "Picket").is_empty());
}

#[test]
fn a_plan_fences_good_side_faces_away_from_the_house() {
    // A wall north of the fence (at +Z): whichever way the fence is
    // drawn, its pickets are on its south side and its rails behind them.
    for (start, end) in [((0.0, 0.0), (20.0, 0.0)), ((20.0, 0.0), (0.0, 0.0))] {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        crate::floor_plan_tests::wall(&mut world, plan, (5.0, 10.0), (15.0, 10.0));
        let id = world.create(ClassName::PlanFence).unwrap();
        world.set_parent(id, Some(plan)).unwrap();
        world
            .set_property(id, "Start", Value::Vector2(Vector2::new(start.0, start.1)))
            .unwrap();
        world
            .set_property(id, "End", Value::Vector2(Vector2::new(end.0, end.1)))
            .unwrap();
        let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
        let blocks = fence_blocks(&read, &read.fences[0]);
        let mean = |name: &str| {
            let parts = named(&blocks, name);
            assert!(!parts.is_empty(), "{name}");
            parts.iter().map(|b| b.center.z).sum::<f32>() / parts.len() as f32
        };
        assert!(
            mean("Picket") < mean("FenceRail") - 0.02,
            "drawn {start:?} to {end:?}: pickets face the house"
        );
    }
}

#[test]
fn chain_link_is_woven_wire_drawn_from_both_sides_with_its_holes_cut_out() {
    let look = FenceLook::new(FenceStyle::ChainLink);
    let blocks = fence_along(&[Vec2::ZERO, Vec2::new(9.0, 0.0)], &|_| 0.0, &look, &[]);
    let sheet = named(&blocks, "ChainLink")[0];
    let Look::Swept(swept) = &sheet.look else {
        panic!("a sheet is a model");
    };
    // Two triangles, not thousands of wires.
    assert_eq!(swept.body.indices.len(), 6);
    let model = crate::swept_model(swept, false).unwrap();
    let material = &model.primitives[0].material;
    assert!(matches!(
        material.alpha_mode,
        axcenity_assets::AlphaMode::Mask { .. }
    ));
    assert!(material.double_sided);
    // Its own name, so the built-in Metal's look doesn't draw over it.
    assert!(axcenity_core::Material::of_model_material(&material.name).is_none());
    let picture = material.base_color_texture.as_ref().expect("its wire");
    let rgba = picture.rgba();
    let open = rgba.chunks(4).filter(|p| p[3] < 128).count() as f32;
    let share = open / (rgba.len() / 4) as f32;
    // Mostly holes: 3 mm wire in 2 inch diamonds.
    assert!(share > 0.7 && share < 0.95, "{share}");
}
