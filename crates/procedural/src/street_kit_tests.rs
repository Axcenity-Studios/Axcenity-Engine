//! The street kit: utility poles at real sizes, the lines that sag
//! between them, and poles laid along a road.

use axcenity_core::{ClassName, InstanceId, Material, Value, Vector3, World};
use glam::DVec3;

use crate::junctions::Cuts;
use crate::paths::PathSettings;
use crate::road_props::{self, PropSettings};
use crate::street_kit::poles::{self, PoleKind};
use crate::street_kit::wires::{self, Wire};
use crate::street_kit::{self, KIT, m};

fn triangles(parts: &[street_kit::Part]) -> usize {
    parts.iter().map(|p| p.body.indices.len() / 3).sum()
}

fn corners(body: &axcenity_mesh_edit::profile::Body) -> impl Iterator<Item = DVec3> + '_ {
    body.positions
        .iter()
        .map(|p| DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2])))
}

#[test]
fn every_kit_piece_is_made_sound_at_its_real_size_within_a_triangle_budget() {
    for piece in KIT {
        let fixture = (piece.build)();
        assert!(!fixture.parts.is_empty(), "{} has no parts", piece.name);
        let tris = triangles(&fixture.parts);
        assert!(
            tris > 10 && tris < 12_000,
            "{}: {tris} triangles",
            piece.name
        );
        for part in &fixture.parts {
            let body = &part.body;
            assert_eq!(body.positions.len(), body.normals.len());
            assert_eq!(body.positions.len(), body.uvs.len());
            assert!(
                body.indices
                    .iter()
                    .all(|&i| (i as usize) < body.positions.len())
            );
            assert!(
                body.positions.iter().flatten().all(|v| v.is_finite()),
                "{} {} has a corner that isn't a number",
                piece.name,
                part.name
            );
        }
        if piece.group != "Utilities" {
            println!("{}: {tris} triangles", piece.name);
            continue;
        }
        // Stands on its foot: nothing above 12 m, nothing more than the
        // bury below the ground, nothing more than 2 m out from the pole.
        let all: Vec<DVec3> = fixture
            .parts
            .iter()
            .flat_map(|p| corners(&p.body))
            .collect();
        let top = all.iter().map(|p| p.y).fold(f64::MIN, f64::max);
        let bottom = all.iter().map(|p| p.y).fold(f64::MAX, f64::min);
        let wide = all
            .iter()
            .map(|p| p.x.abs().max(p.z.abs()))
            .fold(0.0, f64::max);
        assert!(top > m(10.0) && top < m(12.0), "{} top {top}", piece.name);
        assert!(
            bottom >= -poles::POLE_BURY - 1e-6,
            "{} bottom {bottom}",
            piece.name
        );
        assert!(wide < m(1.4), "{} reaches {wide} out", piece.name);
        println!("{}: {tris} triangles", piece.name);
    }
}

#[test]
fn curbside_pieces_stand_on_the_ground_at_their_real_heights() {
    // Each piece's top, in metres, as the real one stands.
    for (name, low, high) in [
        ("BikeRack", 0.9, 0.95),
        ("ParkingMeter", 1.48, 1.54),
        ("DoubleParkingMeter", 1.48, 1.54),
        ("RemovableBollard", 0.9, 0.97),
        ("RuralMailbox", 1.28, 1.33),
        ("GalvanizedRuralMailbox", 1.28, 1.33),
        ("NewspaperBox", 1.18, 1.22),
        ("NewspaperBoxes", 1.18, 1.22),
    ] {
        let piece = KIT.iter().find(|p| p.name == name).unwrap();
        assert_eq!(piece.group, "Curbside");
        let fixture = (piece.build)();
        let all: Vec<DVec3> = fixture
            .parts
            .iter()
            .flat_map(|p| corners(&p.body))
            .collect();
        let top = all.iter().map(|p| p.y).fold(f64::MIN, f64::max);
        let bottom = all.iter().map(|p| p.y).fold(f64::MAX, f64::min);
        assert!(bottom > -1e-6, "{name} goes {bottom} under the ground");
        assert!(top > m(low) && top < m(high), "{name} top {}", top * 0.35);
        // Something solid to bump into, and nothing loose: every part
        // that collides has its pieces.
        assert!(fixture.parts.iter().any(|p| p.collides), "{name}");
        for part in fixture.parts.iter().filter(|p| p.collides) {
            assert!(!part.body.pieces.is_empty(), "{name} {}", part.name);
        }
    }
}

