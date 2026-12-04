//! Enum values from their names, e.g. `"KeyA"` -> `KeyCode::KeyA`, `"Left"` -> `MouseButton::Left`.
//!
//! ggez enables winit's `serde` feature, so winit enums deserialize from their variant name
//! through mlua's serde support. Names that aren't enum variants in Rust (blend-mode
//! constants, sampler presets, modifier flags) use the lookup tables below, with the same
//! CamelCase style.

use ggez::graphics::{BlendMode, Sampler, TextAlign, UniformType};
use ggez::input::gamepad::gilrs::{Axis as GamepadAxis, Button as GamepadButton};
use ggez::input::mouse::MouseButton;
use ggez::winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey};
use mlua::{Error as LuaError, Lua, LuaSerdeExt, Result as LuaResult, Value};

/// Converts a winit `KeyCode` variant name such as `"KeyA"`, `"Space"` or `"ArrowLeft"`.
///
/// # Errors
///
/// Returns a Lua runtime error naming the unknown key.
pub(crate) fn key_code(lua: &Lua, key_name: String) -> LuaResult<KeyCode> {
    lua.from_value(Value::String(lua.create_string(&key_name)?))
        .map_err(|_| {
            LuaError::runtime(format!(
                "unknown key '{key_name}' (use winit KeyCode names, e.g. \"KeyA\", \"Space\", \"ArrowLeft\")"
            ))
        })
}

/// The logical key name of the space bar. winit reports it as the character `" "`, which is easy
/// to miss in a script, so lez names it `"Space"` (and accepts `" "` too).
const SPACE_KEY_NAME: &str = "Space";

/// Gamepad buttons by name: gilrs's `Button` variant names.
const GAMEPAD_BUTTONS: [(&str, GamepadButton); 19] = [
    ("South", GamepadButton::South),
    ("East", GamepadButton::East),
    ("North", GamepadButton::North),
    ("West", GamepadButton::West),
    ("C", GamepadButton::C),
    ("Z", GamepadButton::Z),
    ("LeftTrigger", GamepadButton::LeftTrigger),
    ("LeftTrigger2", GamepadButton::LeftTrigger2),
    ("RightTrigger", GamepadButton::RightTrigger),
    ("RightTrigger2", GamepadButton::RightTrigger2),
    ("Select", GamepadButton::Select),
    ("Start", GamepadButton::Start),
    ("Mode", GamepadButton::Mode),
    ("LeftThumb", GamepadButton::LeftThumb),
    ("RightThumb", GamepadButton::RightThumb),
    ("DPadUp", GamepadButton::DPadUp),
    ("DPadDown", GamepadButton::DPadDown),
    ("DPadLeft", GamepadButton::DPadLeft),
    ("DPadRight", GamepadButton::DPadRight),
];

/// Gamepad axes by name: gilrs's `Axis` variant names.
const GAMEPAD_AXES: [(&str, GamepadAxis); 8] = [
    ("LeftStickX", GamepadAxis::LeftStickX),
    ("LeftStickY", GamepadAxis::LeftStickY),
    ("LeftZ", GamepadAxis::LeftZ),
    ("RightStickX", GamepadAxis::RightStickX),
    ("RightStickY", GamepadAxis::RightStickY),
    ("RightZ", GamepadAxis::RightZ),
    ("DPadX", GamepadAxis::DPadX),
    ("DPadY", GamepadAxis::DPadY),
];

/// A gamepad button from its name (`"South"`, `"Start"`, `"DPadUp"`, ...).
pub(crate) fn gamepad_button(button_name: &str) -> LuaResult<GamepadButton> {
    lookup_name(&GAMEPAD_BUTTONS, button_name, "gamepad button")
}

/// A gamepad button's name, or `"Unknown"` for buttons gilrs can't map.
pub(crate) fn gamepad_button_name(button: GamepadButton) -> &'static str {
    GAMEPAD_BUTTONS
        .iter()
        .find(|(_, named_button)| *named_button == button)
        .map_or("Unknown", |(name, _)| name)
}

/// A gamepad axis from its name (`"LeftStickX"`, `"RightZ"`, ...).
pub(crate) fn gamepad_axis(axis_name: &str) -> LuaResult<GamepadAxis> {
    lookup_name(&GAMEPAD_AXES, axis_name, "gamepad axis")
}

/// A gamepad axis's name, or `"Unknown"` for axes gilrs can't map.
pub(crate) fn gamepad_axis_name(axis: GamepadAxis) -> &'static str {
    GAMEPAD_AXES
        .iter()
        .find(|(_, named_axis)| *named_axis == axis)
        .map_or("Unknown", |(name, _)| name)
}

