//! Drawing into a view owned by another app, the way an editor app (such as lez's planned iPad
//! editor) hosts ggez: the app owns the window and its event loop, and ggez only gets the raw
//! platform handles of the view to draw into (`ExternalSurface`). Here a plain winit window
//! plays the host's view, so this runs on desktop.
//!
//! The host does what ggez's `event::run` would otherwise do: it builds the context with
//! `ContextBuilder::build_hosted`, passes input in with `event::handle_window_event` (winit's
//! event types; a host on another platform builds them from its own events, and a
//! `SurfaceResized` also records the view's new size), and runs each frame of an ordinary
//! `EventHandler` game with `event::step_frame`. Window-only calls such as `set_window_title`
//! quietly do nothing, since the window belongs to the host.
//!
//! Click to move the circle; Escape quits (ggez's default `key_down_event`).

use std::sync::Arc;

use ggez::event::{self, EventHandler, FrameOutcome};
use ggez::graphics::{self, Color, DrawMode, ExternalSurface, Text};
use ggez::{Context, ContextBuilder, GameError, GameResult};

use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId};

/// An ordinary ggez game; nothing in it knows it runs inside a host app.
struct MainState {
    circle_x: f32,
}

impl EventHandler for MainState {
    fn update(&mut self, ctx: &mut Context) -> GameResult {
        // `max`: a minimized window is 0 wide, and `% 0.0` would make the position NaN for good.
        self.circle_x = (self.circle_x + 2.0) % ctx.gfx.drawable_size().0.max(1.0);
        Ok(())
    }

    fn mouse_button_down_event(
        &mut self,
        _ctx: &mut Context,
        _button: ggez::input::mouse::MouseButton,
        x: f32,
        _y: f32,
    ) -> GameResult {
        self.circle_x = x;
        Ok(())
    }

    fn draw(&mut self, ctx: &mut Context) -> GameResult {
        let mut canvas = graphics::Canvas::from_frame(ctx, Color::from([0.1, 0.2, 0.3, 1.0]));
        let circle = graphics::Mesh::new_circle(
            ctx,
            DrawMode::fill(),
            ggez::glam::Vec2::new(0.0, 0.0),
            60.0,
            1.0,
            Color::WHITE,
        )?;
        canvas.draw(&circle, ggez::glam::Vec2::new(self.circle_x, 200.0));
        let (drawable_width, drawable_height) = ctx.gfx.drawable_size();
        let window_position = ctx.gfx.window_position()?;
        let info = Text::new(format!(
            "Drawn by ggez into the host's view: {drawable_width}x{drawable_height} pixels\n\
             window_position() without a window: ({}, {})",
            window_position.x, window_position.y
        ));
        canvas.draw(&info, ggez::glam::Vec2::new(16.0, 16.0));
        canvas.finish(ctx)
    }
}

struct HostApplication {
    /// Held until the host's window exists.
    builder: Option<ContextBuilder>,
    state: MainState,
    // Declared before `window`: fields drop in declaration order, and the context (with its
    // surface) must be gone before the window it draws into (`ExternalSurface::new`'s rule).
    ctx: Option<Context>,
    /// The host's own window, standing in for an app's view.
    window: Option<Arc<dyn Window>>,
}

impl HostApplication {
    /// Creates the host's window, then a ggez context drawing into it through raw handles.
    fn start(&mut self, event_loop: &dyn ActiveEventLoop) -> GameResult {
        let Some(builder) = self.builder.take() else {
            return Ok(());
        };
        let window: Arc<dyn Window> = Arc::from(event_loop.create_window(
            WindowAttributes::default().with_title("Host app (ggez draws inside)"),
        )?);

        let window_handle = window
            .rwh_06_window_handle()
            .window_handle()
            .map_err(|error| GameError::WindowError(error.to_string()))?
            .as_raw();
        let display_handle = window
            .rwh_06_display_handle()
            .display_handle()
            .map_err(|error| GameError::WindowError(error.to_string()))?
            .as_raw();
        let size = window.surface_size();
        // SAFETY: the handles come from `window`, which `self.window` keeps alive until after
        // `self.ctx` (and with it the surface) is dropped; see the field order above.
        let surface = unsafe {
            ExternalSurface::new(
                window_handle,
                Some(display_handle),
                size.width,
                size.height,
                window.scale_factor(),
            )
        };

        let ctx = pollster::block_on(builder.build_hosted(surface))?;
        // The window belongs to the host, so this quietly does nothing.
        ctx.gfx.set_window_title("ignored: the host owns the title");
        self.ctx = Some(ctx);
        self.window = Some(window);
        Ok(())
    }
}

impl ApplicationHandler for HostApplication {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        match self.start(event_loop) {
            Ok(()) => event_loop.set_control_flow(ControlFlow::Poll),
            Err(error) => {
                eprintln!("Could not start: {error}");
                event_loop.exit();
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        // The host forwards its view's input and size changes; ggez can't see the window.
        // (A scale factor change would go to `GraphicsContext::resize_external`.)
        if let Some(ctx) = &mut self.ctx {
            if event::handle_window_event(ctx, &mut self.state, event) == FrameOutcome::Quit {
                event_loop.exit();
            }
        }
    }

    // The host's frame callback (a display link on iOS): one ggez frame per call.
    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        if let Some(ctx) = &mut self.ctx {
            if event::step_frame(ctx, &mut self.state) == FrameOutcome::Quit {
                event_loop.exit();
            }
        }
    }
}

pub fn main() -> GameResult {
    let app = HostApplication {
        builder: Some(ContextBuilder::new("hosted_surface", "ggez")),
        state: MainState { circle_x: 0.0 },
        ctx: None,
        window: None,
    };
    EventLoop::new()?
        .run_app(app)
        .map_err(GameError::EventLoopError)
}
