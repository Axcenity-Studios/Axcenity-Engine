//! Terrain for scripts (scripting coverage SC2): what the ground is at a
//! point. `terrain:GetHeightAt(position)` and the methods beside it read
//! the Terrain's `TerrainData` through `axcenity_terrain`'s placement and
//! material rules, the same the editor's brushes, `scene` and `physics`
//! use, so a script sees the ground that's drawn and walked on.
//!
//! Each takes a world position and looks straight down at its X and Z (its
//! Y is only used by `IsUnderwater`). Off the terrain, or over a hole, they
//! return nil (`IsHoleAt` answers false off it).
//!
//! Edits (SC3): `Raise`, `Lower`, `Smooth`, `Flatten`, `PaintMaterial`,
//! `ErasePaint`, `CutHole`, `FillHole`, `SetWater`, `RemoveWater`,
//! `AddFoliage`, `RemoveFoliage` and `TerrainPath:Apply` are one stamp of
//! the Terrain Studio's own brush (`axcenity_terrain::brush::apply`, a
//! circle with its default falloff) or its own path apply. Each notes the
//! chunks it changed ([`TerrainEdits`]): the host sends a server's to
//! every player (`net::terrain_sync`), since players' devices otherwise
//! keep the project's own terrain. Edit-mode plugins can't edit terrain
//! yet (it wouldn't be undone with their other changes).

use std::collections::BTreeSet;

use axcenity_core::spline::SplineCurve;
use axcenity_core::{
    ClassName, FoliageInstance, FoliageSource, InstanceId, MAX_FOLIAGE_INSTANCES,
    MAX_TERRAIN_LAYERS, SampleRect, TerrainData, Value, World,
};
use axcenity_terrain::Placement;
use axcenity_terrain::biomes::biomes;
use axcenity_terrain::brush::{
    BLEND_PER_STAMP, Brush, FlattenMode, Operation, PaintMode, apply, raise_per_stamp,
};
use axcenity_terrain::materials::{MaterialRules, biome_weights, layers, sample_weights};
use glam::{Vec2, Vec3};
use mlua::{FromLua, Function, Lua, Table};

use crate::instance::{LuaInstance, destroyed, world, world_mut};
use crate::types::{LuaVector3, type_name};

/// One chunk of one Terrain: its ID and the chunk's place along X and Z
/// (`TerrainData::chunk_rect`).
pub type TerrainChunk = (InstanceId, usize, usize);

/// The chunks this side's scripts have changed: `fresh` since the host
/// last took them, `ever` since the scripts started (for a player who
/// joins later).
#[derive(Default)]
pub(crate) struct TerrainEdits {
    pub fresh: BTreeSet<TerrainChunk>,
    pub ever: BTreeSet<TerrainChunk>,
}

/// The chunks scripts changed since the host last took them.
pub(crate) fn take_edits(lua: &Lua) -> Vec<TerrainChunk> {
    lua.app_data_mut::<TerrainEdits>()
        .map(|mut edits| std::mem::take(&mut edits.fresh).into_iter().collect())
        .unwrap_or_default()
}

/// Every chunk scripts changed since they started.
pub(crate) fn all_edits(lua: &Lua) -> Vec<TerrainChunk> {
    lua.app_data_ref::<TerrainEdits>()
        .map(|edits| edits.ever.iter().copied().collect())
        .unwrap_or_default()
}

/// Each chunk's height, paint and water versions, row by row.
fn versions(data: &TerrainData) -> Vec<(u64, u64, u64)> {
    let (chunks_x, chunks_z) = data.chunk_counts();
    (0..chunks_z)
        .flat_map(|cz| (0..chunks_x).map(move |cx| (cx, cz)))
        .map(|(cx, cz)| {
            (
                data.chunk_height_version(cx, cz),
                data.chunk_paint_version(cx, cz),
                data.chunk_water_version(cx, cz),
            )
        })
        .collect()
}