/// Converts a logical key name: a single character is that character as typed (`"a"`, `"A"`
/// with Shift, `"!"`), `"Space"` the space bar, anything longer a winit `NamedKey` variant name
/// (`"Enter"`, `"ArrowLeft"`, `"Backspace"`).
///
/// # Errors
///
/// Returns a Lua runtime error naming an unknown key name.
pub(crate) fn logical_key(lua: &Lua, key_name: &str) -> LuaResult<Key> {
    if key_name == SPACE_KEY_NAME {
        return Ok(Key::Character(" ".into()));
    }
    let mut characters = key_name.chars();
    if characters.next().is_some() && characters.next().is_none() {
        return Ok(Key::Character(key_name.into()));
    }
    lua.from_value::<NamedKey>(Value::String(lua.create_string(key_name)?))
        .map(Key::Named)
        .map_err(|_| {
            LuaError::runtime(format!(
                "unknown logical key '{key_name}' (use one character like \"a\", or a winit NamedKey name like \"Enter\" or \"ArrowLeft\")"
            ))
        })
}

/// A logical key's name for scripts (see `logical_key`), or nil for keys without one (dead
/// keys and unidentified keys).
pub(crate) fn logical_key_name(lua: &Lua, key: &Key) -> LuaResult<Value> {
    match key {
        Key::Character(text) if text.as_str() == " " => {
            lua.create_string(SPACE_KEY_NAME).map(Value::String)
        }
        Key::Character(text) => lua.create_string(text.as_str()).map(Value::String),
        Key::Named(named_key) => lua.to_value(named_key),
        // `Key` is `#[non_exhaustive]`; `Unidentified` and `Dead` have no portable name.
        _ => Ok(Value::Nil),
    }
}

/// Converts a mouse button name: `"Left"`, `"Right"`, `"Middle"`, `"Back"`, `"Forward"`, or
/// `"Button6"` to `"Button32"` for extra buttons.
///
/// # Errors
///
/// Returns a Lua runtime error naming the unknown button.
pub(crate) fn mouse_button(lua: &Lua, button_name: String) -> LuaResult<MouseButton> {
    lua.from_value(Value::String(lua.create_string(&button_name)?))
        .map_err(|_| unknown_button_error(&button_name))
}

/// Blend modes by name. ggez defines these as `BlendMode::ALPHA` etc. constants.
const BLEND_MODES: [(&str, BlendMode); 9] = [
    ("Alpha", BlendMode::ALPHA),
    ("Add", BlendMode::ADD),
    ("Subtract", BlendMode::SUBTRACT),
    ("Invert", BlendMode::INVERT),
    ("Multiply", BlendMode::MULTIPLY),
    ("Replace", BlendMode::REPLACE),
    ("Lighten", BlendMode::LIGHTEN),
    ("Darken", BlendMode::DARKEN),
    ("Premultiplied", BlendMode::PREMULTIPLIED),
];

/// Keyboard modifiers by name.
const MODIFIERS: [(&str, ModifiersState); 4] = [
    ("Shift", ModifiersState::SHIFT),
    ("Control", ModifiersState::CONTROL),
    ("Alt", ModifiersState::ALT),
    // W3C and winit 0.31 call it "Meta": Command on macOS, the Windows key elsewhere.
    ("Meta", ModifiersState::META),
];

/// An `AlphaMode` from `canvas3d:set_alpha_mode(mode_name, setting?)`: `"Opaque"`,
/// `"Discard"` with a cutoff alpha 0..1 (default 0.5, rounded to tenths as ggez stores it) or
/// `"Blend"` with a blend mode name (default `"Alpha"`).
#[cfg(feature = "3d")]
pub(crate) fn alpha_mode(
    mode_name: &str,
    setting: mlua::Value,
) -> LuaResult<ggez::graphics::AlphaMode> {
    use ggez::graphics::AlphaMode;
    use mlua::Value;

    let no_setting = |mode: AlphaMode| match setting {
        Value::Nil => Ok(mode),
        _ => Err(LuaError::runtime(format!(
            "alpha mode '{mode_name}' takes no setting"
        ))),
    };
    match mode_name {
        "Opaque" => no_setting(AlphaMode::Opaque),
        "Discard" => {
            let cutoff = match setting {
                Value::Nil => 0.5,
                Value::Number(cutoff) => cutoff,
                Value::Integer(cutoff) => cutoff as f64,
                other => {
                    return Err(LuaError::runtime(format!(
                        "the \"Discard\" cutoff must be a number from 0 to 1, got {}",
                        other.type_name()
                    )));
                }
            };
            if !(0.0..=1.0).contains(&cutoff) {
                return Err(LuaError::runtime(format!(
                    "the \"Discard\" cutoff must be from 0 to 1, got {cutoff}"
                )));
            }
            Ok(AlphaMode::Discard {
                // In range, so the cast can't overflow.
                cutoff: (cutoff * 10.0).round() as i8,
            })
        }
        "Blend" => {
            let blend_mode = match setting {
                Value::Nil => ggez::graphics::BlendMode::ALPHA,
                Value::String(name) => blend_mode(&name.to_str()?)?,
                other => {
                    return Err(LuaError::runtime(format!(
                        "the \"Blend\" setting must be a blend mode name, got {}",
                        other.type_name()
                    )));
                }
            };
            Ok(AlphaMode::Blend { blend_mode })
        }
        unknown_name => Err(LuaError::runtime(format!(
            "unknown alpha mode '{unknown_name}' (use \"Opaque\", \"Discard\" or \"Blend\")"
        ))),
    }
}

