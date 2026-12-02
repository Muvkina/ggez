//! The global `ggez` table: functions and constants that don't need a ctx.

use ggez::graphics::Color;
use mlua::{Lua, Result as LuaResult, Table, Value};

use crate::values::{LColor, decode_json, encode_json, parse_hex_color};

/// ggez's named colors, exposed as `ggez.Color.<NAME>`. Keep in sync with the `Color`
/// constants in `crates/ggez/src/graphics/types.rs`.
const NAMED_COLORS: [(&str, Color); 8] = [
    ("WHITE", Color::WHITE),
    ("BLACK", Color::BLACK),
    ("RED", Color::RED),
    ("GREEN", Color::GREEN),
    ("BLUE", Color::BLUE),
    ("CYAN", Color::CYAN),
    ("MAGENTA", Color::MAGENTA),
    ("YELLOW", Color::YELLOW),
];

/// Creates the global `ggez` table. It's a plain table; the sandbox makes it read-only.
pub(crate) fn register(lua: &Lua) -> LuaResult<()> {
    let ggez_module = lua.create_table()?;
    ggez_module.set("Color", create_color_constants(lua)?)?;
    ggez_module.set("color_from_hex", lua.create_function(color_from_hex)?)?;
    ggez_module.set("json_encode", lua.create_function(json_encode)?)?;
    ggez_module.set("json_decode", lua.create_function(json_decode)?)?;
    lua.globals().set("ggez", ggez_module)
}

/// The `ggez.Color` table. The sandbox only makes the first level of global tables read-only,
/// so this table and every color in it are made read-only here; otherwise a script could
/// change `ggez.Color.RED.r` for every file in the project. Copy a color to modify it.
fn create_color_constants(lua: &Lua) -> LuaResult<Table> {
    let color_constants = lua.create_table()?;
    for (color_name, color) in NAMED_COLORS {
        // The same `{ r, g, b, a }` shape `LColor` converts to.
        let color_table = lua.create_table_from([
            ("r", color.r),
            ("g", color.g),
            ("b", color.b),
            ("a", color.a),
        ])?;
        color_table.set_readonly(true);
        color_constants.set(color_name, color_table)?;
    }
    color_constants.set_readonly(true);
    Ok(color_constants)
}

/// `ggez.color_from_hex("#rrggbb")` -> `{ r, g, b, a }`.
fn color_from_hex(_lua: &Lua, hex: String) -> LuaResult<LColor> {
    parse_hex_color(&hex).map(LColor)
}

/// `ggez.json_encode(value, pretty?)` -> JSON text, e.g. for saving a table with `ctx.fs:write`.
fn json_encode(lua: &Lua, (value, pretty): (Value, Option<bool>)) -> LuaResult<String> {
    encode_json(lua, value, pretty.unwrap_or(false))
}

/// `ggez.json_decode(text)` -> the decoded value (`null` becomes `nil`).
fn json_decode(lua: &Lua, json_text: String) -> LuaResult<Value> {
    decode_json(lua, &json_text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_colors_are_read_only_tables() {
        let lua = Lua::new();
        register(&lua).unwrap();
        let red_components: (f32, f32, f32, f32) = lua
            .load("local red = ggez.Color.RED return red.r, red.g, red.b, red.a")
            .eval()
            .unwrap();
        assert_eq!(red_components, (1.0, 0.0, 0.0, 1.0));
        for modification in ["ggez.Color.RED.r = 0", "ggez.Color.RED = {}"] {
            let error = lua.load(modification).exec().unwrap_err();
            assert!(
                error.to_string().contains("readonly"),
                "{modification}: {error}"
            );
        }
    }
}
