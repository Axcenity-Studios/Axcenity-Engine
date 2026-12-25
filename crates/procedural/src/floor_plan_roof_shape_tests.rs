//! The roof shapes built like gable and hip roofs (`roof_shapes.rs`):
//! gambrel, mansard, saltbox, Dutch gable, clipped gable and pyramid, and
//! a roof's Height, LowerPitch and BreakHeight.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use glam::{Vec2, Vec3};

use crate::building::Block;
use crate::floor_plan::{Profile, is_upright, slopes_staged};
use crate::floor_plan_tests::{floor_plan, make, parts, wall};

fn rectangle() -> Vec<Vec2> {
    [(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)]
        .map(|(x, y)| Vec2::new(x, y))
        .to_vec()
}

/// The plan area the sloping faces cover.
fn covered(made: &[crate::floor_plan::Slope]) -> f32 {
    made.iter()
        .filter(|(corners, _)| !is_upright(corners))
        .map(|(corners, _)| {
            let [a, b, c] = corners.map(|(p, _)| p);
            (b - a).perp_dot(c - a) / 2.0
        })
        .sum()
}

#[test]
fn a_profile_bends_where_its_bands_meet_and_runs_on_below_its_foot() {
    let profile = Profile {
        bands: vec![(0.0, 2.0), (3.0, 0.5)],
    };
    assert_eq!(profile.height(0.0), 0.0);
    assert!((profile.height(3.0) - 6.0).abs() < 1e-5);
    assert!((profile.height(5.0) - 7.0).abs() < 1e-5);
    assert!((profile.height(-1.0) + 2.0).abs() < 1e-5);
    assert_eq!(profile.rise_at(1.0), 2.0);
    assert_eq!(profile.rise_at(4.0), 0.5);
    assert_eq!(profile.breaks().collect::<Vec<_>>(), [3.0]);
}

#[test]
fn a_clipped_gable_stands_upright_at_its_ends_only_up_to_the_clip() {
    // Ends (the short edges 1 and 3) still until 3, then moving in.
    let gable = vec![1.0, 0.0, 1.0, 0.0];
    let made = slopes_staged(&rectangle(), &[(0.0, gable), (3.0, vec![1.0; 4])]);
    assert!((covered(&made) - 200.0).abs() < 0.2, "{}", covered(&made));
    let upright: Vec<_> = made.iter().filter(|(c, _)| is_upright(c)).collect();
    assert!(!upright.is_empty());
    for (corners, edge) in &upright {
        assert!(*edge == 1 || *edge == 3);
        assert!(corners.iter().all(|c| c.1 <= 3.0 + 1e-4), "{corners:?}");
    }
    // The ridge still reaches the middle line, 5 in.
    let top = made
        .iter()
        .flat_map(|(c, _)| c.map(|c| c.1))
        .fold(0.0, f32::max);
    assert!((top - 5.0).abs() < 1e-3, "{top}");
}

#[test]
fn a_dutch_gable_has_hips_below_and_small_gables_only_above_the_break() {
    let gable = vec![1.0, 0.0, 1.0, 0.0];
    let made = slopes_staged(&rectangle(), &[(0.0, vec![1.0; 4]), (2.0, gable)]);
    assert!((covered(&made) - 200.0).abs() < 0.2);
    let upright: Vec<_> = made.iter().filter(|(c, _)| is_upright(c)).collect();
    assert!(!upright.is_empty());
    for (corners, _) in &upright {
        assert!(corners.iter().all(|c| c.1 >= 2.0 - 1e-4), "{corners:?}");
    }
    // The ends' hips: sloping faces of the short edges, up to the break.
    let hips: Vec<_> = made
        .iter()
        .filter(|(c, edge)| (*edge == 1 || *edge == 3) && !is_upright(c))
        .collect();
    assert!(!hips.is_empty());
    for (corners, _) in hips {
        assert!(corners.iter().all(|c| c.1 <= 2.0 + 1e-4));
    }
}

