//! `conf.luau`: settings ggez needs before the window opens.
//!
//! An optional `/conf.luau` next to `main.luau` returns a table:
//! `{ id = ..., window = { title, icon, vsync, samples, srgb }, mode = { ... }, backend = ... }`.
//! Every field is optional; missing ones keep ggez's defaults. `mode` is the same table
//! `ctx.window:set_mode` takes. Unknown keys are errors, so typos don't pass silently.
//!
//! The file runs in its own small sandboxed Lua state with no `ctx` or `require`: it's a
//! settings file, not game code. Its `ggez` table only has the value types (`ggez.Vec2` for
//! `mode.logical_size`, and the others for consistency). It's read through ggez's `Filesystem`
//! (`read_resource`), so it works from zips too and a file in the save folder can't replace it.

use ggez::conf::{Backend, Conf, NumSamples, WindowSetup};
use ggez::filesystem::Filesystem;
use ggez::{GameError, GameResult};
use mlua::{Error as LuaError, Lua, Result as LuaResult, Table, Value};

use crate::api::graphics::check_sample_count;
use crate::error::game_err;
use crate::require::chunk_name_for;
use crate::values::value_types::add_value_types;
use crate::values::{LBool, merge_window_mode, reject_unknown_keys};

/// Where the settings file lives in the project.
pub const CONF_SCRIPT_PATH: &str = "/conf.luau";

const TOP_LEVEL_KEYS: [&str; 4] = ["id", "window", "mode", "backend"];
const WINDOW_SETUP_KEYS: [&str; 5] = ["title", "icon", "vsync", "samples", "srgb"];

/// What `conf.luau` sets: the ggez `Conf` plus the optional project id.
#[derive(Debug, Default)]
pub struct ProjectConf {
    /// The `id` field, already validated. `None` means "derive it from the folder name".
    pub id: Option<String>,
    /// Window setup, window mode and backend, with ggez's defaults for anything not given.
    pub conf: Conf,
}

/// Reads and evaluates `/conf.luau` from `filesystem`, or returns the defaults when the
/// project has none.
///
/// # Errors
///
/// Returns an error if the file can't be read, fails to run, doesn't return a table, or has
/// an unknown key or invalid value.
pub fn load_project_conf(filesystem: &Filesystem) -> GameResult<ProjectConf> {
    if !filesystem.is_resource_file(CONF_SCRIPT_PATH) {
        return Ok(ProjectConf::default());
    }
    let source = filesystem.read_resource(CONF_SCRIPT_PATH)?;

    let lua = Lua::new();
    // mlua installs a `require` that reads the real disk; a settings file needs none.
    lua.globals().set("require", Value::Nil).map_err(game_err)?;
    let ggez_table = lua.create_table().map_err(game_err)?;
    add_value_types(&lua, &ggez_table).map_err(game_err)?;
    lua.globals().set("ggez", ggez_table).map_err(game_err)?;
    lua.sandbox(true).map_err(game_err)?;

    let returned_value: Value = lua
        .load(source)
        .set_name(chunk_name_for(CONF_SCRIPT_PATH))
        .eval()
        .map_err(game_err)?;
    let Value::Table(conf_table) = returned_value else {
        return Err(GameError::ConfigError(format!(
            "{CONF_SCRIPT_PATH} must return a table (got {})",
            returned_value.type_name()
        )));
    };
    parse_project_conf(&conf_table)
        .map_err(|error| GameError::ConfigError(format!("{CONF_SCRIPT_PATH}: {error}")))
}

/// Turns the table `conf.luau` returned into a [`ProjectConf`], starting from the defaults.
///
/// # Errors
///
/// Returns a Lua error for unknown keys, wrong types and invalid values.
pub fn parse_project_conf(conf_table: &Table) -> LuaResult<ProjectConf> {
    reject_unknown_keys(conf_table, &TOP_LEVEL_KEYS, "conf")?;
    let mut project_conf = ProjectConf::default();

    if let Some(id) = conf_table.get::<Option<String>>("id")? {
        project_conf.id = Some(check_id(id)?);
    }
    if let Some(window_table) = conf_table.get::<Option<Table>>("window")? {
        project_conf.conf.window_setup =
            merge_window_setup(&window_table, project_conf.conf.window_setup)?;
    }
    if let Some(mode_table) = conf_table.get::<Option<Table>>("mode")? {
        project_conf.conf.window_mode =
            merge_window_mode(&mode_table, project_conf.conf.window_mode)?;
    }
    if let Some(backend_name) = conf_table.get::<Option<String>>("backend")? {
        project_conf.conf.backend = parse_backend(&backend_name)?;
    }
    Ok(project_conf)
}

