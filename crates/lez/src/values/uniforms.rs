//! Shader uniforms from Lua: the schema table for `ctx.graphics:new_shader_params` and the values
//! for `params:set_uniforms`.

use ggez::glam::Vec4;
use ggez::graphics::{UniformField, UniformLayout, UniformType, UniformValue};
use mlua::{Error as LuaError, FromLua, Lua, Result as LuaResult, Value};

use super::{LColor, LMat4, LVec2, LVec3, conversion_error, uniform_type};
use crate::error::GameResultExt;

/// A `UniformLayout` from a schema: a list of `{ name, type_name }` pairs in the same order as
/// the fields of the WGSL struct, e.g. `{ { "tint", "Vec4" }, { "time", "F32" } }`. A list
/// rather than a table keyed by name, because Lua tables don't keep their keys' order.
pub struct LUniformLayout(pub UniformLayout);

impl FromLua for LUniformLayout {
    fn from_lua(value: Value, _lua: &Lua) -> LuaResult<Self> {
        let Value::Table(schema) = value else {
            return Err(conversion_error(&value, "uniform schema"));
        };
        let mut layout = UniformLayout::new();
        for (position, entry) in schema.sequence_values::<Value>().enumerate() {
            let field_number = position + 1;
            let field_error = || {
                LuaError::runtime(format!(
                    "uniform schema entry {field_number} must be {{ name, type }}, e.g. {{ \"time\", \"F32\" }}"
                ))
            };
            let Value::Table(field) = entry? else {
                return Err(field_error());
            };
            let (Value::String(name), Value::String(type_name)) =
                (field.raw_get::<Value>(1)?, field.raw_get::<Value>(2)?)
            else {
                return Err(field_error());
            };
            if field.raw_len() != 2 {
                return Err(field_error());
            }
            layout
                .add_field(
                    name.to_str()?.to_string(),
                    uniform_type(&type_name.to_str()?)?,
                )
                .lua()?;
        }
        Ok(LUniformLayout(layout))
    }
}

