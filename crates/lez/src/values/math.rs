//! Vectors and rectangles as Lua tables.

use ggez::glam::{Vec2, Vec3};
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

/// A `Vec3` as the Lua table `{ x, y, z }` (missing components default to 0). Used for spatial
/// audio now and 3D later.
pub struct LVec3(pub Vec3);

impl FromLua for LVec3 {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let table = Table::from_lua(value, lua)?;
        Ok(LVec3(Vec3::new(
            read_number(&table, "x", 0.0)?,
            read_number(&table, "y", 0.0)?,
            read_number(&table, "z", 0.0)?,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vec2_from_table_with_defaults() {
        let lua = Lua::new();
        let vector = lua.load("return { x = 3 }").eval::<LVec2>().unwrap().0;
        assert_eq!(vector, Vec2::new(3.0, 0.0));
    }

    #[test]
    fn vec2_rejects_non_tables() {
        let lua = Lua::new();
        assert!(lua.load("return 5").eval::<LVec2>().is_err());
    }

    #[test]
    fn vec3_from_table_with_defaults() {
        let lua = Lua::new();
        let vector = lua
            .load("return { x = 1, z = 3 }")
            .eval::<LVec3>()
            .unwrap()
            .0;
        assert_eq!(vector, Vec3::new(1.0, 0.0, 3.0));
    }

    #[test]
    fn rect_round_trips_through_lua() {
        let lua = Lua::new();
        let rect = lua
            .load("return { x = 1, y = 2, w = 3, h = 4 }")
            .eval::<LRect>()
            .unwrap()
            .0;
        assert_eq!(rect, Rect::new(1.0, 2.0, 3.0, 4.0));
        let table_value = LRect(rect).into_lua(&lua).unwrap();
        assert_eq!(LRect::from_lua(table_value, &lua).unwrap().0, rect);
    }
}
