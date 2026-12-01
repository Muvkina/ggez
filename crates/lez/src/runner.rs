use ggez::input::keyboard::KeyInput;
use ggez::winit::keyboard::PhysicalKey;
use ggez::{Context, GameResult, event::EventHandler};
use mlua::{Function, IntoLuaMulti, Lua, LuaSerdeExt, MultiValue, Value};

use crate::convert::game_err;

pub struct LuaGame {
    pub lua: Lua,
}

impl LuaGame {
    pub fn call_hook(
        &self,
        ctx: &mut Context,
        hook_name: &str,
        hook_args: impl IntoLuaMulti,
    ) -> GameResult {
        let hook_function = self
            .lua
            .globals()
            .get::<Option<Function>>(hook_name)
            .map_err(game_err)?;
        let Some(hook_function) = hook_function else {
            return Ok(()); // hook not defined -> no-op
        };
        let extra_args = hook_args.into_lua_multi(&self.lua).map_err(game_err)?;
        self.lua
            .scope(|scope| {
                let ctx_userdata = scope.create_any_userdata_ref_mut(ctx)?;
                // call as hook(ctx, ...extra_args)
                let mut all_args = MultiValue::new();
                all_args.push_back(Value::UserData(ctx_userdata));
                all_args.extend(extra_args);
                hook_function.call::<()>(all_args)
            })
            .map_err(game_err)
    }
}

impl EventHandler for LuaGame {
    fn update(&mut self, ctx: &mut Context) -> GameResult {
        self.call_hook(ctx, "update", ())
    }

    fn draw(&mut self, ctx: &mut Context) -> GameResult {
        self.call_hook(ctx, "draw", ())
    }

    fn key_down_event(&mut self, ctx: &mut Context, input: KeyInput, repeated: bool) -> GameResult {
        let key_name = match input.event.physical_key {
            PhysicalKey::Code(key_code) => self.lua.to_value(&key_code).map_err(game_err)?,
            _ => Value::Nil,
        };
        self.call_hook(ctx, "key_down_event", (key_name, repeated))
    }
}
