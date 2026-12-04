//! Vectors, rotations, matrices and rectangles: the `ggez.Vec2`, `ggez.Vec3`, `ggez.Quat`,
//! `ggez.Mat4` and `ggez.Rect` values from `value_types.rs`. Arguments must be values of the
//! right type, not plain tables.

use ggez::glam::{Mat4, Quat, Vec2, Vec3};
use ggez::graphics::Rect;
use mlua::{FromLua, IntoLua, Lua, Result as LuaResult, Value};

use super::value_types::{
    ValueType, checked_value_table, new_value_array, new_value_table, read_value_field,
    read_value_index,
};

/// A `Vec2` from a `ggez.Vec2` value. There's no `IntoLua`: bindings return two numbers
/// (`local x, y = ...`) instead of a table.
pub struct LVec2(pub Vec2);

impl FromLua for LVec2 {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let table = checked_value_table(value, lua, ValueType::Vec2)?;
        Ok(LVec2(Vec2::new(
            read_value_field(&table, "x", ValueType::Vec2)?,
            read_value_field(&table, "y", ValueType::Vec2)?,
        )))
    }
}

/// A `Vec3` as a `ggez.Vec3` value. Used for spatial audio and 3D.
pub struct LVec3(pub Vec3);

impl FromLua for LVec3 {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let table = checked_value_table(value, lua, ValueType::Vec3)?;
        Ok(LVec3(Vec3::new(
            read_value_field(&table, "x", ValueType::Vec3)?,
            read_value_field(&table, "y", ValueType::Vec3)?,
            read_value_field(&table, "z", ValueType::Vec3)?,
        )))
    }
}

impl IntoLua for LVec3 {
    fn into_lua(self, lua: &Lua) -> LuaResult<Value> {
        let vector = self.0;
        let fields = [("x", vector.x), ("y", vector.y), ("z", vector.z)];
        new_value_table(lua, ValueType::Vec3, &fields).map(Value::Table)
    }
}

/// A rotation from a `ggez.Quat` value, normalized: glam expects unit quaternions, and scripts
/// building one with `Quat.new` or combining many can be slightly off. Returned to scripts as
/// is (device motion's attitude).
pub struct LQuat(pub Quat);

impl FromLua for LQuat {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let table = checked_value_table(value, lua, ValueType::Quat)?;
        let rotation = Quat::from_xyzw(
            read_value_field(&table, "x", ValueType::Quat)?,
            read_value_field(&table, "y", ValueType::Quat)?,
            read_value_field(&table, "z", ValueType::Quat)?,
            read_value_field(&table, "w", ValueType::Quat)?,
        );
        // `normalize` of a zero (or non-finite) quaternion would give NaNs.
        if !rotation.is_finite() || rotation.length_squared() == 0.0 {
            return Err(mlua::Error::runtime(format!(
                "a Quat must be finite and non-zero, got {rotation}"
            )));
        }
        Ok(LQuat(rotation.normalize()))
    }
}

impl IntoLua for LQuat {
    fn into_lua(self, lua: &Lua) -> LuaResult<Value> {
        let rotation = self.0;
        let fields = [
            ("x", rotation.x),
            ("y", rotation.y),
            ("z", rotation.z),
            ("w", rotation.w),
        ];
        new_value_table(lua, ValueType::Quat, &fields).map(Value::Table)
    }
}

/// A 4x4 matrix as a `ggez.Mat4` value: 16 numbers, column-major like glam.
pub struct LMat4(pub Mat4);

impl FromLua for LMat4 {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let table = checked_value_table(value, lua, ValueType::Mat4)?;
        let mut values = [0.0; 16];
        for (position, slot) in values.iter_mut().enumerate() {
            *slot = read_value_index(&table, position + 1, ValueType::Mat4)?;
        }
        Ok(LMat4(Mat4::from_cols_array(&values)))
    }
}

