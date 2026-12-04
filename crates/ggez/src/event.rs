//! The `event` module contains traits and structs to actually run your game mainloop
//! and handle top-level state, as well as handle input events such as keyboard
//! and mouse.
//!
//! If you don't want to use `ggez`'s built in event loop, you can
//! write your own mainloop and check for events on your own.  This is
//! not particularly hard, there's nothing special about the
//! `EventHandler` trait.  It just tries to simplify the process a
//! little.  For examples of how to write your own main loop, see the
//! source code for this module, or the [`eventloop`
//! example](https://github.com/ggez/ggez/blob/master/examples/eventloop.rs).

use std::cell::RefCell;
use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;
use std::rc::Rc;
use winit::{
    dpi,
    event::{
        ButtonSource, ElementState, MouseButton, MouseScrollDelta, PointerKind, PointerSource,
        TabletToolButton, TabletToolData, TouchPhase, WindowEvent,
    },
    event_loop::{ControlFlow, EventLoop},
    keyboard::{Key, NamedKey},
};

use crate::graphics::GraphicsContext;
use crate::input::touch::{
    touch_id_for_pointer, AppliedTouch, TouchContext, TouchUpdate, STYLUS_TOUCH_ID,
};
use crate::input::{self, keyboard::KeyInput};
use crate::{
    context::{ContextFields, HasMut},
    GameResult,
};
use crate::{Context, ContextBuilder, GameError};

use crate::context::GamepadContext;
#[cfg(feature = "gamepad")]
pub use crate::input::gamepad::GamepadId;
#[cfg(feature = "gamepad")]
pub use gilrs::{Axis, Button};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause};
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

/// Used in [`EventHandler::on_error()`](trait.EventHandler.html#method.on_error)
/// to specify where an error originated
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ErrorOrigin {
    /// error originated in `update()`
    Update,
    /// error originated in `draw()`
    Draw,
    /// error originated in `mouse_button_down_event()`
    MouseButtonDownEvent,
    /// error originated in `mouse_button_up_event()`
    MouseButtonUpEvent,
    /// error originated in `mouse_motion_event()`
    MouseMotionEvent,
    /// error originated in `raw_mouse_motion_event()`
    RawMouseMotionEvent,
    /// error originated in `mouse_enter_or_leave()`
    MouseEnterOrLeave,
    /// error originated in `mouse_wheel_event()`
    MouseWheelEvent,
    /// error originated in `key_down_event()`
    KeyDownEvent,
    /// error originated in `key_up_event()`
    KeyUpEvent,
    /// error originated in `touch_event()`
    TouchEvent,
    /// error originated in `hover_event()`
    HoverEvent,
    /// error originated in `gamepad_button_down_event()`
    GamepadButtonDownEvent,
    /// error originated in `gamepad_button_up_event()`
    GamepadButtonUpEvent,
    /// error originated in `gamepad_axis_event()`
    GamepadAxisEvent,
    /// error originated in `focus_event()`
    FocusEvent,
    /// error originated in `quit_event()`
    QuitEvent,
    /// error originated in `resize_event()`
    ResizeEvent,
    /// error originated in `suspend_event()`
    SuspendEvent,
    /// error originated in `resume_event()`
    ResumeEvent,
}

