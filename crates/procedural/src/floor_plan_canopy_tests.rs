//! Awnings and canopies over openings (`Canopy`, `CanopyDepth`,
//! `CanopySides`, `CanopyColor`, `CanopyStripeColor`;
//! `floor_plan/canopies.rs`).

use axcenity_core::{Color3, EnumItem, Value};
use glam::Vec3;

use crate::building::{Block, Look};
use crate::floor_plan::opening_blocks;
use crate::floor_plan_shaped_tests::{house, read};

fn style(name: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "PlanCanopy".to_owned(),
        item: name.to_owned(),
    })
}

/// The canopy blocks over an opening of `kind` in the test house's first
/// wall (z 0, 1 thick, 10 tall, the opening's middle 10 along; outside
/// is towards -Z), set as
/// `properties` say.
fn canopy(kind: &str, properties: &[(&str, Value)]) -> Vec<Block> {
    canopy_under(kind, 10.0, properties)
}

/// The same with the plan's walls `height` tall.
fn canopy_under(kind: &str, height: f64, properties: &[(&str, Value)]) -> Vec<Block> {
    // A window 4 by 4 from 3 up (the defaults); a door 2.95 by 6.
    let mut all = Vec::new();
    if kind == "Door" {
        all.extend([
            ("Width", Value::Number(2.95)),
            ("Height", Value::Number(6.0)),
            ("Sill", Value::Number(0.0)),
        ]);
    }
    all.extend(properties.iter().cloned());
    let (mut world, plan, id) = house(kind, &all);
    world
        .set_property(plan, "WallHeight", Value::Number(height))
        .unwrap();
    let (p, layout) = read(&world, plan);
    let opening = p.openings.iter().find(|o| o.id == id).unwrap();
    opening_blocks(&p, &layout, opening)
        .into_iter()
        .filter(|block| block.name.starts_with("Canopy"))
        .collect()
}

/// Every corner of a swept block, where it is.
fn points(block: &Block) -> Vec<Vec3> {
    let Look::Swept(swept) = &block.look else {
        panic!("{} isn't swept", block.name);
    };
    swept
        .body
        .positions
        .iter()
        .map(|&p| block.center + block.rotation * Vec3::from(p))
        .collect()
}

fn named<'a>(blocks: &'a [Block], name: &str) -> Vec<&'a Block> {
    blocks.iter().filter(|block| block.name == name).collect()
}

fn color_of(block: &Block) -> Color3 {
    match &block.look {
        Look::Swept(swept) => swept.color,
        Look::Part { color, .. } => *color,
        Look::Model(_) => panic!("a model"),
    }
}

#[test]
fn every_style_hangs_outside_over_the_opening_and_under_the_walls_top() {
    assert!(canopy("Window", &[]).is_empty(), "none by default");
    // Walls 8 tall leave a window's rods and chains under 1 of room.
    for (kind, height) in [("Window", 10.0), ("Door", 10.0), ("Window", 8.0)] {
        for name in ["Fabric", "Striped", "Metal", "Hood", "Chains"] {
            let blocks = canopy_under(kind, height, &[("Canopy", style(name))]);
            assert!(!blocks.is_empty(), "{name} over a {kind}");
            let all: Vec<Vec3> = blocks.iter().flat_map(points).collect();
            assert!(all.iter().all(|p| p.is_finite()), "{name} over a {kind}");
            // Its back is against the wall's outside face, never in it.
            let back = all.iter().map(|p| p.z).fold(f32::MIN, f32::max);
            assert!(
                back <= -0.5 + 1e-3,
                "{name} over a {kind} reaches into the wall: {back}"
            );
            assert!(
                back >= -0.6,
                "{name} over a {kind} stands off the wall: {back}"
            );
            let top = all.iter().map(|p| p.y).fold(f32::MIN, f32::max);
            assert!(
                top <= height as f32,
                "{name} over a {kind} runs over the wall's top: {top}"
            );
            // Over the opening's top (a window from 3 to 7, a door to 6).
            let lowest_top = if kind == "Door" { 6.0 } else { 7.0 };
            let sheet = blocks
                .iter()
                .filter(|b| {
                    matches!(
                        b.name,
                        "CanopyCloth" | "CanopySheet" | "CanopyHood" | "CanopySlab"
                    )
                })
                .flat_map(points)
                .map(|p| p.y)
                .fold(f32::MIN, f32::max);
            assert!(sheet > lowest_top, "{name} over a {kind}: its top {sheet}");
            // As wide as the opening and a little more each side.
            let (from, to) = if kind == "Door" {
                (8.525, 11.475)
            } else {
                (8.0, 12.0)
            };
            let (left, right) = all
                .iter()
                .fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p.x), r.max(p.x)));
            assert!(
                left < from - 0.3 && left > from - 0.8,
                "{name} over a {kind}: from {left}"
            );
            assert!(
                right > to + 0.3 && right < to + 0.8,
                "{name} over a {kind}: to {right}"
            );
        }
    }
}

