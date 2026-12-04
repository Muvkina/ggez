use std::{marker::PhantomData, num::NonZeroU64};

use crate::{context::Has, Context, GameError, GameResult};

use super::{
    context::GraphicsContext,
    gpu::{bind_group::BindGroupBuilder, growing::GrowingBufferArena},
    image::Image,
    sampler::Sampler,
};
use crevice::std140::Std140;

#[derive(Debug, PartialEq, Eq)]
enum ShaderSource<'a> {
    None,
    Path(&'a str),
    Code(&'a str),
}

/// Builder pattern for assembling shaders.
#[derive(Debug)]
pub struct ShaderBuilder<'a> {
    fs: ShaderSource<'a>,
    vs: ShaderSource<'a>,
}

impl<'a> ShaderBuilder<'a> {
    /// Create a new builder with no associated shader code.
    pub fn new() -> Self {
        ShaderBuilder {
            fs: ShaderSource::None,
            vs: ShaderSource::None,
        }
    }

    /// Use this wgsl code as both a vertex and fragment shader.
    pub fn from_code(source: &'a str) -> Self {
        ShaderBuilder {
            fs: ShaderSource::Code(source),
            vs: ShaderSource::Code(source),
        }
    }

    /// Use a single wgsl resource as both a vertex and fragment shader.
    pub fn from_path(path: &'a str) -> Self {
        ShaderBuilder {
            fs: ShaderSource::Path(path),
            vs: ShaderSource::Path(path),
        }
    }

    /// Use this wgsl shader code for the fragment shader.
    #[must_use]
    pub fn fragment_code(self, source: &'a str) -> Self {
        ShaderBuilder {
            fs: ShaderSource::Code(source),
            vs: self.vs,
        }
    }
    /// Use this wgsl code resource path for the fragment shader.
    #[must_use]
    pub fn fragment_path(self, path: &'a str) -> Self {
        ShaderBuilder {
            fs: ShaderSource::Path(path),
            vs: self.vs,
        }
    }

    /// Use this wgsl shader code for the vertex shader.
    #[must_use]
    pub fn vertex_code(self, source: &'a str) -> Self {
        ShaderBuilder {
            fs: self.fs,
            vs: ShaderSource::Code(source),
        }
    }

    /// Use this wgsl code resource path for the vertex shader.
    #[must_use]
    pub fn vertex_path(self, path: &'a str) -> Self {
        ShaderBuilder {
            fs: self.fs,
            vs: ShaderSource::Path(path),
        }
    }

    /// Create a Shader from the builder.
    ///
    /// # Errors
    ///
    /// `ShaderCompileError` with the compiler's message for invalid WGSL. In browsers the
    /// error can't be waited for, so it's logged instead and the build succeeds; drawing with
    /// the shader then fails.
    pub fn build(self, gfx: &impl Has<GraphicsContext>) -> GameResult<Shader> {
        let gfx = gfx.retrieve();
        let load = |source: &str| -> GameResult<Option<wgpu::ShaderModule>> {
            compile_wgsl(&gfx.wgpu.device, source).map(Some)
        };
        let load_resource = |path: &str| -> GameResult<Option<wgpu::ShaderModule>> {
            let encoded = gfx.fs.read(path)?;
            load(&String::from_utf8(encoded).map_err(GameError::ShaderEncodingError)?)
        };
        let load_any = |source| -> GameResult<Option<wgpu::ShaderModule>> {
            match source {
                ShaderSource::Code(source) => load(source),
                ShaderSource::Path(source) => load_resource(source),
                ShaderSource::None => Ok(None),
            }
        };
        Ok(if self.vs == self.fs {
            let module = load_any(self.vs)?;
            Shader {
                vs_module: module.clone(),
                fs_module: module,
            }
        } else {
            Shader {
                vs_module: load_any(self.vs)?,
                fs_module: load_any(self.fs)?,
            }
        })
    }
}

