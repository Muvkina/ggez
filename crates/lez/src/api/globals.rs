//! The global `ggez` table: functions and constants that don't need a ctx.

use mlua::{Lua, Result as LuaResult, Value};

use crate::values::value_types::add_value_types;
use crate::values::{LBool, decode_json, encode_json};

/// Creates the global `ggez` table: the value types (`ggez.Vec2`, `ggez.Rect`, `ggez.Mat4`, ...,
/// see `values/value_types.rs`) and the JSON functions. The table itself is
/// plain; the sandbox makes it read-only.
pub(crate) fn register(lua: &Lua) -> LuaResult<()> {
    let ggez_module = lua.create_table()?;
    add_value_types(lua, &ggez_module)?;
    ggez_module.set("json_encode", lua.create_function(json_encode)?)?;
    ggez_module.set("json_decode", lua.create_function(json_decode)?)?;
    lua.globals().set("ggez", ggez_module)
}

/// `ggez.json_encode(value, pretty?)` -> JSON text, e.g. for saving a table with `ctx.fs:write`.
/// Value types are written as their fields; read them back with `ggez.Vec2.from(...)` and so on.
fn json_encode(lua: &Lua, (value, pretty): (Value, Option<LBool>)) -> LuaResult<String> {
    encode_json(lua, value, pretty.is_some_and(|pretty| pretty.0))
}

/// `ggez.json_decode(text)` -> the decoded value (`null` becomes `nil`).
fn json_decode(lua: &Lua, json_text: String) -> LuaResult<Value> {
    decode_json(lua, &json_text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_types_survive_a_json_round_trip_through_from() {
        let lua = Lua::new();
        register(&lua).unwrap();
        let (json_text, right_edge): (String, f32) = lua
            .load(
                r#"
                local saved = ggez.json_encode({ bounds = ggez.Rect.new(1, 2, 3, 4) })
                local loaded = ggez.json_decode(saved)
                return saved, ggez.Rect.from(loaded.bounds):right()
                "#,
            )
            .eval()
            .unwrap();
        assert_eq!(json_text, r#"{"bounds":{"h":4,"w":3,"x":1,"y":2}}"#);
        assert_eq!(right_edge, 4.0);
    }
}
