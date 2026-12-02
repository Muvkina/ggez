//! By-value conversions between Lua values and ggez value types.
//!
//! Nothing here needs a ggez `Context` or a window, so these conversions can be unit-tested
//! with a bare `Lua::new()`. Each value type has exactly one Lua form (see `lua-api/lez.d.luau`).

mod color;
mod draw_param;
mod json;
mod math;
mod names;
mod options;

pub use color::{LColor, parse_hex_color};
pub use draw_param::{LDrawMode, LDrawParam};
pub use json::{decode_json, encode_json};
pub use math::{LRect, LVec2, LVec3};
pub(crate) use names::{key_code, mouse_button};
pub use options::{LCursorIcon, LFullscreenType, merge_window_mode};

use mlua::{Error as LuaError, Result as LuaResult, Table, Value};

/// Reads an optional number field from `table`, using `default` when the field is missing.
pub(crate) fn read_number(table: &Table, key: &str, default: f32) -> LuaResult<f32> {
    Ok(table.get::<Option<f32>>(key)?.unwrap_or(default))
}

/// The error mlua uses when a Lua value has the wrong type for a conversion.
pub(crate) fn conversion_error(value: &Value, target_type: &str) -> LuaError {
    LuaError::FromLuaConversionError {
        from: value.type_name(),
        to: target_type.into(),
        message: None,
    }
}
