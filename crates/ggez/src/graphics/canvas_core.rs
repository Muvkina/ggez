//! The render pass logic `InternalCanvas` (2D) and `InternalCanvas3d` share: beginning the pass,
//! the shader, sampler, projection and scissor state, binding images and uniforms, and building
//! pipelines. Each internal canvas wraps a [`RenderPassCore`] and adds only what differs (text
//! for 2D; depth, culling and alpha modes for 3D).

use std::collections::HashMap;
use std::hash::Hash;

use super::{
    context::GraphicsContext,
    gpu::{
        bind_group::{BindGroupBuilder, BindGroupCache, BindGroupLayoutBuilder},
        growing::{ArenaAllocation, GrowingBufferArena},
        pipeline::{PipelineCache, RenderPipelineInfo},
        text::TextRenderer,
    },
    image::Image,
    sampler::{Sampler, SamplerCache},
    shader::Shader,
    BlendMode, Color, LinearColor, Rect, WgpuContext,
};
use crate::{GameError, GameResult};

/// A user shader's parameters: bind group, its layout and the dynamic offset. Bound to group 3.
pub(crate) type ShaderParamsBinding = (wgpu::BindGroup, wgpu::BindGroupLayout, u32);

/// What a render pass draws into.
pub(crate) struct PassTarget<'a> {
    /// The color image; with `resolve`, the MSAA image.
    pub image: &'a Image,
    /// With MSAA, the single-sample image the samples are resolved into.
    pub resolve: Option<&'a Image>,
    /// A depth image (3D), cleared to the far plane when the pass begins.
    pub depth: Option<&'a Image>,
    /// Clears `image` to this color first, or keeps its contents with `None`.
    pub clear: Option<Color>,
}

/// The parts of `GraphicsContext` only 2D text needs, handed out with the core because both
/// borrow from the same `GraphicsContext` at once.
pub(crate) struct TextResources<'a> {
    pub text_renderer: &'a mut TextRenderer,
    pub fonts: &'a HashMap<String, glyph_brush::FontId>,
}

/// How to build a pipeline; the caller fills in what its canvas and shader type need.
pub(crate) struct PipelineDescription {
    /// The shader to use: the user's modules where set, otherwise the defaults below.
    pub shader: Shader,
    pub shader_params: Option<ShaderParamsBinding>,
    pub default_vertex_shader: wgpu::ShaderModule,
    pub default_fragment_shader: wgpu::ShaderModule,
    /// Instanced draws read the instance storage buffers at bind group 2.
    pub instanced: bool,
    pub blend: Option<BlendMode>,
    pub depth: Option<wgpu::CompareFunction>,
    pub topology: wgpu::PrimitiveTopology,
    pub vertex_layout: wgpu::VertexBufferLayout<'static>,
    pub cull_mode: Option<wgpu::Face>,
}

/// A render pass with the state both internal canvases track. `PipelineKey` is the canvas's own
/// shader-type enum: the pipeline is rebuilt when it changes or the state is marked dirty.
pub(crate) struct RenderPassCore<'a, PipelineKey> {
    pub wgpu: &'a WgpuContext,
    pub bind_group_cache: &'a mut BindGroupCache,
    pub uniform_arena: &'a mut GrowingBufferArena,
    pub pass: wgpu::RenderPass<'a>,
    pipeline_cache: &'a mut PipelineCache,
    sampler_cache: &'a mut SamplerCache,
    samples: u32,
    format: wgpu::TextureFormat,

    pub shader: Shader,
    pub shader_params: Option<ShaderParamsBinding>,
    /// The projection matrix, multiplied into every draw's transform.
    pub transform: glam::Mat4,

    pipeline_key: Option<PipelineKey>,
    dirty_pipeline: bool,
    current_image: Option<wgpu::TextureView>,
    current_sampler: Sampler,
    next_sampler: Sampler,
}

