//! `DrawParam`, `DrawParam3d` and `DrawMode` from Lua values.

use ggez::glam::Vec2;
use ggez::graphics::{DrawMode, DrawParam};
use mlua::{Error as LuaError, FromLua, Lua, Result as LuaResult, Value};

use super::{LColor, LMat4, LRect, LVec2, conversion_error};
#[cfg(feature = "3d")]
use super::{LQuat, LVec3};

/// Errors if `table` has one of `fields` next to `transform` (3D draw params).
#[cfg(feature = "3d")]
fn reject_with_transform(table: &mlua::Table, fields: &[&str]) -> LuaResult<()> {
    for field in fields {
        if table.contains_key(*field)? {
            return Err(LuaError::runtime(format!(
                "draw param 'transform' is a whole matrix, so it can't be combined with '{field}'"
            )));
        }
    }
    Ok(())
}

/// A `DrawParam` from an optional Lua table. Every field is optional, and `nil` means
/// `DrawParam::new()`. Fields: `x`/`y` or `dest`, `rotation`, `scale` (number or Vec2),
/// `offset`, `color`, `src`, `z`, `dest_rect`, and `transform` (a Mat4 replacing the
/// positioning fields).
///
/// Unknown keys are errors, so a typo isn't silently ignored.
///
/// `dest_rect = { x, y, w, h }` is ggez's shorthand for position *and scale*: `w`/`h` are scale
/// factors, not pixels. It can't be combined with `x`/`y`, `dest` or `scale`, which would
/// overwrite each other.
pub struct LDrawParam(pub DrawParam);

/// The keys a 2D draw param table may have.
const DRAW_PARAM_KEYS: [&str; 11] = [
    "x",
    "y",
    "dest",
    "rotation",
    "scale",
    "offset",
    "color",
    "src",
    "z",
    "dest_rect",
    "transform",
];

/// The fields of a draw param table, read in one pass over its pairs (a lookup per possible
/// key, each creating a Lua string, made this a noticeable part of every Lua draw).
#[derive(Default)]
struct DrawParamFields {
    x: Option<f32>,
    y: Option<f32>,
    dest: Option<LVec2>,
    rotation: Option<f32>,
    scale: Option<Vec2>,
    offset: Option<LVec2>,
    color: Option<LColor>,
    src: Option<LRect>,
    z: Option<i32>,
    dest_rect: Option<LRect>,
    transform: Option<LMat4>,
}

impl DrawParamFields {
    fn read(table: mlua::Table, lua: &Lua) -> LuaResult<Self> {
        let mut fields = DrawParamFields::default();
        for pair in table.pairs::<Value, Value>() {
            let (key, value) = pair?;
            let key_name = match &key {
                Value::String(key_string) => key_string.to_str()?.to_string(),
                other_key => format!("{other_key:?}"),
            };
            match key_name.as_str() {
                "x" => fields.x = Some(f32::from_lua(value, lua)?),
                "y" => fields.y = Some(f32::from_lua(value, lua)?),
                "dest" => fields.dest = Some(LVec2::from_lua(value, lua)?),
                "rotation" => fields.rotation = Some(f32::from_lua(value, lua)?),
                // A single number scales uniformly, a table is a Vec2.
                "scale" => {
                    fields.scale = Some(match value {
                        Value::Number(uniform_scale) => Vec2::splat(uniform_scale as f32),
                        Value::Integer(uniform_scale) => Vec2::splat(uniform_scale as f32),
                        scale_table => LVec2::from_lua(scale_table, lua)?.0,
                    });
                }
                "offset" => fields.offset = Some(LVec2::from_lua(value, lua)?),
                "color" => fields.color = Some(LColor::from_lua(value, lua)?),
                "src" => fields.src = Some(LRect::from_lua(value, lua)?),
                "z" => fields.z = Some(i32::from_lua(value, lua)?),
                "dest_rect" => fields.dest_rect = Some(LRect::from_lua(value, lua)?),
                "transform" => fields.transform = Some(LMat4::from_lua(value, lua)?),
                unknown_key => {
                    return Err(LuaError::runtime(format!(
                        "unknown key '{unknown_key}' in draw param (expected {})",
                        DRAW_PARAM_KEYS.join(", ")
                    )));
                }
            }
        }
        Ok(fields)
    }

    /// Errors if `field_name` is set: it can't be combined with `with_field`.
    fn reject(is_set: bool, field_name: &str, with_field: &str, reason: &str) -> LuaResult<()> {
        if is_set {
            return Err(LuaError::runtime(format!(
                "draw param '{with_field}' {reason}, so it can't be combined with '{field_name}'"
            )));
        }
        Ok(())
    }
}

