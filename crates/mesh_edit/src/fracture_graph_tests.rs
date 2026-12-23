//! AP3a: a fracture's connections, worked out by Generate.

use axcenity_assets::{Assets, FractureGraph, fracture_graph_path};
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::Vec3;

use crate::*;

fn interior_area(mesh: &Mesh) -> f32 {
    mesh.triangles
        .iter()
        .filter(|triangle| triangle.surface == Surface::Interior)
        .map(|triangle| {
            let [a, b, c] = triangle
                .corners
                .map(|corner| mesh.positions[corner as usize]);
            (b - a).cross(c - a).length() / 2.0
        })
        .sum()
}

/// Every piece reachable from the first through the links.
fn all_connected(graph: &FractureGraph) -> bool {
    let around = graph.neighbours();
    let mut seen = vec![false; graph.pieces.len()];
    let mut stack = vec![0usize];
    seen[0] = true;
    while let Some(piece) = stack.pop() {
        for &(next, _) in &around[piece] {
            if !std::mem::replace(&mut seen[next as usize], true) {
                stack.push(next as usize);
            }
        }
    }
    seen.iter().all(|&reached| reached)
}

#[test]
fn a_block_s_pieces_fill_it_and_every_cut_face_is_a_link() {
    let block = Mesh::block(Vec3::new(4.0, 2.0, 1.0));
    let (pieces, seeds) = fracture_cells(&block, 12, 3, Pattern::Uniform);
    assert_eq!(pieces.len(), seeds.len());
    let graph = fracture_graph(&pieces, &seeds);
    assert_eq!(graph.pieces.len(), pieces.len());

    let volume: f32 = graph.pieces.iter().map(|piece| piece.volume).sum();
    assert!((volume - 8.0).abs() < 1e-3, "volumes add up to {volume}");
    for piece in &graph.pieces {
        let center = Vec3::from(piece.center);
        assert!(
            center.abs().cmple(Vec3::new(2.0, 1.0, 0.5)).all(),
            "{center}"
        );
        assert!(piece.volume > 0.0);
    }

    // Each pair once, in order, and each cut face shared by two pieces.
    let pairs: Vec<(u32, u32)> = graph.links.iter().map(|link| (link.a, link.b)).collect();
    let mut sorted = pairs.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(pairs, sorted);
    assert!(
        graph
            .links
            .iter()
            .all(|link| link.a < link.b && link.area > 0.0)
    );
    let cut: f32 = pieces.iter().map(interior_area).sum();
    let linked: f32 = graph.links.iter().map(|link| 2.0 * link.area).sum();
    assert!(
        (cut - linked).abs() < 1e-3 * cut,
        "cut faces {cut}, linked {linked}"
    );
    assert!(all_connected(&graph));

    // The same pieces always give the same graph, to the byte.
    let (again, again_seeds) = fracture_cells(&block, 12, 3, Pattern::Uniform);
    assert_eq!(
        fracture_graph(&again, &again_seeds).to_json(),
        graph.to_json()
    );
}

#[test]
fn a_part_left_whole_has_one_piece_and_no_links() {
    let block = Mesh::block(Vec3::ONE);
    let (pieces, seeds) = fracture_cells(&block, 1, 0, Pattern::Uniform);
    let graph = fracture_graph(&pieces, &seeds);
    assert_eq!(graph.pieces.len(), 1);
    assert!(graph.links.is_empty());
}

fn part(
    world: &mut World,
    name: &str,
    size: Vector3,
    position: Vector3,
    anchored: bool,
) -> InstanceId {
    let part = world.create(ClassName::Part).unwrap();
    world.set_name(part, name).unwrap();
    for (property, value) in [
        ("Size", Value::Vector3(size)),
        ("Position", Value::Vector3(position)),
        ("Anchored", Value::Bool(anchored)),
    ] {
        world.set_property(part, property, value).unwrap();
    }
    world.set_parent(part, Some(world.workspace())).unwrap();
    part
}

fn temp_project(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-fracture-graph-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a temp folder");
    folder
}

/// Generates `wall`'s pieces in `project` and reads its connections back.
fn generate_graph(world: &World, project: &std::path::Path, wall: InstanceId) -> FractureGraph {
    let assets = Assets::new(project);
    let settings = Settings {
        pieces: 24,
        seed: 7,
        ..Settings::default()
    };
    let path = generate_for(world, &assets, project, wall, &settings).unwrap();
    let file = fracture_graph_path(&path).expect("beside a .glb");
    assert_eq!(file, path.replace(".glb", ".json"));
    let text = std::fs::read_to_string(project.join(&file)).expect("Generate wrote it");
    let graph = FractureGraph::from_json(&text).unwrap();
    let whole = assets.model_blocking(&path).expect("the pieces load");
    let objects = axcenity_assets::list_objects(
        &std::fs::read(project.join(&path)).unwrap(),
        axcenity_assets::ModelFormat::Gltf,
    )
    .unwrap();
    let names: Vec<String> = objects
        .into_iter()
        .filter(|object| object.has_mesh())
        .map(|object| object.path)
        .collect();
    let graph_names: Vec<String> = graph
        .pieces
        .iter()
        .map(|piece| piece.name.clone())
        .collect();
    assert_eq!(
        graph_names, names,
        "one entry per piece, in the file's order"
    );
    assert!(whole.size.iter().all(|&s| s > 0.0));
    graph
}

