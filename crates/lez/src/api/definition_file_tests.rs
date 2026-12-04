//! Checks that `lua-api/lez.d.luau` and the bindings describe the same API, so a method added,
//! renamed or removed on one side but not the other fails `cargo test` instead of surprising a
//! script author.
//!
//! - Userdata types: the methods mlua registered (read from a proxy's `__index` table) must be
//!   exactly the `function`s of the matching `declare extern type`.
//! - Value types (tables made in `values/value_types.luau`): every function in `ggez.<Type>` must
//!   be declared, either as a method of the extern type or in `declare ggez`'s `<Type>` table,
//!   and every declared method must exist.
//! - The `ggez` table: its keys must be exactly the members of `declare ggez`.
//!
//! Not checked: `Context`'s fields (Context is ref-scoped userdata, so there's no proxy for it),
//! argument and return types.

use std::collections::BTreeSet;

use mlua::{Lua, Table, UserData, Value};

use super::audio::{AudioApi, LSoundData, LSource, LSpatialSource};
use super::fs::FsApi;
use super::gamepad::GamepadApi;
use super::graphics::{
    GraphicsApi, LCanvas, LImage, LInstanceArray, LMesh, LScreenImage, LShader, LShaderParams,
    LText,
};
#[cfg(feature = "3d")]
use super::graphics::{LCanvas3d, LInstanceArray3d, LMesh3d, LModel};
use super::input::{KeyboardApi, MotionApi, MouseApi, TouchApi};
use super::time::TimeApi;
use super::window::WindowApi;

const DEFINITION_FILE: &str = include_str!("../../../../lua-api/lez.d.luau");

/// The value types: tables, not userdata.
const VALUE_TYPES: [&str; 7] = ["Vec2", "Vec3", "Rect", "Color", "Quat", "Mat4", "Camera3d"];

/// Declared types that are neither userdata with a proxy nor value types.
const UNCHECKED_TYPES: [&str; 1] = ["Context"];

/// `ctx.graphics` methods that only exist with the `3d` feature. The definition file always
/// declares the 3D API (one file for every build), so without `3d` these may be unbound.
const GRAPHICS_3D_METHODS: [&str; 7] = [
    "new_canvas3d",
    "new_image_canvas3d",
    "new_cube",
    "new_pyramid",
    "new_plane",
    "load_model",
    "new_instance_array3d",
];

/// Each `declare extern type` block: its name and its non-metamethod function names.
fn declared_extern_types() -> Vec<(String, BTreeSet<String>)> {
    let mut types = Vec::new();
    let mut current: Option<(String, BTreeSet<String>)> = None;
    for line in DEFINITION_FILE.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("declare extern type ") {
            let name = rest.trim_end_matches(" with").trim().to_string();
            current = Some((name, BTreeSet::new()));
        } else if trimmed == "end" && !line.starts_with(' ') {
            if let Some(finished) = current.take() {
                types.push(finished);
            }
        } else if let Some((_, methods)) = current.as_mut()
            && let Some(rest) = trimmed.strip_prefix("function ")
        {
            let name: String = rest
                .chars()
                .take_while(|character| *character != '(')
                .collect();
            if !name.starts_with("__") {
                methods.insert(name);
            }
        }
    }
    types
}

