//! Everything Lua scripts can see, grouped by feature.
//!
//! Each feature module owns its userdata types, its ctx namespace (e.g. `ctx.mouse`, added
//! with `add_context_fields`) and its constructors, so adding a feature means adding one
//! module and one line in `context.rs`.

pub mod audio;
mod context;
#[cfg(test)]
mod definition_file_tests;
mod fs;
mod gamepad;
mod globals;
pub mod graphics;
mod input;
mod time;
mod window;

use mlua::{Lua, Result as LuaResult};

/// Registers every userdata type and global. `lua.sandbox(true)` must be called afterwards
/// (see [`crate::register`]), so the sandbox freezes all of them.
pub fn register_all(lua: &Lua) -> LuaResult<()> {
    context::register(lua)?;
    globals::register(lua)
}