#[test]
fn an_awning_reaches_its_depth_and_its_ends_are_open_or_closed() {
    let open = canopy("Window", &[("Canopy", style("Fabric"))]);
    // Its own depth over a window: the valance's front 2.2 out (its hem a
    // little more, folded).
    let front = |blocks: &[Block], name: &str| {
        named(blocks, name)
            .into_iter()
            .flat_map(points)
            .map(|p| p.z)
            .fold(f32::MAX, f32::min)
    };
    assert!((front(&open, "CanopyValance") - (-0.505 - 2.2)).abs() < 0.005);
    assert!((front(&open, "CanopyHem") - (-0.505 - 2.2 - 0.0175)).abs() < 0.005);
    assert_eq!(
        named(&open, "CanopyArm").len(),
        2,
        "open ends show the arms"
    );
    assert!(named(&open, "CanopySide").is_empty());
    let closed = canopy(
        "Window",
        &[
            ("Canopy", style("Fabric")),
            ("CanopySides", Value::Bool(true)),
            ("CanopyDepth", Value::Number(3.0)),
        ],
    );
    assert_eq!(named(&closed, "CanopySide").len(), 2);
    assert!((front(&closed, "CanopyValance") - (-0.505 - 3.0)).abs() < 0.005);
    // Each side reaches down to its arm's foot on the wall, hiding it.
    let arm_foot = named(&closed, "CanopyArm")
        .into_iter()
        .flat_map(points)
        .map(|p| p.y)
        .fold(f32::MAX, f32::min);
    let side_foot = named(&closed, "CanopySide")
        .into_iter()
        .flat_map(points)
        .map(|p| p.y)
        .fold(f32::MAX, f32::min);
    assert!((side_foot - arm_foot).abs() < 0.1, "{side_foot} {arm_foot}");
}

#[test]
fn an_awnings_frame_shows_under_its_sagging_cloth() {
    let blocks = canopy("Door", &[("Canopy", style("Fabric"))]);
    assert_eq!(named(&blocks, "CanopyRail").len(), 1);
    assert_eq!(named(&blocks, "CanopyFrontBar").len(), 1);
    // A door 2.95 wide and 0.6 each side: 4.15 of rafters, three bays.
    let mut rafters: Vec<f32> = named(&blocks, "CanopyRafter")
        .into_iter()
        .map(|b| b.center.x)
        .collect();
    rafters.sort_by(f32::total_cmp);
    assert_eq!(rafters.len(), 3, "{rafters:?}");
    assert!(rafters.windows(2).all(|w| w[1] - w[0] <= 2.4 + 1e-3));
    // The cloth is canvas, and sags between rafters: down the middle of
    // the slope it's lower half way between two than over one.
    let cloth = named(&blocks, "CanopyCloth");
    assert!(cloth.iter().all(|b| matches!(&b.look,
        Look::Swept(s) if s.variant.as_deref() == Some(crate::floor_plan::AWNING_CANVAS))));
    let pts: Vec<Vec3> = cloth.into_iter().flat_map(points).collect();
    let mid_slope = -0.505 - 1.4;
    let top_at = |x: f32| {
        pts.iter()
            .filter(|p| (p.x - x).abs() < 0.08 && (p.z - mid_slope).abs() < 0.15)
            .map(|p| p.y)
            .fold(f32::MIN, f32::max)
    };
    let (over, between) = (
        top_at(rafters[0] + 0.05),
        top_at((rafters[0] + rafters[1]) / 2.0),
    );
    assert!(
        over - between > 0.02,
        "over a rafter {over}, between {between}"
    );
    // The arms run from low on the wall up to the front bar.
    for arm in named(&blocks, "CanopyArm") {
        let pts = points(arm);
        let foot = pts.iter().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
        let tip = pts.iter().min_by(|a, b| a.z.total_cmp(&b.z)).unwrap();
        assert!(foot.z > -0.6 && foot.y < 6.6 - 2.0, "{foot}");
        assert!(tip.z < -0.5 - 2.5 && tip.y > foot.y + 0.5, "{tip}");
    }
}

