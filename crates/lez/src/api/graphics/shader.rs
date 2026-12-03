//! `LShader` and `LShaderParams`, with their constructors `ctx.graphics:new_shader(...)` and
//! `ctx.graphics:new_shader_params(...)`. Canvases bind them with `set_shader` and
//! `set_shader_params` (`canvas.rs`).

use ggez::graphics::{DynamicShaderParams, Image, Sampler, Shader, ShaderBuilder};
use mlua::{
    Error as LuaError, Lua, Result as LuaResult, Table, UserData, UserDataMethods, UserDataRef,
    Value,
};

use super::{GraphicsApi, LImage};
use crate::api::context::ContextHandle;
use crate::error::GameResultExt;
use crate::values::{LUniformLayout, reject_unknown_keys, sampler, uniform_value};

/// A compiled ggez `Shader`. Cloning is cheap: clones share the GPU modules.
#[derive(Clone)]
pub struct LShader(pub Shader);

impl UserData for LShader {}

/// ggez `DynamicShaderParams`: uniforms laid out by a Lua schema, plus images and samplers.
pub struct LShaderParams(pub DynamicShaderParams);

impl UserData for LShaderParams {
    fn add_methods<Methods: UserDataMethods<Self>>(methods: &mut Methods) {
        // `set_uniforms(ctx, { name = value, ... })`: changes the named uniforms (the rest keep
        // their values) and uploads them. Like ggez, a canvas only sees the new values after
        // `canvas:set_shader_params(params)` is called again.
        methods.add_method_mut(
            "set_uniforms",
            |lua, this, (ctx_handle, values): (ContextHandle, Table)| {
                set_uniforms(lua, &mut this.0, values)?;
                ctx_handle.with_mut(|ctx| this.0.upload(ctx))
            },
        );
    }
}

/// Sets every `name = value` pair of `values` on `params` without uploading.
fn set_uniforms(lua: &Lua, params: &mut DynamicShaderParams, values: Table) -> LuaResult<()> {
    for pair in values.pairs::<String, Value>() {
        let (name, value) = pair?;
        let field = params.layout().field(&name).cloned().ok_or_else(|| {
            let known_names: Vec<&str> = params
                .layout()
                .fields()
                .iter()
                .map(|field| field.name())
                .collect();
            LuaError::runtime(format!(
                "the shader params have no uniform '{name}' (they have: {})",
                known_names.join(", ")
            ))
        })?;
        params
            .set(&name, uniform_value(lua, value, &field)?)
            .lua()?;
    }
    Ok(())
}

/// The keys `new_shader`'s table may have: a path or WGSL code per stage.
const SHADER_KEYS: [&str; 4] = ["vertex", "fragment", "vertex_code", "fragment_code"];

/// The keys `new_shader_params`' options table may have.
const SHADER_PARAMS_KEYS: [&str; 2] = ["images", "samplers"];

/// Adds the shader constructors to `ctx.graphics`.
pub(super) fn add_graphics_methods(methods: &mut impl UserDataMethods<GraphicsApi>) {
    // `new_shader({ vertex?, fragment?, vertex_code?, fragment_code? })`: `vertex`/`fragment`
    // are WGSL file paths in the project, `*_code` WGSL source. A stage left out uses ggez's
    // default. Invalid WGSL is an error with the compiler's message.
    methods.add_method("new_shader", |_lua, graphics, sources: Table| {
        reject_unknown_keys(&sources, &SHADER_KEYS, "shader sources")?;
        let vertex = stage_source(&sources, "vertex")?;
        let fragment = stage_source(&sources, "fragment")?;
        if vertex.is_none() && fragment.is_none() {
            return Err(LuaError::runtime(
                "new_shader needs a vertex or fragment shader (vertex, fragment, vertex_code or fragment_code)",
            ));
        }
        let mut builder = ShaderBuilder::new();
        builder = match &vertex {
            Some(StageSource::Path(path)) => builder.vertex_path(path),
            Some(StageSource::Code(code)) => builder.vertex_code(code),
            None => builder,
        };
        builder = match &fragment {
            Some(StageSource::Path(path)) => builder.fragment_path(path),
            Some(StageSource::Code(code)) => builder.fragment_code(code),
            None => builder,
        };
        graphics
            .0
            .with(|ctx| builder.build(ctx))?
            .lua()
            .map(LShader)
    });

    // `new_shader_params(schema, { images?, samplers? }?)`: uniforms laid out by `schema` (see
    // `LUniformLayout`), all zero until `set_uniforms`. In the shader they're bind group 3:
    // binding 0 the uniform struct, then the images, then the samplers (sampler names like
    // `canvas:set_sampler`'s).
    methods.add_method(
        "new_shader_params",
        |_lua, graphics, (layout, options): (LUniformLayout, Option<Table>)| {
            let mut images: Vec<Image> = Vec::new();
            let mut samplers: Vec<Sampler> = Vec::new();
            if let Some(options) = options {
                reject_unknown_keys(&options, &SHADER_PARAMS_KEYS, "shader params options")?;
                if let Some(image_list) =
                    options.get::<Option<Vec<UserDataRef<LImage>>>>("images")?
                {
                    // `Image` clones are cheap handles to the same GPU texture.
                    images = image_list.iter().map(|image| image.0.clone()).collect();
                }
                if let Some(sampler_names) = options.get::<Option<Vec<String>>>("samplers")? {
                    samplers = sampler_names
                        .iter()
                        .map(|sampler_name| sampler(sampler_name))
                        .collect::<LuaResult<_>>()?;
                }
            }
            let image_refs: Vec<&Image> = images.iter().collect();
            graphics.0.with_mut(|ctx| {
                LShaderParams(DynamicShaderParams::new(
                    ctx,
                    layout.0,
                    &image_refs,
                    &samplers,
                    false,
                ))
            })
        },
    );
}

/// Where one shader stage's WGSL comes from.
enum StageSource {
    Path(String),
    Code(String),
}

/// The source of `stage` ("vertex" or "fragment") from `new_shader`'s table: the path key, the
/// `_code` key, or neither. Both is an error.
fn stage_source(sources: &Table, stage: &str) -> LuaResult<Option<StageSource>> {
    let code_key = format!("{stage}_code");
    let path = sources.get::<Option<String>>(stage)?;
    let code = sources.get::<Option<String>>(code_key.as_str())?;
    match (path, code) {
        (Some(_), Some(_)) => Err(LuaError::runtime(format!(
            "new_shader takes '{stage}' (a path) or '{code_key}' (WGSL code), not both"
        ))),
        (Some(path), None) => Ok(Some(StageSource::Path(path))),
        (None, Some(code)) => Ok(Some(StageSource::Code(code))),
        (None, None) => Ok(None),
    }
}