#[test]
fn a_pyramid_shrinks_into_one_point_however_long_its_outline() {
    // Each edge as fast as it is far from the middle (5 and 10 away).
    let made = slopes_staged(&rectangle(), &[(0.0, vec![0.5, 1.0, 0.5, 1.0])]);
    assert!((covered(&made) - 200.0).abs() < 0.2);
    let top = made
        .iter()
        .flat_map(|(c, _)| c.map(|c| c.1))
        .fold(0.0, f32::max);
    assert!((top - 10.0).abs() < 1e-2, "{top}");
    for (corners, _) in &made {
        for (p, t) in corners {
            if (*t - top).abs() < 1e-2 {
                assert!(p.distance(Vec2::new(10.0, 5.0)) < 0.05, "{p}");
            }
        }
    }
}

/// A 30 by 20 plan (to the walls' middles; walls 10 high, 1 thick) with
/// a roof of `shape`, its other properties `set`; the roof's id.
fn house(world: &mut World, shape: &str, set: &[(&str, f64)]) -> (InstanceId, InstanceId) {
    let plan = floor_plan(world);
    wall(world, plan, (0.0, 0.0), (30.0, 0.0));
    wall(world, plan, (30.0, 0.0), (30.0, 20.0));
    wall(world, plan, (30.0, 20.0), (0.0, 20.0));
    wall(world, plan, (0.0, 20.0), (0.0, 0.0));
    let id = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(
            id,
            "Shape",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRoofShape".to_owned(),
                item: shape.to_owned(),
            }),
        )
        .unwrap();
    for &(name, value) in set {
        world.set_property(id, name, Value::Number(value)).unwrap();
    }
    world.set_parent(id, Some(plan)).unwrap();
    (plan, id)
}

/// The roof's blocks named `name`.
fn blocks(world: &World, plan: InstanceId, roof: InstanceId, name: &str) -> Vec<Block> {
    let read = crate::floor_plan::Plan::of(world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&read);
    let roof = read.roofs.iter().find(|r| r.id == roof).unwrap();
    crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, roof), roof)
        .into_iter()
        .filter(|b| b.name == name)
        .collect()
}

/// The highest and lowest corners of `blocks` (wedges: their slope
/// runs from the top back edge to the bottom front one).
fn span(blocks: &[Block]) -> (f32, f32) {
    let mut high = f32::MIN;
    let mut low = f32::MAX;
    for b in blocks {
        for x in [-0.5, 0.5] {
            for y in [-0.5, 0.5] {
                for z in [-0.5, 0.5] {
                    if y > 0.0 && z < 0.0 {
                        continue;
                    }
                    let p = b.center + b.rotation * (b.size * Vec3::new(x, y, z));
                    high = high.max(p.y);
                    low = low.min(p.y);
                }
            }
        }
    }
    (high, low)
}

#[test]
fn every_new_shape_builds_a_roof_over_the_walls() {
    for shape in [
        "Gambrel",
        "Mansard",
        "Saltbox",
        "DutchGable",
        "ClippedGable",
        "Pyramid",
    ] {
        let mut world = World::new();
        let (plan, roof) = house(&mut world, shape, &[]);
        make(&mut world);
        let made = parts(&world, &[roof]);
        assert!(made.iter().any(|(n, ..)| n == "Roof"), "{shape}");
        let roof_blocks = blocks(&world, plan, roof, "Roof");
        let (high, low) = span(&roof_blocks);
        // Over the walls (10 high), no lower than the eaves.
        assert!(high > 13.5, "{shape}: {high}");
        assert!(low > 7.0, "{shape}: {low}");
        // Gutters all round or along the eaves.
        assert!(!blocks(&world, plan, roof, "Gutter").is_empty(), "{shape}");
    }
}

#[test]
fn a_height_sets_the_peak_over_the_walls_whatever_the_pitch() {
    for shape in [
        "Gable",
        "Hip",
        "Gambrel",
        "Mansard",
        "DutchGable",
        "Pyramid",
    ] {
        let mut world = World::new();
        let (plan, roof) = house(&mut world, shape, &[("Height", 6.0), ("Pitch", 50.0)]);
        let (high, _) = span(&blocks(&world, plan, roof, "Roof"));
        // The peak's underside 6 over the walls' tops; the slab (0.5
        // thick) on it, its corners reaching a little higher when steep.
        assert!(high > 16.0 && high < 17.6, "{shape}: {high}");
    }
}

