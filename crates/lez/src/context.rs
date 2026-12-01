use crate::convert::{GameResultExt, color_from_hex};
use ggez::{Context, graphics::Canvas};
use mlua::{Lua, Result as LuaResult, Table, UserData, UserDataMethods};

use crate::{
    convert::LColor,
    graphics::{LCanvas, LImage},
};

pub fn register_globals(lua: &Lua) -> LuaResult<()> {
    let table =
        lua.create_table_from([("color_from_hex", lua.create_function(color_from_hex)?)])?;
    Ok(lua.globals().set("ggez", table)?)
}

pub fn register_context(lua: &Lua) -> LuaResult<()> {
    Ok(lua.register_userdata_type::<Context>(|reg| {
        // TODO: Potentially move the add_methods to another file?
        reg.add_method("delta", |_, ctx, ()| Ok(ctx.time.delta().as_secs_f64()));
        reg.add_method("fps", |_, ctx, ()| Ok(ctx.time.fps()));
        reg.add_method_mut("check_update_time", |_, ctx, fps: u32| {
            Ok(ctx.time.check_update_time(fps))
        });

        // mouse
        reg.add_method("mouse_position", |_, ctx, ()| {
            let p = ctx.mouse.position();
            Ok((p.x, p.y))
        });
        // window
        reg.add_method("drawable_size", |_, ctx, ()| Ok(ctx.gfx.drawable_size()));
        reg.add_method("set_window_title", |_, ctx, t: String| {
            ctx.gfx.set_window_title(&t);
            Ok(())
        });
        // lifecycle
        reg.add_method_mut("request_quit", |_, ctx, ()| {
            ctx.request_quit();
            Ok(())
        });

        // constructors that need ctx live here as methods (simplest), e.g.:
        reg.add_method("new_image", |_, ctx, path: String| {
            ggez::graphics::Image::from_path(ctx, path)
                .map(LImage)
                .lua()
        });

        // constructor, registered on Context in snippet E:
        reg.add_method("new_canvas", |_, ctx, clear: Option<LColor>| {
            Ok(LCanvas(Some(Canvas::from_frame(ctx, clear.map(|c| c.0)))))
        });
    })?)
}
