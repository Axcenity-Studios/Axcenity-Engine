//! A finish on each side of a wall (`floor_plan/wall_sides.rs`): the
//! plan's outside and inside finishes, a room's side of its walls and a
//! wall's own, the nearest winning; skins laid into the faces, drawn with
//! the finish's material file and lined up across pieces.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};

use crate::floor_plan_tests::{floor_plan, make, opening, room, square, wall};

fn finish(name: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "PlanWallFinish".to_owned(),
        item: name.to_owned(),
    })
}

/// The parts named `name` that `ids` made: their place, size and material
/// file.
fn skins(world: &World, ids: &[InstanceId], name: &str) -> Vec<(glam::Vec3, glam::Vec3, String)> {
    ids.iter()
        .flat_map(|&id| world.get(id).unwrap().children().to_vec())
        .filter_map(|id| {
            let part = world.get(id).unwrap();
            (part.name() == name).then(|| {
                let vector = |key| crate::v3(part.property(key).unwrap().as_vector3().unwrap());
                let variant = part
                    .property("MaterialVariant")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                (vector("Position"), vector("Size"), variant)
            })
        })
        .collect()
}

#[test]
fn an_outside_finish_skins_only_the_outside_faces_in_its_material_file() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let inside = wall(&mut world, plan, (10.0, 0.0), (10.0, 20.0));
    world
        .set_property(plan, "OutsideFinish", finish("LapSiding"))
        .unwrap();
    make(&mut world);
    for (i, &id) in walls.iter().enumerate() {
        let made = skins(&world, &[id], "Cladding");
        assert!(!made.is_empty(), "wall {i}");
        for (_, _, variant) in &made {
            assert_eq!(
                variant,
                "assets/materials/finishes/Lap siding.material.json"
            );
        }
    }
    assert!(skins(&world, &[inside], "Cladding").is_empty());
    // Lap siding is 0.15 of the wall, from inside its outer face (z -0.5)
    // to 0.01 out of it.
    for (at, size, _) in skins(&world, &[walls[0]], "Cladding") {
        if size.x < 0.02 {
            // The post closing the outside corner at the face's start.
            continue;
        }
        assert!((size.z - 0.16).abs() < 1e-3, "{size}");
        assert!((at.z - (-0.5 + 0.07)).abs() < 1e-3, "{at}");
    }
    // A wall's own Plain leaves it bare; the plan's Cladding comes back
    // there only if it's on.
    world
        .set_property(walls[1], "OutsideFinish", finish("Plain"))
        .unwrap();
    make(&mut world);
    assert!(skins(&world, &[walls[1]], "Cladding").is_empty());
    world
        .set_property(plan, "Cladding", Value::Bool(true))
        .unwrap();
    make(&mut world);
    for (_, _, variant) in skins(&world, &[walls[1]], "Cladding") {
        assert_eq!(variant, "");
    }
}

#[test]
fn inside_finishes_go_on_every_face_round_a_space_the_nearest_winning() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let middle = wall(&mut world, plan, (10.0, 0.0), (10.0, 20.0));
    let left = room(&mut world, plan, (5.0, 10.0));
    room(&mut world, plan, (15.0, 10.0));
    make(&mut world);
    assert!(skins(&world, &[middle], "Finish").is_empty());
    world
        .set_property(plan, "InsideFinish", finish("Drywall"))
        .unwrap();
    make(&mut world);
    // The wall between the rooms has a skin on each side; an outside wall
    // only on its inside.
    let both = skins(&world, &[middle], "Finish");
    assert!(both.iter().any(|(at, ..)| at.x < 10.0) && both.iter().any(|(at, ..)| at.x > 10.0));
    for (at, ..) in skins(&world, &[walls[0]], "Finish") {
        assert!(at.z > 0.0, "{at}");
    }
    // The left room's side is tile; the right room keeps the plan's.
    world
        .set_property(left, "WallFinish", finish("SubwayTile"))
        .unwrap();
    make(&mut world);
    for (at, _, variant) in skins(&world, &[middle], "Finish") {
        let wanted = if at.x < 10.0 {
            "Subway tile"
        } else {
            "Painted drywall"
        };
        assert!(variant.contains(wanted), "{at} {variant}");
    }
    // A wall's own beats its rooms'.
    world
        .set_property(middle, "InsideFinish", finish("WoodPaneling"))
        .unwrap();
    make(&mut world);
    for (_, _, variant) in skins(&world, &[middle], "Finish") {
        assert!(variant.contains("Wood paneling"), "{variant}");
    }
}