/// `declare ggez: { ... }`: its top-level member names, and for members that are tables
/// (`Vec2: { ... }`), their member names.
fn declared_ggez_table() -> (BTreeSet<String>, Vec<(String, BTreeSet<String>)>) {
    let start = DEFINITION_FILE
        .find("declare ggez: {")
        .expect("lez.d.luau declares the ggez table");
    let mut top_level = BTreeSet::new();
    let mut nested: Vec<(String, BTreeSet<String>)> = Vec::new();
    for line in DEFINITION_FILE[start..].lines().skip(1) {
        if line.starts_with('}') {
            break;
        }
        let trimmed = line.trim();
        if trimmed.starts_with("--") || trimmed.is_empty() {
            continue;
        }
        let indentation = line.len() - line.trim_start().len();
        let Some((name, _)) = trimmed.split_once(':') else {
            continue;
        };
        let is_identifier = !name.is_empty()
            && name
                .chars()
                .all(|character| character.is_alphanumeric() || character == '_');
        if !is_identifier {
            continue;
        }
        if indentation == 4 {
            top_level.insert(name.to_string());
            if trimmed.ends_with('{') {
                nested.push((name.to_string(), BTreeSet::new()));
            }
        } else if indentation == 8
            && let Some((_, members)) = nested.last_mut()
        {
            members.insert(name.to_string());
        }
    }
    (top_level, nested)
}

/// The keys of `table` whose values are functions.
fn function_keys(table: &Table) -> BTreeSet<String> {
    table
        .pairs::<String, Value>()
        .filter_map(|pair| {
            let (key, value) = pair.expect("string keys");
            matches!(value, Value::Function(_)).then_some(key)
        })
        .filter(|key| !key.starts_with("__"))
        .collect()
}

/// The methods mlua registered for userdata type `T`.
fn registered_methods<T: UserData + 'static>(lua: &Lua) -> BTreeSet<String> {
    let proxy = lua.create_proxy::<T>().expect("creating a proxy");
    let index: Value = proxy
        .metatable()
        .expect("userdata have a metatable")
        .get("__index")
        .expect("reading __index");
    match index {
        // A type without methods (`Shader`) gets no `__index`.
        Value::Nil => BTreeSet::new(),
        Value::Table(methods) => function_keys(&methods),
        // mlua uses a function when a type also has fields; none of the checked types do.
        other => panic!("unexpected __index: {}", other.type_name()),
    }
}

/// The registered methods of every bound userdata type, by declared name.
fn registered_userdata_types(lua: &Lua) -> Vec<(&'static str, BTreeSet<String>)> {
    // `mut` only for the 3D types below.
    #[cfg_attr(not(feature = "3d"), allow(unused_mut))]
    let mut types = vec![
        ("Image", registered_methods::<LImage>(lua)),
        ("ScreenImage", registered_methods::<LScreenImage>(lua)),
        ("Mesh", registered_methods::<LMesh>(lua)),
        ("InstanceArray", registered_methods::<LInstanceArray>(lua)),
        ("Shader", registered_methods::<LShader>(lua)),
        ("ShaderParams", registered_methods::<LShaderParams>(lua)),
        ("Text", registered_methods::<LText>(lua)),
        ("Canvas", registered_methods::<LCanvas>(lua)),
        ("SoundData", registered_methods::<LSoundData>(lua)),
        ("Source", registered_methods::<LSource>(lua)),
        ("SpatialSource", registered_methods::<LSpatialSource>(lua)),
        ("Time", registered_methods::<TimeApi>(lua)),
        ("Keyboard", registered_methods::<KeyboardApi>(lua)),
        ("Mouse", registered_methods::<MouseApi>(lua)),
        ("Touches", registered_methods::<TouchApi>(lua)),
        ("Motion", registered_methods::<MotionApi>(lua)),
        ("Gamepad", registered_methods::<GamepadApi>(lua)),
        ("Window", registered_methods::<WindowApi>(lua)),
        ("Fs", registered_methods::<FsApi>(lua)),
        ("Audio", registered_methods::<AudioApi>(lua)),
        ("Graphics", registered_methods::<GraphicsApi>(lua)),
    ];
    #[cfg(feature = "3d")]
    types.extend([
        ("Canvas3d", registered_methods::<LCanvas3d>(lua)),
        ("Mesh3d", registered_methods::<LMesh3d>(lua)),
        ("Model", registered_methods::<LModel>(lua)),
        (
            "InstanceArray3d",
            registered_methods::<LInstanceArray3d>(lua),
        ),
    ]);
    types
}

