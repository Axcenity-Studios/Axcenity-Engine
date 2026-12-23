//! Sketches (sketch modeling) for scripts: a Sketch's `AddRectangle`,
//! `AddCircle`, `AddPolygon`, `AddSlot` and `AddPath` draw shapes on it,
//! `Extrude(distance)` pushes them into a solid, `AddHole` drills a hole,
//! `AddMoulding` draws a built-in profile and `Sweep(spline)` carries the
//! shapes along a Spline, `Revolve` turns them round an axis, `Loft`
//! joins them to another sketch's, and `ToWorld` / `ToPlane`
//! turn sketch points into world positions and back. What they add is made
//! by `procedural` on every device, as for shapes drawn in the editor.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};
use axcenity_procedural::sketch;
use glam::{DVec2, Vec3};
use mlua::{FromLua, Function, Lua};

use crate::instance::{LuaInstance, destroyed, world, world_mut};
use crate::types::{LuaVector2, LuaVector3, type_name};

fn vector2(lua: &Lua, value: mlua::Value, method: &str) -> mlua::Result<Vector2> {
    LuaVector2::from_lua(value.clone(), lua)
        .map(|point| point.0)
        .map_err(|_| {
            mlua::Error::runtime(format!(
                "{method} needs a Vector2, not a {}",
                type_name(lua, &value)
            ))
        })
}

/// `base`, numbered past the names `sketch`'s children already have.
fn unique(world: &World, sketch: InstanceId, base: &str) -> String {
    let taken = |name: &str| {
        world.get(sketch).is_some_and(|s| {
            s.children()
                .iter()
                .any(|&c| world.get(c).is_some_and(|c| c.name() == name))
        })
    };
    if !taken(base) {
        return base.to_owned();
    }
    (2..)
        .map(|n| format!("{base}{n}"))
        .find(|name| !taken(name))
        .expect("some number is free")
}

/// Errors unless `id` is a Sketch.
fn check(world: &World, id: InstanceId) -> mlua::Result<()> {
    let instance = world.get(id).ok_or_else(destroyed)?;
    if instance.class() == ClassName::Sketch {
        Ok(())
    } else {
        Err(mlua::Error::runtime("that Sketch is gone"))
    }
}

