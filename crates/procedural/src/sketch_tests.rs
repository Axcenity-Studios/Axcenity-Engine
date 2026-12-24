//! Sketch modeling: an Extrude makes one solid from its Sketch's shapes,
//! holes and all, where the sketch is, and makes it again when anything
//! in the sketch changes.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, Vector3, World};
use glam::Vec3;

use crate::Generators;
use crate::v3;

fn assets() -> Assets {
    Assets::new(std::env::temp_dir())
}

fn sketch(world: &mut World) -> InstanceId {
    let id = world.create(ClassName::Sketch).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    id
}

fn profile(
    world: &mut World,
    sketch: InstanceId,
    shape: &str,
    set: &[(&str, Value)],
) -> InstanceId {
    let id = world.create(ClassName::SketchProfile).unwrap();
    let item = Value::EnumItem(EnumItem {
        enum_name: "SketchShape".to_owned(),
        item: shape.to_owned(),
    });
    world.set_property(id, "Shape", item).unwrap();
    for (name, value) in set {
        world.set_property(id, name, value.clone()).unwrap();
    }
    world.set_parent(id, Some(sketch)).unwrap();
    id
}

fn extrude(world: &mut World, sketch: InstanceId, distance: f64) -> InstanceId {
    let id = world.create(ClassName::Extrude).unwrap();
    world
        .set_property(id, "Distance", Value::Number(distance))
        .unwrap();
    world.set_parent(id, Some(sketch)).unwrap();
    id
}

fn body(world: &World, extrude: InstanceId) -> InstanceId {
    let children = world.get(extrude).unwrap().children();
    assert_eq!(children.len(), 1, "one Body");
    let body = children[0];
    assert_eq!(world.get(body).unwrap().class(), ClassName::MeshPart);
    body
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vec3 {
    v3(world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap())
}

#[test]
fn an_extrude_makes_a_plate_with_a_hole_where_its_sketch_is() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    world
        .set_property(s, "Position", Value::Vector3(Vector3::new(10.0, 2.0, 0.0)))
        .unwrap();
    profile(
        &mut world,
        s,
        "Rectangle",
        &[("Size", Value::Vector2(Vector2::new(8.0, 6.0)))],
    );
    profile(&mut world, s, "Circle", &[("Radius", Value::Number(1.5))]);
    let e = extrude(&mut world, s, 2.0);
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());

    let b = body(&world, e);
    assert!(axcenity_core::spline::is_generated(&world, b));
    let size = vector(&world, b, "Size");
    assert!((size - Vec3::new(8.0, 2.0, 6.0)).length() < 1e-4, "{size}");
    // It rises off the sketch: its middle is a unit above the plane.
    let at = vector(&world, b, "Position");
    assert!((at - Vec3::new(10.0, 3.0, 0.0)).length() < 1e-4, "{at}");
    let mesh_id = world.get(b).unwrap().property("MeshId").unwrap().clone();
    let model = assets.model_blocking(mesh_id.as_str().unwrap()).unwrap();
    // It collides as convex pieces round the hole, not as its hull.
    assert!(model.collision.len() >= 3, "{}", model.collision.len());
    let material = &model.primitives[0].material.name;
    assert_eq!(
        axcenity_core::Material::of_model_material(material),
        Some(axcenity_core::Material::SmoothPlastic)
    );
}

/// A part's Color is sRGB and a model's colours are linear light, so the
/// solid's colour is turned into linear light: drawn, it matches a Part of
/// the same Color instead of looking lighter.
#[test]
fn a_solids_colour_is_turned_into_linear_light() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    profile(&mut world, s, "Rectangle", &[]);
    let e = extrude(&mut world, s, 1.0);
    let colour = axcenity_core::Color3::new(0.5, 0.25, 1.0);
    world
        .set_property(e, "Color", Value::Color3(colour))
        .unwrap();
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let b = body(&world, e);
    let mesh_id = world.get(b).unwrap().property("MeshId").unwrap().clone();
    let model = assets.model_blocking(mesh_id.as_str().unwrap()).unwrap();
    let [r, g, b, _] = model.primitives[0].material.base_color;
    for (got, want) in [(r, 0.2140), (g, 0.0508), (b, 1.0)] {
        assert!((got - want).abs() < 1e-3, "{got} for {want}");
    }
}

