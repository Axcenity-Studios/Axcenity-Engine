//! Solid modeling (Phase 50): the booleans and combining parts.

use std::f32::consts::PI;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Color3, InstanceId, PartType, Value, Vector3, World};
use glam::{Quat, Vec3};

use crate::*;

fn close(a: f32, b: f32, within: f32) -> bool {
    (a - b).abs() <= within * a.abs().max(b.abs()).max(1.0)
}

fn moved(mut mesh: Mesh, by: Vec3) -> Mesh {
    for position in &mut mesh.positions {
        *position += by;
    }
    mesh
}

fn with_surface(mut mesh: Mesh, surface: u32) -> Mesh {
    for triangle in &mut mesh.triangles {
        triangle.surface = Surface::Outer(surface);
    }
    mesh
}

#[test]
fn a_union_of_overlapping_blocks_is_closed_and_counts_the_overlap_once() {
    let a = Mesh::block(Vec3::splat(2.0));
    let b = moved(Mesh::block(Vec3::splat(2.0)), Vec3::new(1.0, 0.0, 0.0));
    let union = boolean(&a, &b, Operation::Union);
    assert_eq!(union.open_edges(), 0);
    // 8 + 8 - the 1×2×2 overlap.
    assert!(close(union.volume(), 12.0, 1e-4), "{}", union.volume());
    assert_eq!(
        union.bounds(),
        (Vec3::new(-1.0, -1.0, -1.0), Vec3::new(2.0, 1.0, 1.0))
    );
}

#[test]
fn subtracting_a_block_through_a_wall_leaves_a_doorway() {
    let wall = with_surface(Mesh::block(Vec3::new(12.0, 8.0, 1.0)), 0);
    // 4 wide, 6 tall, standing on the wall's bottom and sticking out of
    // both faces.
    let door = with_surface(
        moved(
            Mesh::block(Vec3::new(4.0, 6.0, 3.0)),
            Vec3::new(0.0, -1.0, 0.0),
        ),
        1,
    );
    let result = boolean(&wall, &door, Operation::Subtract);
    assert_eq!(result.open_edges(), 0);
    assert!(
        close(result.volume(), 96.0 - 24.0, 1e-4),
        "{}",
        result.volume()
    );
    // The doorway's sides are the door's faces, turned to face into it.
    let sides: Vec<&Triangle> = result
        .triangles
        .iter()
        .filter(|t| t.surface == Surface::Outer(1))
        .collect();
    assert!(!sides.is_empty());
    for triangle in sides {
        let [a, b, c] = triangle.corners.map(|k| result.positions[k as usize]);
        let normal = (b - a).cross(c - a).normalize();
        let middle = (a + b + c) / 3.0;
        // Toward the doorway's middle line, x = 0, y = -1.
        let inward = Vec3::new(-middle.x, -1.0 - middle.y, 0.0);
        assert!(normal.dot(inward) > 0.0, "{normal} at {middle}");
    }

    // The result can be combined again: cutting a window through it too.
    let window = moved(
        Mesh::block(Vec3::new(2.0, 2.0, 3.0)),
        Vec3::new(4.0, 1.0, 0.0),
    );
    let again = boolean(&result, &window, Operation::Subtract);
    assert_eq!(again.open_edges(), 0);
    assert!(
        close(again.volume(), 72.0 - 4.0, 1e-4),
        "{}",
        again.volume()
    );
}

#[test]
fn an_intersection_keeps_only_the_overlap() {
    let a = Mesh::block(Vec3::splat(2.0));
    let b = moved(Mesh::block(Vec3::splat(2.0)), Vec3::new(1.0, 1.0, 0.0));
    let both = boolean(&a, &b, Operation::Intersect);
    assert_eq!(both.open_edges(), 0);
    assert!(close(both.volume(), 2.0, 1e-4), "{}", both.volume());

    let far = moved(Mesh::block(Vec3::splat(2.0)), Vec3::new(5.0, 0.0, 0.0));
    assert!(boolean(&a, &far, Operation::Intersect).is_empty());
}

