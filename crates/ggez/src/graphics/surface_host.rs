//! What the graphics context draws into: a winit window ggez created, or a view owned by
//! another app (the iPad editor's SwiftUI view, later an Android or web host).

use std::sync::Arc;

use winit::{dpi::PhysicalSize, window::Window};

use crate::{GameError, GameResult};

/// The raw-window-handle types, as re-exported by wgpu (so the versions always match).
pub use wgpu::rwh::{RawDisplayHandle, RawWindowHandle};

/// What a [`GraphicsContext`](super::GraphicsContext) draws into.
///
/// With [`External`](Self::External) there's no window for ggez to control: the window-only
/// calls (title, position, icon, fullscreen, `set_mode`, the mouse cursor) quietly do nothing,
/// and the window getters return neutral values. That way a game runs unchanged inside a host
/// app (such as an editor preview) and as its own program.
#[derive(Clone, Debug)]
pub enum SurfaceHost {
    /// A winit window, created by ggez (`event::run`, `ContextBuilder::build`) or by a custom
    /// event loop.
    Winit(Arc<dyn Window>),
    /// A view owned by another app, which reports its size with
    /// [`GraphicsContext::resize_external`](super::GraphicsContext::resize_external).
    External(ExternalSurface),
}

impl From<Arc<dyn Window>> for SurfaceHost {
    fn from(window: Arc<dyn Window>) -> Self {
        SurfaceHost::Winit(window)
    }
}

impl From<ExternalSurface> for SurfaceHost {
    fn from(surface: ExternalSurface) -> Self {
        SurfaceHost::External(surface)
    }
}

/// A view owned by another app, given to ggez as raw platform handles: a `UIView` on iOS, an
/// `ANativeWindow` on Android, a canvas on the web, or any window on desktop.
#[derive(Clone, Copy, Debug)]
pub struct ExternalSurface {
    window_handle: RawWindowHandle,
    display_handle: Option<RawDisplayHandle>,
    size: PhysicalSize<u32>,
    scale_factor: f64,
}

impl ExternalSurface {
    /// Describes a view to draw into. `width` and `height` are in physical pixels;
    /// `scale_factor` is physical pixels per logical point (2 or 3 on iOS).
    ///
    /// # Safety
    ///
    /// The handles must be valid, and the view (and display) they point to must stay alive
    /// until the `Context` using this surface is dropped. ggez creates and re-creates its wgpu
    /// surface from these handles and can't check either.
    // ggez denies `unsafe_code`; raw handles from another app are one of the allowed cases.
    #[allow(unsafe_code)]
    pub unsafe fn new(
        window_handle: RawWindowHandle,
        display_handle: Option<RawDisplayHandle>,
        width: u32,
        height: u32,
        scale_factor: f64,
    ) -> Self {
        ExternalSurface {
            window_handle,
            display_handle,
            size: PhysicalSize::new(width, height),
            scale_factor,
        }
    }
}

impl SurfaceHost {
    /// The winit window, or `None` for an external surface.
    pub(crate) fn window(&self) -> Option<&dyn Window> {
        match self {
            SurfaceHost::Winit(window) => Some(window.as_ref()),
            SurfaceHost::External(_) => None,
        }
    }

    /// The drawable size in physical pixels.
    pub(crate) fn surface_size(&self) -> PhysicalSize<u32> {
        match self {
            SurfaceHost::Winit(window) => window.surface_size(),
            SurfaceHost::External(surface) => surface.size,
        }
    }

    pub(crate) fn scale_factor(&self) -> f64 {
        match self {
            SurfaceHost::Winit(window) => window.scale_factor(),
            SurfaceHost::External(surface) => surface.scale_factor,
        }
    }

    /// Records the new size of an external surface. Does nothing for a winit window, whose size
    /// winit reports itself.
    pub(crate) fn set_external_size(&mut self, size: PhysicalSize<u32>, scale_factor: f64) {
        if let SurfaceHost::External(surface) = self {
            surface.size = size;
            surface.scale_factor = scale_factor;
        }
    }

    /// Tells winit a frame is about to be presented (it uses this to pace redraws). Host apps
    /// pace frames themselves.
    pub(crate) fn pre_present_notify(&self) {
        if let SurfaceHost::Winit(window) = self {
            window.pre_present_notify();
        }
    }

    /// Creates a wgpu surface for the window or view.
    pub(crate) fn create_wgpu_surface(
        &self,
        instance: &wgpu::Instance,
    ) -> GameResult<wgpu::Surface<'static>> {
        let surface = match self {
            SurfaceHost::Winit(window) => instance.create_surface(window.clone()),
            SurfaceHost::External(external_surface) => {
                let target = wgpu::SurfaceTargetUnsafe::RawHandle {
                    raw_display_handle: external_surface.display_handle,
                    raw_window_handle: external_surface.window_handle,
                };
                // SAFETY: `ExternalSurface::new`'s caller promised the handles are valid and that
                // the view outlives the `Context`, which owns this surface; the surface is
                // dropped with it (or earlier, by `destroy_surface`).
                #[allow(unsafe_code)]
                unsafe {
                    instance.create_surface_unsafe(target)
                }
            }
        };
        surface.map_err(|error| {
            warn!("Could not create a wgpu surface: {error}");
            GameError::GraphicsInitializationError
        })
    }
}
