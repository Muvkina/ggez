//! `LText` and `ctx.graphics:new_text(contents)`.

use ggez::graphics::Text;
use mlua::{UserData, UserDataMethods};

use super::GraphicsApi;
use crate::api::context::ContextHandle;
use crate::error::GameResultExt;

/// A ggez `Text`.
#[derive(Clone)]
pub struct LText(pub Text);

impl UserData for LText {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        methods.add_method_mut("set_scale", |_lua, this, scale: f32| {
            this.0.set_scale(scale);
            Ok(())
        });
        methods.add_method_mut("set_font", |_lua, this, font_name: String| {
            this.0.set_font(font_name);
            Ok(())
        });
        // Returns two numbers: `local width, height = text:measure(ctx)`.
        methods.add_method("measure", |_lua, this, ctx_handle: ContextHandle| {
            let size = ctx_handle.with(|ctx| this.0.measure(ctx))?.lua()?;
            Ok((size.x, size.y))
        });
    }
}

/// Adds `ctx.graphics:new_text(contents)`. It doesn't need ctx, but lives with the other
/// constructors so every graphics object is created the same way.
pub(super) fn add_graphics_methods(methods: &mut impl UserDataMethods<GraphicsApi>) {
    methods.add_method("new_text", |_lua, _graphics, contents: String| {
        Ok(LText(Text::new(contents)))
    });
}
