use crate::{
    context::{Has, HasMut},
    GameResult,
};

use super::{
    canvas_core::ShaderParamsBinding,
    canvas_state::{self, CanvasCommon, SharedDrawState},
    instance_buffer::InstanceArrayView,
    internal_canvas::InternalCanvas,
    AnyShaderParams, BlendMode, Color, DrawParam, Drawable, GraphicsContext, Image, InstanceArray,
    Mesh, Rect, Sampler, ScreenImage, Shader, Text, WgpuContext,
};
use std::{cmp::Ordering, sync::Arc};

/// Canvases are the main method of drawing meshes and text to images in ggez.
///
/// They can draw to any image that is capable of being drawn to (i.e. has been created with [`Image::new_canvas_image()`] or [`ScreenImage`]),
/// or they can draw directly to the screen.
///
/// Canvases are also where you can bind your own custom shaders and samplers to use while drawing.
/// Canvases *do not* automatically batch draws. To used batched (instanced) drawing, refer to [`InstanceArray`].
// note:
//   Canvas does not draw anything itself. It is merely a state-tracking and draw-reordering wrapper around InternalCanvas, which does the actual
// drawing. What it shares with `Canvas3d` (target, shader, sampler, projection, scissor) is in
// `CanvasCommon`.
#[derive(Debug)]
pub struct Canvas {
    pub(crate) wgpu: Arc<WgpuContext>,
    /// `GraphicsContext::frame_number` when the canvas was created (see `InstanceBuffer::flush`).
    pub(crate) frame_number: u64,
    common: CanvasCommon,
    draws: Vec<DrawCommand>,
    /// The distinct draw states, in recording order; each draw refers to one by index, so
    /// consecutive draws with the same state share it instead of each cloning it.
    states: Vec<DrawState>,
    text_shader: Shader,
    /// Whether consecutive compatible draws are merged (see `set_batching`).
    batching: bool,
    text_params: Option<ShaderParamsBinding>,
    blend_mode: BlendMode,
    premul_text: bool,
    defaults: DefaultResources,
    sort_by: fn(&DrawParam, &DrawParam) -> Ordering,

    // This will be removed after queue_text and draw_queued_text have been removed.
    pub(crate) queued_texts: Vec<(Text, mint::Point2<f32>, Option<Color>)>,
}

impl Canvas {
    /// Create a new [Canvas] from an image. This will allow for drawing to a single color image.
    ///
    /// `clear` will set the image initially to the given color, if a color is provided, or keep it as is, if it's `None`.
    ///
    /// The image must be created for Canvas usage, i.e. [`Image::new_canvas_image`()], or [`ScreenImage`], and must only have a sample count of 1.
    #[inline]
    pub fn from_image(
        gfx: &impl Has<GraphicsContext>,
        image: Image,
        clear: impl Into<Option<Color>>,
    ) -> Self {
        Canvas::new(gfx, image, None, clear.into())
    }

    /// Helper for [`Canvas::from_image`] for construction of a [`Canvas`] from a [`ScreenImage`].
    #[inline]
    pub fn from_screen_image(
        gfx: &impl Has<GraphicsContext>,
        image: &mut ScreenImage,
        clear: impl Into<Option<Color>>,
    ) -> Self {
        let gfx = gfx.retrieve();
        let image = image.image(gfx);
        Canvas::from_image(gfx, image, clear)
    }

    /// Create a new [Canvas] from an MSAA image and a resolve target. This will allow for drawing with MSAA to a color image, then resolving the samples into a secondary target.
    ///
    /// Both images must be created for Canvas usage (see [`Canvas::from_image`]). `msaa_image` must have a sample count > 1 and `resolve_image` must strictly have a sample count of 1.
    #[inline]
    pub fn from_msaa(
        gfx: &impl Has<GraphicsContext>,
        msaa_image: Image,
        resolve: Image,
        clear: impl Into<Option<Color>>,
    ) -> Self {
        Canvas::new(gfx, msaa_image, Some(resolve), clear.into())
    }

