//! `ctx.keyboard`, `ctx.mouse`, `ctx.touch` and `ctx.motion`.

use ggez::Context;
use ggez::glam::Vec2;
use ggez::input::mouse::{
    cursor_grabbed, set_cursor_grabbed, set_cursor_hidden, set_cursor_type, set_position,
};
use ggez::winit::keyboard::PhysicalKey;
use mlua::{LuaSerdeExt, UserData, UserDataFields, UserDataMethods};

use super::context::{ContextHandle, add_namespace};
use crate::error::GameResultExt;
use crate::values::{
    LBool, LCursorIcon, key_code, logical_key, modifier, motion_sample_table, mouse_button,
    touch_list, touch_table,
};

/// The `ctx.keyboard` namespace. Keys are physical keys named by winit `KeyCode` variant
/// (`"KeyA"`, `"Space"`, `"ArrowLeft"`, ...), so they don't depend on the keyboard layout. The
/// `is_logical_*` methods take logical keys instead (see `values::logical_key`): what the key
/// types with the current layout, for shortcuts like "the key labeled Z".
pub(crate) struct KeyboardApi(ContextHandle);

impl UserData for KeyboardApi {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        methods.add_method("is_down", |lua, this, key_name: String| {
            let physical_key = PhysicalKey::Code(key_code(lua, key_name)?);
            this.0
                .with(|ctx| ctx.keyboard.is_physical_key_pressed(&physical_key))
        });
        methods.add_method("is_just_pressed", |lua, this, key_name: String| {
            let physical_key = PhysicalKey::Code(key_code(lua, key_name)?);
            this.0
                .with(|ctx| ctx.keyboard.is_physical_key_just_pressed(&physical_key))
        });
        methods.add_method("is_just_released", |lua, this, key_name: String| {
            let physical_key = PhysicalKey::Code(key_code(lua, key_name)?);
            this.0
                .with(|ctx| ctx.keyboard.is_physical_key_just_released(&physical_key))
        });
        methods.add_method("is_logical_down", |lua, this, key_name: String| {
            let key = logical_key(lua, &key_name)?;
            this.0.with(|ctx| ctx.keyboard.is_logical_key_pressed(&key))
        });
        methods.add_method("is_logical_just_pressed", |lua, this, key_name: String| {
            let key = logical_key(lua, &key_name)?;
            this.0
                .with(|ctx| ctx.keyboard.is_logical_key_just_pressed(&key))
        });
        methods.add_method("is_logical_just_released", |lua, this, key_name: String| {
            let key = logical_key(lua, &key_name)?;
            this.0
                .with(|ctx| ctx.keyboard.is_logical_key_just_released(&key))
        });
        // Whether the last key press was the OS repeating a held key.
        methods.add_method("is_repeated", |_lua, this, ()| {
            this.0.with(|ctx| ctx.keyboard.is_key_repeated())
        });
        // "Shift", "Control", "Alt" or "Meta" (Command on macOS, the Windows key elsewhere).
        methods.add_method("is_modifier_down", |_lua, this, modifier_name: String| {
            let modifier_flag = modifier(&modifier_name)?;
            this.0
                .with(|ctx| ctx.keyboard.active_modifiers.contains(modifier_flag))
        });
    }
}

/// The `ctx.mouse` namespace. Buttons are `"Left"`, `"Right"`, `"Middle"`, `"Back"`, `"Forward"`.
pub(crate) struct MouseApi(ContextHandle);

