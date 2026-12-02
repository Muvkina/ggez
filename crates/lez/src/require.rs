//! Luau `require` over ggez's virtual filesystem.
//!
//! Luau's *require-by-string* rules decide what a path means: `require("./player")` is
//! relative to the requiring file, `require("../lib/vector")` goes up a folder, a folder with
//! an `init.luau` is a module, and `.luaurc` files define aliases (`require("@lib/vector")`).
//! Luau does that navigation itself and asks [`VfsRequirer`] (through mlua's [`Require`]
//! trait) to move between paths and load files.
//!
//! [`VfsRequirer`] answers with ggez's `Filesystem` instead of `std::fs`, so modules load from
//! wherever the project lives: a folder now, an embedded zip on mobile and web later. It
//! replaces mlua's default `require`, which reads the real disk and would let a script that
//! names a chunk `@/some/path` (through `loadstring`) load any file outside the sandbox.
//!
//! Paths here are virtual: they start with `/`, use `/` on every OS, and never go above `/`.
//!
//! Modules come only from the game's own files (ggez's `*_resource*` methods): files a game
//! writes to its save folder are never loaded as code. Paths are case-sensitive on every OS,
//! matching zips and Linux, so a project that runs on a Mac runs everywhere.

use std::io::Result as IoResult;

use ggez::filesystem::Filesystem;
use mlua::luau::{NavigateError, Require};
use mlua::{Error as LuaError, Function, Lua, Result as LuaResult};

/// File extensions tried for a module, in order.
const MODULE_EXTENSIONS: [&str; 2] = ["luau", "lua"];

/// Config files that can define aliases, in the order Luau prefers them.
const CONFIG_FILE_NAMES: [&str; 2] = [".luaurc", ".config.luau"];

/// Chunk names start with this; Luau only allows `require` from chunks named this way.
const CHUNK_PREFIX: char = '@';

/// The script every project starts from. The runner loads it directly, so `require` refuses
/// it: requiring it from a module would run it a second time.
pub const MAIN_SCRIPT_PATH: &str = "/main.luau";

/// Resolves and loads Luau modules through ggez's `Filesystem`.
///
/// Luau calls the navigation methods in sequence (`reset`, then `to_parent` / `to_child` /
/// aliases), so this keeps the current position between calls.
pub struct VfsRequirer {
    filesystem: Filesystem,
    /// The module navigation currently points at, without a file extension, e.g. `/lib/vector`.
    current_path: String,
    /// The module file at `current_path`, e.g. `/lib/vector/init.luau`. `None` for a folder
    /// with no `init` file, which is fine as a step on the way to a module.
    module_file: Option<String>,
}

impl VfsRequirer {
    /// Creates a requirer reading from `filesystem` (a cheap clone sharing ggez's state).
    pub fn new(filesystem: Filesystem) -> Self {
        Self {
            filesystem,
            current_path: "/".to_owned(),
            module_file: None,
        }
    }

    /// True if `path` is one of the game's own files, spelled exactly as on disk.
    fn is_module_file(&self, path: &str) -> bool {
        self.filesystem.is_resource_file(path) && self.exists_with_exact_case(path)
    }

    /// True if `path` is one of the game's own folders, spelled exactly as on disk.
    fn is_module_folder(&self, path: &str) -> bool {
        self.filesystem.is_resource_dir(path) && self.exists_with_exact_case(path)
    }

    /// Checks each segment of `path` against its folder's real entries.
    ///
    /// On case-insensitive disks (macOS and Windows by default), `/Player.luau` also finds
    /// `player.luau`. Accepting that would load one file as two modules (the cache key is the
    /// spelling) and break on case-sensitive targets (zips, Linux).
    fn exists_with_exact_case(&self, path: &str) -> bool {
        let mut folder_path = "/".to_owned();
        for segment in path.split('/').filter(|segment| !segment.is_empty()) {
            let Ok(folder_entries) = self.filesystem.read_resource_dir(&folder_path) else {
                return false;
            };
            let segment_listed = folder_entries
                .iter()
                .any(|entry_path| entry_path.file_name().is_some_and(|name| name == segment));
            if !segment_listed {
                return false;
            }
            folder_path = join_path(&folder_path, segment);
        }
        true
    }