/// A trait defining event callbacks.  This is your primary interface with
/// `ggez`'s event loop.  Implement this trait for a type and
/// override at least the [`update()`](#tymethod.update) and
/// [`draw()`](#tymethod.draw) methods, then pass it to
/// [`event::run()`](fn.run.html) to run the game's mainloop.
///
/// The default event handlers do nothing, apart from
/// [`key_down_event()`](#method.key_down_event), which will by
/// default exit the game if the escape key is pressed.  Just
/// override the methods you want to use.
///
/// For the error type simply choose the default [`GameError`](../error/enum.GameError.html),
/// or something more generic, if your situation requires it.
pub trait EventHandler<C = Context, E = GameError>
where
    E: std::fmt::Debug + From<GameError>,
    C: HasMut<ContextFields> + HasMut<input::mouse::MouseContext>,
{
    /// Called upon each logic update to the game.
    /// This should be where the game's logic takes place.
    fn update(&mut self, _ctx: &mut C) -> Result<(), E>;

    /// Called to do the drawing of your game.
    /// You probably want to start this with
    /// [`Canvas::from_frame`](../graphics/struct.Canvas.html#method.from_frame) and end it
    /// with [`Canvas::finish`](../graphics/struct.Canvas.html#method.finish).
    fn draw(&mut self, _ctx: &mut C) -> Result<(), E>;

    /// A mouse button was pressed
    fn mouse_button_down_event(
        &mut self,
        _ctx: &mut C,
        _button: MouseButton,
        _x: f32,
        _y: f32,
    ) -> Result<(), E> {
        Ok(())
    }

    /// A mouse button was released
    fn mouse_button_up_event(
        &mut self,
        _ctx: &mut C,
        _button: MouseButton,
        _x: f32,
        _y: f32,
    ) -> Result<(), E> {
        Ok(())
    }

    /// The mouse was moved; it provides both absolute x and y coordinates in the window,
    /// and relative x and y coordinates compared to its last position.
    fn mouse_motion_event(
        &mut self,
        _ctx: &mut C,
        _x: f32,
        _y: f32,
        _dx: f32,
        _dy: f32,
    ) -> Result<(), E> {
        Ok(())
    }

    /// Returns the raw mouse emotion from DeviceEvent::MouseMotion. This is just the raw device movement of the mouse
    fn raw_mouse_motion_event(&mut self, _ctx: &mut C, _dx: f64, _dy: f64) -> Result<(), E> {
        Ok(())
    }

    /// mouse entered or left window area
    fn mouse_enter_or_leave(&mut self, _ctx: &mut C, _entered: bool) -> Result<(), E> {
        Ok(())
    }

    /// The mousewheel was scrolled, vertically (y, positive away from and negative toward the user)
    /// or horizontally (x, positive to the right and negative to the left).
    fn mouse_wheel_event(&mut self, _ctx: &mut C, _x: f32, _y: f32) -> Result<(), E> {
        Ok(())
    }

    /// A keyboard button was pressed.
    ///
    /// The default implementation of this will call [`ctx.request_quit()`](crate::Context::request_quit)
    /// when the escape key is pressed. If you override this with your own
    /// event handler you have to re-implement that functionality yourself.
    fn key_down_event(&mut self, ctx: &mut C, input: KeyInput, _repeated: bool) -> Result<(), E> {
        if input.event.logical_key == Key::Named(NamedKey::Escape) {
            HasMut::<ContextFields>::retrieve_mut(ctx).quit_requested = true;
        }
        Ok(())
    }

    /// A keyboard button was released.
    fn key_up_event(&mut self, _ctx: &mut C, _input: KeyInput) -> Result<(), E> {
        Ok(())
    }

    /// A finger or stylus touched the screen, moved, lifted, or was cancelled by the system
    /// (see [`Touch::phase`](input::touch::Touch::phase)). Every touch has its own id, so
    /// several fingers can be followed at once; `ctx.touch` holds all touches that are down.
    ///
    /// The first touch also acts as the left mouse button by default, calling the mouse
    /// callbacks after this one (see
    /// [`TouchContext::set_emulates_mouse`](input::touch::TouchContext::set_emulates_mouse)).
    fn touch_event(&mut self, _ctx: &mut C, _touch: &input::touch::Touch) -> Result<(), E> {
        Ok(())
    }

    /// A stylus moved above the screen without touching it, at `x`, `y` in physical pixels.
    /// `altitude` and `azimuth` are its angles in radians, as in
    /// [`Touch`](input::touch::Touch), when the device reports them. Only some platforms
    /// report hovering (web, Windows, Wayland).
    fn hover_event(
        &mut self,
        _ctx: &mut C,
        _x: f32,
        _y: f32,
        _altitude: Option<f32>,
        _azimuth: Option<f32>,
    ) -> Result<(), E> {
        Ok(())
    }

    /// A gamepad button was pressed; `id` identifies which gamepad.
    #[cfg(feature = "gamepad")]
    fn gamepad_button_down_event(
        &mut self,
        _ctx: &mut C,
        _btn: gilrs::Button,
        _id: GamepadId,
    ) -> Result<(), E> {
        Ok(())
    }

    /// A gamepad button was released; `id` identifies which gamepad.
    #[cfg(feature = "gamepad")]
    fn gamepad_button_up_event(
        &mut self,
        _ctx: &mut C,
        _btn: gilrs::Button,
        _id: GamepadId,
    ) -> Result<(), E> {
        Ok(())
    }

    /// A gamepad axis moved; `id` identifies which gamepad.
    #[cfg(feature = "gamepad")]
    fn gamepad_axis_event(
        &mut self,
        _ctx: &mut C,
        _axis: gilrs::Axis,
        _value: f32,
        _id: GamepadId,
    ) -> Result<(), E> {
        Ok(())
    }

    /// Called when the window is shown or hidden.
    fn focus_event(&mut self, _ctx: &mut C, _gained: bool) -> Result<(), E> {
        Ok(())
    }

    /// Called when the app is paused by the system: on iOS when it stops being active (going to
    /// the background, or covered by a call or Control Center), on Android when it's no longer
    /// visible, and on the web when the page goes into the back/forward cache. Desktop platforms
    /// never call it.
    ///
    /// `update` and `draw` aren't called until [`resume_event`](Self::resume_event), so this is
    /// the place to save progress or pause music.
    fn suspend_event(&mut self, _ctx: &mut C) -> Result<(), E> {
        Ok(())
    }

    /// Called when the app continues after [`suspend_event`](Self::suspend_event). Not called
    /// when the game first starts. The time spent suspended isn't counted in
    /// `ctx.time.delta()`.
    fn resume_event(&mut self, _ctx: &mut C) -> Result<(), E> {
        Ok(())
    }

    /// Called upon a quit event.  If it returns true,
    /// the game does not exit (the quit event is cancelled).
    fn quit_event(&mut self, _ctx: &mut C) -> Result<bool, E> {
        debug!("quit_event() callback called, quitting...");
        Ok(false)
    }

    /// Called when the user resizes the window, or when it is resized
    /// via [`GraphicsContext::set_mode()`](../graphics/struct.GraphicsContext.html#method.set_mode).
    fn resize_event(&mut self, _ctx: &mut C, _width: f32, _height: f32) -> Result<(), E> {
        Ok(())
    }

    /// Something went wrong, causing a `GameError` (or some other kind of error, depending on what you specified).
    /// If this returns true, the error was fatal, so the event loop ends, aborting the game.
    fn on_error(&mut self, _ctx: &mut C, _origin: ErrorOrigin, _e: E) -> bool {
        true
    }
}

/// Runs the game: creates the window and [`Context`] from `builder` once the event loop has
/// started, calls `make_state` to create the game state, then calls its [`EventHandler`]
/// callbacks until the game quits.
///
/// winit only allows creating windows while its event loop runs, which is why the game state
/// is made by a function receiving the finished `Context` instead of being passed in:
///
/// ```rust,no_run
/// # use ggez::{event, graphics, Context, ContextBuilder, GameResult};
/// # struct MyGame;
/// # impl MyGame { fn new(_ctx: &mut Context) -> GameResult<Self> { Ok(MyGame) } }
/// # impl event::EventHandler for MyGame {
/// #     fn update(&mut self, _ctx: &mut Context) -> GameResult { Ok(()) }
/// #     fn draw(&mut self, _ctx: &mut Context) -> GameResult { Ok(()) }
/// # }
/// fn main() -> GameResult {
///     let builder = ContextBuilder::new("my_game", "me");
///     event::run(builder, |ctx| MyGame::new(ctx))
/// }
/// ```
///
/// Errors from creating the context or the state are returned from `run`, except in a
/// browser: there `run` returns as soon as the game is set up to start (the browser runs the
/// event loop), and startup errors are logged instead. It does not try to do any framerate
/// limiting; see the [`timer`](../timer/index.html) module for that.
pub fn run<S, F>(builder: ContextBuilder, make_state: F) -> GameResult
where
    S: EventHandler<Context, GameError> + 'static,
    F: FnOnce(&mut Context) -> GameResult<S> + 'static,
{
    run_custom(
        move |event_loop| builder.build_async(event_loop),
        make_state,
    )
}

