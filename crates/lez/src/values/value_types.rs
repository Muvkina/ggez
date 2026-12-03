//! The value types `ggez.Vec2`, `ggez.Vec3`, `ggez.Rect`, `ggez.Color`, `ggez.Quat`, `ggez.Mat4`
//! and `ggez.Camera3d`: tables with a lez-owned metatable that holds their methods and operators.
//! Mat4 keeps its 16 numbers at indexes 1..16 instead of named fields.
//!
//! The methods are written in Luau (`value_types.luau`, embedded here) so that scripts calling
//! them never cross into Rust. Rust keeps the type tables (each is also the metatable of
//! its values) to check arguments and to attach them to returned values:
//!
//! - [`checked_value_table`]: bindings accept only tables with the right metatable, so a plain
//!   `{ x = 1, y = 2 }` is an error that points to `ggez.Vec2.new` / `ggez.Vec2.from`. One kind
//!   of table per type, instead of some with methods and some without.
//! - [`new_value_table`]: values returned to scripts get the metatable.

use ggez::graphics::Color;
use mlua::{Error as LuaError, Lua, Result as LuaResult, Table, Value};

use super::{LColor, parse_hex_color};

const VALUE_TYPES_SOURCE: &str = include_str!("value_types.luau");

/// ggez's named colors, exposed as `ggez.Color.<NAME>`. Keep in sync with the `Color`
/// constants in `crates/ggez/src/graphics/types.rs`.
const NAMED_COLORS: [(&str, Color); 8] = [
    ("WHITE", Color::WHITE),
    ("BLACK", Color::BLACK),
    ("RED", Color::RED),
    ("GREEN", Color::GREEN),
    ("BLUE", Color::BLUE),
    ("CYAN", Color::CYAN),
    ("MAGENTA", Color::MAGENTA),
    ("YELLOW", Color::YELLOW),
];

/// One of lez's value types.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ValueType {
    Vec2,
    Vec3,
    Rect,
    Color,
    Quat,
    Mat4,
    Camera3d,
}

impl ValueType {
    const ALL: [ValueType; 7] = [
        ValueType::Vec2,
        ValueType::Vec3,
        ValueType::Rect,
        ValueType::Color,
        ValueType::Quat,
        ValueType::Mat4,
        ValueType::Camera3d,
    ];

    /// The name scripts see (`ggez.Vec2`), also the key in `value_types.luau`'s result.
    pub(crate) fn name(self) -> &'static str {
        match self {
            ValueType::Vec2 => "Vec2",
            ValueType::Vec3 => "Vec3",
            ValueType::Rect => "Rect",
            ValueType::Color => "Color",
            ValueType::Quat => "Quat",
            ValueType::Mat4 => "Mat4",
            ValueType::Camera3d => "Camera3d",
        }
    }
}

/// The type tables from `value_types.luau`, stored as Lua app data so conversions can reach
/// them with only a `&Lua`.
struct ValueTypeTables {
    vec2: Table,
    vec3: Table,
    rect: Table,
    color: Table,
    quat: Table,
    mat4: Table,
    camera3d: Table,
}

impl ValueTypeTables {
    fn table(&self, value_type: ValueType) -> &Table {
        match value_type {
            ValueType::Vec2 => &self.vec2,
            ValueType::Vec3 => &self.vec3,
            ValueType::Rect => &self.rect,
            ValueType::Color => &self.color,
            ValueType::Quat => &self.quat,
            ValueType::Mat4 => &self.mat4,
            ValueType::Camera3d => &self.camera3d,
        }
    }
}

