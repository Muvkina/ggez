//! What the graphics context draws into: a winit window ggez created, or a view owned by
//! another app (the iPad editor's SwiftUI view, later an Android or web host).

use std::sync::Arc;

use winit::{
    dpi::{PhysicalInsets, PhysicalSize},
    window::Window,
};

use crate::{graphics::Rect, GameError, GameResult};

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
    /// The covered edges of the view (notch, home indicator, system bars); set by the host with
    /// `GraphicsContext::set_external_safe_area`. None at first.
    safe_area_insets: PhysicalInsets<u32>,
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
            safe_area_insets: PhysicalInsets::new(0, 0, 0, 0),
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

    /// How far the covered parts reach in from each edge, in physical pixels (all 0 when nothing
    /// is covered). winit reports this on iOS, macOS and the web; elsewhere it's 0 for now
    /// (Android: PLAN Phase 1 step 9).
    pub(crate) fn safe_area_insets(&self) -> PhysicalInsets<u32> {
        match self {
            SurfaceHost::Winit(window) => window.safe_area(),
            SurfaceHost::External(surface) => surface.safe_area_insets,
        }
    }

    /// Records the covered edges of an external surface. Does nothing for a winit window.
    pub(crate) fn set_external_safe_area(&mut self, insets: PhysicalInsets<u32>) {
        if let SurfaceHost::External(surface) = self {
            surface.safe_area_insets = insets;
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

/// The uncovered part of a `size` surface with `insets` covered at the edges, relative to its
/// top-left corner. Insets larger than the surface give an empty rect instead of underflowing
/// (winit keeps them inside the surface, but a host app's values aren't checked).
pub(crate) fn safe_area_rect(size: PhysicalSize<u32>, insets: PhysicalInsets<u32>) -> Rect {
    let width = size
        .width
        .saturating_sub(insets.left.saturating_add(insets.right));
    let height = size
        .height
        .saturating_sub(insets.top.saturating_add(insets.bottom));
    Rect::new(
        insets.left as f32,
        insets.top as f32,
        width as f32,
        height as f32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_area_is_the_surface_minus_the_insets() {
        let size = PhysicalSize::new(1170, 2532);
        let no_insets = PhysicalInsets::new(0, 0, 0, 0);
        assert_eq!(
            safe_area_rect(size, no_insets),
            Rect::new(0.0, 0.0, 1170.0, 2532.0)
        );
        // An iPhone in portrait: notch at the top, home indicator at the bottom.
        let phone_insets = PhysicalInsets::new(141, 0, 102, 0);
        assert_eq!(
            safe_area_rect(size, phone_insets),
            Rect::new(0.0, 141.0, 1170.0, 2289.0)
        );
    }

    #[test]
    fn insets_larger_than_the_surface_give_an_empty_area() {
        let insets = PhysicalInsets::new(300, 300, 300, u32::MAX);
        let area = safe_area_rect(PhysicalSize::new(400, 400), insets);
        assert_eq!((area.w, area.h), (0.0, 0.0));
    }
}
