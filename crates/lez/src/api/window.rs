//! Window and lifecycle: `ctx:drawable_size()`, `ctx:set_window_title()`, `ctx:request_quit()`.

use ggez::Context;
use mlua::UserDataMethods;

/// Adds the window and lifecycle methods to `ctx`.
pub(crate) fn add_context_methods(methods: &mut impl UserDataMethods<Context>) {
    methods.add_method("drawable_size", |_lua, ctx, ()| Ok(ctx.gfx.drawable_size()));
    methods.add_method("set_window_title", |_lua, ctx, title: String| {
        ctx.gfx.set_window_title(&title);
        Ok(())
    });
    methods.add_method_mut("request_quit", |_lua, ctx, ()| {
        ctx.request_quit();
        Ok(())
    });
}