#[test]
fn an_inside_finish_is_cut_round_a_window_and_lines_its_texture_up() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    room(&mut world, plan, (10.0, 10.0));
    let window = opening(&mut world, plan, walls[0], "Window");
    world
        .set_property(window, "Offset", Value::Number(5.0))
        .unwrap();
    world
        .set_property(plan, "InsideFinish", finish("Brick"))
        .unwrap();
    make(&mut world);
    let front: Vec<InstanceId> = world.get(walls[0]).unwrap().children().to_vec();
    let mut pieces = 0;
    for id in front {
        let part = world.get(id).unwrap();
        if part.name() != "Finish" {
            continue;
        }
        pieces += 1;
        let at = crate::v3(part.property("Position").unwrap().as_vector3().unwrap());
        let size = crate::v3(part.property("Size").unwrap().as_vector3().unwrap());
        let (x0, x1) = (at.x - size.x / 2.0, at.x + size.x / 2.0);
        let (y0, y1) = (at.y - size.y / 2.0, at.y + size.y / 2.0);
        assert!(
            !(x0 < 7.0 - 0.01 && x1 > 3.0 + 0.01 && y0 < 7.0 - 0.01 && y1 > 3.0 + 0.01),
            "over the window: {at} {size}"
        );
        // Its texture starts where its top corner is along the plan's X and
        // down from the ground, so the pieces share one brick pattern.
        let offset = match part.property("TextureOffset") {
            Some(Value::Vector2(v)) => *v,
            other => panic!("{other:?}"),
        };
        let corner_along = (at.x - size.x / 2.0).rem_euclid(8.0);
        assert!(
            (offset.x - corner_along).abs() < 1e-3,
            "{offset:?} {at} {size}"
        );
        assert!(
            (offset.y - (-y1).rem_euclid(8.0)).abs() < 1e-3,
            "{offset:?} {at} {size}"
        );
    }
    // Left of, under, over and right of the window.
    assert_eq!(pieces, 4);
}

