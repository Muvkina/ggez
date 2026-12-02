//! Vectors and rectangles as Lua tables.

use ggez::glam::Vec2;
use ggez::graphics::Rect;
use mlua::{FromLua, IntoLua, Lua, Result as LuaResult, Table, Value};

use super::read_number;

/// A `Vec2` as the Lua table `{ x, y }`. There's no `IntoLua`: bindings return two numbers
/// (`local x, y = ...`) instead of a table.
pub struct LVec2(pub Vec2);

impl FromLua for LVec2 {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        // `Table::from_lua` produces mlua's standard conversion error for non-tables.
        let table = Table::from_lua(value, lua)?;
        Ok(LVec2(Vec2::new(
            read_number(&table, "x", 0.0)?,
            read_number(&table, "y", 0.0)?,
        )))
    }
}

/// A `Rect` as the Lua table `{ x, y, w, h }`.
pub struct LRect(pub Rect);

impl FromLua for LRect {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let table = Table::from_lua(value, lua)?;
        Ok(LRect(Rect::new(
            read_number(&table, "x", 0.0)?,
            read_number(&table, "y", 0.0)?,
            read_number(&table, "w", 0.0)?,
            read_number(&table, "h", 0.0)?,
        )))
    }
}

impl IntoLua for LRect {
    fn into_lua(self, lua: &Lua) -> LuaResult<Value> {
        let table = lua.create_table()?;
        table.set("x", self.0.x)?;
        table.set("y", self.0.y)?;
        table.set("w", self.0.w)?;
        table.set("h", self.0.h)?;
        Ok(Value::Table(table))
    }
}
