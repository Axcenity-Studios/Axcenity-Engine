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
    for style in FenceStyle::ALL.into_iter().filter(|s| !s.is_wall()) {
        let look = FenceLook::new(style);
        let blocks = fence_along(&[Vec2::ZERO, Vec2::new(20.0, 0.0)], &|_| 0.0, &look, &[]);
        let posts = named(&blocks, "FencePost");
        // At its ends and evenly between, no more than its bay apart.
        let bays = (20.0 / style.bay()).ceil() as usize;
        // (And woven wire's brace posts, a brace in from each end.)
        let braces = if style == FenceStyle::WovenWire { 2 } else { 0 };
        assert_eq!(posts.len(), bays + 1 + braces, "{style:?}");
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
            FenceStyle::BrickWall | FenceStyle::StoneWall | FenceStyle::StuccoWall => {}
            FenceStyle::WovenWire => {
                // A wire bay between each two posts, and an H-brace at
                // each end.
                let fabric = named(&blocks, "WovenWire");
                assert_eq!(fabric.len(), bays + braces);
                assert!(fabric
                    .iter()
                    .all(|b| matches!(&b.look, Look::Swept(s) if s.wire.is_some())));
                assert_eq!(count("FenceRail"), 2);
                assert_eq!(count("BraceWire"), 2);
            }
            FenceStyle::NoiseWall => {
                // Courses of panels, the same in every bay.
                let panels = count("NoisePanel");
                assert!(panels >= bays * 2 && panels % bays == 0, "{panels}");
                // The courses stacked in a bay each show their own part
                // of the concrete's picture, so its marks don't repeat
                // one over another up the wall.
                let stacked = named(&blocks, "NoisePanel");
                for bay in stacked.chunks(panels / bays) {
                    let faces: Vec<_> = bay
                        .iter()
                        .map(|panel| match &panel.look {
                            Look::Swept(swept) => swept.body.uvs.clone(),
                            _ => panic!("a panel is a model"),
                        })
                        .collect();
                    for (i, one) in faces.iter().enumerate() {
                        for other in &faces[i + 1..] {
                            assert_ne!(one, other, "two courses share a face");
                        }
                    }
                    assert!(
                        bay.windows(2)
                            .all(|w| flat(w[0]).distance(flat(w[1])) < 1e-3)
                    );
                }
            }
            FenceStyle::ChainLink => {
                // A top rail and a tension wire a bay, woven wire between
                // them, and a tension bar at each end of the run.
                assert_eq!(count("FenceRail"), bays * 2);
                let fabric = named(&blocks, "ChainLink");
                assert_eq!(fabric.len(), bays);
                for sheet in fabric {
                    let Look::Swept(swept) = &sheet.look else {
                        panic!("the fabric is a model");
                    };
                    assert!(swept.wire.is_some());
                    let (foot, top) = reach(sheet);
                    assert!(foot < 0.1 * look.height && top > 0.9 * look.height);
                }
                assert_eq!(count("TensionBar"), 2);
            }
        }
        // As tall as it says.
        let top = blocks.iter().map(|b| reach(b).1).fold(f32::MIN, f32::max);
        // (Woven wire's barbed strands and its posts are over its
        // fabric's top.)
        let over = if style == FenceStyle::WovenWire { 1.1 } else { 0.4 };
        assert!(
            top > look.height - 0.05 && top < look.height + over,
            "{style:?} {top}"
        );
    }
}

