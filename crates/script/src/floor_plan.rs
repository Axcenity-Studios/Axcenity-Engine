//! Floor plans (world building) for scripts: a FloorPlan's
//! `AddWalls(corners, closed)` and `AddOpening(wall, preset, offset)` build
//! a house from code, `FindRoom(point)` says which PlanRoom a point on the
//! plan is in, and `ToWorld` / `ToPlan` turn plan points into world
//! positions and back. What they add is made by `procedural` on every
//! device, as for walls drawn in the editor.

use axcenity_core::{ClassName, InstanceId, Value, Vector2, World};
use axcenity_procedural::floor_plan::{Layout, PRESETS, Plan, inside};
use glam::Vec2;
use mlua::{FromLua, Function, Lua};

use crate::instance::{LuaInstance, destroyed, world, world_mut};
use crate::types::{LuaVector2, LuaVector3, type_name};

fn vector2(lua: &Lua, value: mlua::Value, method: &str) -> mlua::Result<Vec2> {
    let point = LuaVector2::from_lua(value.clone(), lua).map_err(|_| {
        mlua::Error::runtime(format!(
            "{method} needs a Vector2, not a {}",
            type_name(lua, &value)
        ))
    })?;
    Ok(Vec2::new(point.0.x, point.0.y))
}

/// The FloorPlan `id` read, or an error if it's gone.
fn plan(world: &World, id: InstanceId) -> mlua::Result<Plan> {
    world.get(id).ok_or_else(destroyed)?;
    Plan::of(world, id).ok_or_else(|| mlua::Error::runtime("that FloorPlan is gone"))
}

/// A new `class` named `name` in `plan` with `properties`.
fn add(
    world: &mut World,
    plan: InstanceId,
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
        .set_parent(id, Some(plan))
        .map_err(|why| mlua::Error::runtime(why.to_string()))?;
    Ok(id)
}

fn point(p: Vec2) -> Value {
    Value::Vector2(Vector2::new(p.x, p.y))
}

pub fn methods(lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    let add_walls = lua.create_function(
        |lua, (this, corners, closed): (LuaInstance, mlua::Table, Option<bool>)| {
            let mut points = Vec::new();
            for value in corners.sequence_values::<mlua::Value>() {
                points.push(vector2(lua, value?, "AddWalls")?);
            }
            if points.len() < 2 {
                return Err(mlua::Error::runtime("AddWalls needs at least two corners"));
            }
            let mut world = world_mut(lua)?;
            plan(&world, this.0)?;
            let mut pairs: Vec<(Vec2, Vec2)> = points.windows(2).map(|w| (w[0], w[1])).collect();
            if closed.unwrap_or(false) && points.len() > 2 {
                pairs.push((points[points.len() - 1], points[0]));
            }
            let mut walls = Vec::new();
            for (start, end) in pairs {
                let id = add(
                    &mut world,
                    this.0,
                    ClassName::PlanWall,
                    "Wall",
                    vec![("Start", point(start)), ("End", point(end))],
                )?;
                walls.push(LuaInstance(id));
            }
            Ok(walls)
        },
    )?;
    let add_opening = lua.create_function(
        |lua, (this, wall, preset, offset): (LuaInstance, LuaInstance, String, f64)| {
            let Some(preset) = PRESETS.iter().find(|p| p.name == preset) else {
                let names: Vec<&str> = PRESETS.iter().map(|p| p.name).collect();
                return Err(mlua::Error::runtime(format!(
                    "AddOpening has no preset \"{preset}\"; try one of: {}",
                    names.join(", ")
                )));
            };
            let mut world = world_mut(lua)?;
            plan(&world, this.0)?;
            let in_plan = world
                .get(wall.0)
                .is_some_and(|w| w.class() == ClassName::PlanWall && w.parent() == Some(this.0));
            if !in_plan {
                return Err(mlua::Error::runtime(
                    "AddOpening needs a PlanWall in this FloorPlan",
                ));
            }
            let mut properties = vec![
                ("Wall", Value::Instance(Some(wall.0))),
                ("Offset", Value::Number(offset)),
            ];
            properties.extend(preset.properties());
            let id = add(
                &mut world,
                this.0,
                ClassName::PlanOpening,
                preset.kind.name(),
                properties,
            )?;
            Ok(LuaInstance(id))
        },
    )?;
    let find_room = lua.create_function(|lua, (this, at): (LuaInstance, mlua::Value)| {
        let at = vector2(lua, at, "FindRoom")?;
        let world = world(lua)?;
        let plan = plan(&world, this.0)?;
        let layout = Layout::of(&plan);
        // The smallest space round the point, and the room whose space it is.
        let space = layout.room(&plan, at).filter(|space| inside(space, at));
        Ok(space.and_then(|space| {
            plan.rooms
                .iter()
                .find(|room| layout.room(&plan, room.point).as_ref() == Some(&space))
                .map(|room| LuaInstance(room.id))
        }))
    })?;
    let to_world = lua.create_function(
        |lua, (this, at, up): (LuaInstance, mlua::Value, Option<f64>)| {
            let at = vector2(lua, at, "ToWorld")?;
            let world = world(lua)?;
            let p = plan(&world, this.0)?.to_world(at, up.unwrap_or(0.0) as f32);
            Ok(LuaVector3(axcenity_core::Vector3::new(p.x, p.y, p.z)))
        },
    )?;
    let to_plan = lua.create_function(|lua, (this, at): (LuaInstance, mlua::Value)| {
        let at = LuaVector3::from_lua(at.clone(), lua).map_err(|_| {
            mlua::Error::runtime(format!(
                "ToPlan needs a Vector3, not a {}",
                type_name(lua, &at)
            ))
        })?;
        let world = world(lua)?;
        let p = plan(&world, this.0)?.to_plan(glam::Vec3::new(at.0.x, at.0.y, at.0.z));
        Ok(LuaVector2(Vector2::new(p.x, p.y)))
    })?;
    Ok(vec![
        (ClassName::FloorPlan, "AddWalls", add_walls),
        (ClassName::FloorPlan, "AddOpening", add_opening),
        (ClassName::FloorPlan, "FindRoom", find_room),
        (ClassName::FloorPlan, "ToWorld", to_world),
        (ClassName::FloorPlan, "ToPlan", to_plan),
    ])
}
