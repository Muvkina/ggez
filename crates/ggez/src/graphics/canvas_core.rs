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
    /// Plain draws read their uniforms from the pass's array at group 0 (see `DrawStorage`)
    /// instead of a uniform struct.
    pub draw_storage: bool,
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
    /// Private: every allocation must go through `allocate_uniforms`, so its bytes join the
    /// pending uploads (a direct write would be overwritten by a run spanning it).
    uniform_arena: &'a mut GrowingBufferArena,
    draw_storage_arena: &'a mut GrowingBufferArena,
    /// This pass's array of plain draws' uniforms (see `bind_draw_uniforms`), created on the
    /// first plain draw.
    draw_storage: Option<DrawStorage>,
    /// How many plain draws the canvas recorded: the array's size when it's created.
    planned_draw_count: usize,
    /// Whether `draw_storage`'s bind group is the one bound at group 0.
    draw_storage_bound: bool,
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

    /// Draw uniforms waiting to be uploaded when the pass ends (see `UniformStaging`).
    uniform_staging: &'a mut UniformStaging,
    /// The uniform bind group last bound, reused while draws stay in the same arena buffer with
    /// the same binding size (only the dynamic offset changes between them).
    uniform_bind_group: Option<(wgpu::Buffer, u64, wgpu::BindGroup)>,
    /// The vertex and index buffers bound, so consecutive draws of one mesh (every sprite uses
    /// the same quad) don't rebind them. Bindings last through pipeline changes in a pass.
    mesh_buffers: Option<(wgpu::Buffer, wgpu::Buffer)>,
    /// Whether consecutive plain draws are merged into one draw call (`draw_plain`).
    batching: bool,
    /// With batching, the plain draws waiting to be recorded as one call: index count and the
    /// range of draw indexes (instances). Every other pass command records it first
    /// (`flush_draws`), so it only ever covers draws with the same mesh, image and state.
    pending_batch: Option<(u32, std::ops::Range<u32>)>,
}

/// A canvas's array of per-draw uniforms in a storage buffer. Plain draws (not instanced, not
/// text) read their entry with `@builtin(instance_index)`: each draw is drawn as instance
/// `index..index + 1`, so the bind group stays the same for every draw of the pass.
struct DrawStorage {
    allocation: ArenaAllocation,
    /// Bytes per entry, the uniform struct's size.
    stride: u64,
    capacity: u32,
    next_index: u32,
    bind_group: wgpu::BindGroup,
}

/// The layout of group 0 for plain draws: one read-only storage array. Visible to the fragment
/// stage too, for custom fragment shaders that get the draw's index as a flat varying.
fn draw_storage_layout(
    device: &wgpu::Device,
    bind_group_cache: &mut BindGroupCache,
) -> wgpu::BindGroupLayout {
    BindGroupLayoutBuilder::new()
        .buffer(
            wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            wgpu::BufferBindingType::Storage { read_only: true },
            false,
        )
        .create(device, bind_group_cache)
}

/// Uniform bytes for `buffer` starting at `offset`, written when the pass ends.
#[derive(Debug)]
struct PendingUniforms {
    buffer: wgpu::Buffer,
    offset: u64,
    bytes: Vec<u8>,
}

/// A pass's draw uniforms, as runs of bytes per arena buffer region, uploaded with one
/// `queue.write_buffer` per run when the pass ends instead of one per draw (each call creates a
/// staging buffer, which made it most of a draw's cost). Kept in `GraphicsContext` so the
/// memory is reused from frame to frame.
#[derive(Debug, Default)]
pub(crate) struct UniformStaging {
    runs: Vec<PendingUniforms>,
    /// Byte buffers of uploaded runs, emptied, for the next runs.
    spare_bytes: Vec<Vec<u8>>,
}

impl UniformStaging {
    /// Adds `bytes` for `allocation`, extending the last run in the same buffer when the
    /// allocation follows it (the arenas hand out increasing offsets).
    fn push(&mut self, allocation: &ArenaAllocation, bytes: &[u8]) {
        // The last run in the same buffer: plain draws (storage arena) and instanced or text
        // draws (uniform arena) interleave, and each buffer's allocations still increase.
        let same_buffer_run = self
            .runs
            .iter_mut()
            .rev()
            .find(|run| run.buffer == allocation.buffer);
        if let Some(run) = same_buffer_run {
            let run_end = run.offset + run.bytes.len() as u64;
            if run.buffer == allocation.buffer && allocation.offset >= run_end {
                // The gap is the alignment padding between allocations.
                run.bytes
                    .resize((allocation.offset - run.offset) as usize, 0);
                run.bytes.extend_from_slice(bytes);
                return;
            }
        }
        let mut run_bytes = self.spare_bytes.pop().unwrap_or_default();
        run_bytes.extend_from_slice(bytes);
        self.runs.push(PendingUniforms {
            buffer: allocation.buffer.clone(),
            offset: allocation.offset,
            bytes: run_bytes,
        });
    }

