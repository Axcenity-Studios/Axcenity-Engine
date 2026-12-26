//! Built-in vehicles: sizes, closed bodies, every part where it belongs.

use crate::vehicles::{self, Look};

#[test]
fn every_built_in_vehicle_is_made_at_its_real_size() {
    for kind in vehicles::KINDS {
        let vehicle = (kind.build)();
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (look, body) in &vehicle.body.bodies {
            if *look == Look::Paint {
                for p in &body.positions {
                    for k in 0..3 {
                        lo[k] = lo[k].min(p[k]);
                        hi[k] = hi[k].max(p[k]);
                    }
                }
            }
        }
        let size = [0, 1, 2].map(|k| hi[k] - lo[k]);
        eprintln!("{}: {size:?}", kind.name);
        assert!(size[2] > 3.0 && size[2] < 13.0, "{}", kind.name);
        assert!(size[0] > 1.5 && size[0] < 2.7, "{}", kind.name);
    }
}

/// Writes each vehicle as an OBJ with a group per look, for looking at
/// outside the engine: `cargo test -p axcenity-procedural dump_vehicles
/// -- --ignored`.
#[test]
#[ignore]
fn dump_vehicles() {
    use std::fmt::Write;
    for kind in vehicles::KINDS {
        let vehicle = (kind.build)();
        let mut parts = vec![("body", vehicle.body.clone())];
        parts.push(("wheel", vehicle.wheel.clone()));
        parts.push(("steering", vehicle.steering_wheel.clone()));
        for (part, mesh) in parts {
            let mut obj = String::new();
            let mut base = 1;
            for (look, body) in &mesh.bodies {
                writeln!(obj, "g {}", look.name()).unwrap();
                for p in &body.positions {
                    writeln!(obj, "v {} {} {}", p[0], p[1], p[2]).unwrap();
                }
                for n in &body.normals {
                    writeln!(obj, "vn {} {} {}", n[0], n[1], n[2]).unwrap();
                }
                for t in body.indices.chunks_exact(3) {
                    let [a, b, c] = [t[0], t[1], t[2]].map(|i| i as usize + base);
                    writeln!(obj, "f {a}//{a} {b}//{b} {c}//{c}").unwrap();
                }
                base += body.positions.len();
            }
            let path = std::env::temp_dir().join(format!("vehicle_{}_{part}.obj", kind.name));
            std::fs::write(&path, obj).unwrap();
            eprintln!("{} triangles -> {}", mesh.triangles(), path.display());
        }
    }
}

/// Each vehicle's files load back as models the size their MeshParts
/// are given, centred, the body with the pieces it collides as.
#[test]
fn every_built_in_vehicle_s_files_load_at_their_parts_sizes() {
    use axcenity_core::{ClassName, Value, Vector3, World};
    for kind in vehicles::KINDS {
        let vehicle = (kind.build)();
        let files = vehicles::place::files(&vehicle);
        // The model files' folder, with the cabin's maps beside them.
        let folder = std::env::temp_dir().join(format!("vehicle-files-{}", kind.name));
        let maps = folder.join(vehicles::place::TEXTURES_FOLDER);
        std::fs::create_dir_all(&maps).unwrap();
        let built_in =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/vehicles/textures");
        for name in vehicles::place::texture_files() {
            std::fs::copy(built_in.join(&name), maps.join(&name)).unwrap();
        }
        let mut world = World::new();
        let model = vehicles::place::build(
            &mut world,
            &vehicle,
            "assets/vehicles/Test",
            Vector3::new(0.0, 0.0, 0.0),
        );
        world.set_parent(model, Some(world.workspace())).unwrap();
        for (name, bytes) in &files {
            let loaded =
                axcenity_assets::load_model(bytes, &folder, axcenity_assets::ModelFormat::Gltf)
                    .unwrap_or_else(|e| panic!("{} {name}: {e}", kind.name));
            for k in 0..3 {
                assert!(
                    loaded.center[k].abs() < 0.02,
                    "{} {name} is off its middle: {:?}",
                    kind.name,
                    loaded.center
                );
            }
            let mesh_id = format!("assets/vehicles/Test/{name}");
            let parts: Vec<_> = world
                .descendants_iter(model)
                .filter(|&id| {
                    world
                        .get(id)
                        .and_then(|i| i.property("MeshId"))
                        .and_then(Value::as_str)
                        == Some(mesh_id.as_str())
                })
                .collect();
            assert!(
                !parts.is_empty(),
                "{} has no part showing {name}",
                kind.name
            );
            for id in parts {
                let size = world
                    .get(id)
                    .and_then(|i| i.property("Size"))
                    .and_then(Value::as_vector3)
                    .unwrap();
                for (k, s) in [size.x, size.y, size.z].into_iter().enumerate() {
                    assert!(
                        (s - loaded.size[k]).abs() < 0.02,
                        "{} {name}: part {size:?} file {:?}",
                        kind.name,
                        loaded.size
                    );
                }
            }
            if *name == vehicles::place::BODY_FILE {
                assert!(
                    !loaded.collision.is_empty(),
                    "{}'s body collides as its pieces",
                    kind.name
                );
            }
        }
        let count = |class: ClassName| {
            world
                .descendants_iter(model)
                .filter(|&id| world.get(id).is_some_and(|i| i.class() == class))
                .count()
        };
        assert_eq!(count(ClassName::VehicleSeat), 1);
        assert_eq!(count(ClassName::Seat), vehicle.seats.len() - 1);
        assert_eq!(count(ClassName::VehicleWheel), vehicle.wheels.len());
        assert_eq!(count(ClassName::ProximityPrompt), vehicle.seats.len());
    }
}