impl FromLua for LDrawParam {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let table = match value {
            Value::Nil => return Ok(LDrawParam(DrawParam::new())),
            Value::Table(table) => table,
            other => return Err(conversion_error(&other, "DrawParam")),
        };
        let fields = DrawParamFields::read(table, lua)?;
        let mut param = DrawParam::new();

        // A matrix replaces every positioning field; ggez panics if they're set on top of it.
        if let Some(transform) = fields.transform {
            let reason = "is a whole matrix";
            for (field_name, is_set) in [
                ("x", fields.x.is_some()),
                ("y", fields.y.is_some()),
                ("dest", fields.dest.is_some()),
                ("rotation", fields.rotation.is_some()),
                ("scale", fields.scale.is_some()),
                ("offset", fields.offset.is_some()),
                ("dest_rect", fields.dest_rect.is_some()),
            ] {
                DrawParamFields::reject(is_set, field_name, "transform", reason)?;
            }
            param = param.transform(transform.0);
        }

        if let Some(dest_rect) = fields.dest_rect {
            let reason = "sets position and scale";
            for (field_name, is_set) in [
                ("x", fields.x.is_some()),
                ("y", fields.y.is_some()),
                ("dest", fields.dest.is_some()),
                ("scale", fields.scale.is_some()),
            ] {
                DrawParamFields::reject(is_set, field_name, "dest_rect", reason)?;
            }
            param = param.dest_rect(dest_rect.0);
        }

        // Position: either `dest = { x, y }` or `x`/`y` directly on the param table.
        if let Some(dest) = fields.dest {
            param = param.dest(dest.0);
        } else if fields.x.is_some() || fields.y.is_some() {
            param = param.dest(Vec2::new(fields.x.unwrap_or(0.0), fields.y.unwrap_or(0.0)));
        }
        if let Some(rotation) = fields.rotation {
            param = param.rotation(rotation);
        }
        if let Some(scale) = fields.scale {
            param = param.scale(scale);
        }
        if let Some(offset) = fields.offset {
            param = param.offset(offset.0);
        }
        if let Some(color) = fields.color {
            param = param.color(color.0);
        }
        if let Some(source_rect) = fields.src {
            param = param.src(source_rect.0);
        }
        if let Some(z_index) = fields.z {
            param = param.z(z_index);
        }
        Ok(LDrawParam(param))
    }
}

/// The keys a 3D draw param table may have.
#[cfg(feature = "3d")]
const DRAW_PARAM_3D_KEYS: [&str; 8] = [
    "position",
    "rotation",
    "scale",
    "pivot",
    "offset",
    "color",
    "z",
    "transform",
];

/// The 3D draw param fields `transform` replaces.
#[cfg(feature = "3d")]
const DRAW_PARAM_3D_TRANSFORM_FIELDS: [&str; 5] =
    ["position", "rotation", "scale", "pivot", "offset"];

/// A `DrawParam3d` from an optional Lua table; `nil` means `DrawParam3d::default()`. Fields:
/// `position` (Vec3), `rotation` (Quat), `scale` (number or Vec3), `pivot` and `offset`
/// (Vec3), `color`, `z` (draw order: canvases and ordered instance arrays draw lower `z`
/// first), and `transform` (a Mat4, the whole model matrix, replacing the positioning fields).
/// ggez pivots the positioning fields around the mesh's center by default; a matrix pivots
/// around the mesh's origin.
/// Unknown keys are errors, so a typo isn't silently ignored.
#[cfg(feature = "3d")]
pub struct LDrawParam3d(pub ggez::graphics::DrawParam3d);

#[cfg(feature = "3d")]
impl FromLua for LDrawParam3d {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        use ggez::glam::Vec3;
        use ggez::graphics::DrawParam3d;

        let table = match value {
            Value::Nil => return Ok(LDrawParam3d(DrawParam3d::default())),
            Value::Table(table) => table,
            other => return Err(conversion_error(&other, "DrawParam3d")),
        };
        super::reject_unknown_keys(&table, &DRAW_PARAM_3D_KEYS, "3D draw param")?;
        let mut param = DrawParam3d::default();
        if let Some(transform) = table.get::<Option<LMat4>>("transform")? {
            reject_with_transform(&table, &DRAW_PARAM_3D_TRANSFORM_FIELDS)?;
            param = param.transform(ggez::graphics::Transform3d::Matrix(transform.0.into()));
        }
        if let Some(position) = table.get::<Option<LVec3>>("position")? {
            param = param.position(position.0);
        }
        if let Some(rotation) = table.get::<Option<LQuat>>("rotation")? {
            param = param.rotation(rotation.0);
        }
        // Scale: a single number scales uniformly, a table is a Vec3.
        match table.get::<Value>("scale")? {
            Value::Nil => {}
            Value::Number(uniform_scale) => param = param.scale(Vec3::splat(uniform_scale as f32)),
            Value::Integer(uniform_scale) => param = param.scale(Vec3::splat(uniform_scale as f32)),
            scale_table => param = param.scale(LVec3::from_lua(scale_table, lua)?.0),
        }
        if let Some(pivot) = table.get::<Option<LVec3>>("pivot")? {
            param = param.pivot(pivot.0);
        }
        if let Some(offset) = table.get::<Option<LVec3>>("offset")? {
            param = param.offset(offset.0);
        }
        if let Some(color) = table.get::<Option<LColor>>("color")? {
            param = param.color(color.0);
        }
        if let Some(z_index) = table.get::<Option<i32>>("z")? {
            param.z = z_index;
        }
        Ok(LDrawParam3d(param))
    }
}