/// Compiles `source`, returning invalid WGSL as an error right away. Without the error scope
/// it would reach the uncaptured-error handler and only be returned later, by the next canvas
/// `finish` (see `GraphicsContext::gpu_error`).
fn compile_wgsl(device: &wgpu::Device, source: &str) -> GameResult<wgpu::ShaderModule> {
    let error_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let error = error_scope.pop();
    // Natively the scope's result is ready at once.
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    if let Some(error) = pollster::block_on(error) {
        return Err(GameError::ShaderCompileError(error.to_string()));
    }
    // In browsers it arrives later, after this function has to return.
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    wasm_bindgen_futures::spawn_local(async move {
        if let Some(error) = error.await {
            log::error!("Shader compile error: {error}");
        }
    });
    Ok(module)
}

impl Default for ShaderBuilder<'_> {
    fn default() -> Self {
        Self::new()
    }
}

/// A custom shader that can be used to render with shader effects.
///
/// Custom vertex shaders receive draw and per-instance tint colors in sRGB. They
/// convert RGB channels to linear before multiplying by mesh vertex colors, which
/// are already linear. See `resources/vertex.wgsl` for conversion used by built-in shaders.
///
/// Plain draws (not instanced, not text) get their uniforms from an array at group 0, binding
/// 0: `var<storage, read> draws: array<DrawUniforms>`, indexed with
/// `@builtin(instance_index)`. The struct must declare every field of ggez's, in order, since
/// the array's stride depends on its size: `color`, `src_rect`, `transform` in 2D
/// (`resources/vertex.wgsl`), and `color`, `model_transform`, `camera_transform`,
/// `alpha_cutoff` in 3D (`resources/fancy.wgsl`). The array is visible to fragment shaders
/// too; pass the draw's index to them as a `@interpolate(flat)` varying.
///
/// A custom 3D vertex shader used with ggez's default 3D fragment stage must output
/// ```wgsl
/// struct VertexOutput {
///     @builtin(position) clip_position: vec4<f32>,
///     @location(0) tex_coord: vec2<f32>,
///     @location(1) color: vec4<f32>,
///     @location(2) vertex_color: vec4<f32>,
///     @location(3) @interpolate(flat) alpha_cutoff: f32,
/// }
/// ```
/// (`alpha_cutoff` from the draw's uniforms: fragments with a lower alpha are discarded).
///
/// The shader may have a user specified vertex module, fragment module, both,
/// or neither. The fragment module entry point must be named `fs_main`. The
/// vertex module entry point must be named `vs_main`. The vertex module must
/// have an output of type
/// ```wgsl
/// struct VertexOutput {
///     @builtin(position) position: vec4<f32>,
///     @location(0) uv: vec2<f32>,
///     @location(1) color: vec4<f32>,
/// }
/// ```
/// if the fragment module is left unspecified (default).
///
/// Produce a Shader using [`ShaderBuilder`].
///
/// Adapted from the `shader.rs` example:
/// ```rust
/// use ggez::*;
/// use ggez::graphics::*;
/// use crevice::std140::AsStd140;
///
/// #[derive(AsStd140)]
/// struct Dim {
///     rate: f32,
/// }
///
/// struct MainState {}
///
/// impl event::EventHandler for MainState {
/// #   fn update(&mut self, _ctx: &mut Context) -> GameResult { Ok(()) }
///     fn draw(&mut self, ctx: &mut Context) -> GameResult {
///         let mut canvas = graphics::Canvas::from_frame(ctx, Color::BLACK);
///         let dim = Dim { rate: 0.5 };
///         // NOTE: This is for simplicity; do not recreate your shader every frame like this!
///         //       For more info look at the full example.
///         let shader = ShaderBuilder::new()
///             .fragment_code(include_str!("../../resources/dimmer.wgsl"))
///             .build(&mut ctx.gfx)?;
///         let mut params = ShaderParamsBuilder::new(&dim).build(ctx);
///         params.set_uniforms(ctx, &dim);
///
///         canvas.set_shader(&shader);
///         canvas.set_shader_params(&params);
///         // draw something...
///         canvas.finish(ctx)
///     }
///
///     /* ... */
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Shader {
    pub(crate) vs_module: Option<wgpu::ShaderModule>,
    pub(crate) fs_module: Option<wgpu::ShaderModule>,
}

