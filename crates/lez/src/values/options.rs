use ggez::{
    conf::{FullscreenType, WindowMode},
    input::mouse::CursorIcon,
    winit::window::Window,
};
use mlua::{Error as LuaError, FromLua, Lua, Result as LuaResult, Value};

use crate::values::{LVec2, conversion_error};
/// A `FullscreenType` from `"Desktop"`, `"True"`, `"Windowed"`
pub struct LFullscreenType(pub FullscreenType);

impl FromLua for LFullscreenType {
    fn from_lua(value: Value, _lua: &Lua) -> LuaResult<Self> {
        match value {
            Value::String(mode_name) if mode_name.to_str()? == "desktop" => {
                Ok(LFullscreenType(FullscreenType::Desktop))
            }
            Value::String(mode_name) if mode_name.to_str()? == "true" => {
                Ok(LFullscreenType(FullscreenType::True))
            }
            Value::String(mode_name) if mode_name.to_str()? == "windowed" => {
                Ok(LFullscreenType(FullscreenType::Windowed))
            }
            _ => Err(LuaError::runtime(
                "fullscreen type must be \"desktop\", \"true\" or \"windowed\"",
            )),
        }
    }
}

pub struct LCursorIcon(pub CursorIcon);

impl FromLua for LCursorIcon {
    fn from_lua(value: Value, _lua: &Lua) -> LuaResult<Self> {
        match value {
            Value::String(mode_name) => match mode_name.to_str()?.as_ref() {
                "alias" => Ok(LCursorIcon(CursorIcon::Alias)),
                "all_resize" => Ok(LCursorIcon(CursorIcon::AllResize)),
                "all_scroll" => Ok(LCursorIcon(CursorIcon::AllScroll)),
                "cell" => Ok(LCursorIcon(CursorIcon::Cell)),
                "col_resize" => Ok(LCursorIcon(CursorIcon::ColResize)),
                "context_menu" => Ok(LCursorIcon(CursorIcon::ContextMenu)),
                "copy" => Ok(LCursorIcon(CursorIcon::Copy)),
                "crosshair" => Ok(LCursorIcon(CursorIcon::Crosshair)),
                "default" => Ok(LCursorIcon(CursorIcon::Default)),
                "dnd_ask" => Ok(LCursorIcon(CursorIcon::DndAsk)),
                "e_resize" => Ok(LCursorIcon(CursorIcon::EResize)),
                "ew_resize" => Ok(LCursorIcon(CursorIcon::EwResize)),
                "grab" => Ok(LCursorIcon(CursorIcon::Grab)),
                "grabbing" => Ok(LCursorIcon(CursorIcon::Grabbing)),
                "help" => Ok(LCursorIcon(CursorIcon::Help)),
                "move" => Ok(LCursorIcon(CursorIcon::Move)),
                "n_resize" => Ok(LCursorIcon(CursorIcon::NResize)),
                "ne_resize" => Ok(LCursorIcon(CursorIcon::NeResize)),
                "nesw_resize" => Ok(LCursorIcon(CursorIcon::NeswResize)),
                "no_drop" => Ok(LCursorIcon(CursorIcon::NoDrop)),
                "not_allowed" => Ok(LCursorIcon(CursorIcon::NotAllowed)),
                "ns_resize" => Ok(LCursorIcon(CursorIcon::NsResize)),
                "nw_resize" => Ok(LCursorIcon(CursorIcon::NwResize)),
                "nwse_resize" => Ok(LCursorIcon(CursorIcon::NwseResize)),
                "pointer" => Ok(LCursorIcon(CursorIcon::Pointer)),
                "progress" => Ok(LCursorIcon(CursorIcon::Progress)),
                "row_resize" => Ok(LCursorIcon(CursorIcon::RowResize)),
                "s_resize" => Ok(LCursorIcon(CursorIcon::SResize)),
                "se_resize" => Ok(LCursorIcon(CursorIcon::SeResize)),
                "sw_resize" => Ok(LCursorIcon(CursorIcon::SwResize)),
                "text" => Ok(LCursorIcon(CursorIcon::Text)),
                "vertical_text" => Ok(LCursorIcon(CursorIcon::VerticalText)),
                "w_resize" => Ok(LCursorIcon(CursorIcon::WResize)),
                "wait" => Ok(LCursorIcon(CursorIcon::Wait)),
                "zoom_in" => Ok(LCursorIcon(CursorIcon::ZoomIn)),
                "zoom_out" => Ok(LCursorIcon(CursorIcon::ZoomOut)),
                _ => Err(LuaError::runtime(
                    "fullscreen type must be \"desktop\", \"true\" or \"windowed\"",
                )),
            },
            _ => Err(LuaError::runtime(
                "fullscreen type must be \"desktop\", \"true\" or \"windowed\"",
            )),
        }
    }
}

pub struct LWindowMode(pub WindowMode);

impl FromLua for LWindowMode {
    fn from_lua(value: Value, _lua: &Lua) -> LuaResult<Self> {
        let table = match value {
            Value::Nil => return Ok(LWindowMode(WindowMode::default())),
            Value::Table(table) => table,
            other => return Err(conversion_error(&other, "WindowMode")),
        };
        let mut window_mode = WindowMode::default();

        if let Some(width) = table.get::<Option<f32>>("width")? {
            window_mode = window_mode.dimensions(width, window_mode.height);
        }
        if let Some(height) = table.get::<Option<f32>>("height")? {
            window_mode = window_mode.dimensions(window_mode.width, height);
        }

        if let Some(maximized) = table.get::<Option<bool>>("maximized")? {
            window_mode = window_mode.maximized(maximized);
        }

        if let Some(fullscreen_type) = table.get::<Option<LFullscreenType>>("fullscreen_type")? {
            window_mode = window_mode.fullscreen_type(fullscreen_type.0);
        }

        if let Some(borderless) = table.get::<Option<bool>>("borderless")? {
            window_mode = window_mode.borderless(borderless);
        }

        if let Some(transparent) = table.get::<Option<bool>>("transparent")? {
            window_mode = window_mode.transparent(transparent);
        }

        if let Some(min_width) = table.get::<Option<f32>>("min_width")? {
            window_mode = window_mode.min_dimensions(min_width, window_mode.min_height);
        }

        if let Some(min_height) = table.get::<Option<f32>>("min_height")? {
            window_mode = window_mode.min_dimensions(window_mode.min_width, min_height);
        }

        if let Some(max_width) = table.get::<Option<f32>>("max_width")? {
            window_mode = window_mode.max_dimensions(max_width, window_mode.max_height);
        }

        if let Some(max_height) = table.get::<Option<f32>>("max_height")? {
            window_mode = window_mode.max_dimensions(window_mode.max_width, max_height);
        }

        if let Some(resizable) = table.get::<Option<bool>>("resizable")? {
            window_mode = window_mode.resizable(resizable);
        }

        if let Some(visible) = table.get::<Option<bool>>("visible")? {
            window_mode = window_mode.visible(visible);
        }

        if let Some(resize_on_scale_factor_change) =
            table.get::<Option<bool>>("resize_on_scale_factor_change")?
        {
            window_mode = window_mode.resize_on_scale_factor_change(resize_on_scale_factor_change);
        }

        if let Some(logical_size) = table.get::<Option<LVec2>>("logical_size")? {
            window_mode.logical_size = Some(ggez::winit::dpi::LogicalSize {
                width: logical_size.0.x,
                height: logical_size.0.y,
            });
        }

        Ok(LWindowMode(window_mode))
    }
}
