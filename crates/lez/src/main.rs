//! Entry window for lez
use ggez::{ContextBuilder, GameResult, event};
use lez::{context::register_context, convert::game_err, register, runner::LuaGame};
use mlua::Lua;

pub fn main() -> GameResult {
    // Window + resources. Scripts and assets live in ./resources (or a zip).
    let (mut ctx, event_loop) = ContextBuilder::new("lez", "lez")
        .add_resource_path("./resources")
        .build()?;

    // Lua state with all the userdata types and globals registered.
    let lua = Lua::new();
    register(&lua).map_err(game_err)?;

    // Read main.lua through ggez's filesystem so zips and resource paths work.
    let script_source = ctx.fs.read_to_string("/main.luau")?;
    lua.load(&script_source)
        .set_name("main.luau") // shows up in error tracebacks
        .exec()
        .map_err(game_err)?;

    let game = LuaGame { lua };
    game.call_hook(&mut ctx, "setup", ())?; // one-time setup hook

    event::run(ctx, event_loop, game) // never returns until the window closes
}
