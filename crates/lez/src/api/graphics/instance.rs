//! `LInstanceArray` and its constructor `ctx.graphics:new_instance_array(...)`; with the `3d`
//! feature also `LInstanceArray3d` (`new_instance_array3d(...)`).
//!
//! An instance array draws one image or mesh many times in a single draw call, each instance
//! with its own draw param. Lua indexes are 1-based; ggez's are 0-based.

use ggez::graphics::InstanceArray;
use mlua::{Error as LuaError, Result as LuaResult, UserData, UserDataMethods, UserDataRef};

use super::{GraphicsApi, LImage, LMesh};
use crate::values::{LBool, LDrawParam, LRect};
#[cfg(feature = "3d")]
use {super::LMesh3d, crate::values::LDrawParam3d, ggez::graphics::InstanceArray3d};

/// A ggez `InstanceArray` (2D).
pub struct LInstanceArray(pub InstanceArray);

/// The 0-based ggez index for the 1-based Lua `index` into `count` instances, or an error.
fn instance_index(index: i64, count: usize) -> LuaResult<u32> {
    if index < 1 || index as u64 > count as u64 {
        return Err(LuaError::runtime(format!(
            "instance index {index} is out of range (the array has {count} instances)"
        )));
    }
    // In range, so it fits: `count` comes from a `Vec` the GPU side indexes with `u32`.
    Ok((index - 1) as u32)
}

impl UserData for LInstanceArray {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        methods.add_method_mut("push", |_lua, this, param: LDrawParam| {
            this.0.push(param.0);
            Ok(())
        });
        // Replaces every instance with `params`, a list of draw params.
        methods.add_method_mut("set", |_lua, this, params: Vec<LDrawParam>| {
            this.0.set(params.into_iter().map(|param| param.0));
            Ok(())
        });
        methods.add_method_mut("update", |_lua, this, (index, param): (i64, LDrawParam)| {
            let index = instance_index(index, this.0.instances().len())?;
            this.0.update(index, param.0);
            Ok(())
        });
        methods.add_method_mut("clear", |_lua, this, ()| {
            this.0.clear();
            Ok(())
        });
        methods.add_method("count", |_lua, this, ()| Ok(this.0.instances().len()));
        // How many instances fit before the GPU buffers grow (they grow by themselves).
        methods.add_method("capacity", |_lua, this, ()| Ok(this.0.capacity()));
        // The area covered by the instances when each draws `mesh`, without the param given
        // to the draw call; nil if there are no instances.
        methods.add_method("bounding_box", |_lua, this, mesh: UserDataRef<LMesh>| {
            Ok(this.0.bounding_box(&mesh.0).map(LRect))
        });
    }
}

/// A ggez `InstanceArray3d`: one mesh drawn many times.
#[cfg(feature = "3d")]
pub struct LInstanceArray3d(pub InstanceArray3d);

#[cfg(feature = "3d")]
impl UserData for LInstanceArray3d {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        methods.add_method_mut("push", |_lua, this, param: LDrawParam3d| {
            this.0.push(param.0);
            Ok(())
        });
        methods.add_method_mut("set", |_lua, this, params: Vec<LDrawParam3d>| {
            this.0.set(params.into_iter().map(|param| param.0));
            Ok(())
        });
        methods.add_method_mut(
            "update",
            |_lua, this, (index, param): (i64, LDrawParam3d)| {
                let index = instance_index(index, this.0.instances().len())?;
                this.0.update(index, param.0);
                Ok(())
            },
        );
        methods.add_method_mut("clear", |_lua, this, ()| {
            this.0.clear();
            Ok(())
        });
        methods.add_method("count", |_lua, this, ()| Ok(this.0.instances().len()));
        methods.add_method("capacity", |_lua, this, ()| Ok(this.0.capacity()));
    }
}

/// Adds the instance array constructors to `ctx.graphics`. `ordered` arrays draw their
/// instances by `z` (lowest first) instead of in the order they were added.
pub(super) fn add_graphics_methods(methods: &mut impl UserDataMethods<GraphicsApi>) {
    // `new_instance_array(image?, ordered?)`: each instance draws `image` (a white 1x1 pixel if
    // nil, for solid rectangles scaled with the param), or a mesh with
    // `canvas:draw_instanced_mesh`.
    methods.add_method(
        "new_instance_array",
        |_lua, graphics, (image, ordered): (Option<UserDataRef<LImage>>, Option<LBool>)| {
            // `Image` clones are cheap handles to the same GPU texture.
            let image = image.map(|image| image.0.clone());
            graphics.0.with(|ctx| {
                LInstanceArray(if ordered.is_some_and(|ordered| ordered.0) {
                    InstanceArray::new_ordered(ctx, image)
                } else {
                    InstanceArray::new(ctx, image)
                })
            })
        },
    );

    // `new_instance_array3d(mesh, image?, ordered?)`: each instance draws `mesh`, textured with
    // `image`, or the mesh's own texture if nil.
    #[cfg(feature = "3d")]
    methods.add_method(
        "new_instance_array3d",
        |_lua,
         graphics,
         (mesh, image, ordered): (
            UserDataRef<LMesh3d>,
            Option<UserDataRef<LImage>>,
            Option<LBool>,
        )| {
            // ggez uses only the array's image, so the mesh's texture is passed on here.
            let image = image
                .map(|image| image.0.clone())
                .or_else(|| mesh.0.texture.clone());
            // Mesh3d clones share the GPU buffers.
            let mesh = mesh.0.clone();
            graphics.0.with(|ctx| {
                LInstanceArray3d(if ordered.is_some_and(|ordered| ordered.0) {
                    InstanceArray3d::new_ordered(ctx, image, mesh)
                } else {
                    InstanceArray3d::new(ctx, image, mesh)
                })
            })
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lua_indexes_are_one_based_and_checked() {
        assert_eq!(instance_index(1, 3).unwrap(), 0);
        assert_eq!(instance_index(3, 3).unwrap(), 2);
        for bad_index in [0, 4, -1] {
            let error = instance_index(bad_index, 3).unwrap_err();
            assert!(error.to_string().contains("out of range"), "{error}");
        }
    }
}