impl UserData for MouseApi {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // Returns two numbers (`local x, y = ctx.mouse:position()`), not a table.
        methods.add_method("position", |_lua, this, ()| {
            this.0.with(|ctx| {
                let position = ctx.mouse.position();
                (position.x, position.y)
            })
        });
        // Movement since the last frame: `local dx, dy = ctx.mouse:delta()`.
        methods.add_method("delta", |_lua, this, ()| {
            this.0.with(|ctx| {
                let delta = ctx.mouse.delta();
                (delta.x, delta.y)
            })
        });
        // Raw movement since the last frame: `local dx, dy = ctx.mouse:delta()`.
        methods.add_method("raw_delta", |_lua, this, ()| {
            this.0.with(|ctx| {
                let delta = ctx.mouse.raw_delta();
                (delta.x, delta.y)
            })
        });
        methods.add_method("is_visible", |_lua, this, ()| {
            this.0.with(|ctx| !ctx.mouse.cursor_hidden())
        });
        methods.add_method("is_grabbed", |_lua, this, ()| this.0.with(cursor_grabbed));
        // The cursor's winit `CursorIcon` name, e.g. "Default".
        methods.add_method("cursor", |lua, this, ()| {
            let cursor_icon = this.0.with(|ctx| ctx.mouse.cursor_type())?;
            lua.to_value(&cursor_icon)
        });
        methods.add_method("is_down", |lua, this, button_name: String| {
            let button = mouse_button(lua, button_name)?;
            this.0.with(|ctx| ctx.mouse.button_pressed(button))
        });
        methods.add_method("is_just_pressed", |lua, this, button_name: String| {
            let button = mouse_button(lua, button_name)?;
            this.0.with(|ctx| ctx.mouse.button_just_pressed(button))
        });
        methods.add_method("is_just_released", |lua, this, button_name: String| {
            let button = mouse_button(lua, button_name)?;
            this.0.with(|ctx| ctx.mouse.button_just_released(button))
        });
        methods.add_method("set_visible", |_lua, this, visible: LBool| {
            // ggez's setter takes "hidden", the opposite of "visible".
            this.0.with_mut(|ctx| set_cursor_hidden(ctx, !visible.0))
        });
        methods.add_method("set_grabbed", |_lua, this, grabbed: LBool| {
            this.0
                .with_mut(|ctx| set_cursor_grabbed(ctx, grabbed.0))?
                .lua()
        });
        methods.add_method("set_cursor", |_lua, this, cursor_icon: LCursorIcon| {
            this.0.with_mut(|ctx| set_cursor_type(ctx, cursor_icon.0))
        });
        methods.add_method("set_position", |_lua, this, (x, y): (f32, f32)| {
            this.0
                .with_mut(|ctx| set_position(ctx, Vec2::new(x, y)))?
                .lua()
        });
    }
}

/// The `ctx.touch` namespace: fingers and styluses on the screen, as touch tables (see
/// `values::touch_table`).
pub(crate) struct TouchApi(ContextHandle);

impl UserData for TouchApi {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        methods.add_method("touches", |lua, this, ()| {
            this.0.with(|ctx| touch_list(lua, ctx.touch.touches()))?
        });
        // `nil` when no touch with this id is down.
        methods.add_method("get", |lua, this, id: u64| {
            this.0.with(|ctx| {
                ctx.touch
                    .touch(id)
                    .map(|touch| touch_table(lua, touch))
                    .transpose()
            })?
        });
        methods.add_method("count", |_lua, this, ()| {
            this.0.with(|ctx| ctx.touch.count())
        });
        methods.add_method("just_started", |lua, this, ()| {
            this.0
                .with(|ctx| touch_list(lua, ctx.touch.just_started()))?
        });
        methods.add_method("just_ended", |lua, this, ()| {
            this.0.with(|ctx| touch_list(lua, ctx.touch.just_ended()))?
        });
        methods.add_method("emulates_mouse", |_lua, this, ()| {
            this.0.with(|ctx| ctx.touch.emulates_mouse())
        });
        methods.add_method("set_emulates_mouse", |_lua, this, emulates_mouse: LBool| {
            this.0
                .with_mut(|ctx| ctx.touch.set_emulates_mouse(emulates_mouse.0))
        });
    }
}

/// The `ctx.motion` namespace: the device's gyroscope and accelerometer (see
/// `values::motion_sample_table`).
pub(crate) struct MotionApi(ContextHandle);

impl UserData for MotionApi {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        methods.add_method("available", |_lua, this, ()| {
            this.0.with(|ctx| ctx.motion.available())
        });
        // `nil` when there's no sample (desktop, or no sensors).
        methods.add_method("sample", |lua, this, ()| {
            this.0.with(|ctx| {
                ctx.motion
                    .sample()
                    .map(|sample| motion_sample_table(lua, &sample))
                    .transpose()
            })?
        });
    }
}

/// Adds the `ctx.keyboard`, `ctx.mouse`, `ctx.touch` and `ctx.motion` fields.
pub(crate) fn add_context_fields(fields: &mut impl UserDataFields<Context>) {
    add_namespace(fields, "keyboard", KeyboardApi);
    add_namespace(fields, "mouse", MouseApi);
    add_namespace(fields, "touch", TouchApi);
    add_namespace(fields, "motion", MotionApi);
}