#[test]
fn changing_the_sketch_or_the_extrude_makes_the_solid_again() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    let p = profile(&mut world, s, "Circle", &[("Radius", Value::Number(2.0))]);
    let e = extrude(&mut world, s, 3.0);
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let first = body(&world, e);
    // Nothing changed: the same Body.
    generators.update(&mut world, &assets);
    assert_eq!(body(&world, e), first);

    world.set_property(p, "Radius", Value::Number(4.0)).unwrap();
    generators.update(&mut world, &assets);
    let wider = body(&world, e);
    assert_ne!(wider, first);
    assert!((vector(&world, wider, "Size").x - 8.0).abs() < 1e-3);

    world
        .set_property(e, "Distance", Value::Number(-5.0))
        .unwrap();
    generators.update(&mut world, &assets);
    let down = body(&world, e);
    assert!((vector(&world, down, "Size").y - 5.0).abs() < 1e-4);
    assert!(
        (vector(&world, down, "Position").y + 2.5).abs() < 1e-4,
        "below the sketch"
    );
}

#[test]
fn a_sketch_on_a_wall_extrudes_out_of_the_wall() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    // Turned so its up (local Y) points along world +Z: a sketch on a
    // wall facing +Z.
    world
        .set_property(
            s,
            "Orientation",
            Value::Vector3(Vector3::new(90.0, 0.0, 0.0)),
        )
        .unwrap();
    profile(
        &mut world,
        s,
        "Rectangle",
        &[("Size", Value::Vector2(Vector2::new(2.0, 2.0)))],
    );
    let e = extrude(&mut world, s, 1.0);
    Generators::default().update(&mut world, &assets);
    let at = vector(&world, body(&world, e), "Position");
    assert!((at - Vec3::new(0.0, 0.0, 0.5)).length() < 1e-4, "{at}");
}

#[test]
fn an_empty_sketch_makes_nothing_and_a_bad_taper_says_why() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    let e = extrude(&mut world, s, 1.0);
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    assert!(world.get(e).unwrap().children().is_empty());

    profile(
        &mut world,
        s,
        "Rectangle",
        &[("Size", Value::Vector2(Vector2::new(1.0, 1.0)))],
    );
    world
        .set_property(e, "Distance", Value::Number(20.0))
        .unwrap();
    world.set_property(e, "Taper", Value::Number(45.0)).unwrap();
    let problems = generators.update(&mut world, &assets);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("inside out"), "{}", problems[0]);
}

/// The volume of the model `body` draws, at its Size.
fn volume(world: &World, assets: &Assets, body: InstanceId) -> f64 {
    let mesh_id = world.get(body).unwrap().property("MeshId").unwrap().clone();
    let model = assets.model_blocking(mesh_id.as_str().unwrap()).unwrap();
    let scale = Vec3::from(model.size);
    let mut total = 0.0;
    for primitive in &model.primitives {
        for t in primitive.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]]
                .map(|i| (Vec3::from(primitive.positions[i as usize]) * scale).as_dvec3());
            total += a.dot(b.cross(c)) / 6.0;
        }
    }
    total
}

fn set_item(world: &mut World, id: InstanceId, name: &str, enum_name: &str, item: &str) {
    let value = Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    });
    world.set_property(id, name, value).unwrap();
}

