//! `LCanvas`: a frame canvas that scripts draw onto and then `finish`.

use ggez::Context;
use ggez::graphics::Canvas;
use mlua::{AnyUserData, Error as LuaError, Result as LuaResult, UserData, UserDataMethods, Value};

use super::drawable;
use crate::error::GameResultExt;
use crate::values::LColor;

/// A ggez `Canvas`. It's an `Option` because `Canvas::finish` consumes the canvas, and
/// Lua only ever lends us `&mut`, so `finish` takes it out and leaves `None`.
pub struct LCanvas(pub Option<Canvas>);

impl LCanvas {
    /// The canvas, or an error if `finish` was already called.
    pub(super) fn canvas_mut(&mut self) -> LuaResult<&mut Canvas> {
        self.0
            .as_mut()
            .ok_or_else(|| LuaError::runtime("canvas already finished"))
    }
}

impl UserData for LCanvas {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // `add_function`, not `add_method_mut`: a Lua table's own `draw` calls
        // `canvas:draw` again, which would fail with "already mutably borrowed" if this
        // call were holding a borrow of the canvas.
        methods.add_function(
            "draw",
            |lua, (canvas_userdata, drawable_value, param_value): (AnyUserData, Value, Value)| {
                drawable::draw(lua, canvas_userdata, drawable_value, param_value)
            },
        );

        methods.add_method_mut("finish", |_lua, this, ctx_userdata: AnyUserData| {
            let canvas = this
                .0
                .take()
                .ok_or_else(|| LuaError::runtime("canvas already finished"))?;
            // ctx is ref-scoped userdata, so only the *_scoped borrows work on it; a plain
            // `borrow_mut` returns a type mismatch.
            ctx_userdata
                .borrow_mut_scoped::<Context, _>(|ctx| canvas.finish(ctx))?
                .lua()
        });
    }
}

/// Adds `ctx:new_canvas(clear_color?)`.
pub(super) fn add_context_methods(methods: &mut impl UserDataMethods<Context>) {
    methods.add_method("new_canvas", |_lua, ctx, clear_color: Option<LColor>| {
        let clear_color = clear_color.map(|color| color.0);
        Ok(LCanvas(Some(Canvas::from_frame(ctx, clear_color))))
    });
}
