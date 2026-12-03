//! `ggez.Camera3d` values to ggez's `Camera3d`.

use ggez::graphics::{Camera3d, Camera3dTransform, Projection};
use mlua::{Error as LuaError, FromLua, Lua, Result as LuaResult, Value};

use super::LVec3;
use super::value_types::{ValueType, checked_value_table, read_value_field};

/// A camera from a `ggez.Camera3d` value. It has no aspect ratio: `to_camera` gets it from the
/// canvas the camera is used with.
pub struct LCamera3d {
    transform: Camera3dTransform,
    field_of_view: f32,
    near_plane: f32,
    far_plane: f32,
}

impl LCamera3d {
    /// The ggez camera for a target `width` by `height` pixels.
    pub fn to_camera(&self, width: u32, height: u32) -> Camera3d {
        Camera3d {
            transform: self.transform,
            projection: Projection::new(
                width.max(1),
                height.max(1),
                self.field_of_view,
                self.near_plane,
                self.far_plane,
            ),
        }
    }
}

impl FromLua for LCamera3d {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let table = checked_value_table(value, lua, ValueType::Camera3d)?;
        // `raw_get` skips the metatable: fields live in the table itself.
        let position = LVec3::from_lua(table.raw_get("position")?, lua)
            .map_err(|error| LuaError::runtime(format!("Camera3d field 'position': {error}")))?;
        let read_field = |field_name| read_value_field(&table, field_name, ValueType::Camera3d);
        let camera = LCamera3d {
            transform: Camera3dTransform::new(position.0, read_field("yaw")?, read_field("pitch")?),
            field_of_view: read_field("fovy")?,
            near_plane: read_field("znear")?,
            far_plane: read_field("zfar")?,
        };
        // Anything else gives a projection matrix with infinities or NaNs, so nothing is drawn.
        if !(camera.field_of_view > 0.0 && camera.field_of_view < std::f32::consts::PI) {
            return Err(LuaError::runtime(format!(
                "Camera3d fovy must be between 0 and pi radians, got {}",
                camera.field_of_view
            )));
        }
        if !(camera.near_plane > 0.0 && camera.far_plane > camera.near_plane) {
            return Err(LuaError::runtime(format!(
                "Camera3d needs 0 < znear < zfar, got znear {} and zfar {}",
                camera.near_plane, camera.far_plane
            )));
        }
        Ok(camera)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::value_types::lua_with_value_types;

    #[test]
    fn camera_fields_reach_ggez() {
        let lua = lua_with_value_types();
        let camera = lua
            .load("local camera = ggez.Camera3d.new(ggez.Vec3.new(1, 2, 3), 0.5, -0.25) camera.zfar = 50 return camera")
            .eval::<LCamera3d>()
            .unwrap()
            .to_camera(200, 100);
        assert_eq!(
            camera.transform.position,
            ggez::mint::Point3::from([1.0, 2.0, 3.0])
        );
        assert_eq!((camera.transform.yaw, camera.transform.pitch), (0.5, -0.25));
        assert_eq!(camera.projection.aspect, 2.0);
        assert_eq!(camera.projection.zfar, 50.0);
        assert!((camera.projection.fovy - 70.0_f32.to_radians()).abs() < 1e-6);
    }

    #[test]
    fn camera_matrices_match_ggez() {
        let lua = lua_with_value_types();
        let script = "local camera = ggez.Camera3d.new(ggez.Vec3.new(1, 2, 3), 0.5, -0.25) \
                      camera.fovy = 1.1 return camera";
        let ggez_matrix = ggez::glam::Mat4::from(
            lua.load(script)
                .eval::<LCamera3d>()
                .unwrap()
                .to_camera(200, 100)
                .to_matrix(),
        );
        let lua_matrix = lua
            .load(format!(
                "local camera = (function() {script} end)() \
                 return camera:projection_matrix(2) * camera:view_matrix()"
            ))
            .eval::<crate::values::LMat4>()
            .unwrap()
            .0;
        assert!(
            lua_matrix.abs_diff_eq(ggez_matrix, 1e-5),
            "{lua_matrix} vs {ggez_matrix}"
        );
    }

    #[test]
    fn look_at_and_forward_agree() {
        let lua = lua_with_value_types();
        let (forward_x, forward_y, forward_z): (f32, f32, f32) = lua
            .load(
                "local camera = ggez.Camera3d.new(ggez.Vec3.new(1, 1, 1)) \
                 camera:look_at(ggez.Vec3.new(1, 4, 5)) \
                 local forward = camera:forward() \
                 return forward.x, forward.y, forward.z",
            )
            .eval()
            .unwrap();
        let expected = ggez::glam::Vec3::new(0.0, 3.0, 4.0) / 5.0;
        assert!(ggez::glam::Vec3::new(forward_x, forward_y, forward_z).abs_diff_eq(expected, 1e-5));
    }

    #[test]
    fn camera_from_plain_table_and_bad_projections() {
        let lua = lua_with_value_types();
        assert!(
            lua.load("return ggez.Camera3d.from({ position = { x = 0, y = 0, z = 0 }, yaw = 0, pitch = 0 })")
                .eval::<LCamera3d>()
                .is_ok()
        );
        let error = lua
            .load("local camera = ggez.Camera3d.new() camera.znear = 0 return camera")
            .eval::<LCamera3d>()
            .err()
            .unwrap();
        assert!(error.to_string().contains("0 < znear < zfar"), "{error}");
        let error = lua
            .load("local camera = ggez.Camera3d.new() camera.position = { x = 0, y = 0, z = 0 } return camera")
            .eval::<LCamera3d>()
            .err()
            .unwrap();
        assert!(
            error.to_string().contains("Camera3d field 'position'"),
            "{error}"
        );
    }
}