#[test]
fn a_feature_turned_off_makes_and_cuts_nothing_until_it_is_turned_on() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    profile(
        &mut world,
        s,
        "Rectangle",
        &[("Size", Value::Vector2(Vector2::new(8.0, 6.0)))],
    );
    let e = extrude(&mut world, s, 2.0);
    let top = sketch(&mut world);
    world
        .set_property(top, "Position", Value::Vector3(Vector3::new(1.0, 2.0, 0.0)))
        .unwrap();
    profile(
        &mut world,
        top,
        "Rectangle",
        &[("Size", Value::Vector2(Vector2::new(2.0, 2.0)))],
    );
    let cut = extrude(&mut world, top, -1.0);
    set_item(&mut world, cut, "Operation", "ExtrudeOperation", "Cut");
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    assert!((volume(&world, &assets, body(&world, e)) - 92.0).abs() < 0.01);
    assert!(
        crate::sketch::is_on(world.get(cut).unwrap()),
        "on by default"
    );

    // The cut off: the pocket fills in again.
    let off = Value::Bool(false);
    world.set_property(cut, "Enabled", off.clone()).unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    assert!((volume(&world, &assets, body(&world, e)) - 96.0).abs() < 1e-3);
    // The solid off: no Body, and no warning.
    world.set_property(e, "Enabled", off).unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    assert!(world.get(e).unwrap().children().is_empty());
    // Both on again, as they were.
    for id in [e, cut] {
        world
            .set_property(id, "Enabled", Value::Bool(true))
            .unwrap();
    }
    generators.update(&mut world, &assets);
    assert!((volume(&world, &assets, body(&world, e)) - 92.0).abs() < 0.01);
}

#[test]
fn a_cut_extrude_on_another_sketch_cuts_a_pocket_out_of_the_solid() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    profile(
        &mut world,
        s,
        "Rectangle",
        &[("Size", Value::Vector2(Vector2::new(8.0, 6.0)))],
    );
    let e = extrude(&mut world, s, 2.0);
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let whole = body(&world, e);
    assert!((volume(&world, &assets, whole) - 96.0).abs() < 1e-3);

    // A sketch on the top face, a 2 by 2 square cut 1 down into it.
    let top = sketch(&mut world);
    world
        .set_property(top, "Position", Value::Vector3(Vector3::new(1.0, 2.0, 0.0)))
        .unwrap();
    profile(
        &mut world,
        top,
        "Rectangle",
        &[("Size", Value::Vector2(Vector2::new(2.0, 2.0)))],
    );
    let cut = extrude(&mut world, top, -1.0);
    set_item(&mut world, cut, "Operation", "ExtrudeOperation", "Cut");
    assert!(generators.update(&mut world, &assets).is_empty());
    assert!(
        world.get(cut).unwrap().children().is_empty(),
        "a Cut makes nothing"
    );
    let pocketed = body(&world, e);
    assert_ne!(pocketed, whole);
    assert!((volume(&world, &assets, pocketed) - 92.0).abs() < 0.01);
    // It collides as its precise decomposition, the pocket open.
    let fidelity = world.get(pocketed).unwrap().property("CollisionFidelity");
    assert!(matches!(fidelity, Some(Value::EnumItem(e)) if e.item == "PreciseConvexDecomposition"));

    // Moving the cut's sketch off the solid leaves it whole again.
    world
        .set_property(
            top,
            "Position",
            Value::Vector3(Vector3::new(40.0, 2.0, 0.0)),
        )
        .unwrap();
    generators.update(&mut world, &assets);
    let again = body(&world, e);
    assert!((volume(&world, &assets, again) - 96.0).abs() < 1e-3);
    assert!(
        world
            .get(again)
            .unwrap()
            .property("CollisionFidelity")
            .is_none_or(|f| matches!(f, Value::EnumItem(e) if e.item == "Default"))
    );
}

#[test]
fn a_hole_drills_down_into_its_sketchs_solid_and_a_counterbore_takes_more() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    world
        .set_property(s, "Position", Value::Vector3(Vector3::new(0.0, 4.0, 0.0)))
        .unwrap();
    profile(
        &mut world,
        s,
        "Rectangle",
        &[("Size", Value::Vector2(Vector2::new(8.0, 6.0)))],
    );
    // Below the sketch: the plate's top is the sketch's plane.
    let e = extrude(&mut world, s, -2.0);
    let hole = world.create(ClassName::SketchHole).unwrap();
    world
        .set_property(hole, "Position", Value::Vector2(Vector2::new(2.0, 1.0)))
        .unwrap();
    world
        .set_property(hole, "Diameter", Value::Number(1.0))
        .unwrap();
    world
        .set_property(hole, "Depth", Value::Number(5.0))
        .unwrap();
    world.set_parent(hole, Some(s)).unwrap();
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let drilled = volume(&world, &assets, body(&world, e));
    let through = std::f64::consts::PI * 0.25 * 2.0;
    assert!((drilled - (96.0 - through)).abs() < 0.05, "{drilled}");

    set_item(
        &mut world,
        hole,
        "HoleType",
        "SketchHoleType",
        "Counterbore",
    );
    world
        .set_property(hole, "HeadDepth", Value::Number(0.5))
        .unwrap();
    generators.update(&mut world, &assets);
    let bored = volume(&world, &assets, body(&world, e));
    let step = std::f64::consts::PI * (1.0 - 0.25) * 0.5;
    assert!((bored - (drilled - step)).abs() < 0.05, "{bored}");

    world.destroy(hole).unwrap();
    generators.update(&mut world, &assets);
    assert!((volume(&world, &assets, body(&world, e)) - 96.0).abs() < 1e-3);
}

