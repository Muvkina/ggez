//! `ctx.window`: the game window.

use ggez::Context;
use ggez::winit::dpi::PhysicalPosition;
use mlua::{Table, UserData, UserDataFields, UserDataMethods};

use super::context::{ContextHandle, add_namespace};
use crate::error::GameResultExt;
use crate::values::{LBool, LFullscreenType, LRect, merge_window_mode};

/// The `ctx.window` namespace. Sizes and positions are in physical pixels.
pub(crate) struct WindowApi(ContextHandle);

impl UserData for WindowApi {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // Size of the drawable area: `local width, height = ...`.
        methods.add_method("drawable_size", |_lua, this, ()| {
            this.0.with(|ctx| ctx.gfx.drawable_size())
        });
        // The part of the drawable nothing covers (notch, home indicator, system bars), as a
        // `ggez.Rect` in drawable pixels; the whole drawable on desktop.
        methods.add_method("safe_area", |_lua, this, ()| {
            this.0.with(|ctx| LRect(ctx.gfx.safe_area()))
        });
        // Size of the whole window, including borders and title bar.
        methods.add_method("size", |_lua, this, ()| this.0.with(|ctx| ctx.gfx.size()));
        methods.add_method("set_title", |_lua, this, title: String| {
            this.0.with(|ctx| ctx.gfx.set_window_title(&title))
        });
        methods.add_method("set_resizable", |_lua, this, resizable: LBool| {
            this.0
                .with_mut(|ctx| ctx.gfx.set_resizable(resizable.0))?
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
        methods.add_method(
            "set_drawable_size",
            |_lua, this, (width, height): (f32, f32)| {
                this.0
                    .with_mut(|ctx| ctx.gfx.set_drawable_size(width, height))?
                    .lua()
            },
        );
        // Paths are inside the resource filesystem, e.g. "/icon.png".
        methods.add_method("set_icon", |_lua, this, path: String| {
            this.0
                .with_mut(|ctx| ctx.gfx.set_window_icon(&ctx.fs, path))?
                .lua()
        });
        // A partial `WindowMode` table: only the fields given change.
        methods.add_method("set_mode", |_lua, this, mode_table: Table| {
            this.0.with_mut(|ctx| {
                let window_mode = merge_window_mode(&mode_table, *ctx.gfx.window_mode())?;
                ctx.gfx.set_mode(window_mode).lua()
            })?
        });
        // Position of the window's outer frame: `local x, y = ...`.
        methods.add_method("position", |_lua, this, ()| {
            let position = this.0.with(|ctx| ctx.gfx.window_position())?.lua()?;
            Ok((position.x, position.y))
        });
        // Physical pixels, matching `position()`, so `set_position(window:position())` is a no-op.
        methods.add_method("set_position", |_lua, this, (x, y): (i32, i32)| {
            this.0
                .with(|ctx| ctx.gfx.set_window_position(PhysicalPosition::new(x, y)))?
                .lua()
        });
        // The current monitor's video modes as `{ { width = ..., height = ... }, ... }`.
        methods.add_method("supported_resolutions", |lua, this, ()| {
            let resolutions: Vec<(u32, u32)> = this.0.with(|ctx| {
                ctx.gfx
                    .supported_resolutions()
                    .map(|resolution| (resolution.width, resolution.height))
                    .collect()
            })?;
            let resolution_tables = lua.create_table()?;
            for (width, height) in resolutions {
                let resolution_table = lua.create_table()?;
                resolution_table.set("width", width)?;
                resolution_table.set("height", height)?;
                resolution_tables.push(resolution_table)?;
            }
            Ok(resolution_tables)
        });
    }
}

/// Adds the `ctx.window` field.
pub(crate) fn add_context_fields(fields: &mut impl UserDataFields<Context>) {
    add_namespace(fields, "window", WindowApi);
}