    /// Helper for [`Canvas::from_msaa`] for construction of an MSAA [`Canvas`] from a [`ScreenImage`].
    #[inline]
    pub fn from_screen_msaa(
        gfx: &impl Has<GraphicsContext>,
        msaa_image: &mut ScreenImage,
        resolve: &mut ScreenImage,
        clear: impl Into<Option<Color>>,
    ) -> Self {
        let msaa = msaa_image.image(gfx);
        let resolve = resolve.image(gfx);
        Canvas::from_msaa(gfx, msaa, resolve, clear)
    }

    /// Create a new [Canvas] that renders directly to the window surface.
    ///
    /// `clear` will set the image initially to the given color, if a color is provided, or keep it as is, if it's `None`.
    pub fn from_frame(gfx: &impl Has<GraphicsContext>, clear: impl Into<Option<Color>>) -> Self {
        let gfx = gfx.retrieve();
        let (target, resolve) = CanvasCommon::frame_target(gfx);
        Canvas::new(gfx, target, resolve, clear.into())
    }

    fn new(
        gfx: &impl Has<GraphicsContext>,
        target: Image,
        resolve: Option<Image>,
        clear: Option<Color>,
    ) -> Self {
        let gfx = gfx.retrieve();
        Canvas {
            wgpu: gfx.wgpu.clone(),
            frame_number: gfx.frame_number,
            common: CanvasCommon::new(target, resolve, clear),
            draws: vec![],
            states: vec![],
            text_shader: default_text_shader(),
            batching: false,
            text_params: None,
            blend_mode: BlendMode::ALPHA,
            premul_text: true,
            defaults: DefaultResources::new(gfx),
            sort_by: |first, second| first.z.cmp(&second.z),
            queued_texts: Vec::new(),
        }
    }

    /// Turns automatic batching on or off (off by default). With batching, consecutive draws
    /// that use the same mesh (every image uses the same quad), image and draw state become one
    /// draw call when the canvas finishes, which makes many sprites much cheaper. The result
    /// looks the same: a batch draws its parts in order.
    #[inline]
    pub fn set_batching(&mut self, batching: bool) {
        self.batching = batching;
    }

    /// Whether automatic batching is on (see [`set_batching`](Self::set_batching)).
    #[inline]
    pub fn batching(&self) -> bool {
        self.batching
    }

    /// Sets the shader to use when drawing meshes.
    #[inline]
    pub fn set_shader(&mut self, shader: &Shader) {
        self.common.set_shader(shader);
    }

    /// Returns the current shader being used when drawing meshes.
    #[inline]
    pub fn shader(&self) -> Shader {
        self.common.state.shader.clone()
    }

    /// Sets the shader parameters to use when drawing meshes.
    ///
    /// **Bound to bind group 3.**
    #[inline]
    pub fn set_shader_params(&mut self, params: &impl AnyShaderParams) {
        self.common.set_shader_params(params);
    }

    /// Sets the shader to use when drawing text.
    #[inline]
    pub fn set_text_shader(&mut self, shader: Shader) {
        self.text_shader = shader;
    }

    /// Returns the current text shader being used when drawing text.
    #[inline]
    pub fn text_shader(&self) -> Shader {
        self.text_shader.clone()
    }

    /// Sets the shader parameters to use when drawing text.
    ///
    /// **Bound to bind group 3.**
    #[inline]
    pub fn set_text_shader_params(&mut self, params: &impl AnyShaderParams) -> GameResult {
        self.text_params = Some(params.binding());
        Ok(())
    }

    /// Resets the active mesh shader to the default.
    ///
    /// If any shader parameters were previously set with `set_shader_params`, these will also be
    /// reset to the default of `None`.
    #[inline]
    pub fn set_default_shader(&mut self) {
        self.common.set_default_shader();
    }