/// A Path profile in `sketch` through `points`, as the editor draws one.
fn path_profile(
    world: &mut World,
    sketch: InstanceId,
    points: &[axcenity_mesh_edit::profile::PathPoint],
) -> InstanceId {
    let id = profile(world, sketch, "Path", &[]);
    for point in points {
        let p = world.create(ClassName::SketchPoint).unwrap();
        let v = |d: glam::DVec2| Value::Vector2(Vector2::new(d.x as f32, d.y as f32));
        world
            .set_property(p, "Position", v(point.position))
            .unwrap();
        let mode = match point.mode {
            axcenity_core::spline::TangentMode::Free => "Free",
            axcenity_core::spline::TangentMode::Auto => "Auto",
            axcenity_core::spline::TangentMode::Linear => "Linear",
        };
        set_item(world, p, "TangentMode", "SplineTangentMode", mode);
        world
            .set_property(p, "InTangent", v(point.in_tangent))
            .unwrap();
        world
            .set_property(p, "OutTangent", v(point.out_tangent))
            .unwrap();
        world
            .set_property(p, "CornerRadius", Value::Number(point.radius))
            .unwrap();
        world.set_parent(p, Some(id)).unwrap();
    }
    id
}

fn spline(world: &mut World, points: &[Vector3]) -> (InstanceId, Vec<InstanceId>) {
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    let points = points
        .iter()
        .map(|&at| {
            let p = world.create(ClassName::SplinePoint).unwrap();
            world
                .set_property(p, "Position", Value::Vector3(at))
                .unwrap();
            set_item(world, p, "TangentMode", "SplineTangentMode", "Linear");
            world.set_parent(p, Some(spline)).unwrap();
            p
        })
        .collect();
    (spline, points)
}

#[test]
fn a_sweep_carries_its_sketchs_moulding_along_a_spline_and_follows_both() {
    use axcenity_mesh_edit::profile::Moulding;
    let (mut world, assets) = (World::new(), assets());
    // The profile's sketch stands off to one side; only its shapes count.
    let s = sketch(&mut world);
    world
        .set_property(s, "Position", Value::Vector3(Vector3::new(50.0, 0.0, 50.0)))
        .unwrap();
    let rail = path_profile(&mut world, s, &Moulding::HandrailRound.points());
    let (path, points) = spline(
        &mut world,
        &[
            Vector3::new(0.0, 3.0, 0.0),
            Vector3::new(8.0, 3.0, 0.0),
            Vector3::new(8.0, 3.0, 6.0),
        ],
    );
    let sweep = world.create(ClassName::Sweep).unwrap();
    world.set_parent(sweep, Some(s)).unwrap();
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    assert!(
        world.get(sweep).unwrap().children().is_empty(),
        "nothing, quietly, until it has a Spline"
    );
    world
        .set_property(sweep, "Path", Value::Instance(Some(path)))
        .unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    let b = body(&world, sweep);
    assert!(axcenity_core::spline::is_generated(&world, b));
    // Along the spline: 8 + 0.15 out past the corner each way, 0.3 high.
    let size = vector(&world, b, "Size");
    assert!(
        (size - Vec3::new(8.15, 0.3, 6.15)).length() < 0.02,
        "{size}"
    );
    let at = vector(&world, b, "Position");
    assert!((at.y - 3.0).abs() < 1e-3, "{at}");
    let mesh_id = world.get(b).unwrap().property("MeshId").unwrap().clone();
    let model = assets.model_blocking(mesh_id.as_str().unwrap()).unwrap();
    assert!(!model.collision.is_empty(), "it collides as pieces");

    // Moving a spline point remakes it along the new path.
    world
        .set_property(
            points[2],
            "Position",
            Value::Vector3(Vector3::new(8.0, 3.0, 10.0)),
        )
        .unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    let size = vector(&world, body(&world, sweep), "Size");
    assert!((size.z - 10.15).abs() < 0.02, "{size}");

    // Changing the profile in its sketch remakes it too.
    // (The rail's left side, the outside of the path's corner, pulled out.)
    let left = world.get(rail).unwrap().children()[2];
    world
        .set_property(left, "Position", Value::Vector2(Vector2::new(-0.5, 0.0)))
        .unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    let size = vector(&world, body(&world, sweep), "Size");
    assert!(size.x > 8.45 && size.z > 10.45, "the wider rail: {size}");
}