/// Runs `edit` on the Terrain `id`'s data and notes the chunks it changed.
/// Refused in edit mode (plugins), where it couldn't be undone.
fn edit_terrain<T>(
    lua: &Lua,
    id: InstanceId,
    method: &str,
    edit: impl FnOnce(&mut TerrainData, &Placement) -> T,
) -> mlua::Result<T> {
    if lua.app_data_ref::<crate::edit::DetachOnDestroy>().is_some() {
        return Err(mlua::Error::runtime(format!(
            "Terrain:{method} only works while the game runs: in the editor, use the Terrain Studio"
        )));
    }
    let (result, changed) = {
        let mut world = world_mut(lua)?;
        let placement = {
            let instance = world.get(id).ok_or_else(destroyed)?;
            Placement::of(instance).ok_or_else(|| {
                mlua::Error::runtime(format!(
                    "{method} needs the Terrain's Size to be positive on every axis"
                ))
            })?
        };
        let data = world.terrain_mut(id).ok_or_else(|| {
            mlua::Error::runtime(format!("{method}: this Terrain has no ground yet"))
        })?;
        let before = versions(data);
        let result = edit(data, &placement);
        let (chunks_x, _) = data.chunk_counts();
        let changed: Vec<TerrainChunk> = versions(data)
            .into_iter()
            .zip(before)
            .enumerate()
            .filter(|(_, (now, was))| now != was)
            .map(|(index, _)| (id, index % chunks_x, index / chunks_x))
            .collect();
        (result, changed)
    };
    if !changed.is_empty() {
        if lua.app_data_ref::<TerrainEdits>().is_none() {
            lua.set_app_data(TerrainEdits::default());
        }
        let mut edits = lua.app_data_mut::<TerrainEdits>().expect("set just above");
        edits.fresh.extend(changed.iter().copied());
        edits.ever.extend(changed);
    }
    Ok(result)
}

/// `value` as a number, or `default` for nil; an error naming `method`
/// and `what` for anything else.
fn number_or(
    lua: &Lua,
    value: mlua::Value,
    default: f32,
    method: &str,
    what: &str,
) -> mlua::Result<f32> {
    match value {
        mlua::Value::Nil => Ok(default),
        mlua::Value::Integer(n) => Ok(n as f32),
        mlua::Value::Number(n) if n.is_finite() => Ok(n as f32),
        other => Err(mlua::Error::runtime(format!(
            "{method}'s {what} must be a number, not a {}",
            type_name(lua, &other)
        ))),
    }
}

/// A brush `radius` units across with the Terrain Studio's default feel.
fn brush(radius: f32, strength: f32) -> Brush {
    Brush {
        radius,
        strength,
        ..Brush::default()
    }
}

/// A brush `radius` units across with no falloff: everything inside it
/// changes fully (water, so `RemoveWater` clears all `SetWater` filled).
fn hard_brush(radius: f32) -> Brush {
    Brush {
        falloff: 0.0,
        ..brush(radius, 1.0)
    }
}

/// A radius from a script: a positive number of units.
fn radius(lua: &Lua, value: mlua::Value, method: &str) -> mlua::Result<f32> {
    let radius = number_or(lua, value, f32::NAN, method, "radius")?;
    if radius.is_nan() || radius <= 0.0 {
        return Err(mlua::Error::runtime(format!(
            "{method} needs a radius in units greater than 0"
        )));
    }
    Ok(radius)
}

/// The TerrainLayer `value` names (the Instance, or its name) as its place
/// among `terrain`'s layers.
fn layer_index(lua: &Lua, terrain: InstanceId, value: mlua::Value) -> mlua::Result<usize> {
    let world = world(lua)?;
    let layers = layers(&world, terrain);
    let found = match &value {
        mlua::Value::String(name) => {
            let name = name.to_string_lossy();
            layers
                .iter()
                .position(|&layer| world.get(layer).is_some_and(|l| l.name() == name))
        }
        other => LuaInstance::from_lua(other.clone(), lua)
            .ok()
            .and_then(|layer| layers.iter().position(|&id| id == layer.0)),
    };
    found.ok_or_else(|| {
        mlua::Error::runtime(format!(
            "PaintMaterial needs one of this Terrain's first {MAX_TERRAIN_LAYERS} TerrainLayers \
             (or its name), not {}",
            type_name(lua, &value)
        ))
    })
}