/// `canvas3d:alpha_mode()`'s results: the mode's name and its setting (the cutoff 0..1 for
/// `"Discard"`, the blend mode name for `"Blend"`, nil for `"Opaque"`).
#[cfg(feature = "3d")]
pub(crate) fn alpha_mode_values(
    lua: &mlua::Lua,
    mode: ggez::graphics::AlphaMode,
) -> LuaResult<(&'static str, mlua::Value)> {
    use ggez::graphics::AlphaMode;
    use mlua::IntoLua;

    Ok(match mode {
        AlphaMode::Opaque => ("Opaque", mlua::Value::Nil),
        AlphaMode::Discard { cutoff } => ("Discard", (f64::from(cutoff) / 10.0).into_lua(lua)?),
        AlphaMode::Blend { blend_mode } => ("Blend", blend_mode_name(blend_mode).into_lua(lua)?),
    })
}

/// Uniform types for shader parameter schemas: ggez's `UniformType` variant names.
const UNIFORM_TYPES: [(&str, UniformType); 7] = [
    ("F32", UniformType::F32),
    ("I32", UniformType::I32),
    ("U32", UniformType::U32),
    ("Vec2", UniformType::Vec2),
    ("Vec3", UniformType::Vec3),
    ("Vec4", UniformType::Vec4),
    ("Mat4", UniformType::Mat4),
];

/// A `UniformType` from its name (`"F32"`, `"Vec4"`, ...).
pub(crate) fn uniform_type(type_name: &str) -> LuaResult<UniformType> {
    lookup_name(&UNIFORM_TYPES, type_name, "uniform type")
}

