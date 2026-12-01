use ggez::glam::Vec2;
use ggez::graphics::{Color, DrawParam, Rect};
use ggez::winit::keyboard::KeyCode;
use ggez::{GameError, GameResult};
use mlua::{Error as LuaError, LuaSerdeExt, Result as LuaResult};
use mlua::{FromLua, IntoLua, Lua, Table, Value};
// Erorr Conversion

/// ggez error -> Lua error (shows up in the script's traceback).
pub fn lua_err(e: GameError) -> LuaError {
    LuaError::external(e)
}

/// Lua error -> ggez error (keeps Luau's message + traceback text).
pub fn game_err(e: LuaError) -> GameError {
    GameError::CustomError(e.to_string())
}

pub trait GameResultExt<T> {
    fn lua(self) -> LuaResult<T>;
}
impl<T> GameResultExt<T> for GameResult<T> {
    fn lua(self) -> LuaResult<T> {
        self.map_err(lua_err)
    }
}

/// Helper function to get a table key or id
fn table_key(table: &Table, key: &str, default: f32) -> LuaResult<f32> {
    Ok(table.get::<Option<f32>>(key)?.unwrap_or(default))
}

// Data Types these are the by value ones
/// Lua wrapper for ggez's color
pub struct LColor(pub Color);

impl FromLua for LColor {
    fn from_lua(value: Value, _: &Lua) -> LuaResult<Self> {
        match value {
            // {r=1, g=0, b=0, a=1}
            Value::Table(table) => Ok(LColor(Color::new(
                table_key(&table, "r", 0.)?,
                table_key(&table, "g", 0.)?,
                table_key(&table, "b", 0.)?,
                table_key(&table, "a", 1.)?,
            ))),
            other => Err(LuaError::FromLuaConversionError {
                from: other.type_name(),
                to: "Color".into(),
                message: None,
            }),
        }
    }
}

impl IntoLua for LColor {
    fn into_lua(self, lua: &Lua) -> LuaResult<Value> {
        let table = lua.create_table()?;
        table.set("r", self.0.r)?;
        table.set("g", self.0.g)?;
        table.set("b", self.0.b)?;
        table.set("a", self.0.a)?;
        Ok(Value::Table(table))
    }
}

// No intolua as in lua we return (x, y) instead
pub struct LVec2(pub Vec2);

impl FromLua for LVec2 {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let table = Table::from_lua(value, lua)?; // errors with a conversion error if not a table
        let x = table_key(&table, "x", 0.)?;
        let y = table_key(&table, "y", 0.)?;
        Ok(LVec2(Vec2::new(x, y)))
    }
}

pub struct LRect(pub Rect);

impl FromLua for LRect {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let table = Table::from_lua(value, lua)?;
        let x = table_key(&table, "x", 0.)?;
        let y = table_key(&table, "y", 0.)?;
        let w = table_key(&table, "w", 0.)?;
        let h = table_key(&table, "h", 0.)?;
        Ok(LRect(Rect::new(x, y, w, h)))
    }
}

impl IntoLua for LRect {
    fn into_lua(self, lua: &Lua) -> LuaResult<Value> {
        let table = lua.create_table()?;
        table.set("x", self.0.x)?;
        table.set("y", self.0.y)?;
        table.set("w", self.0.w)?;
        table.set("h", self.0.h)?;
        Ok(Value::Table(table))
    }
}

pub struct LDrawParam(pub DrawParam);

impl FromLua for LDrawParam {
    fn from_lua(value: Value, lua: &Lua) -> LuaResult<Self> {
        let table = match value {
            Value::Nil => return Ok(LDrawParam(DrawParam::new())),
            Value::Table(table) => table,
            other => {
                return Err(LuaError::FromLuaConversionError {
                    from: other.type_name(),
                    to: "DrawParam".into(),
                    message: None,
                });
            }
        };
        let mut param = DrawParam::new();

        // position: {x=, y=} directly on the param
        if let Some(dest) = table.get::<Option<LVec2>>("dest")? {
            param = param.dest(dest.0);
        } else if table.contains_key("x")? || table.contains_key("y")? {
            param = param.dest(Vec2::new(
                table_key(&table, "x", 0.)?,
                table_key(&table, "y", 0.)?,
            ));
        }
        if let Some(rotation) = table.get::<Option<f32>>("rotation")? {
            param = param.rotation(rotation);
        }
        match table.get::<Value>("scale")? {
            Value::Nil => {}
            Value::Number(n) => param = param.scale(Vec2::splat(n as f32)),
            Value::Integer(n) => param = param.scale(Vec2::splat(n as f32)),
            value => param = param.scale(LVec2::from_lua(value, lua)?.0),
        }
        if let Some(offset) = table.get::<Option<LVec2>>("offset")? {
            param = param.offset(offset.0);
        }
        if let Some(color) = table.get::<Option<LColor>>("color")? {
            param = param.color(color.0);
        }
        if let Some(src) = table.get::<Option<LRect>>("src")? {
            param = param.src(src.0);
        }
        if let Some(z) = table.get::<Option<i32>>("z")? {
            param = param.z(z);
        }
        Ok(LDrawParam(param))
    }
}

pub fn color_from_hex(_lua: &Lua, hex: String) -> LuaResult<LColor> {
    // let s = hex.to_str()?;
    let hex = hex.trim_start_matches('#');
    let n = u32::from_str_radix(hex, 16).map_err(LuaError::external)?;
    Ok(LColor(match hex.len() {
        6 => Color::from_rgb_u32(n),
        8 => Color::from_rgba_u32(n),
        _ => return Err(LuaError::runtime(format!("bad color '{hex}'"))),
    }))
}
// Helper function to convert lua string to keycode
fn key_code(lua: &Lua, name: String) -> LuaResult<KeyCode> {
    lua.from_value(Value::String(lua.create_string(&name)?))
        .map_err(|_| LuaError::runtime(format!("unknown key '{name}' (use winit KeyCode names, e.g. \"KeyA\", \"Space\", \"ArrowLeft\")")))
}
