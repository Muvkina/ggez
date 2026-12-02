//! `ctx.window`: the game window.

use ggez::Context;
use mlua::{UserData, UserDataFields, UserDataMethods};

use super::context::{ContextHandle, add_namespace};

/// The `ctx.window` namespace.
pub(crate) struct WindowApi(ContextHandle);

impl UserData for WindowApi {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // Size of the drawable area in physical pixels: `local width, height = ...`.
        methods.add_method("drawable_size", |_lua, this, ()| {
            this.0.with(|ctx| ctx.gfx.drawable_size())
        });
        methods.add_method("set_title", |_lua, this, title: String| {
            this.0.with(|ctx| ctx.gfx.set_window_title(&title))
        });
    }
}

/// Adds the `ctx.window` field.
pub(crate) fn add_context_fields(fields: &mut impl UserDataFields<Context>) {
    add_namespace(fields, "window", WindowApi);
}
