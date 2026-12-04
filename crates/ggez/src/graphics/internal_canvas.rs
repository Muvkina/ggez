use super::{
    canvas_core::{PassTarget, PipelineDescription, RenderPassCore, ShaderParamsBinding},
    canvas_state::SharedStateTarget,
    context::GraphicsContext,
    draw::{DrawParam, DrawUniforms},
    gpu::{
        growing::ArenaAllocation,
        text::{TextRenderer, TextVertex},
    },
    image::Image,
    instance_buffer::InstanceArrayView,
    mesh::{Mesh, Vertex},
    sampler::Sampler,
    shader::Shader,
    BlendMode, LinearColor, Text, Transform,
};
use crate::GameResult;
use crevice::std140::AsStd140;
use glam::{Mat4, Vec2, Vec4};
use std::collections::HashMap;

/// The 2D render pass `Canvas::finish` draws through: the shared [`RenderPassCore`] plus text
/// (queued glyphs drawn in batches, with its own shader) and 2D blending.
#[allow(missing_debug_implementations)]
pub struct InternalCanvas<'a> {
    core: RenderPassCore<'a, ShaderType>,
    text_renderer: &'a mut TextRenderer,
    fonts: &'a HashMap<String, glyph_brush::FontId>,

    text_shader: Shader,
    text_shader_params: Option<ShaderParamsBinding>,
    blend_mode: BlendMode,
    premultiplied_text: bool,
    /// Text is queued and drawn in one batch before anything else changes.
    queuing_text: bool,
    text_uniforms: ArenaAllocation,

    draw_module: wgpu::ShaderModule,
    instance_module: wgpu::ShaderModule,
    instance_unordered_module: wgpu::ShaderModule,
    text_module: wgpu::ShaderModule,
}

impl<'a> InternalCanvas<'a> {
    /// `plain_draw_count` (the canvas's `Draw::Mesh` draws) sizes the per-draw uniform array.
    pub(crate) fn new(
        gfx: &'a mut GraphicsContext,
        target: PassTarget<'a>,
        plain_draw_count: usize,
    ) -> GameResult<Self> {
        // Cloned first: shader modules are reference-counted, and `begin` borrows `gfx` for `'a`.
        let draw_module = gfx.draw_shader.clone();
        let instance_module = gfx.instance_shader.clone();
        let instance_unordered_module = gfx.instance_unordered_shader.clone();
        let text_module = gfx.text_shader.clone();

        let (mut core, text_resources) = RenderPassCore::begin(gfx, target)?;
        core.plan_draw_storage(plain_draw_count);
        let text_uniforms = write_text_uniforms(&mut core);
        Ok(InternalCanvas {
            core,
            text_renderer: text_resources.text_renderer,
            fonts: text_resources.fonts,
            text_shader: super::default_text_shader(),
            text_shader_params: None,
            blend_mode: BlendMode::ALPHA,
            premultiplied_text: true,
            queuing_text: false,
            text_uniforms,
            draw_module,
            instance_module,
            instance_unordered_module,
            text_module,
        })
    }

    pub fn set_text_shader(&mut self, shader: Shader) {
        self.flush_text();
        self.core.mark_pipeline_dirty();
        self.text_shader = shader;
    }

    pub fn set_text_shader_params(&mut self, params: Option<ShaderParamsBinding>) {
        self.flush_text();
        self.core.mark_pipeline_dirty();
        self.text_shader_params = params;
    }

    pub fn set_blend_mode(&mut self, blend_mode: BlendMode) {
        self.flush_text();
        self.core.mark_pipeline_dirty();
        self.blend_mode = blend_mode;
    }

    pub fn set_premultiplied_text(&mut self, premultiplied_text: bool) {
        self.flush_text();
        self.premultiplied_text = premultiplied_text;
    }

    pub fn draw_mesh(&mut self, mesh: &'a Mesh, image: &Image, param: DrawParam, scale: bool) {
        self.flush_text();
        if mesh.index_count == 0 {
            return;
        }
        self.update_pipeline(ShaderType::Draw);
        self.core.set_image(image);

        let image_size =
            scale.then(|| Vec2::new(image.width() as f32, image.height() as f32).into());
        let mut uniforms = DrawUniforms::from_param(&param, image_size);
        uniforms.transform = self.core.transform * uniforms.transform;
        let draw_index = self
            .core
            .bind_draw_uniforms(uniforms.as_std140().as_bytes());

        self.core.set_mesh_buffers(&mesh.verts, &mesh.inds);
        // The instance index selects this draw's uniforms in the array (`draw.wgsl`).
        self.core.draw_plain(mesh.index_count as u32, draw_index);
    }

    pub fn draw_mesh_instances(
        &mut self,
        mesh: &'a Mesh,
        instances: &'a InstanceArrayView,
        param: DrawParam,
        scale: bool,
    ) -> GameResult {
        self.flush_text();
        if instances.len == 0 || mesh.index_count == 0 {
            return Ok(());
        }
        self.update_pipeline(ShaderType::Instance {
            ordered: instances.ordered,
        });
        self.core.set_image(&instances.image);

        let uniforms = InstanceUniforms {
            // Image scaling is applied per instance in the vertex shader (below), not to the
            // array's own transform.
            transform: self.core.transform * DrawUniforms::from_param(&param, None).transform,
            color: Vec4::from_array(LinearColor::from(param.color).into()),
            // The image size is only known when drawing, and has to be applied in each
            // instance's local space, so the vertex shader applies it.
            scale: if scale {
                Vec2::new(
                    instances.image.width() as f32,
                    instances.image.height() as f32,
                )
            } else {
                Vec2::ZERO
            },
        };
        let binding_size = u64::from(
            self.core
                .wgpu
                .device
                .limits()
                .min_uniform_buffer_offset_alignment,
        );
        self.core
            .bind_uniforms(uniforms.as_std140().as_bytes(), binding_size);
        // `bind_uniforms` above recorded any pending batch.
        self.core.pass.set_bind_group(2, &instances.bind_group, &[]);

        self.core.set_mesh_buffers(&mesh.verts, &mesh.inds);
        self.core
            .pass
            .draw_indexed(0..mesh.index_count as _, 0, 0..instances.len as _);
        Ok(())
    }