impl Shader {
    /// Get the underlying vertex shader module for wgpu
    pub fn vs_module(&self) -> Option<&wgpu::ShaderModule> {
        if let Some(vs_module) = &self.vs_module {
            Some(vs_module)
        } else {
            None
        }
    }

    /// Get the underlying fragment shader module for wgpu
    pub fn fs_module(&self) -> Option<&wgpu::ShaderModule> {
        if let Some(fs_module) = &self.fs_module {
            Some(fs_module)
        } else {
            None
        }
    }
}

use crevice::std140::AsStd140;

/// Shader parameters a canvas can bind at group 3: [`ShaderParams`] (uniforms from a Rust
/// struct) or [`DynamicShaderParams`] (uniforms from a [`UniformLayout`] built at runtime).
///
/// Sealed: only ggez's parameter types implement it.
pub trait AnyShaderParams: private::Sealed {
    /// The bind group, its layout and the uniforms' dynamic offset.
    #[doc(hidden)]
    fn binding(&self) -> (wgpu::BindGroup, wgpu::BindGroupLayout, u32);
}

mod private {
    pub trait Sealed {}
}

/// A builder for [`ShaderParams`]
#[derive(Debug)]
pub struct ShaderParamsBuilder<'a, Uniforms: AsStd140> {
    uniforms: &'a Uniforms,
    images: &'a [&'a Image],
    samplers: &'a [Sampler],
    images_vs_visible: bool,
}

impl<'a, Uniforms: AsStd140> ShaderParamsBuilder<'a, Uniforms> {
    /// Creates a new builder for [`ShaderParams`].
    ///
    /// # Arguments
    ///
    /// * `uniforms` - Initial uniforms.
    pub fn new(uniforms: &'a Uniforms) -> Self {
        ShaderParamsBuilder {
            uniforms,
            images: &[],
            samplers: &[],
            images_vs_visible: false,
        }
    }

    /// Provides images to the shaders.
    ///
    /// # Arguments
    ///
    /// * `vs_visible` - If the images should also be visible to the vertex shader, rather
    ///   than just the fragment shader.
    #[must_use]
    pub fn images(
        self,
        images: &'a [&'a Image],
        samplers: &'a [Sampler],
        vs_visible: bool,
    ) -> Self {
        ShaderParamsBuilder {
            uniforms: self.uniforms,
            images,
            samplers,
            images_vs_visible: vs_visible,
        }
    }

    /// Produce a [`ShaderParams`] from the builder.
    pub fn build(self, ctx: &mut Context) -> ShaderParams<Uniforms> {
        let uniforms = self.uniforms.as_std140();
        ShaderParams {
            core: ShaderParamsCore::new(
                ctx,
                uniforms.as_bytes(),
                self.images,
                self.samplers,
                self.images_vs_visible,
            ),
            _marker: PhantomData,
        }
    }
}

/// Parameters that can be passed to a custom shader, including uniforms, images, and samplers.
///
/// Create with [`ShaderParamsBuilder`]. For uniforms whose layout is only known at runtime (for
/// example from a script), use [`DynamicShaderParams`].
///
/// These parameters are bound to group 3. With WGSL, for example,
/// ```rust,ignore
/// ggez::graphics::ShaderParamsBuilder::new(&my_uniforms)
///     .images(&[&image1, &image2], &[sampler1], false)
///     .build(&mut ctx.gfx)
/// ```
/// Corresponds to...
/// ```ignore
/// @group(3) @binding(0)
/// var<uniform> my_uniforms: MyUniforms;
/// @group(3) @binding(1)
/// var image1: texture_2d<f32>;
/// @group(3) @binding(2)
/// var image2: texture_2d<f32>;
/// @group(3) @binding(3)
/// var sampler1: sampler;
/// ```
#[derive(Debug)]
pub struct ShaderParams<Uniforms: AsStd140> {
    core: ShaderParamsCore,
    _marker: PhantomData<Uniforms>,
}

impl<Uniforms: AsStd140> ShaderParams<Uniforms> {
    /// Updates the uniform data.
    ///
    /// When called, [`Canvas::set_shader_params`] (or [`Canvas::set_text_shader_params`]) **needs to be called again** for the new uniforms to take effect.
    pub fn set_uniforms(&mut self, ctx: &mut Context, uniforms: &Uniforms) {
        self.core.upload(ctx, uniforms.as_std140().as_bytes());
    }
}