/// A new `class` named `name` in `parent` with `properties`.
fn add(
    world: &mut World,
    parent: InstanceId,
    class: ClassName,
    name: &str,
    properties: Vec<(&'static str, Value)>,
) -> mlua::Result<InstanceId> {
    let id = world.create(class).map_err(mlua::Error::runtime)?;
    let _ = world.set_name(id, name.to_owned());
    for (key, value) in properties {
        world
            .set_property(id, key, value)
            .map_err(|why| mlua::Error::runtime(why.to_string()))?;
    }
    world
        .set_parent(id, Some(parent))
        .map_err(|why| mlua::Error::runtime(why.to_string()))?;
    Ok(id)
}

fn shape(name: &str) -> (&'static str, Value) {
    (
        "Shape",
        Value::EnumItem(EnumItem {
            enum_name: "SketchShape".to_owned(),
            item: name.to_owned(),
        }),
    )
}

/// A profile of `kind` with `properties` in the Sketch `this`.
fn add_profile(
    lua: &Lua,
    this: InstanceId,
    kind: &str,
    mut properties: Vec<(&'static str, Value)>,
) -> mlua::Result<LuaInstance> {
    let mut world = world_mut(lua)?;
    check(&world, this)?;
    properties.insert(0, shape(kind));
    let id = add(&mut world, this, ClassName::SketchProfile, kind, properties)?;
    Ok(LuaInstance(id))
}

fn positive(value: f64, what: &str, method: &str) -> mlua::Result<Value> {
    if value.is_finite() && value > 0.0 {
        Ok(Value::Number(value))
    } else {
        Err(mlua::Error::runtime(format!(
            "{method} needs a {what} more than 0, not {value}"
        )))
    }
}

pub fn methods(lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    let add_rectangle = lua.create_function(
        |lua,
         (this, center, size, corner_radius): (
            LuaInstance,
            mlua::Value,
            mlua::Value,
            Option<f64>,
        )| {
            let center = vector2(lua, center, "AddRectangle")?;
            let size = vector2(lua, size, "AddRectangle")?;
            if !(size.x > 0.0 && size.y > 0.0) {
                return Err(mlua::Error::runtime(
                    "AddRectangle needs a size more than 0 each way",
                ));
            }
            add_profile(
                lua,
                this.0,
                "Rectangle",
                vec![
                    ("Center", Value::Vector2(center)),
                    ("Size", Value::Vector2(size)),
                    (
                        "CornerRadius",
                        Value::Number(corner_radius.unwrap_or(0.0).max(0.0)),
                    ),
                ],
            )
        },
    )?;
    let add_circle = lua.create_function(
        |lua, (this, center, radius): (LuaInstance, mlua::Value, f64)| {
            let center = vector2(lua, center, "AddCircle")?;
            let radius = positive(radius, "radius", "AddCircle")?;
            add_profile(
                lua,
                this.0,
                "Circle",
                vec![("Center", Value::Vector2(center)), ("Radius", radius)],
            )
        },
    )?;
    let add_polygon = lua.create_function(
        |lua, (this, center, radius, sides): (LuaInstance, mlua::Value, f64, u32)| {
            let center = vector2(lua, center, "AddPolygon")?;
            let radius = positive(radius, "radius", "AddPolygon")?;
            if !(3..=64).contains(&sides) {
                return Err(mlua::Error::runtime(format!(
                    "AddPolygon needs 3 to 64 sides, not {sides}"
                )));
            }
            add_profile(
                lua,
                this.0,
                "Polygon",
                vec![
                    ("Center", Value::Vector2(center)),
                    ("Radius", radius),
                    ("Sides", Value::Number(f64::from(sides))),
                ],
            )
        },
    )?;
    let add_slot = lua.create_function(
        |lua, (this, center, length, width): (LuaInstance, mlua::Value, f64, f64)| {
            let center = vector2(lua, center, "AddSlot")?;
            positive(length, "length", "AddSlot")?;
            positive(width, "width", "AddSlot")?;
            add_profile(
                lua,
                this.0,
                "Slot",
                vec![
                    ("Center", Value::Vector2(center)),
                    (
                        "Size",
                        Value::Vector2(Vector2::new(length as f32, width as f32)),
                    ),
                ],
            )
        },
    )?;
    let add_path = lua.create_function(|lua, (this, corners): (LuaInstance, mlua::Table)| {
        let mut points = Vec::new();
        for value in corners.sequence_values::<mlua::Value>() {
            points.push(vector2(lua, value?, "AddPath")?);
        }
        if points.len() < 3 {
            return Err(mlua::Error::runtime("AddPath needs at least three corners"));
        }
        let profile = add_profile(lua, this.0, "Path", Vec::new())?;
        let mut world = world_mut(lua)?;
        for (i, at) in points.into_iter().enumerate() {
            add(
                &mut world,
                profile.0,
                ClassName::SketchPoint,
                &format!("Point{}", i + 1),
                vec![("Position", Value::Vector2(at))],
            )?;
        }
        Ok(profile)
    })?;
    let add_moulding = lua.create_function(
        |lua, (this, name, at): (LuaInstance, String, Option<mlua::Value>)| {
            let moulding = sketch::Moulding::from_name(&name).ok_or_else(|| {
                let names: Vec<&str> = sketch::Moulding::ALL.iter().map(|m| m.name()).collect();
                mlua::Error::runtime(format!(
                    "AddMoulding: there's no moulding called `{name}`; try {}",
                    names.join(", ")
                ))
            })?;
            let shift = match at {
                Some(at) => vector2(lua, at, "AddMoulding")?,
                None => Vector2::new(0.0, 0.0),
            };
            let profile = add_profile(lua, this.0, "Path", Vec::new())?;
            let mut world = world_mut(lua)?;
            let _ = world.set_name(profile.0, moulding.name());
            let v = |p: DVec2| Value::Vector2(Vector2::new(p.x as f32, p.y as f32));
            for (i, point) in moulding.points().into_iter().enumerate() {
                let mode = match point.mode {
                    axcenity_core::spline::TangentMode::Free => "Free",
                    axcenity_core::spline::TangentMode::Auto => "Auto",
                    axcenity_core::spline::TangentMode::Linear => "Linear",
                };
                let position = point.position + DVec2::new(shift.x.into(), shift.y.into());
                add(
                    &mut world,
                    profile.0,
                    ClassName::SketchPoint,
                    &format!("Point{}", i + 1),
                    vec![
                        ("Position", v(position)),
                        (
                            "TangentMode",
                            Value::EnumItem(EnumItem {
                                enum_name: "SplineTangentMode".to_owned(),
                                item: mode.to_owned(),
                            }),
                        ),
                        ("InTangent", v(point.in_tangent)),
                        ("OutTangent", v(point.out_tangent)),
                    ],
                )?;
            }
            Ok(profile)
        },
    )?;
    let revolve = lua.create_function(
        |lua, (this, axis, angle): (LuaInstance, Option<String>, Option<f64>)| {
            let axis = axis.unwrap_or_else(|| "Y".to_owned());
            if axis != "X" && axis != "Y" {
                return Err(mlua::Error::runtime(format!(
                    "Revolve turns round \"X\" or \"Y\", not \"{axis}\""
                )));
            }
            let angle = angle.unwrap_or(360.0);
            if !angle.is_finite() || angle == 0.0 {
                return Err(mlua::Error::runtime("Revolve needs an angle that isn't 0"));
            }
            let mut world = world_mut(lua)?;
            check(&world, this.0)?;
            let name = unique(&world, this.0, "Revolve");
            let id = add(
                &mut world,
                this.0,
                ClassName::Revolve,
                &name,
                vec![
                    (
                        "Axis",
                        Value::EnumItem(EnumItem {
                            enum_name: "RevolveAxis".to_owned(),
                            item: axis,
                        }),
                    ),
                    ("Angle", Value::Number(angle.clamp(-360.0, 360.0))),
                ],
            )?;
            Ok(LuaInstance(id))
        },
    )?;
    let loft = lua.create_function(|lua, (this, to): (LuaInstance, LuaInstance)| {
        let mut world = world_mut(lua)?;
        check(&world, this.0)?;
        let is_sketch = world
            .get(to.0)
            .is_some_and(|t| t.class() == ClassName::Sketch);
        if !is_sketch || to.0 == this.0 {
            return Err(mlua::Error::runtime("Loft needs another Sketch to go to"));
        }
        let name = unique(&world, this.0, "Loft");
        let id = add(
            &mut world,
            this.0,
            ClassName::Loft,
            &name,
            vec![("To", Value::Instance(Some(to.0)))],
        )?;
        Ok(LuaInstance(id))
    })?;
    let sweep = lua.create_function(|lua, (this, path): (LuaInstance, LuaInstance)| {
        let mut world = world_mut(lua)?;
        check(&world, this.0)?;
        let is_spline = world
            .get(path.0)
            .is_some_and(|p| p.class() == ClassName::Spline);
        if !is_spline {
            return Err(mlua::Error::runtime("Sweep needs a Spline to follow"));
        }
        let name = unique(&world, this.0, "Sweep");
        let id = add(
            &mut world,
            this.0,
            ClassName::Sweep,
            &name,
            vec![("Path", Value::Instance(Some(path.0)))],
        )?;
        Ok(LuaInstance(id))
    })?;
    let extrude = lua.create_function(|lua, (this, distance): (LuaInstance, f64)| {
        if !distance.is_finite() || distance == 0.0 {
            return Err(mlua::Error::runtime(
                "Extrude needs a distance that isn't 0",
            ));
        }
        let mut world = world_mut(lua)?;
        check(&world, this.0)?;
        let id = add(
            &mut world,
            this.0,
            ClassName::Extrude,
            "Extrude",
            vec![("Distance", Value::Number(distance))],
        )?;
        Ok(LuaInstance(id))
    })?;
    let add_hole = lua.create_function(
        |lua, (this, at, diameter, depth): (LuaInstance, mlua::Value, f64, f64)| {
            let at = vector2(lua, at, "AddHole")?;
            let diameter = positive(diameter, "diameter", "AddHole")?;
            let depth = positive(depth, "depth", "AddHole")?;
            let mut world = world_mut(lua)?;
            check(&world, this.0)?;
            let name = unique(&world, this.0, "Hole");
            let id = add(
                &mut world,
                this.0,
                ClassName::SketchHole,
                &name,
                vec![
                    ("Position", Value::Vector2(at)),
                    ("Diameter", diameter),
                    ("Depth", depth),
                ],
            )?;
            Ok(LuaInstance(id))
        },
    )?;
    let to_world = lua.create_function(
        |lua, (this, at, up): (LuaInstance, mlua::Value, Option<f64>)| {
            let at = vector2(lua, at, "ToWorld")?;
            let world = world(lua)?;
            check(&world, this.0)?;
            let p = sketch::to_world(
                &world,
                this.0,
                DVec2::new(at.x.into(), at.y.into()),
                up.unwrap_or(0.0),
            );
            Ok(LuaVector3(axcenity_core::Vector3::new(p.x, p.y, p.z)))
        },
    )?;
    let to_plane = lua.create_function(|lua, (this, at): (LuaInstance, mlua::Value)| {
        let at = LuaVector3::from_lua(at.clone(), lua).map_err(|_| {
            mlua::Error::runtime(format!(
                "ToPlane needs a Vector3, not a {}",
                type_name(lua, &at)
            ))
        })?;
        let world = world(lua)?;
        check(&world, this.0)?;
        let (p, _) = sketch::to_plane(&world, this.0, Vec3::new(at.0.x, at.0.y, at.0.z));
        Ok(LuaVector2(Vector2::new(p.x as f32, p.y as f32)))
    })?;
    Ok(vec![
        (ClassName::Sketch, "AddRectangle", add_rectangle),
        (ClassName::Sketch, "AddCircle", add_circle),
        (ClassName::Sketch, "AddPolygon", add_polygon),
        (ClassName::Sketch, "AddSlot", add_slot),
        (ClassName::Sketch, "AddPath", add_path),
        (ClassName::Sketch, "Extrude", extrude),
        (ClassName::Sketch, "AddHole", add_hole),
        (ClassName::Sketch, "AddMoulding", add_moulding),
        (ClassName::Sketch, "Sweep", sweep),
        (ClassName::Sketch, "Revolve", revolve),
        (ClassName::Sketch, "Loft", loft),
        (ClassName::Sketch, "ToWorld", to_world),
        (ClassName::Sketch, "ToPlane", to_plane),
    ])
}