impl IntoLua for LMat4 {
    fn into_lua(self, lua: &Lua) -> LuaResult<Value> {
        new_value_array(lua, ValueType::Mat4, &self.0.to_cols_array()).map(Value::Table)
    }
}

/// A `Rect` as a `ggez.Rect` value `{ x, y, w, h }`.
pub struct LRect(pub Rect);

impl FromLua for LRect {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let table = checked_value_table(value, lua, ValueType::Rect)?;
        Ok(LRect(Rect::new(
            read_value_field(&table, "x", ValueType::Rect)?,
            read_value_field(&table, "y", ValueType::Rect)?,
            read_value_field(&table, "w", ValueType::Rect)?,
            read_value_field(&table, "h", ValueType::Rect)?,
        )))
    }
}

impl IntoLua for LRect {
    fn into_lua(self, lua: &Lua) -> LuaResult<Value> {
        let rect = self.0;
        let fields = [("x", rect.x), ("y", rect.y), ("w", rect.w), ("h", rect.h)];
        new_value_table(lua, ValueType::Rect, &fields).map(Value::Table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::value_types::lua_with_value_types;

    #[test]
    fn vec2_and_vec3_from_values() {
        let lua = lua_with_value_types();
        let vector = lua
            .load("return ggez.Vec2.new(3, 4)")
            .eval::<LVec2>()
            .unwrap()
            .0;
        assert_eq!(vector, Vec2::new(3.0, 4.0));
        let vector = lua
            .load("return ggez.Vec3.new(1, 2, 3)")
            .eval::<LVec3>()
            .unwrap()
            .0;
        assert_eq!(vector, Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn quat_math_matches_glam() {
        let lua = lua_with_value_types();
        let from_euler = lua
            .load("return ggez.Quat.from_euler(0.3, -0.7, 1.1)")
            .eval::<LQuat>()
            .unwrap()
            .0;
        let expected = Quat::from_euler(ggez::glam::EulerRot::YXZ, 0.3, -0.7, 1.1);
        assert!(from_euler.abs_diff_eq(expected, 1e-5), "{from_euler}");

        let axis_angle = lua
            .load("return ggez.Quat.from_axis_angle(ggez.Vec3.new(0, 2, 0), 1.2)")
            .eval::<LQuat>()
            .unwrap()
            .0;
        assert!(axis_angle.abs_diff_eq(Quat::from_rotation_y(1.2), 1e-5));

        let (rotated_x, rotated_y, rotated_z): (f32, f32, f32) = lua
            .load(
                "local rotated = ggez.Quat.from_euler(0.3, -0.7, 1.1):rotate(ggez.Vec3.new(1, 2, 3)) \
                 return rotated.x, rotated.y, rotated.z",
            )
            .eval()
            .unwrap();
        let expected = expected * Vec3::new(1.0, 2.0, 3.0);
        assert!(Vec3::new(rotated_x, rotated_y, rotated_z).abs_diff_eq(expected, 1e-4));

        let halfway = lua
            .load(
                "return ggez.Quat.identity():slerp(ggez.Quat.from_axis_angle(ggez.Vec3.new(1, 0, 0), 2), 0.5)",
            )
            .eval::<LQuat>()
            .unwrap()
            .0;
        assert!(halfway.abs_diff_eq(Quat::from_rotation_x(1.0), 1e-5));

        let undone = lua
            .load("local rotation = ggez.Quat.from_euler(1, 2, 3) return rotation * rotation:inverse()")
            .eval::<LQuat>()
            .unwrap()
            .0;
        assert!(undone.abs_diff_eq(Quat::IDENTITY, 1e-5));
    }

    /// Evaluates `script` (which returns a `ggez.Mat4`) and compares it with `expected`.
    fn assert_mat4(lua: &Lua, script: &str, expected: Mat4) {
        let matrix = lua.load(script).eval::<LMat4>().unwrap().0;
        assert!(
            matrix.abs_diff_eq(expected, 1e-4),
            "{script}\n got {matrix}\n expected {expected}"
        );
    }

    #[test]
    fn mat4_math_matches_glam() {
        let lua = lua_with_value_types();
        let rotation = Quat::from_euler(ggez::glam::EulerRot::YXZ, 0.3, -0.7, 1.1);
        let rotation_script = "ggez.Quat.from_euler(0.3, -0.7, 1.1)";
        let translation = Vec3::new(1.0, -2.0, 3.5);
        let scale = Vec3::new(2.0, 0.5, 1.5);

        assert_mat4(&lua, "return ggez.Mat4.identity()", Mat4::IDENTITY);
        assert_mat4(
            &lua,
            &format!("return ggez.Mat4.from_quat({rotation_script})"),
            Mat4::from_quat(rotation),
        );
        let model = Mat4::from_scale_rotation_translation(scale, rotation, translation);
        let model_script = format!(
            "ggez.Mat4.from_scale_rotation_translation(ggez.Vec3.new(2, 0.5, 1.5), {rotation_script}, ggez.Vec3.new(1, -2, 3.5))"
        );
        assert_mat4(&lua, &format!("return {model_script}"), model);
        assert_mat4(
            &lua,
            "return ggez.Mat4.from_translation(ggez.Vec3.new(1, -2, 3.5)) * ggez.Mat4.from_scale(2)",
            Mat4::from_translation(translation) * Mat4::from_scale(Vec3::splat(2.0)),
        );
        assert_mat4(
            &lua,
            &format!("return ({model_script}):inverse()"),
            model.inverse(),
        );
        assert_mat4(
            &lua,
            "return ggez.Mat4.look_at(ggez.Vec3.new(1, 2, 3), ggez.Vec3.new(0, 0, 0), ggez.Vec3.new(0, 1, 0))",
            ggez::glam::camera::rh::view::look_at_mat4(
                Vec3::new(1.0, 2.0, 3.0),
                Vec3::ZERO,
                Vec3::Y,
            ),
        );
        assert_mat4(
            &lua,
            "return ggez.Mat4.perspective(1.2, 1.5, 0.1, 100)",
            ggez::glam::camera::rh::proj::directx::perspective(1.2, 1.5, 0.1, 100.0),
        );
        assert_mat4(
            &lua,
            "return ggez.Mat4.orthographic(-2, 3, -1, 4, 0.5, 20)",
            ggez::glam::camera::rh::proj::directx::orthographic(-2.0, 3.0, -1.0, 4.0, 0.5, 20.0),
        );
        assert_mat4(
            &lua,
            &format!("return ({model_script}):transpose()"),
            model.transpose(),
        );

        let (x, y, z): (f32, f32, f32) = lua
            .load(format!(
                "local point = ({model_script}):transform_point(ggez.Vec3.new(1, 2, 3)) return point.x, point.y, point.z"
            ))
            .eval()
            .unwrap();
        assert!(
            Vec3::new(x, y, z).abs_diff_eq(model.transform_point3(Vec3::new(1.0, 2.0, 3.0)), 1e-4)
        );
        let projection = ggez::glam::camera::rh::proj::directx::perspective(1.2, 1.5, 0.1, 100.0);
        let (x, y, z): (f32, f32, f32) = lua
            .load(
                "local point = ggez.Mat4.perspective(1.2, 1.5, 0.1, 100):project_point(ggez.Vec3.new(1, 2, -5)) return point.x, point.y, point.z",
            )
            .eval()
            .unwrap();
        assert!(
            Vec3::new(x, y, z)
                .abs_diff_eq(projection.project_point3(Vec3::new(1.0, 2.0, -5.0)), 1e-4)
        );
    }

    #[test]
    fn mat4_entries_and_errors() {
        let lua = lua_with_value_types();
        let (translation_x, entry): (f32, f32) = lua
            .load(
                "local matrix = ggez.Mat4.from_translation(ggez.Vec3.new(7, 8, 9)) \
                 matrix:set(2, 1, 5) return matrix[13], matrix:get(2, 1)",
            )
            .eval()
            .unwrap();
        assert_eq!((translation_x, entry), (7.0, 5.0));
        // Quats are normalized like the Rust path does; zero is an error.
        assert_mat4(
            &lua,
            "return ggez.Mat4.from_quat(ggez.Quat.new(0, 0, 0, 2))",
            Mat4::IDENTITY,
        );
        for (script, expected) in [
            (
                "return ggez.Mat4.from_quat(ggez.Quat.new(0, 0, 0, 0))",
                "non-zero Quat",
            ),
            (
                "return ggez.Mat4.identity():get(5, 1)",
                "rows and columns are 1 to 4",
            ),
            (
                "ggez.Mat4.identity():set(1, 0, 3)",
                "rows and columns are 1 to 4",
            ),
            (
                "return ggez.Mat4.identity() * ggez.Vec3.new(1, 2, 3)",
                "transform_point",
            ),
        ] {
            let error = lua.load(script).exec().unwrap_err();
            assert!(error.to_string().contains(expected), "{script}: {error}");
        }
        let singular: Value = lua
            .load("return ggez.Mat4.from_scale(0):inverse()")
            .eval()
            .unwrap();
        assert!(singular.is_nil());
        let error = lua
            .load("return ggez.Mat4.new(1, 2, 3)")
            .exec()
            .unwrap_err();
        assert!(error.to_string().contains("expects 16 numbers"), "{error}");
        // Round trip through Rust keeps the methods.
        let matrix_value = LMat4(Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0)))
            .into_lua(&lua)
            .unwrap();
        let entry: f32 = lua
            .load("local matrix = ... return matrix:get(3, 4)")
            .call(matrix_value)
            .unwrap();
        assert_eq!(entry, 3.0);
    }

    #[test]
    fn quats_are_normalized_and_zero_is_rejected() {
        let lua = lua_with_value_types();
        let rotation = lua
            .load("return ggez.Quat.new(0, 0, 0, 2)")
            .eval::<LQuat>()
            .unwrap()
            .0;
        assert_eq!(rotation, Quat::IDENTITY);
        assert!(
            lua.load("return ggez.Quat.new(0, 0, 0, 0)")
                .eval::<LQuat>()
                .is_err()
        );
        assert!(
            lua.load("return ggez.Quat.from_axis_angle(ggez.Vec3.new(0, 0, 0), 1)")
                .eval::<LQuat>()
                .is_err()
        );
    }

    #[test]
    fn plain_tables_and_non_tables_are_rejected() {
        let lua = lua_with_value_types();
        assert!(lua.load("return { x = 3, y = 4 }").eval::<LVec2>().is_err());
        assert!(lua.load("return 5").eval::<LVec2>().is_err());
    }

    #[test]
    fn a_removed_field_is_an_error() {
        let lua = lua_with_value_types();
        let error = lua
            .load("local vector = ggez.Vec2.new(1, 2) vector.y = nil return vector")
            .eval::<LVec2>()
            .err()
            .unwrap();
        assert!(
            error
                .to_string()
                .contains("Vec2 field 'y' must be a number, got nil"),
            "{error}"
        );
    }

    #[test]
    fn rect_round_trips_through_lua_with_its_methods() {
        let lua = lua_with_value_types();
        let rect = lua
            .load("return ggez.Rect.new(1, 2, 3, 4)")
            .eval::<LRect>()
            .unwrap()
            .0;
        assert_eq!(rect, Rect::new(1.0, 2.0, 3.0, 4.0));
        let rect_value = LRect(rect).into_lua(&lua).unwrap();
        let right_edge: f32 = lua
            .load("local rect = ... return rect:right()")
            .call(rect_value.clone())
            .unwrap();
        assert_eq!(right_edge, 4.0);
        assert_eq!(LRect::from_lua(rect_value, &lua).unwrap().0, rect);
    }
}
