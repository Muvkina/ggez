//! Registers ggez's `Context` as Lua userdata.
//!
//! `Context` is registered at runtime with `register_userdata_type` instead of a newtype:
//! each hook call lends it to Lua with `scope.create_any_userdata_ref_mut`, which keeps its
//! `TypeId`, so other userdata can borrow it back with `borrow_scoped`/`borrow_mut_scoped`.
//! The methods themselves live in the feature modules.

use ggez::Context;
use mlua::{Lua, Result as LuaResult};

use super::{graphics, input, time, window};

/// Registers `Context` with the `ctx:` methods from every feature module.
pub(crate) fn register(lua: &Lua) -> LuaResult<()> {
    lua.register_userdata_type::<Context>(|registry| {
        time::add_context_methods(registry);
        input::add_context_methods(registry);
        window::add_context_methods(registry);
        graphics::add_context_methods(registry);
    })
}
