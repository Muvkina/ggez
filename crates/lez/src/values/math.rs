//! Vectors, rotations and rectangles: the `ggez.Vec2`, `ggez.Vec3`, `ggez.Quat` and `ggez.Rect`
//! values from `value_types.rs`. Arguments must be values of the right type, not plain tables.

use ggez::glam::{Quat, Vec2, Vec3};
use ggez::graphics::Rect;
use mlua::{FromLua, IntoLua, Lua, Result as LuaResult, Value};

use super::value_types::{ValueType, checked_value_table, new_value_table, read_value_field};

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
/// building one with `Quat.new` or combining many can be slightly off.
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