/// Like [`run`], for a custom context type (see `examples/custom_context.rs`): `make_context`
/// creates the window once the event loop has started and returns a future that finishes the
/// context, usually with [`ContextBuilder::custom_build`].
pub fn run_custom<S, C, E, MakeContext, MakeContextFuture, MakeState>(
    make_context: MakeContext,
    make_state: MakeState,
) -> GameResult
where
    S: EventHandler<C, E> + 'static,
    E: std::fmt::Debug + From<GameError> + 'static,
    C: 'static
        + HasMut<ContextFields>
        + HasMut<GraphicsContext>
        + HasMut<input::keyboard::KeyboardContext>
        + HasMut<input::mouse::MouseContext>
        + HasMut<input::touch::TouchContext>
        + HasMut<GamepadContext>
        + HasMut<crate::timer::TimeContext>,
    MakeContext: FnOnce(&dyn ActiveEventLoop) -> MakeContextFuture + 'static,
    MakeContextFuture: Future<Output = GameResult<C>> + 'static,
    MakeState: FnOnce(&mut C) -> GameResult<S> + 'static,
{
    let event_loop = EventLoop::new()?;
    // `run_app` takes a `'static` handler by value, so a startup error comes back through this
    // shared slot. Everything runs on the main thread, so `Rc<RefCell<...>>` is enough.
    let startup_error = Rc::new(RefCell::new(None));
    let app = GgezApplicationHandler {
        startup: Some(Startup {
            make_context: Box::new(move |event_loop| Box::pin(make_context(event_loop))),
            make_state: Box::new(make_state),
        }),
        waiting_for_context: None,
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        finished_context: Rc::new(RefCell::new(None)),
        game: None,
        startup_error: Rc::clone(&startup_error),
    };

    event_loop.run_app(app).map_err(GameError::EventLoopError)?;
    let startup_error = startup_error.borrow_mut().take();
    match startup_error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// Sets up the GPU and finishes the context, after the window exists.
type ContextFuture<C> = Pin<Box<dyn Future<Output = GameResult<C>>>>;
/// Creates the window once the event loop allows it, and returns the rest as a future.
type MakeContextFn<C> = Box<dyn FnOnce(&dyn ActiveEventLoop) -> ContextFuture<C>>;
/// Creates the game state from the new context.
type MakeStateFn<S, C> = Box<dyn FnOnce(&mut C) -> GameResult<S>>;

/// What `run` needs to start the game once the event loop allows creating a window.
struct Startup<S, C> {
    make_context: MakeContextFn<C>,
    make_state: MakeStateFn<S, C>,
}

/// The winit handler. It goes through three stages: `startup` until the first
/// `can_create_surfaces`, which creates the window; `waiting_for_context` while the GPU is set up
/// (immediate natively, asynchronous in browsers); then `game`.
struct GgezApplicationHandler<S, C, E>
where
    S: EventHandler<C, E> + 'static,
    E: std::fmt::Debug + From<GameError>,
    C: 'static
        + HasMut<ContextFields>
        + HasMut<GraphicsContext>
        + HasMut<input::keyboard::KeyboardContext>
        + HasMut<input::mouse::MouseContext>
        + HasMut<input::touch::TouchContext>
        + HasMut<GamepadContext>
        + HasMut<crate::timer::TimeContext>,
{
    startup: Option<Startup<S, C>>,
    /// Creates the game state once the context is finished.
    waiting_for_context: Option<MakeStateFn<S, C>>,
    /// In browsers, the context future runs on the page's event loop and leaves its result here,
    /// then wakes winit (`proxy_wake_up`). Everything is on the one main thread, so `Rc` is fine.
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    finished_context: Rc<RefCell<Option<GameResult<C>>>>,
    game: Option<RunningGame<S, C, E>>,
    /// An error from creating the context or the state, returned from `run`.
    startup_error: Rc<RefCell<Option<GameError>>>,
}

impl<S, C, E> GgezApplicationHandler<S, C, E>
where
    S: EventHandler<C, E> + 'static,
    E: std::fmt::Debug + From<GameError>,
    C: 'static
        + HasMut<ContextFields>
        + HasMut<GraphicsContext>
        + HasMut<input::keyboard::KeyboardContext>
        + HasMut<input::mouse::MouseContext>
        + HasMut<input::touch::TouchContext>
        + HasMut<GamepadContext>
        + HasMut<crate::timer::TimeContext>,
{
    /// Creates the game state once the context is finished, and starts running frames.
    fn finish_startup(&mut self, event_loop: &dyn ActiveEventLoop, context_result: GameResult<C>) {
        let Some(make_state) = self.waiting_for_context.take() else {
            return;
        };
        let started = context_result.and_then(|mut ctx| {
            let state = make_state(&mut ctx)?;
            Ok((ctx, state))
        });
        match started {
            Ok((ctx, state)) => {
                self.game = Some(RunningGame {
                    ctx,
                    state,
                    suspended: false,
                    _p: PhantomData,
                });
                // Run frames continuously from now on (winit's default waits for events).
                event_loop.set_control_flow(ControlFlow::Poll);
            }
            Err(error) => {
                // In a browser `run` has already returned, so the log is the only report.
                error!("Could not start the game: {error}");
                *self.startup_error.borrow_mut() = Some(error);
                event_loop.exit();
            }
        }
    }
}

impl<S, C, E> ApplicationHandler for GgezApplicationHandler<S, C, E>
where
    S: EventHandler<C, E> + 'static,
    E: std::fmt::Debug + From<GameError>,
    C: 'static
        + HasMut<ContextFields>
        + HasMut<GraphicsContext>
        + HasMut<input::keyboard::KeyboardContext>
        + HasMut<input::mouse::MouseContext>
        + HasMut<input::touch::TouchContext>
        + HasMut<GamepadContext>
        + HasMut<crate::timer::TimeContext>,
{
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        // Only the first call creates the window and the game. Later calls (Android, after
        // `destroy_surfaces`) re-create the surface.
        let Some(startup) = self.startup.take() else {
            if let Some(game) = &mut self.game {
                game.can_create_surfaces(event_loop);
            }
            return;
        };
        let context_future = (startup.make_context)(event_loop);
        self.waiting_for_context = Some(startup.make_state);

        // Natively the future is already finished when polled, so this doesn't block. Finishing
        // here, rather than through `wake_up` as in browsers, matters: winit notes that Windows
        // can drop wake-ups, and the game would then never start.
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        self.finish_startup(event_loop, pollster::block_on(context_future));

        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        {
            let finished_context = Rc::clone(&self.finished_context);
            let proxy = event_loop.create_proxy();
            wasm_bindgen_futures::spawn_local(async move {
                let context_result = context_future.await;
                *finished_context.borrow_mut() = Some(context_result);
                proxy.wake_up();
            });
        }
    }

    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        let context_result = self.finished_context.borrow_mut().take();
        if let Some(context_result) = context_result {
            self.finish_startup(event_loop, context_result);
        }
    }

    fn destroy_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        if let Some(game) = &mut self.game {
            game.destroy_surfaces(event_loop);
        }
    }

    fn suspended(&mut self, event_loop: &dyn ActiveEventLoop) {
        if let Some(game) = &mut self.game {
            game.suspended(event_loop);
        }
    }

    fn resumed(&mut self, event_loop: &dyn ActiveEventLoop) {
        if let Some(game) = &mut self.game {
            game.resumed(event_loop);
        }
    }

    fn new_events(&mut self, event_loop: &dyn ActiveEventLoop, cause: StartCause) {
        if let Some(game) = &mut self.game {
            game.new_events(event_loop, cause);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if let Some(game) = &mut self.game {
            game.window_event(event_loop, event);
        }
    }

    fn device_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        _device_id: Option<DeviceId>,
        event: DeviceEvent,
    ) {
        if let Some(game) = &mut self.game {
            game.device_event(event_loop, event);
        }
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        if let Some(game) = &mut self.game {
            game.about_to_wait(event_loop);
        }
    }
}

/// The running game: its context and state, and the per-event and per-frame logic.
struct RunningGame<S, C, E>
where
    S: EventHandler<C, E> + 'static,
    E: std::fmt::Debug + From<GameError>,
    C: 'static
        + HasMut<ContextFields>
        + HasMut<GraphicsContext>
        + HasMut<input::keyboard::KeyboardContext>
        + HasMut<input::mouse::MouseContext>
        + HasMut<input::touch::TouchContext>
        + HasMut<GamepadContext>
        + HasMut<crate::timer::TimeContext>,
{
    ctx: C,
    state: S,
    /// Between winit's `suspended` and `resumed` (iOS, Android and web only).
    suspended: bool,
    _p: PhantomData<E>,
}

