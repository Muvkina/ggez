//! `LText`. The constructor (`ctx:new_text`) is added here.

use ggez::Context;
use ggez::graphics::Text;
use mlua::{AnyUserData, UserData, UserDataMethods};

use crate::error::GameResultExt;

/// A ggez `Text`.
#[derive(Clone)]
pub struct LText(pub Text);

impl UserData for LText {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        methods.add_method_mut("set_scale", |_lua, this, scale: f32| {
            this.0.set_scale(scale);
            Ok(())
        });
        methods.add_method_mut("set_font", |_lua, this, font_name: String| {
            this.0.set_font(font_name);
            Ok(())
        });
        // Methods that need ctx take it as `AnyUserData` and use a *_scoped borrow.
        methods.add_method("measure", |_lua, this, ctx_userdata: AnyUserData| {
            let size = ctx_userdata
                .borrow_scoped::<Context, _>(|ctx| this.0.measure(ctx))?
                .lua()?;
            Ok((size.x, size.y))
        });
    }
}
