//! Entry window for lez
use std::path::{Path, PathBuf};

use ggez::{ContextBuilder, GameError, GameResult, event};
use lez::{
    error::{describe_error, game_err},
    register,
    require::chunk_name_for,
    runtime::LuaGame,
};
use mlua::Lua;

/// Project used when no folder is given on the command line.
/// `CARGO_MANIFEST_DIR` is baked in at compile time, so this works from any working directory.
const DEFAULT_PROJECT_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/hello");

/// The script every project starts from, as a path in ggez's filesystem.
const MAIN_SCRIPT_PATH: &str = "/main.luau";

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

    // Window + resources. The project folder is mounted (read-only) as the resource root, so
    // scripts load assets with paths like "/dragon1.png". The id picks the save folder that
    // `ctx.fs` writes to, so each project gets its own.
    let (mut ctx, event_loop) = ContextBuilder::new(&project_id(&project_dir), "lez")
        .add_resource_path(project_dir)
        .build()?;

    // Lua state with all the userdata types and globals registered.
    let lua = Lua::new();
    register(&lua, &ctx.fs).map_err(game_err)?;

    // Read main.luau through ggez's filesystem so zips and resource paths work.
    let script_source = ctx.fs.read_to_string(MAIN_SCRIPT_PATH)?;
    lua.load(&script_source)
        // "@/main.luau": tracebacks show the path, and `require` resolves relative to it.
        .set_name(chunk_name_for(MAIN_SCRIPT_PATH))
        .exec()
        .map_err(game_err)?;

    let game = LuaGame { lua };
    game.call_hook(&mut ctx, "setup", ())?; // one-time setup hook

    event::run(ctx, event_loop, game) // never returns until the window closes
}

/// The ggez game id for a project: `lez-` plus the project folder's name, e.g. `lez-audio`.
/// ggez uses the id as the save folder's name, so projects don't share saves. The prefix keeps
/// it from colliding with other apps' folders (on Linux the id alone is the folder name).
///
/// The id also names ggez's config folder (ggez reads `/conf.toml` from the searched folders,
/// so a file left in the old shared `lez` folder no longer applies) and, on Linux, the
/// X11/Wayland app id, so each project shows up as its own application. That's intended: each
/// project is a separate game, and exported games will have their own ids anyway.
///
/// Later `conf.luau` can set an explicit id; two projects in folders with the same name share
/// saves until then.
fn project_id(project_dir: &Path) -> String {
    // `canonicalize` turns "." or "../game" into a path whose last part is the real folder name.
    let folder_name = project_dir
        .canonicalize()
        .ok()
        .and_then(|full_path| {
            full_path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "project".to_owned());
    format!("lez-{folder_name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_ids_use_the_folder_name() {
        assert_eq!(project_id(Path::new(DEFAULT_PROJECT_DIR)), "lez-hello");
        let examples_dir = Path::new(DEFAULT_PROJECT_DIR).join("..");
        assert_eq!(project_id(&examples_dir), "lez-examples");
    }
}