/// One painted plant, prop or model from `AddFoliage`'s options.
fn foliage_from(
    lua: &Lua,
    source: FoliageSource,
    grid: Vec2,
    options: Option<Table>,
) -> mlua::Result<FoliageInstance> {
    let get = |name: &str, default: f32| -> mlua::Result<f32> {
        match &options {
            Some(options) => number_or(
                lua,
                options.get::<mlua::Value>(name)?,
                default,
                "AddFoliage",
                name,
            ),
            None => Ok(default),
        }
    };
    let flag = |name: &str, default: bool| -> mlua::Result<bool> {
        match &options {
            Some(options) => Ok(options.get::<Option<bool>>(name)?.unwrap_or(default)),
            None => Ok(default),
        }
    };
    Ok(FoliageInstance {
        source,
        x: grid.x,
        z: grid.y,
        yaw: get("Yaw", 0.0)?.to_radians(),
        scale: get("Scale", 1.0)?.max(0.01),
        collide: flag("CanCollide", false)?,
        lean: get("Lean", 0.0)?.clamp(0.0, 1.0),
        sink: get("Sink", 0.0)?,
        shadow: flag("CastShadow", true)?,
    })
}

/// The edit methods (SC3).
fn edit_methods(lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    // Raise and Lower: the middle of the brush moves `units`.
    let sculpt = |lower: bool| {
        let method = if lower { "Lower" } else { "Raise" };
        lua.create_function(
            move |lua, (this, at, size, units): (LuaInstance, mlua::Value, mlua::Value, mlua::Value)| {
                let at = position(lua, at, method)?;
                let radius = radius(lua, size, method)?;
                let units = number_or(lua, units, f32::NAN, method, "units")?;
                if units.is_nan() {
                    return Err(mlua::Error::runtime(format!(
                        "{method} needs how many units to move the ground, such as \
                         terrain:{method}(position, 10, 2)"
                    )));
                }
                let (operation, units) = if (units < 0.0) != lower {
                    (Operation::Lower, units.abs())
                } else {
                    (Operation::Raise, units.abs())
                };
                let strength = units / raise_per_stamp(radius);
                edit_terrain(lua, this.0, method, |data, placement| {
                    apply(data, placement, &brush(radius, strength), &operation, at);
                })
            },
        )
    };
    let raise = sculpt(false)?;
    let lower = sculpt(true)?;
    let smooth = lua.create_function(
        |lua, (this, at, size, amount): (LuaInstance, mlua::Value, mlua::Value, mlua::Value)| {
            let at = position(lua, at, "Smooth")?;
            let radius = radius(lua, size, "Smooth")?;
            let amount = number_or(lua, amount, 0.5, "Smooth", "amount")?.clamp(0.0, 1.0);
            edit_terrain(lua, this.0, "Smooth", |data, placement| {
                apply(
                    data,
                    placement,
                    &brush(radius, amount / BLEND_PER_STAMP),
                    &Operation::Smooth,
                    at,
                );
            })
        },
    )?;
    let flatten = lua.create_function(
        |lua,
         (this, at, size, height, amount): (
            LuaInstance,
            mlua::Value,
            mlua::Value,
            mlua::Value,
            mlua::Value,
        )| {
            let at = position(lua, at, "Flatten")?;
            let radius = radius(lua, size, "Flatten")?;
            let target = number_or(lua, height, at.y, "Flatten", "height")?;
            let amount = number_or(lua, amount, 1.0, "Flatten", "amount")?.clamp(0.0, 1.0);
            let operation = Operation::Flatten {
                target,
                mode: FlattenMode::Both,
            };
            edit_terrain(lua, this.0, "Flatten", |data, placement| {
                apply(
                    data,
                    placement,
                    &brush(radius, amount / BLEND_PER_STAMP),
                    &operation,
                    at,
                );
            })
        },
    )?;
    let paint = lua.create_function(
        |lua,
         (this, at, size, layer, amount): (
            LuaInstance,
            mlua::Value,
            mlua::Value,
            mlua::Value,
            mlua::Value,
        )| {
            let at = position(lua, at, "PaintMaterial")?;
            let radius = radius(lua, size, "PaintMaterial")?;
            let layer = layer_index(lua, this.0, layer)?;
            let amount = number_or(lua, amount, 1.0, "PaintMaterial", "amount")?.clamp(0.0, 1.0);
            let operation = Operation::Paint {
                layer,
                mode: PaintMode::Blend,
                locked: [false; MAX_TERRAIN_LAYERS],
            };
            edit_terrain(lua, this.0, "PaintMaterial", |data, placement| {
                apply(data, placement, &brush(radius, amount), &operation, at);
            })
        },
    )?;
    let erase = lua.create_function(
        |lua, (this, at, size): (LuaInstance, mlua::Value, mlua::Value)| {
            let at = position(lua, at, "ErasePaint")?;
            let radius = radius(lua, size, "ErasePaint")?;
            let operation = Operation::Erase {
                locked: [false; MAX_TERRAIN_LAYERS],
            };
            edit_terrain(lua, this.0, "ErasePaint", |data, placement| {
                apply(data, placement, &brush(radius, 1.0), &operation, at);
            })
        },
    )?;
    let holes = |fill: bool| {
        let method = if fill { "FillHole" } else { "CutHole" };
        lua.create_function(
            move |lua, (this, at, size): (LuaInstance, mlua::Value, mlua::Value)| {
                let at = position(lua, at, method)?;
                let radius = radius(lua, size, method)?;
                edit_terrain(lua, this.0, method, |data, placement| {
                    apply(
                        data,
                        placement,
                        &brush(radius, 1.0),
                        &Operation::Holes { fill },
                        at,
                    );
                })
            },
        )
    };
    let cut = holes(false)?;
    let fill = holes(true)?;
    let set_water = lua.create_function(
        |lua, (this, at, size, level): (LuaInstance, mlua::Value, mlua::Value, mlua::Value)| {
            let at = position(lua, at, "SetWater")?;
            let radius = radius(lua, size, "SetWater")?;
            let level = number_or(lua, level, at.y, "SetWater", "level")?;
            let operation = Operation::Water {
                level,
                erase: false,
                dig: 0.0,
            };
            edit_terrain(lua, this.0, "SetWater", |data, placement| {
                apply(data, placement, &hard_brush(radius), &operation, at);
            })
        },
    )?;
    let remove_water = lua.create_function(
        |lua, (this, at, size): (LuaInstance, mlua::Value, mlua::Value)| {
            let at = position(lua, at, "RemoveWater")?;
            let radius = radius(lua, size, "RemoveWater")?;
            let operation = Operation::Water {
                level: 0.0,
                erase: true,
                dig: 0.0,
            };
            edit_terrain(lua, this.0, "RemoveWater", |data, placement| {
                apply(data, placement, &hard_brush(radius), &operation, at);
            })
        },
    )?;
    let add_foliage =
        lua.create_function(
            |lua,
             (this, source, at, options): (
                LuaInstance,
                mlua::Value,
                mlua::Value,
                Option<Table>,
            )| {
                let wrong = |value: &mlua::Value| {
                    mlua::Error::runtime(format!(
                        "AddFoliage needs what to place: \"plant:<name>\", \"prop:<name>\" or a \
                     model's path, as in a ScatterRule's Models, not {}",
                        type_name(lua, value)
                    ))
                };
                let source = match &source {
                    mlua::Value::String(text) => FoliageSource::from_entry(&text.to_string_lossy())
                        .ok_or_else(|| wrong(&source))?,
                    other => return Err(wrong(other)),
                };
                let at = position(lua, at, "AddFoliage")?;
                let grid = {
                    let world = world(lua)?;
                    let (placement, data) = terrain(&world, this.0, "AddFoliage")?;
                    on_grid(&placement, data, at).ok_or_else(|| {
                        mlua::Error::runtime("AddFoliage's position is off the terrain")
                    })?
                };
                let instance = foliage_from(lua, source, grid, options)?;
                edit_terrain(lua, this.0, "AddFoliage", |data, _| {
                    if data.foliage().len() >= MAX_FOLIAGE_INSTANCES {
                        return Err(mlua::Error::runtime(format!(
                            "AddFoliage: this Terrain already holds {MAX_FOLIAGE_INSTANCES} plants \
                         and props, the most it can; use ScatterRules for more"
                        )));
                    }
                    // Through a region, so the chunk counts as changed and is
                    // drawn, collided with and sent again.
                    let (x, z) = (grid.x as usize, grid.y as usize);
                    let mut region = data.read_region(SampleRect::new(x, z, x + 1, z + 1));
                    region.foliage.push(instance);
                    data.write_region(&region);
                    Ok(())
                })?
            },
        )?;
    let remove_foliage = lua.create_function(
        |lua, (this, at, size): (LuaInstance, mlua::Value, mlua::Value)| {
            let at = position(lua, at, "RemoveFoliage")?;
            let radius = radius(lua, size, "RemoveFoliage")?;
            edit_terrain(lua, this.0, "RemoveFoliage", |data, placement| {
                let center = Vec2::new(at.x, at.z);
                let rect = axcenity_terrain::brush::footprint(data, placement, center, radius);
                let mut region = data.read_region(rect);
                let before = region.foliage.len();
                region.foliage.retain(|plant| {
                    let xz = placement.to_world_xz(data, Vec2::new(plant.x, plant.z));
                    xz.distance(center) > radius
                });
                let removed = before - region.foliage.len();
                if removed > 0 {
                    data.write_region(&region);
                }
                removed
            })
        },
    )?;
    let apply_path = lua.create_function(|lua, this: LuaInstance| {
        if lua.app_data_ref::<crate::edit::DetachOnDestroy>().is_some() {
            return Err(mlua::Error::runtime(
                "TerrainPath:Apply only works while the game runs: in the editor, use its Apply to Terrain button",
            ));
        }
        let (settings, terrains) = {
            let world = world(lua)?;
            let instance = world.get(this.0).ok_or_else(destroyed)?;
            let Some(settings) = axcenity_procedural::PathSettings::of(instance) else {
                return Ok(false);
            };
            let Some(spline) = axcenity_procedural::paths::spline_of(&world, this.0) else {
                return Err(mlua::Error::runtime(
                    "TerrainPath:Apply needs the TerrainPath to be inside a Spline",
                ));
            };
            if SplineCurve::of(&world, spline).is_none() {
                return Ok(false);
            }
            // The road's line over each terrain, every half sample: its
            // curve, or the ground beside it with FollowGround.
            type Line = (Vec<Vec3>, Vec<axcenity_procedural::elevation::Held>);
            type Target = (InstanceId, Line, Option<usize>, Option<usize>);
            let terrains: Vec<Target> = world
                .descendants(world.workspace())
                .into_iter()
                .filter_map(|id| {
                    let data = world.terrain(id)?;
                    let placement = Placement::of(world.get(id)?)?;
                    let cell = placement.cell_size(data).min_element().max(1e-3);
                    // With what holds each point up: Apply leaves the ground
                    // under a bridge, or a block the road lies on, alone.
                    let line = axcenity_procedural::road_line_held(
                        &world,
                        this.0,
                        (cell / 2.0).max(0.25),
                    )?;
                    let layers = layers(&world, id);
                    let find = |wanted: &str| {
                        (!wanted.is_empty())
                            .then(|| {
                                layers.iter().position(|&layer| {
                                    world.get(layer).is_some_and(|l| l.name() == wanted)
                                })
                            })
                            .flatten()
                    };
                    Some((id, line, find(&settings.layer), find(&settings.shoulder_layer)))
                })
                .collect();
            (settings, terrains)
        };
        let mut any = false;
        for (terrain, line, layer, shoulder) in terrains {
            let (line, held) = line;
            any |= edit_terrain(lua, terrain, "Apply", |data, placement| {
                axcenity_procedural::apply_line_held(
                    data, placement, &line, &held, &settings, layer, shoulder,
                )
                .any()
            })?;
        }
        Ok(any)
    })?;
    Ok(vec![
        (ClassName::Terrain, "Raise", raise),
        (ClassName::Terrain, "Lower", lower),
        (ClassName::Terrain, "Smooth", smooth),
        (ClassName::Terrain, "Flatten", flatten),
        (ClassName::Terrain, "PaintMaterial", paint),
        (ClassName::Terrain, "ErasePaint", erase),
        (ClassName::Terrain, "CutHole", cut),
        (ClassName::Terrain, "FillHole", fill),
        (ClassName::Terrain, "SetWater", set_water),
        (ClassName::Terrain, "RemoveWater", remove_water),
        (ClassName::Terrain, "AddFoliage", add_foliage),
        (ClassName::Terrain, "RemoveFoliage", remove_foliage),
        (ClassName::TerrainPath, "Apply", apply_path),
    ])
}