    /// Finds the module file for `module_path`: `<path>.luau`, `<path>.lua`, or an `init` file
    /// inside a folder of that name.
    ///
    /// Returns `Ok(None)` for a folder without an `init` file. Errors with `Ambiguous` when
    /// more than one candidate exists, and `NotFound` when none does.
    fn find_module_file(&self, module_path: &str) -> Result<Option<String>, NavigateError> {
        let mut found_file: Option<String> = None;
        let mut consider = |candidate: String| -> Result<(), NavigateError> {
            if self.is_module_file(&candidate) && found_file.replace(candidate).is_some() {
                return Err(NavigateError::Ambiguous);
            }
            Ok(())
        };

        // `require("./init")` would be odd; Luau's own resolver skips `init.luau` lookups too.
        if last_segment(module_path) != "init" {
            for extension in MODULE_EXTENSIONS {
                consider(format!("{module_path}.{extension}"))?;
            }
        }
        if self.is_module_folder(module_path) {
            for extension in MODULE_EXTENSIONS {
                consider(join_path(module_path, &format!("init.{extension}")))?;
            }
            if found_file.is_none() {
                return Ok(None);
            }
        }
        found_file.map(Some).ok_or(NavigateError::NotFound)
    }

    /// Moves navigation to `new_path` if a module or folder exists there.
    fn move_to(&mut self, new_path: String) -> Result<(), NavigateError> {
        self.module_file = self.find_module_file(&new_path)?;
        self.current_path = new_path;
        Ok(())
    }
}

impl Require for VfsRequirer {
    fn is_require_allowed(&self, chunk_name: &str) -> bool {
        chunk_name.starts_with("@/")
    }

    fn reset(&mut self, chunk_name: &str) -> Result<(), NavigateError> {
        let chunk_path = chunk_name
            .strip_prefix(CHUNK_PREFIX)
            .map(strip_line_suffix)
            .and_then(normalize_path)
            .ok_or(NavigateError::NotFound)?;
        // Luau navigates from the requiring *module*, not its file: `/player.luau` is the
        // module `/player`, and `/lib/vector/init.luau` is the folder module `/lib/vector`
        // (so `@self/helpers` finds `/lib/vector/helpers.luau`). The file doesn't have to
        // exist: a chunk named after an unsaved file (e.g. in the editor) can still require
        // its neighbours.
        self.module_file = self.is_module_file(&chunk_path).then(|| chunk_path.clone());
        self.current_path = module_path_for_file(&chunk_path);
        Ok(())
    }

    fn jump_to_alias(&mut self, path: &str) -> Result<(), NavigateError> {
        // Luau only calls this for alias targets it couldn't resolve relative to the config
        // file. Only absolute virtual paths make sense here.
        let alias_path = normalize_path(path).ok_or(NavigateError::NotFound)?;
        self.move_to(alias_path)
    }

    fn to_parent(&mut self) -> Result<(), NavigateError> {
        // `NotFound` at the root is expected: Luau walks up looking for config files and
        // treats this as "no further".
        if self.current_path == "/" {
            return Err(NavigateError::NotFound);
        }
        let parent_path = parent_path(&self.current_path).to_owned();
        self.move_to(parent_path)
    }

    fn to_child(&mut self, name: &str) -> Result<(), NavigateError> {
        let child_path = join_path(&self.current_path, name);
        self.move_to(child_path)
    }

    fn has_module(&self) -> bool {
        self.module_file.is_some()
    }

    fn cache_key(&self) -> String {
        // Only called when `has_module` is true.
        self.module_file.clone().unwrap_or_default()
    }

    fn has_config(&self) -> bool {
        self.is_module_folder(&self.current_path)
            && CONFIG_FILE_NAMES
                .iter()
                .any(|config_name| self.is_module_file(&join_path(&self.current_path, config_name)))
    }

    fn config(&self) -> IoResult<Vec<u8>> {
        for config_name in CONFIG_FILE_NAMES {
            let config_path = join_path(&self.current_path, config_name);
            if self.is_module_file(&config_path) {
                return self
                    .filesystem
                    .read_resource(&config_path)
                    .map_err(std::io::Error::other);
            }
        }
        Err(std::io::ErrorKind::NotFound.into())
    }

