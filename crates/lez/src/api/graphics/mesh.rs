//! `LMesh` and its constructors on `ctx.graphics`: `new_circle`, `new_ellipse`, `new_rectangle`,
//! `new_rounded_rectangle`, `new_line`, `new_polyline` and `new_polygon`.

use ggez::glam::Vec2;
use ggez::graphics::Mesh;
use mlua::{UserData, UserDataMethods};

use super::GraphicsApi;
use crate::error::GameResultExt;
use crate::values::{LColor, LDrawMode, LRect, LVec2};

/// Default for the optional `tolerance` of `new_circle` and `new_ellipse`: the maximum
/// distance between the true curve and its triangle approximation. Smaller is smoother but
/// uses more triangles.
const DEFAULT_CURVE_TOLERANCE: f32 = 0.1;

/// A ggez `Mesh`. Cloning is cheap: clones share the same GPU buffers.
#[derive(Clone)]
pub struct LMesh(pub Mesh);

impl UserData for LMesh {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // The smallest Rect containing every vertex, in the mesh's own coordinates.
        methods.add_method("bounding_box", |_lua, this, ()| {
            Ok(LRect(this.0.bounding_box()))
        });
    }
}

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
            let tolerance = tolerance.unwrap_or(DEFAULT_CURVE_TOLERANCE);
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
    // `tolerance` comes last here too, so scripts can leave it out.
    methods.add_method(
        "new_ellipse",
        |_lua,
         graphics,
         (mode, x, y, radius_x, radius_y, color, tolerance): (
            LDrawMode,
            f32,
            f32,
            f32,
            f32,
            LColor,
            Option<f32>,
        )| {
            let tolerance = tolerance.unwrap_or(DEFAULT_CURVE_TOLERANCE);
            graphics
                .0
                .with(|ctx| {
                    Mesh::new_ellipse(
                        ctx,
                        mode.0,
                        Vec2::new(x, y),
                        radius_x,
                        radius_y,
                        tolerance,
                        color.0,
                    )
                })?
                .lua()
                .map(LMesh)
        },
    );
    methods.add_method(
        "new_rounded_rectangle",
        |_lua, graphics, (mode, bounds, corner_radius, color): (LDrawMode, LRect, f32, LColor)| {
            graphics
                .0
                .with(|ctx| {
                    Mesh::new_rounded_rectangle(ctx, mode.0, bounds.0, corner_radius, color.0)
                })?
                .lua()
                .map(LMesh)
        },
    );
    // `new_line(points, width, color)`: an open line through `points` (at least two).
    methods.add_method(
        "new_line",
        |_lua, graphics, (points, line_width, color): (Vec<LVec2>, f32, LColor)| {
            let points = points_to_vec2(points);
            graphics
                .0
                .with(|ctx| Mesh::new_line(ctx, &points, line_width, color.0))?
                .lua()
                .map(LMesh)
        },
    );
    // `new_polyline(mode, points, color)`: like `new_line`, but drawn with a `DrawMode`.
    methods.add_method(
        "new_polyline",
        |_lua, graphics, (mode, points, color): (LDrawMode, Vec<LVec2>, LColor)| {
            let points = points_to_vec2(points);
            graphics
                .0
                .with(|ctx| Mesh::new_polyline(ctx, mode.0, &points, color.0))?
                .lua()
                .map(LMesh)
        },
    );
    // `new_polygon(mode, points, color)`: a closed shape through `points`.
    methods.add_method(
        "new_polygon",
        |_lua, graphics, (mode, points, color): (LDrawMode, Vec<LVec2>, LColor)| {
            let points = points_to_vec2(points);
            graphics
                .0
                .with(|ctx| Mesh::new_polygon(ctx, mode.0, &points, color.0))?
                .lua()
                .map(LMesh)
        },
    );
}

/// Unwraps a Lua array of `Vec2` tables (`{ { x = 0, y = 0 }, ... }`) for ggez's point slices.
fn points_to_vec2(points: Vec<LVec2>) -> Vec<Vec2> {
    points.into_iter().map(|point| point.0).collect()
}
