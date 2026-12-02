//! Input: mouse (keyboard, touch and motion are added here as they're bound).

use ggez::Context;
use mlua::UserDataMethods;

/// Adds the input methods to `ctx`.
pub(crate) fn add_context_methods(methods: &mut impl UserDataMethods<Context>) {
    methods.add_method("mouse_position", |_lua, ctx, ()| {
        let position = ctx.mouse.position();
        Ok((position.x, position.y))
    });
}