/// Adds the value types (`Vec2`, `Vec3`, `Rect`, `Color`, `Quat`, `Mat4`, `Camera3d`) to
/// `ggez_table`, and remembers them for the
/// conversions. `Color` also gets `from_hex` and the named colors (`ggez.Color.RED`). All the
/// tables are made read-only: the sandbox only protects the first level of globals, and a script
/// changing `ggez.Rect.contains` or `ggez.Color.RED.r` would affect every file in the project.
///
/// Must run before `lua.sandbox(true)` and before any conversion uses the types.
///
/// # Errors
///
/// Returns a Lua error if `value_types.luau` fails to run (a bug in that file).
pub(crate) fn add_value_types(lua: &Lua, ggez_table: &Table) -> LuaResult<()> {
    let type_tables: Table = lua
        .load(VALUE_TYPES_SOURCE)
        .set_name("@lez/value_types.luau")
        .eval()?;
    lua.set_app_data(ValueTypeTables {
        vec2: type_tables.get(ValueType::Vec2.name())?,
        vec3: type_tables.get(ValueType::Vec3.name())?,
        rect: type_tables.get(ValueType::Rect.name())?,
        color: type_tables.get(ValueType::Color.name())?,
        quat: type_tables.get(ValueType::Quat.name())?,
        mat4: type_tables.get(ValueType::Mat4.name())?,
        camera3d: type_tables.get(ValueType::Camera3d.name())?,
    });

    let color_table = type_table(lua, ValueType::Color)?;
    color_table.set("from_hex", lua.create_function(color_from_hex)?)?;
    for (color_name, color) in NAMED_COLORS {
        let named_color = LColor(color).to_value_table(lua)?;
        // Copy it to modify it: `table.clone` keeps the metatable and isn't read-only.
        named_color.set_readonly(true);
        color_table.set(color_name, named_color)?;
    }

    for value_type in ValueType::ALL {
        let table = type_table(lua, value_type)?;
        table.set_readonly(true);
        ggez_table.set(value_type.name(), table)?;
    }
    Ok(())
}

/// `ggez.Color.from_hex("#rrggbb")` or `("#rrggbbaa")` -> a Color.
fn color_from_hex(_lua: &Lua, hex: String) -> LuaResult<LColor> {
    parse_hex_color(&hex).map(LColor)
}

/// The type table (and metatable) of `value_type`.
fn type_table(lua: &Lua, value_type: ValueType) -> LuaResult<Table> {
    let tables = lua
        .app_data_ref::<ValueTypeTables>()
        .ok_or_else(|| LuaError::runtime("lez value types are used before add_value_types ran"))?;
    Ok(tables.table(value_type).clone())
}

/// Returns `value` as a table if it is a `value_type` value (its metatable is the type's table).
/// Errors name the type and how to create one, e.g. for a plain table from `json_decode`.
pub(crate) fn checked_value_table(
    value: Value,
    lua: &Lua,
    value_type: ValueType,
) -> LuaResult<Table> {
    let type_name = value_type.name();
    let error = |message: String| LuaError::FromLuaConversionError {
        from: value.type_name(),
        to: type_name.into(),
        message: Some(message),
    };
    let Value::Table(table) = &value else {
        return Err(error(format!("expected a {type_name}")));
    };
    let tables = lua
        .app_data_ref::<ValueTypeTables>()
        .ok_or_else(|| LuaError::runtime("lez value types are used before add_value_types ran"))?;
    if table.metatable().as_ref() != Some(tables.table(value_type)) {
        return Err(error(format!(
            "expected a {type_name}, got a plain table; create one with ggez.{type_name}.new(...), \
             or convert a table with ggez.{type_name}.from(table)"
        )));
    }
    Ok(table.clone())
}

/// Reads the number field `field_name` of a checked value table. The constructors always set
/// every field, so a missing one means the script removed it.
pub(crate) fn read_value_field(
    table: &Table,
    field_name: &str,
    value_type: ValueType,
) -> LuaResult<f32> {
    // `raw_get` skips the metatable: fields live in the table itself.
    match table.raw_get::<Value>(field_name)? {
        Value::Number(number) => Ok(number as f32),
        Value::Integer(integer) => Ok(integer as f32),
        other => Err(LuaError::runtime(format!(
            "{} field '{field_name}' must be a number, got {}",
            value_type.name(),
            other.type_name()
        ))),
    }
}

/// Reads the number at `index` (1-based) of a checked array value table (Mat4).
pub(crate) fn read_value_index(
    table: &Table,
    index: usize,
    value_type: ValueType,
) -> LuaResult<f32> {
    match table.raw_get::<Value>(index)? {
        Value::Number(number) => Ok(number as f32),
        Value::Integer(integer) => Ok(integer as f32),
        other => Err(LuaError::runtime(format!(
            "{} entry {index} must be a number, got {}",
            value_type.name(),
            other.type_name()
        ))),
    }
}

/// Creates an array `value_type` value (Mat4) from `values` for returning to scripts.
pub(crate) fn new_value_array(
    lua: &Lua,
    value_type: ValueType,
    values: &[f32],
) -> LuaResult<Table> {
    let table = lua.create_table_with_capacity(values.len(), 0)?;
    for (position, value) in values.iter().enumerate() {
        table.raw_set(position + 1, *value)?;
    }
    table.set_metatable(Some(type_table(lua, value_type)?))?;
    Ok(table)
}