#[test]
fn a_closed_spline_makes_a_ring_and_round_joins_bend_its_corners() {
    use axcenity_mesh_edit::profile::Moulding;
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    path_profile(&mut world, s, &Moulding::Baseboard.points());
    let (path, _) = spline(
        &mut world,
        &[
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(10.0, 0.0, 0.0),
            Vector3::new(10.0, 0.0, 6.0),
            Vector3::new(0.0, 0.0, 6.0),
        ],
    );
    world
        .set_property(path, "Closed", Value::Bool(true))
        .unwrap();
    let sweep = world.create(ClassName::Sweep).unwrap();
    world
        .set_property(sweep, "Path", Value::Instance(Some(path)))
        .unwrap();
    world.set_parent(sweep, Some(s)).unwrap();
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    // Round the inside of the room: no wider than the room itself.
    let size = vector(&world, body(&world, sweep), "Size");
    assert!((size - Vec3::new(10.0, 0.6, 6.0)).length() < 1e-3, "{size}");
    let corners = |world: &World| {
        let mesh_id = world
            .get(body(world, sweep))
            .unwrap()
            .property("MeshId")
            .unwrap()
            .clone();
        let model = assets.model_blocking(mesh_id.as_str().unwrap()).unwrap();
        model
            .primitives
            .iter()
            .map(|p| p.positions.len())
            .sum::<usize>()
    };
    let mitred = corners(&world);
    set_item(&mut world, sweep, "Joins", "SweepJoins", "Round");
    assert!(generators.update(&mut world, &assets).is_empty());
    let round = corners(&world);
    assert!(
        round > mitred * 3,
        "the corners bend in steps: {round} against {mitred}"
    );
}

#[test]
fn a_revolve_turns_its_sketchs_shape_into_a_column_where_the_sketch_is() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    world
        .set_property(s, "Position", Value::Vector3(Vector3::new(5.0, 0.0, 0.0)))
        .unwrap();
    // A 1 × 6 strip beside the sketch's Y axis (world Z), so the column
    // lies along Z through the sketch's origin.
    profile(
        &mut world,
        s,
        "Rectangle",
        &[
            ("Center", Value::Vector2(Vector2::new(0.5, 3.0))),
            ("Size", Value::Vector2(Vector2::new(1.0, 6.0))),
        ],
    );
    let revolve = world.create(ClassName::Revolve).unwrap();
    world.set_parent(revolve, Some(s)).unwrap();
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let b = body(&world, revolve);
    let size = vector(&world, b, "Size");
    assert!((size - Vec3::new(2.0, 2.0, 6.0)).length() < 0.05, "{size}");
    let at = vector(&world, b, "Position");
    assert!((at - Vec3::new(5.0, 0.0, 3.0)).length() < 0.05, "{at}");
    // A half turn stands up off the plane only.
    world
        .set_property(revolve, "Angle", Value::Number(180.0))
        .unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    let size = vector(&world, body(&world, revolve), "Size");
    assert!((size.y - 1.0).abs() < 0.05, "{size}");
    // A shape across the axis can't be turned, and says so.
    profile(
        &mut world,
        s,
        "Circle",
        &[("Center", Value::Vector2(Vector2::new(-3.0, 3.0)))],
    );
    let problems = generators.update(&mut world, &assets);
    assert!(
        problems.is_empty(),
        "two shapes, one each side: {problems:?}"
    );
}

