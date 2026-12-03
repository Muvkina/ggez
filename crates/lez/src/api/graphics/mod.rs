//! Graphics: the `ctx.graphics` constructors, canvases, images, meshes and text, and with the
//! `3d` feature 3D canvases, meshes and models.

mod canvas;
mod drawable;
mod image;
mod instance;
mod mesh;
mod shader;
mod text;

pub use canvas::LCanvas;
#[cfg(feature = "3d")]
pub use canvas::LCanvas3d;
pub(crate) use image::check_sample_count;
pub use image::{LImage, LScreenImage};
pub use instance::LInstanceArray;
#[cfg(feature = "3d")]
pub use instance::LInstanceArray3d;
pub use mesh::LMesh;
#[cfg(feature = "3d")]
pub use mesh::{LMesh3d, LModel};
pub use shader::{LShader, LShaderParams};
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
        instance::add_graphics_methods(methods);
        shader::add_graphics_methods(methods);
        #[cfg(feature = "3d")]
        {
            canvas::add_graphics_methods_3d(methods);
            mesh::add_graphics_methods_3d(methods);
        }
    }
}

/// Adds the `ctx.graphics` field.
pub(crate) fn add_context_fields(fields: &mut impl UserDataFields<Context>) {
    add_namespace(fields, "graphics", GraphicsApi);
}
