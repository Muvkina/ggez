//! By-value conversions between Lua values and ggez value types.
//!
//! Nothing here needs a ggez `Context` or a window, so these conversions can be unit-tested
//! with `value_types::lua_with_value_types()`. The value types (Vec2, Vec3, Rect, Color, Quat,
//! Mat4, Camera3d) are tables with a lez-owned metatable (`value_types.rs`); each has exactly that one
//! Lua form.

#[cfg(feature = "3d")]
mod camera3d;
mod color;
mod draw_param;
mod json;
mod math;
mod names;
mod options;
mod text_fragment;
mod uniforms;
pub(crate) mod value_types;

#[cfg(feature = "3d")]
pub use camera3d::LCamera3d;
pub use color::{LColor, parse_hex_color};
#[cfg(feature = "3d")]
pub use draw_param::LDrawParam3d;
pub use draw_param::{LDrawMode, LDrawParam};
pub use json::{decode_json, encode_json};
pub use math::{LMat4, LQuat, LRect, LVec2, LVec3};
#[cfg(feature = "3d")]
pub(crate) use names::{alpha_mode, alpha_mode_values};
pub(crate) use names::{
    blend_mode, blend_mode_name, gamepad_axis, gamepad_axis_name, gamepad_button,
    gamepad_button_name, key_code, logical_key, logical_key_name, modifier, mouse_button, sampler,
    text_align, uniform_type,
};
pub use options::{LCursorIcon, LFullscreenType, merge_window_mode};
pub use text_fragment::{LTextFragment, check_text_scale};
pub use uniforms::{LUniformLayout, uniform_value};

use mlua::{Error as LuaError, Result as LuaResult, Table, Value};

/// A boolean argument or option. mlua's own `bool` conversion treats every value except `nil`
/// and `false` as `true`, so `vsync = "no"` would turn vsync on; this accepts only `true` and
/// `false` (wrap it in `Option` for "not given").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LBool(pub bool);

impl mlua::FromLua for LBool {
    fn from_lua(value: Value, _lua: &mlua::Lua) -> LuaResult<Self> {
        match value {
            Value::Boolean(flag) => Ok(LBool(flag)),
            other => Err(LuaError::FromLuaConversionError {
                from: other.type_name(),
                to: "boolean".into(),
                message: Some("expected true or false".into()),
            }),
        }
    }
}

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

/// Errors if `table` has a key that isn't in `allowed_keys`, naming the key and listing the
/// allowed ones. Option tables use this so a typo like `titel` is an error instead of being
/// silently ignored.
pub(crate) fn reject_unknown_keys(
    table: &Table,
    allowed_keys: &[&str],
    table_description: &str,
) -> LuaResult<()> {
    for pair in table.pairs::<Value, Value>() {
        let (key, _) = pair?;
        let key_text = match &key {
            Value::String(key_string) => key_string.to_string_lossy(),
            other_key => format!("{other_key:?}"),
        };
        if !allowed_keys.contains(&key_text.as_str()) {
            return Err(LuaError::runtime(format!(
                "unknown key '{key_text}' in {table_description} (expected {})",
                allowed_keys.join(", ")
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mlua::Lua;

    #[test]
    fn booleans_are_strict() {
        let lua = Lua::new();
        assert_eq!(
            lua.load("return true").eval::<LBool>().unwrap(),
            LBool(true)
        );
        assert_eq!(
            lua.load("return false").eval::<LBool>().unwrap(),
            LBool(false)
        );
        assert_eq!(
            lua.load("return nil").eval::<Option<LBool>>().unwrap(),
            None
        );
        for not_a_boolean in ["return 'yes'", "return 1", "return 0", "return {}"] {
            let error = lua.load(not_a_boolean).eval::<LBool>().unwrap_err();
            assert!(
                error.to_string().contains("expected true or false"),
                "{error}"
            );
        }
    }
}
