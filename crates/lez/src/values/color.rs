//! `Color` as the `ggez.Color` value `{ r, g, b, a }` with 0..1 components.

use ggez::graphics::Color;
use mlua::{Error as LuaError, FromLua, IntoLua, Lua, Result as LuaResult, Table, Value};

use super::value_types::{ValueType, checked_value_table, new_value_table, read_value_field};

/// A ggez `Color` as a `ggez.Color` value. Components are 0..1; `ggez.Color.new` defaults
/// alpha to 1, so every value has all four. Hex strings go through `ggez.Color.from_hex`.
pub struct LColor(pub Color);

impl LColor {
    /// The `ggez.Color` value for this color, as a table (`IntoLua` wraps it in a `Value`).
    pub(crate) fn to_value_table(&self, lua: &Lua) -> LuaResult<Table> {
        let color = self.0;
        let fields = [
            ("r", color.r),
            ("g", color.g),
            ("b", color.b),
            ("a", color.a),
        ];
        new_value_table(lua, ValueType::Color, &fields)
    }
}

impl FromLua for LColor {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let table = checked_value_table(value, lua, ValueType::Color)?;
        Ok(LColor(Color::new(
            read_value_field(&table, "r", ValueType::Color)?,
            read_value_field(&table, "g", ValueType::Color)?,
            read_value_field(&table, "b", ValueType::Color)?,
            read_value_field(&table, "a", ValueType::Color)?,
        )))
    }
}

impl IntoLua for LColor {
    fn into_lua(self, lua: &Lua) -> LuaResult<Value> {
        self.to_value_table(lua).map(Value::Table)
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

    use crate::values::value_types::lua_with_value_types;

    fn color_from_script(lua: &Lua, script: &str) -> LuaResult<Color> {
        lua.load(script).eval::<LColor>().map(|color| color.0)
    }

    #[test]
    fn color_with_all_components() {
        let lua = lua_with_value_types();
        let color = color_from_script(&lua, "return ggez.Color.new(1, 0.5, 0, 0.25)").unwrap();
        assert_eq!((color.r, color.g, color.b, color.a), (1.0, 0.5, 0.0, 0.25));
    }

    #[test]
    fn alpha_defaults_to_one() {
        let lua = lua_with_value_types();
        let color =
            color_from_script(&lua, "return ggez.Color.from({ r = 1, g = 0, b = 0 })").unwrap();
        assert_eq!((color.r, color.g, color.b, color.a), (1.0, 0.0, 0.0, 1.0));
    }

    #[test]
    fn plain_tables_strings_and_numbers_are_rejected() {
        let lua = lua_with_value_types();
        assert!(color_from_script(&lua, "return { r = 1, g = 0, b = 0 }").is_err());
        assert!(color_from_script(&lua, "return '#ff0000'").is_err());
        assert!(color_from_script(&lua, "return 42").is_err());
    }

    #[test]
    fn from_hex_and_named_colors() {
        let lua = lua_with_value_types();
        let color = color_from_script(&lua, "return ggez.Color.from_hex('#ff0000')").unwrap();
        assert_eq!(color, Color::RED);
        let color = color_from_script(&lua, "return ggez.Color.BLUE").unwrap();
        assert_eq!(color, Color::BLUE);
    }

    #[test]
    fn round_trips_through_lua() {
        let lua = lua_with_value_types();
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
