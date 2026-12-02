//! `LImage` and `ctx:new_image(path)`.

use ggez::Context;
use ggez::graphics::Image;
use mlua::{UserData, UserDataMethods};

use crate::error::GameResultExt;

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

/// Adds `ctx:new_image(path)`. Paths are inside the resource filesystem, e.g. `"/player.png"`.
pub(super) fn add_context_methods(methods: &mut impl UserDataMethods<Context>) {
    methods.add_method("new_image", |_lua, ctx, path: String| {
        Image::from_path(ctx, path).map(LImage).lua()
    });
}