#[test]
fn siding_gets_courses_of_its_own_on_each_outside_face_and_stucco_none() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    world
        .set_property(plan, "OutsideFinish", finish("LapSiding"))
        .unwrap();
    make(&mut world);
    let reliefs = |world: &World| -> Vec<(InstanceId, String, String)> {
        walls
            .iter()
            .flat_map(|&id| world.get(id).unwrap().children().to_vec())
            .filter_map(|id| {
                let part = world.get(id).unwrap();
                (part.name() == "Relief").then(|| {
                    let text = |key| {
                        part.property(key)
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned()
                    };
                    (id, text("MaterialVariant"), part.class().to_string())
                })
            })
            .collect()
    };
    let made = reliefs(&world);
    // One mesh of courses on each wall's outside face.
    assert_eq!(made.len(), 4, "{made:?}");
    for (_, variant, class) in &made {
        assert_eq!(
            variant,
            "assets/materials/finishes/Lap siding.material.json"
        );
        assert_eq!(class, "MeshPart");
    }
    // A corner board at each end of each face, up every outside corner.
    let boards = |world: &World| skins(world, &walls, "CornerBoard").len();
    assert_eq!(boards(&world), 8);
    // Stucco is flat.
    world
        .set_property(plan, "OutsideFinish", finish("Stucco"))
        .unwrap();
    make(&mut world);
    assert!(reliefs(&world).is_empty());
    assert_eq!(boards(&world), 0);
    // Brick's bricks stand out of each face too, cut flush at the corners
    // with no boards over them.
    world
        .set_property(plan, "OutsideFinish", finish("Brick"))
        .unwrap();
    make(&mut world);
    // A block a square (`relief::RELIEF_TILE`) each, so far squares drop
    // to the flat picture by themselves.
    assert!(reliefs(&world).len() > 4, "{}", reliefs(&world).len());
    assert_eq!(boards(&world), 0);
    // Drawn only, and only near: the wall under it collides, and far
    // away its one simpler copy draws nothing, leaving the flat skin.
    let assets = crate::floor_plan_tests::assets();
    let mut generators = crate::Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let (mut checked, mut triangles) = (0, 0);
    for &id in &walls {
        for &child in world.get(id).unwrap().children() {
            let part = world.get(child).unwrap();
            if part.name() == "Relief" {
                assert_eq!(part.property("CanCollide"), Some(&Value::Bool(false)));
                let mesh = part.property("MeshId").unwrap().as_str().unwrap();
                let model = assets.model_blocking(mesh).unwrap();
                // Left out altogether a few metres off: an empty copy
                // would still cost a draw.
                assert!(
                    (10.0..30.0).contains(&model.drawn_within),
                    "{}",
                    model.drawn_within
                );
                for primitive in &model.primitives {
                    // (A square at an edge may hold only a few bricks.)
                    assert!(!primitive.indices.is_empty());
                    triangles += primitive.indices.len() / 3;
                    let [far] = &primitive.lods[..] else {
                        panic!("{} copies", primitive.lods.len());
                    };
                    let [a, b, c] = [0, 1, 2].map(|i| glam::Vec3::from(far.positions[i]));
                    assert_eq!(far.indices.len(), 3);
                    assert_eq!((b - a).cross(c - a).length(), 0.0);
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 4, "{checked}");
    assert!(triangles > 400 * 4, "{triangles}");
    world
        .set_property(plan, "OutsideFinish", finish("Stucco"))
        .unwrap();
    // Inside, wainscoting's chair rail round the room.
    world
        .set_property(plan, "InsideFinish", finish("Wainscoting"))
        .unwrap();
    room(&mut world, plan, (10.0, 10.0));
    make(&mut world);
    let rails = reliefs(&world);
    assert_eq!(rails.len(), 4, "{rails:?}");
}

#[test]
fn skins_never_overlap_at_a_corner_and_stop_under_the_walls_top() {
    // Overlapping, one skin's end and top lay in the same planes as the
    // next one's face and top, and flickered against them.
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    room(&mut world, plan, (10.0, 10.0));
    world
        .set_property(plan, "OutsideFinish", finish("Brick"))
        .unwrap();
    make(&mut world);
    // The square's walls run along the axes, so each skin is a box.
    let boxes: Vec<(usize, glam::Vec3, glam::Vec3)> = walls
        .iter()
        .enumerate()
        .flat_map(|(i, &id)| {
            skins(&world, &[id], "Cladding")
                .into_iter()
                .map(move |(at, size, _)| (i, at, size))
        })
        .collect();
    let extent = |at: glam::Vec3, size: glam::Vec3, turned: bool| {
        // A skin's size is along its face, up, out: across the axes of a
        // wall along z it's turned a quarter.
        let size = if turned {
            glam::Vec3::new(size.z, size.y, size.x)
        } else {
            size
        };
        (at - size / 2.0, at + size / 2.0)
    };
    let turned = |i: usize| i % 2 == 1;
    for (n, &(i, a, sa)) in boxes.iter().enumerate() {
        let (a0, a1) = extent(a, sa, turned(i));
        assert!(a1.y <= 10.0 - 0.005, "wall {i}: {a} {sa}");
        for &(j, b, sb) in &boxes[n + 1..] {
            if i == j {
                continue;
            }
            let (b0, b1) = extent(b, sb, turned(j));
            let (lo, hi) = (a0.max(b0), a1.min(b1));
            let overlap = (hi - lo).min_element();
            // Inside the walls' corner (their outer faces at -0.5 and
            // 20.5) they may meet unseen, under the wall's top.
            let within = lo.x >= -0.5 - 1e-4
                && hi.x <= 20.5 + 1e-4
                && lo.z >= -0.5 - 1e-4
                && hi.z <= 20.5 + 1e-4;
            assert!(
                overlap < 1e-4 || within,
                "walls {i} and {j}: {a} {sa} / {b} {sb}"
            );
        }
    }
}

#[test]
fn wainscoting_stops_at_its_chair_rail_with_painted_drywall_above() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    room(&mut world, plan, (10.0, 10.0));
    world
        .set_property(plan, "InsideFinish", finish("Wainscoting"))
        .unwrap();
    make(&mut world);
    let height = crate::floor_plan::WAINSCOT_HEIGHT;
    let made = skins(&world, &walls, "Finish");
    let (wainscot, drywall): (Vec<_>, Vec<_>) = made
        .iter()
        .partition(|(_, _, variant)| variant.contains("Wainscoting"));
    assert_eq!(wainscot.len(), 4, "{made:?}");
    assert_eq!(drywall.len(), 4, "{made:?}");
    for (at, size, _) in &wainscot {
        assert!((at.y - size.y / 2.0).abs() < 1e-3, "{at} {size}");
        assert!((at.y + size.y / 2.0 - height).abs() < 1e-3, "{at} {size}");
    }
    for (at, size, variant) in &drywall {
        assert!(variant.contains("Painted drywall"), "{variant}");
        assert!((at.y - size.y / 2.0 - height).abs() < 1e-3, "{at} {size}");
        // On up to the ceiling, far past one copy of the map (8).
        assert!(at.y + size.y / 2.0 > 8.0, "{at} {size}");
    }
}

#[test]
fn a_finish_runs_up_to_a_sloping_wall_top_inside_and_out() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    room(&mut world, plan, (10.0, 10.0));
    // The front wall's top rises from 10 to 14 along it.
    world
        .set_property(walls[0], "Rise", Value::Number(4.0))
        .unwrap();
    world
        .set_property(plan, "OutsideFinish", finish("Stucco"))
        .unwrap();
    world
        .set_property(plan, "InsideFinish", finish("Drywall"))
        .unwrap();
    make(&mut world);
    let meshes = |name: &str| -> Vec<(glam::Vec3, glam::Vec3)> {
        world
            .get(walls[0])
            .unwrap()
            .children()
            .iter()
            .filter_map(|&id| {
                let part = world.get(id).unwrap();
                (part.name() == name && part.class() == ClassName::MeshPart).then(|| {
                    let vector = |key| crate::v3(part.property(key).unwrap().as_vector3().unwrap());
                    (vector("Position"), vector("Size"))
                })
            })
            .collect()
    };
    // From the rectangle's top up to the slope at the face's high end, a
    // lip (0.01) under the wall's own top: outside 10 to 14, inside 10.1
    // to 13.9 (the room's face is 0.5 in from each end of the wall's 20).
    for (name, low, high) in [("Cladding", 9.99, 13.99), ("Finish", 10.09, 13.89)] {
        let made = meshes(name);
        assert_eq!(made.len(), 1, "{name}: {made:?}");
        let (at, size) = made[0];
        assert!(
            (at.y - size.y / 2.0 - low).abs() < 0.01,
            "{name}: {at} {size}"
        );
        assert!(
            (at.y + size.y / 2.0 - high).abs() < 0.01,
            "{name}: {at} {size}"
        );
    }
    // A level wall gets none.
    assert!(
        world
            .get(walls[1])
            .unwrap()
            .children()
            .iter()
            .all(|&id| world.get(id).unwrap().class() != ClassName::MeshPart)
    );
}