impl<S, C, E> RunningGame<S, C, E>
where
    S: EventHandler<C, E> + 'static,
    E: std::fmt::Debug + From<GameError>,
    C: 'static
        + HasMut<ContextFields>
        + HasMut<GraphicsContext>
        + HasMut<input::keyboard::KeyboardContext>
        + HasMut<input::mouse::MouseContext>
        + HasMut<input::touch::TouchContext>
        + HasMut<GamepadContext>
        + HasMut<crate::timer::TimeContext>,
{
    fn new_events(&mut self, event_loop: &dyn ActiveEventLoop, _: StartCause) {
        // Also checked by `step_frame`; checking here too handles a quit while frames are paused.
        if handle_quit_request(&mut self.ctx, &mut self.state) == FrameOutcome::Quit {
            event_loop.exit();
            return;
        }
        self.update_control_flow(event_loop);
    }

    /// No frames run while the app is suspended or has no surface to draw to.
    fn is_paused(&mut self) -> bool {
        self.suspended || !HasMut::<GraphicsContext>::retrieve_mut(&mut self.ctx).has_surface()
    }

    /// Runs frames continuously, or waits for events while paused. Without a surface nothing
    /// limits the frame rate (presenting does that), so polling would spin the CPU.
    fn update_control_flow(&mut self, event_loop: &dyn ActiveEventLoop) {
        let control_flow = if self.is_paused() {
            ControlFlow::Wait
        } else {
            ControlFlow::Poll
        };
        event_loop.set_control_flow(control_flow);
    }

    /// Called whenever something that paused frames ends. If frames run again, the paused time
    /// is skipped so the next `update` doesn't see one huge frame.
    fn after_pause_ends(&mut self, event_loop: &dyn ActiveEventLoop) {
        if !self.is_paused() {
            HasMut::<crate::timer::TimeContext>::retrieve_mut(&mut self.ctx).skip_paused_time();
        }
        self.update_control_flow(event_loop);
    }

    fn destroy_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        HasMut::<GraphicsContext>::retrieve_mut(&mut self.ctx).destroy_surface();
        self.update_control_flow(event_loop);
    }

    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        if let Err(error) = HasMut::<GraphicsContext>::retrieve_mut(&mut self.ctx).create_surface()
        {
            error!("Error on GraphicsContext::create_surface(): {error:?}");
            eprintln!("Error on GraphicsContext::create_surface(): {error:?}");
            event_loop.exit();
            return;
        }
        self.after_pause_ends(event_loop);
    }

    fn suspended(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.suspended = true;
        self.update_control_flow(event_loop);
        if handle_suspend(&mut self.ctx, &mut self.state) == FrameOutcome::Quit {
            event_loop.exit();
        }
    }

    fn resumed(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.suspended = false;
        self.after_pause_ends(event_loop);
        if handle_resume(&mut self.ctx, &mut self.state) == FrameOutcome::Quit {
            event_loop.exit();
        }
    }

    fn window_event(&mut self, event_loop: &dyn ActiveEventLoop, event: WindowEvent) {
        if handle_window_event(&mut self.ctx, &mut self.state, event) == FrameOutcome::Quit {
            event_loop.exit();
        }
    }

    fn device_event(&mut self, event_loop: &dyn ActiveEventLoop, event: DeviceEvent) {
        if handle_device_event(&mut self.ctx, &mut self.state, event) == FrameOutcome::Quit {
            event_loop.exit();
        }
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.is_paused() {
            return;
        }
        if step_frame(&mut self.ctx, &mut self.state) == FrameOutcome::Quit {
            event_loop.exit();
        }
    }
}

/// Whether the game keeps running after [`step_frame`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum FrameOutcome {
    /// Keep calling `step_frame`.
    Continue,
    /// The game quit (`ctx.request_quit()` that `quit_event` didn't cancel) or hit an error
    /// `on_error` called fatal. Stop calling `step_frame` and drop the context.
    Quit,
}

/// Runs one frame of the game: handles a pending quit request, ticks the timer, delivers
/// gamepad events, calls `update`, then `draw` between `begin_frame` and `end_frame`, and saves
/// the keyboard, mouse and touch state for the `is_just_pressed`-style queries.
///
/// [`run`] calls this for every frame. Call it yourself when another app drives the frames,
/// such as a host app drawing into its own view (see `examples/hosted_surface.rs`): once per
/// display refresh, after passing that frame's input to the context. Errors from the
/// callbacks go to [`EventHandler::on_error`].
pub fn step_frame<S, C, E>(ctx: &mut C, state: &mut S) -> FrameOutcome
where
    S: EventHandler<C, E>,
    E: std::fmt::Debug + From<GameError>,
    C: HasMut<ContextFields>
        + HasMut<GraphicsContext>
        + HasMut<input::keyboard::KeyboardContext>
        + HasMut<input::mouse::MouseContext>
        + HasMut<input::touch::TouchContext>
        + HasMut<GamepadContext>
        + HasMut<crate::timer::TimeContext>,
{
    match run_frame(ctx, state) {
        // Once quit, every later call returns `Quit` before running anything (winit can call
        // `about_to_wait` many more times before its loop actually ends).
        FrameOutcome::Quit => stop_game(ctx),
        FrameOutcome::Continue => FrameOutcome::Continue,
    }
}

