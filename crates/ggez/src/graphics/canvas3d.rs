use crate::{
    context::{Has, HasMut},
    GameResult,
};

use super::{
    canvas_state::{self, CanvasCommon, SharedDrawState},
    instance_buffer::InstanceArrayView,
    internal_canvas3d::InternalCanvas3d,
    AnyShaderParams, BlendMode, Color, DrawParam3d, Drawable3d, GraphicsContext, Image, Mesh3d,
    Rect, Sampler, ScreenImage, Shader, WgpuContext,
};
use std::{cmp::Ordering, sync::Arc};

/// How a 3D draw treats transparency.
///
/// The default is `Discard { cutoff: 5 }`: pixels under half opacity are left out, and the rest
/// are drawn without blending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlphaMode {
    /// Render this mesh with no transparency
    Opaque,
    /// Leave out pixels with an alpha below the cutoff, and draw the rest without blending
    /// (alpha testing). Suits cut-out textures like leaves and fences, and needs no sorting.
    Discard {
        /// The alpha below which pixels are left out, in tenths: 5 is 0.5, 10 discards
        /// everything that isn't fully opaque. Values outside 0..=10 are clamped.
        cutoff: i8,
    },
    /// Blend the mesh with what's behind it using `blend_mode`. Nothing is discarded, and the
    /// depth buffer is still written, so draw blended meshes after opaque ones and back to front
    /// (for example with `Canvas3d::set_sort_by`).
    Blend {
        /// The blend mode used when the mesh is transparent
        blend_mode: BlendMode,
    },
}

impl Default for AlphaMode {
    fn default() -> Self {
        AlphaMode::Discard { cutoff: 5 }
    }
}

impl AlphaMode {
    /// The alpha below which fragments are discarded: 0 (none) except for `Discard`.
    pub(crate) fn alpha_cutoff(self) -> f32 {
        match self {
            AlphaMode::Discard { cutoff } => (f32::from(cutoff) / 10.0).clamp(0.0, 1.0),
            AlphaMode::Opaque | AlphaMode::Blend { .. } => 0.0,
        }
    }
}

/// Canvas3d are the main method of drawing 3d meshes in ggez.
///
/// They can draw to any image that is capable of being drawn to (i.e. has been created with [`Image::new_canvas_image()`] or [`ScreenImage`]),
/// or they can draw directly to the screen.
///
// note:
//   Canvas3d does not draw anything itself. It is merely a state-tracking and draw-reordering wrapper around InternalCanvas3d, which does the actual
// drawing. What it shares with `Canvas` (target, shader, sampler, projection, scissor) is in
// `CanvasCommon`.
#[derive(Debug)]
pub struct Canvas3d {
    pub(crate) wgpu: Arc<WgpuContext>,
    /// `GraphicsContext::frame_number` when the canvas was created (see `InstanceBuffer::flush`).
    pub(crate) frame_number: u64,
    pub(crate) defaults: DefaultResources3d,
    common: CanvasCommon,
    draws: Vec<DrawCommand3d>,
    /// The distinct draw states, in recording order; each draw refers to one by index (see
    /// `Canvas::states`).
    states: Vec<DrawState3d>,
    alpha_mode: AlphaMode,
    /// Whether consecutive compatible draws are merged (see `set_batching`).
    batching: bool,
    sort_by: fn(&DrawParam3d, &DrawParam3d) -> Ordering,
    target_depth: Image,
}

impl Canvas3d {
    /// Create a new [Canvas3d] from an image. This will allow for drawing to a single color image.
    ///
    /// `clear` will set the image initially to the given color, if a color is provided, or keep it as is, if it's `None`.
    ///
    /// The image must be created for Canvas3d usage, i.e. [`Image::new_canvas_image`()], or [`ScreenImage`], and must only have a sample count of 1.
    #[inline]
    pub fn from_image(
        gfx: &impl Has<GraphicsContext>,
        image: Image,
        clear: impl Into<Option<Color>>,
    ) -> Self {
        Canvas3d::new(gfx, image, None, clear.into())
    }

    /// Helper for [`Canvas3d::from_image`] for construction of a [`Canvas3d`] from a [`ScreenImage`].
    #[inline]
    pub fn from_screen_image(
        gfx: &impl Has<GraphicsContext>,
        image: &mut ScreenImage,
        clear: impl Into<Option<Color>>,
    ) -> Self {
        let gfx = gfx.retrieve();
        let image = image.image(gfx);
        Canvas3d::from_image(gfx, image, clear)
    }

