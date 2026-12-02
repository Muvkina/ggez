//! JSON text <-> Lua values, for `ggez.json_encode` / `ggez.json_decode` (saving tables with
//! `ctx.fs`). Goes through mlua's serde support with `serde_json::Value` in between.

use mlua::serde::{DeserializeOptions, SerializeOptions};
use mlua::{Error as LuaError, Lua, LuaSerdeExt, Result as LuaResult, Value};

/// Encodes a Lua value (table, string, number, boolean or nil) as JSON text.
///
/// Tables with keys `1..n` become arrays (holes become `null`), other tables become objects.
/// Empty tables become `{}`, except tables that came from a decoded `[]` (mlua marks those as
/// arrays). Object keys must be strings: JSON has no number keys, and decoding gives string
/// keys back, so `{ [101] = 3 }` couldn't round-trip anyway.
///
/// # Errors
///
/// Returns a Lua error for values JSON can't hold: functions, userdata, tables that contain
/// themselves, tables with non-string keys (including lists mixed with named keys), and NaN or
/// infinite numbers (serde_json would silently write those as `null`).
pub fn encode_json(lua: &Lua, value: Value, pretty: bool) -> LuaResult<String> {
    let options = DeserializeOptions::new()
        // Same text for the same table on every run, so saves diff cleanly.
        .sort_keys(true)
        // Without this, `{ 1, 2, name = "x" }` would silently drop `name`.
        .detect_mixed_tables(true);
    // Checked first because the conversion below turns them into `null` without an error.
    // `from_value_with` would catch self-containing tables, but this walk runs first, so it
    // keeps its own depth limit instead of looping forever on one.
    reject_non_finite_numbers(&value, 0)?;
    let json_value: serde_json::Value = lua.from_value_with(value, options).map_err(|error| {
        let message = error.to_string();
        let hint = if message.contains("expected a string key") {
            " (tables must be lists with keys 1..n, or have only string keys)"
        } else {
            ""
        };
        LuaError::runtime(format!("can't encode as JSON: {message}{hint}"))
    })?;
    let json_text = if pretty {
        serde_json::to_string_pretty(&json_value)
    } else {
        serde_json::to_string(&json_value)
    };
    json_text.map_err(|error| LuaError::runtime(format!("can't encode as JSON: {error}")))
}

/// Nesting depth at which encoding gives up; matches mlua's default recursion limit.
const MAX_NESTING_DEPTH: usize = 128;

/// Returns an error for NaN or infinite numbers anywhere inside `value`.
fn reject_non_finite_numbers(value: &Value, depth: usize) -> LuaResult<()> {
    if depth > MAX_NESTING_DEPTH {
        return Err(LuaError::runtime(
            "can't encode as JSON: tables are nested too deeply (or contain themselves)",
        ));
    }
    match value {
        Value::Number(number) if !number.is_finite() => Err(LuaError::runtime(format!(
            "can't encode as JSON: {number} is not a finite number (JSON has no NaN or infinity)"
        ))),
        Value::Table(table) => {
            table.for_each(|_key: Value, entry: Value| reject_non_finite_numbers(&entry, depth + 1))
        }
        _ => Ok(()),
    }
}

/// Decodes JSON text into Lua values. JSON `null` becomes `nil`, so a `null` inside an array
/// leaves a hole in the resulting table.
///
/// # Errors
///
/// Returns a Lua error with serde_json's line and column for invalid JSON.
pub fn decode_json(lua: &Lua, json_text: &str) -> LuaResult<Value> {
    let json_value: serde_json::Value = serde_json::from_str(json_text)
        .map_err(|error| LuaError::runtime(format!("invalid JSON: {error}")))?;
    // mlua's default turns `null` into a light-userdata sentinel; scripts expect plain nil.
    let options = SerializeOptions::new()
        .serialize_none_to_null(false)
        .serialize_unit_to_null(false);
    lua.to_value_with(&json_value, options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_script_value(lua: &Lua, script: &str) -> LuaResult<String> {
        let value: Value = lua.load(script).eval()?;
        encode_json(lua, value, false)
    }

    #[test]
    fn tables_encode_with_sorted_keys() {
        let lua = Lua::new();
        assert_eq!(
            encode_script_value(&lua, "{ name = 'ada', scores = { 3, 1 }, alive = true }").unwrap(),
            r#"{"alive":true,"name":"ada","scores":[3,1]}"#
        );
    }

    #[test]
    fn unsupported_values_are_errors() {
        let lua = Lua::new();
        assert!(encode_script_value(&lua, "{ callback = print }").is_err());
        assert!(encode_script_value(&lua, "{ 1, 2, name = 'mixed' }").is_err());
        assert!(encode_script_value(&lua, "{ [101] = 3 }").is_err());
        assert!(encode_script_value(&lua, "{ best_time = math.huge }").is_err());
        assert!(encode_script_value(&lua, "{ { 0/0 } }").is_err());
        assert!(encode_script_value(&lua, "local t = {}; t.self = t; return t").is_err());
    }

    #[test]
    fn list_holes_become_null() {
        let lua = Lua::new();
        assert_eq!(
            encode_script_value(&lua, "{ 1, nil, 3 }").unwrap(),
            "[1,null,3]"
        );
    }

    #[test]
    fn decoded_json_round_trips() {
        let lua = Lua::new();
        let original_text = r#"{"empty":[],"level":2,"name":"ada","position":{"x":1.5,"y":-2}}"#;
        let decoded_value = decode_json(&lua, original_text).unwrap();
        assert_eq!(
            encode_json(&lua, decoded_value, false).unwrap(),
            original_text
        );
    }

    #[test]
    fn null_decodes_to_nil() {
        let lua = Lua::new();
        let decoded_value = decode_json(&lua, r#"{"missing":null}"#).unwrap();
        let decoded_table = decoded_value.as_table().unwrap();
        assert!(decoded_table.get::<Value>("missing").unwrap().is_nil());
    }

    #[test]
    fn invalid_json_is_an_error() {
        let lua = Lua::new();
        assert!(decode_json(&lua, "{ not json").is_err());
    }
}