#[test]
fn a_gambrel_end_is_filled_to_both_pitches_and_a_mansard_has_none() {
    let mut world = World::new();
    let (plan, roof) = house(&mut world, "Gambrel", &[]);
    let gables = blocks(&world, plan, roof, "Gable");
    assert!(!gables.is_empty());
    // Lower slopes 58° up to 0.4 of the way in (10.5 to the ridge),
    // then 30°: the peak's underside at 10 + 4.2 tan 58 + 6.3 tan 30.
    let peak = 10.0 + 4.2 * 58f32.to_radians().tan() + 6.3 * 30f32.to_radians().tan();
    let (high, _) = span(&gables);
    assert!((high - peak).abs() < 1.0, "{high} {peak}");
    let mut world = World::new();
    let (plan, roof) = house(&mut world, "Mansard", &[]);
    assert!(blocks(&world, plan, roof, "Gable").is_empty());
}

#[test]
fn a_dutch_gables_small_gables_stand_on_its_hips() {
    let mut world = World::new();
    let (plan, roof) = house(&mut world, "DutchGable", &[("BreakHeight", 3.0)]);
    let gables = blocks(&world, plan, roof, "Gable");
    assert!(!gables.is_empty());
    let (_, low) = span(&gables);
    // Their foot is 3 over the walls' tops (less the wall's thickness
    // tipped under).
    assert!(low > 12.0, "{low}");
    // Eaves all round: a closed loop of gutter.
    assert!(!blocks(&world, plan, roof, "Gutter").is_empty());
}

#[test]
fn a_clipped_gables_ends_stop_short_of_the_peak() {
    let mut world = World::new();
    let (plan, roof) = house(&mut world, "ClippedGable", &[("BreakHeight", 3.0)]);
    let (high, _) = span(&blocks(&world, plan, roof, "Gable"));
    assert!(high < 13.6, "{high}");
    let (peak, _) = span(&blocks(&world, plan, roof, "Roof"));
    assert!(peak > 15.0, "{peak}");
    // Caps over the little hips and the ridge.
    assert!(!blocks(&world, plan, roof, "RidgeCap").is_empty());
}

#[test]
fn a_saltbox_ridge_sits_a_third_of_the_way_back() {
    let mut world = World::new();
    let (plan, roof) = house(&mut world, "Saltbox", &[]);
    let caps = blocks(&world, plan, roof, "RidgeCap");
    assert!(!caps.is_empty());
    // The back (the first longest wall, along y = 0) moves in 2.5 times
    // as fast: the ridge is 21 / 3.5 from the front's outer face
    // (y = 20.5).
    let path: Vec<Vec3> = caps
        .iter()
        .flat_map(|b| {
            let crate::building::Look::Swept(swept) = &b.look else {
                panic!("a ridge cap is swept");
            };
            swept.path.iter().map(|p| b.center + *p).collect::<Vec<_>>()
        })
        .collect();
    // The level stretch of it: the ridge.
    let top = path.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let ridge: Vec<&Vec3> = path.iter().filter(|p| p.y > top - 0.01).collect();
    for p in ridge {
        assert!((p.z - (20.5 - 6.0)).abs() < 0.1, "{p}");
    }
}