impl<Uniforms: AsStd140> private::Sealed for ShaderParams<Uniforms> {}

impl<Uniforms: AsStd140> AnyShaderParams for ShaderParams<Uniforms> {
    fn binding(&self) -> (wgpu::BindGroup, wgpu::BindGroupLayout, u32) {
        self.core.binding()
    }
}

/// The type of one uniform in a [`UniformLayout`], named after its WGSL type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UniformType {
    /// `f32`
    F32,
    /// `i32`
    I32,
    /// `u32`
    U32,
    /// `vec2<f32>`
    Vec2,
    /// `vec3<f32>`
    Vec3,
    /// `vec4<f32>`
    Vec4,
    /// `mat4x4<f32>`
    Mat4,
}

impl UniformType {
    /// The type's name in WGSL, e.g. for error messages.
    pub fn wgsl_name(self) -> &'static str {
        match self {
            UniformType::F32 => "f32",
            UniformType::I32 => "i32",
            UniformType::U32 => "u32",
            UniformType::Vec2 => "vec2<f32>",
            UniformType::Vec3 => "vec3<f32>",
            UniformType::Vec4 => "vec4<f32>",
            UniformType::Mat4 => "mat4x4<f32>",
        }
    }

    /// Size and alignment in bytes in WGSL's uniform address space.
    fn size_and_alignment(self) -> (u32, u32) {
        match self {
            UniformType::F32 | UniformType::I32 | UniformType::U32 => (4, 4),
            UniformType::Vec2 => (8, 8),
            // A vec3 is 16-byte aligned but only 12 bytes long: a following scalar fills the gap.
            UniformType::Vec3 => (12, 16),
            UniformType::Vec4 => (16, 16),
            UniformType::Mat4 => (64, 16),
        }
    }
}

/// A uniform value for [`DynamicShaderParams::set`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UniformValue {
    /// For a [`UniformType::F32`] field.
    F32(f32),
    /// For a [`UniformType::I32`] field.
    I32(i32),
    /// For a [`UniformType::U32`] field.
    U32(u32),
    /// For a [`UniformType::Vec2`] field.
    Vec2(glam::Vec2),
    /// For a [`UniformType::Vec3`] field.
    Vec3(glam::Vec3),
    /// For a [`UniformType::Vec4`] field.
    Vec4(glam::Vec4),
    /// For a [`UniformType::Mat4`] field.
    Mat4(glam::Mat4),
}

impl UniformValue {
    /// The field type this value fits.
    pub fn uniform_type(&self) -> UniformType {
        match self {
            UniformValue::F32(_) => UniformType::F32,
            UniformValue::I32(_) => UniformType::I32,
            UniformValue::U32(_) => UniformType::U32,
            UniformValue::Vec2(_) => UniformType::Vec2,
            UniformValue::Vec3(_) => UniformType::Vec3,
            UniformValue::Vec4(_) => UniformType::Vec4,
            UniformValue::Mat4(_) => UniformType::Mat4,
        }
    }

    /// Writes the value into `destination`, which is exactly the type's size.
    fn write_to(&self, destination: &mut [u8]) {
        match self {
            UniformValue::F32(value) => destination.copy_from_slice(bytemuck::bytes_of(value)),
            UniformValue::I32(value) => destination.copy_from_slice(bytemuck::bytes_of(value)),
            UniformValue::U32(value) => destination.copy_from_slice(bytemuck::bytes_of(value)),
            UniformValue::Vec2(value) => destination.copy_from_slice(bytemuck::bytes_of(value)),
            UniformValue::Vec3(value) => destination.copy_from_slice(bytemuck::bytes_of(value)),
            UniformValue::Vec4(value) => destination.copy_from_slice(bytemuck::bytes_of(value)),
            // glam matrices are column-major, like WGSL's.
            UniformValue::Mat4(value) => destination.copy_from_slice(bytemuck::bytes_of(value)),
        }
    }
}

/// One field of a [`UniformLayout`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniformField {
    name: String,
    uniform_type: UniformType,
    offset: u32,
}

