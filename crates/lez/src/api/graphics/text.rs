//! `LText`, `ctx.graphics:new_text(content)` and `ctx.graphics:load_font(name, path)`.

use ggez::glam::Vec2;
use ggez::graphics::{FontData, Text, TextLayout};
use mlua::{Result as LuaResult, UserData, UserDataMethods, Value};

use super::GraphicsApi;
use crate::api::context::ContextHandle;
use crate::error::GameResultExt;
use crate::values::{LBool, LTextFragment, check_text_scale, conversion_error, text_align};

/// A ggez `Text`.
#[derive(Clone)]
pub struct LText(pub Text);

impl UserData for LText {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        methods.add_method_mut("set_scale", |_lua, this, scale: f32| {
            this.0.set_scale(check_text_scale(scale)?);
            Ok(())
        });
        // A font name from `ctx.graphics:load_font`, or ggez's built-in "LiberationMono-Regular".
        methods.add_method_mut("set_font", |_lua, this, font_name: String| {
            this.0.set_font(font_name);
            Ok(())
        });
        // Returns two numbers: `local width, height = text:measure(ctx)`.
        methods.add_method("measure", |_lua, this, ctx_handle: ContextHandle| {
            let size = ctx_handle.with(|ctx| this.0.measure(ctx))?.lua()?;
            Ok((size.x, size.y))
        });
        // A string or a `{ text, font?, scale?, color? }` fragment.
        methods.add_method_mut("add", |_lua, this, fragment: LTextFragment| {
            this.0.add(fragment.0);
            Ok(())
        });
        methods.add_method_mut("clear", |_lua, this, ()| {
            this.0.clear();
            Ok(())
        });
        // All fragments' text joined together.
        methods.add_method("contents", |_lua, this, ()| Ok(this.0.contents()));
        // The box the text is laid out in; `math.huge` means unbounded (the default).
        methods.add_method_mut("set_bounds", |_lua, this, (width, height): (f32, f32)| {
            this.0.set_bounds(Vec2::new(width, height));
            Ok(())
        });
        // Whether lines wrap at the bounds' width (default true).
        methods.add_method_mut("set_wrap", |_lua, this, wrap: LBool| {
            this.0.set_wrap(wrap.0);
            Ok(())
        });
        // Alignment relative to the draw position: with "Middle", the text is centered on it
        // rather than starting at it.
        methods.add_method_mut(
            "set_layout",
            |_lua, this, (horizontal, vertical): (String, Option<String>)| {
                let layout = TextLayout {
                    h_align: text_align(&horizontal)?,
                    v_align: text_align(vertical.as_deref().unwrap_or("Begin"))?,
                };
                this.0.set_layout(layout);
                Ok(())
            },
        );
    }
}

/// Builds a `Text` from a string or an array of fragments.
fn text_from_content(content: Value) -> LuaResult<Text> {
    match content {
        Value::String(plain_text) => Ok(Text::new(plain_text.to_str()?.to_owned())),
        Value::Table(fragment_list) => {
            let mut text = Text::default();
            for fragment in fragment_list.sequence_values::<LTextFragment>() {
                text.add(fragment?.0);
            }
            Ok(text)
        }
        other => Err(conversion_error(&other, "string or { TextFragment }")),
    }
}

/// Adds the text constructors to `ctx.graphics`.
pub(super) fn add_graphics_methods(methods: &mut impl UserDataMethods<GraphicsApi>) {
    // `new_text(content)`: a string, or an array of fragments (strings or
    // `{ text, font?, scale?, color? }` tables). It doesn't need ctx, but lives with the other
    // constructors so every graphics object is created the same way.
    methods.add_method("new_text", |_lua, _graphics, content: Value| {
        text_from_content(content).map(LText)
    });
    // `load_font(name, path)`: loads a TTF/OTF file from the project and registers it under
    // `name` for `text:set_font(name)` and fragments. Loading a name again replaces it.
    methods.add_method(
        "load_font",
        |_lua, graphics, (font_name, path): (String, String)| {
            graphics
                .0
                .with_mut(|ctx| {
                    let font_data = FontData::from_path(ctx, &path)?;
                    ctx.gfx.add_font(&font_name, font_data);
                    Ok(())
                })?
                .lua()
        },
    );
}