    /// Writes every run and keeps their memory for the next pass.
    fn upload(&mut self, queue: &wgpu::Queue) {
        for mut run in self.runs.drain(..) {
            queue.write_buffer(&run.buffer, run.offset, &run.bytes);
            run.bytes.clear();
            self.spare_bytes.push(run.bytes);
        }
    }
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
            draw_storage_arena: &mut gfx.draw_storage_arena,
            draw_storage: None,
            planned_draw_count: 0,
            draw_storage_bound: false,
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
            uniform_staging: &mut gfx.uniform_staging,
            uniform_bind_group: None,
            mesh_buffers: None,
            batching: false,
            pending_batch: None,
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
        self.flush_draws();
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
            self.flush_draws();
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
            self.flush_draws();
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

    /// Puts `bytes` in fresh uniform memory and binds it at group 0 (vertex stage, dynamic
    /// offset), as a binding of `binding_size` bytes. The bytes are uploaded when the pass ends
    /// (see `UniformStaging`); queue writes always land before the frame's commands run.
    pub fn bind_uniforms(&mut self, bytes: &[u8], binding_size: u64) {
        let allocation = self.allocate_uniforms(bytes, binding_size);
        self.bind_uniform_allocation(&allocation, allocation.offset, binding_size);
    }

    /// Puts `bytes` in fresh uniform memory of at least `size` bytes, uploaded when the pass
    /// ends, and returns where.
    pub fn allocate_uniforms(&mut self, bytes: &[u8], size: u64) -> ArenaAllocation {
        let allocation = self
            .uniform_arena
            .allocate(&self.wgpu.device, size.max(bytes.len() as u64));
        self.uniform_staging.push(&allocation, bytes);
        allocation
    }

    /// Sets how many plain draws the canvas will make, to size the per-draw uniform array when
    /// the first one comes (`bind_draw_uniforms`). Canvases without plain draws allocate nothing.
    pub fn plan_draw_storage(&mut self, plain_draw_count: usize) {
        self.planned_draw_count = plain_draw_count;
    }