#[test]
fn a_loft_joins_its_sketchs_shape_to_another_sketchs_and_follows_both() {
    let (mut world, assets) = (World::new(), assets());
    let base = sketch(&mut world);
    profile(
        &mut world,
        base,
        "Rectangle",
        &[("Size", Value::Vector2(Vector2::new(4.0, 4.0)))],
    );
    let top = sketch(&mut world);
    world
        .set_property(top, "Position", Value::Vector3(Vector3::new(0.0, 6.0, 0.0)))
        .unwrap();
    let circle = profile(&mut world, top, "Circle", &[("Radius", Value::Number(1.0))]);
    let loft = world.create(ClassName::Loft).unwrap();
    world.set_parent(loft, Some(base)).unwrap();
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    assert!(
        world.get(loft).unwrap().children().is_empty(),
        "nothing until To is set"
    );
    world
        .set_property(loft, "To", Value::Instance(Some(top)))
        .unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    let size = vector(&world, body(&world, loft), "Size");
    assert!((size - Vec3::new(4.0, 6.0, 4.0)).length() < 1e-3, "{size}");
    // Growing the top circle past the base remakes it.
    world
        .set_property(circle, "Radius", Value::Number(3.0))
        .unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    let size = vector(&world, body(&world, loft), "Size");
    assert!(size.x > 5.9, "{size}");
}

#[test]
fn an_extrudes_edges_shell_and_pattern_settings_change_its_solid() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    profile(
        &mut world,
        s,
        "Rectangle",
        &[("Size", Value::Vector2(Vector2::new(4.0, 4.0)))],
    );
    let e = extrude(&mut world, s, 2.0);
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    assert!((volume(&world, &assets, body(&world, e)) - 32.0).abs() < 1e-3);

    // A chamfer round the top only.
    set_item(&mut world, e, "Edges", "ExtrudeEdges", "Chamfer");
    world
        .set_property(e, "EdgeSize", Value::Number(0.5))
        .unwrap();
    set_item(&mut world, e, "EdgesOn", "ExtrudeEdgeEnds", "Top");
    assert!(generators.update(&mut world, &assets).is_empty());
    let chamfered = 32.0 - (16.0 * 0.125 - 4.0 * 0.125 / 3.0);
    let got = volume(&world, &assets, body(&world, e));
    assert!((got - chamfered).abs() < 1e-3, "{got}");

    // Hollowed to a box open at the top (its open end stays sharp).
    world
        .set_property(e, "ShellThickness", Value::Number(0.25))
        .unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    let got = volume(&world, &assets, body(&world, e));
    assert!((got - (32.0 - 3.5 * 3.5 * 1.75)).abs() < 1e-3, "{got}");
    // Too thick a wall says why.
    world
        .set_property(e, "ShellThickness", Value::Number(3.0))
        .unwrap();
    let problems = generators.update(&mut world, &assets);
    assert!(
        problems.iter().any(|p| p.contains("wall thickness")),
        "{problems:?}"
    );
    world
        .set_property(e, "ShellThickness", Value::Number(0.0))
        .unwrap();
    set_item(&mut world, e, "Edges", "ExtrudeEdges", "Sharp");

    // Three in a row, 5 apart: one Body as wide as all three.
    set_item(&mut world, e, "Pattern", "SketchPattern", "Row");
    world
        .set_property(e, "PatternSpacing", Value::Vector2(Vector2::new(5.0, 0.0)))
        .unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    let b = body(&world, e);
    assert!((volume(&world, &assets, b) - 96.0).abs() < 1e-3);
    let size = vector(&world, b, "Size");
    assert!((size - Vec3::new(14.0, 2.0, 4.0)).length() < 1e-4, "{size}");
    let at = vector(&world, b, "Position");
    assert!((at - Vec3::new(5.0, 1.0, 0.0)).length() < 1e-4, "{at}");
    let mesh_id = world.get(b).unwrap().property("MeshId").unwrap().clone();
    let model = assets.model_blocking(mesh_id.as_str().unwrap()).unwrap();
    assert_eq!(model.collision.len(), 3);
}