#[test]
fn a_farm_gate_hangs_level_between_its_posts_and_a_cattle_guard_lies_flat_across_the_road() {
    let span = |fixture: &street_kit::Fixture, name: &str| {
        let points: Vec<DVec3> = fixture
            .parts
            .iter()
            .filter(|p| p.name == name)
            .flat_map(|p| corners(&p.body))
            .collect();
        assert!(!points.is_empty(), "no {name}");
        let lo = points.iter().fold(DVec3::MAX, |a, &b| a.min(b));
        let hi = points.iter().fold(DVec3::MIN, |a, &b| a.max(b));
        (lo * 0.35, hi * 0.35)
    };
    for (name, wide) in [("FarmGate", 3.658), ("WideFarmGate", 4.877)] {
        let piece = KIT.iter().find(|p| p.name == name).unwrap();
        assert_eq!(piece.group, "Rural access");
        let gate = (piece.build)();
        // The leaf: 50 in tall, its bottom 0.2 m off the ground, filling
        // the opening but for its hinges' and latch's gaps.
        let (lo, hi) = span(&gate, "FarmGate");
        assert!(
            (hi.y - lo.y - 1.27 - 0.044).abs() < 0.01,
            "{name} {lo} {hi}"
        );
        assert!((lo.y - (0.2 - 0.022)).abs() < 0.005, "{name} {lo}");
        let leaf = hi.x - lo.x;
        assert!(
            leaf > wide - 0.08 && leaf < wide - 0.02,
            "{name} leaf {leaf}"
        );
        assert!(lo.z.abs() < 0.03 && hi.z.abs() < 0.03, "{name} leans");
        // Its posts stand in the ground past each end, taller than it,
        // and are what a car hits.
        let (post_lo, post_hi) = span(&gate, "FarmGatePosts");
        assert!(
            post_lo.y < -0.2 && post_hi.y > hi.y,
            "{name} posts {post_lo} {post_hi}"
        );
        assert!(post_lo.x < lo.x && post_hi.x > hi.x, "{name}");
        let posts = gate
            .parts
            .iter()
            .find(|p| p.name == "FarmGatePosts")
            .unwrap();
        assert!(posts.collides && posts.body.volume() > 0.0, "{name} posts");
        // The chain wraps round the latch post (the leaf's +X end).
        let (chain_lo, chain_hi) = span(&gate, "FarmGateChain");
        assert!(
            chain_lo.x < hi.x && chain_hi.x > post_hi.x - 0.02,
            "{name} chain"
        );
    }
    let guard = (KIT.iter().find(|p| p.name == "CattleGuard").unwrap().build)();
    // The worn rail tops lie level 60 mm up, across a 16 ft road.
    let (lo, hi) = span(&guard, "CattleGuardRailTops");
    assert!(
        (hi.y - 0.06).abs() < 1e-3 && (lo.y - 0.06).abs() < 1e-3,
        "{lo} {hi}"
    );
    assert!((hi.x - lo.x - 4.877).abs() < 0.01);
    // A hoof can't stand across the gaps: more than 4 in between rails,
    // less than a wheel's width.
    let rails = guard
        .parts
        .iter()
        .find(|p| p.name == "CattleGuardRails")
        .unwrap();
    assert!(rails.collides && rails.body.volume() > 0.0);
    let mut tops: Vec<f64> = rails
        .body
        .positions
        .iter()
        .filter(|p| (f64::from(p[1]) * 0.35 - 0.058).abs() < 1e-3)
        .map(|p| f64::from(p[2]) * 0.35)
        .collect();
    tops.sort_by(f64::total_cmp);
    tops.dedup_by(|a, b| (*a - *b).abs() < 0.002);
    let widest = tops.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
    assert!(widest > 0.1 && widest < 0.15, "gap {widest} in {tops:?}");
    // Gravel lips ramp up to both ends, from the ground to the rails'
    // tops, so it doesn't stand up like a mat.
    let (lip_lo, lip_hi) = span(&guard, "CattleGuardLips");
    assert!(lip_hi.y > 0.05 && lip_hi.y < 0.06, "lip {lip_hi}");
    assert!(lip_lo.z < -1.6 && lip_hi.z > 1.6, "lips {lip_lo} {lip_hi}");
    // Its wings stand past the road's edges, 1.3 m tall, painted.
    let (wing_lo, wing_hi) = span(&guard, "CattleGuardWings");
    assert!(wing_lo.x < -4.877 / 2.0 - 1.0 && wing_hi.x > 4.877 / 2.0 + 1.0);
    assert!((wing_hi.y - 1.32).abs() < 0.02, "wings {wing_hi}");
}

#[test]
fn a_pole_faces_out_and_collides_as_its_shaft() {
    for kind in [PoleKind::Wood, PoleKind::Concrete] {
        let pole = poles::pole(kind, true);
        let shaft = pole
            .parts
            .iter()
            .find(|p| p.name == "UtilityPoles")
            .unwrap();
        assert!(shaft.collides);
        assert!(shaft.body.volume() > 0.0, "{kind:?} pole is inside out");
        assert_eq!(shaft.body.pieces.len(), 1);
        let can = pole
            .parts
            .iter()
            .find(|p| p.name == "UtilityTransformers")
            .expect("a transformer");
        assert!(
            can.body.volume() > 0.0,
            "{kind:?} transformer is inside out"
        );
        // It hangs toward -X, below the arm.
        let x = corners(&can.body).map(|p| p.x).fold(f64::MIN, f64::max);
        assert!(x < 0.0);
        assert!(
            !poles::pole(kind, false)
                .parts
                .iter()
                .any(|p| p.name == "UtilityTransformers")
        );
    }
}

#[test]
fn a_poles_lines_run_from_the_arm_down_to_the_phone_lines_at_real_heights() {
    for kind in [PoleKind::Wood, PoleKind::Concrete] {
        let pole = poles::pole(kind, false);
        let kinds: Vec<Wire> = pole.points.iter().map(|p| p.wire).collect();
        assert_eq!(
            kinds,
            [
                Wire::Primary,
                Wire::Primary,
                Wire::Primary,
                Wire::Neutral,
                Wire::Secondary,
                Wire::Secondary,
                Wire::Secondary,
                Wire::Telecom,
                Wire::Telecom,
            ]
        );
        let height = |w: Wire| {
            pole.points
                .iter()
                .filter(|p| p.wire == w)
                .map(|p| p.at.y)
                .fold(f64::MAX, f64::min)
        };
        // Primaries about 10 m up, the phone lines at 5.4 m or more (the
        // clearance over a road), each kind below the one before.
        assert!(height(Wire::Primary) > m(9.5));
        assert!(height(Wire::Primary) > height(Wire::Neutral) + m(0.8));
        assert!(height(Wire::Neutral) > height(Wire::Secondary));
        assert!(height(Wire::Secondary) > height(Wire::Telecom) + m(1.5));
        assert!(height(Wire::Telecom) > m(5.4));
        // The primaries are spread across the arm, clear of the pole.
        let xs: Vec<f64> = pole.points[..3].iter().map(|p| p.at.x).collect();
        assert!(xs.iter().all(|x| x.abs() > m(0.3)));
        // The low lines run beside the pole, not through it.
        assert!(pole.points[3..].iter().all(|p| p.at.x > m(0.15)));
    }
}

#[test]
fn a_line_sags_by_its_share_of_the_span_and_meets_both_ends() {
    let a = DVec3::new(0.0, 30.0, 0.0);
    let b = DVec3::new(115.0, 30.0, 0.0);
    let points = wires::span_points(a, b, 0.02);
    assert!(points.first().unwrap().distance(a) < 1e-3);
    assert!(points.last().unwrap().distance(b) < 1e-3);
    let lowest = points.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    let sag = 30.0 - lowest;
    assert!((sag - 2.3).abs() < 0.25, "sagged {sag}");
    // Lowest in the middle, never above the ends.
    assert!(points.iter().all(|p| p.y <= 30.0 + 1e-3));
    // Between poles at two heights it still sags below the lower end's
    // line somewhere and climbs to the higher.
    let high = DVec3::new(115.0, 40.0, 0.0);
    let climbing = wires::span_points(a, high, 0.02);
    assert!(climbing.last().unwrap().distance(high) < 1e-3);
    assert!(climbing.windows(2).all(|w| w[0].distance(w[1]) < m(2.6)));
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

fn road(world: &mut World, poles: &str, sides: &str) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for x in [-300.0, 300.0] {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, 5.0, 0.0)),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    set(world, path, "Width", Value::Number(20.0));
    set(
        world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
    set(
        world,
        path,
        "UtilityPoles",
        item("TerrainPathUtilityPoles", poles),
    );
    set(
        world,
        path,
        "UtilityPoleSides",
        item("TerrainPathSides", sides),
    );
    path
}

