//! Brackets under a PlanRoof's eaves (`Brackets`, `BracketSpacing`,
//! `BracketHeight`; `floor_plan/brackets.rs`).

use axcenity_assets::{Assets, Model, ModelMaterial, Primitive};
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use glam::Vec3;

use crate::floor_plan_tests::{assets, floor_plan, parts, square};
use crate::Generators;

const MODEL: &str = "assets/models/corbel.glb";

/// A box `size` big, as a stand-in for a bracket model.
pub(crate) fn block_model(size: Vec3) -> Model {
    let h = size / 2.0;
    let corners: Vec<[f32; 3]> = (0..8)
        .map(|i| {
            let pick = |bit: u32, half: f32| if i & bit == 0 { -half } else { half };
            [pick(1, h.x), pick(2, h.y), pick(4, h.z)]
        })
        .collect();
    let indices = vec![
        0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4, 6,
        1, 3, 5, 3, 7, 5,
    ];
    let normals = vec![[0.0, 1.0, 0.0]; 8];
    let uvs = vec![[0.0, 0.0]; 8];
    let primitive = Primitive::new(corners, normals, uvs, indices, ModelMaterial::default());
    Model::from_primitives_with_collision(vec![primitive], Vec::new()).unwrap()
}

fn gable_roof(world: &mut World, plan: InstanceId, eaves: &str) -> InstanceId {
    let id = world.create(ClassName::PlanRoof).unwrap();
    let item = |enum_name: &str, item: &str| {
        Value::EnumItem(EnumItem {
            enum_name: enum_name.to_owned(),
            item: item.to_owned(),
        })
    };
    world
        .set_property(id, "Shape", item("PlanRoofShape", "Gable"))
        .unwrap();
    world
        .set_property(id, "Eaves", item("PlanRoofEaves", eaves))
        .unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

fn make_with(world: &mut World, assets: &Assets) {
    let problems = Generators::default().update(world, assets);
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn brackets_line_the_eaves_backs_on_the_walls_tops_under_the_soffit() {
    let assets = assets();
    assets.insert(MODEL, block_model(Vec3::new(0.5, 1.7, 0.7)));
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let roof = gable_roof(&mut world, plan, "Boxed");
    world
        .set_property(roof, "Overhang", Value::Number(2.0))
        .unwrap();
    // None until a model is named.
    make_with(&mut world, &assets);
    let made = parts(&world, &[roof]);
    assert!(made.iter().all(|(name, ..)| name != "Bracket"));
    world
        .set_property(roof, "Brackets", Value::String(MODEL.into()))
        .unwrap();
    make_with(&mut world, &assets);
    let made = parts(&world, &[roof]);
    let brackets: Vec<_> = made.iter().filter(|(n, ..)| n == "Bracket").collect();
    // The gable's eaves run along two of the walls (their outer
    // faces 0.5 out), on past the gable walls by the overhang.
    // Each bracket keeps the overhang, half its width and 0.25 clear of
    // the ends, so they spread over 19.1 at most 4 apart: 6 on each.
    assert_eq!(brackets.len(), 12, "{}", brackets.len());
    // Lowest point of the soffit's board, which the tops sit under.
    let soffit_bottom = made
        .iter()
        .filter(|(n, ..)| n == "Soffit")
        .map(|(_, center, size, _)| center.y - size.y / 2.0)
        .fold(f32::INFINITY, f32::min);
    assert!(soffit_bottom.is_finite());
    for (_, center, size, _) in &brackets {
        // Scaled from 0.7 deep to reach the overhang less 0.03: 1.97 deep,
        // so 1.407 wide and 4.784 high.
        let scale = 1.97 / 0.7;
        assert!(
            (*size - Vec3::new(0.5, 1.7, 0.7) * scale).length() < 1e-3,
            "{size}"
        );
        // Back on the wall's outer face (0.5 out from the walls' middle
        // lines at 0 and 20), front out under the eaves, clear of the
        // gable walls along it.
        let (across, along) = if (center.x - 10.0).abs() > (center.z - 10.0).abs() {
            (center.x, center.z)
        } else {
            (center.z, center.x)
        };
        let back = across + (10.0 - across).signum() * 1.97 / 2.0;
        assert!(
            (back - -0.5).abs() < 1e-3 || (back - 20.5).abs() < 1e-3,
            "{center}"
        );
        assert!(
            along > -0.5 + size.x / 2.0 && along < 20.5 - size.x / 2.0,
            "{center}"
        );
        let top = center.y + size.y / 2.0;
        assert!(
            (top - soffit_bottom).abs() < 1e-3,
            "{top} vs {soffit_bottom}"
        );
    }
}

#[test]
fn bracket_height_and_spacing_change_the_brackets_and_plain_eaves_keep_them_under_the_slope() {
    let assets = assets();
    assets.insert(MODEL, block_model(Vec3::new(0.5, 1.7, 0.7)));
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let roof = gable_roof(&mut world, plan, "Plain");
    world
        .set_property(roof, "Brackets", Value::String(MODEL.into()))
        .unwrap();
    world
        .set_property(roof, "BracketHeight", Value::Number(1.5))
        .unwrap();
    world
        .set_property(roof, "BracketSpacing", Value::Number(10.0))
        .unwrap();
    make_with(&mut world, &assets);
    let made = parts(&world, &[roof]);
    let brackets: Vec<_> = made.iter().filter(|(n, ..)| n == "Bracket").collect();
    // 10 apart at most along the 19.6 they spread over: 3 on each.
    assert_eq!(brackets.len(), 6, "{}", brackets.len());
    let rise = 30f32.to_radians().tan();
    // The default overhang (1): 0.97 deep, the height asked for.
    for (_, center, size, _) in &brackets {
        assert!(
            (size.y - 1.5).abs() < 1e-4 && (size.z - 0.97).abs() < 1e-4,
            "{size}"
        );
        // Its top under the slope's underside where its front is: the
        // slope's underside is 10 high over the walls' outer faces.
        let top = center.y + size.y / 2.0;
        assert!((top - (10.0 - 0.97 * rise)).abs() < 1e-3, "{top}");
    }
}

#[test]
fn a_bracket_model_that_isnt_there_still_makes_brackets_in_their_usual_proportions() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let roof = gable_roof(&mut world, plan, "Boxed");
    world
        .set_property(
            roof,
            "Brackets",
            Value::String("assets/models/gone.glb".into()),
        )
        .unwrap();
    make_with(&mut world, &assets());
    let made = parts(&world, &[roof]);
    assert!(made.iter().any(|(n, ..)| n == "Bracket"));
}

const ORNAMENT: &str = "assets/models/peak.glb";

/// A stand-in for a two-object gable accent: the accent 4 wide and 2.5
/// high under the peak (at y 0), its back on z 0; a finial 0.4 wide and
/// 1.5 high above the peak.
fn peak_models(assets: &Assets) {
    let mut accent = block_model(Vec3::new(4.0, 2.5, 0.3));
    accent.center = [0.0, -1.25, -0.15];
    let mut finial = block_model(Vec3::new(0.4, 1.5, 0.2));
    finial.center = [0.0, 0.75, -0.1];
    assets.insert(&format!("{ORNAMENT}#Accent"), accent);
    assets.insert(&format!("{ORNAMENT}#Finial"), finial);
}

#[test]
fn a_gable_accent_hangs_at_each_peak_under_the_rake_its_arms_at_the_roofs_pitch() {
    let assets = assets();
    peak_models(&assets);
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let roof = gable_roof(&mut world, plan, "Boxed");
    world
        .set_property(roof, "GableAccent", Value::String(ORNAMENT.into()))
        .unwrap();
    world
        .set_property(roof, "GableAccentWidth", Value::Number(6.0))
        .unwrap();
    make_with(&mut world, &assets);
    let made = parts(&world, &[roof]);
    let accents: Vec<_> = made.iter().filter(|(n, ..)| n == "GableAccent").collect();
    let finials: Vec<_> = made.iter().filter(|(n, ..)| n == "Finial").collect();
    assert_eq!((accents.len(), finials.len()), (2, 2));
    let pitch = 30f32.to_radians();
    // 6 wide: 1.5 times the file's, its height to the pitch from 45°.
    for (_, center, size, _) in &accents {
        let want = Vec3::new(6.0, 2.5 * 1.5 * pitch.tan(), 0.45);
        assert!((*size - want).length() < 1e-3, "{size}");
        // Under the middle of the ridge, at a gable end (the roof runs
        // on 1 past the gable walls' outer faces at -0.5 and 20.5).
        assert!((center.x - 10.0).abs() < 1e-3 || (center.z - 10.0).abs() < 1e-3);
        let out = if (center.x - 10.0).abs() < 1e-3 {
            center.z
        } else {
            center.x
        };
        // Its front just behind the rake boards' face (0.15 out past the
        // gable's edge), the rest of it back under the boards.
        assert!(
            ((out - (-1.5 - 0.13 + 0.225)).abs() < 1e-3)
                || ((out - (21.5 + 0.13 - 0.225)).abs() < 1e-3),
            "{center}"
        );
        // Checked against the boards themselves: in front of the accent
        // only by their drip lip (0.2 out), not by the accent's depth.
        let front = if out < 10.0 { out - 0.225 } else { out + 0.225 };
        let boards_out = made
            .iter()
            .filter(|(n, ..)| n == "Rake")
            .map(|(_, c, s, _)| {
                let (c, s) = if (center.x - 10.0).abs() < 1e-3 {
                    (c.z, s.z)
                } else {
                    (c.x, s.x)
                };
                if out < 10.0 {
                    c - s / 2.0
                } else {
                    c + s / 2.0
                }
            })
            .min_by(|a, b| (a - front).abs().total_cmp(&(b - front).abs()))
            .unwrap();
        assert!(
            ((boards_out - front).abs() - 0.07).abs() < 1e-3,
            "boards {boards_out} front {front}"
        );
    }
    // The ridge is 10.5 in from the eaves' foot (the walls' outer faces,
    // 21 apart) at 30°, over walls 10 high, the slope's top its 0.5
    // thickness over its underside there; the rake board 0.8 deep.
    let ridge = 10.0 + 0.5 / pitch.cos() + 10.5 * pitch.tan();
    let under = ridge - 0.8 / pitch.cos();
    for ((_, accent, accent_size, _), (_, finial, finial_size, _)) in accents.iter().zip(&finials) {
        assert!(
            (accent.y + accent_size.y / 2.0 - under).abs() < 1e-3,
            "{accent} {accent_size} vs {under}"
        );
        // The finial, 1.5 times its own size, over the peak.
        assert!((*finial_size - Vec3::new(0.6, 2.25, 0.3)).length() < 1e-3);
        assert!(finial.y - finial_size.y / 2.0 > under, "{finial}");
    }
    // A small square plinth seats each finial on the ridge: 0.75 of the
    // finial's thin side (0.3) wide, well inside the plain ridge cap's
    // width (0.4 each side) so the cap's edges stay clear beside it, its
    // slim cap 0.14 of its width thick and 0.1 out all round; together
    // standing clear over the cap's crown (0.08 over the roof's top, the
    // boards' top, 0.8 over their underside), and the finial standing on
    // the cap. Its body stands on the roof's top at the ridge, its front
    // out to the accent's, and a wedge each side carries it down the slope
    // to the boards' top (0.01 into it), so no corner stands clear of
    // them.
    let piece = |name: &str| -> Vec<(Vec3, Vec3)> {
        made.iter()
            .filter(|(n, ..)| n == name)
            .map(|(_, c, s, _)| (*c, *s))
            .collect()
    };
    let (bases, caps, feet) = (piece("FinialBase"), piece("FinialCap"), piece("FinialFoot"));
    let saddles = piece("FinialSaddle");
    assert_eq!(
        (bases.len(), caps.len(), feet.len(), saddles.len()),
        (2, 2, 4, 4)
    );
    let top = under + 0.8 / pitch.cos();
    let side = 0.3 * 0.75;
    for (((center, size), (cap, cap_size)), (_, finial, finial_size, _)) in
        bases.iter().zip(&caps).zip(&finials)
    {
        assert!((size.x - side).abs() < 1e-3, "{size}");
        assert!(size.x < 0.4 * 2.0 * 0.7 + 1e-3);
        assert!(
            (center.y - size.y / 2.0 - top).abs() < 1e-3,
            "{center} {size}"
        );
        let high = top + 0.08 + side * 0.14 + 0.03;
        assert!(
            (cap.y + cap_size.y / 2.0 - high).abs() < 1e-3,
            "{cap} vs {top}"
        );
        assert!((cap.y - cap_size.y / 2.0 - (center.y + size.y / 2.0)).abs() < 1e-3);
        assert!((cap_size.x - side * 1.2).abs() < 1e-3, "{cap_size}");
        assert!(
            (finial.y - finial_size.y / 2.0 - high).abs() < 1e-3,
            "{finial} vs {high}"
        );
        let (along, out) = if (center.x - 10.0).abs() < 1e-3 {
            (center.x, center.z)
        } else {
            (center.z, center.x)
        };
        assert!((along - 10.0).abs() < 1e-3, "{center}");
        let reach = if out < 10.0 {
            out - size.z / 2.0 - (-1.5 - 0.13)
        } else {
            out + size.z / 2.0 - (21.5 + 0.13)
        };
        assert!(reach.abs() < 1e-3, "front {reach} off the accent's");
        // Its two feet, one under each side, from the ridge's top down
        // half its width's fall along the slope.
        let fall = side / 2.0 * pitch.tan() + 0.01;
        let under_it: Vec<_> = feet
            .iter()
            .filter(|(c, _)| c.distance(*center) < side + size.z)
            .collect();
        assert_eq!(under_it.len(), 2, "{center}");
        for (foot, foot_size) in under_it {
            assert!((foot.y - (top - fall / 2.0)).abs() < 1e-3, "{foot}");
            assert!((foot_size.y - fall).abs() < 1e-3, "{foot_size}");
            assert!((foot_size.z - side / 2.0).abs() < 1e-3, "{foot_size}");
            assert!((foot_size.x - size.z).abs() < 1e-3, "{foot_size}");
            let across = (*foot - *center).with_y(0.0).length();
            assert!((across - side / 4.0).abs() < 1e-3, "{foot} {center}");
        }
        // And over the ridge cap's end, a saddle down each slope: on past
        // the cap's edge (0.4 out, level) by 0.06 and over its top (0.08
        // upright) by 0.03, 0.01 into the slope.
        let (cos, sin) = (pitch.cos(), pitch.sin());
        let (length, thick) = (0.4 / cos + 0.06, 0.08 * cos + 0.03);
        let lift = thick / 2.0 - 0.01;
        let beside: Vec<_> = saddles
            .iter()
            .filter(|(c, _)| c.distance(*center) < 1.0 + size.z)
            .collect();
        assert_eq!(beside.len(), 2, "{center}");
        for (saddle, saddle_size) in beside {
            let want = Vec3::new(length, thick, size.z);
            assert!((*saddle_size - want).length() < 1e-3, "{saddle_size}");
            let across = (*saddle - *center).with_y(0.0).length();
            assert!(
                (across - (cos * length / 2.0 + sin * lift)).abs() < 1e-3,
                "{saddle}"
            );
            let y = top - sin * length / 2.0 + cos * lift;
            assert!((saddle.y - y).abs() < 1e-3, "{saddle} vs {y}");
        }
    }
    // Off again: none.
    world
        .set_property(roof, "GableAccent", Value::String(String::new()))
        .unwrap();
    make_with(&mut world, &assets);
    let made = parts(&world, &[roof]);
    assert!(made.iter().all(|(n, ..)| !matches!(
        n.as_str(),
        "GableAccent" | "Finial" | "FinialBase" | "FinialCap" | "FinialFoot" | "FinialSaddle"
    )));
}

#[test]
fn a_gable_accent_deeper_than_the_overhang_is_made_thinner_to_clear_the_wall() {
    let assets = assets();
    peak_models(&assets);
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let roof = gable_roof(&mut world, plan, "Boxed");
    for (name, value) in [
        ("GableAccent", Value::String(ORNAMENT.into())),
        ("GableAccentWidth", Value::Number(6.0)),
        ("Overhang", Value::Number(0.2)),
    ] {
        world.set_property(roof, name, value).unwrap();
    }
    make_with(&mut world, &assets);
    let made = parts(&world, &[roof]);
    let accents: Vec<_> = made.iter().filter(|(n, ..)| n == "GableAccent").collect();
    assert_eq!(accents.len(), 2);
    for (_, center, size, _) in accents {
        // 0.45 deep at this width, but the gable walls' outer faces (at
        // -0.5 and 20.5) are only 0.2 in from the edge: the room from the
        // boards' face, 0.15 out, less the accent's 0.02 back from it and
        // 0.05 clear of the wall.
        assert!((size.z - (0.2 + 0.15 - 0.02 - 0.05)).abs() < 1e-3, "{size}");
        let out = if (center.x - 10.0).abs() < 1e-3 {
            center.z
        } else {
            center.x
        };
        let back = if out < 10.0 {
            out + size.z / 2.0
        } else {
            out - size.z / 2.0
        };
        assert!(
            (back - (-0.55)).abs() < 1e-3 || (back - 20.55).abs() < 1e-3,
            "{back}"
        );
    }
}