impl<'a, PipelineKey: Copy + Eq + Hash> RenderPassCore<'a, PipelineKey> {
    /// Begins a render pass into `target` within the current frame.
    ///
    /// # Errors
    ///
    /// `RenderError` outside of a frame, or for sample counts that don't fit: a plain image must
    /// have 1 sample, an MSAA image more than 1 with a 1-sample resolve image of the same format.
    pub fn begin(
        gfx: &'a mut GraphicsContext,
        target: PassTarget<'a>,
    ) -> GameResult<(Self, TextResources<'a>)> {
        check_sample_counts(&target)?;
        if gfx.fcx.is_none() {
            return Err(GameError::RenderError(String::from(
                "starting Canvas outside of a frame",
            )));
        }
        let (drawable_width, drawable_height) = gfx.drawable_size();
        let samples = target.image.samples();
        let format = target.image.format();

        // Disjoint borrows of `gfx`'s fields: the pass borrows the command encoder for `'a`,
        // while the caches stay usable next to it.
        let wgpu = &gfx.wgpu;
        let fcx = gfx.fcx.as_mut().expect("checked to be Some above");
        let mut pass = fcx.cmd.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.image.view,
                depth_slice: None,
                resolve_target: target.resolve.map(|resolve| &resolve.view),
                ops: wgpu::Operations {
                    load: match target.clear {
                        None => wgpu::LoadOp::Load,
                        Some(color) => wgpu::LoadOp::Clear(LinearColor::from(color).into()),
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: target.depth.map(|depth| {
                wgpu::RenderPassDepthStencilAttachment {
                    view: depth.wgpu(),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }
            }),
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });
        pass.set_blend_constant(wgpu::Color::BLACK);

        let core = RenderPassCore {
            wgpu,
            bind_group_cache: &mut gfx.bind_group_cache,
            uniform_arena: &mut gfx.uniform_arena,
            pass,
            pipeline_cache: &mut gfx.pipeline_cache,
            sampler_cache: &mut gfx.sampler_cache,
            samples,
            format,
            shader: Shader {
                vs_module: None,
                fs_module: None,
            },
            shader_params: None,
            transform: screen_to_mat(Rect::new(0.0, 0.0, drawable_width, drawable_height)),
            pipeline_key: None,
            dirty_pipeline: true,
            current_image: None,
            current_sampler: Sampler::default(),
            next_sampler: Sampler::default(),
        };
        let text_resources = TextResources {
            text_renderer: &mut gfx.text,
            fonts: &gfx.fonts,
        };
        Ok((core, text_resources))
    }

    pub fn set_shader(&mut self, shader: Shader) {
        self.dirty_pipeline = true;
        self.shader = shader;
    }

    pub fn set_shader_params(&mut self, shader_params: Option<ShaderParamsBinding>) {
        self.dirty_pipeline = true;
        self.shader_params = shader_params;
    }

    /// The sampler takes effect with the next image bound.
    pub fn set_sampler(&mut self, sampler: Sampler) {
        self.next_sampler = sampler;
    }

    pub fn set_scissor_rect(&mut self, (x, y, width, height): (u32, u32, u32, u32)) {
        self.pass.set_scissor_rect(x, y, width, height);
    }

    /// Makes the next draw rebuild its pipeline (for state the pipeline depends on, like the
    /// blend mode, that the caller tracks).
    pub fn mark_pipeline_dirty(&mut self) {
        self.dirty_pipeline = true;
    }

    /// Binds `image` with the current sampler at bind group 1, unless both are already bound.
    pub fn set_image(&mut self, image: &Image) {
        if self.needs_texture(&image.view) {
            let sampler = self
                .sampler_cache
                .get(&self.wgpu.device, self.current_sampler);
            let image_bind_group = image.fetch_buffer(sampler, &self.wgpu.device);
            self.current_image = Some(image.view.clone());
            self.pass.set_bind_group(1, &image_bind_group, &[]);
        }
    }

    /// Binds a raw texture view (the text glyph cache) like [`set_image`](Self::set_image).
    pub fn set_texture_view(&mut self, view: wgpu::TextureView) {
        if self.needs_texture(&view) {
            let sampler = self
                .sampler_cache
                .get(&self.wgpu.device, self.current_sampler);
            let (image_bind_group, _) = BindGroupBuilder::new()
                .image(&view, wgpu::ShaderStages::FRAGMENT)
                .sampler(&sampler, wgpu::ShaderStages::FRAGMENT)
                .create(&self.wgpu.device, self.bind_group_cache);
            self.current_image = Some(view);
            self.pass.set_bind_group(1, &image_bind_group, &[]);
        }
    }

    /// Whether binding `view` changes anything; if so, the pending sampler becomes current.
    fn needs_texture(&mut self, view: &wgpu::TextureView) -> bool {
        let changed = self.current_sampler != self.next_sampler
            || self
                .current_image
                .as_ref()
                .is_none_or(|current| current != view);
        if changed {
            self.current_sampler = self.next_sampler;
        }
        changed
    }

    /// Writes `bytes` into fresh uniform memory and binds it at group 0 (vertex stage, dynamic
    /// offset), as a binding of `binding_size` bytes.
    pub fn bind_uniforms(&mut self, bytes: &[u8], binding_size: u64) {
        let allocation = self
            .uniform_arena
            .allocate(&self.wgpu.device, binding_size.max(bytes.len() as u64));
        self.wgpu
            .queue
            .write_buffer(&allocation.buffer, allocation.offset, bytes);
        self.bind_uniform_allocation(&allocation, allocation.offset, binding_size);
    }