#[test]
fn an_awnings_valance_is_scalloped_or_straight_and_hemmed() {
    let span = |blocks: &[Block]| {
        let pts: Vec<Vec3> = named(blocks, "CanopyHem")
            .into_iter()
            .flat_map(points)
            .collect();
        let low = pts.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let high = pts.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        high - low
    };
    let scalloped = canopy("Window", &[("Canopy", style("Fabric"))]);
    assert_eq!(named(&scalloped, "CanopyHem").len(), 1);
    assert_eq!(named(&scalloped, "CanopyWelt").len(), 1);
    // The hem follows the scallops: 0.2 deep, under 0.07 of hem reaching
    // 0.008 past the foot.
    assert!(
        (span(&scalloped) - 0.278).abs() < 0.02,
        "{}",
        span(&scalloped)
    );
    let straight = canopy(
        "Window",
        &[
            ("Canopy", style("Fabric")),
            (
                "CanopyValance",
                Value::EnumItem(EnumItem {
                    enum_name: "PlanValance".to_owned(),
                    item: "Straight".to_owned(),
                }),
            ),
        ],
    );
    assert!(
        (span(&straight) - 0.078).abs() < 0.01,
        "{}",
        span(&straight)
    );
    // A striped awning's valance has a piece to each stripe.
    let striped = canopy("Window", &[("Canopy", style("Striped"))]);
    assert_eq!(
        named(&striped, "CanopyValance").len(),
        named(&striped, "CanopyCloth").len()
    );
    // The hem wraps the valance's foot and ends: a face of each lying in
    // one plane flickered in the engine.
    let lowest = |name| {
        named(&striped, name)
            .into_iter()
            .flat_map(points)
            .map(|p| p.y)
            .fold(f32::MAX, f32::min)
    };
    assert!(lowest("CanopyHem") < lowest("CanopyValance") - 0.005);
}

#[test]
fn a_striped_awning_alternates_its_two_colors() {
    let red = Color3::new(0.6, 0.1, 0.1);
    let cream = Color3::new(0.95, 0.92, 0.85);
    let blocks = canopy(
        "Door",
        &[
            ("Canopy", style("Striped")),
            ("CanopyColor", Value::Color3(red)),
            ("CanopyStripeColor", Value::Color3(cream)),
        ],
    );
    let cloth = named(&blocks, "CanopyCloth");
    // A door 2.95 wide and 0.35 each side: about 0.6 a stripe.
    assert!(cloth.len() >= 5, "{}", cloth.len());
    let mut sorted = cloth.clone();
    sorted.sort_by(|a, b| a.center.x.total_cmp(&b.center.x));
    for pair in sorted.windows(2) {
        assert_ne!(color_of(pair[0]), color_of(pair[1]), "neighbours differ");
    }
    assert!(sorted.iter().all(|b| [red, cream].contains(&color_of(b))));
}