#[test]
fn a_finishs_relief_lays_its_maps_as_the_skin_does_so_each_brick_stands_on_its_picture() {
    // Every finish that stands out of the wall (bricks, stones, panels,
    // courses, battens, ribs) is drawn with the material file's maps laid
    // as the skin's: V down the wall, a copy every TILE_SIZE, U along the
    // face. Turned a quarter, the picture's mortar lines would run across
    // the raised bricks (Paul's 2026-12-25 picture).
    let tile = crate::building::TILE_SIZE;
    for name in [
        "Brick",
        "Fieldstone",
        "Concrete",
        "LapSiding",
        "WoodShingles",
        "BoardAndBatten",
        "MetalCladding",
    ] {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        let walls = square(&mut world, plan);
        world
            .set_property(plan, "OutsideFinish", finish(name))
            .unwrap();
        let assets = crate::floor_plan_tests::assets();
        let mut generators = crate::Generators::default();
        assert!(generators.update(&mut world, &assets).is_empty());
        let mut checked = 0;
        for &id in &walls {
            for &child in world.get(id).unwrap().children() {
                let part = world.get(child).unwrap();
                if part.name() != "Relief" {
                    continue;
                }
                let mesh = part.property("MeshId").unwrap().as_str().unwrap();
                let model = assets.model_blocking(mesh).unwrap();
                // The model is fitted to a box; the part's Size brings it
                // back to the plan's units.
                let size = crate::v3(part.property("Size").unwrap().as_vector3().unwrap());
                let (low, high) = model
                    .primitives
                    .iter()
                    .flat_map(|p| p.positions.iter().map(|&q| glam::Vec3::from(q)))
                    .fold(
                        (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN)),
                        |(lo, hi), q| (lo.min(q), hi.max(q)),
                    );
                let scale = size / (high - low).max(glam::Vec3::splat(1e-6));
                for primitive in &model.primitives {
                    let at = |i: usize| glam::Vec3::from(primitive.positions[i]) * scale;
                    // Fitting tipped the normals by the inverse amount.
                    let normal =
                        |i: usize| (glam::Vec3::from(primitive.normals[i]) / scale).normalize();
                    // The face's way out: across the relief's thin way,
                    // as most of its points face.
                    let thin = if size.x < size.z {
                        glam::Vec3::X
                    } else {
                        glam::Vec3::Z
                    };
                    let facing = |way: glam::Vec3| {
                        (0..primitive.normals.len())
                            .filter(|&i| normal(i).dot(way) > 0.99)
                            .count()
                    };
                    let out = if facing(thin) >= facing(-thin) {
                        thin
                    } else {
                        -thin
                    };
                    let along = glam::Vec3::Y.cross(out).normalize();
                    // Up the wall (fronts, ends and the sides that lean
                    // more out or along than up, as `relief::face` lays
                    // them): v is the height down, the same for every
                    // point of the mesh.
                    let upright: Vec<usize> = (0..primitive.positions.len())
                        .filter(|&i| {
                            let n = normal(i);
                            n.y.abs() < 0.9 * n.dot(out).abs().max(n.dot(along).abs())
                        })
                        .collect();
                    assert!(!upright.is_empty(), "{name}");
                    // (Within twice the 2 mm a unit's texture is taken in
                    // from its edge, `units::EDGE_PULL`, of each other.)
                    let near = 0.0125;
                    let down = |i: usize| primitive.uvs[i][1] * tile + at(i).y;
                    for &i in &upright {
                        assert!(
                            (down(i) - down(upright[0])).abs() < near,
                            "{name}: v {} at height {}",
                            primitive.uvs[i][1],
                            at(i).y
                        );
                    }
                    // On its front (the face's own way out), u runs along
                    // the face a copy every TILE_SIZE.
                    let front: Vec<usize> = upright
                        .iter()
                        .copied()
                        .filter(|&i| normal(i).dot(out) > 0.99)
                        .collect();
                    let lined = |sign: f32| {
                        let across =
                            |i: usize| primitive.uvs[i][0] * tile - sign * at(i).dot(along);
                        front
                            .iter()
                            .all(|&i| (across(i) - across(front[0])).abs() < near)
                    };
                    assert!(lined(1.0) || lined(-1.0), "{name}: u isn't along the face");
                }
                checked += 1;
            }
        }
        assert!(checked >= 4, "{name}: {checked} reliefs");
    }
}

