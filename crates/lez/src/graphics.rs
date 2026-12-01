use ggez::{
    Context,
    graphics::{Canvas, Drawable, Image, Mesh, Text},
};
use mlua::{
    AnyUserData, Error as LuaError, FromLua, Function, Lua, Result as LuaResult, UserData,
    UserDataMethods, UserDataRef, Value,
};

pub struct LCanvas(pub Option<Canvas>); // Option lets finish() take it by value

impl LCanvas {
    fn get(&mut self) -> LuaResult<&mut Canvas> {
        self.0
            .as_mut()
            .ok_or_else(|| LuaError::runtime("canvas already finished"))
    }
}

// `Canvas::draw` takes `&impl Drawable`, so "any drawable" is just a chain of
// typed borrows on the AnyUserData argument (see `draw` below). Add one arm per
// drawable type (InstanceArray, Quad, …) as you bind them.

impl UserData for LCanvas {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_function(
            "draw",
            |lua, (this, drawable, param): (AnyUserData, Value, Value)| {
                // 1. Lua-defined drawable: call drawable:draw(canvas, param) with no borrow held
                let custom = match &drawable {
                    Value::Table(table) => table.get::<Option<Function>>("draw")?, // follows __index, so metatable "classes" work
                    _ => None,
                };
                if let Some(funct) = custom {
                    return funct.call::<()>((drawable, this, param));
                }

                // 2. Built-in drawable: now borrow the canvas mutably
                let param = LDrawParam::from_lua(param, lua)?;
                let mut canvas = this.borrow_mut::<LCanvas>()?;
                let canvas = canvas.get()?;
                let Value::UserData(ud) = drawable else {
                    return Err(LuaError::runtime("canvas:draw expects a drawable"));
                };
                if let Ok(img) = ud.borrow::<LImage>() {
                    canvas.draw(&img.0, param.0)
                } else if let Ok(mesh) = ud.borrow::<LMesh>() {
                    canvas.draw(&mesh.0, param.0)
                } else if let Ok(text) = ud.borrow::<LText>() {
                    canvas.draw(&text.0, param.0)
                } else {
                    return Err(LuaError::runtime("canvas:draw expects a drawable"));
                }
                Ok(())
            },
        );

        methods.add_method_mut("finish", |_, this, ctx: AnyUserData| {
            let canvas = this
                .0
                .take()
                .ok_or_else(|| LuaError::runtime("canvas already finished"))?;
            // ref-scoped userdata: must use *_scoped borrow (plain borrow_mut -> TypeMismatch)
            ctx.borrow_mut_scoped::<Context, _>(|ctx| canvas.finish(ctx))?
                .lua()
        });
    }
}

use ggez::graphics::DrawMode;

use crate::convert::{GameResultExt, LDrawParam};

pub struct LDrawMode(pub DrawMode);
impl FromLua for LDrawMode {
    fn from_lua(v: Value, _: &Lua) -> LuaResult<Self> {
        match v {
            Value::String(s) if s.to_str()? == "fill" => Ok(LDrawMode(DrawMode::fill())),
            Value::String(s) if s.to_str()? == "line" => Ok(LDrawMode(DrawMode::stroke(1.0))),
            Value::Number(w) => Ok(LDrawMode(DrawMode::stroke(w as f32))),
            Value::Integer(w) => Ok(LDrawMode(DrawMode::stroke(w as f32))),
            _ => Err(LuaError::runtime(
                "draw mode must be \"fill\", \"line\" or a stroke width",
            )),
        }
    }
}

#[derive(Clone)]
pub struct LImage(pub Image); // Image: Clone (cheap; shares the GPU texture)
#[derive(Clone)]
pub struct LMesh(pub Mesh); // Mesh: Clone ("Cheap to clone", mesh.rs:52)
#[derive(Clone)]
pub struct LText(pub Text);

impl UserData for LImage {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        methods.add_method("width", |_, this, ()| Ok(this.0.width()));
        methods.add_method("height", |_, this, ()| Ok(this.0.height()));
        methods.add_method(
            "uv_rect",
            |_, this, (x, y, width, height): (u32, u32, u32, u32)| {
                let rect = this.0.uv_rect(x, y, width, height);
                Ok((rect.x, rect.y, rect.w, rect.h)) // or LRect with an IntoLua impl
            },
        );
    }
}

impl UserData for LText {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        methods.add_method_mut("set_scale", |_, this, scale: f32| {
            this.0.set_scale(scale);
            Ok(())
        });
        methods.add_method_mut("set_font", |_, this, font_name: String| {
            this.0.set_font(font_name);
            Ok(())
        });
        // methods that need ctx take it as AnyUserData and use a *_scoped borrow
        methods.add_method("measure", |_, this, ctx_userdata: AnyUserData| {
            let size = ctx_userdata
                .borrow_scoped::<Context, _>(|ctx| this.0.measure(ctx))?
                .lua()?;
            Ok((size.x, size.y))
        });
    }
}