/// The body of [`step_frame`].
fn run_frame<S, C, E>(ctx: &mut C, state: &mut S) -> FrameOutcome
where
    S: EventHandler<C, E>,
    E: std::fmt::Debug + From<GameError>,
    C: HasMut<ContextFields>
        + HasMut<GraphicsContext>
        + HasMut<input::keyboard::KeyboardContext>
        + HasMut<input::mouse::MouseContext>
        + HasMut<input::touch::TouchContext>
        + HasMut<GamepadContext>
        + HasMut<crate::timer::TimeContext>,
{
    if handle_quit_request(ctx, state) == FrameOutcome::Quit {
        return FrameOutcome::Quit;
    }
    HasMut::<crate::timer::TimeContext>::retrieve_mut(ctx).tick();

    #[cfg(feature = "gamepad")]
    while let Some(gilrs::Event { id, event, .. }) =
        HasMut::<GamepadContext>::retrieve_mut(ctx).next_event()
    {
        let (result, origin) = match event {
            gilrs::EventType::ButtonPressed(button, _) => (
                state.gamepad_button_down_event(ctx, button, GamepadId(id)),
                ErrorOrigin::GamepadButtonDownEvent,
            ),
            gilrs::EventType::ButtonReleased(button, _) => (
                state.gamepad_button_up_event(ctx, button, GamepadId(id)),
                ErrorOrigin::GamepadButtonUpEvent,
            ),
            gilrs::EventType::AxisChanged(axis, value, _) => (
                state.gamepad_axis_event(ctx, axis, value, GamepadId(id)),
                ErrorOrigin::GamepadAxisEvent,
            ),
            _ => continue,
        };
        if is_fatal_error(ctx, result, state, origin) {
            return FrameOutcome::Quit;
        }
    }

    let update_result = state.update(ctx);
    if is_fatal_error(ctx, update_result, state, ErrorOrigin::Update) {
        return FrameOutcome::Quit;
    }
    // GPU errors from outside drawing (creating images or buffers in `setup` or `update`), so
    // they aren't reported by the first canvas `draw` finishes.
    let pending_gpu_error = HasMut::<GraphicsContext>::retrieve_mut(ctx)
        .take_gpu_error()
        .map_err(E::from);
    if is_fatal_error(ctx, pending_gpu_error, state, ErrorOrigin::Update) {
        return FrameOutcome::Quit;
    }

    let mut outcome = FrameOutcome::Continue;
    // `Ok(false)`: the surface is occluded or destroyed, so this frame isn't drawn.
    match HasMut::<GraphicsContext>::retrieve_mut(ctx).begin_frame() {
        Ok(true) => {
            let draw_result = state.draw(ctx);
            if is_fatal_error(ctx, draw_result, state, ErrorOrigin::Draw) {
                return FrameOutcome::Quit;
            }
            // Goes to `on_error` like a draw error: GPU errors in commands recorded outside a
            // canvas are reported here.
            let end_result = HasMut::<GraphicsContext>::retrieve_mut(ctx)
                .end_frame()
                .map_err(E::from);
            if is_fatal_error(ctx, end_result, state, ErrorOrigin::Draw) {
                outcome = FrameOutcome::Quit;
            }
        }
        Ok(false) => {}
        Err(error) => {
            error!("Error on GraphicsContext::begin_frame(): {error:?}");
            eprintln!("Error on GraphicsContext::begin_frame(): {error:?}");
            outcome = FrameOutcome::Quit;
        }
    }

    // The mouse delta adds up over a frame, so it starts from zero for the next one.
    HasMut::<input::mouse::MouseContext>::retrieve_mut(ctx).reset_delta();
    // The "previous frame" state behind `is_key_just_pressed` and similar queries.
    HasMut::<input::keyboard::KeyboardContext>::retrieve_mut(ctx).save_keyboard_state();
    HasMut::<input::mouse::MouseContext>::retrieve_mut(ctx).save_mouse_state();
    HasMut::<TouchContext>::retrieve_mut(ctx).save_touch_state();
    outcome
}

/// Delivers one window event to the game: updates ggez's input and window state, then calls
/// the matching [`EventHandler`] callback (keys, mouse, touch, resize, focus, close).
///
/// [`run`] calls this for every winit window event. A host app that drives the game itself
/// (see [`step_frame`]) calls it to pass input in, building winit's event types (all their
/// fields are public, and `FingerId::from_raw` / `DeviceId::from_raw` make ids). For a host's
/// view ([`ExternalSurface`](crate::graphics::ExternalSurface)), `SurfaceResized` also records
/// the view's new size, so forwarding it is enough.
///
/// Returns [`FrameOutcome::Quit`] once the game should stop (closing accepted by `quit_event`,
/// or a fatal error).
pub fn handle_window_event<S, C, E>(
    ctx: &mut C,
    state: &mut S,
    mut event: WindowEvent,
) -> FrameOutcome
where
    S: EventHandler<C, E>,
    E: std::fmt::Debug + From<GameError>,
    C: HasMut<ContextFields>
        + HasMut<GraphicsContext>
        + HasMut<input::keyboard::KeyboardContext>
        + HasMut<input::mouse::MouseContext>
        + HasMut<input::touch::TouchContext>,
{
    update_context_for_window_event(ctx, &mut event);

    // Fingers and pens touching the screen were recorded by `update_context_for_window_event`
    // (and losing focus cancelled every touch).
    let (touch_outcome, delivered_touches) = deliver_pending_touches(ctx, state);
    if touch_outcome == FrameOutcome::Quit {
        return FrameOutcome::Quit;
    }
    if delivered_touches && !matches!(event, WindowEvent::Focused(_)) {
        return touch_outcome;
    }
    let hover_is_mouse = HasMut::<TouchContext>::retrieve_mut(ctx).hover_moves_mouse();
    let callback_result = match event {
        WindowEvent::SurfaceResized(size) => Some((
            state.resize_event(ctx, size.width as f32, size.height as f32),
            ErrorOrigin::ResizeEvent,
        )),
        WindowEvent::CloseRequested => match state.quit_event(ctx) {
            Ok(false) => {
                HasMut::<ContextFields>::retrieve_mut(ctx).continuing = false;
                None
            }
            Ok(true) => None,
            Err(error) => Some((Err(error), ErrorOrigin::QuitEvent)),
        },
        WindowEvent::Focused(gained) => {
            Some((state.focus_event(ctx, gained), ErrorOrigin::FocusEvent))
        }
        WindowEvent::KeyboardInput { event, .. } => {
            let mods =
                HasMut::<input::keyboard::KeyboardContext>::retrieve_mut(ctx).active_modifiers;
            let repeat = event.repeat;
            let key_state = event.state;
            let input = KeyInput { event, mods };
            Some(match key_state {
                ElementState::Pressed => (
                    state.key_down_event(ctx, input, repeat),
                    ErrorOrigin::KeyDownEvent,
                ),
                ElementState::Released => (state.key_up_event(ctx, input), ErrorOrigin::KeyUpEvent),
            })
        }
        WindowEvent::MouseWheel { delta, .. } => {
            let scale_factor = HasMut::<GraphicsContext>::retrieve_mut(ctx).scale_factor();
            let (x, y) = match delta {
                MouseScrollDelta::LineDelta(x, y) => (x, y),
                MouseScrollDelta::PixelDelta(pos) => {
                    let dpi::LogicalPosition { x, y } = pos.to_logical::<f32>(scale_factor);
                    (x, y)
                }
                // `MouseScrollDelta` is `#[non_exhaustive]` in winit 0.31.
                _ => return FrameOutcome::Continue,
            };
            Some((
                state.mouse_wheel_event(ctx, x, y),
                ErrorOrigin::MouseWheelEvent,
            ))
        }
        // winit 0.31 reports mouse, touch and pen input as pointer events. Fingers and pens
        // touching the screen were delivered above; these are the events for touches that
        // weren't down (their start came before the game did).
        WindowEvent::PointerButton {
            button:
                ButtonSource::Touch { .. }
                | ButtonSource::TabletTool {
                    button: TabletToolButton::Contact,
                    ..
                },
            ..
        }
        | WindowEvent::PointerMoved {
            source: PointerSource::Touch { .. },
            ..
        } => None,
        // A pen's other buttons (the barrel button) are mouse buttons.
        WindowEvent::PointerButton {
            state: element_state,
            button,
            ..
        } => {
            let Some(button) = button.mouse_button() else {
                return FrameOutcome::Continue;
            };
            let position = HasMut::<input::mouse::MouseContext>::retrieve_mut(ctx).position();
            Some(match element_state {
                ElementState::Pressed => (
                    state.mouse_button_down_event(ctx, button, position.x, position.y),
                    ErrorOrigin::MouseButtonDownEvent,
                ),
                ElementState::Released => (
                    state.mouse_button_up_event(ctx, button, position.x, position.y),
                    ErrorOrigin::MouseButtonUpEvent,
                ),
            })
        }
        // A pen that isn't touching the screen (one that is was delivered above).
        WindowEvent::PointerMoved {
            position,
            source: PointerSource::TabletTool { data, .. },
            ..
        } => return deliver_hover(ctx, state, position, data),
        WindowEvent::PointerMoved { .. } => {
            let mouse = HasMut::<input::mouse::MouseContext>::retrieve_mut(ctx);
            let (position, delta) = (mouse.position(), mouse.last_delta());
            Some((
                state.mouse_motion_event(ctx, position.x, position.y, delta.x, delta.y),
                ErrorOrigin::MouseMotionEvent,
            ))
        }
        WindowEvent::PointerEntered { kind, .. } if is_mouse_pointer(kind, hover_is_mouse) => {
            Some((
                state.mouse_enter_or_leave(ctx, true),
                ErrorOrigin::MouseEnterOrLeave,
            ))
        }
        WindowEvent::PointerLeft { kind, .. } if is_mouse_pointer(kind, hover_is_mouse) => Some((
            state.mouse_enter_or_leave(ctx, false),
            ErrorOrigin::MouseEnterOrLeave,
        )),
        _ => None,
    };

    if let Some((result, origin)) = callback_result {
        if is_fatal_error(ctx, result, state, origin) {
            return stop_game(ctx);
        }
    }
    current_outcome(ctx)
}

