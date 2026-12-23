//! Surface paint for scripts: a SurfacePaint's `PaintAt(position, radius,
//! layer, strength)` paints one of its PaintLayers (or, with layer 0, the
//! part's own look back) round a point in the world, `Fill(layer)` covers
//! the whole part, `Clear(layer)` takes paint off and `GetPaintAt(position,
//! layer)` says how much of a layer is there. The paint is kept in its
//! `Data`, so it's saved and sent like any other property.

use axcenity_core::surface_paint::{Bounds, Dab, Face, MAX_PAINT_LAYERS, PaintMask};
use axcenity_core::{ClassName, InstanceId, Value, World};
use glam::{Quat, Vec3};
use mlua::{FromLua, Function, Lua};

use crate::cframe::rotation_from_orientation;
use crate::instance::{LuaInstance, destroyed, world, world_mut};
use crate::types::{LuaVector3, type_name};

/// How soft a script's dab is at its edge: halfway, as the brush starts.
const HARDNESS: f32 = 0.5;

/// A SurfacePaint read with the part it's on.
struct Target {
    /// The part's turn and middle: the frame the paint is kept in.
    rotation: Quat,
    position: Vec3,
    /// The part's box in that frame.
    bounds: Bounds,
    /// Its PaintLayers, in order (layer 1 first).
    layers: Vec<InstanceId>,
    mask: PaintMask,
}

impl Target {
    fn of(world: &World, id: InstanceId, method: &str) -> mlua::Result<Target> {
        let paint = world.get(id).ok_or_else(destroyed)?;
        let part = paint
            .parent()
            .and_then(|parent| world.get(parent))
            .filter(|part| part.class().is_base_part())
            .ok_or_else(|| {
                mlua::Error::runtime(format!(
                    "{method} needs the SurfacePaint inside a part (a Part, MeshPart or the like)"
                ))
            })?;
        let vector = |name| part.property(name).and_then(Value::as_vector3);
        let position = vector("Position").unwrap_or_default();
        let orientation = vector("Orientation").unwrap_or_default();
        let size = vector("Size").unwrap_or_default();
        let half = [size.x / 2.0, size.y / 2.0, size.z / 2.0];
        let detail = paint
            .property("Detail")
            .and_then(Value::as_number)
            .unwrap_or(axcenity_core::surface_paint::DEFAULT_DETAIL as f64)
            as f32;
        let data = paint.property("Data").and_then(Value::as_str).unwrap_or("");
        let mask = PaintMask::decode(data, detail).unwrap_or_else(|| PaintMask::new(detail));
        let layers = paint
            .children()
            .iter()
            .copied()
            .filter(|&child| {
                world
                    .get(child)
                    .is_some_and(|c| c.class() == ClassName::PaintLayer)
            })
            .take(MAX_PAINT_LAYERS)
            .collect();
        Ok(Target {
            rotation: rotation_from_orientation(orientation),
            position: Vec3::new(position.x, position.y, position.z),
            bounds: Bounds {
                min: half.map(|h| -h),
                max: half,
            },
            layers,
            mask,
        })
    }

    /// `at` (a world position) in the part's frame.
    fn local(&self, at: Vec3) -> [f32; 3] {
        (self.rotation.inverse() * (at - self.position)).to_array()
    }

    /// The side of the part's box nearest `point` (in its frame), as the
    /// way it faces.
    fn nearest_side(&self, point: [f32; 3]) -> [f32; 3] {
        let mut best = (f32::INFINITY, [0.0, 1.0, 0.0]);
        for face in Face::ALL {
            let axis = face.axis();
            let depth = self.bounds.depth(face);
            let off = (point[axis] - depth).abs();
            if off < best.0 {
                best = (off, face.direction());
            }
        }
        best.1
    }

