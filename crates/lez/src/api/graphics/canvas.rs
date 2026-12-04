//! `LCanvas` and its constructors: `ctx.graphics:new_canvas(...)`, `new_image_canvas(...)`,
//! `new_screen_image_canvas(...)`, `new_msaa_canvas(...)`, `new_screen_msaa_canvas(...)`. With
//! the `3d` feature also `LCanvas3d` (`new_canvas3d(...)`, `new_image_canvas3d(...)`).

use ggez::graphics::Canvas;
use mlua::{
    AnyUserData, Error as LuaError, Result as LuaResult, UserData, UserDataMethods, UserDataRef,
    UserDataRefMut, Value,
};

use super::{
    GraphicsApi, LImage, LInstanceArray, LMesh, LScreenImage, LShader, LShaderParams, drawable,
};
use crate::api::context::ContextHandle;
use crate::error::GameResultExt;
use crate::values::{
    LBool, LColor, LDrawParam, LMat4, LRect, blend_mode, blend_mode_name, sampler,
};
#[cfg(feature = "3d")]
use {
    crate::values::{LCamera3d, alpha_mode, alpha_mode_values},
    ggez::graphics::Canvas3d,
};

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

        // `draw` draws meshes untextured; this textures `mesh` with `image`, using the mesh's
        // UV coordinates.
        methods.add_method_mut(
            "draw_textured_mesh",
            |_lua, this, (mesh, image, param): (UserDataRef<LMesh>, UserDataRef<LImage>, LDrawParam)| {
                // Mesh and Image clones are cheap handles to the same GPU buffers.
                this.canvas_mut()?
                    .draw_textured_mesh(mesh.0.clone(), image.0.clone(), param.0);
                Ok(())
            },
        );

        // Draws `mesh` once per instance, each with its instance's param, textured with the
        // array's image; `param` applies on top of all of them.
        methods.add_method_mut(
            "draw_instanced_mesh",
            |_lua,
             this,
             (mesh, instances, param): (
                UserDataRef<LMesh>,
                UserDataRef<LInstanceArray>,
                LDrawParam,
            )| {
                this.canvas_mut()?
                    .draw_instanced_mesh(mesh.0.clone(), &instances.0, param.0);
                Ok(())
            },
        );

        // Shaders for the following draws. Params are bound as they are when set: after
        // `params:set_uniforms`, call `set_shader_params` again (ggez's rule).
        methods.add_method_mut("set_shader", |_lua, this, shader: UserDataRef<LShader>| {
            this.canvas_mut()?.set_shader(&shader.0);
            Ok(())
        });
        methods.add_method_mut(
            "set_shader_params",
            |_lua, this, params: UserDataRef<LShaderParams>| {
                this.canvas_mut()?.set_shader_params(&params.0);
                Ok(())
            },
        );
        // Back to ggez's shader; also clears the shader params.
        methods.add_method_mut("set_default_shader", |_lua, this, ()| {
            this.canvas_mut()?.set_default_shader();
            Ok(())
        });
        methods.add_method_mut(
            "set_text_shader",
            |_lua, this, shader: UserDataRef<LShader>| {
                this.canvas_mut()?.set_text_shader(shader.0.clone());
                Ok(())
            },
        );
        methods.add_method_mut(
            "set_text_shader_params",
            |_lua, this, params: UserDataRef<LShaderParams>| {
                this.canvas_mut()?.set_text_shader_params(&params.0).lua()
            },
        );
        methods.add_method_mut("set_default_text_shader", |_lua, this, ()| {
            this.canvas_mut()?.set_default_text_shader();
            Ok(())
        });

        // "Nearest" keeps pixel art crisp when scaled; "Linear" smooths it.
        methods.add_method_mut("set_sampler", |_lua, this, sampler_name: String| {
            this.canvas_mut()?.set_sampler(sampler(&sampler_name)?);
            Ok(())
        });
        methods.add_method_mut("set_default_sampler", |_lua, this, ()| {
            this.canvas_mut()?.set_default_sampler();
            Ok(())
        });
        // Off by default. Merges consecutive draws with the same image, mesh and state into
        // one draw call; the picture is the same.
        methods.add_method_mut("set_batching", |_lua, this, batching: LBool| {
            this.canvas_mut()?.set_batching(batching.0);
            Ok(())
        });
        methods.add_method_mut("batching", |_lua, this, ()| {
            Ok(this.canvas_mut()?.batching())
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

        // The raw projection: overrides `set_screen_coordinates` (which then returns nil).
        methods.add_method_mut("set_projection", |_lua, this, projection: LMat4| {
            this.canvas_mut()?.set_projection(projection.0);
            Ok(())
        });
        // `transform * projection`, like ggez: `transform` applies after the projection, in
        // clip space (-1 to 1 across the canvas). For a camera in world units, use
        // `set_projection(projection() * view)` instead.
        methods.add_method_mut("mul_projection", |_lua, this, transform: LMat4| {
            this.canvas_mut()?.mul_projection(transform.0);
            Ok(())
        });
        methods.add_method_mut("projection", |_lua, this, ()| {
            Ok(LMat4(this.canvas_mut()?.projection().into()))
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

/// A ggez `Canvas3d`, plus the size of its target for the camera's aspect ratio. The canvas is
/// an `Option` for the same reason as `LCanvas`'s.
#[cfg(feature = "3d")]
pub struct LCanvas3d {
    canvas: Option<Canvas3d>,
    target_width: u32,
    target_height: u32,
}

#[cfg(feature = "3d")]
impl LCanvas3d {
    /// The canvas, or an error if `finish` was already called.
    pub(super) fn canvas_mut(&mut self) -> LuaResult<&mut Canvas3d> {
        self.canvas
            .as_mut()
            .ok_or_else(|| LuaError::runtime("canvas3d already finished"))
    }
}

#[cfg(feature = "3d")]
impl UserData for LCanvas3d {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // `add_function` for the same reason as `LCanvas`'s `draw`.
        methods.add_function(
            "draw",
            |lua, (canvas_userdata, drawable_value, param_value): (AnyUserData, Value, Value)| {
                drawable::draw3d(lua, canvas_userdata, drawable_value, param_value)
            },
        );

        // Draws the following meshes as seen from `camera`, with the canvas's aspect ratio.
        methods.add_method_mut("set_camera", |_lua, this, camera: LCamera3d| {
            let camera = camera.to_camera(this.target_width, this.target_height);
            this.canvas_mut()?.set_projection(camera.to_matrix());
            Ok(())
        });

        // How the following meshes treat transparency; see `alpha_mode` in `values/names.rs`.
        methods.add_method_mut(
            "set_alpha_mode",
            |_lua, this, (mode_name, setting): (String, Value)| {
                this.canvas_mut()?
                    .set_alpha_mode(alpha_mode(&mode_name, setting)?);
                Ok(())
            },
        );
        methods.add_method_mut("alpha_mode", |lua, this, ()| {
            alpha_mode_values(lua, this.canvas_mut()?.alpha_mode())
        });

        // Same rules as `LCanvas`'s; a 3D shader reads `Vertex3d`s and the 3D uniforms.
        methods.add_method_mut("set_shader", |_lua, this, shader: UserDataRef<LShader>| {
            this.canvas_mut()?.set_shader(&shader.0);
            Ok(())
        });
        methods.add_method_mut(
            "set_shader_params",
            |_lua, this, params: UserDataRef<LShaderParams>| {
                this.canvas_mut()?.set_shader_params(&params.0);
                Ok(())
            },
        );
        methods.add_method_mut("set_default_shader", |_lua, this, ()| {
            this.canvas_mut()?.set_default_shader();
            Ok(())
        });

        methods.add_method_mut("set_sampler", |_lua, this, sampler_name: String| {
            this.canvas_mut()?.set_sampler(sampler(&sampler_name)?);
            Ok(())
        });
        methods.add_method_mut("set_default_sampler", |_lua, this, ()| {
            this.canvas_mut()?.set_default_sampler();
            Ok(())
        });
        // Off by default. Merges consecutive draws with the same image, mesh and state into
        // one draw call; the picture is the same.
        methods.add_method_mut("set_batching", |_lua, this, batching: LBool| {
            this.canvas_mut()?.set_batching(batching.0);
            Ok(())
        });
        methods.add_method_mut("batching", |_lua, this, ()| {
            Ok(this.canvas_mut()?.batching())
        });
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

        // The raw view-projection matrix, instead of `set_camera` (whichever is set last wins).
        methods.add_method_mut("set_projection", |_lua, this, projection: LMat4| {
            this.canvas_mut()?.set_projection(projection.0);
            Ok(())
        });
        // `transform * projection`, the same order as `LCanvas`'s.
        methods.add_method_mut("mul_projection", |_lua, this, transform: LMat4| {
            this.canvas_mut()?.mul_projection(transform.0);
            Ok(())
        });
        methods.add_method_mut("projection", |_lua, this, ()| {
            Ok(LMat4(this.canvas_mut()?.projection().into()))
        });

        methods.add_method_mut("finish", |_lua, this, ctx_handle: ContextHandle| {
            let canvas = this
                .canvas
                .take()
                .ok_or_else(|| LuaError::runtime("canvas3d already finished"))?;
            ctx_handle.with_mut(|ctx| canvas.finish(ctx))?.lua()
        });
    }
}

/// Adds the 3D canvas constructors to `ctx.graphics`, with the same clear color rule as the 2D
/// ones. To draw 2D over a 3D scene (a HUD), finish the 3D canvas first, then draw with a 2D
/// canvas that has no clear color.
#[cfg(feature = "3d")]
pub(super) fn add_graphics_methods_3d(methods: &mut impl UserDataMethods<GraphicsApi>) {
    // `new_canvas3d(clear_color?)`: draws to the window.
    methods.add_method(
        "new_canvas3d",
        |_lua, graphics, clear_color: Option<LColor>| {
            let clear_color = clear_color.map(|color| color.0);
            graphics.0.with(|ctx| {
                let frame = ctx.gfx.frame();
                LCanvas3d {
                    canvas: Some(Canvas3d::from_frame(ctx, clear_color)),
                    target_width: frame.width(),
                    target_height: frame.height(),
                }
            })
        },
    );

    // `new_image_canvas3d(image, clear_color?)`: draws into an image from `new_canvas_image`.
    methods.add_method(
        "new_image_canvas3d",
        |_lua, graphics, (target_image, clear_color): (UserDataRef<LImage>, Option<LColor>)| {
            let clear_color = clear_color.map(|color| color.0);
            let target_image = target_image.0.clone();
            let (target_width, target_height) = (target_image.width(), target_image.height());
            let canvas = graphics
                .0
                .with(|ctx| Canvas3d::from_image(ctx, target_image, clear_color))?;
            Ok(LCanvas3d {
                canvas: Some(canvas),
                target_width,
                target_height,
            })
        },
    );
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