#[test]
fn on_a_slope_posts_stand_in_the_ground_and_the_fence_follows_or_steps() {
    for style in FenceStyle::ALL.into_iter().filter(|s| !s.is_wall()) {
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
    // (An opening in a noise wall is left open.)
    for style in FenceStyle::ALL
        .into_iter()
        .filter(|s| !s.is_wall() && *s != FenceStyle::NoiseWall)
    {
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
            // A chain link double gate's one fork latch catches both.
            let latches = if style == FenceStyle::ChainLink {
                1
            } else {
                leaves
            };
            assert_eq!(named(&blocks, "Latch").len(), latches);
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
fn chain_link_is_real_wire_kept_a_pixel_wide_and_dull_grey_far_away() {
    let look = FenceLook::new(FenceStyle::ChainLink);
    let blocks = fence_along(&[Vec2::ZERO, Vec2::new(9.0, 0.0)], &|_| 0.0, &look, &[]);
    let sheet = named(&blocks, "ChainLink")[0];
    let Look::Swept(swept) = &sheet.look else {
        panic!("the fabric is a model");
    };
    let wire = swept.wire.as_ref().expect("woven wire");
    let model = crate::swept_model(swept, true).unwrap();
    let full = &model.primitives[0];
    let material = &full.material;
    // The renderer keeps it a pixel wide and fades it, by its real size.
    assert_eq!(material.wire_radius, wire.radius);
    assert!(matches!(
        material.alpha_mode,
        axcenity_assets::AlphaMode::Opaque
    ));
    // Its own name, so the built-in Metal's shiny look doesn't draw over
    // it, and dull: weathered galvanizing, not a mirror of the sky.
    assert!(axcenity_core::Material::of_model_material(&material.name).is_none());
    assert!(material.metalness <= 0.45 && material.roughness >= 0.55);
    assert!(swept.color.r > 0.6 && (swept.color.b - swept.color.r).abs() < 0.03);
    // A simpler copy far off, every wire still there (so its haze stays
    // as thick), and a bay near no more than ~75,000 triangles.
    assert_eq!(full.lods.len(), 3);
    let near = full.indices.len() / 3;
    let far = full.lods[0].indices.len() / 3;
    assert!(far * 3 < near, "{near} {far}");
    assert!(near < 75_000, "{near}");
    // Farthest off (the last level) no wire at all but a see-through
    // sheet as opaque as the share of it the wire covers.
    assert_eq!(full.lods[2].indices.len(), 3);
    let haze = &model.primitives[1];
    assert_eq!(haze.indices.len(), 3);
    assert_eq!(haze.lods.len(), 3);
    assert!(haze.lods[..2].iter().all(|l| l.indices.len() == 3));
    assert_eq!(haze.lods[2].indices.len(), 6);
    assert!(matches!(
        haze.material.alpha_mode,
        axcenity_assets::AlphaMode::Blend
    ));
    let opacity = haze.material.base_color[3];
    assert!(opacity > 0.08 && opacity < 0.25, "{opacity}");
    // Its posts, rails and fittings are dull galvanized too.
    for name in ["FencePost", "FenceRail", "TensionBand", "TensionBar"] {
        let Look::Swept(swept) = &named(&blocks, name)[0].look else {
            panic!("{name} is a model");
        };
        let model = crate::swept_model(swept, false).unwrap();
        let material = &model.primitives[0].material;
        assert_eq!(material.name, "Galvanized", "{name}");
        assert!(
            material.metalness <= 0.6 && material.roughness >= 0.55,
            "{name}"
        );
    }
}

#[test]
fn a_road_chain_links_posts_and_top_rail_stay_a_pixel_wide_far_away() {
    // Along a road (light), its round pipes are drawn as wire: kept a
    // pixel wide far off and faded, as thick as each pipe; a yard's
    // aren't.
    for light in [false, true] {
        let look = FenceLook {
            light,
            ..FenceLook::new(FenceStyle::ChainLink)
        };
        let blocks = fence_along(&[Vec2::ZERO, Vec2::new(30.0, 0.0)], &|_| 0.0, &look, &[]);
        for name in ["FencePost", "FenceRail"] {
            let pipes = named(&blocks, name);
            assert!(!pipes.is_empty(), "{name}");
            for pipe in pipes {
                let Look::Swept(swept) = &pipe.look else {
                    panic!("{name} is a model");
                };
                let thick = pipe.size.min_element();
                match &swept.wire {
                    Some(wire) => {
                        assert!(light, "a yard's {name}");
                        assert!(wire.simpler.is_empty() && wire.haze.is_none());
                        // Its radius, within its caps' overhang.
                        assert!(
                            wire.radius <= thick / 2.0 + 1e-4
                                && wire.radius > thick / 2.0 - 8.0 * MM,
                            "{name} {} {thick}",
                            wire.radius
                        );
                        let model = crate::swept_model(swept, false).unwrap();
                        assert_eq!(model.primitives[0].material.wire_radius, wire.radius);
                    }
                    None => assert!(!light, "a road's {name}"),
                }
            }
        }
    }
}

#[test]
fn a_chain_link_gate_has_wire_tied_inside_its_frame() {
    let look = FenceLook::new(FenceStyle::ChainLink);
    let blocks = gate_between(Vec2::ZERO, Vec2::new(3.0, 0.0), &|_| 0.0, &look, false);
    let fabric: Vec<&Block> = blocks
        .iter()
        .filter(|b| matches!(&b.look, Look::Swept(s) if s.wire.is_some()))
        .collect();
    assert_eq!(fabric.len(), 1, "one panel in a 4 foot gate");
    let (foot, top) = reach(fabric[0]);
    assert!(foot < 0.25 && top > look.height - 0.25, "{foot} {top}");
    // Across nearly the whole leaf between its uprights.
    assert!(fabric[0].size.x > 3.0 - 0.6, "{}", fabric[0].size.x);
}

#[test]
fn chain_link_ends_on_tension_bars_banded_to_heavier_end_posts() {
    let look = FenceLook::new(FenceStyle::ChainLink);
    let blocks = fence_along(&[Vec2::ZERO, Vec2::new(18.0, 0.0)], &|_| 0.0, &look, &[]);
    let bars = named(&blocks, "TensionBar");
    assert_eq!(bars.len(), 2);
    // Bands up each end post, bolted, and the top rail's end cups.
    let bands = named(&blocks, "TensionBand").len() / 2;
    assert!(bands >= 2 * 4, "{bands}");
    assert_eq!(named(&blocks, "CarriageBolt").len(), bands);
    assert_eq!(named(&blocks, "RailEnd").len(), 2);
    let posts = named(&blocks, "FencePost");
    let size = |b: &Block| b.size.x.min(b.size.z);
    let ends: Vec<&&Block> = posts
        .iter()
        .filter(|p| flat(p).x < 0.01 || flat(p).x > 17.99)
        .collect();
    let line = posts
        .iter()
        .find(|p| flat(p).x > 1.0 && flat(p).x < 17.0)
        .unwrap();
    assert_eq!(ends.len(), 2);
    assert!(size(ends[0]) > size(line) + 10.0 * MM);
    // The fabric stops at each bar, a little off its post.
    for bar in bars {
        let x = flat(bar).x;
        assert!(
            x.min(18.0 - x) > 30.0 * MM && x.min(18.0 - x) < 60.0 * MM,
            "{x}"
        );
    }
}

const WALLS: [FenceStyle; 3] = [
    FenceStyle::BrickWall,
    FenceStyle::StoneWall,
    FenceStyle::StuccoWall,
];

/// The material file a block is drawn with, if any.
fn file_of(block: &Block) -> Option<&str> {
    match &block.look {
        Look::Swept(swept) => swept.variant.as_deref(),
        Look::Part { variant, .. } => variant.as_deref(),
        _ => None,
    }
}

#[test]
fn a_garden_wall_is_laid_in_its_finish_with_piers_and_a_coping() {
    for style in WALLS {
        let look = FenceLook::new(style);
        let blocks = fence_along(&[Vec2::ZERO, Vec2::new(20.0, 0.0)], &|_| 0.0, &look, &[]);
        let finish = match style {
            FenceStyle::BrickWall => "Red brick",
            FenceStyle::StoneWall => "Fieldstone",
            _ => "Stucco",
        };
        let file = format!("assets/materials/finishes/{finish}.material.json");
        // Both faces, in the wall finish's own file.
        let faces = named(&blocks, "GardenWall");
        assert!(faces.len() >= 2, "{style:?}");
        assert!(faces.iter().all(|b| file_of(b) == Some(file.as_str())));
        // Brick's bricks and stone's stones stand out of the mortar;
        // render is flat.
        let relief = named(&blocks, "Relief");
        assert_eq!(
            relief.is_empty(),
            style == FenceStyle::StuccoWall,
            "{style:?}"
        );
        // Piers at every post for brick and stucco, only at the ends for
        // stone, each capped.
        let bays = (20.0 / style.bay()).ceil() as usize;
        let piers = if style == FenceStyle::StoneWall {
            2
        } else {
            bays + 1
        };
        assert_eq!(named(&blocks, "PierCap").len(), piers, "{style:?}");
        // Its coping's top at its height, its piers over it.
        let coping = ["Coping", "CopeStone", "WallCap"]
            .into_iter()
            .flat_map(|name| named(&blocks, name))
            .map(|b| reach(b).1)
            .fold(f32::MIN, f32::max);
        assert!(
            (coping - look.height).abs() < 0.12,
            "{style:?}: coping at {coping}, not {}",
            look.height
        );
        let caps = named(&blocks, "PierCap");
        assert!(caps.iter().all(|c| reach(c).1 > coping), "{style:?}");
        // Thick as a real wall: 9 inches of brick or render, 18 of stone.
        let across = faces
            .iter()
            .map(|b| b.center.z.abs() + b.size.z / 2.0)
            .fold(0.0f32, f32::max)
            * 2.0;
        let real = if style == FenceStyle::StoneWall {
            450.0
        } else {
            220.0
        };
        assert!(
            (across / MM - real).abs() < 30.0,
            "{style:?}: {}",
            across / MM
        );
    }
}

#[test]
fn a_garden_wall_stands_in_the_ground_on_a_slope_and_steps_or_follows() {
    for style in WALLS {
        for way in [FenceSlope::Follow, FenceSlope::Step] {
            let look = FenceLook {
                slope: way,
                ..FenceLook::new(style)
            };
            let blocks = fence_along(&[Vec2::ZERO, Vec2::new(24.0, 0.0)], &slope, &look, &[]);
            // Its faces reach under the ground at both their ends.
            for face in named(&blocks, "GardenWall") {
                let (from, to) = (
                    face.center.x - face.size.x / 2.0,
                    face.center.x + face.size.x / 2.0,
                );
                let low = reach(face).0;
                assert!(low < slope(Vec2::new(from, 0.0)) - 0.1, "{style:?} {way:?}");
                assert!(low < slope(Vec2::new(to, 0.0)), "{style:?} {way:?}");
            }
            // Each pier's foot under the ground at its lowest corner.
            for pier in ["WallPier", "GatePier"]
                .into_iter()
                .flat_map(|name| named(&blocks, name))
            {
                let downhill = pier.center.x - pier.size.x / 2.0;
                let ground = slope(Vec2::new(downhill, pier.center.z));
                assert!(
                    reach(pier).0 < ground - 0.1,
                    "{style:?} {way:?}: pier floats"
                );
            }
            // Its coping as high as it says over the ground under it.
            for top in ["Coping", "CopeStone", "WallCap"]
                .into_iter()
                .flat_map(|name| named(&blocks, name))
            {
                let ground = slope(flat(top));
                let height = reach(top).1 - ground;
                assert!(
                    height > look.height - 0.3 && height < look.height + 1.2,
                    "{style:?} {way:?}: {height}"
                );
            }
            if way == FenceSlope::Step {
                // Level bays: every cap of a bay at one height.
                for cap in named(&blocks, "WallCap") {
                    let (low, high) = reach(cap);
                    assert!(high - low < 0.2, "{style:?}: racked");
                }
            }
        }
    }
}

#[test]
fn a_garden_wall_gate_hangs_between_gate_piers() {
    for style in WALLS {
        for (gate, leaves) in [(FenceGate::Walk, 1), (FenceGate::Drive, 2)] {
            let look = FenceLook::new(style);
            let opening = FenceOpening::gate(10.0, gate, style);
            let blocks = fence_along(
                &[Vec2::ZERO, Vec2::new(20.0, 0.0)],
                &|_| 0.0,
                &look,
                &[opening],
            );
            // Two gate piers, their faces the gate's width apart.
            let caps = named(&blocks, "PierCap");
            let gate_faces: Vec<f32> = named(&blocks, "GatePier")
                .iter()
                .flat_map(|b| [b.center.x - b.size.x / 2.0, b.center.x + b.size.x / 2.0])
                .collect();
            assert!(!gate_faces.is_empty(), "{style:?}");
            let inner_left = gate_faces
                .iter()
                .copied()
                .filter(|&x| x < 10.0)
                .fold(f32::MIN, f32::max);
            let inner_right = gate_faces
                .iter()
                .copied()
                .filter(|&x| x > 10.0)
                .fold(f32::MAX, f32::min);
            let clear = inner_right - inner_left;
            assert!(
                (clear - gate.width()).abs() < 0.15,
                "{style:?} {gate:?}: {clear}"
            );
            assert!(caps.len() >= 2);
            // A brick wall's gate piers carry stone balls.
            let balls = named(&blocks, "PierFinial").len();
            assert_eq!(balls > 0, style == FenceStyle::BrickWall, "{style:?}");
            // Its leaves hang in the opening, on hinges, with a latch, and
            // no wall stands in it.
            assert_eq!(named(&blocks, "Hinge").len(), leaves * 2, "{style:?}");
            assert_eq!(named(&blocks, "Latch").len(), leaves, "{style:?}");
            let leaf = named(&blocks, "Gate");
            assert!(!leaf.is_empty());
            for piece in &leaf {
                assert!(reach(piece).0 > 0.0, "{style:?}: drags");
                assert!((piece.center.x - 10.0).abs() < gate.width() / 2.0 + 0.05);
            }
            for face in named(&blocks, "GardenWall") {
                let (from, to) = (
                    face.center.x - face.size.x / 2.0,
                    face.center.x + face.size.x / 2.0,
                );
                assert!(to < 10.0 - gate.width() / 2.0 || from > 10.0 + gate.width() / 2.0);
            }
        }
    }
}

#[test]
fn a_garden_wall_round_a_corner_has_a_pier_on_its_turn() {
    let look = FenceLook::new(FenceStyle::StoneWall);
    let path = [Vec2::ZERO, Vec2::new(15.0, 0.0), Vec2::new(15.0, 15.0)];
    let blocks = fence_along(&path, &|_| 0.0, &look, &[]);
    let caps = named(&blocks, "PierCap");
    assert_eq!(caps.len(), 3, "its ends and its turn");
    assert!(
        caps.iter()
            .any(|p| flat(p).distance(Vec2::new(15.0, 0.0)) < 1e-3)
    );
    // A wall of another material is drawn plain, without the finish's
    // bricks.
    let plain = FenceLook {
        material: axcenity_core::Material::Concrete,
        ..FenceLook::new(FenceStyle::BrickWall)
    };
    let blocks = fence_along(&path, &|_| 0.0, &plain, &[]);
    assert!(named(&blocks, "Relief").is_empty());
    assert!(
        named(&blocks, "GardenWall")
            .iter()
            .all(|b| file_of(b).is_none())
    );
}

#[test]
fn a_painted_wood_fences_paint_peels_to_wood_and_a_walls_does_not() {
    use axcenity_core::weathering::UNDER_PAINT;
    for (style, painted) in [
        ("Picket", true),
        ("Ranch", true),
        ("Privacy", false),
        ("StuccoWall", false),
    ] {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        let id = world.create(ClassName::PlanFence).unwrap();
        world.set_parent(id, Some(plan)).unwrap();
        for (name, value) in [
            ("Start", Value::Vector2(Vector2::new(0.0, 0.0))),
            ("End", Value::Vector2(Vector2::new(20.0, 0.0))),
            (
                "Style",
                Value::EnumItem(EnumItem {
                    enum_name: "PlanFenceStyle".into(),
                    item: style.into(),
                }),
            ),
            (
                "Gate",
                Value::EnumItem(EnumItem {
                    enum_name: "PlanFenceGate".into(),
                    item: "Walk".into(),
                }),
            ),
        ] {
            world.set_property(id, name, value).unwrap();
        }
        crate::floor_plan_tests::make(&mut world);
        let pieces = world.get(id).unwrap().children().to_vec();
        assert!(pieces.len() > 5, "{style}");
        for piece in pieces {
            let under = world.get(piece).unwrap().attribute(UNDER_PAINT);
            if painted {
                assert_eq!(under, Some(&Value::String("Wood".into())), "{style}");
            } else {
                assert_eq!(under, None, "{style}");
            }
        }
    }
}
