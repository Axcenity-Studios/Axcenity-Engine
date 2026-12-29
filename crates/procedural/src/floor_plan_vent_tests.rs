//! Vents and service details: gable vents (`GableVent`), plumbing vent
//! pipes (`VentPipes`) and soffit vents (`SoffitVents`;
//! `floor_plan/vents.rs`).

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use glam::Vec3;

use crate::building::{Block, Look};
use crate::floor_plan::{Layout, Plan, roof_blocks, vent_blocks};
use crate::floor_plan_tests::{floor_plan, opening, square};

fn item(name: &str, value: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: name.to_owned(),
        item: value.to_owned(),
    })
}

/// A 20 by 20 house (walls 1 thick, 10 tall, a door in its west wall at
/// x 0; a gable roof's ends are its walls at z 0 and z 20) under a roof of `shape` set as `properties` say, and the plan's
/// own settings `plan_properties`: the roof's blocks and its vents'.
fn house(
    shape: &str,
    properties: &[(&str, Value)],
    plan_properties: &[(&str, Value)],
) -> (Vec<Block>, Vec<Block>) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    opening(&mut world, plan, walls[3], "Door");
    for (name, value) in plan_properties {
        world.set_property(plan, name, value.clone()).unwrap();
    }
    let roof = roof(&mut world, plan, shape, properties);
    let read = Plan::of(&world, plan).unwrap();
    let layout = Layout::of(&read);
    let made = read.roofs.iter().find(|r| r.id == roof).unwrap();
    (
        roof_blocks(&read, &layout.roof_outlines(&read, made), made),
        vent_blocks(&read, &layout, made),
    )
}

fn roof(
    world: &mut World,
    plan: InstanceId,
    shape: &str,
    properties: &[(&str, Value)],
) -> InstanceId {
    let id = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(id, "Shape", item("PlanRoofShape", shape))
        .unwrap();
    for (name, value) in properties {
        world.set_property(id, name, value.clone()).unwrap();
    }
    world.set_parent(id, Some(plan)).unwrap();
    id
}

/// Every corner of a block, where it is.
fn points(block: &Block) -> Vec<Vec3> {
    match &block.look {
        Look::Swept(swept) => swept
            .body
            .positions
            .iter()
            .map(|&p| block.center + block.rotation * Vec3::from(p))
            .collect(),
        _ => (0..8)
            .map(|k| {
                let corner = Vec3::new(
                    if k & 1 == 0 { -0.5 } else { 0.5 },
                    if k & 2 == 0 { -0.5 } else { 0.5 },
                    if k & 4 == 0 { -0.5 } else { 0.5 },
                );
                block.center + block.rotation * (corner * block.size)
            })
            .collect(),
    }
}

fn named<'a>(blocks: &'a [Block], name: &str) -> Vec<&'a Block> {
    blocks.iter().filter(|b| b.name == name).collect()
}

fn all_points(blocks: &[&Block]) -> Vec<Vec3> {
    blocks.iter().flat_map(|b| points(b)).collect()
}