#[test]
fn subtracting_a_ball_from_a_block_makes_a_crater() {
    let block = Mesh::block(Vec3::new(8.0, 4.0, 8.0));
    // A ball of radius 2 centered on the top face: half of it is cut out.
    let ball = moved(Mesh::ball(Vec3::splat(4.0)), Vec3::new(0.0, 2.0, 0.0));
    let crater = boolean(&block, &ball, Operation::Subtract);
    assert_eq!(crater.open_edges(), 0);
    let half_ball = ball.volume() / 2.0;
    assert!(
        close(crater.volume(), 256.0 - half_ball, 1e-3),
        "{} should be {}",
        crater.volume(),
        256.0 - half_ball
    );
    assert!(half_ball > 0.9 * 2.0 / 3.0 * PI * 8.0);
}

#[test]
fn booleans_are_deterministic() {
    let block = Mesh::block(Vec3::new(8.0, 4.0, 8.0));
    let ball = moved(Mesh::ball(Vec3::splat(5.0)), Vec3::new(1.0, 2.0, 0.5));
    let first = boolean(&block, &ball, Operation::Subtract);
    let second = boolean(&block, &ball, Operation::Subtract);
    assert_eq!(first, second);
}

#[test]
fn a_mesh_with_a_hole_has_open_edges() {
    let mut block = Mesh::block(Vec3::ONE);
    assert_eq!(block.open_edges(), 0);
    block.triangles.pop();
    assert_eq!(block.open_edges(), 3);
}

fn part(world: &mut World, name: &str, class: ClassName, size: Vec3, at: Vec3) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    let v = |v: Vec3| Value::Vector3(Vector3::new(v.x, v.y, v.z));
    world.set_property(id, "Size", v(size)).unwrap();
    world.set_property(id, "Position", v(at)).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    id
}

fn temp_project(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("axcenity-csg-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a temp folder");
    folder
}