/// `Continue` unless the game was told to stop (for example by `quit_event`).
fn current_outcome<C: HasMut<ContextFields>>(ctx: &mut C) -> FrameOutcome {
    if HasMut::<ContextFields>::retrieve_mut(ctx).continuing {
        FrameOutcome::Continue
    } else {
        FrameOutcome::Quit
    }
}

/// Delivers the touch events recorded for the current event (see `deliver_touch`). Returns
/// the outcome and whether there were any.
fn deliver_pending_touches<S, C, E>(ctx: &mut C, state: &mut S) -> (FrameOutcome, bool)
where
    S: EventHandler<C, E>,
    E: std::fmt::Debug + From<GameError>,
    C: HasMut<ContextFields> + HasMut<input::mouse::MouseContext> + HasMut<TouchContext>,
{
    let pending = HasMut::<TouchContext>::retrieve_mut(ctx).take_pending();
    let mut outcome = FrameOutcome::Continue;
    for applied in &pending {
        outcome = deliver_touch(ctx, state, *applied);
        if outcome == FrameOutcome::Quit {
            break;
        }
    }
    let delivered = !pending.is_empty();
    HasMut::<TouchContext>::retrieve_mut(ctx).return_pending_buffer(pending);
    (outcome, delivered)
}

/// Presses, moves and releases the emulated mouse for the touch events recorded for the
/// current event that drive it.
fn emulate_mouse_for_pending_touches<C>(ctx: &mut C)
where
    C: HasMut<input::mouse::MouseContext> + HasMut<TouchContext>,
{
    let pending_count = HasMut::<TouchContext>::retrieve_mut(ctx).pending().len();
    for index in 0..pending_count {
        let applied = HasMut::<TouchContext>::retrieve_mut(ctx).pending()[index];
        if !applied.drives_mouse {
            continue;
        }
        let touch = applied.touch;
        let mouse = HasMut::<input::mouse::MouseContext>::retrieve_mut(ctx);
        mouse.handle_move(touch.position.x, touch.position.y);
        match touch.phase {
            TouchPhase::Started => mouse.set_button(MouseButton::Left, true),
            TouchPhase::Moved => {}
            TouchPhase::Ended | TouchPhase::Cancelled => {
                mouse.set_button(MouseButton::Left, false);
            }
        }
    }
}

/// Calls `touch_event` for a recorded touch event, then, when the touch drives the emulated
/// mouse, the matching mouse callback (the mouse state was updated with the touch).
fn deliver_touch<S, C, E>(ctx: &mut C, state: &mut S, applied: AppliedTouch) -> FrameOutcome
where
    S: EventHandler<C, E>,
    E: std::fmt::Debug + From<GameError>,
    C: HasMut<ContextFields> + HasMut<input::mouse::MouseContext>,
{
    let touch = applied.touch;
    let touch_result = state.touch_event(ctx, &touch);
    if is_fatal_error(ctx, touch_result, state, ErrorOrigin::TouchEvent) {
        return stop_game(ctx);
    }
    if applied.drives_mouse {
        let (x, y) = (touch.position.x, touch.position.y);
        let (mouse_result, origin) = match touch.phase {
            TouchPhase::Started => (
                state.mouse_button_down_event(ctx, MouseButton::Left, x, y),
                ErrorOrigin::MouseButtonDownEvent,
            ),
            TouchPhase::Moved => {
                let delta = HasMut::<input::mouse::MouseContext>::retrieve_mut(ctx).last_delta();
                (
                    state.mouse_motion_event(ctx, x, y, delta.x, delta.y),
                    ErrorOrigin::MouseMotionEvent,
                )
            }
            TouchPhase::Ended | TouchPhase::Cancelled => (
                state.mouse_button_up_event(ctx, MouseButton::Left, x, y),
                ErrorOrigin::MouseButtonUpEvent,
            ),
        };
        if is_fatal_error(ctx, mouse_result, state, origin) {
            return stop_game(ctx);
        }
    }
    current_outcome(ctx)
}

/// Calls `hover_event` for a pen above the screen, then `mouse_motion_event` when touches
/// emulate the mouse (the mouse position was updated with the pen's).
fn deliver_hover<S, C, E>(
    ctx: &mut C,
    state: &mut S,
    position: dpi::PhysicalPosition<f64>,
    data: TabletToolData,
) -> FrameOutcome
where
    S: EventHandler<C, E>,
    E: std::fmt::Debug + From<GameError>,
    C: HasMut<ContextFields> + HasMut<input::mouse::MouseContext> + HasMut<TouchContext>,
{
    let (x, y) = (position.x as f32, position.y as f32);
    let angle = data.angle();
    let hover_result = state.hover_event(
        ctx,
        x,
        y,
        angle.map(|angle| angle.altitude as f32),
        angle.map(|angle| angle.azimuth as f32),
    );
    if is_fatal_error(ctx, hover_result, state, ErrorOrigin::HoverEvent) {
        return stop_game(ctx);
    }
    if HasMut::<TouchContext>::retrieve_mut(ctx).hover_moves_mouse() {
        let delta = HasMut::<input::mouse::MouseContext>::retrieve_mut(ctx).last_delta();
        let motion_result = state.mouse_motion_event(ctx, x, y, delta.x, delta.y);
        if is_fatal_error(ctx, motion_result, state, ErrorOrigin::MouseMotionEvent) {
            return stop_game(ctx);
        }
    }
    current_outcome(ctx)
}

