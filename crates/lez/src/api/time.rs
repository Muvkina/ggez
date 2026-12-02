//! `ctx.time`: frame timing.

use ggez::Context;
use mlua::{UserData, UserDataFields, UserDataMethods};

use super::context::{ContextHandle, add_namespace};

/// The `ctx.time` namespace.
pub(crate) struct TimeApi(ContextHandle);

impl UserData for TimeApi {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // Seconds since the previous frame.
        methods.add_method("delta", |_lua, this, ()| {
            this.0.with(|ctx| ctx.time.delta().as_secs_f64())
        });
        methods.add_method("fps", |_lua, this, ()| this.0.with(|ctx| ctx.time.fps()));
        // For fixed timesteps: `while ctx.time:check_update_time(60) do ... end`.
        methods.add_method("check_update_time", |_lua, this, target_fps: u32| {
            this.0
                .with_mut(|ctx| ctx.time.check_update_time(target_fps))
        });
    }
}

/// Adds the `ctx.time` field.
pub(crate) fn add_context_fields(fields: &mut impl UserDataFields<Context>) {
    add_namespace(fields, "time", TimeApi);
}
