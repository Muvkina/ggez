//! What the public `Canvas` (2D) and `Canvas3d` share: the render target, and the draw state
//! that isn't specific to 2D or 3D (shader, shader parameters, sampler, projection, scissor
//! rectangle). Both canvases forward their methods for these to [`CanvasCommon`].

use super::{
    canvas_core::{screen_to_mat, PassTarget, ShaderParamsBinding},
    default_shader, AnyShaderParams, Color, GraphicsContext, Image, Rect, Sampler, Shader,
};
use crate::{GameError, GameResult};

/// The draw state both canvases record with every draw.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SharedDrawState {
    pub shader: Shader,
    pub params: Option<ShaderParamsBinding>,
    pub sampler: Sampler,
    pub projection: mint::ColumnMatrix4<f32>,
    /// x, y, width, height in pixels of the target image.
    pub scissor_rect: (u32, u32, u32, u32),
}

/// An internal canvas that `SharedDrawState` can be applied to. The 2D canvas flushes queued
/// text before each change, so these go through it rather than straight to the render pass.
pub(crate) trait SharedStateTarget {
    fn set_shader(&mut self, shader: Shader);
    fn set_shader_params(&mut self, params: Option<ShaderParamsBinding>);
    fn set_sampler(&mut self, sampler: Sampler);
    fn set_projection(&mut self, projection: mint::ColumnMatrix4<f32>);
    fn set_scissor_rect(&mut self, scissor_rect: (u32, u32, u32, u32));
}

impl SharedDrawState {
    /// Applies this state to `target`: everything when `previous` is `None` (the start of the
    /// pass), otherwise only what differs from `previous`.
    pub fn apply(&self, previous: Option<&SharedDrawState>, target: &mut impl SharedStateTarget) {
        let changed = |field_differs: fn(&SharedDrawState, &SharedDrawState) -> bool| {
            previous.is_none_or(|previous| field_differs(previous, self))
        };
        if changed(|previous, next| previous.shader != next.shader) {
            target.set_shader(self.shader.clone());
        }
        // At the start, there are no parameters to reset.
        let params_changed = match previous {
            None => self.params.is_some(),
            Some(previous) => previous.params != self.params,
        };
        if params_changed {
            target.set_shader_params(self.params.clone());
        }
        if changed(|previous, next| previous.sampler != next.sampler) {
            target.set_sampler(self.sampler);
        }
        if changed(|previous, next| previous.projection != next.projection) {
            target.set_projection(self.projection);
        }
        let scissor_changed = match previous {
            // At the start it's always set (the whole target unless changed); an empty rect,
            // which `CanvasCommon` never stores, would be skipped.
            None => self.scissor_rect.2 > 0 && self.scissor_rect.3 > 0,
            Some(previous) => previous.scissor_rect != self.scissor_rect,
        };
        if scissor_changed {
            target.set_scissor_rect(self.scissor_rect);
        }
    }
}

/// Sorts recorded draws by `sort_by` on their params (a stable sort, so equal draws keep their
/// order), unless they're already in order: usually every draw has the same `z`, and checking
/// first skips the sort's allocation.
pub(crate) fn sort_draws<Command, Param>(
    draws: &mut [Command],
    param_of: fn(&Command) -> &Param,
    sort_by: fn(&Param, &Param) -> std::cmp::Ordering,
) {
    let in_order =
        draws.is_sorted_by(|first, second| sort_by(param_of(first), param_of(second)).is_le());
    if !in_order {
        draws.sort_by(|first, second| sort_by(param_of(first), param_of(second)));
    }
}

/// The render target and shared state of a `Canvas` or `Canvas3d`.
#[derive(Debug)]
pub(crate) struct CanvasCommon {
    pub target: Image,
    pub resolve: Option<Image>,
    pub clear: Option<Color>,
    pub state: SharedDrawState,
    /// The rect last given to `set_screen_coordinates`; `None` after a raw projection.
    screen: Option<Rect>,
}