/// The name of each entry in `table`, for error messages: `"Alpha", "Add", ...`.
fn quoted_names<Value>(table: &[(&str, Value)]) -> String {
    table
        .iter()
        .map(|(name, _)| format!("\"{name}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Looks `name` up in `table`, or returns an error naming it and listing the valid names.
fn lookup_name<Value: Copy>(table: &[(&str, Value)], name: &str, kind: &str) -> LuaResult<Value> {
    table
        .iter()
        .find(|(entry_name, _)| *entry_name == name)
        .map(|(_, value)| *value)
        .ok_or_else(|| {
            LuaError::runtime(format!(
                "unknown {kind} '{name}' (use {})",
                quoted_names(table)
            ))
        })
}

/// Converts a blend mode name such as `"Alpha"` or `"Add"`.
///
/// # Errors
///
/// Returns a Lua runtime error naming the unknown mode.
pub(crate) fn blend_mode(mode_name: &str) -> LuaResult<BlendMode> {
    lookup_name(&BLEND_MODES, mode_name, "blend mode")
}

/// The name of a blend mode, or `"Custom"` for one built in Rust rather than from a name.
pub(crate) fn blend_mode_name(mode: BlendMode) -> &'static str {
    BLEND_MODES
        .iter()
        .find(|(_, named_mode)| *named_mode == mode)
        .map_or("Custom", |(name, _)| name)
}

/// Converts a sampler name: `"Nearest"` (crisp pixels) or `"Linear"` (smooth), both clamping
/// at the edges.
///
/// # Errors
///
/// Returns a Lua runtime error naming the unknown sampler.
pub(crate) fn sampler(sampler_name: &str) -> LuaResult<Sampler> {
    match sampler_name {
        "Nearest" => Ok(Sampler::nearest_clamp()),
        "Linear" => Ok(Sampler::linear_clamp()),
        unknown_name => Err(LuaError::runtime(format!(
            "unknown sampler '{unknown_name}' (use \"Nearest\" or \"Linear\")"
        ))),
    }
}

/// Converts a text alignment name: `"Begin"`, `"Middle"` or `"End"`.
///
/// # Errors
///
/// Returns a Lua runtime error naming the unknown alignment.
pub(crate) fn text_align(align_name: &str) -> LuaResult<TextAlign> {
    match align_name {
        "Begin" => Ok(TextAlign::Begin),
        "Middle" => Ok(TextAlign::Middle),
        "End" => Ok(TextAlign::End),
        unknown_name => Err(LuaError::runtime(format!(
            "unknown text alignment '{unknown_name}' (use \"Begin\", \"Middle\" or \"End\")"
        ))),
    }
}

/// Converts a modifier name: `"Shift"`, `"Control"`, `"Alt"` or `"Meta"`.
///
/// # Errors
///
/// Returns a Lua runtime error naming the unknown modifier.
pub(crate) fn modifier(modifier_name: &str) -> LuaResult<ModifiersState> {
    lookup_name(&MODIFIERS, modifier_name, "modifier")
}

fn unknown_button_error(button_name: &str) -> LuaError {
    LuaError::runtime(format!(
        "unknown mouse button '{button_name}' (use \"Left\", \"Right\", \"Middle\", \"Back\", \"Forward\" or \"Button6\" to \"Button32\")"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names_convert_to_key_codes() {
        let lua = Lua::new();
        assert_eq!(key_code(&lua, "KeyA".into()).unwrap(), KeyCode::KeyA);
        assert_eq!(
            key_code(&lua, "ArrowLeft".into()).unwrap(),
            KeyCode::ArrowLeft
        );
    }

    #[test]
    fn gamepad_names_round_trip() {
        for (name, button) in GAMEPAD_BUTTONS {
            assert_eq!(gamepad_button(name).unwrap(), button);
            assert_eq!(gamepad_button_name(button), name);
        }
        for (name, axis) in GAMEPAD_AXES {
            assert_eq!(gamepad_axis(name).unwrap(), axis);
            assert_eq!(gamepad_axis_name(axis), name);
        }
        assert_eq!(gamepad_button_name(GamepadButton::Unknown), "Unknown");
        let error = gamepad_button("A").unwrap_err();
        assert!(
            error.to_string().contains("unknown gamepad button 'A'"),
            "{error}"
        );
    }

    #[test]
    fn logical_key_names() {
        let lua = Lua::new();
        assert_eq!(logical_key(&lua, "a").unwrap(), Key::Character("a".into()));
        assert_eq!(logical_key(&lua, "é").unwrap(), Key::Character("é".into()));
        assert_eq!(
            logical_key(&lua, "Enter").unwrap(),
            Key::Named(NamedKey::Enter)
        );
        assert_eq!(
            logical_key(&lua, "Space").unwrap(),
            Key::Character(" ".into())
        );
        assert_eq!(logical_key(&lua, " ").unwrap(), Key::Character(" ".into()));
        let error = logical_key(&lua, "Entr").unwrap_err();
        assert!(error.to_string().contains("'Entr'"), "{error}");
        assert!(logical_key(&lua, "").is_err());
        for key in [
            Key::Character("A".into()),
            Key::Character(" ".into()),
            Key::Named(NamedKey::ArrowLeft),
        ] {
            let name: String = lua.unpack(logical_key_name(&lua, &key).unwrap()).unwrap();
            assert_eq!(logical_key(&lua, &name).unwrap(), key, "{name} round-trips");
        }
    }

    #[test]
    fn unknown_key_names_name_the_key_in_the_error() {
        let lua = Lua::new();
        let error = key_code(&lua, "Spacee".into()).unwrap_err();
        assert!(error.to_string().contains("Spacee"));
    }

    #[test]
    fn mouse_button_names() {
        let lua = Lua::new();
        assert_eq!(
            mouse_button(&lua, "Left".into()).unwrap(),
            MouseButton::Left
        );
        assert_eq!(
            mouse_button(&lua, "Forward".into()).unwrap(),
            MouseButton::Forward
        );
        assert_eq!(
            mouse_button(&lua, "Button6".into()).unwrap(),
            MouseButton::Button6
        );
        assert!(mouse_button(&lua, "Leftt".into()).is_err());
    }

    #[test]
    fn blend_mode_names_round_trip() {
        for (mode_name, _) in BLEND_MODES {
            assert_eq!(blend_mode_name(blend_mode(mode_name).unwrap()), mode_name);
        }
        let error = blend_mode("ALPHA").unwrap_err();
        assert!(error.to_string().contains("'ALPHA'"), "{error}");
    }

    #[test]
    fn sampler_align_and_modifier_names() {
        assert!(sampler("Nearest").is_ok() && sampler("Linear").is_ok());
        assert!(sampler("nearest").is_err());
        assert_eq!(text_align("Middle").unwrap(), TextAlign::Middle);
        assert!(text_align("Center").is_err());
        assert_eq!(modifier("Control").unwrap(), ModifiersState::CONTROL);
        assert!(modifier("Ctrl").is_err());
    }
}
