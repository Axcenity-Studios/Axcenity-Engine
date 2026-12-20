//! What breaking throws up (Paul's showcase review, 2026-12-20).

use axcenity_core::{ClassName, Color3, InstanceId, Material, Value, Vector3, World};

use super::Particles;
use super::breaks::debris_of;

const FRAME: f32 = 1.0 / 60.0;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A Fracture piece of `material` in a `WallPieces` Model, anchored or not.
fn piece(world: &mut World, material: Material, anchored: bool) -> InstanceId {
    let model = world.create(ClassName::Model).unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    let piece = world.create(ClassName::MeshPart).unwrap();
    set(
        world,
        piece,
        "MeshId",
        Value::String("assets/models/Wall.fracture.glb#Piece3".into()),
    );
    set(
        world,
        piece,
        "Size",
        Value::Vector3(Vector3::new(1.5, 1.0, 1.0)),
    );
    set(
        world,
        piece,
        "Position",
        Value::Vector3(Vector3::new(2.0, 4.0, 0.0)),
    );
    // As physics leaves them on a piece.
    world
        .set_attribute(
            piece,
            "BrokeFromMaterial",
            Some(Value::String(material.as_str().into())),
        )
        .unwrap();
    world
        .set_attribute(
            piece,
            "BrokeFromColor",
            Some(Value::Color3(Color3 {
                r: 0.6,
                g: 0.3,
                b: 0.2,
            })),
        )
        .unwrap();
    set(world, piece, "Anchored", Value::Bool(anchored));
    world.set_parent(piece, Some(model)).unwrap();
    piece
}

#[test]
fn a_piece_let_go_bursts_into_dust_and_chips_by_its_material() {
    let mut world = World::new();
    let mut particles = Particles::new();
    particles.update(&world, FRAME);
    let brick = piece(&mut world, Material::Brick, true);
    particles.update(&world, FRAME);
    assert_eq!(
        particles.breaks.count(),
        0,
        "an anchored piece throws nothing"
    );
    set(&mut world, brick, "Anchored", Value::Bool(false));
    particles.update(&world, FRAME);
    let sprites: Vec<_> = particles.breaks.sprites().collect();
    assert!(sprites.len() >= 6, "{}", sprites.len());
    for sprite in &sprites {
        let p = sprite.position;
        assert!(
            (p.x - 2.0).abs() < 1.5 && (p.y - 4.0).abs() < 1.5,
            "from the piece: {p:?}"
        );
    }
    // Once only.
    let once = particles.breaks.count();
    particles.update(&world, FRAME);
    assert!(particles.breaks.count() <= once);
    // It settles: all gone within five seconds.
    for _ in 0..300 {
        particles.update(&world, FRAME);
    }
    assert_eq!(particles.breaks.count(), 0);
}

#[test]
fn a_piece_made_loose_bursts_and_pieces_there_at_the_start_dont() {
    let mut world = World::new();
    piece(&mut world, Material::Concrete, false);
    let mut particles = Particles::new();
    particles.update(&world, FRAME);
    assert_eq!(particles.breaks.count(), 0, "it broke before we looked");
    piece(&mut world, Material::Concrete, false);
    particles.update(&world, FRAME);
    assert!(particles.breaks.count() > 0);
}

#[test]
fn materials_break_into_their_own_debris() {
    let brick = debris_of(Material::Brick);
    let wood = debris_of(Material::Wood);
    let glass = debris_of(Material::Glass);
    let metal = debris_of(Material::Metal);
    // Masonry is dusty, wood splinters, glass glints, metal sparks.
    assert!(brick.dust > wood.dust && brick.dust_color[0] > brick.dust_color[2]);
    assert!(wood.chips > brick.chips);
    assert_eq!(glass.dust, 0.0);
    assert!(metal.glow > 1.0 && metal.chip_color.is_some());
}

#[test]
fn breaking_throws_nothing_up_while_a_world_is_edited() {
    let mut world = World::new();
    let mut particles = Particles::new();
    particles.set_splashes(false);
    particles.update(&world, FRAME);
    let brick = piece(&mut world, Material::Brick, true);
    particles.update(&world, FRAME);
    set(&mut world, brick, "Anchored", Value::Bool(false));
    particles.update(&world, FRAME);
    assert_eq!(particles.count(), 0);
}