    /// The layer `value` names: a PaintLayer in this SurfacePaint or its
    /// number (1 for the first PaintLayer, 0 for the part's own look).
    fn layer(&self, lua: &Lua, value: mlua::Value, method: &str) -> mlua::Result<usize> {
        if let Ok(LuaInstance(id)) = LuaInstance::from_lua(value.clone(), lua) {
            return self
                .layers
                .iter()
                .position(|&layer| layer == id)
                .map(|index| index + 1)
                .ok_or_else(|| {
                    mlua::Error::runtime(format!(
                        "{method} needs a PaintLayer inside this SurfacePaint"
                    ))
                });
        }
        let number = match value {
            mlua::Value::Integer(n) => n as f64,
            mlua::Value::Number(n) => n,
            _ => {
                return Err(mlua::Error::runtime(format!(
                    "{method} needs a PaintLayer or a layer number, not a {}",
                    type_name(lua, &value)
                )));
            }
        };
        if number.fract() != 0.0 || number < 0.0 || number as usize > self.layers.len() {
            return Err(mlua::Error::runtime(format!(
                "{method} has no layer {number}: this SurfacePaint has {} PaintLayer(s), and 0 is the part's own look",
                self.layers.len()
            )));
        }
        Ok(number as usize)
    }

    /// Saves the mask in the SurfacePaint `id`'s `Data`.
    fn save(&self, world: &mut World, id: InstanceId) -> mlua::Result<()> {
        world
            .set_property(id, "Data", Value::String(self.mask.encode()))
            .map_err(|why| mlua::Error::runtime(why.to_string()))
    }
}

fn position(lua: &Lua, value: mlua::Value, method: &str) -> mlua::Result<Vec3> {
    let at = LuaVector3::from_lua(value.clone(), lua).map_err(|_| {
        mlua::Error::runtime(format!(
            "{method} needs a Vector3, not a {}",
            type_name(lua, &value)
        ))
    })?;
    Ok(Vec3::new(at.0.x, at.0.y, at.0.z))
}

pub fn methods(lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    let paint_at = lua.create_function(
        |lua,
         (this, at, radius, layer, strength): (
            LuaInstance,
            mlua::Value,
            f64,
            mlua::Value,
            Option<f64>,
        )| {
            let at = position(lua, at, "PaintAt")?;
            let mut world = world_mut(lua)?;
            let mut target = Target::of(&world, this.0, "PaintAt")?;
            let layer = target.layer(lua, layer, "PaintAt")?;
            let center = target.local(at);
            let dab = Dab {
                center,
                normal: target.nearest_side(center),
                radius: radius as f32,
                strength: strength.unwrap_or(1.0) as f32,
                hardness: HARDNESS,
                layer,
                erase: false,
            };
            let bounds = target.bounds;
            let changed = target.mask.dab(&dab, Some(&bounds));
            if changed {
                target.save(&mut world, this.0)?;
            }
            Ok(changed)
        },
    )?;
    let fill = lua.create_function(
        |lua, (this, layer, amount): (LuaInstance, mlua::Value, Option<f64>)| {
            let mut world = world_mut(lua)?;
            let mut target = Target::of(&world, this.0, "Fill")?;
            let layer = target.layer(lua, layer, "Fill")?;
            let amount = amount.unwrap_or(1.0) as f32;
            let mut changed = false;
            for face in Face::ALL {
                let (min, max) = target.bounds.rect(face);
                changed |= target.mask.fill(face, min, max, layer, amount, false);
            }
            if changed {
                target.save(&mut world, this.0)?;
            }
            Ok(changed)
        },
    )?;
    let clear = lua.create_function(|lua, (this, layer): (LuaInstance, Option<mlua::Value>)| {
        let mut world = world_mut(lua)?;
        let mut target = Target::of(&world, this.0, "Clear")?;
        let layer = match layer {
            Some(layer) if !layer.is_nil() => target.layer(lua, layer, "Clear")?,
            _ => 0,
        };
        let changed = target.mask.clear(layer);
        if changed {
            target.save(&mut world, this.0)?;
        }
        Ok(changed)
    })?;
    let paint_here = lua.create_function(
        |lua, (this, at, layer): (LuaInstance, mlua::Value, mlua::Value)| {
            let at = position(lua, at, "GetPaintAt")?;
            let world = world(lua)?;
            let target = Target::of(&world, this.0, "GetPaintAt")?;
            let layer = target.layer(lua, layer, "GetPaintAt")?;
            let point = target.local(at);
            let shares = target.mask.shares_at(point, target.nearest_side(point));
            Ok(f64::from(shares[layer]))
        },
    )?;
    Ok(vec![
        (ClassName::SurfacePaint, "PaintAt", paint_at),
        (ClassName::SurfacePaint, "Fill", fill),
        (ClassName::SurfacePaint, "Clear", clear),
        (ClassName::SurfacePaint, "GetPaintAt", paint_here),
    ])
}
