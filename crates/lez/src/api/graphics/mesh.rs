//! `LMesh` and its constructors: `ctx.graphics:new_circle(...)`, `ctx.graphics:new_rectangle(...)`.

use ggez::glam::Vec2;
use ggez::graphics::Mesh;
use mlua::{UserData, UserDataMethods};

use super::GraphicsApi;
use crate::error::GameResultExt;
use crate::values::{LColor, LDrawMode, LRect};

/// Default for `new_circle`'s optional `tolerance`: the maximum distance between the true
/// circle and its triangle approximation. Smaller is smoother but uses more triangles.
const DEFAULT_CIRCLE_TOLERANCE: f32 = 0.1;

/// A ggez `Mesh`. Cloning is cheap: clones share the same GPU buffers.
#[derive(Clone)]
pub struct LMesh(pub Mesh);

/// No methods yet; meshes are created by the constructors below and passed to `canvas:draw`.
impl UserData for LMesh {}

/// Adds the mesh constructors to `ctx.graphics`.
pub(super) fn add_graphics_methods(methods: &mut impl UserDataMethods<GraphicsApi>) {
    // `tolerance` comes last (unlike ggez's argument order) so scripts can leave it out.
    methods.add_method(
        "new_circle",
        |_lua,
         graphics,
         (mode, x, y, radius, color, tolerance): (
            LDrawMode,
            f32,
            f32,
            f32,
            LColor,
            Option<f32>,
        )| {
            let tolerance = tolerance.unwrap_or(DEFAULT_CIRCLE_TOLERANCE);
            graphics
                .0
                .with(|ctx| {
                    Mesh::new_circle(ctx, mode.0, Vec2::new(x, y), radius, tolerance, color.0)
                })?
                .lua()
                .map(LMesh)
        },
    );
    methods.add_method(
        "new_rectangle",
        |_lua, graphics, (mode, bounds, color): (LDrawMode, LRect, LColor)| {
            graphics
                .0
                .with(|ctx| Mesh::new_rectangle(ctx, mode.0, bounds.0, color.0))?
                .lua()
                .map(LMesh)
        },
    );
}