fn laid(world: &World, path: InstanceId, line: &[DVec3]) -> Vec<crate::roads::Piece> {
    let instance = world.get(path).unwrap();
    let (settings, props) = (
        PathSettings::of(instance).unwrap(),
        PropSettings::of(instance).unwrap(),
    );
    road_props::pieces(&settings, &props, line, false, &Cuts::default(), |_| {
        Some(5.0)
    })
    .unwrap()
}

fn straight() -> Vec<DVec3> {
    (0..=600)
        .map(|k| DVec3::new(-300.0 + k as f64, 5.0, 0.0))
        .collect()
}

#[test]
fn utility_poles_are_off_until_a_road_asks_for_them() {
    let mut world = World::new();
    let path = road(&mut world, "None", "Right");
    let pieces = laid(&world, path, &straight());
    assert!(pieces.iter().all(|p| !p.name.starts_with("Utility")));
}

#[test]
fn a_road_strings_poles_at_their_spacing_along_its_right_side_with_lines_and_guys() {
    let mut world = World::new();
    let path = road(&mut world, "Wood", "Right");
    let line = straight();
    let pieces = laid(&world, path, &line);
    let piece = |name: &str| pieces.iter().find(|p| p.name == name);
    let shafts = piece("UtilityPoles").expect("poles");
    // One collision piece per pole: 600 units at 115 apart.
    let count = shafts.body.pieces.len();
    assert_eq!(count, 5, "{count} poles");
    // All on the right (+Z, going along +X), past the asphalt's edge.
    let zs: Vec<f64> = corners(&shafts.body).map(|p| p.z).collect();
    assert!(zs.iter().all(|&z| z > 10.0 + m(1.0) && z < 20.0), "{zs:?}");
    // Lines hang from pole to pole, and the two ends are guyed.
    let lines = piece("UtilityLines").expect("lines");
    let span_x = corners(&lines.body).map(|p| p.x).fold(f64::MIN, f64::max)
        - corners(&lines.body).map(|p| p.x).fold(f64::MAX, f64::min);
    assert!(span_x > 115.0 * 3.5, "lines span {span_x}");
    assert!(piece("UtilityCables").is_some());
    let guards = piece("UtilityGuyGuards").expect("guy guards at the ends");
    assert!(guards.body.volume() > 0.0);
    // The same road always comes out the same.
    let again = laid(&world, path, &line);
    assert_eq!(pieces.len(), again.len());
    for (a, b) in pieces.iter().zip(&again) {
        assert_eq!(a.body.positions, b.body.positions);
    }
    // Their reach is counted, so a raised road's shelf holds their feet.
    let props = PropSettings::of(world.get(path).unwrap()).unwrap();
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    assert!(road_props::reach(&settings, &props, 0) > 10.0 + m(1.0));
    assert_eq!(road_props::reach(&settings, &props, 1), 0.0);
}

#[test]
fn both_sides_take_turns_and_concrete_poles_are_concrete() {
    let mut world = World::new();
    let path = road(&mut world, "Concrete", "Both");
    let pieces = laid(&world, path, &straight());
    let shafts = pieces.iter().find(|p| p.name == "UtilityPoles").unwrap();
    assert_eq!(shafts.material, axcenity_core::Material::Concrete);
    let (right, left): (Vec<DVec3>, Vec<DVec3>) = corners(&shafts.body).partition(|p| p.z > 0.0);
    assert!(!right.is_empty() && !left.is_empty());
    // The left's poles stand between the right's.
    let first = |side: &[DVec3]| side.iter().map(|p| p.x).fold(f64::MAX, f64::min);
    assert!(
        (first(&left) - first(&right)).abs() > 40.0,
        "{} {}",
        first(&left),
        first(&right)
    );
}

/// A colour's brightness, its channels' mean.
fn bright(color: axcenity_core::Color3) -> f32 {
    (color.r + color.g + color.b) / 3.0
}

#[test]
fn a_wooden_pole_is_tar_dark_at_its_foot_weathered_up_high_and_checked() {
    let pole = poles::pole(PoleKind::Wood, false);
    let part = |name: &str| {
        pole.parts
            .iter()
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("no {name}"))
    };
    let (foot, soak, shaft, top) = (
        part("UtilityPoleFeet"),
        part("UtilityPoleSoak1"),
        part("UtilityPoles"),
        part("UtilityPoleTops"),
    );
    // Mid brown, not near black: Wood's grain map darkens it a fifth more.
    assert!(bright(shaft.color) > 0.4, "{:?}", shaft.color);
    assert!(
        shaft.color.r > shaft.color.b + 0.15,
        "brown: {:?}",
        shaft.color
    );
    assert!(bright(foot.color) < bright(soak.color));
    assert!(bright(soak.color) < bright(shaft.color));
    // Weathered: lighter and greyer (bluer for its red) than the brown.
    assert!(top.color.b / top.color.r > shaft.color.b / shaft.color.r);
    // The skins stand a hair out of the pole, round it, at their heights.
    let foot_top = corners(&foot.body).map(|p| p.y).fold(f64::MIN, f64::max);
    assert!((foot_top - m(0.7)).abs() < 1e-6, "{foot_top}");
    // Fading up in steps: each band lighter than the one under it.
    let soaks: Vec<f32> = (1..=4)
        .map(|k| bright(part(&format!("UtilityPoleSoak{k}")).color))
        .collect();
    assert!(soaks.windows(2).all(|w| w[0] < w[1]), "{soaks:?}");
    assert!(soaks[3] < bright(shaft.color));
    let top_low = corners(&top.body).map(|p| p.y).fold(f64::MAX, f64::min);
    assert!(top_low > m(5.0), "the weathering starts high up: {top_low}");
    // Its checks: thin strips up its sides, just outside the pole, and
    // none of them inside out (their faces look out from the pole).
    let checks = part("UtilityPoleChecks");
    assert!(triangles(std::slice::from_ref(checks)) >= 9 * 10 * 2);
    let positions = &checks.body.positions;
    for triangle in checks.body.indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|k| {
            let p = positions[triangle[k] as usize];
            DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]))
        });
        let facing = (b - a).cross(c - a);
        let out = DVec3::new(a.x, 0.0, a.z);
        assert!(facing.dot(out) >= 0.0, "a check faces into the pole");
    }
    for p in corners(&checks.body) {
        let from_axis = p.x.hypot(p.z);
        assert!(from_axis > m(0.1) && from_axis < m(0.17), "{from_axis}");
        assert!(p.y > 0.0 && p.y < m(9.0));
    }
}