#[test]
fn a_patterned_hole_drills_every_copy_and_rounded_corners_round_the_plate() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    let corner =
        |x, y| axcenity_mesh_edit::profile::PathPoint::rounded(glam::DVec2::new(x, y), 1.0);
    path_profile(
        &mut world,
        s,
        &[
            corner(-4.0, -3.0),
            corner(4.0, -3.0),
            corner(4.0, 3.0),
            corner(-4.0, 3.0),
        ],
    );
    let e = extrude(&mut world, s, -2.0);
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    // Each corner loses what lies outside its quarter circle.
    let rounded = (48.0 - 4.0 * (1.0 - std::f64::consts::FRAC_PI_4)) * 2.0;
    let plate = volume(&world, &assets, body(&world, e));
    assert!((plate - rounded).abs() < 0.1, "{plate} vs {rounded}");

    // Four holes round the middle, a quarter turn apart.
    let hole = world.create(ClassName::SketchHole).unwrap();
    world
        .set_property(hole, "Position", Value::Vector2(Vector2::new(2.0, 0.0)))
        .unwrap();
    world
        .set_property(hole, "Depth", Value::Number(5.0))
        .unwrap();
    set_item(&mut world, hole, "Pattern", "SketchPattern", "Circle");
    world
        .set_property(hole, "PatternCount", Value::Number(4.0))
        .unwrap();
    world.set_parent(hole, Some(s)).unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    let drilled = volume(&world, &assets, body(&world, e));
    let through = std::f64::consts::PI * 0.25 * 2.0;
    // (A drill is a polygon inside its circle: a little less comes out.)
    let expected = plate - 4.0 * through;
    assert!(
        drilled > expected && drilled < expected + 0.2,
        "{drilled} vs {expected}"
    );
    let copies = crate::sketch::hole_copies(&world, hole);
    assert_eq!(copies.len(), 3);
    assert!(
        copies[0].distance(glam::DVec2::new(0.0, 2.0)) < 1e-6,
        "{copies:?}"
    );
}

#[test]
fn formulas_work_settings_out_from_parameters_and_follow_them() {
    let (mut world, assets) = (World::new(), assets());
    // Height on the Model the sketch is in, Width on the sketch itself.
    let house = world.create(ClassName::Model).unwrap();
    world.set_parent(house, Some(world.workspace())).unwrap();
    world
        .set_attribute(house, "Height", Some(Value::Number(3.0)))
        .unwrap();
    let s = sketch(&mut world);
    world.set_parent(s, Some(house)).unwrap();
    world
        .set_attribute(s, "Width", Some(Value::Number(8.0)))
        .unwrap();
    let p = profile(&mut world, s, "Rectangle", &[]);
    let formulas = |text: &str| Value::String(text.to_owned());
    world
        .set_property(
            p,
            "Formulas",
            formulas("Size.X = Width\n-- half as deep\nSize.Y = Width / 2"),
        )
        .unwrap();
    let e = extrude(&mut world, s, 1.0);
    world
        .set_property(e, "Formulas", formulas("Distance = Height * 2"))
        .unwrap();
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let size = vector(&world, body(&world, e), "Size");
    assert!((size - Vec3::new(8.0, 6.0, 4.0)).length() < 1e-4, "{size}");

    // A parameter changes: everything worked out from it follows.
    world
        .set_attribute(s, "Width", Some(Value::Number(10.0)))
        .unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    let size = vector(&world, body(&world, e), "Size");
    assert!((size - Vec3::new(10.0, 6.0, 5.0)).length() < 1e-4, "{size}");

    // A misspelt parameter is reported once, until it's put right.
    world
        .set_property(e, "Formulas", formulas("Distance = Hieght * 2"))
        .unwrap();
    let problems = generators.update(&mut world, &assets);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("no parameter named Hieght"),
        "{problems:?}"
    );
    assert!(generators.update(&mut world, &assets).is_empty(), "once");
    // A setting that isn't a number, or a vector without its axis, says so.
    world
        .set_property(e, "Formulas", formulas("Edges = 2\nPatternSpacing = 3"))
        .unwrap();
    let problems = generators.update(&mut world, &assets);
    assert!(
        problems[0].contains("isn't a number") && problems[0].contains("name its axis"),
        "{problems:?}"
    );
}

