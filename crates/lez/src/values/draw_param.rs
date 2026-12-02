//! `DrawParam` and `DrawMode` from Lua values.

use ggez::glam::Vec2;
use ggez::graphics::{DrawMode, DrawParam};
use mlua::{Error as LuaError, FromLua, Lua, Result as LuaResult, Value};

use super::{LColor, LRect, LVec2, conversion_error, read_number};

/// A `DrawParam` from an optional Lua table. Every field is optional, and `nil` means
/// `DrawParam::new()`. Fields: `x`/`y` or `dest`, `rotation`, `scale` (number or Vec2),
/// `offset`, `color`, `src`, `z`.
pub struct LDrawParam(pub DrawParam);

impl FromLua for LDrawParam {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let table = match value {
            Value::Nil => return Ok(LDrawParam(DrawParam::new())),
            Value::Table(table) => table,
            other => return Err(conversion_error(&other, "DrawParam")),
        };
        let mut param = DrawParam::new();

        // Position: either `dest = { x, y }` or `x`/`y` directly on the param table.
        if let Some(dest) = table.get::<Option<LVec2>>("dest")? {
            param = param.dest(dest.0);
        } else if table.contains_key("x")? || table.contains_key("y")? {
            param = param.dest(Vec2::new(
                read_number(&table, "x", 0.0)?,
                read_number(&table, "y", 0.0)?,
            ));
        }
        if let Some(rotation) = table.get::<Option<f32>>("rotation")? {
            param = param.rotation(rotation);
        }
        // Scale: a single number scales uniformly, a table is a Vec2.
        match table.get::<Value>("scale")? {
            Value::Nil => {}
            Value::Number(uniform_scale) => param = param.scale(Vec2::splat(uniform_scale as f32)),
            Value::Integer(uniform_scale) => param = param.scale(Vec2::splat(uniform_scale as f32)),
            scale_table => param = param.scale(LVec2::from_lua(scale_table, lua)?.0),
        }
        if let Some(offset) = table.get::<Option<LVec2>>("offset")? {
            param = param.offset(offset.0);
        }
        if let Some(color) = table.get::<Option<LColor>>("color")? {
            param = param.color(color.0);
        }
        if let Some(source_rect) = table.get::<Option<LRect>>("src")? {
            param = param.src(source_rect.0);
        }
        if let Some(z_index) = table.get::<Option<i32>>("z")? {
            param = param.z(z_index);
        }
        Ok(LDrawParam(param))
    }
}

/// A `DrawMode` from `"fill"`, `"line"` (1px stroke) or a number (stroke of that width).
pub struct LDrawMode(pub DrawMode);

impl FromLua for LDrawMode {
    fn from_lua(value: Value, _lua: &Lua) -> LuaResult<Self> {
        match value {
            Value::String(mode_name) if mode_name.to_str()? == "fill" => {
                Ok(LDrawMode(DrawMode::fill()))
            }
            Value::String(mode_name) if mode_name.to_str()? == "line" => {
                Ok(LDrawMode(DrawMode::stroke(1.0)))
            }
            Value::Number(stroke_width) => Ok(LDrawMode(DrawMode::stroke(stroke_width as f32))),
            Value::Integer(stroke_width) => Ok(LDrawMode(DrawMode::stroke(stroke_width as f32))),
            _ => Err(LuaError::runtime(
                "draw mode must be \"fill\", \"line\" or a stroke width",
            )),
        }
    }
}