    fn loader(&self, lua: &Lua) -> LuaResult<Function> {
        let module_file = self
            .module_file
            .as_deref()
            .ok_or_else(|| LuaError::runtime("require: no module at the current path"))?;
        if module_file == MAIN_SCRIPT_PATH {
            return Err(LuaError::runtime(format!(
                "{MAIN_SCRIPT_PATH} is the entry script and can't be required; move shared code into its own module"
            )));
        }
        let source = self
            .filesystem
            .read_resource(module_file)
            .map_err(|error| {
                LuaError::runtime(format!("could not read '{module_file}': {error}"))
            })?;
        lua.load(source)
            .set_name(chunk_name_for(module_file))
            .into_function()
    }
}

/// The chunk name for a file, e.g. `/lib/vector.luau` -> `@/lib/vector.luau`. Tracebacks show
/// the path, and `require` inside the chunk resolves relative to it.
pub fn chunk_name_for(virtual_path: &str) -> String {
    format!("{CHUNK_PREFIX}{virtual_path}")
}

/// Drops a trailing `:<line>` that Luau adds to some chunk names. Only for chunk names: real
/// file and folder names may contain `:<number>`.
fn strip_line_suffix(chunk_path: &str) -> &str {
    match chunk_path.rsplit_once(':') {
        Some((path_part, line)) if line.parse::<u32>().is_ok() => path_part,
        _ => chunk_path,
    }
}

/// Cleans up a virtual path: removes empty and `.` segments and applies `..` (stopping at
/// `/`). `None` if the path doesn't start with `/`.
fn normalize_path(path: &str) -> Option<String> {
    let relative_part = path.strip_prefix('/')?;
    let mut segments: Vec<&str> = Vec::new();
    for segment in relative_part.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            name => segments.push(name),
        }
    }
    Some(format!("/{}", segments.join("/")))
}

/// The module a file defines: the path without its extension, or the folder for an `init`
/// file. `/player.luau` -> `/player`, `/lib/vector/init.luau` -> `/lib/vector`.
fn module_path_for_file(file_path: &str) -> String {
    let without_extension = MODULE_EXTENSIONS
        .iter()
        .find_map(|extension| file_path.strip_suffix(&format!(".{extension}")))
        .unwrap_or(file_path);
    if last_segment(without_extension) == "init" {
        parent_path(without_extension).to_owned()
    } else {
        without_extension.to_owned()
    }
}

/// `parent` + `/` + `name`, without doubling the slash at the root.
fn join_path(parent: &str, name: &str) -> String {
    if parent.ends_with('/') {
        format!("{parent}{name}")
    } else {
        format!("{parent}/{name}")
    }
}

/// The folder containing `path`; `/` for top-level entries.
fn parent_path(path: &str) -> &str {
    match path.rfind('/') {
        Some(0) | None => "/",
        Some(slash_index) => &path[..slash_index],
    }
}

