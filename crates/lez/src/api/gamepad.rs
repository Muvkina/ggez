//! `ctx.gamepad`: connected gamepads, their buttons and axes.
//!
//! Gamepads are identified by number (ggez's `GamepadId::index`), stable while a gamepad stays
//! connected. Buttons and axes use gilrs's names (`"South"`, `"DPadUp"`, `"LeftStickX"`). A
//! number that isn't connected (any more) reads as nothing pressed and every axis at 0, since
//! gamepads come and go while a game runs.

use ggez::Context;
use ggez::input::gamepad::Gamepad;
use mlua::{UserData, UserDataFields, UserDataMethods};

use super::context::{ContextHandle, add_namespace};
use crate::values::{gamepad_axis, gamepad_button};

/// The `ctx.gamepad` namespace.
pub(crate) struct GamepadApi(ContextHandle);

/// Calls `read` with the connected gamepad numbered `index`, or returns `default`.
fn with_gamepad<Result>(
    ctx: &Context,
    index: usize,
    default: Result,
    read: impl FnOnce(&Gamepad<'_>) -> Result,
) -> Result {
    // A handful of gamepads at most, so a search is simpler than keeping a map in sync.
    ctx.gamepad
        .gamepads()
        .find(|(id, _)| id.index() == index)
        .map_or(default, |(_, gamepad)| read(&gamepad))
}

impl UserData for GamepadApi {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // The numbers of the connected gamepads.
        methods.add_method("list", |_lua, this, ()| {
            this.0.with(|ctx| {
                ctx.gamepad
                    .gamepads()
                    .map(|(id, _)| id.index())
                    .collect::<Vec<_>>()
            })
        });
        // The gamepad's name, or nil if it isn't connected.
        methods.add_method("name", |_lua, this, index: usize| {
            this.0.with(|ctx| {
                with_gamepad(ctx, index, None, |gamepad| Some(gamepad.name().to_string()))
            })
        });
        methods.add_method(
            "is_down",
            |_lua, this, (index, button_name): (usize, String)| {
                let button = gamepad_button(&button_name)?;
                this.0.with(|ctx| {
                    with_gamepad(ctx, index, false, |gamepad| gamepad.is_pressed(button))
                })
            },
        );
        // -1 to 1 (sticks: right and up are positive; triggers: 0 to 1).
        methods.add_method("axis", |_lua, this, (index, axis_name): (usize, String)| {
            let axis = gamepad_axis(&axis_name)?;
            this.0
                .with(|ctx| with_gamepad(ctx, index, 0.0, |gamepad| gamepad.value(axis)))
        });
    }
}

/// Adds the `ctx.gamepad` field.
pub(crate) fn add_context_fields(fields: &mut impl UserDataFields<Context>) {
    add_namespace(fields, "gamepad", GamepadApi);
}