#[test]
fn combining_parts_cuts_out_the_negated_ones_in_the_first_part_s_frame() {
    let project = temp_project("combine");
    let assets = Assets::new(&project);
    let mut world = World::new();
    let wall = part(
        &mut world,
        "Wall",
        ClassName::Part,
        Vec3::new(12.0, 8.0, 1.0),
        Vec3::new(10.0, 4.0, 0.0),
    );
    world
        .set_property(
            wall,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 90.0, 0.0)),
        )
        .unwrap();
    world
        .set_property(wall, "Color", Value::Color3(Color3::new(1.0, 0.0, 0.0)))
        .unwrap();
    // The doorway, in world space: the wall runs along Z once turned.
    let door = part(
        &mut world,
        "Door",
        ClassName::NegateOperation,
        Vec3::new(3.0, 6.0, 4.0),
        Vec3::new(10.0, 3.0, 0.0),
    );
    let combined =
        combine_parts(&world, &assets, &[wall, door], Operation::Union).expect("a union");
    assert_eq!(combined.orientation(), Vector3::new(0.0, 90.0, 0.0));
    assert!((combined.position - Vec3::new(10.0, 4.0, 0.0)).length() < 1e-4);
    assert!((combined.size - Vec3::new(12.0, 8.0, 1.0)).length() < 1e-4);
    assert!(close(combined.mesh.volume(), 96.0 - 24.0, 1e-4));
    // A look for the wall and one for the doorway's sides.
    assert_eq!(combined.looks.len(), 2);

    // Saved, it loads at its size, and combines again as a model.
    let path = save_union(&project, &assets, "Wall", &combined).unwrap();
    assert_eq!(path, "assets/models/Wall.union.glb");
    let model = assets.model_blocking(&path).expect("it loads");
    let size = Vec3::from(model.size);
    assert!((size - combined.size).length() < 1e-4, "{size}");
    let union = part(
        &mut world,
        "Union",
        ClassName::UnionOperation,
        combined.size,
        combined.position,
    );
    world
        .set_property(union, "MeshId", Value::String(path))
        .unwrap();
    world
        .set_property(union, "Orientation", Value::Vector3(combined.orientation()))
        .unwrap();
    let solid = solid_of(&world, &assets, union).expect("the union is closed");
    assert!(close(solid.mesh.volume(), 72.0, 1e-4));
    assert_eq!(solid.rotation, Quat::from_rotation_y(PI / 2.0));

    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn a_mesh_part_with_a_hole_and_a_capsule_combine_with_parts() {
    let project = temp_project("open-mesh");
    let assets = Assets::new(&project);
    // An open box: its top missing, as a model.
    let mut open = Mesh::block(Vec3::ONE);
    open.triangles.retain(|t| {
        t.corners
            .iter()
            .any(|&k| open.positions[k as usize].y < 0.0)
    });
    assert!(open.open_edges() > 0);
    std::fs::create_dir_all(project.join("assets/models")).unwrap();
    let plain = crate::glb::plain_material();
    let bytes = write_glb(&[open], std::slice::from_ref(&plain), &plain);
    std::fs::write(project.join("assets/models/open.glb"), bytes).unwrap();

    let mut world = World::new();
    let block = part(
        &mut world,
        "Block",
        ClassName::Part,
        Vec3::ONE * 2.0,
        Vec3::ZERO,
    );
    // Half in the block, half out along +X.
    let cup = part(
        &mut world,
        "Cup",
        ClassName::MeshPart,
        Vec3::ONE,
        Vec3::new(1.0, 0.0, 0.0),
    );
    world
        .set_property(
            cup,
            "MeshId",
            Value::String("assets/models/open.glb".into()),
        )
        .unwrap();
    let combined = combine_parts(&world, &assets, &[block, cup], Operation::Union).unwrap();
    let mesh = &combined.mesh;
    // Nothing is left inside the block, and the cup's part outside it is.
    let at = |p: Vec3| p + combined.position;
    for triangle in &mesh.triangles {
        let middle = triangle
            .corners
            .iter()
            .map(|&k| at(mesh.positions[k as usize]))
            .sum::<Vec3>()
            / 3.0;
        assert!(middle.abs().max_element() > 1.0 - 1e-4, "{middle}");
    }
    let (min, max) = mesh.bounds();
    assert!(
        (at(max) - Vec3::new(1.5, 1.0, 1.0)).length() < 1e-4,
        "{}",
        at(max)
    );
    assert!((at(min) + Vec3::ONE).length() < 1e-4);

    // A Capsule is a solid like the other shapes.
    world
        .set_property(block, "Shape", Value::PartType(PartType::Capsule))
        .unwrap();
    let pill = part(
        &mut world,
        "Pill",
        ClassName::Part,
        Vec3::new(4.0, 1.0, 1.0),
        Vec3::new(0.0, 3.0, 0.0),
    );
    world
        .set_property(pill, "Shape", Value::PartType(PartType::Capsule))
        .unwrap();
    let solid = solid_of(&world, &assets, pill).unwrap();
    assert_eq!(solid.mesh.open_edges(), 0);
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn a_capsule_is_closed_and_as_big_as_a_cylinder_with_two_half_balls() {
    let capsule = Mesh::capsule(Vec3::new(4.0, 2.0, 2.0));
    assert_eq!(capsule.open_edges(), 0);
    let (min, max) = capsule.bounds();
    assert!((min - Vec3::new(-2.0, -1.0, -1.0)).length() < 1e-5, "{min}");
    assert!((max - Vec3::new(2.0, 1.0, 1.0)).length() < 1e-5, "{max}");
    // A 2-long cylinder of radius 1 and a ball of radius 1, a little less
    // as flat facets.
    let expected = PI * 2.0 + 4.0 / 3.0 * PI;
    let volume = capsule.volume();
    assert!(volume > 0.95 * expected && volume <= expected, "{volume}");
    // No longer than it's wide: a ball.
    let ball = Mesh::capsule(Vec3::new(1.0, 2.0, 2.0));
    assert_eq!(ball.open_edges(), 0);
    assert!(ball.volume() > 0.0);
}

/// `mesh`'s triangles with their surface set to `surface`, moved by `by`.
fn piece(mesh: Mesh, surface: u32, by: Vec3) -> Mesh {
    with_surface(moved(mesh, by), surface)
}

/// The area of `mesh`'s triangles of surface `surface`.
fn area_of(mesh: &Mesh, surface: u32) -> f32 {
    mesh.triangles
        .iter()
        .filter(|t| t.surface == Surface::Outer(surface))
        .map(|t| {
            let [a, b, c] = t.corners.map(|k| mesh.positions[k as usize]);
            (b - a).cross(c - a).length() / 2.0
        })
        .sum()
}

/// `a` and `b`'s triangles in one mesh, nothing combined.
fn both(a: &Mesh, b: &Mesh) -> Mesh {
    let mut mesh = a.clone();
    let first = mesh.positions.len() as u32;
    mesh.positions.extend(&b.positions);
    mesh.normals.extend(&b.normals);
    mesh.uvs.extend(&b.uvs);
    mesh.triangles.extend(b.triangles.iter().map(|t| Triangle {
        corners: t.corners.map(|k| k + first),
        surface: t.surface,
    }));
    mesh
}

/// A flat square sheet of side `side` in the XZ plane, facing up, with no
/// inside.
fn sheet(side: f32) -> Mesh {
    let mut block = Mesh::block(Vec3::new(side, 1.0, side));
    block.triangles.retain(|t| {
        t.corners
            .iter()
            .all(|&k| block.positions[k as usize].y > 0.0)
    });
    for position in &mut block.positions {
        position.y = 0.0;
    }
    block
}

#[test]
fn an_open_sheet_cuts_nothing_but_loses_its_part_inside_a_solid() {
    let ground = piece(sheet(6.0), 1, Vec3::ZERO);
    let block = piece(Mesh::block(Vec3::splat(2.0)), 0, Vec3::ZERO);
    assert!(!ground.is_clean_solid());
    let union = boolean(&block, &ground, Operation::Union);
    // The block is all there: its six sides of 4 each.
    assert!(
        close(area_of(&union, 0), 24.0, 1e-4),
        "{}",
        area_of(&union, 0)
    );
    // The sheet, less the 2×2 square inside the block.
    assert!(
        close(area_of(&union, 1), 36.0 - 4.0, 1e-4),
        "{}",
        area_of(&union, 1)
    );
    // Either way round.
    let union = boolean(&ground, &block, Operation::Union);
    assert!(close(area_of(&union, 0), 24.0, 1e-4));
    assert!(close(area_of(&union, 1), 32.0, 1e-4));
    // Cutting with a sheet takes nothing away.
    let cut = boolean(&block, &ground, Operation::Subtract);
    assert!(close(area_of(&cut, 0), 24.0, 1e-4));
    assert!(close(area_of(&cut, 1), 0.0, 1e-4));
}

#[test]
fn a_cutter_with_a_hole_where_it_sticks_out_still_cuts_a_doorway() {
    let wall = piece(Mesh::block(Vec3::new(12.0, 8.0, 1.0)), 0, Vec3::ZERO);
    // The door's front face (+Z), well out of the wall, is missing.
    let mut door = piece(
        Mesh::block(Vec3::new(4.0, 6.0, 3.0)),
        1,
        Vec3::new(0.0, -1.0, 0.0),
    );
    door.triangles.retain(|t| {
        !t.corners
            .iter()
            .all(|&k| door.positions[k as usize].z > 1.0)
    });
    assert!(door.open_edges() > 0);
    let result = boolean(&wall, &door, Operation::Subtract);
    assert_eq!(result.open_edges(), 0);
    assert!(
        close(result.volume(), 96.0 - 24.0, 1e-4),
        "{}",
        result.volume()
    );
}

#[test]
fn overlapping_and_nested_shells_count_as_the_solid_they_make() {
    // Two crossing blocks in one mesh, not unioned: a small block in
    // their overlap is inside, so a union leaves none of it.
    let crossing = both(
        &Mesh::block(Vec3::new(4.0, 2.0, 2.0)),
        &Mesh::block(Vec3::new(2.0, 4.0, 2.0)),
    );
    let crossing = with_surface(crossing, 0);
    assert_eq!(crossing.open_edges(), 0);
    assert!(!crossing.is_clean_solid());
    let small = piece(Mesh::block(Vec3::splat(0.5)), 1, Vec3::ZERO);
    let union = boolean(&crossing, &small, Operation::Union);
    assert!(close(area_of(&union, 1), 0.0, 1e-4));

    // A hollow box: one inside another, facing in. A block in the hollow
    // is outside the solid, so it stays whole; the hollow's walls stay.
    let mut inner = Mesh::block(Vec3::splat(4.0));
    for triangle in &mut inner.triangles {
        triangle.corners.swap(1, 2);
    }
    let mut hollow = with_surface(both(&Mesh::block(Vec3::splat(6.0)), &inner), 0);
    hollow.tidy_for_combining();
    assert!(
        close(hollow.volume(), 216.0 - 64.0, 1e-4),
        "{}",
        hollow.volume()
    );
    let union = boolean(&hollow, &small, Operation::Union);
    assert!(
        close(area_of(&union, 1), 6.0 * 0.25, 1e-4),
        "{}",
        area_of(&union, 1)
    );
    assert!(close(area_of(&union, 0), 216.0 + 96.0, 1e-4));
    // Cutting the hollow box out of a block in its hollow takes nothing.
    let cut = boolean(&small, &hollow, Operation::Subtract);
    assert!(close(cut.volume(), 0.125, 1e-4), "{}", cut.volume());
}

#[test]
fn an_inside_out_model_is_turned_the_right_way_out() {
    let mut block = Mesh::block(Vec3::splat(2.0));
    for triangle in &mut block.triangles {
        triangle.corners.swap(1, 2);
    }
    for normal in &mut block.normals {
        *normal = -*normal;
    }
    assert!(block.volume() < 0.0);
    block.tidy_for_combining();
    assert!(close(block.volume(), 8.0, 1e-5));
    // Its normals point out again.
    for (k, normal) in block.normals.iter().enumerate() {
        assert!(normal.dot(block.positions[k]) > 0.0, "{normal}");
    }
}

#[test]
fn a_mesh_part_s_textures_in_its_own_folder_stay_linked_in_the_union() {
    let project = temp_project("textures");
    let assets = Assets::new(&project);
    let props = project.join("assets/models/props");
    std::fs::create_dir_all(&props).unwrap();
    let png = crate::EmbeddedImage::from_rgba(1, 1, &[200, 120, 40, 255]).unwrap();
    std::fs::write(props.join("crate.png"), png.png.as_slice()).unwrap();
    let wood = GlbMaterial {
        name: "Crate".into(),
        base_color_texture: Some("crate.png".into()),
        ..crate::glb::plain_material()
    };
    let bytes = write_glb(
        &[Mesh::block(Vec3::ONE)],
        std::slice::from_ref(&wood),
        &wood,
    );
    std::fs::write(props.join("crate.glb"), bytes).unwrap();

    let mut world = World::new();
    let block = part(
        &mut world,
        "Block",
        ClassName::Part,
        Vec3::ONE * 2.0,
        Vec3::ZERO,
    );
    let crate_part = part(
        &mut world,
        "Crate",
        ClassName::MeshPart,
        Vec3::ONE * 2.0,
        Vec3::new(1.0, 1.0, 0.0),
    );
    world
        .set_property(
            crate_part,
            "MeshId",
            Value::String("assets/models/props/crate.glb".into()),
        )
        .unwrap();
    let combined = combine_parts(&world, &assets, &[block, crate_part], Operation::Union).unwrap();
    assert_eq!(combined.looks.len(), 2);
    assert!(combined.looks.iter().any(|look| look.has_textures()));
    let path = save_union(&project, &assets, "Union", &combined).unwrap();
    assert_eq!(path, "assets/models/Union.union.glb");
    let text = String::from_utf8_lossy(&std::fs::read(project.join(&path)).unwrap()).into_owned();
    assert!(text.contains("\"uri\":\"props/crate.png\""), "{text}");
    let model = assets.model_blocking(&path).expect("it loads");
    assert!(
        model
            .primitives
            .iter()
            .any(|p| p.material.base_color_texture.is_some())
    );
    let _ = std::fs::remove_dir_all(&project);
}

/// How many distinct positions `mesh`'s triangles use.
fn points_used(mesh: &Mesh) -> usize {
    let mut points: Vec<[u32; 3]> = mesh
        .triangles
        .iter()
        .flat_map(|t| t.corners.map(|c| position_key(mesh.positions[c as usize])))
        .collect();
    points.sort_unstable();
    points.dedup();
    points.len()
}

#[test]
fn two_blocks_side_by_side_with_one_look_union_into_a_plain_box() {
    let block = |at: Vec3| Solid {
        name: "Block".into(),
        mesh: Mesh::block(Vec3::splat(2.0)),
        looks: vec![GroupLook::plain_plastic()],
        position: at,
        rotation: Quat::IDENTITY,
        notes: Vec::new(),
    };
    let combined = combine(
        &[block(Vec3::ZERO), block(Vec3::new(2.0, 0.0, 0.0))],
        &[],
        Operation::Union,
    )
    .unwrap();
    let mesh = &combined.mesh;
    // A 4×2×2 box: 8 corners and two triangles a side, with no seam
    // where the blocks met.
    assert_eq!(mesh.open_edges(), 0);
    assert_eq!(points_used(mesh), 8);
    assert_eq!(mesh.triangles.len(), 12);
    assert!(close(mesh.volume(), 16.0, 1e-4));
    // Each side's uvs run from 0 to 1 across it again.
    for uv in &mesh.uvs {
        assert!(
            uv.min_element() >= -1e-4 && uv.max_element() <= 1.0 + 1e-4,
            "{uv}"
        );
    }
}

#[test]
fn a_cut_keeps_the_corners_a_shape_needs_and_no_more() {
    // Overlapping blocks: the corners of the L they make, and no others.
    let a = Mesh::block(Vec3::splat(2.0));
    let b = moved(Mesh::block(Vec3::splat(2.0)), Vec3::new(1.0, 0.5, 0.3));
    let union = boolean(&a, &b, Operation::Union);
    assert_eq!(points_used(&union), 20);
    // A cylinder bored through a block: the hole's rim on each side and the
    // block's corners. Cut apart, each of the cylinder's side quads used to
    // add a corner where its diagonal crossed the block's faces.
    let rod = Mesh::cylinder(Vec3::new(3.0, 1.0, 1.0));
    let sides = rod.triangles.len() / 4;
    let bored = boolean(&a, &rod, Operation::Subtract);
    assert_eq!(bored.open_edges(), 0);
    assert_eq!(points_used(&bored), 8 + 2 * sides);
}

#[test]
fn flat_faces_are_filled_without_needle_thin_triangles_where_they_can_be() {
    // A block with a ball scooped out of a corner, and a wall with a door:
    // the flat faces left have no triangle thinner than it must be.
    let block = Mesh::block(Vec3::splat(2.0));
    let ball = moved(Mesh::ball(Vec3::splat(2.0)), Vec3::ONE);
    let wall = Mesh::block(Vec3::new(12.0, 8.0, 1.0));
    let door = moved(
        Mesh::block(Vec3::new(4.0, 6.0, 3.0)),
        Vec3::new(0.0, -1.0, 0.0),
    );
    for mesh in [
        boolean(&block, &ball, Operation::Subtract),
        boolean(&wall, &door, Operation::Subtract),
    ] {
        for triangle in &mesh.triangles {
            let [a, b, c] = triangle.corners.map(|k| mesh.positions[k as usize]);
            let area = (b - a).cross(c - a).length() / 2.0;
            let longest = (b - a).length().max((c - b).length()).max((a - c).length());
            assert!(area / (longest * longest) > 0.02, "{a} {b} {c}");
        }
    }
}

/// The sample projects' imported models, each unioned with a block through
/// its middle and cut by another: how long it takes and what's left.
/// `cargo test -p axcenity-mesh-edit --release -- --ignored imported_models --nocapture`
#[test]
#[ignore = "a measurement"]
fn imported_models_combine_with_parts_measured() {
    let samples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects");
    for (project, model) in [
        ("pbr", "assets/models/DamagedHelmet/DamagedHelmet.glb"),
        ("primitives", "assets/models/AWP.glb"),
        ("roads", "assets/models/tree.glb"),
        ("roads", "assets/models/rock.glb"),
        ("humanoid", "assets/models/Humanoid/Humanoid.glb"),
    ] {
        let assets = Assets::new(samples.join(project));
        let loaded = assets.model_blocking(model).expect("the sample loads");
        let native = Vec3::from(loaded.size);
        let mut world = World::new();
        let mesh = part(&mut world, "Model", ClassName::MeshPart, native, Vec3::ZERO);
        world
            .set_property(mesh, "MeshId", Value::String(model.into()))
            .unwrap();
        let slab = part(
            &mut world,
            "Slab",
            ClassName::Part,
            Vec3::new(native.x * 1.5, native.y * 0.2, native.z * 0.5),
            Vec3::ZERO,
        );
        let hole = part(
            &mut world,
            "Hole",
            ClassName::NegateOperation,
            native * 0.3,
            native * 0.3,
        );
        let solid = solid_of(&world, &assets, mesh).unwrap();
        let start = std::time::Instant::now();
        let combined =
            combine_parts(&world, &assets, &[mesh, slab, hole], Operation::Union).unwrap();
        println!(
            "{model}: {} triangles (open edges {}, clean {}) -> {} triangles, {} looks, {:.2?}",
            solid.mesh.triangles.len(),
            solid.mesh.open_edges(),
            solid.mesh.is_clean_solid(),
            combined.mesh.triangles.len(),
            combined.looks.len(),
            start.elapsed()
        );
        // With `AXCENITY_SNAPSHOTS`, the result as an `.obj` to look at.
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            let mut obj = String::new();
            for p in &combined.mesh.positions {
                obj.push_str(&format!("v {} {} {}\n", p.x, p.y, p.z));
            }
            for t in &combined.mesh.triangles {
                let [a, b, c] = t.corners.map(|k| k + 1);
                obj.push_str(&format!("f {a} {b} {c}\n"));
            }
            let name = model
                .rsplit('/')
                .next()
                .unwrap_or(model)
                .replace(".glb", ".obj");
            std::fs::write(std::path::Path::new(&folder).join(name), obj).unwrap();
        }
    }
}