#[test]
fn wires_are_marked_for_the_renderer_and_nothing_else_is() {
    for piece in KIT {
        for part in (piece.build)().parts {
            let look = part.look();
            let expected = match part.name {
                "UtilityLines" => wires::LINE_RADIUS as f32,
                "UtilityCables" => wires::TELECOM_RADIUS as f32,
                "UtilityGuys" => wires::GUY_RADIUS as f32,
                _ => 0.0,
            };
            assert_eq!(look.wire_radius, expected, "{} {}", piece.name, part.name);
        }
    }
    // Every line's tube is at least as thick as its mark says (the
    // renderer only spreads a tube thinner than a pixel; a tube thinner
    // than its mark would be drawn too fat far away).
    for wire in [Wire::Primary, Wire::Neutral, Wire::Secondary, Wire::Telecom] {
        let name = if wire == Wire::Telecom {
            "UtilityCables"
        } else {
            "UtilityLines"
        };
        assert!(wire.radius() as f32 >= wires::radius_of(name));
    }
}

#[test]
fn a_point_names_its_line() {
    assert_eq!(Wire::of_point("Primary2"), Some(Wire::Primary));
    assert_eq!(Wire::of_point("Neutral"), Some(Wire::Neutral));
    assert_eq!(Wire::of_point("Secondary1"), Some(Wire::Secondary));
    assert_eq!(Wire::of_point("Telecom3"), Some(Wire::Telecom));
    assert_eq!(Wire::of_point("PrimaryArm"), None);
    assert_eq!(Wire::of_point("Guy"), None);
}

fn kit_assets() -> axcenity_assets::Assets {
    axcenity_assets::Assets::new(std::env::temp_dir())
}

/// A StreetFixture standing in the Workspace with its class's defaults
/// but for `piece` and `position`.
fn standing(world: &mut World, piece: &str, position: Vector3) -> InstanceId {
    let id = world.create(ClassName::StreetFixture).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Piece", Value::String(piece.to_owned()));
    set(world, id, "Position", Value::Vector3(position));
    id
}

