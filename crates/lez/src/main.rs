//! Entry window for lez
use std::path::PathBuf;

use ggez::{ContextBuilder, GameError, GameResult, event};
use lez::{
    error::{describe_error, game_err},
    register,
    runtime::LuaGame,
};
use mlua::Lua;

/// Project used when no folder is given on the command line.
/// `CARGO_MANIFEST_DIR` is baked in at compile time, so this works from any working directory.
const DEFAULT_PROJECT_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/hello");

pub fn main() {
    // Errors before the event loop starts (missing project, script errors at load time or in
    // `setup`) are printed readably here instead of Rust's single-line `{:?}` output.
    if let Err(error) = run() {
        eprintln!("\nlez failed to start:\n{}", describe_error(&error));
        std::process::exit(1);
    }
}

/// Loads the project given on the command line (or the default one) and runs it.
fn run() -> GameResult {
    // Usage: `lez [project_folder]`. A project folder holds `main.luau` plus its assets.
    let project_dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_PROJECT_DIR));
    if !project_dir.join("main.luau").is_file() {
        return Err(GameError::ResourceLoadError(format!(
            "No main.luau found in project folder {}",
            project_dir.display()
        )));
    }

    // Window + resources. The project folder is mounted as the resource root, so scripts
    // load assets with paths like "/dragon1.png".
    let (mut ctx, event_loop) = ContextBuilder::new("lez", "lez")
        .add_resource_path(project_dir)
        .build()?;

    // Lua state with all the userdata types and globals registered.
    let lua = Lua::new();
    register(&lua).map_err(game_err)?;

    // Read main.luau through ggez's filesystem so zips and resource paths work.
    let script_source = ctx.fs.read_to_string("/main.luau")?;
    lua.load(&script_source)
        .set_name("main.luau") // shows up in error tracebacks
        .exec()
        .map_err(game_err)?;

    let game = LuaGame { lua };
    game.call_hook(&mut ctx, "setup", ())?; // one-time setup hook

    event::run(ctx, event_loop, game) // never returns until the window closes
}