/// A ball of `segments` × `rings` (about 2 × segments × rings triangles),
/// as `Mesh::ball` makes one, finer.
fn fine_ball(radius: f32, segments: u32, rings: u32) -> Mesh {
    let mut mesh = Mesh::default();
    for ring in 0..=rings {
        let down = PI * ring as f32 / rings as f32;
        for segment in 0..=segments {
            let around = 2.0 * PI * (segment % segments) as f32 / segments as f32;
            let normal = match ring {
                0 => Vec3::Y,
                r if r == rings => Vec3::NEG_Y,
                _ => Vec3::new(
                    down.sin() * around.cos(),
                    down.cos(),
                    down.sin() * around.sin(),
                ),
            };
            mesh.push_vertex(normal * radius, normal, glam::Vec2::ZERO);
        }
    }
    let row = segments + 1;
    for ring in 0..rings {
        for segment in 0..segments {
            let top = ring * row + segment;
            let bottom = top + row;
            if ring > 0 {
                mesh.triangles.push(Triangle {
                    corners: [top, top + 1, bottom + 1],
                    surface: Surface::Outer(0),
                });
            }
            if ring < rings - 1 {
                mesh.triangles.push(Triangle {
                    corners: [top, bottom + 1, bottom],
                    surface: Surface::Outer(0),
                });
            }
        }
    }
    mesh
}