    /// Resets the active text shader to the default.
    ///
    /// If any text shader parameters were previously set with `set_text_shader_params`, these will
    /// also be reset to the default of `None`.
    #[inline]
    pub fn set_default_text_shader(&mut self) {
        self.text_shader = default_text_shader();
        self.text_params = None;
    }

    /// Sets the active sampler used to sample images.
    ///
    /// Use `set_sampler(Sampler::nearest_clamp())` for drawing pixel art graphics without blurring them.
    #[inline]
    pub fn set_sampler(&mut self, sampler: impl Into<Sampler>) {
        self.common.state.sampler = sampler.into();
    }

    /// Returns the currently active sampler used to sample images.
    #[inline]
    pub fn sampler(&self) -> Sampler {
        self.common.state.sampler
    }

    /// Resets the active sampler to the default.
    ///
    /// This is equivalent to `set_sampler(Sampler::linear_clamp())`.
    #[inline]
    pub fn set_default_sampler(&mut self) {
        self.set_sampler(Sampler::default());
    }

    /// Sets the active blend mode used when drawing images.
    #[inline]
    pub fn set_blend_mode(&mut self, blend_mode: BlendMode) {
        self.blend_mode = blend_mode;
    }

    /// Returns the currently active blend mode used when drawing images.
    #[inline]
    pub fn blend_mode(&self) -> BlendMode {
        self.blend_mode
    }

    /// Selects whether text will be drawn with [`BlendMode::PREMULTIPLIED`] when the current blend
    /// mode is [`BlendMode::ALPHA`]. This is `true` by default.
    #[inline]
    pub fn set_premultiplied_text(&mut self, premultiplied_text: bool) {
        self.premul_text = premultiplied_text;
    }

    /// Sets the raw projection matrix to the given homogeneous
    /// transformation matrix.  For an introduction to graphics matrices,
    /// a good source is this: <http://ncase.me/matrix/>
    #[inline]
    pub fn set_projection(&mut self, proj: impl Into<mint::ColumnMatrix4<f32>>) {
        self.common.set_projection(proj);
    }

    /// Gets a copy of the canvas's raw projection matrix.
    #[inline]
    pub fn projection(&self) -> mint::ColumnMatrix4<f32> {
        self.common.state.projection
    }

    /// Premultiplies the given transformation matrix with the current projection matrix.
    pub fn mul_projection(&mut self, transform: impl Into<mint::ColumnMatrix4<f32>>) {
        self.common.mul_projection(transform);
    }

    /// Sets the bounds of the screen viewport. This is a shortcut for `set_projection`
    /// and thus will override any previous projection matrix set.
    ///
    /// The default coordinate system has \[0.0, 0.0\] at the top-left corner
    /// with X increasing to the right and Y increasing down, with the
    /// viewport scaled such that one coordinate unit is one pixel on the
    /// screen.  This function lets you change this coordinate system to
    /// be whatever you prefer.
    ///
    /// The `Rect`'s x and y will define the top-left corner of the screen,
    /// and that plus its w and h will define the bottom-right corner.
    #[inline]
    pub fn set_screen_coordinates(&mut self, rect: Rect) {
        self.common.set_screen_coordinates(rect);
    }

    /// Returns the boudns of the screen viewport, iff the projection was last set with
    /// `set_screen_coordinates`. If the last projection was set with `set_projection` or
    /// `mul_projection`, `None` will be returned.
    #[inline]
    pub fn screen_coordinates(&self) -> Option<Rect> {
        self.common.screen_coordinates()
    }

    /// Sets the scissor rectangle used when drawing. Nothing will be drawn to the canvas
    /// that falls outside of this region.
    ///
    /// Note: The rectangle is in pixel coordinates, and therefore the values will be rounded towards zero.
    #[inline]
    pub fn set_scissor_rect(&mut self, rect: Rect) -> GameResult {
        self.common.set_scissor_rect(rect)
    }

    /// Returns the scissor rectangle as set by [`Canvas::set_scissor_rect`].
    #[inline]
    pub fn scissor_rect(&self) -> Rect {
        self.common.scissor_rect()
    }

