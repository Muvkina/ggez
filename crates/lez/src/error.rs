//! Conversions between ggez's `GameError` and mlua's `Error`.

use ggez::{GameError, GameResult};
use mlua::{Error as LuaError, Result as LuaResult};

/// Converts a ggez error into a Lua error, so it shows up in the script's traceback.
pub fn lua_err(game_error: GameError) -> LuaError {
    LuaError::external(game_error)
}

/// Converts a Lua error into a ggez error, keeping Luau's message and traceback text.
pub fn game_err(lua_error: LuaError) -> GameError {
    GameError::CustomError(lua_error.to_string())
}

/// Lets bindings write `ggez_call().lua()` to turn a `GameResult` into a Lua result.
pub trait GameResultExt<T> {
    /// Converts the error with [`lua_err`].
    fn lua(self) -> LuaResult<T>;
}

impl<T> GameResultExt<T> for GameResult<T> {
    fn lua(self) -> LuaResult<T> {
        self.map_err(lua_err)
    }
}

/// Human-readable text for a `GameError`, for printing to the terminal.
///
/// Lua errors arrive as `GameError::CustomError` holding Luau's message and stack traceback.
/// This returns that text unchanged, so the traceback prints over multiple lines instead of
/// the single escaped line that `{:?}` produces.
pub fn describe_error(game_error: &GameError) -> String {
    match game_error {
        GameError::CustomError(message) => message.clone(),
        other_error => other_error.to_string(),
    }
}