impl UniformField {
    /// The field's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The field's type.
    pub fn uniform_type(&self) -> UniformType {
        self.uniform_type
    }

    /// The field's byte offset in the uniform buffer.
    pub fn offset(&self) -> u32 {
        self.offset
    }
}

/// The layout of a uniform struct, built field by field at runtime: the counterpart of a Rust
/// struct deriving `AsStd140` for [`DynamicShaderParams`]. Fields must be added in the same order
/// as in the WGSL struct; offsets follow WGSL's uniform layout rules.
///
/// ```
/// use ggez::graphics::{UniformLayout, UniformType};
/// # fn main() -> ggez::GameResult {
/// // struct Effect { tint: vec4<f32>, time: f32 }
/// let mut layout = UniformLayout::new();
/// layout.add_field("tint", UniformType::Vec4)?;
/// layout.add_field("time", UniformType::F32)?;
/// assert_eq!(layout.field("time").map(|field| field.offset()), Some(16));
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UniformLayout {
    fields: Vec<UniformField>,
    /// End of the last field, before rounding up to the struct size.
    end: u32,
}

impl UniformLayout {
    /// An empty layout. Shaders that only take images can use it as is.
    pub fn new() -> Self {
        UniformLayout::default()
    }

    /// Adds a field after the existing ones.
    ///
    /// # Errors
    ///
    /// `ShaderParamsError` if a field with this name already exists.
    pub fn add_field(&mut self, name: impl Into<String>, uniform_type: UniformType) -> GameResult {
        let name = name.into();
        if self.field(&name).is_some() {
            return Err(GameError::ShaderParamsError(format!(
                "the uniform layout already has a field '{name}'"
            )));
        }
        let (size, alignment) = uniform_type.size_and_alignment();
        let offset = self.end.next_multiple_of(alignment);
        self.end = offset + size;
        self.fields.push(UniformField {
            name,
            uniform_type,
            offset,
        });
        Ok(())
    }

    /// The fields in order.
    pub fn fields(&self) -> &[UniformField] {
        &self.fields
    }

    /// The field named `name`, if there is one.
    pub fn field(&self, name: &str) -> Option<&UniformField> {
        self.fields.iter().find(|field| field.name == name)
    }

    /// The struct's size in bytes: uniform structs round up to 16 bytes, and an empty one still
    /// takes 16 (uniform buffers can't be empty).
    pub fn size(&self) -> u32 {
        self.end.next_multiple_of(16).max(16)
    }
}

/// Shader parameters whose uniforms follow a [`UniformLayout`] built at runtime, set field by
/// field. Otherwise like [`ShaderParams`]: bound to group 3, with the uniforms at binding 0 and
/// then the images and samplers.
#[derive(Debug)]
pub struct DynamicShaderParams {
    core: ShaderParamsCore,
    layout: UniformLayout,
    /// The uniforms as uploaded by `upload`; `set` changes them here first.
    uniform_bytes: Vec<u8>,
}

impl DynamicShaderParams {
    /// Creates the parameters with every uniform zero. `images` and `samplers` follow the
    /// uniforms, in order; `images_vs_visible` makes the images visible to the vertex shader too.
    pub fn new(
        ctx: &mut Context,
        layout: UniformLayout,
        images: &[&Image],
        samplers: &[Sampler],
        images_vs_visible: bool,
    ) -> Self {
        let uniform_bytes = vec![0; layout.size() as usize];
        DynamicShaderParams {
            core: ShaderParamsCore::new(ctx, &uniform_bytes, images, samplers, images_vs_visible),
            layout,
            uniform_bytes,
        }
    }

    /// The layout the parameters were created with.
    pub fn layout(&self) -> &UniformLayout {
        &self.layout
    }