/// Creates a `value_type` value from `fields` (name and number pairs) for returning to scripts.
pub(crate) fn new_value_table(
    lua: &Lua,
    value_type: ValueType,
    fields: &[(&str, f32)],
) -> LuaResult<Table> {
    let table = lua.create_table_with_capacity(0, fields.len())?;
    for (field_name, field_value) in fields {
        table.raw_set(*field_name, *field_value)?;
    }
    table.set_metatable(Some(type_table(lua, value_type)?))?;
    Ok(table)
}

/// A `Lua` with the value types registered as the global `ggez` table, for unit tests of the
/// conversions.
#[cfg(test)]
pub(crate) fn lua_with_value_types() -> Lua {
    let lua = Lua::new();
    let ggez_table = lua.create_table().expect("creating a table");
    add_value_types(&lua, &ggez_table).expect("value_types.luau runs");
    lua.globals()
        .set("ggez", ggez_table)
        .expect("setting a global");
    lua
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn methods_and_operators_work() {
        let lua = lua_with_value_types();
        let results: (f32, f32, bool, bool, String, f32) = lua
            .load(
                r#"
                local sum = ggez.Vec2.new(1, 2) + ggez.Vec2.new(2, 2) * 2
                local rect = ggez.Rect.new(0, 0, 10, 10)
                return sum.x, sum:length(),
                    rect:contains(ggez.Vec2.new(10, 5)),
                    ggez.Vec2.new(1, 2) == ggez.Vec2.new(1, 2),
                    tostring(rect:center()),
                    (ggez.Color.from_rgba(200, 0, 0):to_rgba())
                "#,
            )
            .eval()
            .unwrap();
        assert_eq!(results.0, 5.0);
        assert!((results.1 - 61.0_f32.sqrt()).abs() < 1e-5);
        assert!(results.2, "edges count as inside, like ggez");
        assert!(results.3, "__eq compares the fields");
        assert_eq!(results.4, "Vec2(5, 5)");
        assert_eq!(results.5, 200.0, "from_rgba and to_rgba round-trip");
    }

    #[test]
    fn constructors_check_their_arguments() {
        let lua = lua_with_value_types();
        let error = lua
            .load("return ggez.Rect.new(0, 0, '10', 10)")
            .exec()
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("Rect field 'w' must be a number, got string"),
            "{error}"
        );
        let error = lua.load("return ggez.Vec2.from(5)").exec().unwrap_err();
        assert!(
            error
                .to_string()
                .contains("Vec2.from expects a table, got number"),
            "{error}"
        );
    }

    #[test]
    fn plain_tables_are_rejected_and_from_converts_them() {
        let lua = lua_with_value_types();
        let plain_table: Value = lua.load("return { x = 1, y = 2 }").eval().unwrap();
        let error = checked_value_table(plain_table, &lua, ValueType::Vec2).unwrap_err();
        assert!(
            error.to_string().contains("ggez.Vec2.from(table)"),
            "{error}"
        );
        let converted: Value = lua
            .load("return ggez.Vec2.from({ x = 1, y = 2 })")
            .eval()
            .unwrap();
        assert!(checked_value_table(converted, &lua, ValueType::Vec2).is_ok());
        // Another type's value is rejected too.
        let rect: Value = lua.load("return ggez.Rect.new(0, 0, 1, 1)").eval().unwrap();
        assert!(checked_value_table(rect, &lua, ValueType::Vec2).is_err());
    }

    #[test]
    fn type_tables_and_named_colors_are_read_only() {
        let lua = lua_with_value_types();
        for modification in [
            "ggez.Rect.contains = nil",
            "ggez.Color.RED.r = 0",
            "ggez.Color.RED = ggez.Color.new(0, 0, 0)",
        ] {
            let error = lua.load(modification).exec().unwrap_err();
            assert!(
                error.to_string().contains("readonly"),
                "{modification}: {error}"
            );
        }
        // A copy keeps the methods and can be changed.
        let red_after_copy: f32 = lua
            .load("local copy = table.clone(ggez.Color.RED) copy.r = 0.5 return copy:to_rgba()")
            .eval()
            .unwrap();
        assert_eq!(red_after_copy, 128.0);
    }
}