fn made_named(world: &World, id: InstanceId, name: &str) -> Option<InstanceId> {
    axcenity_core::spline::made_children(world, id)
        .into_iter()
        .find(|&child| world.get(child).is_some_and(|c| c.name() == name))
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vector3 {
    world
        .get(id)
        .and_then(|i| i.property(name))
        .and_then(Value::as_vector3)
        .unwrap()
}

#[test]
fn a_new_street_fixtures_box_is_a_wooden_poles_with_its_foot_buried_at_the_ground() {
    let model = street_kit::make("WoodUtilityPole")
        .unwrap()
        .model()
        .unwrap();
    let defaults = ClassName::StreetFixture.default_properties();
    let default = |name| {
        defaults
            .iter()
            .find(|(n, _)| *n == name)
            .and_then(|(_, v)| v.as_vector3())
            .unwrap()
    };
    let (size, position) = (default("Size"), default("Position"));
    let size = [size.x, size.y, size.z];
    let position = [position.x, position.y, position.z];
    for axis in 0..3 {
        assert!(
            (size[axis] - model.size[axis]).abs() < 0.05,
            "default Size {size:?}, the pole's box {:?}",
            model.size
        );
        // Standing at the origin: its box's middle is where the pole's is
        // over its foot.
        assert!(
            (position[axis] - model.center[axis]).abs() < 0.05,
            "default Position {position:?}, the pole's middle {:?}",
            model.center
        );
    }
    // Its foot is buried: the box reaches below the ground.
    assert!(position[1] - size[1] / 2.0 < -1.0);
}

#[test]
fn a_street_fixture_fills_its_box_and_strings_lines_that_follow_either_pole() {
    let assets = kit_assets();
    let mut world = World::new();
    let first = standing(&mut world, "WoodUtilityPole", Vector3::new(0.0, 14.0, 0.0));
    let second = standing(
        &mut world,
        "WoodUtilityPole",
        Vector3::new(0.0, 14.0, 100.0),
    );
    let mut generators = crate::Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    // On its own: the pole and no lines.
    let pole = made_named(&world, first, "WoodUtilityPole").unwrap();
    assert_eq!(vector(&world, pole, "Size"), vector(&world, first, "Size"));
    assert_eq!(
        vector(&world, pole, "Position"),
        vector(&world, first, "Position")
    );
    assert!(made_named(&world, first, "Lines").is_none());

    set(&mut world, first, "LinesTo", Value::Instance(Some(second)));
    generators.update(&mut world, &assets);
    let lines = made_named(&world, first, "Lines").expect("lines to the second pole");
    let reach = |world: &World| {
        let lines = lines_of(world, first);
        let (at, size) = (
            vector(world, lines, "Position"),
            vector(world, lines, "Size"),
        );
        (
            at.z - size.z / 2.0,
            at.z + size.z / 2.0,
            at.y + size.y / 2.0,
        )
    };
    let (near, far, top) = reach(&world);
    // From one crossarm to the other, along Z, at about the arm's height.
    assert!(
        near.abs() < 1.0 && (far - 100.0).abs() < 1.0,
        "{near} to {far}"
    );
    assert!(top > 25.0 && top < 32.0, "top {top}");
    assert_eq!(
        world.get(lines).and_then(|l| l.property("CanCollide")),
        Some(&Value::Bool(false))
    );

    // Moving the far pole (which has no lines of its own) strings them again.
    set(
        &mut world,
        second,
        "Position",
        Value::Vector3(Vector3::new(0.0, 14.0, 140.0)),
    );
    generators.update(&mut world, &assets);
    let (_, far, _) = reach(&world);
    assert!((far - 140.0).abs() < 1.0, "the lines reach {far}");
    // And the near one too.
    set(
        &mut world,
        first,
        "Position",
        Value::Vector3(Vector3::new(0.0, 14.0, 20.0)),
    );
    generators.update(&mut world, &assets);
    let (near, _, _) = reach(&world);
    assert!((near - 20.0).abs() < 1.0, "the lines start at {near}");

    // Deleting the far pole takes the lines down with it.
    world.destroy(second).unwrap();
    generators.update(&mut world, &assets);
    assert!(made_named(&world, first, "Lines").is_none());
}

#[test]
fn standing_poles_are_guyed_at_the_ends_of_their_line_and_where_it_turns() {
    let assets = kit_assets();
    let mut world = World::new();
    let pole = |world: &mut World, x: f32, z: f32| {
        standing(world, "WoodUtilityPole", Vector3::new(x, 14.0, z))
    };
    let (a, b, c) = (
        pole(&mut world, 0.0, 0.0),
        pole(&mut world, 0.0, 100.0),
        pole(&mut world, 0.0, 200.0),
    );
    set(&mut world, b, "LinesTo", Value::Instance(Some(a)));
    set(&mut world, c, "LinesTo", Value::Instance(Some(b)));
    let mut generators = crate::Generators::default();
    generators.update(&mut world, &assets);
    let guy = |world: &World, id| made_named(world, id, "Guy");
    // A straight line: guyed at its two ends, pulling back against it.
    let (ga, gc) = (guy(&world, a).expect("a"), guy(&world, c).expect("c"));
    assert!(guy(&world, b).is_none(), "the middle of a straight line");
    let low = |world: &World, id| {
        let (at, size) = (vector(world, id, "Position"), vector(world, id, "Size"));
        (
            at.z - size.z / 2.0,
            at.z + size.z / 2.0,
            at.y - size.y / 2.0,
        )
    };
    let (from, _, bottom) = low(&world, ga);
    assert!(from < -5.0, "the first pole's guy reaches back to {from}");
    // Its anchor rod in the ground at the foot's level.
    assert!(
        bottom > -3.0 && bottom < 0.0,
        "its anchor in the ground, {bottom}"
    );
    let (_, to, _) = low(&world, gc);
    assert!(to > 205.0, "the last pole's guy reaches on to {to}");
    assert_eq!(
        world.get(ga).and_then(|g| g.property("CanCollide")),
        Some(&Value::Bool(false))
    );
    // The line turns a corner at the middle pole: moving the last one
    // guys it there.
    set(
        &mut world,
        c,
        "Position",
        Value::Vector3(Vector3::new(100.0, 14.0, 100.0)),
    );
    generators.update(&mut world, &assets);
    assert!(guy(&world, b).is_some(), "a corner is guyed");
    // The last pole taken out of the line: the middle one is its end now,
    // and a pole strung to nothing isn't guyed.
    set(&mut world, c, "LinesTo", Value::Instance(None));
    generators.update(&mut world, &assets);
    assert!(guy(&world, b).is_some());
    assert!(guy(&world, c).is_none(), "a pole on its own");
}

fn lines_of(world: &World, fixture: InstanceId) -> InstanceId {
    made_named(world, fixture, "Lines").unwrap()
}

#[test]
fn a_street_fixture_names_a_piece_the_kit_doesnt_have() {
    let assets = kit_assets();
    let mut world = World::new();
    let id = standing(&mut world, "FlyingCar", Vector3::new(0.0, 0.0, 0.0));
    let problems = crate::Generators::default().update(&mut world, &assets);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("FlyingCar"));
    assert!(axcenity_core::spline::made_children(&world, id).is_empty());
}

#[test]
fn a_lot_light_shines_down_from_both_heads_wherever_it_stands() {
    let assets = kit_assets();
    let mut world = World::new();
    let model = street_kit::make("LotLight").unwrap().model().unwrap();
    let id = standing(
        &mut world,
        "LotLight",
        Vector3::new(40.0, model.center[1], 10.0),
    );
    let [w, h, d] = model.size;
    set(
        &mut world,
        id,
        "Size",
        Value::Vector3(Vector3::new(w, h, d)),
    );
    set(
        &mut world,
        id,
        "Orientation",
        Value::Vector3(Vector3::new(0.0, 90.0, 0.0)),
    );
    let problems = crate::Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let lights: Vec<_> = axcenity_core::spline::made_children(&world, id)
        .into_iter()
        .filter(|&c| world.get(c).unwrap().class() == ClassName::SpotLight)
        .collect();
    assert_eq!(lights.len(), 2);
    let mut spots = Vec::new();
    for light in lights {
        let at = vector(&world, light, "Position");
        let toward = vector(&world, light, "Direction");
        // Under its head 8 m up, shining down.
        assert!(
            (at.y * 0.35 - 8.05).abs() < 0.1,
            "a light {:.2} m up",
            at.y * 0.35
        );
        assert!(toward.y < -0.9, "shines {toward:?}");
        spots.push(DVec3::new(at.x.into(), 0.0, at.z.into()));
    }
    // Turned a quarter, its arms reach along Z: the heads straddle the
    // pole there, 2 m apart.
    let mid = (spots[0] + spots[1]) / 2.0;
    assert!(
        (mid - DVec3::new(40.0, 0.0, 10.0)).length() < 0.2,
        "{mid:?}"
    );
    let apart = (spots[0] - spots[1]) * 0.35;
    assert!(
        apart.x.abs() < 0.05 && (apart.z.abs() - 2.06).abs() < 0.1,
        "{apart:?}"
    );
}

/// The box round every corner of a fixture's parts, in metres.
fn metres_box(fixture: &street_kit::Fixture) -> (DVec3, DVec3) {
    let mut low = DVec3::splat(f64::MAX);
    let mut high = DVec3::splat(f64::MIN);
    for part in &fixture.parts {
        for p in corners(&part.body) {
            low = low.min(p);
            high = high.max(p);
        }
    }
    (low * 0.35, high * 0.35)
}

