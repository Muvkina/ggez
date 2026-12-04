//! Device motion samples as Lua tables: `{ attitude: ggez.Quat, rotation_rate: ggez.Vec3,
//! gravity: ggez.Vec3, user_acceleration: ggez.Vec3 }`. A plain table (scripts only read it)
//! holding value types.

use ggez::glam::{Quat, Vec3};
use ggez::input::motion::MotionSample;
use mlua::{Lua, Result as LuaResult, Table};

use super::{LQuat, LVec3};

/// A motion sample as a new Lua table.
pub(crate) fn motion_sample_table(lua: &Lua, sample: &MotionSample) -> LuaResult<Table> {
    let table = lua.create_table_with_capacity(0, 4)?;
    table.raw_set("attitude", LQuat(Quat::from(sample.attitude)))?;
    table.raw_set("rotation_rate", LVec3(Vec3::from(sample.rotation_rate)))?;
    table.raw_set("gravity", LVec3(Vec3::from(sample.gravity)))?;
    table.raw_set(
        "user_acceleration",
        LVec3(Vec3::from(sample.user_acceleration)),
    )?;
    Ok(table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_become_value_types() -> LuaResult<()> {
        let lua = crate::values::value_types::lua_with_value_types();
        let sample = MotionSample {
            attitude: Quat::from_rotation_z(0.5).into(),
            rotation_rate: Vec3::new(1.0, 2.0, 3.0).into(),
            gravity: Vec3::new(0.0, 0.0, -9.81).into(),
            user_acceleration: Vec3::ZERO.into(),
        };
        lua.globals()
            .set("sample", motion_sample_table(&lua, &sample)?)?;
        let checks: (f32, f32, f32) = lua
            .load("return sample.rotation_rate.y, sample.gravity:length(), sample.attitude.w")
            .eval()?;
        assert_eq!(checks.0, 2.0);
        assert!((checks.1 - 9.81).abs() < 1e-5);
        assert!((checks.2 - Quat::from_rotation_z(0.5).w).abs() < 1e-6);
        Ok(())
    }
}
