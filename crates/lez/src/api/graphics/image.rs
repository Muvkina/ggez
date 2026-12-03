//! `LImage`, `LScreenImage` and their constructors: `ctx.graphics:new_image(path)`,
//! `new_canvas_image(...)` and `new_screen_image(...)`.

use ggez::graphics::{Image, ScreenImage};
use mlua::{Error as LuaError, LuaString, Result as LuaResult, UserData, UserDataMethods};

use super::GraphicsApi;
use crate::api::context::ContextHandle;
use crate::error::GameResultExt;
use crate::values::LColor;

/// MSAA sample counts every wgpu backend supports (WebGPU only allows these two).
const SUPPORTED_SAMPLE_COUNTS: [u32; 2] = [1, 4];

/// A ggez `Image`. Cloning is cheap: clones share the same GPU texture.
#[derive(Clone)]
pub struct LImage(pub Image);

impl UserData for LImage {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        methods.add_method("width", |_lua, this, ()| Ok(this.0.width()));
        methods.add_method("height", |_lua, this, ()| Ok(this.0.height()));
        methods.add_method(
            "uv_rect",
            |_lua, this, (x, y, width, height): (u32, u32, u32, u32)| {
                let rect = this.0.uv_rect(x, y, width, height);
                Ok((rect.x, rect.y, rect.w, rect.h))
            },
        );
    }
}

/// A ggez `ScreenImage`: an image sized as a fraction of the window, recreated automatically
/// when the window is resized.
pub struct LScreenImage(pub ScreenImage);

impl UserData for LScreenImage {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // The current underlying image (recreated first if the window size changed).
        methods.add_method_mut("image", |_lua, this, ctx_handle: ContextHandle| {
            ctx_handle.with(|ctx| LImage(this.0.image(ctx)))
        });
    }
}

/// Checks an MSAA sample count before it reaches wgpu.
///
/// wgpu reports invalid texture parameters as a validation error that ggez only returns later
/// (from the next canvas `finish` or the end of the frame), far from the call that caused it,
/// so bad values from a script become a Lua error here, at the call.
///
/// # Errors
///
/// Returns a Lua runtime error unless `samples` is 1 or 4.
pub(crate) fn check_sample_count(samples: u32) -> LuaResult<u32> {
    if SUPPORTED_SAMPLE_COUNTS.contains(&samples) {
        Ok(samples)
    } else {
        Err(LuaError::runtime(format!(
            "samples must be 1 or 4 (got {samples})"
        )))
    }
}

/// Checks an image size before it reaches wgpu, which panics on a zero-sized texture.
///
/// # Errors
///
/// Returns a Lua runtime error unless both sides are at least 1.
fn check_image_size(width: u32, height: u32) -> LuaResult<()> {
    if width == 0 || height == 0 {
        return Err(LuaError::runtime(format!(
            "image size must be at least 1x1 (got {width}x{height})"
        )));
    }
    Ok(())
}

/// Adds the image constructors to `ctx.graphics`.
pub(super) fn add_graphics_methods(methods: &mut impl UserDataMethods<GraphicsApi>) {
    // `new_image(path)`: paths are inside the resource filesystem, e.g. `"/player.png"`.
    methods.add_method("new_image", |_lua, graphics, path: String| {
        graphics
            .0
            .with(|ctx| Image::from_path(ctx, path))?
            .lua()
            .map(LImage)
    });

    // `new_image_from_color(width, height, color?)`: a solid image, white by default.
    methods.add_method(
        "new_image_from_color",
        |_lua, graphics, (width, height, color): (u32, u32, Option<LColor>)| {
            check_image_size(width, height)?;
            let color = color.map(|color| color.0);
            graphics
                .0
                .with(|ctx| LImage(Image::from_color(ctx, width, height, color)))
        },
    );

    // `new_image_from_bytes(bytes)`: an encoded image (PNG, JPEG, ...) held in a string,
    // e.g. from `ctx.fs:read`.
    methods.add_method(
        "new_image_from_bytes",
        |_lua, graphics, encoded_bytes: LuaString| {
            graphics
                .0
                .with(|ctx| Image::from_bytes(ctx, &encoded_bytes.as_bytes()))?
                .lua()
                .map(LImage)
        },
    );

    // `new_canvas_image(width, height, samples?)`: a fixed-size render target in the window's
    // surface format. Draw into it with `new_image_canvas`, then draw it like any image.
    methods.add_method(
        "new_canvas_image",
        |_lua, graphics, (width, height, samples): (u32, u32, Option<u32>)| {
            check_image_size(width, height)?;
            let samples = check_sample_count(samples.unwrap_or(1))?;
            graphics
                .0
                .with(|ctx| LImage(Image::new_canvas_image(ctx, width, height, samples)))
        },
    );

    // `new_screen_image(width_fraction?, height_fraction?, samples?)`: fractions of the window
    // size, both defaulting to 1.0 (the full window).
    methods.add_method(
        "new_screen_image",
        |_lua,
         graphics,
         (width_fraction, height_fraction, samples): (Option<f32>, Option<f32>, Option<u32>)| {
            let width_fraction = width_fraction.unwrap_or(1.0);
            let height_fraction = height_fraction.unwrap_or(1.0);
            // `!(x > 0.0)` also rejects NaN, which `x <= 0.0` would let through.
            if !(width_fraction > 0.0 && height_fraction > 0.0) {
                return Err(LuaError::runtime(format!(
                    "screen image fractions must be above 0 (got {width_fraction}, {height_fraction})"
                )));
            }
            let samples = check_sample_count(samples.unwrap_or(1))?;
            graphics.0.with(|ctx| {
                LScreenImage(ScreenImage::new(ctx, width_fraction, height_fraction, samples))
            })
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_and_four_samples_are_accepted() {
        assert_eq!(check_sample_count(1).unwrap(), 1);
        assert_eq!(check_sample_count(4).unwrap(), 4);
        for unsupported_samples in [0, 2, 3, 8, 16] {
            assert!(check_sample_count(unsupported_samples).is_err());
        }
    }
}