    /// Resets the scissorr rectangle back to the original value. This will effectively disable any
    /// scissoring.
    #[inline]
    pub fn set_default_scissor_rect(&mut self) {
        self.common.set_default_scissor_rect();
    }

    /// Sets the sorting function for the final draw order of the canvas.
    /// This is used upon the canvas being finalized (i.e., when [`Canvas::finish`] is called).
    /// As such, it is only necessary to call this once per canvas, and will affect *all* draws in this canvas.
    ///
    /// By default, draws will be sorted by the Z index of [`DrawParam`].
    #[inline]
    pub fn set_sort_by(&mut self, sort_by: fn(&DrawParam, &DrawParam) -> Ordering) {
        self.sort_by = sort_by;
    }

    /// Draws the given `Drawable` to the canvas with a given `DrawParam`.
    #[inline]
    pub fn draw(&mut self, drawable: &impl Drawable, param: impl Into<DrawParam>) {
        drawable.draw(self, param)
    }

    /// Draws a `Mesh` textured with an `Image`.
    ///
    /// This differs from `canvas.draw(mesh, param)` as in that case, the mesh is untextured.
    pub fn draw_textured_mesh(&mut self, mesh: Mesh, image: Image, param: impl Into<DrawParam>) {
        self.push_draw(
            Draw::Mesh {
                mesh,
                image,
                scale: false,
            },
            param.into(),
        );
    }

    /// Draws an `InstanceArray` textured with a `Mesh`.
    ///
    /// This differs from `canvas.draw(instances, param)` as in that case, the instances are
    /// drawn as quads.
    pub fn draw_instanced_mesh(
        &mut self,
        mesh: Mesh,
        instances: &InstanceArray,
        param: impl Into<DrawParam>,
    ) {
        let instances = instances.prepare_draw(&self.wgpu, self.frame_number);
        self.push_draw(
            Draw::MeshInstances {
                mesh,
                instances,
                scale: false,
            },
            param.into(),
        );
    }

    /// Finish drawing with this canvas and submit all the draw calls.
    ///
    /// # Errors
    ///
    /// `RenderError` for a GPU validation error while drawing, for example a shader that
    /// doesn't fit the pipeline or shader params that don't match the shader. This canvas's
    /// drawing is then left out of the frame; the rest of the frame still draws.
    #[inline]
    pub fn finish(mut self, gfx: &mut impl HasMut<GraphicsContext>) -> GameResult {
        let gfx = gfx.retrieve_mut();
        let finalize_result = self.finalize(gfx);
        // Finished even if `finalize` failed, so its errors aren't blamed on a later canvas.
        let commands_result = gfx.finish_recorded_commands();
        finalize_result.and(commands_result)
    }

    #[inline]
    pub(crate) fn default_resources(&self) -> &DefaultResources {
        &self.defaults
    }

    #[inline]
    pub(crate) fn push_draw(&mut self, draw: Draw, param: DrawParam) {
        let unchanged = self
            .states
            .last()
            .is_some_and(|last_state| self.state_is(last_state));
        if !unchanged {
            self.states.push(self.current_state());
        }
        let state_index = self.states.len() - 1;
        self.draws.push(DrawCommand {
            state_index,
            draw,
            param,
        });
    }

    /// Whether `state` is the canvas's current state, compared in place (no clones).
    fn state_is(&self, state: &DrawState) -> bool {
        state.shared == self.common.state
            && state.text_shader == self.text_shader
            && state.text_params == self.text_params
            && state.blend_mode == self.blend_mode
            && state.premul_text == self.premul_text
    }

    fn current_state(&self) -> DrawState {
        DrawState {
            shared: self.common.state.clone(),
            text_shader: self.text_shader.clone(),
            text_params: self.text_params.clone(),
            blend_mode: self.blend_mode,
            premul_text: self.premul_text,
        }
    }

