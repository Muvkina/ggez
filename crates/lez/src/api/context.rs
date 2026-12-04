//! Registers ggez's `Context` as Lua userdata, and defines [`ContextHandle`].
//!
//! `Context` is registered at runtime with `register_userdata_type` instead of a newtype:
//! each hook call lends it to Lua with `scope.create_any_userdata_ref_mut`, which keeps its
//! `TypeId`, so it can be borrowed back with `borrow_scoped` / `borrow_mut_scoped`.
//!
//! Scripts reach most of ctx through namespace fields (`ctx.time`, `ctx.keyboard`,
//! `ctx.mouse`, `ctx.window`, `ctx.graphics`, `ctx.audio`, `ctx.fs`). Each namespace is a small userdata holding a
//! [`ContextHandle`]; its methods borrow `Context` only for the duration of one call.

use ggez::Context;
use mlua::{
    AnyUserData, FromLua, Lua, Result as LuaResult, UserData, UserDataFields, UserDataMethods,
    Value,
};

use super::{audio, fs, gamepad, graphics, input, time, window};
use crate::values::conversion_error;

/// A handle to the ctx userdata.
///
/// Holding one doesn't keep `Context` borrowed: [`ContextHandle::with`] and
/// [`ContextHandle::with_mut`] borrow it only for the closure. Once the hook that lent ctx to
/// Lua returns, both fail with a Lua error, so a script that keeps `ctx.mouse` (or ctx itself)
/// in a global gets an error instead of undefined behavior.
pub(crate) struct ContextHandle(AnyUserData);

impl ContextHandle {
    /// Runs `read` with shared access to the `Context`.
    pub(crate) fn with<R>(&self, read: impl FnOnce(&Context) -> R) -> LuaResult<R> {
        // ctx is ref-scoped userdata: only the *_scoped borrows work on it. A plain `borrow`
        // returns a type mismatch.
        self.0.borrow_scoped::<Context, R>(read)
    }

    /// Runs `modify` with exclusive access to the `Context`.
    pub(crate) fn with_mut<R>(&self, modify: impl FnOnce(&mut Context) -> R) -> LuaResult<R> {
        self.0.borrow_mut_scoped::<Context, R>(modify)
    }
}

/// Lets bindings take ctx as an argument, e.g. `canvas:finish(ctx)`.
impl FromLua for ContextHandle {
    fn from_lua(value: Value, _lua: &Lua) -> LuaResult<Self> {
        match value {
            Value::UserData(userdata) => Ok(ContextHandle(userdata)),
            other => Err(conversion_error(&other, "Context")),
        }
    }
}

/// Adds a namespace field such as `ctx.mouse`. Each access creates a small `Namespace`
/// userdata holding a [`ContextHandle`]; `make_namespace` is usually the tuple-struct
/// constructor, e.g. `MouseApi`.
pub(crate) fn add_namespace<Namespace: UserData + 'static>(
    fields: &mut impl UserDataFields<Context>,
    name: &str,
    make_namespace: fn(ContextHandle) -> Namespace,
) {
    fields.add_field_function_get(name, move |lua, ctx_userdata: AnyUserData| {
        lua.create_userdata(make_namespace(ContextHandle(ctx_userdata)))
    });
}

/// Registers `Context`: one namespace field per feature module, plus `ctx:request_quit()`.
pub(crate) fn register(lua: &Lua) -> LuaResult<()> {
    lua.register_userdata_type::<Context>(|registry| {
        time::add_context_fields(registry);
        input::add_context_fields(registry);
        window::add_context_fields(registry);
        graphics::add_context_fields(registry);
        audio::add_context_fields(registry);
        fs::add_context_fields(registry);
        gamepad::add_context_fields(registry);
        // The only method directly on ctx: it ends the game, not one feature's concern.
        registry.add_method_mut("request_quit", |_lua, ctx, ()| {
            ctx.request_quit();
            Ok(())
        });
    })
}
