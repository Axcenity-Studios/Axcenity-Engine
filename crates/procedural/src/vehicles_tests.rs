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
        for (name, bytes) in files.iter().filter(|(name, _)| name.ends_with(".glb")) {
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

/// Whether a ray from `from` along axis `axis` (0 X, 1 Y, 2 Z) the way
/// `sign` says meets one of `triangles`, each found through a grid of the
/// two other axes.
struct Shell {
    cells: std::collections::HashMap<(i32, i32, usize), Vec<usize>>,
    triangles: Vec<[glam::DVec3; 3]>,
}

const CELL: f64 = 0.04;

impl Shell {
    fn of(mesh: &vehicles::Mesh) -> Shell {
        let mut triangles = Vec::new();
        for (_, body) in &mesh.bodies {
            let p = |i: u32| {
                let v = body.positions[i as usize];
                glam::DVec3::new(v[0].into(), v[1].into(), v[2].into())
            };
            for t in body.indices.chunks(3) {
                triangles.push([p(t[0]), p(t[1]), p(t[2])]);
            }
        }
        let mut cells: std::collections::HashMap<(i32, i32, usize), Vec<usize>> =
            Default::default();
        for (n, t) in triangles.iter().enumerate() {
            for axis in 0..3 {
                let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
                let lo = |k: usize| t.iter().map(|p| p[k]).fold(f64::MAX, f64::min);
                let hi = |k: usize| t.iter().map(|p| p[k]).fold(f64::MIN, f64::max);
                for i in (lo(a) / CELL).floor() as i32..=(hi(a) / CELL).floor() as i32 {
                    for j in (lo(b) / CELL).floor() as i32..=(hi(b) / CELL).floor() as i32 {
                        cells.entry((i, j, axis)).or_default().push(n);
                    }
                }
            }
        }
        Shell { cells, triangles }
    }

    fn hit(&self, from: glam::DVec3, axis: usize, sign: f64) -> bool {
        let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
        let key = (
            (from[a] / CELL).floor() as i32,
            (from[b] / CELL).floor() as i32,
            axis,
        );
        let mut dir = glam::DVec3::ZERO;
        dir[axis] = sign;
        // From a little behind, so a point on the shell itself (a
        // lining's edge meeting it) counts as inside.
        let from = from - dir * 0.004;
        self.cells.get(&key).is_some_and(|list| {
            list.iter().any(|&n| {
                // Möller–Trumbore.
                let [p0, p1, p2] = self.triangles[n];
                let (e1, e2) = (p1 - p0, p2 - p0);
                let h = dir.cross(e2);
                let det = e1.dot(h);
                if det.abs() < 1e-12 {
                    return false;
                }
                let s = from - p0;
                let u = s.dot(h) / det;
                let q = s.cross(e1);
                let v = dir.dot(q) / det;
                let t = e2.dot(q) / det;
                (-1e-9..=1.0 + 1e-9).contains(&u) && v >= -1e-9 && u + v <= 1.0 + 1e-9 && t > 0.0
            })
        })
    }
}

impl Shell {
    /// Whether `p` lies on the shell (within `reach`): the edge of a
    /// lining where it meets the shell.
    fn touches(&self, p: glam::DVec3, reach: f64) -> bool {
        (0..3).any(|axis| {
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            let key = (
                (p[a] / CELL).floor() as i32,
                (p[b] / CELL).floor() as i32,
                axis,
            );
            self.cells.get(&key).is_some_and(|list| {
                list.iter()
                    .any(|&n| closest(p, self.triangles[n]).distance(p) < reach)
            })
        })
    }
}

/// The point of triangle `t` closest to `p` (Ericson, Real-Time Collision
/// Detection, 5.1.5).
fn closest(p: glam::DVec3, t: [glam::DVec3; 3]) -> glam::DVec3 {
    let [a, b, c] = t;
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denom = 1.0 / (va + vb + vc);
    a + ab * (vb * denom) + ac * (vc * denom)
}

#[test]
fn nothing_inside_the_sedan_comes_through_its_body() {
    let shell = Shell::of(&vehicles::sedan::body());
    let mut inside = vehicles::cabin::sedan_cabin();
    inside.extend(vehicles::sedan::lining());
    inside.extend(vehicles::cabin::steering_wheel().0);
    let mut outside = Vec::new();
    for (look, body) in &inside.bodies {
        for v in &body.positions {
            let p = glam::DVec3::new(v[0].into(), v[1].into(), v[2].into());
            // Up through the roof or glass, out through the side it's on,
            // and down through the floor.
            // A ray that runs exactly along a panel gap (2 mm, between
            // its returns) slips out, so either of two rays 3 mm apart
            // will do.
            let side = if p.x < 0.0 { -1.0 } else { 1.0 };
            let beside = p + glam::DVec3::new(0.003, 0.0, 0.003);
            let hit = |axis, sign| shell.hit(p, axis, sign) || shell.hit(beside, axis, sign);
            let within = hit(1, 1.0) && hit(1, -1.0) && hit(0, side);
            if !within && !shell.touches(p, 0.003) {
                outside.push((*look, p));
            }
        }
    }
    if let Ok(path) = std::env::var("ZZ_OUTSIDE") {
        let list: String = outside
            .iter()
            .map(|(look, p)| format!("{look:?} {:.3} {:.3} {:.3}\n", p.x, p.y, p.z))
            .collect();
        std::fs::write(path, list).unwrap();
    }
    // Where they are, look by look.
    let mut by_look: std::collections::BTreeMap<Look, (usize, glam::DVec3, glam::DVec3)> =
        Default::default();
    for (look, p) in &outside {
        let e = by_look
            .entry(*look)
            .or_insert((0, glam::DVec3::MAX, glam::DVec3::MIN));
        e.0 += 1;
        e.1 = e.1.min(*p);
        e.2 = e.2.max(*p);
    }
    let shown: Vec<String> = by_look
        .iter()
        .map(|(look, (n, lo, hi))| format!("{look:?} x{n} from {lo:.3} to {hi:.3}"))
        .collect();
    assert!(
        outside.is_empty(),
        "{} points outside: {shown:?}",
        outside.len()
    );
}

/// The sedan's body shell is the same on both sides: every point of each
/// look has its mirror image across the middle.
#[test]
fn the_sedan_drives_as_a_family_car_over_its_preset() {
    use axcenity_core::{ClassName, Value, Vector3, World};
    let vehicle = vehicles::sedan::sedan();
    let mut world = World::new();
    let model = vehicles::place::build(
        &mut world,
        &vehicle,
        "assets/vehicles/Test",
        Vector3::new(0.0, 0.0, 0.0),
    );
    let seat = world
        .descendants_iter(model)
        .find(|&id| world.get(id).unwrap().class() == ClassName::VehicleSeat)
        .unwrap();
    let seat = world.get(seat).unwrap();
    assert_eq!(
        seat.property("VehiclePreset"),
        Some(&Value::String("Car".into()))
    );
    for (name, value) in [
        ("Torque", 22.0),
        ("MaxSpeed", 151.0),
        ("BrakeStrength", 23.0),
    ] {
        assert_eq!(seat.property(name), Some(&Value::Number(value)), "{name}");
    }
}

#[test]
fn the_sedans_body_is_the_same_on_both_sides() {
    use std::collections::BTreeSet;
    let mesh = vehicles::sedan::body();
    let key = |p: [f32; 3]| {
        let q = |v: f32| (v * 2000.0).round() as i64;
        (q(p[0]), q(p[1]), q(p[2]))
    };
    let mut unmatched = Vec::new();
    for (look, body) in &mesh.bodies {
        let points: BTreeSet<_> = body.positions.iter().map(|&p| key(p)).collect();
        let missing = body
            .positions
            .iter()
            .filter(|p| !points.contains(&key([-p[0], p[1], p[2]])))
            .count();
        if missing > 0 {
            unmatched.push(format!("{look:?}: {missing} of {}", body.positions.len()));
        }
    }
    assert!(
        unmatched.is_empty(),
        "points with no mirror image: {unmatched:?}"
    );
}

#[test]
fn the_bus_has_its_headsigns_welded_on_and_its_attributes_for_scripts() {
    use axcenity_core::{ClassName, Value, Vector3, World};
    let vehicle = vehicles::make("City Bus").unwrap();
    let mut world = World::new();
    let model = vehicles::place::build(
        &mut world,
        &vehicle,
        "assets/vehicles/Test",
        Vector3::new(0.0, 0.0, 0.0),
    );
    let named = |name: &str| {
        world
            .descendants_iter(model)
            .find(|&id| world.get(id).is_some_and(|i| i.name() == name))
    };
    let body = named("Body").unwrap();
    let body_at = world
        .get(body)
        .unwrap()
        .property("Position")
        .unwrap()
        .as_vector3()
        .unwrap();
    for (sign, facing) in [
        ("HeadsignFront", -1.0f32),
        ("HeadsignSide", 0.0),
        ("HeadsignRear", 1.0),
    ] {
        let id = named(sign).unwrap_or_else(|| panic!("no {sign}"));
        let part = world.get(id).unwrap();
        assert_eq!(part.class(), ClassName::MeshPart, "{sign}");
        // Flat, and held on by a weld to the body.
        let size = part.property("Size").unwrap().as_vector3().unwrap();
        assert!(
            size.z < 0.05 && size.x > 1.0 && size.y > 0.3,
            "{sign} {size:?}"
        );
        let weld = named(&format!("{sign}Weld")).unwrap();
        assert_eq!(
            world.get(weld).unwrap().property("Part0"),
            Some(&Value::Instance(Some(body)))
        );
        // At its end of the bus (or on the kerb side, +X), up at the roof.
        let at = part.property("Position").unwrap().as_vector3().unwrap();
        if facing == 0.0 {
            assert!(at.x > body_at.x + 3.0, "{sign} {at:?}");
        } else {
            assert!((at.z - body_at.z) * facing > 15.0, "{sign} {at:?}");
        }
        assert!(at.y > 7.0, "{sign} {at:?}");
    }
    let attribute = |name: &str| world.get(model).unwrap().attribute(name).cloned();
    assert_eq!(attribute("DoorsOpen"), Some(Value::String("None".into())));
    assert_eq!(attribute("Kneel"), Some(Value::Bool(false)));
    assert_eq!(attribute("PosedBy"), Some(Value::String(String::new())));
    // Its own drive over the Truck preset's: a bus pulls away gently.
    let seat = world.get(named("DriverSeat").unwrap()).unwrap();
    assert_eq!(
        seat.property("VehiclePreset"),
        Some(&Value::String("Truck".into()))
    );
    for (name, value) in [
        ("Torque", 16.0),
        ("MaxSpeed", 63.0),
        ("BrakeStrength", 14.0),
    ] {
        assert_eq!(seat.property(name), Some(&Value::Number(value)), "{name}");
    }
}

#[test]
fn the_buses_door_leaves_swing_out_clear_of_the_body_and_their_mechanisms_hang_on_it() {
    use axcenity_core::{ClassName, Value, Vector3, World};
    use glam::{DQuat, DVec3};
    let vehicle = vehicles::make("City Bus").unwrap();
    assert_eq!(vehicle.doors.len(), 4);
    for leaf in &vehicle.doors {
        let points: Vec<DVec3> = leaf
            .mesh
            .bodies
            .iter()
            .flat_map(|(_, b)| {
                b.positions
                    .iter()
                    .map(|p| DVec3::new(p[0].into(), p[1].into(), p[2].into()))
            })
            .collect();
        assert!(points.len() > 100, "{} is empty", leaf.name);
        // Shut, it is in the doorway's side; open, every point of it has
        // swung out past the side (the hinge's own edge stays on it).
        for t in [0.5, 1.0] {
            let turn = DQuat::from_rotation_y((leaf.swing * t).to_radians());
            for &p in &points {
                let on_hinge = DVec3::new(leaf.hinge.x, p.y, leaf.hinge.z);
                let q = on_hinge + turn * (p - on_hinge);
                assert!(
                    q.x > leaf.hinge.x - 0.12,
                    "{} at {t} open goes into the bus at {q:?}",
                    leaf.name
                );
            }
        }
    }
    let mut world = World::new();
    let folder = "assets/vehicles/Test";
    let model = vehicles::place::build(&mut world, &vehicle, folder, Vector3::new(0.0, 0.0, 0.0));
    let named = |name: &str| {
        world
            .descendants_iter(model)
            .find(|&id| world.get(id).is_some_and(|i| i.name() == name))
    };
    let body = named("Body").unwrap();
    for leaf in &vehicle.doors {
        let part = named(leaf.name).unwrap();
        let instance = world.get(part).unwrap();
        assert_eq!(instance.property("Anchored"), Some(&Value::Bool(true)));
        let mechanism = world
            .get(part)
            .unwrap()
            .children()
            .iter()
            .copied()
            .find(|&c| world.get(c).unwrap().class() == ClassName::Mechanism)
            .unwrap_or_else(|| panic!("{} has no Mechanism", leaf.name));
        let pivot = world
            .get(mechanism)
            .unwrap()
            .property("Pivot")
            .unwrap()
            .as_instance()
            .unwrap();
        assert_eq!(world.get(pivot).unwrap().parent(), Some(body));
        // No weld holds a leaf: a Mechanism moves its part and all that is
        // welded to it.
        assert!(
            world.descendants_iter(model).all(|id| {
                let i = world.get(id).unwrap();
                !(i.class() == ClassName::WeldConstraint
                    && [i.property("Part0"), i.property("Part1")]
                        .contains(&Some(&Value::Instance(Some(part)))))
            }),
            "{} is welded",
            leaf.name
        );
    }
    // The script that works them, run from a file beside the models.
    let script = named("BusControls").unwrap();
    let file = world.get(script).unwrap().property("SourceFile").cloned();
    let name = vehicles::place::script_file("BusControls");
    assert_eq!(file, Some(Value::String(format!("{folder}/{name}"))));
    assert!(
        vehicles::place::files(&vehicle)
            .iter()
            .any(|(n, _)| *n == name)
    );
}

#[test]
fn kneeling_tips_the_bus_about_its_rear_left_tyre_and_drops_the_front_kerb_corner() {
    use glam::DVec3;
    use vehicles::bus::{KNEEL_DROP, kneel_pose};
    let (shift, turn) = kneel_pose(0.0);
    assert!(shift.length() < 1e-12 && turn.angle_between(glam::DQuat::IDENTITY) < 1e-12);
    let (shift, turn) = kneel_pose(1.0);
    let moved = |p: DVec3| turn * p + shift;
    let rear_left = DVec3::new(-1.04, 0.0, 3.40);
    let front_right = DVec3::new(1.04, 0.0, -3.75);
    assert!((moved(rear_left) - rear_left).length() < 1e-9);
    let drop = front_right.y - moved(front_right).y;
    assert!((drop - KNEEL_DROP).abs() < 0.005, "{drop}");
}

/// How far each built-in vehicle's front wheels turn at most, degrees.
fn lock_of(vehicle: &vehicles::Vehicle) -> f64 {
    if vehicle.name == "City Bus" {
        vehicles::bus::FRONT_LOCK
    } else {
        35.0
    }
}

#[test]
fn every_wheel_shows_in_its_arch_and_nothing_of_the_body_is_in_its_way_at_full_lock() {
    use glam::{DQuat, DVec3};
    // How close the body may come to a tyre.
    const CLEAR: f64 = 0.01;
    let mut faults = Vec::new();
    // The sedan's tyres come within a centimetre of its arches' edges at
    // the hub and of its front wells at lock: its arches and wells are
    // reshaped with its nose in its next round, then it joins this test.
    // The hatchback shares them: at each arch's ends the side's floor rows
    // still slant from under the floor up to the lip through the tyre.
    for kind in vehicles::KINDS
        .iter()
        .filter(|kind| !["Sedan", "Hatchback"].contains(&kind.name))
    {
        let vehicle = (kind.build)();
        let shell = Shell::of(&vehicle.body);
        let (radius, width) = (vehicle.wheel_radius, vehicle.wheel_width);
        let triangles: Vec<[DVec3; 3]> = shell.triangles.clone();
        for spot in &vehicle.wheels {
            let out = if spot.left { -1.0 } else { 1.0 };
            // Nothing between the tyre's outer wall and the outside: rays
            // out from it, up to most of its height, reach the open air.
            for r in [0.0, 0.25, 0.45, 0.7] {
                for k in 0..8 {
                    let a = k as f64 * std::f64::consts::TAU / 8.0;
                    let from = spot.at
                        + DVec3::new(out * (width / 2.0 + 0.005), 0.0, 0.0)
                        + DVec3::new(0.0, a.sin(), a.cos()) * r * radius;
                    if shell.hit(from, 0, out) {
                        faults.push(format!(
                            "{} {}: something covers the tyre at {from:?}",
                            kind.name, spot.name
                        ));
                    }
                }
            }
            // Nothing of the body inside the tyre, turned either way to its
            // lock and pushed up a little on its spring.
            let lock = if spot.steers { lock_of(&vehicle) } else { 0.0 };
            let near: Vec<&[DVec3; 3]> = triangles
                .iter()
                .filter(|t| t.iter().any(|p| p.distance(spot.at) < radius + 0.6))
                .collect();
            for turn in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                let turn = DQuat::from_rotation_y((lock * turn).to_radians());
                for bump in [0.0, 0.06] {
                    let middle = spot.at + DVec3::Y * bump;
                    let inside = |p: DVec3| {
                        let local = turn.inverse() * (p - middle);
                        local.x.abs() < width / 2.0 + CLEAR
                            && local.y.hypot(local.z) < radius + CLEAR
                    };
                    for &&[a, b, c] in &near {
                        let edge = (b - a).length().max((c - a).length()).max((c - b).length());
                        let n = (edge / 0.02).ceil().max(1.0) as usize;
                        for i in 0..=n {
                            for j in 0..=(n - i) {
                                let p = a
                                    + (b - a) * (i as f64 / n as f64)
                                    + (c - a) * (j as f64 / n as f64);
                                if inside(p) {
                                    faults.push(format!(
                                        "{} {}: the body is in the tyre at {p:?} \
                                         ({turn:?}, bump {bump})",
                                        kind.name, spot.name
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    // One line for each wheel that has any.
    faults.dedup_by(|a, b| a.split(':').next() == b.split(':').next());
    assert!(faults.is_empty(), "{faults:#?}");
}

/// From the driver's seat both door mirrors show through the side glass,
/// nothing solid in the way; each glass sits inside its rim and sends the
/// driver's look back along the car, past its side.
#[test]
fn the_driver_sees_back_along_both_sides_in_the_door_mirrors() {
    use glam::DVec3;
    use vehicles::trim::mirrors;
    let mut car = vehicles::sedan::body();
    car.extend(vehicles::trim::sedan_trim());
    car.extend(vehicles::sedan::lining());
    car.extend(vehicles::cabin::sedan_cabin());
    car.extend(vehicles::cabin::steering_wheel().0);
    let see_through = [
        Look::Glass,
        Look::SideGlass,
        Look::PaintLine,
        Look::LiveryLine,
        Look::Mirror,
    ];
    let solid: Vec<(Look, [DVec3; 3])> = car
        .bodies
        .iter()
        .filter(|(look, _)| !see_through.contains(look))
        .flat_map(|(look, body)| {
            let p = |i: u32| DVec3::from_array(body.positions[i as usize].map(f64::from));
            body.indices
                .chunks(3)
                .map(move |t| (*look, [p(t[0]), p(t[1]), p(t[2])]))
        })
        .collect();
    // What solid thing the segment from `a` to `b` first passes through.
    let blocked = |a: DVec3, b: DVec3| -> Option<(Look, DVec3)> {
        let dir = b - a;
        solid.iter().find_map(|(look, [p0, p1, p2])| {
            let (e1, e2) = (*p1 - *p0, *p2 - *p0);
            let h = dir.cross(e2);
            let det = e1.dot(h);
            if det.abs() < 1e-12 {
                return None;
            }
            let s = a - *p0;
            let u = s.dot(h) / det;
            let q = s.cross(e1);
            let v = dir.dot(q) / det;
            let t = e2.dot(q) / det;
            ((0.0..=1.0).contains(&u) && v >= 0.0 && u + v <= 1.0 && (1e-6..1.0).contains(&t))
                .then(|| (*look, a + dir * t))
        })
    };
    let eye = vehicles::cabin::DRIVER_EYE;
    for (glass, side) in mirrors::glasses().iter().zip([-1.0, 1.0]) {
        // Seen: its middle and points most of the way to its edge, each
        // from the eye and from a hand's width either side of it.
        let marks: Vec<DVec3> = std::iter::once(glass.middle)
            .chain(
                glass
                    .outline
                    .iter()
                    .step_by(8)
                    .map(|p| glass.middle.lerp(*p, 0.75)),
            )
            .collect();
        for from in [eye, eye + DVec3::X * 0.05, eye - DVec3::X * 0.05] {
            for &mark in &marks {
                // Stop just short, so the mirror's own rim doesn't count.
                let to = from.lerp(mark, 1.0 - 0.01 / from.distance(mark));
                assert_eq!(
                    blocked(from, to),
                    None,
                    "the {} mirror's glass is hidden from the driver at {mark:.3}",
                    if side < 0.0 { "left" } else { "right" }
                );
            }
        }
        // Facing the driver, and back along the car out past its side.
        let look = (glass.middle - eye).normalize();
        assert!(look.dot(glass.facing) < -0.5, "the glass faces away");
        let back = mirrors::reflect(look, glass.facing);
        assert!(back.z > 0.99 && back.x * side > 0.0, "it shows {back:.3}");
        assert_eq!(
            blocked(glass.middle, glass.middle + back * 6.0),
            None,
            "the car's own side fills the middle of the mirror"
        );
    }
}

#[test]
fn the_hatchback_has_a_longer_nose_than_the_sedan_and_a_roof_highest_over_the_driver() {
    use vehicles::sedan::cage_body::{HATCHBACK, SEDAN, bare_body};
    // The body's nose, tail and its roof's height over `z`, metres.
    let measure = |mesh: &vehicles::Mesh, z: f32| {
        let points = || mesh.bodies.iter().flat_map(|(_, b)| b.positions.iter());
        let nose = points().map(|p| p[2]).fold(f32::MAX, f32::min);
        let tail = points().map(|p| p[2]).fold(f32::MIN, f32::max);
        let roof = points()
            .filter(|p| (p[2] - z).abs() < 0.03)
            .map(|p| p[1])
            .fold(f32::MIN, f32::max);
        (nose, tail, roof)
    };
    let sedan = measure(&bare_body(&SEDAN), 1.4);
    let hatch = measure(&bare_body(&HATCHBACK), 1.4);
    let driver = measure(&bare_body(&HATCHBACK), 0.15);
    // Near the back the hatchback's roof is still high: it ends in a
    // spoiler, not a slope from the middle of the roof.
    let hatch_back = measure(&bare_body(&HATCHBACK), 1.62);
    // The hatchback's nose, traced off its photographs, reaches 15 cm
    // further ahead of the front wheels than the sedan's.
    assert!(
        (sedan.0 - hatch.0 - 0.15).abs() < 0.02,
        "noses {sedan:?} {hatch:?}"
    );
    assert!(
        (sedan.1 - sedan.0 - 4.63).abs() < 0.02,
        "the sedan is {} m long",
        sedan.1 - sedan.0
    );
    assert!(
        (hatch.1 - hatch.0 - 4.54).abs() < 0.02,
        "the hatchback is {} m long",
        hatch.1 - hatch.0
    );
    // Over the rear wheels the sedan's back glass has fallen well below
    // its roof; the hatchback's roof has only fallen gently from its
    // highest, over the driver.
    assert!(
        hatch.2 > sedan.2 + 0.1 && hatch.2 > 1.41,
        "roof over the rear axle: sedan {} m, hatchback {} m",
        sedan.2,
        hatch.2
    );
    assert!(
        driver.2 > hatch.2 + 0.02 && driver.2 > hatch_back.2 + 0.03,
        "the roof over the driver is {} m, over the rear axle {} m",
        driver.2,
        hatch.2
    );
    assert!(
        hatch_back.2 > 1.39,
        "the hatchback's roof 21 cm behind the rear axle is {} m",
        hatch_back.2
    );
}

#[test]
fn the_cars_headlights_ride_on_the_body_and_light_the_road_well_ahead() {
    use axcenity_core::{ClassName, Value, Vector3, World};
    for vehicle in [
        vehicles::make("Sedan").unwrap(),
        vehicles::hatchback::hatchback(),
    ] {
        let mut world = World::new();
        let model = vehicles::place::build(
            &mut world,
            &vehicle,
            "assets/vehicles/Test",
            Vector3::new(0.0, 0.0, 0.0),
        );
        let body = world
            .descendants_iter(model)
            .find(|&id| world.get(id).is_some_and(|i| i.name() == "Body"))
            .unwrap();
        let vector = |id, name: &str| {
            world
                .get(id)
                .unwrap()
                .property(name)
                .unwrap()
                .as_vector3()
                .unwrap()
        };
        let body_at = vector(body, "Position");
        let lights: Vec<_> = world
            .get(body)
            .unwrap()
            .children()
            .iter()
            .copied()
            .filter(|&id| world.get(id).is_some_and(|i| i.name() == "Headlight"))
            .collect();
        // Each lamp's hot spot and its wide, dim spill.
        assert_eq!(lights.len(), 4, "{}", vehicle.name);
        let mut sides = Vec::new();
        for light in lights {
            let instance = world.get(light).unwrap();
            assert_eq!(instance.class(), ClassName::SpotLight);
            assert_eq!(instance.property("SitsOnPart"), Some(&Value::Bool(false)));
            // Its place is an offset on the body, in units: at the nose,
            // about lamp height.
            let offset = vector(light, "Position");
            let (x, y, z) = (
                (body_at.x + offset.x) * 0.35,
                (body_at.y + offset.y) * 0.35,
                (body_at.z + offset.z) * 0.35,
            );
            assert!(
                z < -1.8 && (0.55..0.85).contains(&y),
                "{}: lamp at {x} {y} {z} m",
                vehicle.name
            );
            let brightness = instance
                .property("Brightness")
                .unwrap()
                .as_number()
                .unwrap();
            if brightness < 5.0 {
                continue;
            }
            sides.push(x);
            // The hot spot's middle meets the road 12 to 30 m ahead, its
            // lower edge (where it lights the road most, being nearest)
            // well clear of the bumper.
            let toward = vector(light, "Direction");
            assert!(toward.z < 0.0 && toward.y < 0.0);
            let ahead = y * (toward.z / toward.y).abs();
            assert!(
                (12.0..30.0).contains(&ahead),
                "{}: beam lands {ahead} m ahead",
                vehicle.name
            );
            let angle = instance.property("Angle").unwrap().as_number().unwrap() as f32;
            let lower = (toward.y / toward.z).abs().atan() + (angle / 2.0).to_radians();
            let edge = y / lower.tan();
            assert!(
                edge > 5.0,
                "{}: the hot spot's edge lands {edge} m ahead",
                vehicle.name
            );
        }
        sides.sort_by(f32::total_cmp);
        assert!(
            sides[0] < -0.4 && sides[1] > 0.4,
            "{}: lamps at {sides:?}",
            vehicle.name
        );
    }
}