#[test]
fn a_gable_vent_sits_in_each_gable_end_under_its_peak_clear_of_the_rake() {
    let (_, none) = house("Gable", &[], &[]);
    assert!(none.is_empty(), "none by default");
    // Walls 10 tall, 21 across outside, pitched 30°: each gable end (at
    // z 0 and z 20, their outer faces at -0.5 and 20.5) peaks at 10 +
    // 10.5 tan 30°.
    let peak = 10.0 + 10.5 * 30f32.to_radians().tan();
    for kind in ["Triangle", "Round", "HalfRound", "Rectangle"] {
        let (_, vents) = house("Gable", &[("GableVent", item("PlanGableVent", kind))], &[]);
        let backs = named(&vents, "GableVentBack");
        assert_eq!(backs.len(), 2, "{kind}: one in each gable");
        assert!(!named(&vents, "GableVentFrame").is_empty(), "{kind}");
        // A sill under each flat foot, none under a round one.
        let sills = named(&vents, "GableVentSill").len();
        assert_eq!(sills, if kind == "Round" { 0 } else { 2 }, "{kind}");
        let blades = named(&vents, "GableVentBlade");
        assert!(blades.len() >= 8, "{kind}: {} blades", blades.len());
        for end in [-0.5f32, 20.5] {
            let on_end: Vec<Vec3> = all_points(&named(&vents, "GableVentFrame"))
                .into_iter()
                .chain(all_points(&backs))
                .chain(all_points(&blades))
                .filter(|p| (p.z - end).abs() < 0.5)
                .collect();
            assert!(!on_end.is_empty(), "{kind} at {end}");
            for p in &on_end {
                // Out of the wall's face, never into it.
                let out = if end < 0.0 { end - p.z } else { p.z - end };
                assert!(
                    (-1e-3..0.2).contains(&out),
                    "{kind} at {end}: {p} out {out}"
                );
                // Over the walls' top and the belly band, under the rake:
                // the roof's line over the gable is 10.5 - |x - 10| tan 30°
                // over the walls' top.
                let roof_line = 10.0 + (10.5 - (p.x - 10.0).abs()) * 30f32.to_radians().tan();
                assert!(p.y > 10.8, "{kind}: {p} too low");
                assert!(
                    p.y < roof_line - 1.0,
                    "{kind}: {p} under the rake {roof_line}"
                );
            }
            // In the middle under the peak.
            let (left, right) = on_end
                .iter()
                .fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p.x), r.max(p.x)));
            assert!(
                ((left + right) / 2.0 - 10.0).abs() < 0.05,
                "{kind}: {left} {right}"
            );
            let top = on_end.iter().map(|p| p.y).fold(f32::MIN, f32::max);
            assert!(top > peak - 3.0, "{kind}: its top {top}, the peak {peak}");
        }
    }
}

#[test]
fn a_triangle_gable_vents_top_follows_the_roofs_pitch() {
    for pitch in [25.0, 40.0] {
        let (_, vents) = house(
            "Gable",
            &[
                ("GableVent", item("PlanGableVent", "Triangle")),
                ("Pitch", Value::Number(pitch)),
            ],
            &[],
        );
        let back = named(&vents, "GableVentBack")[0];
        let pts = points(back);
        let top = pts
            .iter()
            .copied()
            .fold(Vec3::splat(f32::MIN), |t, p| if p.y > t.y { p } else { t });
        let foot = pts.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let half = pts.iter().map(|p| (p.x - top.x).abs()).fold(0.0, f32::max);
        let rise = (top.y - foot) / half;
        let want = (pitch as f32).to_radians().tan();
        assert!(
            (rise - want).abs() < 0.02,
            "{pitch}°: rise {rise}, want {want}"
        );
    }
}

#[test]
fn a_roof_without_gable_ends_or_room_for_a_vent_has_none() {
    let (_, hip) = house("Hip", &[("GableVent", item("PlanGableVent", "Round"))], &[]);
    assert!(named(&hip, "GableVentBack").is_empty());
    // Pitched only 8°: its gables stand 1.5 over the walls, too low.
    let (_, low) = house(
        "Gable",
        &[
            ("GableVent", item("PlanGableVent", "Rectangle")),
            ("Pitch", Value::Number(8.0)),
        ],
        &[],
    );
    assert!(named(&low, "GableVentBack").is_empty());
    // A Dutch gable's small gable stands back on the hips, over no wall.
    let (_, dutch) = house(
        "DutchGable",
        &[("GableVent", item("PlanGableVent", "Triangle"))],
        &[],
    );
    assert!(named(&dutch, "GableVentBack").is_empty());
}

/// On a hip roof the back slope narrows to its top: three pipes still
/// keep their flashing on it, clear of the hips and the ridge.
#[test]
fn vent_pipes_on_a_hip_roof_keep_their_flashing_off_the_hips() {
    let (_, vents) = house("Hip", &[("VentPipes", Value::Number(3.0))], &[]);
    let plates = named(&vents, "VentPipeFlashing");
    assert!(!plates.is_empty());
    // Where the slope is too narrow for three, the plates still never
    // lie over each other.
    let middles: Vec<Vec3> = plates.iter().map(|b| b.center).collect();
    for (i, a) in middles.iter().enumerate() {
        for b in &middles[i + 1..] {
            assert!(a.distance(*b) > 1.2, "plates at {a} and {b} overlap");
        }
    }
    for plate in plates {
        // The back slope faces +X: its hips run from the eave corners
        // (x 20.5+, z -0.5 and 20.5) to the ridge at x 10, z 10 (a
        // square's hip roof meets in a point), so at x the slope spans
        // z from 20.5 - x to x - 0.5 (with the overhang).
        for p in points(plate) {
            let (lo, hi) = (20.0 - p.x, p.x);
            assert!(
                p.z > lo + 0.1 && p.z < hi - 0.1,
                "a flashing corner at {p} reaches past a hip ({lo}..{hi})"
            );
        }
    }
}

