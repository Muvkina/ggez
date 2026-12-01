use mlua::{Lua, Result as LuaResult};

use crate::{
    context::{register_context, register_globals},
    convert::game_err,
};

pub mod audio;
pub mod context;
pub mod convert;
pub mod graphics;
pub mod runner;

pub fn register(lua: &Lua) -> LuaResult<()> {
    register_context(lua)?;
    register_globals(lua)?;
    lua.sandbox(true)?;
    Ok(())
}