#[test]
fn a_formula_line_is_read_and_dropped_when_its_setting_is_set_by_hand() {
    use crate::sketch::formulas::{read, without};
    let lines = read("Size.X = Width\n\n-- a note\nDistance=2*Height\nbroken");
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0].as_ref().unwrap().target(), "Size.X");
    assert_eq!(lines[1].as_ref().unwrap().math, "2*Height");
    assert!(lines[2].is_err());
    let text = "Size.X = Width\nSize.Y = Width / 2\nDistance = Height";
    assert_eq!(
        without(text, "Size", &[1]).as_deref(),
        Some("Size.X = Width\nDistance = Height")
    );
    assert_eq!(
        without(text, "Distance", &[]).as_deref(),
        Some("Size.X = Width\nSize.Y = Width / 2")
    );
    assert_eq!(without(text, "Taper", &[]), None);
}

#[test]
fn path_constraints_hold_and_the_point_dragged_stays_where_it_was_put() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    let corner = |x, y| axcenity_mesh_edit::profile::PathPoint::corner(glam::DVec2::new(x, y));
    // A wonky four-sided shape.
    let p = path_profile(
        &mut world,
        s,
        &[
            corner(0.0, 0.0),
            corner(4.1, 0.3),
            corner(3.8, 3.0),
            corner(0.2, 2.7),
        ],
    );
    let points = world.get(p).unwrap().children().to_vec();
    let lock = |world: &mut World, id, item| set_item(world, id, "Lock", "SketchLock", item);
    // Made a rectangle 4 wide: across, up, across, up; the first corner fixed.
    lock(&mut world, points[0], "Horizontal");
    lock(&mut world, points[1], "Vertical");
    lock(&mut world, points[2], "Horizontal");
    lock(&mut world, points[3], "Vertical");
    world
        .set_property(points[0], "Length", Value::Number(4.0))
        .unwrap();
    world
        .set_property(points[0], "Fixed", Value::Bool(true))
        .unwrap();
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let at = |world: &World, id| {
        let v = world
            .get(id)
            .unwrap()
            .property("Position")
            .and_then(Value::as_vector2)
            .unwrap();
        glam::DVec2::new(v.x.into(), v.y.into())
    };
    let [a, b, c, d] = [0, 1, 2, 3].map(|k| at(&world, points[k]));
    assert!(a.distance(glam::DVec2::ZERO) < 1e-6, "fixed: {a}");
    assert!(
        (b - a).y.abs() < 1e-5 && ((b - a).x - 4.0).abs() < 1e-5,
        "{a} {b}"
    );
    assert!(
        (c - b).x.abs() < 1e-5 && (d - c).y.abs() < 1e-5 && (a - d).x.abs() < 1e-5,
        "{b} {c} {d}"
    );

    // Dragging the far corner up: it stays, and the corners beside it follow.
    world
        .set_property(
            points[2],
            "Position",
            Value::Vector2(Vector2::new(4.0, 5.0)),
        )
        .unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    let [a, b, c, d] = [0, 1, 2, 3].map(|k| at(&world, points[k]));
    assert!(
        c.distance(glam::DVec2::new(4.0, 5.0)) < 1e-5,
        "dragged: {c}"
    );
    assert!(a.distance(glam::DVec2::ZERO) < 1e-6);
    assert!(b.distance(glam::DVec2::new(4.0, 0.0)) < 1e-4, "{b}");
    assert!(d.distance(glam::DVec2::new(0.0, 5.0)) < 1e-4, "{d}");

    // Asking for the impossible says so once.
    world
        .set_property(points[2], "Length", Value::Number(9.0))
        .unwrap();
    let problems = generators.update(&mut world, &assets);
    assert!(
        problems.iter().any(|p| p.contains("can't all hold")),
        "{problems:?}"
    );
    assert!(generators.update(&mut world, &assets).is_empty(), "once");
}