/// A `DrawMode` from `"fill"`, `"line"` (1px stroke) or a number (stroke of that width).
pub struct LDrawMode(pub DrawMode);

impl FromLua for LDrawMode {
    fn from_lua(value: Value, _lua: &Lua) -> LuaResult<Self> {
        match value {
            Value::String(mode_name) if mode_name.to_str()? == "fill" => {
                Ok(LDrawMode(DrawMode::fill()))
            }
            Value::String(mode_name) if mode_name.to_str()? == "line" => {
                Ok(LDrawMode(DrawMode::stroke(1.0)))
            }
            Value::Number(stroke_width) => Ok(LDrawMode(DrawMode::stroke(stroke_width as f32))),
            Value::Integer(stroke_width) => Ok(LDrawMode(DrawMode::stroke(stroke_width as f32))),
            _ => Err(LuaError::runtime(
                "draw mode must be \"fill\", \"line\" or a stroke width",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::value_types::lua_with_value_types;
    use ggez::graphics::{Color, Rect, Transform};

    fn draw_param_from_script(lua: &Lua, script: &str) -> LuaResult<DrawParam> {
        lua.load(script).eval::<LDrawParam>().map(|param| param.0)
    }

    /// The `DrawParam` fields these tests care about, read back from its transform.
    fn dest_scale_rotation(param: &DrawParam) -> (Vec2, Vec2, f32) {
        match param.transform {
            Transform::Values {
                dest,
                scale,
                rotation,
                ..
            } => (dest.into(), scale.into(), rotation),
            Transform::Matrix(_) => panic!("expected Transform::Values"),
        }
    }

    #[test]
    fn nil_is_the_default_param() {
        let lua = lua_with_value_types();
        let param = draw_param_from_script(&lua, "return nil").unwrap();
        assert_eq!(
            dest_scale_rotation(&param),
            dest_scale_rotation(&DrawParam::new())
        );
    }

    #[test]
    fn x_and_y_set_the_destination() {
        let lua = lua_with_value_types();
        let param = draw_param_from_script(&lua, "return { x = 10, y = 20 }").unwrap();
        assert_eq!(dest_scale_rotation(&param).0, Vec2::new(10.0, 20.0));
    }

    #[test]
    fn dest_table_sets_the_destination() {
        let lua = lua_with_value_types();
        let param = draw_param_from_script(&lua, "return { dest = ggez.Vec2.new(5, 6) }").unwrap();
        assert_eq!(dest_scale_rotation(&param).0, Vec2::new(5.0, 6.0));
    }

    #[test]
    fn scale_accepts_a_number_or_a_vec2() {
        let lua = lua_with_value_types();
        let uniform = draw_param_from_script(&lua, "return { scale = 2 }").unwrap();
        assert_eq!(dest_scale_rotation(&uniform).1, Vec2::new(2.0, 2.0));
        let per_axis =
            draw_param_from_script(&lua, "return { scale = ggez.Vec2.new(2, 3) }").unwrap();
        assert_eq!(dest_scale_rotation(&per_axis).1, Vec2::new(2.0, 3.0));
    }

    #[test]
    fn rotation_color_src_and_z() {
        let lua = lua_with_value_types();
        let param = draw_param_from_script(
            &lua,
            "return { rotation = 1.5, color = ggez.Color.new(1, 0, 0), \
             src = ggez.Rect.new(0, 0, 0.5, 0.5), z = 3 }",
        )
        .unwrap();
        assert_eq!(dest_scale_rotation(&param).2, 1.5);
        assert_eq!(param.color, Color::new(1.0, 0.0, 0.0, 1.0));
        assert_eq!(param.src, Rect::new(0.0, 0.0, 0.5, 0.5));
        assert_eq!(param.z, 3);
    }

    #[test]
    fn dest_rect_sets_position_and_scale() {
        let lua = lua_with_value_types();
        let param =
            draw_param_from_script(&lua, "return { dest_rect = ggez.Rect.new(1, 2, 3, 4) }")
                .unwrap();
        let (dest, scale, _) = dest_scale_rotation(&param);
        assert_eq!((dest, scale), (Vec2::new(1.0, 2.0), Vec2::new(3.0, 4.0)));
        let error = draw_param_from_script(
            &lua,
            "return { dest_rect = ggez.Rect.new(1, 2, 3, 4), scale = 2 }",
        )
        .unwrap_err();
        assert!(error.to_string().contains("'scale'"), "{error}");
    }

    #[test]
    fn transform_sets_a_matrix_and_excludes_positioning_fields() {
        let lua = lua_with_value_types();
        let param = draw_param_from_script(
            &lua,
            "return { transform = ggez.Mat4.from_translation(ggez.Vec3.new(4, 5, 0)), color = ggez.Color.RED }",
        )
        .unwrap();
        match param.transform {
            Transform::Matrix(matrix) => assert_eq!(
                ggez::glam::Mat4::from(matrix),
                ggez::glam::Mat4::from_translation(ggez::glam::Vec3::new(4.0, 5.0, 0.0))
            ),
            Transform::Values { .. } => panic!("expected Transform::Matrix"),
        }
        assert_eq!(param.color, Color::RED);
        let error = draw_param_from_script(
            &lua,
            "return { transform = ggez.Mat4.identity(), rotation = 1 }",
        )
        .unwrap_err();
        assert!(error.to_string().contains("'rotation'"), "{error}");
    }

    #[cfg(feature = "3d")]
    #[test]
    fn draw_param_3d_transform() {
        use ggez::graphics::Transform3d;

        let lua = lua_with_value_types();
        let param = lua
            .load("return { transform = ggez.Mat4.from_scale(2) }")
            .eval::<LDrawParam3d>()
            .unwrap()
            .0;
        assert!(matches!(param.transform, Transform3d::Matrix(_)));
        let error = lua
            .load("return { transform = ggez.Mat4.identity(), position = ggez.Vec3.new(1, 2, 3) }")
            .eval::<LDrawParam3d>()
            .err()
            .unwrap();
        assert!(error.to_string().contains("'position'"), "{error}");
    }

    #[test]
    fn unknown_keys_are_errors() {
        let lua = lua_with_value_types();
        let error = draw_param_from_script(&lua, "return { x = 1, scael = 2 }").unwrap_err();
        assert!(error.to_string().contains("unknown key 'scael'"), "{error}");
    }

    #[test]
    fn non_table_params_are_errors() {
        let lua = lua_with_value_types();
        assert!(draw_param_from_script(&lua, "return 'big'").is_err());
    }

    #[cfg(feature = "3d")]
    #[test]
    fn draw_param_3d_fields() {
        use ggez::glam::{Quat, Vec3};
        use ggez::graphics::Transform3d;

        let lua = lua_with_value_types();
        let param = lua
            .load(
                "return { position = ggez.Vec3.new(1, 2, 3), scale = 2, \
                 rotation = ggez.Quat.from_axis_angle(ggez.Vec3.new(0, 1, 0), 1), \
                 color = ggez.Color.RED }",
            )
            .eval::<LDrawParam3d>()
            .unwrap()
            .0;
        let Transform3d::Values {
            pos,
            rotation,
            scale,
            ..
        } = param.transform
        else {
            panic!("expected Transform3d::Values");
        };
        assert_eq!(Vec3::from(pos), Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(Vec3::from(scale), Vec3::splat(2.0));
        assert!(Quat::from(rotation).abs_diff_eq(Quat::from_rotation_y(1.0), 1e-6));
        assert_eq!(param.color, Color::RED);

        let error = lua
            .load("return { positon = ggez.Vec3.new(1, 2, 3) }")
            .eval::<LDrawParam3d>()
            .err()
            .unwrap();
        assert!(
            error.to_string().contains("unknown key 'positon'"),
            "{error}"
        );
    }

    #[test]
    fn draw_modes() {
        let lua = lua_with_value_types();
        let fill = lua.load("return 'fill'").eval::<LDrawMode>().unwrap().0;
        assert!(matches!(fill, DrawMode::Fill(_)));
        let line = lua.load("return 'line'").eval::<LDrawMode>().unwrap().0;
        assert!(matches!(line, DrawMode::Stroke(options) if options.line_width == 1.0));
        let stroke = lua.load("return 3").eval::<LDrawMode>().unwrap().0;
        assert!(matches!(stroke, DrawMode::Stroke(options) if options.line_width == 3.0));
        assert!(lua.load("return 'outline'").eval::<LDrawMode>().is_err());
    }
}
