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
        // Seconds per frame, averaged over recent frames (steadier than `delta`).
        methods.add_method("average_delta", |_lua, this, ()| {
            this.0.with(|ctx| ctx.time.average_delta().as_secs_f64())
        });
        // Seconds since the game started.
        methods.add_method("time_since_start", |_lua, this, ()| {
            this.0.with(|ctx| ctx.time.time_since_start().as_secs_f64())
        });
        // Frames since the game started.
        methods.add_method("ticks", |_lua, this, ()| {
            this.0.with(|ctx| ctx.time.ticks())
        });
        // For fixed timesteps: `while ctx.time:check_update_time(60) do ... end`.
        methods.add_method("check_update_time", |_lua, this, target_fps: u32| {
            this.0
                .with_mut(|ctx| ctx.time.check_update_time(target_fps))
        });
        methods.add_method("remaining_update_time", |_lua, this, ()| {
            this.0
                .with(|ctx| ctx.time.remaining_update_time().as_secs_f64())
        });
    }
}

/// Adds the `ctx.time` field.
pub(crate) fn add_context_fields(fields: &mut impl UserDataFields<Context>) {
    add_namespace(fields, "time", TimeApi);
}
