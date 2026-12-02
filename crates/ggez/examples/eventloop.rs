//! This example demonstrates how to roll your own event loop,
//! if for some reason you want to do that instead of using the `EventHandler`
//! trait to do that for you.
//!
//! This is how `ggez::event::run()` works, mostly, (if you want to see which parts were left out
//! of this example, check [event.rs](https://github.com/ggez/ggez/blob/master/src/event.rs),
//! it really is not doing anything magical.  But, if you want a bit more power over
//! the control flow of your game, this is how you get it.
//!
//! It is functionally identical to the `super_simple.rs` example apart from that.

use ggez::graphics::{self, Color, DrawMode};
use ggez::GameResult;
use ggez::{event, GameError};
use ggez::{Context, ContextBuilder};

use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::WindowId;

struct CustomApplicationHandler {
    /// Held until winit allows creating the window (`can_create_surfaces`).
    builder: Option<ContextBuilder>,
    /// The context, once the window exists.
    ctx: Option<Context>,
    position: f32,
}

impl ApplicationHandler for CustomApplicationHandler {
    // winit 0.31 only allows creating windows here, after the event loop has started.
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        let Some(builder) = self.builder.take() else {
            // Called again after `destroy_surfaces` (Android, back from the background).
            if let Some(ctx) = &mut self.ctx {
                if let Err(error) = ctx.gfx.create_surface() {
                    eprintln!("Could not re-create the surface: {error}");
                    event_loop.exit();
                }
                ctx.time.skip_paused_time();
            }
            return;
        };
        match builder.build(event_loop) {
            Ok(ctx) => {
                self.ctx = Some(ctx);
                event_loop.set_control_flow(ControlFlow::Poll);
            }
            Err(error) => {
                eprintln!("Could not create the context: {error}");
                event_loop.exit();
            }
        }
    }

    // Android drops the window's surface while the app is in the background. Until
    // `can_create_surfaces` runs again, `begin_frame` returns `false`.
    fn destroy_surfaces(&mut self, _event_loop: &dyn ActiveEventLoop) {
        if let Some(ctx) = &mut self.ctx {
            ctx.gfx.destroy_surface();
        }
    }

    fn new_events(&mut self, event_loop: &dyn ActiveEventLoop, _: StartCause) {
        let Some(ctx) = &mut self.ctx else {
            return;
        };
        if ctx.fields.quit_requested {
            ctx.fields.continuing = false;
        }
        if !ctx.fields.continuing {
            event_loop.exit();
        }
    }

    fn window_event(
        &mut self,
        _event_loop: &dyn ActiveEventLoop,
        mut window_id: WindowId,
        mut event: WindowEvent,
    ) {
        let Some(ctx) = &mut self.ctx else {
            return;
        };
        // This tells `ggez` to update it's internal states, should the event require that.
        // These include cursor position, view updating on resize, etc.
        event::process_window_event(ctx, &mut window_id, &mut event);

        match event {
            WindowEvent::CloseRequested => {
                ctx.request_quit();
            }
            WindowEvent::KeyboardInput { event, .. }
                if Key::Named(NamedKey::Escape) == event.logical_key =>
            {
                ctx.request_quit();
            }
            // `CloseRequested` and `KeyboardInput` events won't appear here.
            x => println!("Other window event fired: {x:?}"),
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &dyn ActiveEventLoop,
        mut device_id: Option<DeviceId>,
        mut event: DeviceEvent,
    ) {
        let Some(ctx) = &mut self.ctx else {
            return;
        };
        // This tells `ggez` to update it's internal states, should the event require that.
        // These include cursor position, view updating on resize, etc.
        event::process_device_event(ctx, &mut device_id, &mut event);

        println!("Device event fired: {event:?}");
    }

    fn about_to_wait(&mut self, _event_loop: &dyn ActiveEventLoop) {
        let Some(ctx) = &mut self.ctx else {
            return;
        };
        // Tell the timer stuff a frame has happened.
        // Without this the FPS timer functions and such won't work.
        ctx.time.tick();

        // Update
        self.position += 1.0;

        // Draw, unless the surface is temporarily unavailable.
        if ctx.gfx.begin_frame().unwrap() {
            let mut canvas =
                graphics::Canvas::from_frame(ctx, graphics::Color::from([0.1, 0.2, 0.3, 1.0]));

            let circle = graphics::Mesh::new_circle(
                ctx,
                DrawMode::fill(),
                ggez::glam::Vec2::new(0.0, 0.0),
                100.0,
                2.0,
                Color::WHITE,
            )
            .unwrap();
            canvas.draw(&circle, ggez::glam::Vec2::new(self.position, 380.0));

            canvas.finish(ctx).unwrap();
            ctx.gfx.end_frame().unwrap();
        }

        // reset the mouse delta for the next frame
        // necessary because it's calculated cumulatively each cycle
        ctx.mouse.reset_delta();

        // Copy the state of the keyboard into the KeyboardContext and
        // the mouse into the MouseContext.
        // Not required for this example but important if you want to
        // use the functions keyboard::is_key_just_pressed/released and
        // mouse::is_button_just_pressed/released.
        ctx.keyboard.save_keyboard_state();
        ctx.mouse.save_mouse_state();

        ggez::timer::yield_now();
    }
}

pub fn main() -> GameResult {
    let app = CustomApplicationHandler {
        builder: Some(ContextBuilder::new("eventloop", "ggez")),
        ctx: None,
        position: 1.0,
    };

    // Handle events. Refer to `winit` docs for more information.
    EventLoop::new()?
        .run_app(app)
        .map_err(GameError::EventLoopError)
}