#[test]
fn utility_boxes_stand_at_their_real_sizes_on_the_ground() {
    // (piece, width, depth, height above the ground, deepest below), m.
    for (name, w, d, h, below) in [
        ("PadMountTransformer", 2.1, 1.8, 1.45, 0.1),
        ("TelecomPedestal", 0.32, 0.30, 1.0, 0.15),
        ("SpliceBox", 0.48, 0.48, 0.3, 0.08),
        ("FiberHandhole", 0.95, 0.62, 0.02, 0.1),
    ] {
        let fixture = street_kit::make(name).unwrap();
        let (low, high) = metres_box(&fixture);
        let size = high - low;
        let near = |got: f64, want: f64| (got - want).abs() <= want.max(0.1) * 0.12;
        assert!(near(size.x, w), "{name} is {:.2} m wide", size.x);
        assert!(near(size.z, d), "{name} is {:.2} m deep", size.z);
        assert!(near(high.y, h), "{name} stands {:.2} m tall", high.y);
        assert!(
            (low.y + below).abs() < 0.01,
            "{name} reaches {:.2} m down",
            low.y
        );
        // Its body collides, as one or more convex pieces.
        assert!(
            fixture
                .parts
                .iter()
                .any(|p| p.collides && !p.body.pieces.is_empty()),
            "{name} has nothing to bump into"
        );
        assert!(fixture.model().is_some());
    }
}

#[test]
fn a_bus_stops_pieces_stand_at_their_real_sizes() {
    // (piece, width, depth, height above the ground, deepest below), m.
    for (name, w, d, h, below) in [
        ("BusShelter", 4.7, 1.78, 2.46, 0.0),
        ("BusStopSign", 0.64, 0.12, 3.05, 0.6),
        ("ArrivalSign", 0.95, 0.5, 3.75, 0.5),
        ("BusStopPad", 6.0, 3.0, 0.02, 0.13),
        ("LitterBin", 0.61, 0.61, 0.95, 0.0),
    ] {
        let fixture = street_kit::make(name).unwrap();
        let (low, high) = metres_box(&fixture);
        let size = high - low;
        let near = |got: f64, want: f64| (got - want).abs() <= want.max(0.1) * 0.12;
        assert!(near(size.x, w), "{name} is {:.2} m wide", size.x);
        assert!(near(size.z, d), "{name} is {:.2} m deep", size.z);
        assert!(near(high.y, h), "{name} stands {:.2} m tall", high.y);
        assert!(
            (low.y + below).abs() < 0.01,
            "{name} reaches {:.2} m down",
            low.y
        );
        assert!(
            fixture
                .parts
                .iter()
                .any(|p| p.collides && !p.body.pieces.is_empty()),
            "{name} has nothing to bump into"
        );
        assert!(fixture.model().is_some());
    }
}

#[test]
fn a_bus_shelter_is_open_to_the_street_with_its_bench_inside() {
    let fixture = street_kit::make("BusShelter").unwrap();
    let part = |name: &str| {
        fixture
            .parts
            .iter()
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("no {name}"))
    };
    // Its walls are glass, its map case lit.
    assert_eq!(part("ShelterGlass").material, Material::Glass);
    assert_eq!(part("ShelterPosters").material, Material::Neon);
    // No wall glass across the front: below the roof, every pane is in
    // the back half or at an end.
    let glass = &part("ShelterGlass").body;
    for p in corners(glass) {
        let p = p * 0.35;
        if p.y < 2.2 {
            assert!(
                p.z > 0.6 || p.x.abs() > 2.2,
                "glass at {p:.2} closes the front"
            );
        }
    }
    // The seat is 0.45 m up, inside under the roof.
    let bench = corners(&part("ShelterBench").body)
        .map(|p| p * 0.35)
        .collect::<Vec<_>>();
    let top = bench.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!((top - 0.45).abs() < 0.01, "the seat is {top:.2} m up");
    assert!(bench.iter().all(|p| p.z.abs() < 0.75 && p.x.abs() < 2.2));
}

#[test]
fn transit_signs_face_the_street() {
    // The arrival sign's lights and the timetable case's print are on
    // faces looking toward -Z, in front of their poles.
    for (name, part) in [
        ("ArrivalSign", "ArrivalSignLights"),
        ("BusStopSign", "BusStopPrint"),
    ] {
        let fixture = street_kit::make(name).unwrap();
        let body = &fixture.parts.iter().find(|p| p.name == part).unwrap().body;
        assert!(
            corners(body).all(|p| p.z * 0.35 < -0.03),
            "{name}'s {part} isn't on the street side"
        );
    }
}

#[test]
fn parking_pieces_stand_at_their_real_sizes() {
    // (piece, width, depth, height above the ground, deepest below), m.
    for (name, w, d, h, below) in [
        ("WheelStop", 1.83, 0.23, 0.13, 0.0),
        ("CartCorral", 1.55, 4.1, 1.02, 0.0),
        ("PayStation", 0.42, 0.33, 1.67, 0.0),
        ("EvCharger", 0.7, 0.56, 1.51, 0.1),
        ("LotLight", 2.68, 0.56, 8.25, 0.3),
        ("SpeedHump", 3.6, 3.7, 0.08, 0.005),
        ("SpeedTable", 3.6, 6.7, 0.08, 0.005),
        ("ClearanceBar", 4.1, 0.3, 3.12, 0.0),
        ("PipeGuard", 0.17, 0.17, 1.12, 0.9),
    ] {
        let fixture = street_kit::make(name).unwrap();
        let (low, high) = metres_box(&fixture);
        let size = high - low;
        let near = |got: f64, want: f64| (got - want).abs() <= want.max(0.1) * 0.12;
        assert!(near(size.x, w), "{name} is {:.2} m wide", size.x);
        assert!(near(size.z, d), "{name} is {:.2} m deep", size.z);
        assert!(near(high.y, h), "{name} stands {:.2} m tall", high.y);
        assert!(
            (low.y + below).abs() < 0.01,
            "{name} reaches {:.2} m down",
            low.y
        );
        assert!(
            fixture
                .parts
                .iter()
                .any(|p| p.collides && !p.body.pieces.is_empty()),
            "{name} has nothing to bump into"
        );
        assert!(fixture.model().is_some());
    }
}