    /// Sets the uniform `name` to `value`. Takes effect with the next [`upload`](Self::upload).
    ///
    /// # Errors
    ///
    /// `ShaderParamsError` if the layout has no field `name`, or the field has another type.
    pub fn set(&mut self, name: &str, value: UniformValue) -> GameResult {
        let field = self.layout.field(name).ok_or_else(|| {
            GameError::ShaderParamsError(format!("the uniform layout has no field '{name}'"))
        })?;
        if field.uniform_type != value.uniform_type() {
            return Err(GameError::ShaderParamsError(format!(
                "uniform '{name}' is a {}, not a {}",
                field.uniform_type.wgsl_name(),
                value.uniform_type().wgsl_name()
            )));
        }
        let start = field.offset as usize;
        let size = field.uniform_type.size_and_alignment().0 as usize;
        value.write_to(&mut self.uniform_bytes[start..start + size]);
        Ok(())
    }

    /// Uploads the uniforms changed with [`set`](Self::set).
    ///
    /// Like [`ShaderParams::set_uniforms`], [`Canvas::set_shader_params`] (or
    /// [`Canvas::set_text_shader_params`]) **needs to be called again** for the new uniforms to
    /// take effect.
    pub fn upload(&mut self, ctx: &mut Context) {
        self.core.upload(ctx, &self.uniform_bytes);
    }
}

impl private::Sealed for DynamicShaderParams {}

impl AnyShaderParams for DynamicShaderParams {
    fn binding(&self) -> (wgpu::BindGroup, wgpu::BindGroupLayout, u32) {
        self.core.binding()
    }
}

/// The GPU side both parameter types share: uniform memory, the images and samplers, and the
/// bind group canvases bind at group 3.
#[derive(Debug)]
struct ShaderParamsCore {
    uniform_arena: GrowingBufferArena,
    /// The uniforms' size; every upload has exactly this many bytes.
    uniform_size: u64,
    // layout and bind_group always Some after construction
    layout: Option<wgpu::BindGroupLayout>,
    bind_group: Option<wgpu::BindGroup>,
    buffer_offset: u32,
    images: Vec<wgpu::TextureView>,
    samplers: Vec<wgpu::Sampler>,
    images_vs_visible: bool,
    last_tick: usize,
}

impl ShaderParamsCore {
    // this is how many times the uniforms can be updated in one frame before a new buffer needs to be allocated.
    // this is preemptive - if the user never updates then this is a waste, but if the user updates very often in any given frame then we'll have too many buffers + bind groups
    // therefore, TODO: make this number user customizable?
    const UPDATES_PER_ARENA: u64 = 16;

    /// Creates the parameters and uploads `initial_uniforms`.
    fn new(
        ctx: &mut Context,
        initial_uniforms: &[u8],
        images: &[&Image],
        samplers: &[Sampler],
        images_vs_visible: bool,
    ) -> Self {
        let alignment = u64::from(
            ctx.gfx
                .wgpu
                .device
                .limits()
                .min_uniform_buffer_offset_alignment,
        );
        let uniform_size = initial_uniforms.len() as u64;
        let mut core = ShaderParamsCore {
            uniform_arena: GrowingBufferArena::new(
                &ctx.gfx.wgpu.device,
                alignment,
                wgpu::BufferDescriptor {
                    label: None,
                    // Each update takes `uniform_size` rounded up to the offset alignment.
                    size: Self::UPDATES_PER_ARENA * uniform_size.next_multiple_of(alignment),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            ),
            uniform_size,
            layout: None,
            bind_group: None,
            buffer_offset: 0,
            images: images.iter().map(|image| image.view.clone()).collect(),
            samplers: samplers
                .iter()
                .map(|&sampler| ctx.gfx.sampler_cache.get(&ctx.gfx.wgpu.device, sampler))
                .collect(),
            images_vs_visible,
            last_tick: 0,
        };
        core.upload(ctx, initial_uniforms);
        core
    }

    /// Writes `uniforms` into fresh uniform memory and points the bind group at it.
    fn upload(&mut self, ctx: &mut Context, uniforms: &[u8]) {
        debug_assert_eq!(uniforms.len() as u64, self.uniform_size);
        if ctx.time.ticks() != self.last_tick {
            self.uniform_arena.free();
            self.last_tick = ctx.time.ticks();
        }
        let alloc = self
            .uniform_arena
            .allocate(&ctx.gfx.wgpu.device, self.uniform_size);
        ctx.gfx
            .wgpu
            .queue
            .write_buffer(&alloc.buffer, alloc.offset, uniforms);

        self.buffer_offset = alloc.offset as u32;

        // Bound with the uniforms' size: the dynamic offset selects this upload, and the
        // binding must fit in the buffer from any offset the arena hands out. The size is also
        // the layout's minimum, so a shader whose uniform struct is bigger (a `UniformLayout`
        // that doesn't match it) fails when its pipeline is created, not at draw time.
        let mut builder = BindGroupBuilder::new();
        builder = builder.buffer_with_min_size(
            &alloc.buffer,
            0,
            wgpu::ShaderStages::VERTEX_FRAGMENT,
            wgpu::BufferBindingType::Uniform,
            true,
            NonZeroU64::new(self.uniform_size).expect("uniform structs are at least 16 bytes"),
        );

        let vis = if self.images_vs_visible {
            wgpu::ShaderStages::VERTEX_FRAGMENT
        } else {
            wgpu::ShaderStages::FRAGMENT
        };

        for view in &self.images {
            builder = builder.image(view, vis);
        }

        for sampler in &self.samplers {
            builder = builder.sampler(sampler, vis);
        }

        let (bind_group, layout) =
            builder.create(&ctx.gfx.wgpu.device, &mut ctx.gfx.bind_group_cache);
        self.layout = Some(layout);
        self.bind_group = Some(bind_group);
    }

    fn binding(&self) -> (wgpu::BindGroup, wgpu::BindGroupLayout, u32) {
        (
            self.bind_group
                .clone()
                .expect("set when the parameters are created"),
            self.layout
                .clone()
                .expect("set when the parameters are created"),
            self.buffer_offset,
        )
    }
}

pub use wgpu::{BlendComponent, BlendFactor, BlendOperation};

/// Describes the blend mode used when drawing images.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlendMode {
    /// The blend mode for the color channels.
    pub color: BlendComponent,
    /// The blend mode for the alpha channel.
    pub alpha: BlendComponent,
}

