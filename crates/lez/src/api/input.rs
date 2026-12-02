//! `ctx.keyboard` and `ctx.mouse` (touch and motion are added here as they're bound).

use ggez::Context;
use ggez::glam::Vec2;
use ggez::input::mouse::{set_cursor_grabbed, set_cursor_hidden, set_cursor_type, set_position};
use ggez::winit::keyboard::PhysicalKey;
use mlua::{UserData, UserDataFields, UserDataMethods};

use super::context::{ContextHandle, add_namespace};
use crate::error::GameResultExt;
use crate::values::{LCursorIcon, key_code, mouse_button};

/// The `ctx.keyboard` namespace. Keys are physical keys named by winit `KeyCode` variant
/// (`"KeyA"`, `"Space"`, `"ArrowLeft"`, ...), so they don't depend on the keyboard layout.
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
        methods.add_method("set_visible", |_lua, this, visible: bool| {
            // ggez's setter takes "hidden", the opposite of "visible".
            this.0.with_mut(|ctx| set_cursor_hidden(ctx, !visible))
        });
        methods.add_method("set_grabbed", |_lua, this, grabbed: bool| {
            this.0
                .with_mut(|ctx| set_cursor_grabbed(ctx, grabbed))?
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

/// Adds the `ctx.keyboard` and `ctx.mouse` fields.
pub(crate) fn add_context_fields(fields: &mut impl UserDataFields<Context>) {
    add_namespace(fields, "keyboard", KeyboardApi);
    add_namespace(fields, "mouse", MouseApi);
}