#[test]
fn vent_pipes_come_up_through_the_back_slope_in_flashing_boots() {
    let (roof, vents) = house("Gable", &[("VentPipes", Value::Number(2.0))], &[]);
    let pipes = named(&vents, "VentPipe");
    assert_eq!(pipes.len(), 2);
    assert_eq!(named(&vents, "VentPipeBoot").len(), 2);
    assert_eq!(named(&vents, "VentPipeCollar").len(), 2);
    assert_eq!(named(&vents, "VentPipeFlashing").len(), 2);
    // The back slope (facing +X, away from the door) falls from the
    // ridge at x 10 to the walls' top at their outer face, x 20.5.
    let roof_top = |x: f32| 10.0 + (20.5 - x) * 30f32.to_radians().tan();
    let _ = roof;
    let mut xs = Vec::new();
    for pipe in pipes {
        let pts = points(pipe);
        let middle = pts.iter().copied().sum::<Vec3>() / pts.len() as f32;
        // On the back slope, away from the door in the west wall at x 0,
        // two thirds of the way up from its eaves.
        assert!(middle.x > 13.0 && middle.x < 18.0, "{middle}");
        let top = pts.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        let over = top - roof_top(middle.x);
        assert!(over > 0.6 && over < 1.6, "stands {over} over the roof");
        xs.push(middle.z);
    }
    xs.sort_by(f32::total_cmp);
    assert!(xs[1] - xs[0] > 5.0, "spread along it: {xs:?}");
    // The flashing lies on the slope, its upper edge dipping a little
    // under the course above (4.7° less steep), so above the boot the shingles cover it.
    for plate in named(&vents, "VentPipeFlashing") {
        let up = plate.rotation * Vec3::Y;
        let tilt = up.angle_between(Vec3::Y).to_degrees();
        assert!((tilt - 25.3).abs() < 1.0, "{tilt}");
    }
}

#[test]
fn soffit_vents_lie_under_each_soffit_as_a_strip_or_grilles() {
    let (plain, _) = house("Hip", &[], &[]);
    assert!(named(&plain, "SoffitVent").is_empty(), "none by default");
    for shape in ["Hip", "Gable"] {
        let (blocks, _) = house(
            shape,
            &[],
            &[("SoffitVents", item("PlanSoffitVents", "Strip"))],
        );
        let soffits = all_points(&named(&blocks, "Soffit"));
        let underside = soffits.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let strips = named(&blocks, "SoffitVent");
        assert!(strips.len() >= 2, "{shape}: {} strips", strips.len());
        for p in all_points(&strips)
            .into_iter()
            .chain(all_points(&named(&blocks, "SoffitVentSlots")))
            .chain(all_points(&named(&blocks, "SoffitVentLouvre")))
        {
            assert!(
                p.y <= underside - 0.006 + 1e-4,
                "{shape}: {p} on the soffit {underside}"
            );
            assert!(p.y > underside - 0.05, "{shape}: {p}");
            // Between the walls' outer faces and the eaves' edge, 1 out.
            let out = (p.x - 10.0).abs().max((p.z - 10.0).abs());
            assert!(out > 10.5 && out < 11.5, "{shape}: {p} out {out}");
        }
    }
    let (blocks, _) = house(
        "Gable",
        &[],
        &[("SoffitVents", item("PlanSoffitVents", "Grilles"))],
    );
    let grilles = named(&blocks, "SoffitGrille");
    // Two eaves 23 long: (23 - 4) / 8, so three each.
    assert_eq!(grilles.len(), 6);
    assert_eq!(named(&blocks, "SoffitGrilleSlot").len(), 6 * 10);
    assert_eq!(named(&blocks, "SoffitGrilleFrame").len(), 6 * 4);
}
