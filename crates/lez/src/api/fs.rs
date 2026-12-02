//! `ctx.fs`: whole-file reads and writes through ggez's virtual filesystem.
//!
//! Paths start with `/`; ggez rejects `..`, so scripts can't leave the mounted folders.
//! Reads search the project folder first, then ggez's resource folders, then the save folder.
//! Writes always go to the per-user save folder (the project folder is mounted read-only).
//! Because the project folder is searched first, a saved file can never hide the game's own
//! files (`/main.luau`, assets); a save written under a project file's path is simply never
//! read back, so saves should use their own names.
//!
//! Deliberately not bound: streaming `File` handles, `mount` / `add_zip_file` (scripts mustn't
//! widen their own sandbox), real host paths such as `user_data_dir()`, and
//! `read_config` / `write_config` (replaced by `conf.luau`).

use std::io::Write;
use std::path::{Component, Path};

use ggez::filesystem::OpenOptions;
use ggez::{Context, GameError};
use mlua::{
    Error as LuaError, LuaString, Result as LuaResult, UserData, UserDataFields, UserDataMethods,
};

use super::context::{ContextHandle, add_namespace};

/// The `ctx.fs` namespace.
pub(crate) struct FsApi(ContextHandle);

/// A Lua error naming the action and the path, since ggez's errors don't always include it.
fn fs_error(action: &str, path: &str, error: impl std::fmt::Display) -> LuaError {
    LuaError::runtime(format!("could not {action} '{path}': {error}"))
}

/// True if `path` names something below the root, e.g. `/saves`. False for `/` and for paths
/// that ggez reduces to the root.
fn is_below_root(path: &str) -> bool {
    Path::new(path)
        .components()
        .any(|component| matches!(component, Component::Normal(_)))
}

/// Writes `contents` to the save folder, either replacing the file or appending to it.
/// Missing parent folders are created first, so `/saves/slot1.json` works on the first run.
fn write_file(ctx: &Context, path: &str, contents: &[u8], append: bool) -> LuaResult<()> {
    let action = if append { "append to" } else { "write" };
    if let Some(parent_folder) = Path::new(path).parent()
        && is_below_root(&parent_folder.to_string_lossy())
    {
        ctx.fs
            .create_dir(parent_folder)
            .map_err(|error| fs_error(action, path, error))?;
    }
    let mut file = if append {
        let append_options = OpenOptions::new().write(true).create(true).append(true);
        ctx.fs.open_options(path, append_options)
    } else {
        ctx.fs.create(path)
    }
    .map_err(|error| fs_error(action, path, error))?;
    file.write_all(contents)
        .map_err(|error| fs_error(action, path, GameError::from(error)))
}

impl UserData for FsApi {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // Returns the file's bytes as a string; Luau strings can hold any bytes.
        methods.add_method("read", |lua, this, path: String| {
            let contents = this
                .0
                .with(|ctx| ctx.fs.read(&path))?
                .map_err(|error| fs_error("read", &path, error))?;
            lua.create_string(contents)
        });
        // `LuaString` rather than `String`, so binary contents aren't rejected as invalid UTF-8.
        methods.add_method(
            "write",
            |_lua, this, (path, contents): (String, LuaString)| {
                this.0
                    .with(|ctx| write_file(ctx, &path, &contents.as_bytes(), false))?
            },
        );
        methods.add_method(
            "append",
            |_lua, this, (path, contents): (String, LuaString)| {
                this.0
                    .with(|ctx| write_file(ctx, &path, &contents.as_bytes(), true))?
            },
        );
        methods.add_method("exists", |_lua, this, path: String| {
            this.0.with(|ctx| ctx.fs.exists(&path))
        });
        methods.add_method("is_file", |_lua, this, path: String| {
            this.0.with(|ctx| ctx.fs.is_file(&path))
        });
        methods.add_method("is_dir", |_lua, this, path: String| {
            this.0.with(|ctx| ctx.fs.is_dir(&path))
        });
        // Full paths, sorted. The same folder can exist in several mounted roots, so
        // duplicates are removed.
        methods.add_method("read_dir", |_lua, this, path: String| {
            let entries = this.0.with(|ctx| {
                // ggez's overlay ignores errors from each root and returns an empty list for a
                // missing folder, so check first to report typos.
                if !ctx.fs.is_dir(&path) {
                    return Err(fs_error("list", &path, "no such folder"));
                }
                ctx.fs
                    .read_dir(&path)
                    .map_err(|error| fs_error("list", &path, error))
            })??;
            let mut entry_paths: Vec<String> = entries
                .iter()
                .map(|entry| entry.to_string_lossy().into_owned())
                .collect();
            entry_paths.sort();
            entry_paths.dedup();
            Ok(entry_paths)
        });
        // Creates missing parent folders too.
        methods.add_method("create_dir", |_lua, this, path: String| {
            this.0
                .with(|ctx| ctx.fs.create_dir(&path))?
                .map_err(|error| fs_error("create folder", &path, error))
        });
        methods.add_method("delete", |_lua, this, path: String| {
            this.0
                .with(|ctx| ctx.fs.delete(&path))?
                .map_err(|error| fs_error("delete", &path, error))
        });
        // Deletes the folder and everything in it. Refuses the root, which would wipe every save
        // file at once (easy to hit by accident with `"/" .. folder_name` and an empty name).
        methods.add_method("delete_dir", |_lua, this, path: String| {
            if !is_below_root(&path) {
                return Err(fs_error(
                    "delete folder",
                    &path,
                    "refusing to delete the whole save folder; delete its entries instead",
                ));
            }
            this.0
                .with(|ctx| ctx.fs.delete_dir(&path))?
                .map_err(|error| fs_error("delete folder", &path, error))
        });
    }
}

/// Adds the `ctx.fs` field.
pub(crate) fn add_context_fields(fields: &mut impl UserDataFields<Context>) {
    add_namespace(fields, "fs", FsApi);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_paths_are_not_below_root() {
        assert!(!is_below_root("/"));
        assert!(!is_below_root(""));
        assert!(is_below_root("/saves"));
        assert!(is_below_root("/saves/slot1.json"));
    }
}