/// The Terrain `id`'s placement and data, or an error naming `method`.
fn terrain<'w>(
    world: &'w World,
    id: InstanceId,
    method: &str,
) -> mlua::Result<(Placement, &'w TerrainData)> {
    let instance = world.get(id).ok_or_else(destroyed)?;
    let placement = Placement::of(instance).ok_or_else(|| {
        mlua::Error::runtime(format!(
            "{method} needs the Terrain's Size to be positive on every axis"
        ))
    })?;
    let data = world
        .terrain(id)
        .map(|data| &**data)
        .ok_or_else(|| mlua::Error::runtime(format!("{method}: this Terrain has no ground yet")))?;
    Ok((placement, data))
}

/// `value` as a position, or an error naming `method`.
fn position(lua: &Lua, value: mlua::Value, method: &str) -> mlua::Result<Vec3> {
    LuaVector3::from_lua(value.clone(), lua)
        .map(|v| Vec3::new(v.0.x, v.0.y, v.0.z))
        .map_err(|_| {
            mlua::Error::runtime(format!(
                "{method} needs a Vector3, not a {}",
                type_name(lua, &value)
            ))
        })
}

/// Where world (`x`, `z`) is on the grid, if it's on the terrain at all.
fn on_grid(placement: &Placement, data: &TerrainData, at: Vec3) -> Option<Vec2> {
    let grid = placement.to_grid(data, at.x, at.z);
    let (size_x, size_z) = data.size();
    (grid.x >= 0.0
        && grid.y >= 0.0
        && grid.x <= (size_x - 1) as f32
        && grid.y <= (size_z - 1) as f32)
        .then_some(grid)
}

