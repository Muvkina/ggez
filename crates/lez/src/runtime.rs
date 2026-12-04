//! `LuaGame`: the ggez `EventHandler` that forwards events to the script's hook functions.
//!
//! Hooks are optional global Lua functions named like ggez's `EventHandler` methods
//! (`update`, `draw`, `key_down_event`, ...). Each receives ctx first. A hook the script
//! doesn't define is skipped.

use ggez::event::{ErrorOrigin, EventHandler};
use ggez::input::gamepad::GamepadId;
use ggez::input::gamepad::gilrs::{Axis as GamepadAxis, Button as GamepadButton};
use ggez::input::keyboard::KeyInput;
use ggez::input::mouse::MouseButton;
use ggez::input::touch::Touch;
use ggez::winit::keyboard::PhysicalKey;
use ggez::{Context, GameError, GameResult};
use mlua::{FromLuaMulti, Function, IntoLuaMulti, Lua, LuaSerdeExt, MultiValue, Value};

use crate::error::{describe_error, game_err};
use crate::values::{gamepad_axis_name, gamepad_button_name, logical_key_name, touch_table};

/// Runs a loaded script: each ggez event calls the global Lua function of the same name.
pub struct LuaGame {
    /// The Lua state, with the API registered and the script already executed.
    pub lua: Lua,
}

impl LuaGame {
    /// Calls the global hook `hook_name` as `hook(ctx, ...hook_args)`. A missing hook is a no-op.
    ///
    /// `ctx` is lent to Lua only for the duration of the call (`lua.scope`), so a script can't
    /// keep it around after the hook returns.
    ///
    /// # Errors
    ///
    /// Returns the Lua error, converted to a `GameError`, if the hook raises one.
    pub fn call_hook(
        &self,
        ctx: &mut Context,
        hook_name: &str,
        hook_args: impl IntoLuaMulti,
    ) -> GameResult {
        self.call_hook_returning::<()>(ctx, hook_name, hook_args)
            .map(|_| ())
    }

    /// Like [`LuaGame::call_hook`], but returns the hook's return value, or `None` when the
    /// script doesn't define the hook.
    ///
    /// # Errors
    ///
    /// Returns the Lua error, converted to a `GameError`, if the hook raises one or its return
    /// value can't be converted to `ReturnValue`.
    pub fn call_hook_returning<ReturnValue: FromLuaMulti>(
        &self,
        ctx: &mut Context,
        hook_name: &str,
        hook_args: impl IntoLuaMulti,
    ) -> GameResult<Option<ReturnValue>> {
        let hook_function = self
            .lua
            .globals()
            .get::<Option<Function>>(hook_name)
            .map_err(game_err)?;
        let Some(hook_function) = hook_function else {
            return Ok(None);
        };
        let extra_args = hook_args.into_lua_multi(&self.lua).map_err(game_err)?;
        self.lua
            .scope(|scope| {
                let ctx_userdata = scope.create_any_userdata_ref_mut(ctx)?;
                let mut all_args = MultiValue::new();
                all_args.push_back(Value::UserData(ctx_userdata));
                all_args.extend(extra_args);
                hook_function.call::<ReturnValue>(all_args)
            })
            .map(Some)
            .map_err(game_err)
    }

    /// A physical key as its winit `KeyCode` name (`"KeyA"`), or `nil` for keys winit can't
    /// identify.
    fn key_name(&self, physical_key: PhysicalKey) -> GameResult<Value> {
        match physical_key {
            PhysicalKey::Code(key_code) => self.lua.to_value(&key_code).map_err(game_err),
            // `PhysicalKey::Unidentified`: the platform's raw scancode has no portable name.
            _ => Ok(Value::Nil),
        }
    }

    /// A mouse button as its name: `"Left"`, `"Right"`, `"Middle"`, `"Back"`, `"Forward"`, or
    /// `"Button6"` to `"Button32"` for extra buttons (winit 0.31 names every button).
    fn mouse_button_name(&self, button: MouseButton) -> GameResult<Value> {
        self.lua.to_value(&button).map_err(game_err)
    }
}

/// The printable text a key press produced (layout- and shift-aware), with control characters
/// such as Enter, Backspace and Tab removed; scripts handle those through key events.
/// `None` if nothing printable was typed.
fn printable_text(input: &KeyInput) -> Option<String> {
    let text: String = input
        .event
        .text
        .as_deref()?
        .chars()
        .filter(|character| !character.is_control())
        .collect();
    (!text.is_empty()).then_some(text)
}

/// The Lua hook name for an error origin, e.g. `KeyDownEvent` -> `key_down_event`.
fn hook_name_for(origin: ErrorOrigin) -> String {
    let mut hook_name = String::new();
    for character in format!("{origin:?}").chars() {
        if character.is_ascii_uppercase() && !hook_name.is_empty() {
            hook_name.push('_');
        }
        hook_name.push(character.to_ascii_lowercase());
    }
    hook_name
}

impl EventHandler for LuaGame {
    fn update(&mut self, ctx: &mut Context) -> GameResult {
        self.call_hook(ctx, "update", ())
    }

    fn draw(&mut self, ctx: &mut Context) -> GameResult {
        self.call_hook(ctx, "draw", ())
    }

