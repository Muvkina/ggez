//! `LMesh` and its constructors on `ctx.graphics`: `new_circle`, `new_ellipse`, `new_rectangle`,
//! `new_rounded_rectangle`, `new_line`, `new_polyline` and `new_polygon`. With the `3d` feature
//! also `LMesh3d` (`new_cube`, `new_pyramid`, `new_plane`) and `LModel` (`load_model`).

use ggez::glam::Vec2;
use ggez::graphics::Mesh;
use mlua::{UserData, UserDataMethods};
#[cfg(feature = "3d")]
use {
    super::LImage,
    crate::values::{LBool, LVec3},
    ggez::graphics::{Aabb, Mesh3d, Mesh3dBuilder, Model},
    mlua::UserDataRef,
};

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

/// A ggez `Mesh3d`. Cloning is cheap: clones share the same GPU buffers.
#[cfg(feature = "3d")]
#[derive(Clone)]
pub struct LMesh3d(pub Mesh3d);

#[cfg(feature = "3d")]
impl UserData for LMesh3d {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // The box containing every vertex, in the mesh's own coordinates: its center and half
        // its size, or nil for a mesh without vertices.
        methods.add_method("bounding_box", |_lua, this, ()| {
            Ok(bounding_box_values(this.0.aabb))
        });
    }
}

/// A ggez `Model`: the meshes of a glTF or OBJ file, drawn together.
#[cfg(feature = "3d")]
pub struct LModel(pub Model);

#[cfg(feature = "3d")]
impl UserData for LModel {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // Like `LMesh3d`'s, around all of the model's meshes.
        methods.add_method("bounding_box", |_lua, this, ()| {
            Ok(bounding_box_values(this.0.aabb))
        });
    }
}

/// `center, half_extents` of a bounding box, or `nil, nil`.
#[cfg(feature = "3d")]
fn bounding_box_values(aabb: Option<Aabb>) -> (Option<LVec3>, Option<LVec3>) {
    match aabb {
        Some(aabb) => (
            Some(LVec3(aabb.center.into())),
            Some(LVec3(aabb.half_extents.into())),
        ),
        None => (None, None),
    }
}

/// Adds the 3D mesh and model constructors to `ctx.graphics`. Each mesh takes an optional
/// `image` (its texture; white if nil) after its size. `invert` flips which side the faces point
/// to: a plane facing down instead of up, a pyramid seen from inside. Back faces aren't drawn,
/// so a mesh is only visible from the side its faces point to.
#[cfg(feature = "3d")]
pub(super) fn add_graphics_methods_3d(methods: &mut impl UserDataMethods<GraphicsApi>) {
    /// Builds `builder` with `image` as its texture, if there is one.
    fn build_mesh(
        graphics: &GraphicsApi,
        builder: &mut Mesh3dBuilder,
        image: Option<UserDataRef<LImage>>,
    ) -> mlua::Result<LMesh3d> {
        if let Some(image) = image {
            // `Image` clones are cheap handles to the same GPU texture.
            builder.texture(image.0.clone());
        }
        graphics.0.with_mut(|ctx| LMesh3d(builder.build(ctx)))
    }

    // `new_cube(size, image?)`: a box `size.x` wide, `size.y` high and `size.z` deep, centered
    // on the origin.
    methods.add_method(
        "new_cube",
        |_lua, graphics, (size, image): (LVec3, Option<UserDataRef<LImage>>)| {
            build_mesh(graphics, Mesh3dBuilder::new().cube(size.0), image)
        },
    );
    // `new_pyramid(base_size, height, image?, invert?)`: a `base_size.x` by `base_size.y` base
    // on the XZ plane, centered on the origin, with its tip `height` above.
    methods.add_method(
        "new_pyramid",
        |_lua,
         graphics,
         (base_size, height, image, invert): (
            LVec2,
            f32,
            Option<UserDataRef<LImage>>,
            Option<LBool>,
        )| {
            let mut builder = Mesh3dBuilder::new();
            builder.pyramid(base_size.0, height, invert.is_some_and(|invert| invert.0));
            build_mesh(graphics, &mut builder, image)
        },
    );
    // `new_plane(size, image?, invert?)`: a `size.x` by `size.y` rectangle on the XZ plane,
    // centered on the origin and facing up (+Y).
    methods.add_method(
        "new_plane",
        |_lua,
         graphics,
         (size, image, invert): (LVec2, Option<UserDataRef<LImage>>, Option<LBool>)| {
            let mut builder = Mesh3dBuilder::new();
            builder.plane(size.0, invert.is_some_and(|invert| invert.0));
            build_mesh(graphics, &mut builder, image)
        },
    );

    // `load_model(path, image?)`: a glTF (.gltf, .glb) or OBJ (.obj) file from the project.
    // `image` textures an OBJ model (OBJ materials aren't read); glTF files bring their own
    // textures, so it's ignored for them.
    methods.add_method(
        "load_model",
        |_lua, graphics, (path, image): (String, Option<UserDataRef<LImage>>)| {
            load_model(graphics, &path, image.map(|image| image.0.clone()))
        },
    );
}

#[cfg(all(feature = "3d", any(feature = "gltf", feature = "obj")))]
fn load_model(
    graphics: &GraphicsApi,
    path: &str,
    image: Option<ggez::graphics::Image>,
) -> mlua::Result<LModel> {
    graphics
        .0
        .with_mut(|ctx| Model::from_path(ctx, path, image))?
        .lua()
        .map(LModel)
}

#[cfg(all(feature = "3d", not(any(feature = "gltf", feature = "obj"))))]
fn load_model(
    _graphics: &GraphicsApi,
    path: &str,
    _image: Option<ggez::graphics::Image>,
) -> mlua::Result<LModel> {
    Err(mlua::Error::runtime(format!(
        "can't load '{path}': lez was built without model loading (the `gltf` and `obj` features)"
    )))
}

/// Unwraps a Lua array of `Vec2` tables (`{ { x = 0, y = 0 }, ... }`) for ggez's point slices.
fn points_to_vec2(points: Vec<LVec2>) -> Vec<Vec2> {
    points.into_iter().map(|point| point.0).collect()
}