    /// Create a new [Canvas3d] from an MSAA image and a resolve target. This will allow for drawing with MSAA to a color image, then resolving the samples into a secondary target.
    ///
    /// Both images must be created for Canvas3d usage (see [`Canvas3d::from_image`]). `msaa_image` must have a sample count > 1 and `resolve_image` must strictly have a sample count of 1.
    #[inline]
    pub fn from_msaa(
        gfx: &impl Has<GraphicsContext>,
        msaa_image: Image,
        resolve: Image,
        clear: impl Into<Option<Color>>,
    ) -> Self {
        Canvas3d::new(gfx, msaa_image, Some(resolve), clear.into())
    }

    /// Helper for [`Canvas3d::from_msaa`] for construction of an MSAA [`Canvas3d`] from a [`ScreenImage`].
    #[inline]
    pub fn from_screen_msaa(
        gfx: &impl Has<GraphicsContext>,
        msaa_image: &mut ScreenImage,
        resolve: &mut ScreenImage,
        clear: impl Into<Option<Color>>,
    ) -> Self {
        let msaa = msaa_image.image(gfx);
        let resolve = resolve.image(gfx);
        Canvas3d::from_msaa(gfx, msaa, resolve, clear)
    }

    /// Create a new [Canvas3d] that renders directly to the window surface.
    ///
    /// `clear` will set the image initially to the given color, if a color is provided, or keep it as is, if it's `None`.
    pub fn from_frame(gfx: &impl Has<GraphicsContext>, clear: impl Into<Option<Color>>) -> Self {
        let gfx = gfx.retrieve();
        let (target, resolve) = CanvasCommon::frame_target(gfx);
        Canvas3d::new(gfx, target, resolve, clear.into())
    }