/// Applies the fields present in the `window` table to `window_setup`.
fn merge_window_setup(
    window_table: &Table,
    mut window_setup: WindowSetup,
) -> LuaResult<WindowSetup> {
    reject_unknown_keys(window_table, &WINDOW_SETUP_KEYS, "window")?;
    if let Some(title) = window_table.get::<Option<String>>("title")? {
        window_setup.title = title;
    }
    if let Some(icon) = window_table.get::<Option<String>>("icon")? {
        window_setup.icon = icon;
    }
    if let Some(vsync) = window_table.get::<Option<LBool>>("vsync")? {
        window_setup.vsync = vsync.0;
    }
    if let Some(srgb) = window_table.get::<Option<LBool>>("srgb")? {
        window_setup.srgb = srgb.0;
    }
    if let Some(samples) = window_table.get::<Option<u32>>("samples")? {
        window_setup.samples = match check_sample_count(samples)? {
            4 => NumSamples::Four,
            _ => NumSamples::One,
        };
    }
    Ok(window_setup)
}

/// A graphics backend from its ggez variant name.
///
/// Matched by hand rather than through serde: ggez's `Backend` is serialized as a tagged
/// table (`{ type = "Vulkan" }`), not a plain name.
fn parse_backend(backend_name: &str) -> LuaResult<Backend> {
    match backend_name {
        "All" => Ok(Backend::All),
        "OnlyPrimary" => Ok(Backend::OnlyPrimary),
        "Vulkan" => Ok(Backend::Vulkan),
        "Metal" => Ok(Backend::Metal),
        "Dx12" => Ok(Backend::Dx12),
        "Gl" => Ok(Backend::Gl),
        "BrowserWebGpu" => Ok(Backend::BrowserWebGpu),
        unknown_name => Err(LuaError::runtime(format!(
            "unknown backend '{unknown_name}' (expected All, OnlyPrimary, Vulkan, Metal, Dx12, Gl or BrowserWebGpu)"
        ))),
    }
}

/// Checks a project id. It becomes part of a folder name, so only letters, digits, `-`, `_`
/// and `.` are allowed, and it can't be empty or start with `.`.
fn check_id(id: String) -> LuaResult<String> {
    let only_safe_characters = id
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.'));
    if id.is_empty() || id.starts_with('.') || !only_safe_characters {
        return Err(LuaError::runtime(format!(
            "id '{id}' must be non-empty, not start with '.', and use only letters, digits, '-', '_' and '.'"
        )));
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_script(script: &str) -> LuaResult<ProjectConf> {
        let lua = Lua::new();
        let conf_table: Table = lua.load(script).eval()?;
        parse_project_conf(&conf_table)
    }

    #[test]
    fn a_full_conf_sets_every_field() {
        let project_conf = parse_script(
            r#"{
                id = "space-game",
                window = { title = "Space", icon = "/icon.png", vsync = false, samples = 4, srgb = false },
                mode = { width = 1280, height = 720, resizable = true },
                backend = "Vulkan",
            }"#,
        )
        .unwrap();
        assert_eq!(project_conf.id.as_deref(), Some("space-game"));
        let window_setup = &project_conf.conf.window_setup;
        assert_eq!(window_setup.title, "Space");
        assert_eq!(window_setup.icon, "/icon.png");
        assert!(!window_setup.vsync && !window_setup.srgb);
        assert_eq!(window_setup.samples, NumSamples::Four);
        let window_mode = &project_conf.conf.window_mode;
        assert_eq!((window_mode.width, window_mode.height), (1280.0, 720.0));
        assert!(window_mode.resizable);
        assert_eq!(project_conf.conf.backend, Backend::Vulkan);
    }

    #[test]
    fn an_empty_conf_keeps_the_defaults() {
        let project_conf = parse_script("{}").unwrap();
        assert_eq!(project_conf.id, None);
        assert_eq!(project_conf.conf, Conf::default());
    }

    #[test]
    fn unknown_keys_are_errors() {
        for (script, unknown_key) in [
            ("{ titel = 'x' }", "titel"),
            ("{ window = { titel = 'x' } }", "titel"),
            ("{ mode = { widht = 1 } }", "widht"),
        ] {
            let error = parse_script(script).unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains(&format!("unknown key '{unknown_key}'")),
                "{script}: {error}"
            );
        }
    }

    #[test]
    fn invalid_values_are_errors() {
        for script in [
            "{ window = { samples = 2 } }",
            "{ backend = 'DirectX' }",
            "{ id = '' }",
            "{ id = '../escape' }",
            "{ id = '.hidden' }",
        ] {
            assert!(
                parse_script(script).is_err(),
                "expected an error for {script}"
            );
        }
    }
}