/// The last segment of `path`, e.g. `vector` for `/lib/vector`.
fn last_segment(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_normalize_and_never_leave_the_root() {
        assert_eq!(normalize_path("/main.luau").unwrap(), "/main.luau");
        assert_eq!(normalize_path("/lib/./vector//").unwrap(), "/lib/vector");
        assert_eq!(normalize_path("/lib/../player").unwrap(), "/player");
        assert_eq!(normalize_path("/../../outside").unwrap(), "/outside");
        assert_eq!(normalize_path("/levels:2").unwrap(), "/levels:2");
        assert_eq!(strip_line_suffix("/main.luau:12"), "/main.luau");
        assert_eq!(strip_line_suffix("/main.luau"), "/main.luau");
        assert!(normalize_path("relative/path").is_none());
    }

    /// A Lua state whose `require` reads `tests/require_fixtures` through a ggez `Filesystem`.
    /// Reading doesn't create the per-user folders `Filesystem::new` points at.
    fn lua_with_fixtures() -> Lua {
        let filesystem = Filesystem::new("lez-require-tests", "lez", "resources", "resources.zip")
            .expect("ggez filesystem for the fixtures");
        let fixtures_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/require_fixtures");
        filesystem.mount_first(std::path::Path::new(fixtures_dir), true);
        let lua = Lua::new();
        let require_function = lua
            .create_require_function(VfsRequirer::new(filesystem))
            .unwrap();
        lua.globals().set("require", require_function).unwrap();
        lua
    }

    /// Runs `code` as if it were the project's `/main.luau`.
    fn run_as_main<Output: mlua::FromLuaMulti>(lua: &Lua, code: &str) -> LuaResult<Output> {
        lua.load(code).set_name(chunk_name_for("/main.luau")).eval()
    }

    #[test]
    fn relative_alias_folder_and_self_requires() {
        let lua = lua_with_fixtures();
        // player.luau -> @lib alias -> lib/vector/init.luau -> @self/helpers.
        let speed: f64 = run_as_main(&lua, r#"return require("./player").speed"#).unwrap();
        assert_eq!(speed, 5.0);
        // lib/parent_user.luau requires "../player".
        let speed: f64 = run_as_main(&lua, r#"return require("./lib/parent_user").speed"#).unwrap();
        assert_eq!(speed, 5.0);
    }

    #[test]
    fn modules_load_once() {
        let lua = lua_with_fixtures();
        let same_table: bool = run_as_main(
            &lua,
            r#"return require("./lib/counter") == require("@lib/counter")"#,
        )
        .unwrap();
        assert!(same_table);
    }

    /// Runs `code` as `/main.luau` and returns the first line of its error message.
    fn first_error_line(lua: &Lua, code: &str) -> String {
        let error = run_as_main::<mlua::Value>(lua, code).expect_err(code);
        error
            .to_string()
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned()
    }

    #[test]
    fn missing_and_ambiguous_modules_are_errors() {
        let lua = lua_with_fixtures();
        assert!(
            first_error_line(&lua, r#"return require("./missing")"#)
                .contains(r#"could not resolve child component "missing""#)
        );
        assert!(first_error_line(&lua, r#"return require("./ambiguous")"#).contains("(ambiguous)"));
        assert!(
            first_error_line(&lua, r#"return require("./folder_without_init")"#)
                .contains("no module present at resolved path")
        );
    }

    #[test]
    fn require_cannot_leave_the_root() {
        let lua = lua_with_fixtures();
        // From /main.luau, "../" is already the root's parent: navigation must stop there
        // rather than reaching the real disk.
        assert!(
            first_error_line(&lua, r#"return require("../../etc/passwd")"#)
                .contains("could not get parent of requiring context")
        );
    }

    #[test]
    fn module_paths_are_case_sensitive() {
        let lua = lua_with_fixtures();
        // On macOS the disk would find player.luau; require must not.
        assert!(
            first_error_line(&lua, r#"return require("./Player")"#)
                .contains(r#"could not resolve child component "Player""#)
        );
    }

    #[test]
    fn the_main_script_cannot_be_required() {
        let lua = lua_with_fixtures();
        // lib/uses_main.luau requires "../main".
        assert!(
            first_error_line(&lua, r#"return require("./lib/uses_main")"#)
                .contains("/main.luau is the entry script and can't be required")
        );
    }

    #[test]
    fn chunks_without_a_virtual_path_cannot_require() {
        let lua = lua_with_fixtures();
        let error = lua
            .load(r#"return require("./player")"#)
            .set_name("not_a_path")
            .eval::<mlua::Value>()
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("require is not supported in this context"),
            "{error}"
        );
    }

    #[test]
    fn path_helpers() {
        assert_eq!(join_path("/", "lib"), "/lib");
        assert_eq!(join_path("/lib", "vector"), "/lib/vector");
        assert_eq!(parent_path("/lib/vector"), "/lib");
        assert_eq!(parent_path("/lib"), "/");
        assert_eq!(last_segment("/lib/init"), "init");
        assert_eq!(module_path_for_file("/player.luau"), "/player");
        assert_eq!(module_path_for_file("/lib/vector/init.luau"), "/lib/vector");
        assert_eq!(module_path_for_file("/init.lua"), "/");
    }
}