/// The sample nearest `grid`.
fn nearest(data: &TerrainData, grid: Vec2) -> (usize, usize) {
    let (size_x, size_z) = data.size();
    (
        (grid.x.round() as usize).min(size_x - 1),
        (grid.y.round() as usize).min(size_z - 1),
    )
}

/// The surface's direction under `grid`, blended from the four samples
/// round it.
fn normal_at(placement: &Placement, data: &TerrainData, grid: Vec2) -> Vec3 {
    let (size_x, size_z) = data.size();
    let x0 = (grid.x.floor() as usize).min(size_x - 1);
    let z0 = (grid.y.floor() as usize).min(size_z - 1);
    let (x1, z1) = ((x0 + 1).min(size_x - 1), (z0 + 1).min(size_z - 1));
    let (fx, fz) = (grid.x - x0 as f32, grid.y - z0 as f32);
    let n = |x, z| placement.normal(data, x, z);
    let blended = n(x0, z0) * (1.0 - fx) * (1.0 - fz)
        + n(x1, z0) * fx * (1.0 - fz)
        + n(x0, z1) * (1.0 - fx) * fz
        + n(x1, z1) * fx * fz;
    blended.normalize_or(Vec3::Y)
}

/// The world Y of the water over the ground under `grid`: the cell's
/// painted water, or the Terrain's own `Water` where the ground is below
/// its `WaterLevel`, whichever is higher. `None` where there's none.
fn water_y(
    world: &World,
    id: InstanceId,
    placement: &Placement,
    data: &TerrainData,
    grid: Vec2,
) -> Option<f32> {
    let (size_x, size_z) = data.size();
    let cell = (
        (grid.x.floor() as usize).min(size_x.saturating_sub(2)),
        (grid.y.floor() as usize).min(size_z.saturating_sub(2)),
    );
    let painted = data
        .water_at(cell.0, cell.1)
        .map(|level| placement.world_y(level));
    let instance = world.get(id)?;
    let flooded = (instance.property("Water") == Some(&Value::Bool(true)))
        .then(|| instance.property("WaterLevel").and_then(Value::as_number))
        .flatten()
        .map(|level| level as f32)
        .filter(|&level| placement.world_y(data.height_at(grid.x, grid.y)) < level);
    match (painted, flooded) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

pub fn methods(lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    let height_at = lua.create_function(|lua, (this, at): (LuaInstance, mlua::Value)| {
        let at = position(lua, at, "GetHeightAt")?;
        let world = world(lua)?;
        let (placement, data) = terrain(&world, this.0, "GetHeightAt")?;
        Ok(placement.ground_y(data, at.x, at.z).map(f64::from))
    })?;
    let normal = lua.create_function(|lua, (this, at): (LuaInstance, mlua::Value)| {
        let at = position(lua, at, "GetNormalAt")?;
        let world = world(lua)?;
        let (placement, data) = terrain(&world, this.0, "GetNormalAt")?;
        let Some(grid) = on_grid(&placement, data, at).filter(|g| !data.hole_at(g.x, g.y)) else {
            return Ok(None);
        };
        let n = normal_at(&placement, data, grid);
        Ok(Some(LuaVector3(axcenity_core::Vector3::new(n.x, n.y, n.z))))
    })?;
    let slope = lua.create_function(|lua, (this, at): (LuaInstance, mlua::Value)| {
        let at = position(lua, at, "GetSlopeAt")?;
        let world = world(lua)?;
        let (placement, data) = terrain(&world, this.0, "GetSlopeAt")?;
        let Some(grid) = on_grid(&placement, data, at).filter(|g| !data.hole_at(g.x, g.y)) else {
            return Ok(None);
        };
        let up = normal_at(&placement, data, grid).y.clamp(-1.0, 1.0);
        Ok(Some(f64::from(up.acos().to_degrees())))
    })?;
    let hole = lua.create_function(|lua, (this, at): (LuaInstance, mlua::Value)| {
        let at = position(lua, at, "IsHoleAt")?;
        let world = world(lua)?;
        let (placement, data) = terrain(&world, this.0, "IsHoleAt")?;
        Ok(on_grid(&placement, data, at).is_some_and(|g| data.hole_at(g.x, g.y)))
    })?;
    let weights = lua.create_function(|lua, (this, at): (LuaInstance, mlua::Value)| {
        let at = position(lua, at, "GetMaterialWeightsAt")?;
        let table = lua.create_table()?;
        let world = world(lua)?;
        let (placement, data) = terrain(&world, this.0, "GetMaterialWeightsAt")?;
        let Some(grid) = on_grid(&placement, data, at) else {
            return Ok(table);
        };
        let rules = MaterialRules::of(&world, this.0);
        let (x, z) = nearest(data, grid);
        let weights = sample_weights(data, &placement, &rules, x, z);
        for (index, layer) in layers(&world, this.0).into_iter().enumerate() {
            if weights[index] > 0.0 {
                table.raw_set(LuaInstance(layer), f64::from(weights[index]))?;
            }
        }
        Ok(table)
    })?;
    let material = lua.create_function(|lua, (this, at): (LuaInstance, mlua::Value)| {
        let at = position(lua, at, "GetMaterialAt")?;
        let world = world(lua)?;
        let (placement, data) = terrain(&world, this.0, "GetMaterialAt")?;
        let Some(grid) = on_grid(&placement, data, at) else {
            return Ok(None);
        };
        let rules = MaterialRules::of(&world, this.0);
        let (x, z) = nearest(data, grid);
        let weights = sample_weights(data, &placement, &rules, x, z);
        let layers = layers(&world, this.0);
        Ok(layers
            .iter()
            .enumerate()
            .max_by(|a, b| weights[a.0].total_cmp(&weights[b.0]))
            .map(|(_, &layer)| LuaInstance(layer)))
    })?;
    let biome = lua.create_function(|lua, (this, at): (LuaInstance, mlua::Value)| {
        let at = position(lua, at, "GetBiomeAt")?;
        let world = world(lua)?;
        let (placement, data) = terrain(&world, this.0, "GetBiomeAt")?;
        let Some(grid) = on_grid(&placement, data, at) else {
            return Ok(None);
        };
        let rules = MaterialRules::of(&world, this.0);
        let (x, z) = nearest(data, grid);
        let weights = biome_weights(data, &placement, &rules, x, z);
        // The biomes the rules were read from, in the same order, switched
        // off ones included (their weight is 0).
        let found = biomes(&world, this.0)
            .into_iter()
            .enumerate()
            .filter(|(index, _)| weights.get(*index).is_some_and(|&w| w > 0.0))
            .max_by(|a, b| weights[a.0].total_cmp(&weights[b.0]))
            .map(|(_, biome)| LuaInstance(biome));
        Ok(found)
    })?;
    let water = lua.create_function(|lua, (this, at): (LuaInstance, mlua::Value)| {
        let at = position(lua, at, "GetWaterLevelAt")?;
        let world = world(lua)?;
        let (placement, data) = terrain(&world, this.0, "GetWaterLevelAt")?;
        let Some(grid) = on_grid(&placement, data, at) else {
            return Ok(None);
        };
        Ok(water_y(&world, this.0, &placement, data, grid).map(f64::from))
    })?;
    let underwater = lua.create_function(|lua, (this, at): (LuaInstance, mlua::Value)| {
        let at = position(lua, at, "IsUnderwater")?;
        let world = world(lua)?;
        let (placement, data) = terrain(&world, this.0, "IsUnderwater")?;
        Ok(on_grid(&placement, data, at)
            .and_then(|grid| water_y(&world, this.0, &placement, data, grid))
            .is_some_and(|surface| at.y < surface))
    })?;
    let mut methods = edit_methods(lua)?;
    methods.extend([
        (ClassName::Terrain, "GetHeightAt", height_at),
        (ClassName::Terrain, "GetNormalAt", normal),
        (ClassName::Terrain, "GetSlopeAt", slope),
        (ClassName::Terrain, "IsHoleAt", hole),
        (ClassName::Terrain, "GetMaterialAt", material),
        (ClassName::Terrain, "GetMaterialWeightsAt", weights),
        (ClassName::Terrain, "GetBiomeAt", biome),
        (ClassName::Terrain, "GetWaterLevelAt", water),
        (ClassName::Terrain, "IsUnderwater", underwater),
    ]);
    Ok(methods)
}