    // Overriding this also turns off ggez's default "Escape quits the game": in lez the
    // script decides, e.g. with `ctx:request_quit()` (games often use Escape for menus).
    fn key_down_event(&mut self, ctx: &mut Context, input: KeyInput, repeated: bool) -> GameResult {
        let key_name = self.key_name(input.event.physical_key)?;
        let logical_name =
            logical_key_name(&self.lua, &input.event.logical_key).map_err(game_err)?;
        self.call_hook(ctx, "key_down_event", (key_name, repeated, logical_name))?;
        // Not a ggez hook: typed text for text fields, derived from the same key press.
        if let Some(text) = printable_text(&input) {
            self.call_hook(ctx, "text_input_event", text)?;
        }
        Ok(())
    }

    fn key_up_event(&mut self, ctx: &mut Context, input: KeyInput) -> GameResult {
        let key_name = self.key_name(input.event.physical_key)?;
        let logical_name =
            logical_key_name(&self.lua, &input.event.logical_key).map_err(game_err)?;
        self.call_hook(ctx, "key_up_event", (key_name, logical_name))
    }

    fn gamepad_button_down_event(
        &mut self,
        ctx: &mut Context,
        button: GamepadButton,
        id: GamepadId,
    ) -> GameResult {
        self.call_hook(
            ctx,
            "gamepad_button_down_event",
            (gamepad_button_name(button), id.index()),
        )
    }

    fn gamepad_button_up_event(
        &mut self,
        ctx: &mut Context,
        button: GamepadButton,
        id: GamepadId,
    ) -> GameResult {
        self.call_hook(
            ctx,
            "gamepad_button_up_event",
            (gamepad_button_name(button), id.index()),
        )
    }

    fn gamepad_axis_event(
        &mut self,
        ctx: &mut Context,
        axis: GamepadAxis,
        value: f32,
        id: GamepadId,
    ) -> GameResult {
        self.call_hook(
            ctx,
            "gamepad_axis_event",
            (gamepad_axis_name(axis), value, id.index()),
        )
    }

    fn touch_event(&mut self, ctx: &mut Context, touch: &Touch) -> GameResult {
        let touch = touch_table(&self.lua, touch).map_err(game_err)?;
        self.call_hook(ctx, "touch_event", touch)
    }

    fn hover_event(
        &mut self,
        ctx: &mut Context,
        x: f32,
        y: f32,
        altitude: Option<f32>,
        azimuth: Option<f32>,
    ) -> GameResult {
        self.call_hook(ctx, "hover_event", (x, y, altitude, azimuth))
    }

    fn mouse_button_down_event(
        &mut self,
        ctx: &mut Context,
        button: MouseButton,
        x: f32,
        y: f32,
    ) -> GameResult {
        let button_name = self.mouse_button_name(button)?;
        self.call_hook(ctx, "mouse_button_down_event", (button_name, x, y))
    }

    fn mouse_button_up_event(
        &mut self,
        ctx: &mut Context,
        button: MouseButton,
        x: f32,
        y: f32,
    ) -> GameResult {
        let button_name = self.mouse_button_name(button)?;
        self.call_hook(ctx, "mouse_button_up_event", (button_name, x, y))
    }

    fn mouse_motion_event(
        &mut self,
        ctx: &mut Context,
        x: f32,
        y: f32,
        delta_x: f32,
        delta_y: f32,
    ) -> GameResult {
        self.call_hook(ctx, "mouse_motion_event", (x, y, delta_x, delta_y))
    }

    fn raw_mouse_motion_event(
        &mut self,
        ctx: &mut Context,
        delta_x: f64,
        delta_y: f64,
    ) -> GameResult {
        self.call_hook(ctx, "raw_mouse_motion_event", (delta_x, delta_y))
    }

    fn mouse_wheel_event(&mut self, ctx: &mut Context, x: f32, y: f32) -> GameResult {
        self.call_hook(ctx, "mouse_wheel_event", (x, y))
    }

    fn mouse_enter_or_leave(&mut self, ctx: &mut Context, entered: bool) -> GameResult {
        self.call_hook(ctx, "mouse_enter_or_leave", entered)
    }

    fn resize_event(&mut self, ctx: &mut Context, width: f32, height: f32) -> GameResult {
        self.call_hook(ctx, "resize_event", (width, height))
    }

    fn focus_event(&mut self, ctx: &mut Context, gained: bool) -> GameResult {
        self.call_hook(ctx, "focus_event", gained)
    }

    fn suspend_event(&mut self, ctx: &mut Context) -> GameResult {
        self.call_hook(ctx, "suspend_event", ())
    }

    fn resume_event(&mut self, ctx: &mut Context) -> GameResult {
        self.call_hook(ctx, "resume_event", ())
    }

    // The hook returns `true` to cancel quitting; a missing hook or `nil` means quit.
    fn quit_event(&mut self, ctx: &mut Context) -> GameResult<bool> {
        let cancel_quit = self.call_hook_returning::<Option<bool>>(ctx, "quit_event", ())?;
        Ok(cancel_quit.flatten().unwrap_or(false))
    }

    // Prints Lua errors readably (ggez's own print above it is a single `{:?}` line), then
    // ends the game as ggez's default does.
    fn on_error(&mut self, _ctx: &mut Context, origin: ErrorOrigin, error: GameError) -> bool {
        eprintln!(
            "\nLua error in {}:\n{}",
            hook_name_for(origin),
            describe_error(&error)
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_origins_map_to_hook_names() {
        assert_eq!(hook_name_for(ErrorOrigin::Update), "update");
        assert_eq!(hook_name_for(ErrorOrigin::KeyDownEvent), "key_down_event");
        assert_eq!(
            hook_name_for(ErrorOrigin::MouseEnterOrLeave),
            "mouse_enter_or_leave"
        );
    }
}