#[test]
fn a_saltbox_ridge_caps_wings_follow_each_slope_with_no_daylight_under_them() {
    let mut world = World::new();
    let (plan, roof) = house(&mut world, "Saltbox", &[]);
    let caps = blocks(&world, plan, roof, "RidgeCap");
    // The level ridge's cap, with its points.
    let (points, path) = caps
        .iter()
        .find_map(|b| {
            let crate::building::Look::Swept(swept) = &b.look else {
                panic!("a ridge cap is swept");
            };
            let path: Vec<Vec3> = swept.path.iter().map(|p| b.center + *p).collect();
            let level = path.windows(2).all(|w| (w[0].y - w[1].y).abs() < 1e-3);
            let points: Vec<Vec3> = swept
                .body
                .positions
                .iter()
                .map(|p| b.center + Vec3::from(*p))
                .collect();
            level.then_some((points, path))
        })
        .expect("a level ridge cap");
    let ridge = path[0];
    // Each wing's lowest edge, 0.4 out each way across the ridge (along
    // z), dropped as far as the slope under it falls there: the back (z
    // less) is the long, gentle one, the front steeper.
    let drop = |side: f32| {
        points
            .iter()
            .filter(|p| ((p.z - ridge.z) * side - 0.4).abs() < 1e-3)
            .map(|p| ridge.y - p.y)
            .fold(f32::MIN, f32::max)
    };
    let (back, front) = (drop(-1.0), drop(1.0));
    // The front falls at the roof's 30°, the back 2.5 times as gently,
    // so each wing lies on its own slope (not both at one fall, which
    // left daylight under the gentle side's wing or sank the steep one's).
    let rise = 30f32.to_radians().tan();
    assert!((front - 0.4 * rise).abs() < 0.01, "{front}");
    assert!((back - 0.4 * rise / 2.5).abs() < 0.01, "{back}");
}

/// `roof`'s faces and lines, as a covering reads them.
fn surface(
    world: &World,
    plan: InstanceId,
    roof: InstanceId,
) -> (
    Vec<crate::floor_plan::RoofFace>,
    Vec<crate::floor_plan::RoofLine>,
) {
    let read = crate::floor_plan::Plan::of(world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&read);
    let roof = read.roofs.iter().find(|r| r.id == roof).unwrap();
    let outlines = layout.roof_outlines(&read, roof);
    (
        crate::floor_plan::roof_faces(&read, &outlines, roof),
        crate::floor_plan::roof_lines(&read, &outlines, roof),
    )
}

#[test]
fn each_roof_face_lies_on_its_slope_with_courses_along_its_eave() {
    use crate::floor_plan::{FaceKind, LineKind};
    for shape in [
        "Gable",
        "Hip",
        "Gambrel",
        "Mansard",
        "Saltbox",
        "DutchGable",
        "ClippedGable",
        "Pyramid",
    ] {
        let mut world = World::new();
        let (plan, roof) = house(&mut world, shape, &[]);
        let (faces, lines) = surface(&world, plan, roof);
        let slopes: Vec<_> = faces.iter().filter(|f| f.kind == FaceKind::Slope).collect();
        assert!(!slopes.is_empty(), "{shape}");
        for face in &slopes {
            // On the plane through its eave line that climbs up_slope.
            for corner in face.corners {
                let off = (corner - face.eave[0]).dot(face.normal);
                assert!(off.abs() < 0.02, "{shape}: {corner} is {off} off");
            }
            assert!(face.normal.y > 0.0 && face.up_slope.y > 0.0, "{shape}");
            assert!(face.up_slope.dot(face.eave[1] - face.eave[0]).abs() < 1e-3);
        }
        // The eaves' overhang runs on below the eave line.
        assert!(
            slopes
                .iter()
                .any(|f| f.corners.iter().any(|c| c.y < f.eave[0].y - 0.3)),
            "{shape}"
        );
        assert!(lines.iter().any(|l| l.kind == LineKind::Eave), "{shape}");
        let bends = lines.iter().filter(|l| l.kind == LineKind::Break).count();
        assert_eq!(
            bends > 0,
            shape == "Gambrel" || shape == "Mansard",
            "{shape}"
        );
    }
}

