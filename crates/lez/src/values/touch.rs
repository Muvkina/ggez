//! Touches as Lua tables: `{ id, phase, tool, x, y, previous_x, previous_y, force, altitude,
//! azimuth, timestamp }`, a snapshot of one touch event. Plain tables (not a value type):
//! scripts only read them.

use ggez::input::touch::{Touch, TouchPhase, TouchTool};
use mlua::{Lua, Result as LuaResult, Table};

/// The phase's winit variant name: `"Started"`, `"Moved"`, `"Ended"` or `"Cancelled"`.
fn touch_phase_name(phase: TouchPhase) -> &'static str {
    match phase {
        TouchPhase::Started => "Started",
        TouchPhase::Moved => "Moved",
        TouchPhase::Ended => "Ended",
        TouchPhase::Cancelled => "Cancelled",
    }
}

/// The tool's variant name: `"Finger"`, `"Stylus"`, `"Eraser"` or `"Unknown"`.
fn touch_tool_name(tool: TouchTool) -> &'static str {
    match tool {
        TouchTool::Finger => "Finger",
        TouchTool::Stylus => "Stylus",
        TouchTool::Eraser => "Eraser",
        TouchTool::Unknown => "Unknown",
    }
}

/// A touch as a new Lua table. Fields the device doesn't report (`force`, `altitude`,
/// `azimuth`) are left out, so they read as `nil`.
pub(crate) fn touch_table(lua: &Lua, touch: &Touch) -> LuaResult<Table> {
    let table = lua.create_table_with_capacity(0, 11)?;
    // Ids are at most `u32::MAX` for pens, and small counters or addresses for fingers, so
    // they stay exact as Lua numbers.
    table.raw_set("id", touch.id as f64)?;
    table.raw_set("phase", touch_phase_name(touch.phase))?;
    table.raw_set("tool", touch_tool_name(touch.tool))?;
    table.raw_set("x", touch.position.x)?;
    table.raw_set("y", touch.position.y)?;
    table.raw_set("previous_x", touch.previous_position.x)?;
    table.raw_set("previous_y", touch.previous_position.y)?;
    table.raw_set("force", touch.force)?;
    table.raw_set("altitude", touch.altitude)?;
    table.raw_set("azimuth", touch.azimuth)?;
    table.raw_set("timestamp", touch.timestamp)?;
    Ok(table)
}

/// Touches as a Lua array of touch tables, in order.
pub(crate) fn touch_list(lua: &Lua, touches: &[Touch]) -> LuaResult<Table> {
    let list = lua.create_table_with_capacity(touches.len(), 0)?;
    for touch in touches {
        list.raw_push(touch_table(lua, touch)?)?;
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ggez::mint::Point2;

    #[test]
    fn touch_tables_have_every_field() -> LuaResult<()> {
        let lua = Lua::new();
        let touch = Touch {
            id: 3,
            phase: TouchPhase::Moved,
            tool: TouchTool::Stylus,
            position: Point2 { x: 4.0, y: 5.0 },
            previous_position: Point2 { x: 1.0, y: 2.0 },
            force: Some(0.5),
            altitude: None,
            azimuth: Some(1.0),
            timestamp: 2.5,
        };
        let table = touch_table(&lua, &touch)?;
        assert_eq!(table.get::<f64>("id")?, 3.0);
        assert_eq!(table.get::<String>("phase")?, "Moved");
        assert_eq!(table.get::<String>("tool")?, "Stylus");
        assert_eq!(table.get::<f32>("x")?, 4.0);
        assert_eq!(table.get::<f32>("previous_y")?, 2.0);
        assert_eq!(table.get::<Option<f32>>("force")?, Some(0.5));
        assert_eq!(table.get::<Option<f32>>("altitude")?, None);
        assert_eq!(table.get::<f64>("timestamp")?, 2.5);

        let list = touch_list(&lua, &[touch, touch])?;
        assert_eq!(list.raw_len(), 2);
        Ok(())
    }
}