#[test]
fn an_anchored_wall_rests_on_the_pieces_touching_the_floor() {
    let project = temp_project("wall");
    let mut world = World::new();
    part(
        &mut world,
        "Floor",
        Vector3::new(40.0, 1.0, 40.0),
        Vector3::new(0.0, -0.5, 0.0),
        true,
    );
    // Turned a quarter, so the pieces' file is placed with its rotation.
    let wall = part(
        &mut world,
        "Wall",
        Vector3::new(8.0, 6.0, 1.0),
        Vector3::new(3.0, 3.0, 0.0),
        true,
    );
    world
        .set_property(
            wall,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 90.0, 0.0)),
        )
        .unwrap();
    let graph = generate_graph(&world, &project, wall);
    assert!(!graph.supports.is_empty());
    // A piece rests on the floor exactly when its lowest point is the
    // wall's bottom (y = -3 in the wall's own space).
    let pieces = {
        let mesh = Mesh::block(Vec3::new(8.0, 6.0, 1.0));
        fracture_cells(&mesh, 24, 7, Pattern::Uniform).0
    };
    for (index, piece) in pieces.iter().enumerate() {
        let bottom = piece.bounds().0.y;
        let resting = graph.supports.contains(&(index as u32));
        assert_eq!(resting, bottom < -3.0 + 1e-3, "Piece{}", index + 1);
    }
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn a_loose_part_has_no_supports_and_an_anchored_one_in_the_air_rests_on_its_bottom() {
    let project = temp_project("loose");
    let mut world = World::new();
    part(
        &mut world,
        "Floor",
        Vector3::new(40.0, 1.0, 40.0),
        Vector3::new(0.0, -0.5, 0.0),
        true,
    );
    let crate_ = part(
        &mut world,
        "Crate",
        Vector3::new(2.0, 2.0, 2.0),
        Vector3::new(0.0, 1.0, 0.0),
        false,
    );
    assert!(generate_graph(&world, &project, crate_).supports.is_empty());

    let sign = part(
        &mut world,
        "Sign",
        Vector3::new(6.0, 3.0, 0.5),
        Vector3::new(0.0, 20.0, 0.0),
        true,
    );
    let graph = generate_graph(&world, &project, sign);
    let pieces = fracture_cells(
        &Mesh::block(Vec3::new(6.0, 3.0, 0.5)),
        24,
        7,
        Pattern::Uniform,
    )
    .0;
    let bottom: Vec<u32> = pieces
        .iter()
        .enumerate()
        .filter(|(_, piece)| piece.bounds().0.y < -1.5 + SUPPORT_REACH)
        .map(|(index, _)| index as u32)
        .collect();
    assert!(!bottom.is_empty());
    assert_eq!(graph.supports, bottom);
    let _ = std::fs::remove_dir_all(&project);
}

/// A piece rests on what any of its faces lies on, not only its corners
/// (2026-12-22): a roof of big pieces over two small posts rests on both.
/// Before, a piece whose corners all missed a post's top didn't rest on
/// it, and the roof rested on one post (the showcase's destruction).
#[test]
fn a_big_piece_over_a_small_post_rests_on_it() {
    let project = temp_project("posts");
    let mut world = World::new();
    for x in [-4.0, 4.0] {
        part(
            &mut world,
            "Post",
            Vector3::new(1.0, 6.0, 1.0),
            Vector3::new(x, 3.0, 0.0),
            true,
        );
    }
    let roof = part(
        &mut world,
        "Roof",
        Vector3::new(9.0, 1.0, 3.0),
        Vector3::new(0.0, 6.5, 0.0),
        true,
    );
    let graph = generate_graph(&world, &project, roof);
    let over = |side: f32| {
        graph.supports.iter().any(|&index| {
            let center = graph.pieces[index as usize].center;
            center[0] * side > 2.0
        })
    };
    assert!(
        over(-1.0),
        "nothing rests on the left post: {:?}",
        graph.supports
    );
    assert!(
        over(1.0),
        "nothing rests on the right post: {:?}",
        graph.supports
    );
    // Nothing between the posts rests on anything.
    for &index in &graph.supports {
        let center = graph.pieces[index as usize].center;
        assert!(center[0].abs() > 1.0, "Piece{} rests on air", index + 1);
    }
    let _ = std::fs::remove_dir_all(&project);
}
