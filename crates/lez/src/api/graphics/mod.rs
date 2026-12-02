//! 2D graphics: canvas, images, meshes and text.

mod canvas;
mod drawable;
mod image;
mod mesh;
mod text;

pub use canvas::LCanvas;
pub use image::LImage;
pub use mesh::LMesh;
pub use text::LText;

use ggez::Context;
use mlua::UserDataMethods;

/// Adds the graphics constructors (`ctx:new_image`, `ctx:new_canvas`, ...) to `ctx`.
pub(crate) fn add_context_methods(methods: &mut impl UserDataMethods<Context>) {
    image::add_context_methods(methods);
    canvas::add_context_methods(methods);
}
