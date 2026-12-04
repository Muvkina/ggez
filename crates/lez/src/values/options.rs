//! Window and cursor options: fullscreen and cursor names, and the `ctx.window:set_mode(...)`
//! table.
//!
//! Names are the CamelCase variant names of the ggez/winit enums (`"Desktop"`, `"NotAllowed"`),
//! converted through serde like the key names in `names.rs`.

use ggez::conf::{FullscreenType, WindowMode};
use ggez::input::mouse::CursorIcon;
use ggez::winit::dpi::LogicalSize;
use mlua::{Error as LuaError, FromLua, Lua, LuaSerdeExt, Result as LuaResult, Table, Value};

use crate::values::{LBool, LVec2, conversion_error, reject_unknown_keys};

/// The fields `merge_window_mode` reads; anything else in the table is an error.
const WINDOW_MODE_KEYS: [&str; 14] = [
    "width",
    "height",
    "maximized",
    "fullscreen_type",
    "borderless",
    "transparent",
    "min_width",
    "min_height",
    "max_width",
    "max_height",
    "resizable",
    "visible",
    "resize_on_scale_factor_change",
    "logical_size",
];

/// A `FullscreenType` from `"Windowed"`, `"True"` or `"Desktop"`.
pub struct LFullscreenType(pub FullscreenType);

impl FromLua for LFullscreenType {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let Value::String(name) = &value else {
            return Err(conversion_error(&value, "FullscreenType"));
        };
        let name = name.to_string_lossy();
        lua.from_value(value).map(LFullscreenType).map_err(|_| {
            LuaError::runtime(format!(
                "unknown fullscreen type '{name}' (use \"Windowed\", \"True\" or \"Desktop\")"
            ))
        })
    }
}

/// A winit `CursorIcon` from its variant name, e.g. `"Default"`, `"Pointer"`, `"NotAllowed"`.
pub struct LCursorIcon(pub CursorIcon);

impl FromLua for LCursorIcon {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let Value::String(name) = &value else {
            return Err(conversion_error(&value, "CursorName"));
        };
        let name = name.to_string_lossy();
        lua.from_value(value).map(LCursorIcon).map_err(|_| {
            LuaError::runtime(format!(
                "unknown cursor '{name}' (use winit CursorIcon names, e.g. \"Default\", \"Pointer\", \"Text\")"
            ))
        })
    }
}

/// Applies the fields present in a `set_mode` table to `window_mode` and returns the result.
/// Missing fields keep their current value, so `set_mode({ borderless = true })` changes only
/// that one option.
///
/// # Errors
///
/// Returns a Lua error if a field has the wrong type or the table has an unknown key.
pub fn merge_window_mode(table: &Table, mut window_mode: WindowMode) -> LuaResult<WindowMode> {
    reject_unknown_keys(table, &WINDOW_MODE_KEYS, "window mode")?;
    if let Some(width) = table.get::<Option<f32>>("width")? {
        window_mode.width = width;
    }
    if let Some(height) = table.get::<Option<f32>>("height")? {
        window_mode.height = height;
    }
    if let Some(maximized) = table.get::<Option<LBool>>("maximized")? {
        window_mode.maximized = maximized.0;
    }
    if let Some(fullscreen_type) = table.get::<Option<LFullscreenType>>("fullscreen_type")? {
        window_mode.fullscreen_type = fullscreen_type.0;
    }
    if let Some(borderless) = table.get::<Option<LBool>>("borderless")? {
        window_mode.borderless = borderless.0;
    }
    if let Some(transparent) = table.get::<Option<LBool>>("transparent")? {
        window_mode.transparent = transparent.0;
    }
    if let Some(min_width) = table.get::<Option<f32>>("min_width")? {
        window_mode.min_width = min_width;
    }
    if let Some(min_height) = table.get::<Option<f32>>("min_height")? {
        window_mode.min_height = min_height;
    }
    if let Some(max_width) = table.get::<Option<f32>>("max_width")? {
        window_mode.max_width = max_width;
    }
    if let Some(max_height) = table.get::<Option<f32>>("max_height")? {
        window_mode.max_height = max_height;
    }
    if let Some(resizable) = table.get::<Option<LBool>>("resizable")? {
        window_mode.resizable = resizable.0;
    }
    if let Some(visible) = table.get::<Option<LBool>>("visible")? {
        window_mode.visible = visible.0;
    }
    if let Some(resize_on_scale_factor_change) =
        table.get::<Option<LBool>>("resize_on_scale_factor_change")?
    {
        window_mode.resize_on_scale_factor_change = resize_on_scale_factor_change.0;
    }
    if let Some(logical_size) = table.get::<Option<LVec2>>("logical_size")? {
        window_mode.logical_size = Some(LogicalSize::new(logical_size.0.x, logical_size.0.y));
    }
    Ok(window_mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_names_convert() {
        let lua = Lua::new();
        let desktop: LFullscreenType = lua.load(r#""Desktop""#).eval().unwrap();
        assert_eq!(desktop.0, FullscreenType::Desktop);
        let cursor: LCursorIcon = lua.load(r#""NotAllowed""#).eval().unwrap();
        assert_eq!(cursor.0, CursorIcon::NotAllowed);
        let error = lua
            .load(r#""desktop""#)
            .eval::<LFullscreenType>()
            .err()
            .unwrap();
        assert!(error.to_string().contains("'desktop'"));
    }

    #[test]
    fn set_mode_keeps_fields_that_are_not_given() {
        let lua = Lua::new();
        let current_mode = WindowMode::default()
            .dimensions(640.0, 480.0)
            .resizable(true);
        let table: Table = lua.load("{ borderless = true }").eval().unwrap();
        let merged_mode = merge_window_mode(&table, current_mode).unwrap();
        assert!(merged_mode.borderless);
        assert!(merged_mode.resizable);
        assert_eq!((merged_mode.width, merged_mode.height), (640.0, 480.0));
    }

    #[test]
    fn set_mode_takes_logical_size_as_a_vec2() {
        let lua = crate::values::value_types::lua_with_value_types();
        let table: Table = lua
            .load("{ logical_size = ggez.Vec2.new(320, 180) }")
            .eval()
            .unwrap();
        let merged_mode = merge_window_mode(&table, WindowMode::default()).unwrap();
        assert_eq!(
            merged_mode.logical_size,
            Some(LogicalSize::new(320.0, 180.0))
        );
    }

    #[test]
    fn set_mode_rejects_unknown_keys() {
        let lua = Lua::new();
        let table: Table = lua.load("{ widht = 800 }").eval().unwrap();
        let error = merge_window_mode(&table, WindowMode::default()).unwrap_err();
        assert!(error.to_string().contains("unknown key 'widht'"), "{error}");
    }
}
