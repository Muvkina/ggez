//! `TextFragment` from a string or a `{ text, font?, scale?, color? }` table.

use ggez::graphics::{PxScale, TextFragment};
use mlua::{Error as LuaError, FromLua, Lua, Result as LuaResult, Table, Value};

use super::{LColor, conversion_error, reject_unknown_keys};

const FRAGMENT_KEYS: [&str; 4] = ["text", "font", "scale", "color"];

/// A ggez `TextFragment`. A plain string is a fragment with the text's own font, scale and
/// color; a table can override each of them for that part of the text.
pub struct LTextFragment(pub TextFragment);

impl FromLua for LTextFragment {
    fn from_lua(value: Value, _lua: &Lua) -> LuaResult<Self> {
        match value {
            Value::String(text) => Ok(LTextFragment(TextFragment::new(text.to_str()?.to_owned()))),
            Value::Table(fragment_table) => fragment_from_table(&fragment_table).map(LTextFragment),
            other => Err(conversion_error(&other, "TextFragment")),
        }
    }
}

fn fragment_from_table(fragment_table: &Table) -> LuaResult<TextFragment> {
    reject_unknown_keys(fragment_table, &FRAGMENT_KEYS, "text fragment")?;
    let text: String = fragment_table
        .get::<Option<String>>("text")?
        .ok_or_else(|| LuaError::runtime("a text fragment table needs a 'text' field"))?;
    let mut fragment = TextFragment::new(text);
    if let Some(font_name) = fragment_table.get::<Option<String>>("font")? {
        fragment = fragment.font(font_name);
    }
    if let Some(scale) = fragment_table.get::<Option<f32>>("scale")? {
        fragment = fragment.scale(PxScale::from(check_text_scale(scale)?));
    }
    if let Some(color) = fragment_table.get::<Option<LColor>>("color")? {
        fragment = fragment.color(color.0);
    }
    Ok(fragment)
}

/// Checks a text scale (pixel height): a finite number above 0.
///
/// # Errors
///
/// Returns a Lua runtime error for 0, negative or non-finite scales.
pub fn check_text_scale(scale: f32) -> LuaResult<f32> {
    if scale.is_finite() && scale > 0.0 {
        Ok(scale)
    } else {
        Err(LuaError::runtime(format!(
            "text scale must be above 0 (got {scale})"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::value_types::lua_with_value_types;
    use ggez::graphics::Color;

    fn fragment_from_script(script: &str) -> LuaResult<TextFragment> {
        let lua = lua_with_value_types();
        lua.load(script)
            .eval::<LTextFragment>()
            .map(|fragment| fragment.0)
    }

    #[test]
    fn strings_and_tables_become_fragments() {
        assert_eq!(fragment_from_script("'hello'").unwrap().text, "hello");
        let fragment = fragment_from_script(
            "{ text = 'hi', font = 'Pixel', scale = 32, color = ggez.Color.new(1, 0, 0) }",
        )
        .unwrap();
        assert_eq!(fragment.text, "hi");
        assert_eq!(fragment.font.as_deref(), Some("Pixel"));
        assert_eq!(fragment.scale, Some(PxScale::from(32.0)));
        assert_eq!(fragment.color, Some(Color::new(1.0, 0.0, 0.0, 1.0)));
    }

    #[test]
    fn invalid_fragments_are_errors() {
        for script in [
            "{ font = 'Pixel' }",
            "{ text = 'x', size = 3 }",
            "{ text = 'x', scale = 0 }",
            "5",
        ] {
            assert!(
                fragment_from_script(script).is_err(),
                "expected an error for {script}"
            );
        }
    }
}