#[test]
fn a_speed_hump_faces_up_with_its_paint_on_top() {
    for name in ["SpeedHump", "SpeedTable"] {
        let fixture = street_kit::make(name).unwrap();
        for part in &fixture.parts {
            // Every corner of its sheets and paint faces up, the way
            // tyres meet it.
            assert!(
                part.body.normals.iter().all(|n| n[1] > 0.5),
                "{name}'s {} faces down somewhere",
                part.name
            );
        }
        // Over its crest it is 80 mm up and the paint sits just above.
        let crest = |part: &str| {
            let body = &fixture.parts.iter().find(|p| p.name == part).unwrap().body;
            corners(body)
                .filter(|p| p.x.abs() * 0.35 < 1.0)
                .map(|p| p.y * 0.35)
                .fold(f64::MIN, f64::max)
        };
        let (top, paint) = (crest("SpeedHumps"), crest("SpeedHumpLines"));
        assert!((top - 0.075).abs() < 0.006, "{name} rises {top:.3} m");
        assert!(
            paint > top && paint < top + 0.01,
            "{name}'s line at {paint:.3}"
        );
    }
}

#[test]
fn a_clearance_bars_board_hangs_at_the_height_it_says() {
    let fixture = street_kit::make("ClearanceBar").unwrap();
    let steel = &fixture
        .parts
        .iter()
        .find(|p| p.name == "ClearanceBars")
        .unwrap()
        .body;
    // The lowest steel between the posts is the board's foot, at 2.1 m.
    let foot = corners(steel)
        .filter(|p| p.x.abs() * 0.35 < 1.5)
        .map(|p| p.y * 0.35)
        .fold(f64::MAX, f64::min);
    assert!(
        (foot - 2.1).abs() < 0.005,
        "the board's foot is {foot:.3} m up"
    );
}

#[test]
fn railroad_crossing_pieces_stand_at_their_real_sizes() {
    // (piece, width, depth, height above the ground, deepest below), m.
    for (name, w, d, h, below) in [
        ("RailCrossing", 10.32, 6.82, 0.214, 0.148),
        ("CrossingSignal", 1.4, 0.77, 6.7, 0.6),
        ("CrossingSignalGateDown", 6.5, 0.77, 4.71, 0.6),
        ("RelayBungalow", 3.1, 2.38, 2.6, 0.2),
    ] {
        let fixture = street_kit::make(name).unwrap();
        let (low, high) = metres_box(&fixture);
        let size = high - low;
        let near = |got: f64, want: f64| (got - want).abs() <= want.max(0.1) * 0.12;
        assert!(near(size.x, w), "{name} is {:.2} m wide", size.x);
        assert!(near(size.z, d), "{name} is {:.2} m deep", size.z);
        assert!(near(high.y, h), "{name} stands {:.2} m tall", high.y);
        assert!(
            (low.y + below).abs() < 0.01,
            "{name} reaches {:.2} m down",
            low.y
        );
        assert!(
            fixture
                .parts
                .iter()
                .any(|p| p.collides && !p.body.pieces.is_empty()),
            "{name} has nothing to bump into"
        );
        assert!(fixture.model().is_some());
    }
}

#[test]
fn a_crossings_rails_are_standard_gauge_and_level_with_its_panels() {
    let fixture = street_kit::make("RailCrossing").unwrap();
    let body = |name: &str| {
        corners(&fixture.parts.iter().find(|p| p.name == name).unwrap().body)
            .map(|p| p * 0.35)
            .collect::<Vec<_>>()
    };
    let heads = body("CrossingRailHeads");
    let top = heads.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    let panels = body("CrossingPanels")
        .iter()
        .map(|p| p.y)
        .fold(f64::MIN, f64::max);
    assert!(
        (top - panels).abs() < 0.002,
        "rails {top:.3}, panels {panels:.3}"
    );
    // The rails' inner faces (the steel, not only the polished head) are
    // 1,435 mm apart.
    let steel = body("CrossingRails");
    let inner = steel
        .iter()
        .filter(|p| p.y > top - 0.03)
        .map(|p| p.z.abs())
        .fold(f64::MAX, f64::min);
    assert!(
        (2.0 * inner - 1.435).abs() < 0.003,
        "gauge {:.3} m",
        2.0 * inner
    );
}

#[test]
fn a_crossing_gate_reaches_across_the_road_when_down_and_stands_up_when_raised() {
    let arm = |name: &str| {
        let fixture = street_kit::make(name).unwrap();
        let mut low = DVec3::splat(f64::MAX);
        let mut high = DVec3::splat(f64::MIN);
        for part in fixture
            .parts
            .iter()
            .filter(|p| p.name.starts_with("CrossingGate"))
        {
            for p in corners(&part.body) {
                low = low.min(p * 0.35);
                high = high.max(p * 0.35);
            }
        }
        let lit = fixture.parts.iter().any(|p| p.material == Material::Neon);
        (low, high, lit)
    };
    let (low, high, lit) = arm("CrossingSignalGateDown");
    assert!(
        high.x > 5.5 && low.x > -0.7,
        "down, it spans {low:.2} to {high:.2}"
    );
    assert!(
        high.y < 1.4 && low.y > 0.3,
        "down, it's {:.2}-{:.2} m up",
        low.y,
        high.y
    );
    assert!(lit, "its lamps are lit when the gate is down");
    let (low, high, lit) = arm("CrossingSignal");
    assert!(high.y > 6.5 && high.x < 0.5, "up, it reaches {high:.2}");
    assert!(
        low.y > 0.25,
        "its counterweight stays off the ground: {:.2}",
        low.y
    );
    assert!(!lit, "its lamps are dark with the gate up");
}