    pub fn draw_bounded_text(&mut self, text: &Text, mut param: DrawParam) -> GameResult {
        if let Transform::Values { dest, offset, .. } = &mut param.transform {
            if offset.x > 0. || offset.y > 0. {
                let bounds = text.measure_raw(self.text_renderer, self.fonts)?;
                dest.x -= offset.x * bounds.x;
                dest.y -= offset.y * bounds.y;
                *offset = mint::Point2 { x: 0., y: 0. };
            }
        }

        self.text_renderer
            .queue(text.as_section(self.fonts, param)?);
        self.core
            .set_texture_view(self.text_renderer.cache_view.clone());
        self.core.bind_uniform_allocation(
            &self.text_uniforms,
            self.text_uniforms.offset,
            TextUniforms::std140_size_static() as u64,
        );
        self.queuing_text = true;
        Ok(())
    }

    /// Draws the queued text. Called before any change that would apply to it.
    fn flush_text(&mut self) {
        if self.queuing_text {
            self.queuing_text = false;
            // Glyphs are premultiplied; with the default blend mode, draw them as such.
            let premultiply = self.premultiplied_text && self.blend_mode == BlendMode::ALPHA;
            if premultiply {
                self.set_blend_mode(BlendMode::PREMULTIPLIED);
            }
            self.update_pipeline(ShaderType::Text);
            // The text renderer records into the pass directly.
            self.core.flush_draws();
            self.text_renderer.draw_queued(
                &self.core.wgpu.device,
                &self.core.wgpu.queue,
                &mut self.core.pass,
            );
            // The text renderer binds its own buffers.
            self.core.forget_mesh_buffers();
            if premultiply {
                self.set_blend_mode(BlendMode::ALPHA);
            }
        }
    }

    /// Turns batching of plain draws on or off (see `RenderPassCore::draw_plain`).
    pub fn set_batching(&mut self, batching: bool) {
        self.core.set_batching(batching);
    }

    pub fn finish(mut self) {
        self.flush_text();
    }

    fn update_pipeline(&mut self, shader_type: ShaderType) {
        if !self.core.pipeline_outdated(shader_type) {
            return;
        }
        let is_text = shader_type == ShaderType::Text;
        let (shader, shader_params) = if is_text {
            (self.text_shader.clone(), self.text_shader_params.clone())
        } else {
            (self.core.shader.clone(), self.core.shader_params.clone())
        };
        let default_vertex_shader = match shader_type {
            ShaderType::Draw => &self.draw_module,
            ShaderType::Instance { ordered: true } => &self.instance_module,
            ShaderType::Instance { ordered: false } => &self.instance_unordered_module,
            ShaderType::Text => &self.text_module,
        }
        .clone();
        let default_fragment_shader = if is_text {
            &self.text_module
        } else {
            &self.draw_module
        }
        .clone();
        let description = PipelineDescription {
            shader,
            shader_params,
            default_vertex_shader,
            default_fragment_shader,
            instanced: matches!(shader_type, ShaderType::Instance { .. }),
            draw_storage: shader_type == ShaderType::Draw,
            blend: Some(self.blend_mode),
            depth: None,
            topology: if is_text {
                wgpu::PrimitiveTopology::TriangleStrip
            } else {
                wgpu::PrimitiveTopology::TriangleList
            },
            vertex_layout: if is_text {
                TextVertex::layout()
            } else {
                Vertex::layout()
            },
            cull_mode: None,
        };
        self.core.set_pipeline(shader_type, description);
    }
}

impl SharedStateTarget for InternalCanvas<'_> {
    fn set_shader(&mut self, shader: Shader) {
        self.flush_text();
        self.core.set_shader(shader);
    }

    fn set_shader_params(&mut self, params: Option<ShaderParamsBinding>) {
        self.flush_text();
        self.core.set_shader_params(params);
    }

    fn set_sampler(&mut self, sampler: Sampler) {
        self.flush_text();
        self.core.set_sampler(sampler);
    }

    fn set_projection(&mut self, projection: mint::ColumnMatrix4<f32>) {
        self.flush_text();
        self.core.transform = projection.into();
        // Queued text reads its projection from these uniforms, so they're rewritten too.
        self.text_uniforms = write_text_uniforms(&mut self.core);
    }

    fn set_scissor_rect(&mut self, scissor_rect: (u32, u32, u32, u32)) {
        self.flush_text();
        self.core.set_scissor_rect(scissor_rect);
    }
}

impl Drop for InternalCanvas<'_> {
    fn drop(&mut self) {
        self.flush_text();
    }
}

/// Writes the text projection into fresh uniform memory.
fn write_text_uniforms(core: &mut RenderPassCore<'_, ShaderType>) -> ArenaAllocation {
    let uniforms = TextUniforms {
        transform: core.transform,
    }
    .as_std140();
    core.allocate_uniforms(uniforms.as_bytes(), TextUniforms::std140_size_static() as _)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum ShaderType {
    Draw,
    Instance { ordered: bool },
    Text,
}

#[derive(crevice::std140::AsStd140)]
struct InstanceUniforms {
    pub transform: Mat4,
    pub color: Vec4,
    pub scale: Vec2,
}

#[derive(crevice::std140::AsStd140)]
struct TextUniforms {
    transform: Mat4,
}
