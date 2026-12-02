//! The global `ggez` table: functions that don't need a ctx.

use mlua::{Lua, Result as LuaResult, Value};

use crate::values::{LColor, decode_json, encode_json, parse_hex_color};

/// Creates the global `ggez` table. It's a plain table; the sandbox makes it read-only.
pub(crate) fn register(lua: &Lua) -> LuaResult<()> {
    let ggez_module = lua.create_table()?;
    ggez_module.set("color_from_hex", lua.create_function(color_from_hex)?)?;
    ggez_module.set("json_encode", lua.create_function(json_encode)?)?;
    ggez_module.set("json_decode", lua.create_function(json_decode)?)?;
    lua.globals().set("ggez", ggez_module)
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
