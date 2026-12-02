//! `ctx.window`: the game window.

use ggez::{Context, GameError, GameResult, conf::WindowMode, glam::Vec2, winit};
use mlua::{FromLua, Table, UserData, UserDataFields, UserDataMethods, Value};

use crate::{
    error::{GameResultExt, game_err},
    values::{LFullscreenType, LVec2, LWindowMode},
};

use super::context::{ContextHandle, add_namespace};

/// The `ctx.window` namespace.
pub(crate) struct WindowApi(ContextHandle);

impl UserData for WindowApi {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // Size of the drawable area in physical pixels: `local width, height = ...`.
        methods.add_method("drawable_size", |_lua, this, ()| {
            this.0.with(|ctx| ctx.gfx.drawable_size())
        });
        methods.add_method("size", |_lua, this, ()| this.0.with(|ctx| ctx.gfx.size()));
        methods.add_method("set_title", |_lua, this, title: String| {
            this.0.with(|ctx| ctx.gfx.set_window_title(&title))
        });
        methods.add_method("set_resizable", |_lua, this, resizable: bool| {
            this.0
                .with_mut(|ctx| ctx.gfx.set_resizable(resizable))?
                .lua()
        });
        methods.add_method(
            "set_fullscreen",
            |_lua, this, fullscreen: LFullscreenType| {
                this.0
                    .with_mut(|ctx| ctx.gfx.set_fullscreen(fullscreen.0))?
                    .lua()
            },
        );
        methods.add_method("set_drawable_size", |_lua, this, size: LVec2| {
            this.0
                .with_mut(|ctx| ctx.gfx.set_drawable_size(size.0.x, size.0.y))?
                .lua()
        });
        methods.add_method("set_icon", |_lua, this, path: String| {
            this.0
                .with_mut(|ctx| ctx.gfx.set_window_icon(&ctx.fs, path))?
                .lua()
        });
        methods.add_method("set_mode", |lua, this, mode: Value| {
            this.0
                .with_mut(|ctx| {
                    ctx.gfx
                        .set_mode(LWindowMode::from_lua(mode, lua).map_err(game_err)?.0)
                })?
                .lua()
        });
        methods.add_method("set_position", |_lua, this, size: LVec2| {
            this.0
                .with_mut(|ctx| {
                    ctx.gfx
                        .set_window_position(winit::dpi::LogicalPosition::new(size.0.x, size.0.y))
                })?
                .lua()
        });
        methods.add_method("position", |_lua, this, ()| {
            this.0
                .with(|ctx| {
                    if let Ok(position) = ctx.gfx.window_position() {
                        let result: GameResult<[i32; 2]> = Ok([position.x, position.y]);
                        return result;
                    } else {
                        return Err(GameError::WindowError(
                            "Couldnt get window position".to_string(),
                        ));
                    }
                })?
                .lua()
        });
        methods.add_method("supported_resolutions", |lua, this, ()| {
            this.0.with(|ctx| {
                lua.create_sequence_from(
                    ctx.gfx.supported_resolutions().map(|x| [x.width, x.height]),
                )
            })
        });
    }
}

/// Adds the `ctx.window` field.
pub(crate) fn add_context_fields(fields: &mut impl UserDataFields<Context>) {
    add_namespace(fields, "window", WindowApi);
}
