//! 2D graphics: the `ctx.graphics` constructors, canvases, images, meshes and text.

mod canvas;
mod drawable;
mod image;
mod mesh;
mod text;

pub use canvas::LCanvas;
pub(crate) use image::check_sample_count;
pub use image::{LImage, LScreenImage};
pub use mesh::LMesh;
pub use text::LText;

use ggez::Context;
use mlua::{UserData, UserDataFields, UserDataMethods};

use super::context::{ContextHandle, add_namespace};

/// The `ctx.graphics` namespace. Each graphics module adds its own constructors
/// (`add_graphics_methods`), so a constructor lives next to the type it creates.
pub(crate) struct GraphicsApi(ContextHandle);

impl UserData for GraphicsApi {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        image::add_graphics_methods(methods);
        canvas::add_graphics_methods(methods);
        mesh::add_graphics_methods(methods);
        text::add_graphics_methods(methods);
    }
}

/// Adds the `ctx.graphics` field.
pub(crate) fn add_context_fields(fields: &mut impl UserDataFields<Context>) {
    add_namespace(fields, "graphics", GraphicsApi);
}