#[test]
fn a_gambrels_upper_band_knows_how_far_up_the_lower_one_climbed() {
    use crate::floor_plan::FaceKind;
    let mut world = World::new();
    let (plan, roof) = house(&mut world, "Gambrel", &[]);
    let (faces, lines) = surface(&world, plan, roof);
    let slopes: Vec<_> = faces.iter().filter(|f| f.kind == FaceKind::Slope).collect();
    let steep = slopes.iter().map(|f| f.up_slope.y).fold(0.0, f32::max);
    let shallow = slopes.iter().map(|f| f.up_slope.y).fold(1.0, f32::min);
    assert!((steep - 58f32.to_radians().sin()).abs() < 0.01, "{steep}");
    assert!(
        (shallow - 30f32.to_radians().sin()).abs() < 0.01,
        "{shallow}"
    );
    // The lower band runs 4.2 in at 58°: 7.93 up the slope.
    let climbed = 4.2 / 58f32.to_radians().cos();
    for face in slopes.iter().filter(|f| f.up_slope.y < 0.6) {
        assert!((face.climbed - climbed).abs() < 0.05, "{}", face.climbed);
    }
    for face in slopes.iter().filter(|f| f.up_slope.y > 0.8) {
        assert_eq!(face.climbed, 0.0);
    }
    // Ridge and rakes too.
    use crate::floor_plan::LineKind;
    assert!(lines.iter().any(|l| l.kind == LineKind::Ridge));
    assert!(lines.iter().any(|l| l.kind == LineKind::Rake));
}