    /// Binds `binding_size` bytes of `allocation`, starting at `offset`, at group 0.
    pub fn bind_uniform_allocation(
        &mut self,
        allocation: &ArenaAllocation,
        offset: u64,
        binding_size: u64,
    ) {
        let (uniform_bind_group, _) = BindGroupBuilder::new()
            .buffer(
                &allocation.buffer,
                0,
                wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                wgpu::BufferBindingType::Uniform,
                true,
                Some(binding_size),
            )
            .create(&self.wgpu.device, self.bind_group_cache);
        // The dynamic offset selects this draw's part of the arena buffer.
        self.pass
            .set_bind_group(0, &uniform_bind_group, &[offset as u32]);
    }

    /// Whether the pipeline for `key` has to be (re)built before drawing.
    pub fn pipeline_outdated(&self, key: PipelineKey) -> bool {
        self.dirty_pipeline || self.pipeline_key != Some(key)
    }

    /// Builds (or fetches from the cache) the pipeline for `key` and sets it on the pass, with
    /// the bind groups it expects: uniforms (0), texture (1), instances or an empty group (2),
    /// and the user shader's parameters (3).
    pub fn set_pipeline(&mut self, key: PipelineKey, description: PipelineDescription) {
        self.dirty_pipeline = false;
        self.pipeline_key = Some(key);
        let device = &self.wgpu.device;

        let uniform_layout = BindGroupLayoutBuilder::new()
            .seed(key)
            .buffer(
                wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                wgpu::BufferBindingType::Uniform,
                true,
            )
            .create(device, self.bind_group_cache);
        let texture_layout = BindGroupLayoutBuilder::new()
            .image(wgpu::ShaderStages::FRAGMENT)
            .sampler(wgpu::ShaderStages::FRAGMENT)
            .create(device, self.bind_group_cache);
        let instance_layout = BindGroupLayoutBuilder::new()
            .buffer(
                wgpu::ShaderStages::VERTEX,
                wgpu::BufferBindingType::Storage { read_only: true },
                false,
            )
            .buffer(
                wgpu::ShaderStages::VERTEX,
                wgpu::BufferBindingType::Storage { read_only: true },
                false,
            )
            .create(device, self.bind_group_cache);
        let (empty_group, empty_layout) =
            BindGroupBuilder::new().create(device, self.bind_group_cache);

        let mut groups = vec![Some(&uniform_layout), Some(&texture_layout)];
        if description.instanced {
            groups.push(Some(&instance_layout));
        } else {
            // The empty group keeps the user's parameters at index 3.
            groups.push(Some(&empty_layout));
            self.pass.set_bind_group(2, &empty_group, &[]);
        }
        if let Some((bind_group, layout, offset)) = &description.shader_params {
            self.pass.set_bind_group(3, bind_group, &[*offset]);
            groups.push(Some(layout));
        }

        let layout = self.pipeline_cache.layout(device, &groups);
        let pipeline = self.pipeline_cache.render_pipeline(
            device,
            RenderPipelineInfo {
                layout,
                vs: description
                    .shader
                    .vs_module
                    .unwrap_or(description.default_vertex_shader),
                fs: description
                    .shader
                    .fs_module
                    .unwrap_or(description.default_fragment_shader),
                vs_entry: "vs_main",
                fs_entry: "fs_main",
                samples: self.samples,
                format: self.format,
                blend: description.blend.map(|blend_mode| wgpu::BlendState {
                    color: blend_mode.color,
                    alpha: blend_mode.alpha,
                }),
                depth: description.depth,
                vertices: true,
                topology: description.topology,
                vertex_layout: description.vertex_layout,
                cull_mode: description.cull_mode,
            },
        );
        self.pass.set_pipeline(&pipeline);
    }
}

fn check_sample_counts(target: &PassTarget<'_>) -> GameResult {
    let error = |message: &str| Err(GameError::RenderError(message.to_owned()));
    match target.resolve {
        None if target.image.samples() > 1 => error(
            "non-MSAA rendering requires an image with exactly 1 sample, for this image use \
             Canvas::from_msaa instead",
        ),
        Some(_) if target.image.samples() == 1 => error(
            "MSAA rendering requires an image with more than 1 sample, for this image use \
             Canvas::from_image instead",
        ),
        Some(resolve) if resolve.samples() > 1 => {
            error("can only resolve into an image with exactly 1 sample")
        }
        Some(resolve) if resolve.format() != target.image.format() => {
            error("MSAA image and resolve image must be the same format")
        }
        _ if target
            .depth
            .is_some_and(|depth| depth.samples() != target.image.samples()) =>
        {
            error("the depth image must have the same sample count as the color image")
        }
        _ => Ok(()),
    }
}

/// The orthographic projection that maps `screen` onto the render target.
pub(crate) fn screen_to_mat(screen: Rect) -> glam::Mat4 {
    glam::camera::rh::proj::directx::orthographic(
        screen.left(),
        screen.right(),
        screen.bottom(),
        screen.top(),
        0.,
        1.,
    )
}