    fn new(
        gfx: &impl Has<GraphicsContext>,
        target: Image,
        resolve: Option<Image>,
        clear: Option<Color>,
    ) -> Self {
        let gfx = gfx.retrieve();
        // The depth attachment needs the same sample count as the color target (MSAA).
        let target_depth = gfx.depth_image(target.width(), target.height(), target.samples());
        Canvas3d {
            wgpu: gfx.wgpu.clone(),
            frame_number: gfx.frame_number,
            defaults: DefaultResources3d::new(gfx),
            common: CanvasCommon::new(target, resolve, clear),
            draws: vec![],
            states: vec![],
            alpha_mode: AlphaMode::default(),
            batching: false,
            sort_by: |first, second| first.z.cmp(&second.z),
            target_depth,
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

    /// Resets the active mesh shader to the default.
    ///
    /// If any shader parameters were previously set with `set_shader_params`, these will also be
    /// reset to the default of `None`.
    #[inline]
    pub fn set_default_shader(&mut self) {
        self.common.set_default_shader();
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

    /// Draws the following meshes blended with `blend_mode`: a shortcut for
    /// `set_alpha_mode(AlphaMode::Blend { blend_mode })`.
    #[inline]
    pub fn set_blend_mode(&mut self, blend_mode: BlendMode) {
        self.alpha_mode = AlphaMode::Blend { blend_mode };
    }

    /// Sets how the following meshes treat transparency (see [`AlphaMode`]).
    #[inline]
    pub fn set_alpha_mode(&mut self, alpha_mode: AlphaMode) {
        self.alpha_mode = alpha_mode;
    }

    /// Returns how meshes currently treat transparency.
    #[inline]
    pub fn alpha_mode(&self) -> AlphaMode {
        self.alpha_mode
    }

    /// Sets the raw projection matrix to the given homogeneous
    /// This is where you should set your camera matrix at using `Camera3d::calc_matrix()`
    /// transformation matrix.  For an introduction to graphics matrices,
    /// a good source is this: <http://ncase.me/matrix/>
    #[inline]
    pub fn set_projection(&mut self, proj: impl Into<mint::ColumnMatrix4<f32>>) {
        self.common.set_projection(proj);
    }

    /// Gets a copy of the canvas3d's raw projection matrix.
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

    /// Returns the scissor rectangle as set by [`Canvas3d::set_scissor_rect`].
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
    /// This is used upon the canvas being finalized (i.e., when [`Canvas3d::finish`] is called).
    /// As such, it is only necessary to call this once per canvas, and will affect *all* draws in this canvas.
    ///
    /// By default, draws will be sorted by the Z index of [`DrawParam3d`].
    #[inline]
    pub fn set_sort_by(&mut self, sort_by: fn(&DrawParam3d, &DrawParam3d) -> Ordering) {
        self.sort_by = sort_by;
    }

    /// Draws the given `Drawable3d` to the canvas with a given `DrawParam3d`.
    #[inline]
    pub fn draw(&mut self, drawable: &impl Drawable3d, param: impl Into<DrawParam3d>) {
        drawable.draw(self, param)
    }

    /// Finish drawing with this canvas and submit all the draw calls.
    ///
    /// # Errors
    ///
    /// `RenderError` for a GPU validation error while drawing, like `Canvas::finish`; this
    /// canvas's drawing is then left out of the frame.
    #[inline]
    pub fn finish(mut self, gfx: &mut impl HasMut<GraphicsContext>) -> GameResult {
        let gfx = gfx.retrieve_mut();
        let finalize_result = self.finalize(gfx);
        // Finished even if `finalize` failed, so its errors aren't blamed on a later canvas.
        let commands_result = gfx.finish_recorded_commands();
        finalize_result.and(commands_result)
    }

    #[inline]
    pub(crate) fn push_draw(&mut self, draw: Draw3d, param: DrawParam3d) {
        let unchanged = self.states.last().is_some_and(|last_state| {
            last_state.shared == self.common.state && last_state.alpha_mode == self.alpha_mode
        });
        if !unchanged {
            self.states.push(self.current_state());
        }
        let state_index = self.states.len() - 1;
        self.draws.push(DrawCommand3d {
            state_index,
            draw,
            param,
        });
    }

    fn current_state(&self) -> DrawState3d {
        DrawState3d {
            shared: self.common.state.clone(),
            alpha_mode: self.alpha_mode,
        }
    }

    fn finalize(&mut self, gfx: &mut GraphicsContext) -> GameResult {
        let plain_draw_count = self
            .draws
            .iter()
            .filter(|draw| matches!(draw.draw, Draw3d::Mesh { .. }))
            .count();
        let mut canvas = InternalCanvas3d::new(
            gfx,
            self.common.pass_target(Some(&self.target_depth)),
            plain_draw_count,
        )?;
        canvas.set_batching(self.batching);

        // Apply the canvas's current state first, then only what changes between draws.
        let initial_state = self.current_state();
        initial_state.shared.apply(None, &mut canvas);
        canvas.set_alpha_mode(initial_state.alpha_mode);
        let mut applied_index: Option<usize> = None;

        canvas_state::sort_draws(
            &mut self.draws,
            |draw: &DrawCommand3d| &draw.param,
            self.sort_by,
        );

        for draw in &self.draws {
            if applied_index != Some(draw.state_index) {
                let previous = applied_index.map_or(&initial_state, |index| &self.states[index]);
                let next = &self.states[draw.state_index];
                next.shared.apply(Some(&previous.shared), &mut canvas);
                canvas.set_alpha_mode(next.alpha_mode);
                applied_index = Some(draw.state_index);
            }

            match &draw.draw {
                Draw3d::Mesh { mesh } => {
                    let image = mesh.texture.as_ref().unwrap_or(&self.defaults.image);
                    canvas.draw_mesh(mesh, image, draw.param);
                }
                Draw3d::MeshInstances { mesh, instances } => {
                    canvas.draw_mesh_instances(mesh, instances, draw.param)?
                }
            }
        }

        canvas.finish();
        Ok(())
    }
}

/// The state recorded with each draw: the part shared with `Canvas`, plus the alpha mode.
#[derive(Debug, Clone)]
pub(crate) struct DrawState3d {
    pub(crate) shared: SharedDrawState,
    pub(crate) alpha_mode: AlphaMode,
}

/// Rendered version of mesh slimmed down
#[derive(Clone, Debug)]
pub struct RenderedMesh3d {
    pub(crate) vert_buffer: wgpu::Buffer,
    pub(crate) ind_buffer: wgpu::Buffer,
    pub(crate) texture: Option<Image>,
    pub(crate) ind_len: usize,
}

impl From<&Mesh3d> for RenderedMesh3d {
    fn from(item: &Mesh3d) -> Self {
        Self {
            vert_buffer: item.vert_buffer.clone(),
            ind_buffer: item.ind_buffer.clone(),
            texture: item.texture.clone(),
            ind_len: item.indices.len(),
        }
    }
}

#[derive(Debug)]
pub(crate) enum Draw3d {
    Mesh {
        mesh: RenderedMesh3d,
    },
    MeshInstances {
        mesh: RenderedMesh3d,
        instances: InstanceArrayView,
    },
}

// Stores *everything* you need to know to draw something.
#[derive(Debug)]
pub(crate) struct DrawCommand3d {
    /// Index into `Canvas3d::states`.
    pub(crate) state_index: usize,
    pub(crate) param: DrawParam3d,
    pub(crate) draw: Draw3d,
}

#[derive(Debug)]
pub(crate) struct DefaultResources3d {
    pub image: Image,
}

impl DefaultResources3d {
    fn new(gfx: &GraphicsContext) -> Self {
        let image = gfx.white_image.clone();

        DefaultResources3d { image }
    }
}