    /// Creates a per-draw uniform array for `draw_count` entries of `stride` bytes, at most as
    /// many as fit in one storage binding.
    fn reserve_draw_storage(&mut self, draw_count: usize, stride: u64) {
        let binding_limit = self.wgpu.device.limits().max_storage_buffer_binding_size;
        let entries_per_binding = (binding_limit / stride).max(1);
        let capacity =
            u32::try_from((draw_count.max(1) as u64).min(entries_per_binding)).unwrap_or(u32::MAX);
        let allocation = self
            .draw_storage_arena
            .allocate(&self.wgpu.device, u64::from(capacity) * stride);
        let layout = draw_storage_layout(&self.wgpu.device, self.bind_group_cache);
        // Not through the bind group cache: the size changes from frame to frame, so cached
        // groups would pile up.
        let bind_group = self
            .wgpu
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &allocation.buffer,
                        offset: allocation.offset,
                        size: std::num::NonZeroU64::new(u64::from(capacity) * stride),
                    }),
                }],
            });
        self.draw_storage = Some(DrawStorage {
            allocation,
            stride,
            capacity,
            next_index: 0,
            bind_group,
        });
        self.draw_storage_bound = false;
    }

    /// Adds a plain draw's uniforms to the pass's array, binds the array at group 0 if it isn't
    /// already, and returns the draw's index: draw it as instance `index..index + 1`.
    pub fn bind_draw_uniforms(&mut self, bytes: &[u8]) -> u32 {
        let stride = bytes.len() as u64;
        let needs_room = self.draw_storage.as_ref().is_none_or(|storage| {
            storage.next_index == storage.capacity || storage.stride != stride
        });
        if needs_room {
            // The pending batch's draws are in the old array.
            self.flush_draws();
            // The first plain draw, or more than fit: a new array (earlier draws keep theirs).
            let capacity = self
                .draw_storage
                .as_ref()
                .map_or(self.planned_draw_count, |storage| {
                    storage.capacity as usize * 2
                });
            self.reserve_draw_storage(capacity, stride);
        }
        if !self.draw_storage_bound {
            self.flush_draws();
        }
        let storage = self
            .draw_storage
            .as_mut()
            .expect("reserved above when missing");
        let index = storage.next_index;
        storage.next_index += 1;
        let entry = ArenaAllocation {
            buffer: storage.allocation.buffer.clone(),
            offset: storage.allocation.offset + u64::from(index) * storage.stride,
        };
        if !self.draw_storage_bound {
            self.pass.set_bind_group(0, &storage.bind_group, &[]);
            self.draw_storage_bound = true;
        }
        self.uniform_staging.push(&entry, bytes);
        index
    }

    /// Turns batching on or off for the following plain draws (see `pending_batch`).
    pub fn set_batching(&mut self, batching: bool) {
        self.flush_draws();
        self.batching = batching;
    }

    /// Draws a plain draw: `index_count` indices of the bound mesh, with the uniforms at
    /// `draw_index` (from `bind_draw_uniforms`). With batching, consecutive calls with the same
    /// index count and consecutive draw indexes become one call over an instance range; the
    /// GPU draws instances in order, so the result is the same.
    pub fn draw_plain(&mut self, index_count: u32, draw_index: u32) {
        if !self.batching {
            self.pass
                .draw_indexed(0..index_count, 0, draw_index..draw_index + 1);
            return;
        }
        if let Some((batch_index_count, batch_draws)) = &mut self.pending_batch {
            if *batch_index_count == index_count && batch_draws.end == draw_index {
                batch_draws.end += 1;
                return;
            }
        }
        self.flush_draws();
        self.pending_batch = Some((index_count, draw_index..draw_index + 1));
    }

    /// Binds `binding_size` bytes of `allocation`, starting at `offset`, at group 0.
    pub fn bind_uniform_allocation(
        &mut self,
        allocation: &ArenaAllocation,
        offset: u64,
        binding_size: u64,
    ) {
        self.flush_draws();
        let reusable = self
            .uniform_bind_group
            .as_ref()
            .filter(|(buffer, size, _)| *buffer == allocation.buffer && *size == binding_size);
        let uniform_bind_group = match reusable {
            Some((_, _, bind_group)) => bind_group.clone(),
            None => {
                let (bind_group, _) = BindGroupBuilder::new()
                    .buffer(
                        &allocation.buffer,
                        0,
                        wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                        wgpu::BufferBindingType::Uniform,
                        true,
                        Some(binding_size),
                    )
                    .create(&self.wgpu.device, self.bind_group_cache);
                self.uniform_bind_group =
                    Some((allocation.buffer.clone(), binding_size, bind_group.clone()));
                bind_group
            }
        };
        // The dynamic offset selects this draw's part of the arena buffer.
        self.pass
            .set_bind_group(0, &uniform_bind_group, &[offset as u32]);
        self.draw_storage_bound = false;
    }

    /// Binds a mesh's vertex buffer (slot 0) and 32-bit index buffer, unless they're already
    /// bound.
    pub fn set_mesh_buffers(&mut self, vertices: &wgpu::Buffer, indices: &wgpu::Buffer) {
        let already_bound =
            self.mesh_buffers
                .as_ref()
                .is_some_and(|(bound_vertices, bound_indices)| {
                    bound_vertices == vertices && bound_indices == indices
                });
        if !already_bound {
            self.flush_draws();
            self.pass.set_vertex_buffer(0, vertices.slice(..));
            self.pass
                .set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            self.mesh_buffers = Some((vertices.clone(), indices.clone()));
        }
    }

    /// Call after something else bound buffers on the pass (the text renderer), so the next
    /// `set_mesh_buffers` binds again.
    pub fn forget_mesh_buffers(&mut self) {
        self.mesh_buffers = None;
    }

    /// Whether the pipeline for `key` has to be (re)built before drawing.
    pub fn pipeline_outdated(&self, key: PipelineKey) -> bool {
        self.dirty_pipeline || self.pipeline_key != Some(key)
    }

    /// Builds (or fetches from the cache) the pipeline for `key` and sets it on the pass, with
    /// the bind groups it expects: uniforms (0), texture (1), instances or an empty group (2),
    /// and the user shader's parameters (3).
    pub fn set_pipeline(&mut self, key: PipelineKey, description: PipelineDescription) {
        self.flush_draws();
        self.dirty_pipeline = false;
        self.pipeline_key = Some(key);
        let device = &self.wgpu.device;

        // Plain draws read an array of per-draw uniforms; instanced and text draws one uniform
        // struct at a dynamic offset.
        let uniform_layout = if description.draw_storage {
            draw_storage_layout(device, self.bind_group_cache)
        } else {
            BindGroupLayoutBuilder::new()
                .seed(key)
                .buffer(
                    wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    wgpu::BufferBindingType::Uniform,
                    true,
                )
                .create(device, self.bind_group_cache)
        };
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

// Without the `PipelineKey` bounds, so `Drop` can use it.
impl<PipelineKey> RenderPassCore<'_, PipelineKey> {
    /// Records the pending batch, if any. Called before every other pass command, so a batch
    /// never spans a change of mesh, image, pipeline, bindings or scissor rectangle.
    pub fn flush_draws(&mut self) {
        if let Some((index_count, draw_indexes)) = self.pending_batch.take() {
            self.pass.draw_indexed(0..index_count, 0, draw_indexes);
        }
    }
}

impl<PipelineKey> Drop for RenderPassCore<'_, PipelineKey> {
    /// Uploads the draws' uniforms (see `UniformStaging`). In `Drop` so it also happens when a
    /// canvas stops early with an error.
    fn drop(&mut self) {
        // The pass is still open here (fields drop after this), so a last batch can be recorded.
        self.flush_draws();
        self.uniform_staging.upload(&self.wgpu.queue);
    }
}
