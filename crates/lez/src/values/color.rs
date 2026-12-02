//! `Color` <-> `{ r, g, b, a? }` with 0..1 components.

use ggez::graphics::Color;
use mlua::{Error as LuaError, FromLua, IntoLua, Lua, Result as LuaResult, Value};

use super::{conversion_error, read_number};

/// A ggez `Color` as the Lua table `{ r, g, b, a? }`. Components are 0..1 and alpha
/// defaults to 1. Hex strings go through `ggez.color_from_hex` instead.
pub struct LColor(pub Color);

impl FromLua for LColor {
    fn from_lua(value: Value, _lua: &Lua) -> LuaResult<Self> {
        match value {
            Value::Table(table) => Ok(LColor(Color::new(
                read_number(&table, "r", 0.0)?,
                read_number(&table, "g", 0.0)?,
                read_number(&table, "b", 0.0)?,
                read_number(&table, "a", 1.0)?,
            ))),
            other => Err(conversion_error(&other, "Color")),
        }
    }
}

impl IntoLua for LColor {
    fn into_lua(self, lua: &Lua) -> LuaResult<Value> {
        let table = lua.create_table()?;
        table.set("r", self.0.r)?;
        table.set("g", self.0.g)?;
        table.set("b", self.0.b)?;
        table.set("a", self.0.a)?;
        Ok(Value::Table(table))
    }
}

/// Parses `"#rrggbb"` or `"#rrggbbaa"` (the leading `#` is optional) into a `Color`.
///
/// # Errors
///
/// Returns a Lua runtime error for anything that isn't 6 or 8 hex digits.
pub fn parse_hex_color(text: &str) -> LuaResult<Color> {
    let hex_digits = text.trim_start_matches('#');
    let packed = u32::from_str_radix(hex_digits, 16).map_err(LuaError::external)?;
    match hex_digits.len() {
        6 => Ok(Color::from_rgb_u32(packed)),
        8 => Ok(Color::from_rgba_u32(packed)),
        _ => Err(LuaError::runtime(format!("bad hex color '{text}'"))),
    }
}
