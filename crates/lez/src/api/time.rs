//! Time: `ctx:delta()`, `ctx:fps()`, `ctx:check_update_time(fps)`.

use ggez::Context;
use mlua::UserDataMethods;

/// Adds the time methods to `ctx`.
pub(crate) fn add_context_methods(methods: &mut impl UserDataMethods<Context>) {
    methods.add_method("delta", |_lua, ctx, ()| Ok(ctx.time.delta().as_secs_f64()));
    methods.add_method("fps", |_lua, ctx, ()| Ok(ctx.time.fps()));
    methods.add_method_mut("check_update_time", |_lua, ctx, target_fps: u32| {
        Ok(ctx.time.check_update_time(target_fps))
    });
}
