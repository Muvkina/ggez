//! lez: Luau scripting for ggez.
//!
//! - [`api`]: everything scripts can see, one module per feature.
//! - [`values`]: by-value conversions (Color, Vec2, Rect, DrawParam, ...).
//! - [`runtime`]: [`runtime::LuaGame`], which forwards ggez events to the script's hooks.
//! - [`error`]: conversions between ggez and Lua errors.

pub mod api;
pub mod error;
pub mod runtime;
pub mod values;

use mlua::{Lua, Result as LuaResult};

/// Registers the whole Lua API on `lua`, then turns on the Luau sandbox.
///
/// The sandbox must come last: it freezes the globals and libraries that exist at that
/// point, and gives the script its own environment for the globals it defines.
///
/// # Errors
///
/// Returns any error from registering the API or enabling the sandbox.
pub fn register(lua: &Lua) -> LuaResult<()> {
    api::register_all(lua)?;
    lua.sandbox(true)
}