/// The ggez value for `value` set on `field`: a number for `F32`, a whole number for `I32` and
/// `U32` (in range), a Vec2 or Vec3, a Color for `Vec4` (its components as they are), and a
/// Mat4.
pub fn uniform_value(lua: &Lua, value: Value, field: &UniformField) -> LuaResult<UniformValue> {
    let wrong_type = |expected: &str, value: &Value| {
        LuaError::runtime(format!(
            "uniform '{}' ({}) needs {expected}, got {}",
            field.name(),
            field.uniform_type().wgsl_name(),
            value.type_name()
        ))
    };
    let whole_number = |value: &Value| -> Option<f64> {
        match value {
            Value::Integer(integer) => Some(*integer as f64),
            Value::Number(number) if number.fract() == 0.0 => Some(*number),
            _ => None,
        }
    };
    Ok(match field.uniform_type() {
        UniformType::F32 => match value {
            Value::Number(number) => UniformValue::F32(number as f32),
            Value::Integer(integer) => UniformValue::F32(integer as f32),
            other => return Err(wrong_type("a number", &other)),
        },
        UniformType::I32 => match whole_number(&value) {
            Some(number) if (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&number) => {
                UniformValue::I32(number as i32)
            }
            _ => return Err(wrong_type("a whole number that fits an i32", &value)),
        },
        UniformType::U32 => match whole_number(&value) {
            Some(number) if (0.0..=f64::from(u32::MAX)).contains(&number) => {
                UniformValue::U32(number as u32)
            }
            _ => return Err(wrong_type("a whole number from 0 that fits a u32", &value)),
        },
        UniformType::Vec2 => UniformValue::Vec2(
            LVec2::from_lua(value.clone(), lua)
                .map_err(|_| wrong_type("a ggez.Vec2", &value))?
                .0,
        ),
        UniformType::Vec3 => UniformValue::Vec3(
            LVec3::from_lua(value.clone(), lua)
                .map_err(|_| wrong_type("a ggez.Vec3", &value))?
                .0,
        ),
        UniformType::Vec4 => {
            let color = LColor::from_lua(value.clone(), lua)
                .map_err(|_| wrong_type("a ggez.Color", &value))?
                .0;
            UniformValue::Vec4(Vec4::new(color.r, color.g, color.b, color.a))
        }
        UniformType::Mat4 => UniformValue::Mat4(
            LMat4::from_lua(value.clone(), lua)
                .map_err(|_| wrong_type("a ggez.Mat4", &value))?
                .0,
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::value_types::lua_with_value_types;

    fn layout_from(lua: &Lua, schema: &str) -> LuaResult<UniformLayout> {
        lua.load(schema)
            .eval::<LUniformLayout>()
            .map(|layout| layout.0)
    }

    #[test]
    fn schema_builds_the_layout_in_order() {
        let lua = lua_with_value_types();
        let layout =
            layout_from(&lua, r#"return { { "tint", "Vec4" }, { "time", "F32" } }"#).unwrap();
        let names: Vec<&str> = layout.fields().iter().map(|field| field.name()).collect();
        assert_eq!(names, ["tint", "time"]);
        assert_eq!(layout.field("time").unwrap().offset(), 16);
    }

    #[test]
    fn bad_schemas_are_errors() {
        let lua = lua_with_value_types();
        for (schema, expected) in [
            (
                r#"return { { "time", "Float" } }"#,
                "unknown uniform type 'Float'",
            ),
            (r#"return { { "time" } }"#, "entry 1 must be { name, type }"),
            (
                r#"return { { "time", "F32", "extra" } }"#,
                "entry 1 must be",
            ),
            (
                r#"return { { "a", "F32" }, { "a", "F32" } }"#,
                "already has a field 'a'",
            ),
        ] {
            let error = layout_from(&lua, schema).unwrap_err();
            assert!(error.to_string().contains(expected), "{schema}: {error}");
        }
    }

    #[test]
    fn values_are_checked_against_the_field_type() {
        let lua = lua_with_value_types();
        let layout = layout_from(
            &lua,
            r#"return { { "time", "F32" }, { "count", "U32" }, { "tint", "Vec4" }, { "transform", "Mat4" } }"#,
        )
        .unwrap();
        let field = |name| layout.field(name).unwrap();
        let value = |script: &str| lua.load(script).eval::<Value>().unwrap();

        assert_eq!(
            uniform_value(&lua, value("return 1.5"), field("time")).unwrap(),
            UniformValue::F32(1.5)
        );
        assert_eq!(
            uniform_value(&lua, value("return 3"), field("count")).unwrap(),
            UniformValue::U32(3)
        );
        assert_eq!(
            uniform_value(&lua, value("return ggez.Color.RED"), field("tint")).unwrap(),
            UniformValue::Vec4(Vec4::new(1.0, 0.0, 0.0, 1.0))
        );
        assert_eq!(
            uniform_value(
                &lua,
                value("return ggez.Mat4.from_scale(2)"),
                field("transform")
            )
            .unwrap(),
            UniformValue::Mat4(ggez::glam::Mat4::from_scale(ggez::glam::Vec3::splat(2.0)))
        );
        for (script, name) in [
            ("return -1", "count"),
            ("return 1.5", "count"),
            ("return 'x'", "time"),
        ] {
            let error = uniform_value(&lua, value(script), field(name)).unwrap_err();
            assert!(
                error.to_string().contains(&format!("uniform '{name}'")),
                "{error}"
            );
        }
        let error = uniform_value(
            &lua,
            value("return { r = 1, g = 0, b = 0, a = 1 }"),
            field("tint"),
        )
        .unwrap_err();
        assert!(error.to_string().contains("needs a ggez.Color"), "{error}");
    }
}
