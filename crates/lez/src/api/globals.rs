//! The global `ggez` table: functions that don't need a ctx.

use mlua::{Lua, Result as LuaResult};

use crate::values::{LColor, parse_hex_color};

/// Creates the global `ggez` table. It's a plain table; the sandbox makes it read-only.
pub(crate) fn register(lua: &Lua) -> LuaResult<()> {
    let ggez_module =
        lua.create_table_from([("color_from_hex", lua.create_function(color_from_hex)?)])?;
    lua.globals().set("ggez", ggez_module)
}

/// `ggez.color_from_hex("#rrggbb")` -> `{ r, g, b, a }`.
fn color_from_hex(_lua: &Lua, hex: String) -> LuaResult<LColor> {
    parse_hex_color(&hex).map(LColor)
}