/// Names in `first` but not in `second`, for error messages.
fn missing(first: &BTreeSet<String>, second: &BTreeSet<String>) -> Vec<String> {
    first.difference(second).cloned().collect()
}

#[test]
fn userdata_methods_match_the_definition_file() {
    let lua = Lua::new();
    let registered = registered_userdata_types(&lua);
    let mut problems = Vec::new();
    for (declared_name, declared_methods) in declared_extern_types() {
        if VALUE_TYPES.contains(&declared_name.as_str())
            || UNCHECKED_TYPES.contains(&declared_name.as_str())
        {
            continue;
        }
        let Some((_, registered_methods)) = registered
            .iter()
            .find(|(registered_name, _)| *registered_name == declared_name)
        else {
            // Without the `3d` feature the 3D types are declared but not compiled.
            if cfg!(feature = "3d") {
                problems.push(format!(
                    "{declared_name}: declared, but not in this test's list of bound types"
                ));
            }
            continue;
        };
        let undeclared = missing(registered_methods, &declared_methods);
        let mut unbound = missing(&declared_methods, registered_methods);
        if !cfg!(feature = "3d") && declared_name == "Graphics" {
            unbound.retain(|name| !GRAPHICS_3D_METHODS.contains(&name.as_str()));
        }
        if !undeclared.is_empty() {
            problems.push(format!(
                "{declared_name}: bound but not declared: {undeclared:?}"
            ));
        }
        if !unbound.is_empty() {
            problems.push(format!(
                "{declared_name}: declared but not bound: {unbound:?}"
            ));
        }
    }
    let declared_names: BTreeSet<String> = declared_extern_types()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    for (registered_name, _) in &registered {
        if !declared_names.contains(*registered_name) {
            problems.push(format!(
                "{registered_name}: bound but has no declare extern type"
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "lez.d.luau and the bindings differ:\n{}",
        problems.join("\n")
    );
}

#[test]
fn value_types_and_ggez_table_match_the_definition_file() {
    let lua = Lua::new();
    super::globals::register(&lua).expect("registering the ggez table");
    let ggez_table: Table = lua.globals().get("ggez").expect("the ggez table exists");
    let (declared_top_level, declared_nested) = declared_ggez_table();
    let declared_types = declared_extern_types();
    let mut problems = Vec::new();

    let registered_top_level: BTreeSet<String> = ggez_table
        .pairs::<String, Value>()
        .map(|pair| pair.expect("string keys").0)
        .collect();
    let undeclared = missing(&registered_top_level, &declared_top_level);
    let unbound = missing(&declared_top_level, &registered_top_level);
    if !undeclared.is_empty() {
        problems.push(format!("ggez: registered but not declared: {undeclared:?}"));
    }
    if !unbound.is_empty() {
        problems.push(format!("ggez: declared but not registered: {unbound:?}"));
    }

    for type_name in VALUE_TYPES {
        let type_table: Table = ggez_table.get(type_name).expect("value type tables exist");
        let functions = function_keys(&type_table);
        let methods = declared_types
            .iter()
            .find(|(name, _)| name == type_name)
            .map(|(_, methods)| methods.clone())
            .unwrap_or_default();
        let table_members = declared_nested
            .iter()
            .find(|(name, _)| name == type_name)
            .map(|(_, members)| members.clone())
            .unwrap_or_default();
        let declared: BTreeSet<String> = methods.union(&table_members).cloned().collect();
        let undeclared = missing(&functions, &declared);
        let unbound_methods = missing(&methods, &functions);
        if !undeclared.is_empty() {
            problems.push(format!(
                "ggez.{type_name}: defined but not declared: {undeclared:?}"
            ));
        }
        if !unbound_methods.is_empty() {
            problems.push(format!(
                "{type_name}: methods declared but not defined: {unbound_methods:?}"
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "lez.d.luau and the bindings differ:\n{}",
        problems.join("\n")
    );
}
