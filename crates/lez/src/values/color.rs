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

#[cfg(test)]
mod tests {
    use super::*;

    fn color_from_script(lua: &Lua, script: &str) -> LuaResult<Color> {
        lua.load(script).eval::<LColor>().map(|color| color.0)
    }

    #[test]
    fn table_with_all_components() {
        let lua = Lua::new();
        let color = color_from_script(&lua, "return { r = 1, g = 0.5, b = 0, a = 0.25 }").unwrap();
        assert_eq!((color.r, color.g, color.b, color.a), (1.0, 0.5, 0.0, 0.25));
    }

    #[test]
    fn alpha_defaults_to_one_and_missing_channels_to_zero() {
        let lua = Lua::new();
        let color = color_from_script(&lua, "return { r = 1 }").unwrap();
        assert_eq!((color.r, color.g, color.b, color.a), (1.0, 0.0, 0.0, 1.0));
    }

    #[test]
    fn strings_and_numbers_are_rejected() {
        let lua = Lua::new();
        assert!(color_from_script(&lua, "return '#ff0000'").is_err());
        assert!(color_from_script(&lua, "return 42").is_err());
    }

    #[test]
    fn round_trips_through_lua() {
        let lua = Lua::new();
        let original = LColor(Color::new(0.25, 0.5, 0.75, 1.0));
        let table_value = original.into_lua(&lua).unwrap();
        let round_tripped = LColor::from_lua(table_value, &lua).unwrap().0;
        assert_eq!(round_tripped, Color::new(0.25, 0.5, 0.75, 1.0));
    }

    #[test]
    fn hex_colors_with_and_without_alpha() {
        assert_eq!(
            parse_hex_color("#ff0000").unwrap(),
            Color::from_rgb(255, 0, 0)
        );
        assert_eq!(
            parse_hex_color("00ff0080").unwrap(),
            Color::from_rgba(0, 255, 0, 128)
        );
    }

    #[test]
    fn invalid_hex_colors_are_errors() {
        assert!(parse_hex_color("#fff").is_err());
        assert!(parse_hex_color("#gg0000").is_err());
        assert!(parse_hex_color("").is_err());
    }
}