#[test]
fn siding_butts_into_a_doors_casing_which_stands_out_past_it() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    room(&mut world, plan, (10.0, 10.0));
    world
        .set_property(plan, "OutsideFinish", finish("LapSiding"))
        .unwrap();
    let door = opening(&mut world, plan, walls[0], "Door");
    for (key, value) in [
        ("Offset", 10.0),
        ("Width", 3.0),
        ("Height", 6.0),
        ("Sill", 0.0),
    ] {
        world.set_property(door, key, Value::Number(value)).unwrap();
    }
    make(&mut world);
    // The casing outside (the wall's outer face at Z -0.5) stands out past
    // the courses (0.01 + 0.085 out of it).
    let casings = skins(&world, &[door], "Casing");
    let outside = casings
        .iter()
        .find(|(at, ..)| at.z < -0.5)
        .expect("a casing outside");
    let (at, size, _) = outside;
    assert!(at.z - size.z / 2.0 < -0.5 - 0.095 - 0.02, "{at} {size}");
    // The siding's skin, which its courses are cut to, stops at the
    // casing's sides and head (0.26 past the hole: 8.24 to 11.76, up to
    // 6.26) instead of running over it to the hole.
    let (left, right, head) = (8.5 - 0.26, 11.5 + 0.26, 6.0 + 0.26);
    for (at, size, _) in skins(&world, &[walls[0]], "Cladding") {
        let (x0, x1) = (at.x - size.x / 2.0, at.x + size.x / 2.0);
        let (y0, y1) = (at.y - size.y / 2.0, at.y + size.y / 2.0);
        // (Under the threshold it runs on down to the wall's foot.)
        let over = x1 > left + 0.01 && x0 < right - 0.01 && y0 < head - 0.01 && y1 > 0.01;
        assert!(!over, "{at} {size}");
    }
}
