use super::{
    canvas_core::{PassTarget, PipelineDescription, RenderPassCore, ShaderParamsBinding},
    canvas_state::SharedStateTarget,
    context::GraphicsContext,
    image::Image,
    instance_buffer::InstanceArrayView,
    sampler::Sampler,
    shader::Shader,
    AlphaMode, DrawParam3d, DrawUniforms3d, LinearColor, RenderedMesh3d, Vertex3d,
};
use crate::GameResult;
use crevice::std140::AsStd140;
use glam::{Mat4, Vec4};

/// The 3D render pass `Canvas3d::finish` draws through: the shared [`RenderPassCore`] plus a
/// depth buffer, back-face culling and [`AlphaMode`]s.
#[allow(missing_debug_implementations)]
pub struct InternalCanvas3d<'a> {
    core: RenderPassCore<'a, ShaderType3d>,
    alpha_mode: AlphaMode,

    draw_module: wgpu::ShaderModule,
    instance_module: wgpu::ShaderModule,
    instance_unordered_module: wgpu::ShaderModule,
}

impl<'a> InternalCanvas3d<'a> {
    /// `plain_draw_count` (the canvas's `Draw3d::Mesh` draws) sizes the per-draw uniform array.
    pub(crate) fn new(
        gfx: &'a mut GraphicsContext,
        target: PassTarget<'a>,
        plain_draw_count: usize,
    ) -> GameResult<Self> {
        // Cloned first: shader modules are reference-counted, and `begin` borrows `gfx` for `'a`.
        let draw_module = gfx.draw_shader_3d.clone();
        let instance_module = gfx.instance_shader_3d.clone();
        let instance_unordered_module = gfx.instance_unordered_shader_3d.clone();
        let (mut core, _text_resources) = RenderPassCore::begin(gfx, target)?;
        core.plan_draw_storage(plain_draw_count);
        Ok(InternalCanvas3d {
            core,
            alpha_mode: AlphaMode::default(),
            draw_module,
            instance_module,
            instance_unordered_module,
        })
    }

    pub fn set_alpha_mode(&mut self, alpha_mode: AlphaMode) {
        if alpha_mode != self.alpha_mode {
            // Blending is part of the pipeline; the cutoff is in each draw's uniforms.
            self.core.mark_pipeline_dirty();
            self.alpha_mode = alpha_mode;
        }
    }

    /// Draws `mesh` with `param`, the current projection and the current alpha mode.
    pub fn draw_mesh(&mut self, mesh: &'a RenderedMesh3d, image: &Image, param: DrawParam3d) {
        if mesh.ind_len == 0 {
            return;
        }
        self.update_pipeline(ShaderType3d::Draw);
        self.core.set_image(image);

        // `draw3d.wgsl` converts the color from sRGB itself.
        let srgb_color = Vec4::from_array(param.color.into());
        let uniforms =
            MeshUniforms3d::new(&param, srgb_color, self.core.transform, self.alpha_mode);
        let draw_index = self
            .core
            .bind_draw_uniforms(uniforms.as_std140().as_bytes());

        self.core
            .set_mesh_buffers(&mesh.vert_buffer, &mesh.ind_buffer);
        // The instance index selects this draw's uniforms in the array (`draw3d.wgsl`).
        self.core.draw_plain(mesh.ind_len as u32, draw_index);
    }

    pub fn draw_mesh_instances(
        &mut self,
        mesh: &'a RenderedMesh3d,
        instances: &'a InstanceArrayView,
        param: DrawParam3d,
    ) -> GameResult {
        if instances.len == 0 || mesh.ind_len == 0 {
            return Ok(());
        }
        self.update_pipeline(ShaderType3d::Instance {
            ordered: instances.ordered,
        });
        self.core.set_image(&instances.image);

        // The instance shaders expect the array's color already linear.
        let linear_color = Vec4::from_array(LinearColor::from(param.color).into());
        let uniforms =
            MeshUniforms3d::new(&param, linear_color, self.core.transform, self.alpha_mode);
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

        self.core
            .set_mesh_buffers(&mesh.vert_buffer, &mesh.ind_buffer);
        self.core
            .pass
            .draw_indexed(0..mesh.ind_len as _, 0, 0..instances.len as _);
        Ok(())
    }

    /// Turns batching of plain draws on or off (see `RenderPassCore::draw_plain`).
    pub fn set_batching(&mut self, batching: bool) {
        self.core.set_batching(batching);
    }

    pub fn finish(self) {}

    fn update_pipeline(&mut self, shader_type: ShaderType3d) {
        if !self.core.pipeline_outdated(shader_type) {
            return;
        }
        // Each shader file has both stages; the instance shaders' fragment stage applies the
        // instance and array colors.
        let default_shader = match shader_type {
            ShaderType3d::Draw => &self.draw_module,
            ShaderType3d::Instance { ordered: true } => &self.instance_module,
            ShaderType3d::Instance { ordered: false } => &self.instance_unordered_module,
        }
        .clone();
        let description = PipelineDescription {
            shader: self.core.shader.clone(),
            shader_params: self.core.shader_params.clone(),
            default_vertex_shader: default_shader.clone(),
            default_fragment_shader: default_shader,
            instanced: matches!(shader_type, ShaderType3d::Instance { .. }),
            draw_storage: shader_type == ShaderType3d::Draw,
            // Opaque and alpha-tested (discard) meshes are drawn without blending.
            blend: match self.alpha_mode {
                AlphaMode::Blend { blend_mode } => Some(blend_mode),
                AlphaMode::Opaque | AlphaMode::Discard { .. } => None,
            },
            depth: Some(wgpu::CompareFunction::Less),
            topology: wgpu::PrimitiveTopology::TriangleList,
            vertex_layout: Vertex3d::desc(),
            cull_mode: Some(wgpu::Face::Back),
        };
        self.core.set_pipeline(shader_type, description);
    }
}

impl SharedStateTarget for InternalCanvas3d<'_> {
    fn set_shader(&mut self, shader: Shader) {
        self.core.set_shader(shader);
    }

    fn set_shader_params(&mut self, params: Option<ShaderParamsBinding>) {
        self.core.set_shader_params(params);
    }

    fn set_sampler(&mut self, sampler: Sampler) {
        self.core.set_sampler(sampler);
    }

    fn set_projection(&mut self, projection: mint::ColumnMatrix4<f32>) {
        self.core.transform = projection.into();
    }

    fn set_scissor_rect(&mut self, scissor_rect: (u32, u32, u32, u32)) {
        self.core.set_scissor_rect(scissor_rect);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum ShaderType3d {
    Draw,
    Instance { ordered: bool },
}

/// The per-draw uniforms of the 3D shaders (`DrawUniforms` in `draw3d.wgsl`, `Uniforms` in the
/// instance shaders): field order and types must match those structs.
#[derive(crevice::std140::AsStd140)]
struct MeshUniforms3d {
    color: Vec4,
    model_transform: Mat4,
    camera_transform: Mat4,
    /// Fragments with a lower alpha are discarded (0 discards nothing).
    alpha_cutoff: f32,
}

impl MeshUniforms3d {
    fn new(param: &DrawParam3d, color: Vec4, projection: Mat4, alpha_mode: AlphaMode) -> Self {
        let draw_uniforms = DrawUniforms3d::from_param(param).projection(projection);
        MeshUniforms3d {
            color,
            model_transform: draw_uniforms.model_transform,
            camera_transform: draw_uniforms.camera_transform,
            alpha_cutoff: alpha_mode.alpha_cutoff(),
        }
    }
}
