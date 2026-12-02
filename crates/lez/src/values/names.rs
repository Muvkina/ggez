//! Enum values from their names, e.g. `"KeyA"` -> `KeyCode::KeyA`.
//!
//! ggez enables winit's `serde` feature, so winit enums deserialize from their variant name
//! through mlua's serde support.

use ggez::winit::keyboard::KeyCode;
use mlua::{Error as LuaError, Lua, LuaSerdeExt, Result as LuaResult, Value};

/// Converts a winit `KeyCode` variant name such as `"KeyA"`, `"Space"` or `"ArrowLeft"`.
///
/// # Errors
///
/// Returns a Lua runtime error naming the unknown key.
pub(crate) fn key_code(lua: &Lua, key_name: String) -> LuaResult<KeyCode> {
    lua.from_value(Value::String(lua.create_string(&key_name)?))
        .map_err(|_| {
            LuaError::runtime(format!(
                "unknown key '{key_name}' (use winit KeyCode names, e.g. \"KeyA\", \"Space\", \"ArrowLeft\")"
            ))
        })
}
