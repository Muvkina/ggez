//! lez: Luau scripting for ggez.
//!
//! - [`api`]: everything scripts can see, one module per feature.
//! - [`conf`]: `conf.luau`, the settings read before the window opens.
//! - [`values`]: by-value conversions (Color, Vec2, Rect, DrawParam, ...).
//! - [`runtime`]: [`runtime::LuaGame`], which forwards ggez events to the script's hooks.
//! - [`error`]: conversions between ggez and Lua errors.
//! - [`require`]: Luau `require` over ggez's filesystem.

pub mod api;
pub mod conf;
pub mod error;
pub mod require;
pub mod runtime;
pub mod values;

use ggez::filesystem::Filesystem;
use mlua::{Lua, Result as LuaResult};

use crate::require::VfsRequirer;

/// Registers the whole Lua API on `lua`, replaces `require` with one that reads modules
/// through `filesystem`, then turns on the Luau sandbox.
///
/// The sandbox must come last: it freezes the globals and libraries that exist at that
/// point, and gives the script its own environment for the globals it defines.
///
/// Load the main script with the chunk name from [`require::chunk_name_for`] (e.g.
/// `@/main.luau`), so `require` inside it resolves relative to its path.
///
/// # Errors
///
/// Returns any error from registering the API or enabling the sandbox.
pub fn register(lua: &Lua, filesystem: &Filesystem) -> LuaResult<()> {
    api::register_all(lua)?;
    // Replaces mlua's default `require`, which reads the real disk with `std::fs`.
    let require_function = lua.create_require_function(VfsRequirer::new(filesystem.clone()))?;
    lua.globals().set("require", require_function)?;
    lua.sandbox(true)
}
