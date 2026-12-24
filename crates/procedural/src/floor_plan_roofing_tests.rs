//! Roof coverings (PlanRoof `Covering`; `floor_plan/roofing.rs`).

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};

use crate::floor_plan::RoofCovering as Covering;
use crate::floor_plan_tests::{floor_plan, make, square};

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

fn roof(world: &mut World, plan: InstanceId, shape: &str, covering: Covering) -> InstanceId {
    let id = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(id, "Shape", item("PlanRoofShape", shape))
        .unwrap();
    world
        .set_property(id, "Covering", item("PlanRoofCovering", covering.name()))
        .unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

/// What the plan made: (name, class) of each part.
fn made(world: &World, plan: InstanceId) -> Vec<(String, ClassName)> {
    world
        .all_below(plan, |_| true)
        .into_iter()
        .filter_map(|id| world.get(id))
        .filter(|part| !matches!(part.class(), ClassName::PlanWall | ClassName::PlanRoof))
        .map(|part| (part.name().to_owned(), part.class()))
        .collect()
}

#[test]
fn every_covering_makes_a_roof_of_a_few_parts() {
    for shape in ["Gable", "Hip"] {
        for covering in Covering::ALL {
            let mut world = World::new();
            let plan = floor_plan(&mut world);
            square(&mut world, plan);
            roof(&mut world, plan, shape, covering);
            make(&mut world);
            let parts = made(&world, plan);
            let pieces = parts.iter().filter(|(name, _)| name == "Covering").count();
            eprintln!(
                "{shape} {covering:?}: {} parts, {pieces} covering",
                parts.len()
            );
            assert!(parts.len() < 400, "{shape} {covering:?}: {}", parts.len());
            let wanted = !matches!(covering, Covering::Plain | Covering::Gravel);
            assert_eq!(pieces, usize::from(wanted), "{shape} {covering:?}");
        }
    }
}

#[test]
fn a_covered_roof_draws_its_covering_tinted_by_its_color_caps_too() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let id = roof(&mut world, plan, "Hip", Covering::ClayTiles);
    let color = axcenity_core::Color3::new(0.7, 0.3, 0.2);
    world
        .set_property(id, "Color", Value::Color3(color))
        .unwrap();
    make(&mut world);
    let file = Covering::ClayTiles.material_file().unwrap();
    let variant = |part: &axcenity_core::Instance| {
        part.property("MaterialVariant")
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let parts: Vec<_> = world
        .all_below(id, |_| true)
        .into_iter()
        .filter_map(|id| world.get(id))
        .collect();
    let slabs: Vec<_> = parts.iter().filter(|p| p.name() == "Roof").collect();
    assert!(!slabs.is_empty());
    let tint = |part: &axcenity_core::Instance| {
        part.attributes()
            .iter()
            .find(|(name, _)| name.ends_with("_tint"))
            .map(|(_, value)| value.clone())
    };
    for slab in &slabs {
        assert_eq!(variant(slab).as_deref(), Some(file.as_str()));
        // A plain slab by its Color, one mitred where slopes meet (a
        // model) by its material's tint.
        if slab.class() == ClassName::MeshPart {
            assert_eq!(tint(slab), Some(Value::Color3(color)));
        } else {
            assert_eq!(slab.property("Color"), Some(&Value::Color3(color)));
        }
    }
    let caps = parts
        .iter()
        .find(|p| p.name() == "Covering")
        .expect("ridge and hip tiles");
    assert_eq!(caps.class(), ClassName::MeshPart);
    assert_eq!(variant(caps).as_deref(), Some(file.as_str()));
    assert_eq!(tint(caps), Some(Value::Color3(color)));
    // Its own caps stand in for the plain RidgeCap.
    assert!(parts.iter().all(|p| p.name() != "RidgeCap"));
}

#[test]
fn every_roof_shapes_slabs_are_laid_along_their_slopes_plain_or_covered() {
    use crate::building::Look;
    use crate::floor_plan::{Layout, Plan, RoofShape, roof_blocks};
    for (shape, covering) in RoofShape::ALL
        .into_iter()
        .flat_map(|shape| [(shape, Covering::Plain), (shape, Covering::Slate)])
    {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        square(&mut world, plan);
        let id = roof(&mut world, plan, shape.name(), covering);
        let read = Plan::of(&world, plan).unwrap();
        let layout = Layout::of(&read);
        let made = read.roofs.iter().find(|r| r.id == id).unwrap();
        let blocks = roof_blocks(&read, &layout.roof_outlines(&read, made), made);
        let slabs: Vec<_> = blocks.iter().filter(|b| b.name == "Roof").collect();
        assert!(!slabs.is_empty(), "{shape:?}");
        // A flat roof's slab is laid as the ground is, by its own box.
        if shape == RoofShape::Flat {
            continue;
        }
        for slab in slabs {
            // One mitred where slopes meet is a model, laid by its top's
            // texture corners (all at the origin if never laid).
            if let Look::Swept(swept) = &slab.look {
                let laid = swept.body.uvs.iter().any(|uv| uv[0] != 0.0 || uv[1] != 0.0);
                assert!(
                    laid,
                    "{shape:?} {covering:?}: a mitred slab not laid at {}",
                    slab.center
                );
                continue;
            }
            let Look::Part { place, .. } = &slab.look else {
                panic!("{shape:?}: a slab that isn't a part");
            };
            assert!(
                place.is_some(),
                "{shape:?} {covering:?}: a slab not laid at {}",
                slab.center
            );
        }
    }
}

/// Where the renderer puts the texture (in copies) at `world`, a point on
/// `slab`'s top face, as `render::mesh` lays out a part's sides (U to the
/// right seen from outside, V down the picture) and `scene` turns and
/// slides its maps (as `floor_plan_texture_tests::drawn`).
fn drawn_on_top(slab: &crate::building::Block, world: glam::Vec3) -> glam::Vec2 {
    use crate::building::{Look, TILE_SIZE};
    use glam::{Vec2, Vec3};
    // A slab mitred where slopes meet is a model: its top's own texture
    // corners, laid in copies.
    if let Some((_, uv)) = crate::floor_plan::roof_slabs::model_top(slab, world) {
        return uv;
    }
    let Look::Part { wedge, place, .. } = &slab.look else {
        panic!("a slab that isn't a part");
    };
    let faces: &[(Vec3, Vec3, Vec3)] = if *wedge {
        &[
            (Vec3::X, Vec3::NEG_Z, Vec3::NEG_Y),
            (Vec3::NEG_X, Vec3::Z, Vec3::NEG_Y),
        ]
    } else {
        &axcenity_mesh_edit::BLOCK_FACES
    };
    let &(normal, u, v) = faces
        .iter()
        .max_by(|a, b| (slab.rotation * a.0).y.total_cmp(&(slab.rotation * b.0).y))
        .unwrap();
    let half = slab.size / 2.0;
    let corner = (normal - u - v) * half;
    let local = slab.rotation.inverse() * (world - slab.center);
    let uv = Vec2::new((local - corner).dot(u), (local - corner).dot(v)) / TILE_SIZE;
    let place = place.expect("laid");
    let r = place.degrees.to_radians();
    let (sin, cos) = r.sin_cos();
    let m = Vec2::splat(0.5);
    let p = -m;
    let slide =
        Vec2::new(p.x * cos + p.y * sin, p.y * cos - p.x * sin) + m + place.offset / TILE_SIZE;
    Vec2::new(uv.x * cos + uv.y * sin, uv.y * cos - uv.x * sin) + slide
}

#[test]
fn courses_start_at_the_eave_and_the_picture_stands_up_the_slope_on_every_piece() {
    use crate::floor_plan::{Layout, Plan, RoofShape, roof_blocks};
    // Every pitched shape (a flat roof has no eave to start from).
    for shape in RoofShape::ALL.into_iter().filter(|&s| s != RoofShape::Flat) {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        square(&mut world, plan);
        let id = roof(&mut world, plan, shape.name(), Covering::AsphaltShingles);
        let read = Plan::of(&world, plan).unwrap();
        let layout = Layout::of(&read);
        let made = read.roofs.iter().find(|r| r.id == id).unwrap();
        let outlines = layout.roof_outlines(&read, made);
        let blocks = roof_blocks(&read, &outlines, made);
        let faces = crate::floor_plan::roof_faces(&read, &outlines, made);
        let mut checked = 0;
        for face in faces
            .iter()
            .filter(|f| f.kind == crate::floor_plan::FaceKind::Slope)
        {
            let n = (face.corners[1] - face.corners[0])
                .cross(face.corners[2] - face.corners[0])
                .normalize();
            let n = if n.y < 0.0 { -n } else { n };
            // The slab under this face (its middle half its thickness under).
            let middle = (face.corners[0] + face.corners[1] + face.corners[2]) / 3.0;
            let Some(slab) = blocks.iter().filter(|b| b.name == "Roof").find(|b| {
                match crate::floor_plan::roof_slabs::model_slab(b) {
                    // A mitred one: its top is this face's (its middle
                    // on it).
                    Some((normal, _)) => {
                        normal.dot(n) > 0.999
                            && crate::floor_plan::roof_slabs::model_top(b, middle).is_some_and(
                                |(top, _)| {
                                    let middle_of = (top[0] + top[1] + top[2]) / 3.0;
                                    middle_of.distance(middle) < 1e-3
                                },
                            )
                    }
                    None => {
                        (b.rotation * glam::Vec3::X).dot(n).abs() > 0.999
                            && (middle - b.center).dot(n).abs() < 0.5
                            && (middle - b.center).length() < b.size.max_element()
                    }
                }
            }) else {
                continue;
            };
            let up = (glam::Vec3::Y - n * n.y).normalize();
            let p = middle;
            let here = drawn_on_top(slab, p);
            let higher = drawn_on_top(slab, p + up * 0.5);
            // Up the slope is up the picture (V falls), straight up it.
            assert!(
                higher.y < here.y - 0.01,
                "{shape:?}: V must fall up the slope"
            );
            assert!((higher.x - here.x).abs() < 1e-3, "{shape:?}: courses level");
            // The eave line sits on a copy's edge (whole courses from it),
            // on a slope rising from the eave (an upper band carries on
            // from the band under it).
            if face.climbed > 1e-3 {
                checked += 1;
                continue;
            }
            let eave = face.eave[0];
            let along_eave = (face.eave[1] - face.eave[0]).normalize();
            let at_eave = drawn_on_top(slab, eave + along_eave * 0.37);
            let fraction = at_eave.y.rem_euclid(1.0);
            assert!(
                !(1e-3..=1.0 - 1e-3).contains(&fraction),
                "{shape:?}: the eave is {fraction} into a copy"
            );
            checked += 1;
        }
        let least = if shape == RoofShape::Shed { 1 } else { 4 };
        assert!(checked >= least, "{shape:?}: {checked} slopes checked");
    }
}

#[test]
fn ridge_caps_face_up_enough_for_snow_and_tuck_into_both_slopes() {
    use crate::building::Look;
    use crate::floor_plan::{Layout, Plan, roof_blocks};
    use glam::Vec3;
    for covering in [Covering::ClayTiles, Covering::Corrugated, Covering::Slate] {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        square(&mut world, plan);
        let id = roof(&mut world, plan, "Gable", covering);
        let read = Plan::of(&world, plan).unwrap();
        let layout = Layout::of(&read);
        let made = read.roofs.iter().find(|r| r.id == id).unwrap();
        let outlines = layout.roof_outlines(&read, made);
        let lines = crate::floor_plan::roof_lines(&read, &outlines, made);
        let ridge = lines
            .iter()
            .find(|l| l.kind == crate::floor_plan::LineKind::Ridge)
            .expect("a gable's ridge");
        let blocks = roof_blocks(&read, &outlines, made);
        let cap = blocks.iter().find(|b| b.name == "Covering").unwrap();
        let Look::Swept(swept) = &cap.look else {
            panic!("the covering is swept");
        };
        let along = (ridge.b - ridge.a).normalize();
        let (mut above, mut tucked) = (0, false);
        for (p, n) in swept.body.positions.iter().zip(&swept.body.normals) {
            let p = cap.center + Vec3::from(*p);
            let d = p - ridge.a;
            let off = d - along * d.dot(along);
            // Within a cap's width of the ridge, on its top: facing up
            // past where snow starts to lie (shader.wgsl's `snow_cap`).
            let across = Vec3::new(off.x, 0.0, off.z).length();
            if across > 1.0 {
                continue;
            }
            // How far over the slope under it (the slopes fall from the
            // ridge at the roof's pitch).
            let slope_y = ridge.a.y - across * made.pitch.to_radians().tan();
            let height = p.y - slope_y;
            if height > 0.05 && Vec3::from(*n).y > 0.1 {
                above += 1;
                assert!(
                    Vec3::from(*n).y >= 0.64,
                    "{covering:?}: a cap corner faces {n:?}, too steep for snow"
                );
            }
            tucked |= height < -0.06;
        }
        assert!(above > 8, "{covering:?}: {above} corners on the cap");
        assert!(tucked, "{covering:?}: its skirts reach into the slopes");
    }
}