/// Delivers one device event to the game: raw mouse motion (unaccelerated, and still reported
/// when the cursor is grabbed) goes to `raw_mouse_motion_event`. Like [`handle_window_event`],
/// for [`run`] and for host apps.
pub fn handle_device_event<S, C, E>(
    ctx: &mut C,
    state: &mut S,
    mut event: DeviceEvent,
) -> FrameOutcome
where
    S: EventHandler<C, E>,
    E: std::fmt::Debug + From<GameError>,
    C: HasMut<ContextFields>
        + HasMut<GraphicsContext>
        + HasMut<input::keyboard::KeyboardContext>
        + HasMut<input::mouse::MouseContext>,
{
    process_device_event(ctx, &mut None, &mut event);
    if let DeviceEvent::PointerMotion { delta } = event {
        let result = state.raw_mouse_motion_event(ctx, delta.0, delta.1);
        if is_fatal_error(ctx, result, state, ErrorOrigin::RawMouseMotionEvent) {
            return stop_game(ctx);
        }
    }
    FrameOutcome::Continue
}

/// Tells the game the app was paused by the system (`suspend_event`). Call it, then stop calling
/// [`step_frame`] until [`handle_resume`]. [`run`] does this for winit's `suspended`.
pub fn handle_suspend<S, C, E>(ctx: &mut C, state: &mut S) -> FrameOutcome
where
    S: EventHandler<C, E>,
    E: std::fmt::Debug + From<GameError>,
    C: HasMut<ContextFields>
        + HasMut<GraphicsContext>
        + HasMut<input::keyboard::KeyboardContext>
        + HasMut<input::mouse::MouseContext>
        + HasMut<TouchContext>,
{
    // Touches that are down won't get their ends while the app is in the background.
    let touches = HasMut::<TouchContext>::retrieve_mut(ctx);
    touches.clear_pending();
    touches.cancel_all();
    emulate_mouse_for_pending_touches(ctx);
    if deliver_pending_touches(ctx, state).0 == FrameOutcome::Quit {
        return FrameOutcome::Quit;
    }
    let result = state.suspend_event(ctx);
    if is_fatal_error(ctx, result, state, ErrorOrigin::SuspendEvent) {
        return stop_game(ctx);
    }
    FrameOutcome::Continue
}

/// Tells the game the app continues after [`handle_suspend`] (`resume_event`). The time spent
/// suspended is skipped, so the next frame's delta doesn't include it.
pub fn handle_resume<S, C, E>(ctx: &mut C, state: &mut S) -> FrameOutcome
where
    S: EventHandler<C, E>,
    E: std::fmt::Debug + From<GameError>,
    C: HasMut<ContextFields>
        + HasMut<GraphicsContext>
        + HasMut<input::keyboard::KeyboardContext>
        + HasMut<input::mouse::MouseContext>
        + HasMut<crate::timer::TimeContext>,
{
    HasMut::<crate::timer::TimeContext>::retrieve_mut(ctx).skip_paused_time();
    let result = state.resume_event(ctx);
    if is_fatal_error(ctx, result, state, ErrorOrigin::ResumeEvent) {
        return stop_game(ctx);
    }
    FrameOutcome::Continue
}

/// Marks the game as stopped, so every later `step_frame` or `handle_*` call returns `Quit`.
fn stop_game<C: HasMut<ContextFields>>(ctx: &mut C) -> FrameOutcome {
    HasMut::<ContextFields>::retrieve_mut(ctx).continuing = false;
    FrameOutcome::Quit
}

/// Handles `ctx.request_quit()`: asks `quit_event`, which can cancel it. Returns `Quit` once the
/// game should stop.
fn handle_quit_request<S, C, E>(ctx: &mut C, state: &mut S) -> FrameOutcome
where
    S: EventHandler<C, E>,
    E: std::fmt::Debug + From<GameError>,
    C: HasMut<ContextFields> + HasMut<input::mouse::MouseContext>,
{
    if HasMut::<ContextFields>::retrieve_mut(ctx).quit_requested {
        let quit_result = state.quit_event(ctx);
        HasMut::<ContextFields>::retrieve_mut(ctx).quit_requested = false;
        match quit_result {
            Ok(false) => HasMut::<ContextFields>::retrieve_mut(ctx).continuing = false,
            Ok(true) => {}
            Err(error) => {
                if is_fatal_error(ctx, Err::<(), E>(error), state, ErrorOrigin::QuitEvent) {
                    return FrameOutcome::Quit;
                }
            }
        }
    }
    if HasMut::<ContextFields>::retrieve_mut(ctx).continuing {
        FrameOutcome::Continue
    } else {
        FrameOutcome::Quit
    }
}

/// Reports an error from an `EventHandler` callback to `on_error`, and returns whether it was
/// fatal (the game should stop).
fn is_fatal_error<T, C, E, S>(
    ctx: &mut C,
    event_result: Result<T, E>,
    state: &mut S,
    origin: ErrorOrigin,
) -> bool
where
    S: EventHandler<C, E>,
    E: std::fmt::Debug + From<GameError>,
    C: HasMut<ContextFields> + HasMut<input::mouse::MouseContext>,
{
    if let Err(error) = event_result {
        error!("Error on EventHandler {origin:?}: {error:?}");
        eprintln!("Error on EventHandler {origin:?}: {error:?}");
        return state.on_error(ctx, origin, error);
    }
    false
}

/// True for pointers that act as the mouse: mice, and a pen above the screen while
/// `hover_is_mouse` (`TouchContext::hover_moves_mouse`). Fingers, and pens touching the screen,
/// are touches.
fn is_mouse_pointer(kind: PointerKind, hover_is_mouse: bool) -> bool {
    match kind {
        PointerKind::Touch(_) => false,
        PointerKind::TabletTool(_) => hover_is_mouse,
        _ => true,
    }
}

