//! Terrain for scripts (scripting coverage SC2): what the ground is at a
//! point. `terrain:GetHeightAt(position)` and the methods beside it read
//! the Terrain's `TerrainData` through `axcenity_terrain`'s placement and
//! material rules, the same the editor's brushes, `scene` and `physics`
//! use, so a script sees the ground that's drawn and walked on.
//!
//! Each takes a world position and looks straight down at its X and Z (its
//! Y is only used by `IsUnderwater`). Off the terrain, or over a hole, they
//! return nil (`IsHoleAt` answers false off it).

use axcenity_core::{ClassName, InstanceId, TerrainData, Value, World};
use axcenity_terrain::Placement;
use axcenity_terrain::biomes::biomes;
use axcenity_terrain::materials::{MaterialRules, biome_weights, layers, sample_weights};
use glam::{Vec2, Vec3};
use mlua::{FromLua, Function, Lua};

use crate::instance::{LuaInstance, destroyed, world};
use crate::types::{LuaVector3, type_name};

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
    Ok(vec![
        (ClassName::Terrain, "GetHeightAt", height_at),
        (ClassName::Terrain, "GetNormalAt", normal),
        (ClassName::Terrain, "GetSlopeAt", slope),
        (ClassName::Terrain, "IsHoleAt", hole),
        (ClassName::Terrain, "GetMaterialAt", material),
        (ClassName::Terrain, "GetMaterialWeightsAt", weights),
        (ClassName::Terrain, "GetBiomeAt", biome),
        (ClassName::Terrain, "GetWaterLevelAt", water),
        (ClassName::Terrain, "IsUnderwater", underwater),
    ])
}