#[test]
fn every_slabs_top_lies_on_the_roofs_top_so_bands_meet_without_a_step() {
    // A mansard's steep sides and its shallow top: before, the top's slabs
    // sat half a unit under the sides' round its edge, then, lifted, stood
    // out past it in a step.
    for shape in ["Mansard", "Gambrel", "Gable"] {
        let mut world = World::new();
        let (plan, roof) = house(&mut world, shape, &[]);
        let (faces, _) = surface(&world, plan, roof);
        let mut checked = 0;
        for b in blocks(&world, plan, roof, "Roof") {
            // A slab mitred where slopes meet is a model: its top's corners.
            if let Some((top, _)) = crate::floor_plan::roof_slabs::model_top(&b, b.center) {
                let normal = (top[1] - top[0]).cross(top[2] - top[0]).normalize();
                let normal = if normal.y < 0.0 { -normal } else { normal };
                for p in top {
                    let off = faces
                        .iter()
                        .filter(|f| f.normal.dot(normal) > 0.9999)
                        .filter(|f| inside(f, Vec2::new(p.x, p.z)))
                        .map(|f| (p - f.corners[0]).dot(f.normal).abs())
                        .fold(f32::MAX, f32::min);
                    assert!(off < 0.03, "{shape}: {p} is {off} off the top");
                    checked += 1;
                }
                continue;
            }
            // The wedge's triangle face on top (X is its thickness).
            let x = b.rotation * Vec3::X;
            let up: f32 = if x.y > 0.0 { 0.5 } else { -0.5 };
            let normal = x * up.signum();
            // The roof's faces in the same plane's direction: the top must
            // lie on one of them.
            // On one of them, and inside its edges (seen from above): a
            // slab stops where its face does.
            let off = |p: Vec3| {
                faces
                    .iter()
                    .filter(|f| f.normal.dot(normal) > 0.9999)
                    .filter(|f| inside(f, Vec2::new(p.x, p.z)))
                    .map(|f| (p - f.corners[0]).dot(f.normal).abs())
                    .fold(f32::MAX, f32::min)
            };
            for (y, z) in [(-0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
                let p = b.center + b.rotation * (b.size * Vec3::new(up, y, z));
                let off = off(p);
                assert!(off < 0.03, "{shape}: {p} is {off} off the top");
                checked += 1;
            }
        }
        assert!(checked > 20, "{shape}: {checked}");
    }
}

/// Every corner of `block`: a model's own, a wedge's six (its slope runs
/// from the top back edge to the bottom front one), a box's eight.
fn corners(block: &Block) -> Vec<Vec3> {
    use crate::building::Look;
    match &block.look {
        Look::Swept(swept) => swept
            .body
            .positions
            .iter()
            .map(|p| block.center + block.rotation * Vec3::from(*p))
            .collect(),
        look => {
            let wedge = matches!(look, Look::Part { wedge: true, .. });
            let mut out = Vec::new();
            for x in [-0.5, 0.5] {
                for y in [-0.5, 0.5] {
                    for z in [-0.5, 0.5] {
                        if wedge && y > 0.0 && z < 0.0 {
                            continue;
                        }
                        out.push(block.center + block.rotation * (block.size * Vec3::new(x, y, z)));
                    }
                }
            }
            out
        }
    }
}

#[test]
fn no_slopes_slab_comes_up_through_another_at_any_pitch() {
    // Squared off at a ridge, the far slope's slab stood up through the near
    // one along the whole ridge on any roof steeper than 45° (0.75 proud at
    // 65°), and buried the ridge cap. Mitred, nothing of any slab is over
    // the roof's top: gable, hip, the shapes of two pitches and the rest.
    for shape in [
        "Gable",
        "Hip",
        "Gambrel",
        "Mansard",
        "Saltbox",
        "DutchGable",
        "ClippedGable",
        "Pyramid",
        "Shed",
    ] {
        for pitch in [25.0, 45.0, 55.0, 65.0] {
            let mut world = World::new();
            let (plan, roof) = house(&mut world, shape, &[("Pitch", pitch)]);
            let (faces, _) = surface(&world, plan, roof);
            let faces: Vec<_> = faces.iter().filter(|f| f.normal.y > 0.05).collect();
            let mut checked = 0;
            for b in blocks(&world, plan, roof, "Roof") {
                for p in corners(&b) {
                    // How far over each face it's over, seen from above:
                    // not just over one, through it (a slab standing
                    // clear over a lower face, as a Dutch gable's upper
                    // rake over its hips, is over it by far more).
                    for f in faces.iter().filter(|f| inside(f, Vec2::new(p.x, p.z))) {
                        let over = (p - f.corners[0]).dot(f.normal) / f.normal.y;
                        assert!(
                            !(0.01..1.0).contains(&over),
                            "{shape} at {pitch}°: {p} is {over} up through the roof's top"
                        );
                    }
                    checked += 1;
                }
            }
            assert!(checked > 20, "{shape}: {checked}");
            // The ridge caps sit on the ridge, not buried in a slab.
            if matches!(shape, "Gable" | "Hip") {
                let caps = blocks(&world, plan, roof, "RidgeCap");
                assert!(!caps.is_empty(), "{shape} at {pitch}°: no ridge cap");
            }
        }
    }
}

/// Whether `at` (on the plan) is inside `face` seen from above, or within
/// 0.02 of it.
fn inside(face: &crate::floor_plan::RoofFace, at: Vec2) -> bool {
    let [a, b, c] = face.corners.map(|p| Vec2::new(p.x, p.z));
    let area = (b - a).perp_dot(c - a);
    if area.abs() < 1e-4 {
        return false;
    }
    let sides = [(a, b), (b, c), (c, a)];
    sides.iter().all(|&(p, q)| {
        let d = (q - p).perp_dot(at - p) * area.signum() / p.distance(q).max(1e-6);
        d > -0.02
    })
}

#[test]
fn a_mansards_top_edge_and_a_gambrels_knee_get_a_flashing_curb() {
    for (shape, curbs) in [("Mansard", true), ("Gambrel", true), ("Hip", false)] {
        let mut world = World::new();
        let (plan, roof) = house(&mut world, shape, &[]);
        let flashing = blocks(&world, plan, roof, "Flashing");
        assert_eq!(!flashing.is_empty(), curbs, "{shape}");
    }
    // Round the mansard's top in one closed piece; none with flashing off.
    let mut world = World::new();
    let (plan, roof) = house(&mut world, "Mansard", &[]);
    assert_eq!(blocks(&world, plan, roof, "Flashing").len(), 1);
    world
        .set_property(roof, "ValleyFlashing", Value::Bool(false))
        .unwrap();
    assert!(blocks(&world, plan, roof, "Flashing").is_empty());
}

#[test]
fn a_shed_roof_has_a_gutter_on_its_low_eave_and_fascia_up_its_rakes() {
    let mut world = World::new();
    let (plan, roof) = house(&mut world, "Shed", &[]);
    // One run of eaves along the low side (the first longest wall, y = 0):
    // its fascia, gutter and a downspout at its far end (Automatic: one
    // drains a run this short), low.
    let gutters = blocks(&world, plan, roof, "Gutter");
    assert_eq!(gutters.len(), 1);
    assert!(gutters[0].center.z < 0.0, "{}", gutters[0].center);
    assert_eq!(blocks(&world, plan, roof, "Downspout").len(), 1);
    assert!(!blocks(&world, plan, roof, "Fascia").is_empty());
    // A board up each rake and along the high side, in one piece, over
    // the high wall's top.
    let rakes = blocks(&world, plan, roof, "Rake");
    assert_eq!(rakes.len(), 1);
    assert!(rakes[0].center.z > 5.0, "{}", rakes[0].center);
    // None of them with Fascia and Gutters off.
    for (name, value) in [("Fascia", false), ("Gutters", false)] {
        world.set_property(roof, name, Value::Bool(value)).unwrap();
    }
    assert!(blocks(&world, plan, roof, "Rake").is_empty());
    assert!(blocks(&world, plan, roof, "Gutter").is_empty());
}

#[test]
fn a_flat_roof_has_a_parapet_with_coping_and_a_scupper_or_with_none_a_slab_and_fascia() {
    let mut world = World::new();
    let (plan, roof) = house(&mut world, "Flat", &[]);
    // Walls 10 high, the deck 0.5 thick, the parapet 1.5 over it.
    let parapet = blocks(&world, plan, roof, "Parapet");
    assert!(parapet.len() >= 4);
    let (high, low) = span(&parapet);
    assert!(
        (high - 12.0).abs() < 0.01 && (low - 10.0).abs() < 0.01,
        "{high} {low}"
    );
    let (high, low) = span(&blocks(&world, plan, roof, "Coping"));
    assert!((low - 12.0).abs() < 0.01 && high > 12.0, "{high} {low}");
    // The scupper's channel: a floor and two sides.
    assert_eq!(blocks(&world, plan, roof, "Scupper").len(), 3);
    assert_eq!(blocks(&world, plan, roof, "Downspout").len(), 1);
    assert!(blocks(&world, plan, roof, "Fascia").is_empty());
    // The deck's face for a covering is inside the parapet.
    let (faces, _) = surface(&world, plan, roof);
    for face in &faces {
        for c in face.corners {
            assert!(c.x > 0.4 && c.x < 29.6 && c.z > 0.4 && c.z < 19.6, "{c}");
        }
    }
    // Parapet 0: the slab out past the walls with a fascia round it.
    world
        .set_property(roof, "Parapet", Value::Number(0.0))
        .unwrap();
    assert!(blocks(&world, plan, roof, "Parapet").is_empty());
    assert!(!blocks(&world, plan, roof, "Fascia").is_empty());
}

#[test]
fn a_shed_roofs_walls_close_round_their_outside_corners_up_to_the_roof() {
    // The walls filled up to the roof (Gable) used to stop at the walls'
    // middles, leaving a notch half a wall square up each high corner.
    let mut world = World::new();
    let (plan, roof) = house(&mut world, "Shed", &[]);
    let gables = blocks(&world, plan, roof, "Gable");
    // A wedge holds a point inside its box and under its slope, which
    // runs from the top back edge to the bottom front one.
    let filled = |p: Vec3| {
        gables.iter().any(|b| {
            let l = b.rotation.inverse() * (p - b.center) / b.size;
            l.abs().max_element() <= 0.5 && l.y <= l.z
        })
    };
    // Walls 1 thick round 0..30 by 0..20, 10 high; the high side is the
    // back (z 20), its roof's underside some 11 over the walls' tops.
    for x in [-0.25, 30.25] {
        for y in [10.5, 15.0, 20.0] {
            let corner = Vec3::new(x, y, 20.25);
            assert!(filled(corner), "nothing fills {corner}");
        }
    }
    // The high wall's top meets the roof's underside right out to its
    // outside face (the roof climbs 30 degrees from the low wall's
    // outside face, z -0.5), and stops there.
    let under = |z: f32| 10.0 + (z + 0.5) * 30f32.to_radians().tan();
    for x in [0.0, 15.0, 30.0] {
        let z = 20.45;
        let below = Vec3::new(x, under(z) - 0.03, z);
        assert!(filled(below), "nothing fills {below}");
        let above = Vec3::new(x, under(z) + 0.03, z);
        assert!(!filled(above), "a wall pokes through at {above}");
    }
}
