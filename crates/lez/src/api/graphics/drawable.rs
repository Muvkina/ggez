//! The single place that decides what `canvas:draw` can draw.

use mlua::{AnyUserData, Error as LuaError, FromLua, Function, Lua, Result as LuaResult, Value};

use super::{LCanvas, LImage, LMesh, LText};
use crate::values::LDrawParam;

/// Implements `canvas:draw(drawable, param?)`.
///
/// A drawable is either a built-in userdata (Image, Mesh, Text) or any Lua table with a
/// `draw(self, canvas, param)` method. `Canvas::draw` takes `&impl Drawable`, so built-ins
/// are dispatched by trying each type; add one branch per newly bound drawable type.
pub(super) fn draw(
    lua: &Lua,
    canvas_userdata: AnyUserData,
    drawable_value: Value,
    param_value: Value,
) -> LuaResult<()> {
    // 1. Lua-defined drawable: call its `draw` with no canvas borrow held.
    //    `Table::get` follows `__index`, so metatable-based classes work.
    let custom_draw = match &drawable_value {
        Value::Table(table) => table.get::<Option<Function>>("draw")?,
        _ => None,
    };
    if let Some(draw_function) = custom_draw {
        return draw_function.call::<()>((drawable_value, canvas_userdata, param_value));
    }

    // 2. Built-in drawable: borrow the canvas mutably for the duration of the draw.
    let param = LDrawParam::from_lua(param_value, lua)?;
    let mut canvas_wrapper = canvas_userdata.borrow_mut::<LCanvas>()?;
    let canvas = canvas_wrapper.canvas_mut()?;
    let Value::UserData(drawable_userdata) = drawable_value else {
        return Err(LuaError::runtime("canvas:draw expects a drawable"));
    };
    if let Ok(image) = drawable_userdata.borrow::<LImage>() {
        canvas.draw(&image.0, param.0);
    } else if let Ok(mesh) = drawable_userdata.borrow::<LMesh>() {
        canvas.draw(&mesh.0, param.0);
    } else if let Ok(text) = drawable_userdata.borrow::<LText>() {
        canvas.draw(&text.0, param.0);
    } else {
        return Err(LuaError::runtime("canvas:draw expects a drawable"));
    }
    Ok(())
}