#[test]
fn a_crossing_signals_crossbuck_is_the_road_signs_own_face_on_the_mast() {
    for name in ["CrossingSignal", "CrossingSignalGateDown"] {
        let fixture = street_kit::make(name).unwrap();
        let faces: Vec<_> = fixture
            .parts
            .iter()
            .filter(|p| street_kit::railroad::CROSSBUCK_BLADES.contains(&p.name))
            .collect();
        // RAILROAD and CROSSING, each its own printed blade.
        assert_eq!(faces.len(), 2, "{name}: two blades");
        for part in &faces {
            let look = part.look();
            assert!(look.base_color_texture.is_some(), "{name}: printed");
            assert_eq!(look.retroreflection, 1.0, "{name}: sheeting");
            let (mut low, mut high) = (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN));
            for p in corners(&part.body) {
                low = low.min(p * 0.35);
                high = high.max(p * 0.35);
            }
            // Crossed square, 1.22 m blades: 0.98 m across each way.
            assert!(
                (high.x - low.x - 1.02).abs() < 0.05 && (high.y - low.y - 1.02).abs() < 0.05,
                "{name}: a blade spans {low:.2} to {high:.2}"
            );
            assert!(
                (low.y + high.y) / 2.0 > 3.9 && (low.y + high.y) / 2.0 < 4.2,
                "{name}: crossed at {:.2} m up",
                (low.y + high.y) / 2.0
            );
            // In front of the mast, facing the road.
            assert!(high.z < -0.06, "{name}: in front of the mast at {high:.3}");
            let n = part.body.normals[0];
            assert!(n[2] < -0.99, "{name}: faces -Z ({n:?})");
        }
        assert!(
            fixture.parts.iter().any(|p| p.name == "CrossbuckBacks"),
            "{name}: aluminium backs"
        );
    }
}

#[test]
fn a_pad_mount_is_green_with_a_yellow_label_on_its_front() {
    let fixture = street_kit::make("PadMountTransformer").unwrap();
    let cabinet = fixture
        .parts
        .iter()
        .find(|p| p.name == "PadMountCabinets")
        .unwrap();
    let c = cabinet.color;
    assert!(c.g > c.r && c.g > c.b, "{c:?}");
    let label = fixture
        .parts
        .iter()
        .find(|p| p.name == "StreetKitLabels")
        .unwrap();
    // On the front (toward -Z): within the lid's overhang of the front.
    let front = corners(&cabinet.body).map(|p| p.z).fold(f64::MAX, f64::min);
    assert!(
        corners(&label.body).all(|p| p.z < 0.0 && p.z > front && p.z < front + m(0.04)),
        "front {front}"
    );
}

#[test]
fn a_hydrant_its_marker_and_a_valve_lid_stand_at_their_real_sizes() {
    // (piece, width, depth, height above the ground, deepest below), m.
    for (name, w, d, h, below) in [
        ("FireHydrant", 0.45, 0.38, 0.9, 0.15),
        ("HydrantMarker", 0.11, 0.1, 0.018, 0.008),
        ("ValveLid", 0.275, 0.275, 0.009, 0.06),
    ] {
        let fixture = street_kit::make(name).unwrap();
        let (low, high) = metres_box(&fixture);
        let size = high - low;
        let near = |got: f64, want: f64| (got - want).abs() <= want.max(0.05) * 0.15;
        assert!(near(size.x, w), "{name} is {:.3} m wide", size.x);
        assert!(near(size.z, d), "{name} is {:.3} m deep", size.z);
        assert!(near(high.y, h), "{name} stands {:.3} m tall", high.y);
        assert!(
            (low.y + below).abs() < 0.005,
            "{name} reaches {:.3} m down",
            low.y
        );
        assert!(fixture.model().is_some());
    }
}

#[test]
fn a_hydrants_pumper_nozzle_faces_the_street_and_its_hose_nozzles_the_sides() {
    let fixture = street_kit::make("FireHydrant").unwrap();
    let caps = fixture
        .parts
        .iter()
        .find(|p| p.name == "HydrantCaps")
        .unwrap();
    // The caps' height out toward the street and out to each side: the
    // pumper's is the 4½-inch one, the hose nozzles' 2½-inch.
    let reach = |toward: DVec3| {
        let out: Vec<f64> = corners(&caps.body)
            .filter(|p| p.dot(toward) > m(0.15))
            .map(|p| p.y)
            .collect();
        let top = out.iter().copied().fold(f64::MIN, f64::max);
        let bottom = out.iter().copied().fold(f64::MAX, f64::min);
        (out.len(), (top - bottom) * 0.35)
    };
    let (pumper_corners, pumper) = reach(-DVec3::Z);
    let (left_corners, left) = reach(-DVec3::X);
    let (right_corners, right) = reach(DVec3::X);
    assert!(pumper_corners > 0 && left_corners > 0 && right_corners > 0);
    assert!(reach(DVec3::Z).0 == 0, "nothing out the back");
    assert!((pumper - 0.16).abs() < 0.02, "pumper cap {pumper} m");
    assert!(
        (left - 0.1).abs() < 0.015 && (right - left).abs() < 1e-6,
        "{left} {right}"
    );
    let red = fixture.parts.iter().find(|p| p.name == "Hydrants").unwrap();
    assert!(red.color.r > 3.0 * red.color.g && red.collides);
}

#[test]
fn curb_paint_reads_its_words_from_the_street() {
    use crate::street_kit::stencil;
    for (name, text) in [
        ("CurbPaintFireLane", "FIRE LANE"),
        ("CurbPaintNoParking", "NO PARKING"),
    ] {
        let fixture = street_kit::make(name).unwrap();
        let paint = fixture
            .parts
            .iter()
            .find(|p| p.name == "CurbPaint")
            .unwrap();
        let letters = fixture
            .parts
            .iter()
            .find(|p| p.name == "CurbStencils")
            .unwrap();
        // The letters lie on the painted face, in front of it (toward
        // the street), within the curb's height, centred along it.
        let face = corners(&paint.body).map(|p| p.z).fold(f64::MAX, f64::min);
        let (mut low, mut high) = (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN));
        for p in corners(&letters.body) {
            low = low.min(p);
            high = high.max(p);
        }
        assert!(high.z <= face + 1e-6 && low.z > face - m(0.003), "{name}");
        assert!(low.y > 0.0 && high.y < m(0.15), "{name} {low} {high}");
        assert!((low.x + high.x).abs() < m(0.02), "{name} isn't centred");
        let long = (high.x - low.x) * 0.35;
        let want = stencil::text_length(text) * m(0.15) * 0.62 * 0.35;
        assert!(
            (long - want).abs() < 0.02,
            "{name} is {long} m long, {want} wanted"
        );
        // Every letter drew strokes (a space draws none).
        let strokes = letters.body.indices.len() / 36;
        assert!(
            strokes >= text.replace(' ', "").len(),
            "{name}: {strokes} strokes"
        );
    }
}