impl CanvasCommon {
    pub fn new(target: Image, resolve: Option<Image>, clear: Option<Color>) -> Self {
        let full_target = Rect::new(0.0, 0.0, target.width() as f32, target.height() as f32);
        let mut common = CanvasCommon {
            state: SharedDrawState {
                shader: default_shader(),
                params: None,
                sampler: Sampler::default(),
                projection: glam::Mat4::IDENTITY.into(),
                scissor_rect: (0, 0, target.width(), target.height()),
            },
            target,
            resolve,
            clear,
            screen: None,
        };
        common.set_screen_coordinates(full_target);
        common
    }

    /// The window's frame image, or with MSAA the MSAA frame image and the frame to resolve into.
    pub fn frame_target(gfx: &GraphicsContext) -> (Image, Option<Image>) {
        // Both frame images exist from `GraphicsContext::new` on.
        let msaa_frame = gfx
            .frame_msaa_image
            .clone()
            .expect("the MSAA frame image always exists");
        let frame = gfx
            .frame_image
            .clone()
            .expect("the frame image always exists");
        if msaa_frame.samples() > 1 {
            (msaa_frame, Some(frame))
        } else {
            (frame, None)
        }
    }

    pub fn pass_target<'a>(&'a self, depth: Option<&'a Image>) -> PassTarget<'a> {
        PassTarget {
            image: &self.target,
            resolve: self.resolve.as_ref(),
            depth,
            clear: self.clear,
        }
    }

    pub fn set_shader(&mut self, shader: &Shader) {
        self.state.shader = shader.clone();
    }

    pub fn set_shader_params(&mut self, params: &impl AnyShaderParams) {
        self.state.params = Some(params.binding());
    }

    pub fn set_default_shader(&mut self) {
        self.state.shader = default_shader();
        self.state.params = None;
    }

    pub fn set_projection(&mut self, projection: impl Into<mint::ColumnMatrix4<f32>>) {
        self.state.projection = projection.into();
        self.screen = None;
    }

    pub fn mul_projection(&mut self, transform: impl Into<mint::ColumnMatrix4<f32>>) {
        self.set_projection(
            glam::Mat4::from(transform.into()) * glam::Mat4::from(self.state.projection),
        );
    }

    pub fn set_screen_coordinates(&mut self, rect: Rect) {
        self.set_projection(screen_to_mat(rect));
        self.screen = Some(rect);
    }

    pub fn screen_coordinates(&self) -> Option<Rect> {
        self.screen
    }

    /// Clamps `rect` to the target image.
    ///
    /// # Errors
    ///
    /// `RenderError` for an empty rect or one starting outside the target.
    pub fn set_scissor_rect(&mut self, rect: Rect) -> GameResult {
        if rect.w as u32 == 0 || rect.h as u32 == 0 {
            return Err(GameError::RenderError(String::from(
                "the scissor rectangle size must be larger than zero.",
            )));
        }
        let (image_width, image_height) = (self.target.width(), self.target.height());
        if rect.x as u32 >= image_width || rect.y as u32 >= image_height {
            return Err(GameError::RenderError(String::from(
                "the scissor rectangle cannot start outside the canvas image.",
            )));
        }
        let width = u32::min(image_width - rect.x as u32, rect.w as u32);
        let height = u32::min(image_height - rect.y as u32, rect.h as u32);
        self.state.scissor_rect = (rect.x as u32, rect.y as u32, width, height);
        Ok(())
    }

    pub fn scissor_rect(&self) -> Rect {
        let (x, y, width, height) = self.state.scissor_rect;
        Rect::new(x as f32, y as f32, width as f32, height as f32)
    }

    /// Back to the whole target image, which disables scissoring.
    pub fn set_default_scissor_rect(&mut self) {
        self.state.scissor_rect = (0, 0, self.target.width(), self.target.height());
    }
}