    fn finalize(&mut self, gfx: &mut GraphicsContext) -> GameResult {
        let plain_draw_count = self
            .draws
            .iter()
            .filter(|draw| matches!(draw.draw, Draw::Mesh { .. }))
            .count();
        let mut canvas = InternalCanvas::new(gfx, self.common.pass_target(None), plain_draw_count)?;
        canvas.set_batching(self.batching);

        // Apply the canvas's current state first, then only what changes between draws.
        let initial_state = self.current_state();
        Self::apply_state(&mut canvas, &initial_state, None);
        let mut applied_index: Option<usize> = None;

        canvas_state::sort_draws(
            &mut self.draws,
            |draw: &DrawCommand| &draw.param,
            self.sort_by,
        );

        for draw in &self.draws {
            if applied_index != Some(draw.state_index) {
                let previous = applied_index.map_or(&initial_state, |index| &self.states[index]);
                Self::apply_state(&mut canvas, &self.states[draw.state_index], Some(previous));
                applied_index = Some(draw.state_index);
            }

            match &draw.draw {
                Draw::Mesh { mesh, image, scale } => {
                    canvas.draw_mesh(mesh, image, draw.param, *scale)
                }
                Draw::MeshInstances {
                    mesh,
                    instances,
                    scale,
                } => canvas.draw_mesh_instances(mesh, instances, draw.param, *scale)?,
                Draw::BoundedText { text } => canvas.draw_bounded_text(text, draw.param)?,
            }
        }

        canvas.finish();
        Ok(())
    }

    /// Applies `next` to `canvas`: all of it when `previous` is `None`, otherwise what changed.
    fn apply_state<'a>(
        canvas: &mut InternalCanvas<'a>,
        next: &DrawState,
        previous: Option<&DrawState>,
    ) {
        next.shared
            .apply(previous.map(|previous| &previous.shared), canvas);
        let changed = |field_differs: fn(&DrawState, &DrawState) -> bool| {
            previous.is_none_or(|previous| field_differs(previous, next))
        };
        if changed(|previous, next| previous.text_shader != next.text_shader) {
            canvas.set_text_shader(next.text_shader.clone());
        }
        if changed(|previous, next| previous.text_params != next.text_params) {
            canvas.set_text_shader_params(next.text_params.clone());
        }
        if changed(|previous, next| previous.blend_mode != next.blend_mode) {
            canvas.set_blend_mode(next.blend_mode);
        }
        if changed(|previous, next| previous.premul_text != next.premul_text) {
            canvas.set_premultiplied_text(next.premul_text);
        }
    }
}

/// The state recorded with each draw: the part shared with `Canvas3d`, plus text and blending.
#[derive(Debug, Clone)]
struct DrawState {
    shared: SharedDrawState,
    text_shader: Shader,
    text_params: Option<ShaderParamsBinding>,
    blend_mode: BlendMode,
    premul_text: bool,
}

#[derive(Debug)]
pub(crate) enum Draw {
    Mesh {
        mesh: Mesh,
        image: Image,
        scale: bool,
    },
    MeshInstances {
        mesh: Mesh,
        instances: InstanceArrayView,
        scale: bool,
    },
    BoundedText {
        text: Text,
    },
}

// Stores *everything* you need to know to draw something.
#[derive(Debug)]
struct DrawCommand {
    /// Index into `Canvas::states`.
    state_index: usize,
    param: DrawParam,
    draw: Draw,
}

#[derive(Debug)]
pub(crate) struct DefaultResources {
    pub mesh: Mesh,
    pub image: Image,
}

impl DefaultResources {
    fn new(gfx: &GraphicsContext) -> Self {
        let mesh = gfx.rect_mesh.clone();
        let image = gfx.white_image.clone();

        DefaultResources { mesh, image }
    }
}

/// The default shader.
pub fn default_shader() -> Shader {
    Shader {
        fs_module: None,
        vs_module: None,
    }
}

/// The default text shader.
pub fn default_text_shader() -> Shader {
    Shader {
        fs_module: None,
        vs_module: None,
    }
}
