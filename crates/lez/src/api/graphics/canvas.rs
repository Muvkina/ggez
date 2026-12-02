//! `LCanvas` and `ctx.graphics:new_canvas(clear_color?)`.

use ggez::graphics::Canvas;
use mlua::{AnyUserData, Error as LuaError, Result as LuaResult, UserData, UserDataMethods, Value};

use super::{GraphicsApi, drawable};
use crate::api::context::ContextHandle;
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

        methods.add_method_mut("finish", |_lua, this, ctx_handle: ContextHandle| {
            let canvas = this
                .0
                .take()
                .ok_or_else(|| LuaError::runtime("canvas already finished"))?;
            ctx_handle.with_mut(|ctx| canvas.finish(ctx))?.lua()
        });
    }
}

/// Adds `ctx.graphics:new_canvas(clear_color?)`: a canvas drawing to the window, cleared to
/// `clear_color` first (or not cleared when it's `nil`).
pub(super) fn add_graphics_methods(methods: &mut impl UserDataMethods<GraphicsApi>) {
    methods.add_method(
        "new_canvas",
        |_lua, graphics, clear_color: Option<LColor>| {
            let clear_color = clear_color.map(|color| color.0);
            let canvas = graphics
                .0
                .with(|ctx| Canvas::from_frame(ctx, clear_color))?;
            Ok(LCanvas(Some(canvas)))
        },
    );
}
