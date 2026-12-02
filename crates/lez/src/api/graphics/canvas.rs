//! `LCanvas` and its constructors: `ctx.graphics:new_canvas(...)`, `new_image_canvas(...)`,
//! `new_screen_image_canvas(...)`, `new_msaa_canvas(...)`, `new_screen_msaa_canvas(...)`.

use ggez::graphics::Canvas;
use mlua::{
    AnyUserData, Error as LuaError, Result as LuaResult, UserData, UserDataMethods, UserDataRef,
    UserDataRefMut, Value,
};

use super::{GraphicsApi, LImage, LScreenImage, drawable};
use crate::api::context::ContextHandle;
use crate::error::GameResultExt;
use crate::values::{LColor, LRect, blend_mode, blend_mode_name, sampler};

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

        // "Nearest" keeps pixel art crisp when scaled; "Linear" smooths it.
        methods.add_method_mut("set_sampler", |_lua, this, sampler_name: String| {
            this.canvas_mut()?.set_sampler(sampler(&sampler_name)?);
            Ok(())
        });
        methods.add_method_mut("set_default_sampler", |_lua, this, ()| {
            this.canvas_mut()?.set_default_sampler();
            Ok(())
        });
        methods.add_method_mut("set_blend_mode", |_lua, this, mode_name: String| {
            this.canvas_mut()?.set_blend_mode(blend_mode(&mode_name)?);
            Ok(())
        });
        methods.add_method_mut("blend_mode", |_lua, this, ()| {
            Ok(blend_mode_name(this.canvas_mut()?.blend_mode()))
        });
        // Only pixels inside `rect` are drawn. ggez rejects empty rects and ones starting
        // outside the canvas, and clamps the rest to the canvas size.
        methods.add_method_mut("set_scissor_rect", |_lua, this, rect: LRect| {
            this.canvas_mut()?.set_scissor_rect(rect.0).lua()
        });
        methods.add_method_mut("scissor_rect", |_lua, this, ()| {
            Ok(LRect(this.canvas_mut()?.scissor_rect()))
        });
        methods.add_method_mut("set_default_scissor_rect", |_lua, this, ()| {
            this.canvas_mut()?.set_default_scissor_rect();
            Ok(())
        });
        // The area of the game world that fills the canvas, e.g. `{ x = 0, y = 0, w = 320,
        // h = 180 }` for a fixed virtual resolution scaled to the window.
        methods.add_method_mut("set_screen_coordinates", |_lua, this, rect: LRect| {
            // A zero width or height would divide by zero in the projection matrix.
            if rect.0.w == 0.0 || rect.0.h == 0.0 || !rect.0.w.is_finite() || !rect.0.h.is_finite()
            {
                return Err(LuaError::runtime(format!(
                    "screen coordinates need a non-zero, finite width and height (got {}x{})",
                    rect.0.w, rect.0.h
                )));
            }
            this.canvas_mut()?.set_screen_coordinates(rect.0);
            Ok(())
        });
        // `nil` unless `set_screen_coordinates` was used.
        methods.add_method_mut("screen_coordinates", |_lua, this, ()| {
            Ok(this.canvas_mut()?.screen_coordinates().map(LRect))
        });

        methods.add_method_mut("finish", |_lua, this, ctx_handle: ContextHandle| {
            let canvas = this
                .0
                .take()
                .ok_or_else(|| LuaError::runtime("canvas already finished"))?;
            ctx_handle.with_mut(|ctx| canvas.finish(ctx))?.lua()
        });
    }
}

/// Adds the canvas constructors to `ctx.graphics`. Each takes its target(s) first and an
/// optional `clear_color` last; `nil` means the target isn't cleared before drawing.
pub(super) fn add_graphics_methods(methods: &mut impl UserDataMethods<GraphicsApi>) {
    // `new_canvas(clear_color?)`: draws to the window.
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

    // `new_image_canvas(image, clear_color?)`: draws into an image from `new_canvas_image`.
    methods.add_method(
        "new_image_canvas",
        |_lua, graphics, (target_image, clear_color): (UserDataRef<LImage>, Option<LColor>)| {
            let clear_color = clear_color.map(|color| color.0);
            // `Image` clones are cheap handles to the same GPU texture.
            let target_image = target_image.0.clone();
            let canvas = graphics
                .0
                .with(|ctx| Canvas::from_image(ctx, target_image, clear_color))?;
            Ok(LCanvas(Some(canvas)))
        },
    );

    // `new_screen_image_canvas(screen_image, clear_color?)`: draws into a window-sized image.
    methods.add_method(
        "new_screen_image_canvas",
        |_lua,
         graphics,
         (mut target_screen_image, clear_color): (UserDataRefMut<LScreenImage>, Option<LColor>)| {
            let clear_color = clear_color.map(|color| color.0);
            let canvas = graphics.0.with(|ctx| {
                Canvas::from_screen_image(ctx, &mut target_screen_image.0, clear_color)
            })?;
            Ok(LCanvas(Some(canvas)))
        },
    );

    // `new_msaa_canvas(msaa_image, resolve_image, clear_color?)`: draws into a multisampled
    // image (`samples = 4`) and resolves the result into a normal image (`samples = 1`).
    methods.add_method(
        "new_msaa_canvas",
        |_lua,
         graphics,
         (msaa_image, resolve_image, clear_color): (
            UserDataRef<LImage>,
            UserDataRef<LImage>,
            Option<LColor>,
        )| {
            let clear_color = clear_color.map(|color| color.0);
            let msaa_image = msaa_image.0.clone();
            let resolve_image = resolve_image.0.clone();
            let canvas = graphics
                .0
                .with(|ctx| Canvas::from_msaa(ctx, msaa_image, resolve_image, clear_color))?;
            Ok(LCanvas(Some(canvas)))
        },
    );

    // `new_screen_msaa_canvas(msaa_screen_image, resolve_screen_image, clear_color?)`: the
    // window-sized version of `new_msaa_canvas`. Passing the same screen image twice is a Lua
    // error ("already borrowed"), not a crash.
    methods.add_method(
        "new_screen_msaa_canvas",
        |_lua,
         graphics,
         (mut msaa_screen_image, mut resolve_screen_image, clear_color): (
            UserDataRefMut<LScreenImage>,
            UserDataRefMut<LScreenImage>,
            Option<LColor>,
        )| {
            let clear_color = clear_color.map(|color| color.0);
            let canvas = graphics.0.with(|ctx| {
                Canvas::from_screen_msaa(
                    ctx,
                    &mut msaa_screen_image.0,
                    &mut resolve_screen_image.0,
                    clear_color,
                )
            })?;
            Ok(LCanvas(Some(canvas)))
        },
    );
}
