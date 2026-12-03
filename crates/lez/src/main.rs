//! Entry window for lez
use std::path::{Path, PathBuf};

use ggez::filesystem::Filesystem;
use ggez::{ContextBuilder, GameError, GameResult, event};
use lez::{
    conf::load_project_conf,
    error::{describe_error, game_err},
    register,
    require::{MAIN_SCRIPT_PATH, chunk_name_for},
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

/// Where a project's files come from: a folder, or a zip of one (`main.luau` at the zip's root).
/// A zip is how a project is shared, and how it ships inside mobile and web builds.
enum ProjectSource {
    Folder(PathBuf),
    Zip { path: PathBuf, bytes: Vec<u8> },
}

impl ProjectSource {
    fn open(path: PathBuf) -> GameResult<ProjectSource> {
        let is_zip = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"));
        if is_zip && path.is_file() {
            let bytes = std::fs::read(&path)?;
            Ok(ProjectSource::Zip { path, bytes })
        } else {
            Ok(ProjectSource::Folder(path))
        }
    }

    fn path(&self) -> &Path {
        match self {
            ProjectSource::Folder(path) | ProjectSource::Zip { path, .. } => path,
        }
    }

    /// Mounts the project as the first resource root of `filesystem`.
    fn mount(&self, filesystem: &Filesystem) -> GameResult {
        match self {
            ProjectSource::Folder(path) => {
                filesystem.mount_first(path, true);
                Ok(())
            }
            ProjectSource::Zip { bytes, .. } => {
                filesystem.add_zip_file(std::io::Cursor::new(bytes.clone()))
            }
        }
    }

    /// Adds the project's files to `builder` the same way `mount` does.
    fn add_to(self, builder: ContextBuilder) -> ContextBuilder {
        match self {
            ProjectSource::Folder(path) => builder.add_resource_path(path),
            ProjectSource::Zip { bytes, .. } => builder.add_zipfile_bytes(bytes),
        }
    }
}

/// Loads the project given on the command line (or the default one) and runs it.
fn run() -> GameResult {
    // Usage: `lez [project]`. A project is a folder holding `main.luau` plus its assets, or a
    // `.zip` of one.
    let project = ProjectSource::open(
        std::env::args()
            .nth(1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_PROJECT_DIR)),
    )?;

    // conf.luau has to be read before the window exists, so through a temporary ggez
    // filesystem with the project mounted the same way the real one will be.
    let conf_filesystem = Filesystem::new("lez", "lez", "resources", "resources.zip")?;
    project.mount(&conf_filesystem)?;
    if !conf_filesystem.is_resource_file(MAIN_SCRIPT_PATH) {
        return Err(GameError::ResourceLoadError(format!(
            "No main.luau found in {} (for a zip, it must be at the zip's root, not in a folder)",
            project.path().display()
        )));
    }
    let project_conf = load_project_conf(&conf_filesystem)?;
    let game_id = match project_conf.id {
        Some(conf_id) => format!("lez-{conf_id}"),
        None => project_id(project.path()),
    };

    // Window + resources. The project is mounted (read-only) as the resource root, so scripts
    // load assets with paths like "/dragon1.png". The id picks the save folder that `ctx.fs`
    // writes to, so each project gets its own. ggez's own `conf.toml` is turned off:
    // conf.luau is the only place a project's settings come from.
    let builder = project.add_to(
        ContextBuilder::new(&game_id, "lez")
            .default_conf(project_conf.conf)
            .with_conf_file(false),
    );

    // `event::run` creates the window and `Context` once winit's event loop has started, then
    // calls this to create the game. Errors here (script errors at load time or in `setup`)
    // come back from `run` and are printed by `main`.
    event::run(builder, |ctx| {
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
        game.call_hook(ctx, "setup", ())?; // one-time setup hook
        Ok(game)
    })
}

/// The ggez game id for a project: `lez-` plus the project folder's name (or the zip's name
/// without `.zip`), e.g. `lez-audio`.
/// ggez uses the id as the save folder's name, so projects don't share saves. The prefix keeps
/// it from colliding with other apps' folders (on Linux the id alone is the folder name).
///
/// The id also names ggez's config folder and, on Linux, the
/// X11/Wayland app id, so each project shows up as its own application. That's intended: each
/// project is a separate game, and exported games will have their own ids anyway.
///
/// Used when `conf.luau` sets no `id`; two projects in folders with the same name then share
/// saves.
fn project_id(project_path: &Path) -> String {
    if project_path.is_file() {
        let zip_name = project_path
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "project".to_owned());
        return format!("lez-{zip_name}");
    }
    // `canonicalize` turns "." or "../game" into a path whose last part is the real folder name.
    let folder_name = project_path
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

    #[test]
    fn zip_project_ids_use_the_file_name_without_zip() {
        let zip_path = std::env::temp_dir().join(format!("space-game-{}.zip", std::process::id()));
        std::fs::write(&zip_path, b"").unwrap();
        let expected_id = format!("lez-space-game-{}", std::process::id());
        assert_eq!(project_id(&zip_path), expected_id);
        std::fs::remove_file(&zip_path).unwrap();
    }
}