#[test]
fn a_metal_canopy_has_standing_seams_and_rods_and_a_flat_one_hangs_on_chains() {
    let metal = canopy("Door", &[("Canopy", style("Metal"))]);
    assert!(named(&metal, "CanopySeam").len() >= 2);
    let rods = named(&metal, "CanopyRod");
    assert_eq!(rods.len(), 2);
    assert_eq!(named(&metal, "CanopyPlate").len(), 2);
    // Each rod runs from high on the wall down to the front.
    for rod in rods {
        let pts = points(rod);
        let high = pts.iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
        let far = pts.iter().min_by(|a, b| a.z.total_cmp(&b.z)).unwrap();
        assert!(high.z > -0.7 && far.z < -2.5, "{high} {far}");
    }
    let chains = canopy("Door", &[("Canopy", style("Chains"))]);
    assert_eq!(named(&chains, "CanopySlab").len(), 1);
    let links = named(&chains, "CanopyChain");
    assert!(links.len() >= 20, "{} links", links.len());
    // The links run from the plates down to near the slab's front.
    let ends: Vec<Vec3> = links.iter().flat_map(|l| points(l)).collect();
    let lowest = ends.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let furthest = ends.iter().map(|p| p.z).fold(f32::MAX, f32::min);
    assert!(lowest < 6.6 + 0.1, "{lowest}");
    assert!(furthest < -3.0, "{furthest}");
}

#[test]
fn metal_and_flat_canopies_show_lighter_soffit_panels_and_an_edge_lip_from_below() {
    let green = Color3::new(0.12, 0.3, 0.22);
    for name in ["Metal", "Chains"] {
        let blocks = canopy("Door", &[("Canopy", style(name))]);
        let body = if name == "Metal" {
            "CanopySheet"
        } else {
            "CanopySlab"
        };
        let body_low = named(&blocks, body)
            .into_iter()
            .flat_map(points)
            .map(|p| p.y)
            .fold(f32::MAX, f32::min);
        // Panels split by joints, painted lighter than the canopy, under it.
        let panels = named(&blocks, "CanopySoffit");
        assert!(panels.len() >= 3, "{name}: {} panels", panels.len());
        for panel in &panels {
            let c = color_of(panel);
            assert!(
                c.r > green.r && c.g > green.g && c.b > green.b,
                "{name}: {c:?}"
            );
        }
        let mut spans: Vec<(f32, f32)> = panels
            .iter()
            .map(|p| {
                let xs = points(p).iter().map(|q| q.x).collect::<Vec<_>>();
                (
                    xs.iter().copied().fold(f32::MAX, f32::min),
                    xs.iter().copied().fold(f32::MIN, f32::max),
                )
            })
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        for pair in spans.windows(2) {
            let joint = pair[1].0 - pair[0].1;
            assert!(joint > 0.02 && joint < 0.04, "{name}: joint {joint}");
        }
        // Lips turned down at the ends (and the flat one's front), past
        // the panels, so the edge shows from below.
        let edges = named(&blocks, "CanopyEdge");
        assert!(edges.len() >= 2, "{name}: {} edges", edges.len());
        let lip_low = edges
            .iter()
            .flat_map(|b| points(b))
            .map(|p| p.y)
            .fold(f32::MAX, f32::min);
        let panel_low = panels
            .iter()
            .flat_map(|b| points(b))
            .map(|p| p.y)
            .fold(f32::MAX, f32::min);
        assert!(
            lip_low < panel_low - 0.05,
            "{name}: lip {lip_low}, panels {panel_low}"
        );
        assert!(panel_low < body_low, "{name}: panels under the {body}");
    }
}

#[test]
fn a_door_hood_stands_on_two_brackets_in_the_trim() {
    let blocks = canopy("Door", &[("Canopy", style("Hood"))]);
    let brackets = named(&blocks, "CanopyBracket");
    assert_eq!(brackets.len(), 2);
    assert_eq!(named(&blocks, "CanopyHood").len(), 1);
    assert_eq!(named(&blocks, "CanopyCap").len(), 1);
    // Each bracket's top is under the hood's soffit, its foot down the
    // wall beside the door (6 tall), clear of its casing.
    for bracket in brackets {
        let pts = points(bracket);
        let low = pts.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        assert!(low > 3.0 && low < 6.0, "{low}");
        let (left, right) = pts
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p.x), r.max(p.x)));
        // The door is from 8.525 to 11.475, its casing 0.26 past that.
        assert!(
            right < 8.525 - 0.26 || left > 11.475 + 0.26,
            "{left} to {right}"
        );
    }
}