/// The touch update for a finger or pen touching the screen, or `None` for any other event
/// (including a pen moving above the screen).
fn touch_update_for_event(touches: &TouchContext, event: &WindowEvent) -> Option<TouchUpdate> {
    let point = |position: &dpi::PhysicalPosition<f64>| mint::Point2 {
        x: position.x as f32,
        y: position.y as f32,
    };
    let button_phase = |element_state: &ElementState| match element_state {
        ElementState::Pressed => TouchPhase::Started,
        ElementState::Released => TouchPhase::Ended,
    };
    match event {
        WindowEvent::PointerButton {
            state: element_state,
            position,
            button: ButtonSource::Touch { finger_id, force },
            ..
        } => Some(TouchUpdate::finger(
            finger_id.into_raw() as u64,
            button_phase(element_state),
            point(position),
            *force,
        )),
        WindowEvent::PointerButton {
            state: element_state,
            position,
            button:
                ButtonSource::TabletTool {
                    kind,
                    button: TabletToolButton::Contact,
                    data,
                },
            ..
        } => Some(TouchUpdate::stylus(
            *kind,
            button_phase(element_state),
            point(position),
            data,
        )),
        WindowEvent::PointerMoved {
            position,
            source: PointerSource::Touch { finger_id, force },
            ..
        } => Some(TouchUpdate::finger(
            finger_id.into_raw() as u64,
            TouchPhase::Moved,
            point(position),
            *force,
        )),
        // Only a pen touching the screen is a touch; above it, it hovers.
        WindowEvent::PointerMoved {
            position,
            source: PointerSource::TabletTool { kind, data },
            ..
        } if touches.touch(STYLUS_TOUCH_ID).is_some() => Some(TouchUpdate::stylus(
            *kind,
            TouchPhase::Moved,
            point(position),
            data,
        )),
        // Leaving without a release: the system cancelled the touch.
        WindowEvent::PointerLeft { position, kind, .. } => {
            let id = touch_id_for_pointer(*kind)?;
            let touch = touches.touch(id)?;
            Some(TouchUpdate {
                id,
                phase: TouchPhase::Cancelled,
                tool: touch.tool,
                position: position.as_ref().map_or(touch.position, point),
                force: None,
                altitude: touch.altitude,
                azimuth: touch.azimuth,
            })
        }
        _ => None,
    }
}

/// Feeds a `DeviceEvent` into the `Context` so it can update any internal
/// state it needs to, such as detecting mouse movements.  If you are
/// rolling your own event loop, you should call this on the events you
/// receive before processing them yourself.
pub fn process_device_event<C>(ctx: &mut C, _: &mut Option<DeviceId>, event: &mut DeviceEvent)
where
    C: HasMut<input::mouse::MouseContext>,
{
    if let DeviceEvent::PointerMotion { delta } = event {
        let mouse = HasMut::<input::mouse::MouseContext>::retrieve_mut(ctx);
        mouse.handle_motion(delta.0, delta.1);
    }
}

/// Feeds a `WindowEvent` into the `Context` so it can update any internal
/// state it needs to, such as detecting window resizes.  If you are
/// rolling your own event loop, you should call this on the events you
/// receive before processing them yourself.
///
/// This also records touches (`ctx.touch`) and the mouse state they emulate. Call either this
/// or [`handle_window_event`] for an event, not both: `handle_window_event` does this itself,
/// and a second call would record the touch twice.
pub fn process_window_event<C>(ctx: &mut C, _: &mut WindowId, event: &mut WindowEvent)
where
    C: HasMut<ContextFields>
        + HasMut<GraphicsContext>
        + HasMut<input::keyboard::KeyboardContext>
        + HasMut<input::mouse::MouseContext>
        + HasMut<input::touch::TouchContext>,
{
    update_context_for_window_event(ctx, event);
}

/// The body of [`process_window_event`], without the window id a host app doesn't have.
fn update_context_for_window_event<C>(ctx: &mut C, event: &mut WindowEvent)
where
    C: HasMut<ContextFields>
        + HasMut<GraphicsContext>
        + HasMut<input::keyboard::KeyboardContext>
        + HasMut<input::mouse::MouseContext>
        + HasMut<input::touch::TouchContext>,
{
    // The touch events recorded here are the ones `handle_window_event` delivers.
    let touches = HasMut::<TouchContext>::retrieve_mut(ctx);
    touches.clear_pending();
    let touch_update = touch_update_for_event(touches, event);
    if let Some(update) = touch_update {
        let _recorded = touches.apply(update);
    } else if matches!(event, WindowEvent::Focused(false)) {
        // Touches that are down won't get their ends.
        touches.cancel_all();
    }
    emulate_mouse_for_pending_touches(ctx);
    if touch_update.is_some() {
        return;
    }
    let hover_is_mouse = HasMut::<TouchContext>::retrieve_mut(ctx).hover_moves_mouse();
    match event {
        WindowEvent::SurfaceResized(size) => {
            let gfx = HasMut::<GraphicsContext>::retrieve_mut(ctx);
            if gfx.window().is_some() {
                gfx.on_resize();
            } else {
                // A host app's view: the event carries the only record of its new size.
                let scale_factor = gfx.scale_factor();
                gfx.resize_external(size.width, size.height, scale_factor);
            }
        }
        // Touches were handled above. A pen above the screen moves the mouse when touches
        // emulate it and none drives it.
        WindowEvent::PointerMoved {
            position: physical_position,
            source,
            ..
        } => {
            let is_pen = matches!(source, PointerSource::TabletTool { .. });
            if !is_pen || hover_is_mouse {
                let mouse = HasMut::<input::mouse::MouseContext>::retrieve_mut(ctx);
                mouse.handle_move(physical_position.x as f32, physical_position.y as f32);
            }
        }
        // winit 0.31 no longer sends a `PointerMoved` after `PointerEntered`, so take the
        // position from the enter event.
        WindowEvent::PointerEntered {
            position: physical_position,
            kind,
            ..
        } if is_mouse_pointer(*kind, hover_is_mouse) => {
            let mouse = HasMut::<input::mouse::MouseContext>::retrieve_mut(ctx);
            mouse.handle_move(physical_position.x as f32, physical_position.y as f32);
        }
        // Mouse buttons, and a pen's other buttons (touches were handled above).
        WindowEvent::PointerButton { button, state, .. } => {
            if let Some(mouse_button) = button.clone().mouse_button() {
                let mouse = HasMut::<input::mouse::MouseContext>::retrieve_mut(ctx);
                mouse.set_button(mouse_button, *state == ElementState::Pressed);
            }
        }
        WindowEvent::ModifiersChanged(mods) => {
            let keyboard = HasMut::<input::keyboard::KeyboardContext>::retrieve_mut(ctx);
            keyboard.active_modifiers = mods.state();
        }
        WindowEvent::KeyboardInput { event, .. } => {
            let keyboard = HasMut::<input::keyboard::KeyboardContext>::retrieve_mut(ctx);
            let pressed = event.state == ElementState::Pressed;
            keyboard.set_logical_key(&event.logical_key, pressed);
            keyboard.set_physical_key(&event.physical_key, pressed);
        }
        WindowEvent::ScaleFactorChanged {
            surface_size_writer,
            ..
        } => {
            let fields = HasMut::<ContextFields>::retrieve_mut(ctx);
            if !fields.conf.window_mode.resize_on_scale_factor_change {
                // actively set the new_inner_size to be the desired size
                // to stop winit from resizing our window
                let _ = surface_size_writer.request_surface_size(
                    winit::dpi::PhysicalSize::<u32>::from([
                        fields.conf.window_mode.width,
                        fields.conf.window_mode.height,
                    ]),
                );
            }
        }
        _ => (),
    }
}