/// REM-P1-07: a convex mesh's tree went one plane deep per polygon, and
/// every walk of it (and dropping it) recursed that deep, so two fine
/// balls overflowed a worker thread's stack.
#[test]
fn fine_balls_combine_on_a_small_stack() {
    let a = fine_ball(1.0, 46, 23);
    assert!(a.triangles.len() >= 2_000, "{}", a.triangles.len());
    assert!(a.is_clean_solid());
    let b = moved(fine_ball(1.0, 46, 23), Vec3::new(0.7, 0.1, 0.05));
    let worker = std::thread::Builder::new()
        // Far less than a spawned thread's 2 MiB: the tree is about 2,000
        // nodes deep, which overflowed this before.
        .stack_size(128 * 1024)
        .spawn(move || {
            [Operation::Union, Operation::Subtract, Operation::Intersect]
                .map(|operation| boolean(&a, &b, operation))
        })
        .unwrap();
    let [union, subtract, intersect] = worker.join().expect("no stack overflow");
    for mesh in [&union, &subtract, &intersect] {
        assert!(!mesh.is_empty());
    }
    // Only the intersection comes out closed at this fineness (the union
    // has 20 open edges, the difference 12, as before this change: corners
    // a hair apart that aren't made one); the volumes still add up.
    assert_eq!(intersect.open_edges(), 0);
    // The parts add up: (A − B) + (A ∩ B) = A, and A ∪ B = A + B − (A ∩ B).
    let ball = fine_ball(1.0, 46, 23).volume();
    assert!(close(subtract.volume() + intersect.volume(), ball, 1e-3));
    assert!(close(union.volume(), 2.0 * ball - intersect.volume(), 1e-3));
}
