//! Enum values from their names, e.g. `"KeyA"` -> `KeyCode::KeyA`, `"Left"` -> `MouseButton::Left`.
//!
//! ggez enables winit's `serde` feature, so winit enums deserialize from their variant name
//! through mlua's serde support.

use ggez::input::mouse::MouseButton;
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

/// Converts a mouse button name: `"Left"`, `"Right"`, `"Middle"`, `"Back"` or `"Forward"`.
/// winit's numbered `Other(n)` buttons aren't supported.
///
/// # Errors
///
/// Returns a Lua runtime error naming the unknown button.
pub(crate) fn mouse_button(lua: &Lua, button_name: String) -> LuaResult<MouseButton> {
    let button: MouseButton = lua
        .from_value(Value::String(lua.create_string(&button_name)?))
        .map_err(|_| unknown_button_error(&button_name))?;
    match button {
        MouseButton::Other(_) => Err(unknown_button_error(&button_name)),
        named_button => Ok(named_button),
    }
}

fn unknown_button_error(button_name: &str) -> LuaError {
    LuaError::runtime(format!(
        "unknown mouse button '{button_name}' (use \"Left\", \"Right\", \"Middle\", \"Back\" or \"Forward\")"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names_convert_to_key_codes() {
        let lua = Lua::new();
        assert_eq!(key_code(&lua, "KeyA".into()).unwrap(), KeyCode::KeyA);
        assert_eq!(
            key_code(&lua, "ArrowLeft".into()).unwrap(),
            KeyCode::ArrowLeft
        );
    }

    #[test]
    fn unknown_key_names_name_the_key_in_the_error() {
        let lua = Lua::new();
        let error = key_code(&lua, "Spacee".into()).unwrap_err();
        assert!(error.to_string().contains("Spacee"));
    }

    #[test]
    fn mouse_button_names() {
        let lua = Lua::new();
        assert_eq!(
            mouse_button(&lua, "Left".into()).unwrap(),
            MouseButton::Left
        );
        assert_eq!(
            mouse_button(&lua, "Forward".into()).unwrap(),
            MouseButton::Forward
        );
        assert!(mouse_button(&lua, "Leftt".into()).is_err());
    }
}
