//! Variant sets for scripts (engineering toolkit M6): a VariantSet's
//! `Activate(name)` switches to one of its Variants (nil for none) and
//! `GetActive()` says which is on. The switching is `core::variants`; the
//! set's `ActiveVariant` is read-only for scripts. A set's Variants and
//! overrides are inside DataLayerService, so they stay on the server
//! (`World::is_server_only`); players get the properties they set.

use axcenity_core::ClassName;
use axcenity_core::variants::{self, Layers};
use mlua::{Function, Lua};

use crate::instance::{LuaInstance, destroyed, world, world_mut};
use crate::sides::Side;
use crate::types::type_name;

pub fn methods(lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    let activate = lua.create_function(|lua, (this, name): (LuaInstance, mlua::Value)| {
        let name = match &name {
            mlua::Value::Nil => None,
            mlua::Value::String(name) => Some(name.to_string_lossy()),
            other => {
                return Err(mlua::Error::runtime(format!(
                    "Activate(name) needs a Variant's name, such as \"Option B\", or nil for none, not a {}",
                    type_name(lua, other)
                )));
            }
        };
        if crate::system::side(lua) == Side::Client {
            return Err(mlua::Error::runtime(
                "Activate can only be called from a Script: the server switches variants, and players see the change",
            ));
        }
        let mut world = world_mut(lua)?;
        world.get(this.0).ok_or_else(destroyed)?;
        variants::activate(&mut world, this.0, name.as_deref(), Layers::Running)
            .map_err(|err| mlua::Error::runtime(format!("Activate: {err}")))
    })?;
    let get_active = lua.create_function(|lua, this: LuaInstance| {
        let world = world(lua)?;
        world.get(this.0).ok_or_else(destroyed)?;
        Ok(variants::active(&world, this.0).map(LuaInstance))
    })?;
    Ok(vec![
        (ClassName::VariantSet, "Activate", activate),
        (ClassName::VariantSet, "GetActive", get_active),
    ])
}

#[cfg(test)]
#[path = "variants_tests.rs"]
mod tests;