impl BlendMode {
    /// When combining two fragments, add their values together, saturating
    /// at 1.0
    pub const ADD: Self = BlendMode {
        color: BlendComponent {
            src_factor: BlendFactor::SrcAlpha,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
        alpha: BlendComponent {
            src_factor: BlendFactor::OneMinusDstAlpha,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
    };

    /// When combining two fragments, subtract the source value from the
    /// destination value
    pub const SUBTRACT: Self = BlendMode {
        color: BlendComponent {
            src_factor: BlendFactor::SrcAlpha,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::ReverseSubtract,
        },
        alpha: BlendComponent {
            src_factor: BlendFactor::Zero,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
    };

    /// When combining two fragments, add the value of the source times its
    /// alpha channel with the value of the destination multiplied by the inverse
    /// of the source alpha channel. Has the usual transparency effect: mixes the
    /// two colors using a fraction of each one specified by the alpha of the source.
    pub const ALPHA: Self = BlendMode {
        color: BlendComponent {
            src_factor: BlendFactor::SrcAlpha,
            dst_factor: BlendFactor::OneMinusSrcAlpha,
            operation: BlendOperation::Add,
        },
        alpha: BlendComponent {
            src_factor: BlendFactor::OneMinusDstAlpha,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
    };

    /// When combining two fragments, subtract the destination color from a constant
    /// color using the source color as weight. Has an invert effect with the constant
    /// color as base and source color controlling displacement from the base color.
    /// A white source color and a white value results in plain invert. The output
    /// alpha is same as destination alpha.
    pub const INVERT: Self = BlendMode {
        color: BlendComponent {
            src_factor: BlendFactor::Constant,
            dst_factor: BlendFactor::Src,
            operation: BlendOperation::Subtract,
        },
        alpha: BlendComponent {
            src_factor: BlendFactor::Zero,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
    };

    /// When combining two fragments, multiply their values together (including alpha)
    pub const MULTIPLY: Self = BlendMode {
        color: BlendComponent {
            src_factor: BlendFactor::Dst,
            dst_factor: BlendFactor::Zero,
            operation: BlendOperation::Add,
        },
        alpha: BlendComponent {
            src_factor: BlendFactor::DstAlpha,
            dst_factor: BlendFactor::Zero,
            operation: BlendOperation::Add,
        },
    };

    /// When combining two fragments, choose the source value (including source alpha)
    pub const REPLACE: Self = BlendMode {
        color: wgpu::BlendState::REPLACE.color,
        alpha: wgpu::BlendState::REPLACE.alpha,
    };

    /// When combining two fragments, choose the lighter value
    pub const LIGHTEN: Self = BlendMode {
        // Min/max ignore the blend factors, and WebGPU requires both to be `One` with them;
        // wgpu panics on anything else (e.g. `SrcAlpha`).
        color: BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Max,
        },
        alpha: BlendComponent {
            src_factor: BlendFactor::OneMinusDstAlpha,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
    };

    /// When combining two fragments, choose the darker value
    pub const DARKEN: Self = BlendMode {
        // Min/max ignore the blend factors, and WebGPU requires both to be `One` with them;
        // wgpu panics on anything else (e.g. `SrcAlpha`).
        color: BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Min,
        },
        alpha: BlendComponent {
            src_factor: BlendFactor::OneMinusDstAlpha,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
    };

    /// When using premultiplied alpha, use this.
    ///
    /// You usually want to use this blend mode for drawing canvases
    /// containing semi-transparent imagery.
    /// For an explanation on this see: <https://github.com/ggez/ggez/issues/694#issuecomment-853724926>
    pub const PREMULTIPLIED: Self = BlendMode {
        color: BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::OneMinusSrcAlpha,
            operation: BlendOperation::Add,
        },
        alpha: BlendComponent {
            src_factor: BlendFactor::OneMinusDstAlpha,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout_of(fields: &[(&str, UniformType)]) -> UniformLayout {
        let mut layout = UniformLayout::new();
        for (name, uniform_type) in fields {
            layout.add_field(*name, *uniform_type).unwrap();
        }
        layout
    }

    fn offsets(layout: &UniformLayout) -> Vec<u32> {
        layout.fields().iter().map(UniformField::offset).collect()
    }

    #[test]
    fn offsets_follow_wgsl_uniform_rules() {
        // A scalar after a vec3 fills the vec3's last 4 bytes.
        let layout = layout_of(&[("position", UniformType::Vec3), ("time", UniformType::F32)]);
        assert_eq!(offsets(&layout), [0, 12]);
        assert_eq!(layout.size(), 16);

        // vec2 aligns to 8, vec3/vec4/mat4 to 16.
        let layout = layout_of(&[
            ("time", UniformType::F32),
            ("offset", UniformType::Vec2),
            ("tint", UniformType::Vec4),
            ("count", UniformType::U32),
            ("transform", UniformType::Mat4),
            ("direction", UniformType::Vec3),
        ]);
        assert_eq!(offsets(&layout), [0, 8, 16, 32, 48, 112]);
        assert_eq!(layout.size(), 128);
    }

    #[test]
    fn sizes_round_up_to_16_and_are_never_zero() {
        assert_eq!(UniformLayout::new().size(), 16);
        assert_eq!(layout_of(&[("rate", UniformType::F32)]).size(), 16);
        let layout = layout_of(&[("tint", UniformType::Vec4), ("rate", UniformType::F32)]);
        assert_eq!(layout.size(), 32);
    }

    #[test]
    fn duplicate_field_names_are_rejected() {
        let mut layout = layout_of(&[("rate", UniformType::F32)]);
        let error = layout.add_field("rate", UniformType::Vec2).unwrap_err();
        assert!(error.to_string().contains("'rate'"), "{error}");
    }

    #[test]
    fn values_are_written_at_their_offsets() {
        let layout = layout_of(&[("position", UniformType::Vec3), ("time", UniformType::F32)]);
        let mut bytes = vec![0_u8; layout.size() as usize];
        UniformValue::Vec3(glam::Vec3::new(1.0, 2.0, 3.0)).write_to(&mut bytes[0..12]);
        UniformValue::F32(4.0).write_to(&mut bytes[12..16]);
        let floats: &[f32] = bytemuck::cast_slice(&bytes);
        assert_eq!(floats, [1.0, 2.0, 3.0, 4.0]);
    }
}
