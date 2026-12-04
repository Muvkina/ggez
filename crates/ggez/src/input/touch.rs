//! Multi-touch and stylus input.
//!
//! Every finger and stylus on the screen is a [`Touch`] with its own id, from the moment it
//! touches down until it lifts or the system cancels it. [`TouchContext`] keeps the touches
//! that are down now, and the ones that started or ended this frame.
//!
//! By default the first finger (or stylus) also acts as the left mouse button, so games written
//! for the mouse work on touch screens; see [`TouchContext::set_emulates_mouse`].

use web_time::Instant;
use winit::event::{Force, PointerKind, TabletToolData, TabletToolKind};

pub use winit::event::TouchPhase;

/// What touched the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TouchTool {
    /// A finger.
    Finger,
    /// A pen or pencil (including Apple Pencil).
    Stylus,
    /// The eraser end of a pen.
    Eraser,
    /// Something else, such as a tablet's puck.
    Unknown,
}

impl TouchTool {
    /// The tool for a winit tablet tool.
    pub(crate) fn from_tablet_tool(kind: TabletToolKind) -> Self {
        match kind {
            TabletToolKind::Finger => TouchTool::Finger,
            TabletToolKind::Eraser => TouchTool::Eraser,
            TabletToolKind::Mouse | TabletToolKind::Lens => TouchTool::Unknown,
            // `TabletToolKind` is `#[non_exhaustive]`: pens, pencils, brushes, airbrushes and
            // any later kind are styluses.
            _ => TouchTool::Stylus,
        }
    }
}

/// The id winit's pens get: a platform reports at most one pen at a time, and a pen has no
/// finger id of its own. Small enough to be exact in a Lua number; finger ids are small
/// counters or (on iOS) aligned addresses, so they don't reach it.
pub const STYLUS_TOUCH_ID: u64 = u32::MAX as u64;

/// One finger or stylus on the screen, as of its latest event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Touch {
    /// Stays the same from `Started` until `Ended` or `Cancelled`. The system may reuse an id
    /// for a later touch.
    pub id: u64,
    /// What this event was: the touch started, moved, ended (lifted) or was cancelled by the
    /// system.
    pub phase: TouchPhase,
    /// What is touching the screen.
    pub tool: TouchTool,
    /// Position in physical pixels, like the mouse position.
    pub position: mint::Point2<f32>,
    /// The position at the touch's previous event (the same as `position` when it started).
    pub previous_position: mint::Point2<f32>,
    /// How hard the screen is pressed, from 0 to 1, if the device reports it.
    pub force: Option<f32>,
    /// A stylus's angle in radians: 0 lying flat on the screen, pi/2 upright. `None` for
    /// fingers and when the device doesn't report it.
    pub altitude: Option<f32>,
    /// The direction a stylus points, in radians clockwise from the screen's x axis. `None`
    /// for fingers and when the device doesn't report it.
    pub azimuth: Option<f32>,
    /// How far a stylus is turned around its own length (barrel roll), in radians clockwise.
    /// Reported for pens on Windows and Wayland, and Apple Pencil Pro through a host app.
    /// Browsers can't tell whether a pen reports it, so on the web it's 0 for pens without it.
    pub roll: Option<f32>,
    /// Seconds since the game started, when this event arrived.
    pub timestamp: f64,
}

/// A stylus above the screen, not touching it (see `EventHandler::hover_event`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hover {
    /// What is hovering (a stylus or its eraser end).
    pub tool: TouchTool,
    /// Position in physical pixels, like the mouse position.
    pub position: mint::Point2<f32>,
    /// Angles in radians, as in [`Touch`], when the device reports them.
    pub altitude: Option<f32>,
    /// See [`Touch::azimuth`].
    pub azimuth: Option<f32>,
    /// See [`Touch::roll`].
    pub roll: Option<f32>,
}

impl Hover {
    /// A hover from winit's tablet tool data.
    pub(crate) fn from_tablet_tool(
        kind: TabletToolKind,
        position: mint::Point2<f32>,
        data: &TabletToolData,
    ) -> Self {
        let angle = data.clone().angle();
        Hover {
            tool: TouchTool::from_tablet_tool(kind),
            position,
            altitude: angle.map(|angle| angle.altitude as f32),
            azimuth: angle.map(|angle| angle.azimuth as f32),
            roll: roll_from_twist(data.twist),
        }
    }
}

/// winit's pen twist (whole degrees clockwise, 0 to 359) in radians.
fn roll_from_twist(twist: Option<u16>) -> Option<f32> {
    twist.map(|degrees| f32::from(degrees).to_radians())
}

/// A touch event as read from a window event, before the touch's history is known.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TouchUpdate {
    pub id: u64,
    pub phase: TouchPhase,
    pub tool: TouchTool,
    pub position: mint::Point2<f32>,
    pub force: Option<f32>,
    pub altitude: Option<f32>,
    pub azimuth: Option<f32>,
    pub roll: Option<f32>,
}

impl TouchUpdate {
    /// A finger update from winit's touch data.
    pub(crate) fn finger(
        finger_id: u64,
        phase: TouchPhase,
        position: mint::Point2<f32>,
        force: Option<Force>,
    ) -> Self {
        TouchUpdate {
            id: finger_id,
            phase,
            tool: TouchTool::Finger,
            position,
            force: force.map(|force| force.normalized(None) as f32),
            altitude: None,
            azimuth: None,
            roll: None,
        }
    }

    /// A stylus update from winit's tablet tool data.
    pub(crate) fn stylus(
        kind: TabletToolKind,
        phase: TouchPhase,
        position: mint::Point2<f32>,
        data: &TabletToolData,
    ) -> Self {
        let angle = data.clone().angle();
        TouchUpdate {
            id: STYLUS_TOUCH_ID,
            phase,
            tool: TouchTool::from_tablet_tool(kind),
            position,
            // The force along the pen, like iOS reports it for Apple Pencil.
            force: data.force.map(|force| force.normalized(None) as f32),
            altitude: angle.map(|angle| angle.altitude as f32),
            azimuth: angle.map(|angle| angle.azimuth as f32),
            roll: roll_from_twist(data.twist),
        }
    }
}

/// The result of one touch event, for the event dispatcher.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AppliedTouch {
    pub touch: Touch,
    /// This touch is the one driving the emulated mouse (see `set_emulates_mouse`).
    pub drives_mouse: bool,
}

/// The id of the touch a winit pointer kind belongs to, if it's a finger or stylus.
pub(crate) fn touch_id_for_pointer(kind: PointerKind) -> Option<u64> {
    match kind {
        PointerKind::Touch(finger_id) => Some(finger_id.into_raw() as u64),
        PointerKind::TabletTool(_) => Some(STYLUS_TOUCH_ID),
        _ => None,
    }
}

/// The touches on the screen. Kept up to date from window events; the "this frame" lists are
/// cleared after each frame.
#[derive(Debug, Clone)]
pub struct TouchContext {
    /// The touches that are down, in the order they started.
    active: Vec<Touch>,
    started_this_frame: Vec<Touch>,
    ended_this_frame: Vec<Touch>,
    /// The touch driving the emulated mouse: the first one to start (with emulation on) while
    /// none was down.
    mouse_touch: Option<u64>,
    emulates_mouse: bool,
    /// When the game started, for `Touch::timestamp`.
    start: Instant,
    /// The touch events recorded for the current window event, for the dispatcher to pass to
    /// the game's callbacks. Usually one; losing focus cancels every touch.
    pending: Vec<AppliedTouch>,
}

impl Default for TouchContext {
    fn default() -> Self {
        Self::new()
    }
}

impl TouchContext {
    /// No touches, with mouse emulation on.
    pub fn new() -> Self {
        TouchContext {
            active: Vec::new(),
            started_this_frame: Vec::new(),
            ended_this_frame: Vec::new(),
            mouse_touch: None,
            emulates_mouse: true,
            start: Instant::now(),
            pending: Vec::new(),
        }
    }

    /// The touches that are down, in the order they started.
    pub fn touches(&self) -> &[Touch] {
        &self.active
    }

    /// The touch with this id, if it's down.
    pub fn touch(&self, id: u64) -> Option<&Touch> {
        self.active.iter().find(|touch| touch.id == id)
    }

    /// How many touches are down.
    pub fn count(&self) -> usize {
        self.active.len()
    }

    /// The touches that started this frame, as of their `Started` event (some may have ended
    /// already).
    pub fn just_started(&self) -> &[Touch] {
        &self.started_this_frame
    }

    /// The touches that ended or were cancelled this frame, as of that event.
    pub fn just_ended(&self) -> &[Touch] {
        &self.ended_this_frame
    }

    /// Whether the first touch also acts as the left mouse button (on by default): it moves
    /// the mouse position, presses and releases the button, and calls the mouse callbacks.
    /// While no touch does, a stylus hovering over the screen moves the mouse too.
    pub fn emulates_mouse(&self) -> bool {
        self.emulates_mouse
    }

    /// Turns mouse emulation on or off (see [`emulates_mouse`](Self::emulates_mouse)), from
    /// the next touch that starts: a touch already driving the mouse keeps doing so until it
    /// ends, so the button's press and release stay paired.
    pub fn set_emulates_mouse(&mut self, emulates_mouse: bool) {
        self.emulates_mouse = emulates_mouse;
    }

    /// Whether a hovering stylus moves the mouse: emulation is on and no touch drives it.
    pub(crate) fn hover_moves_mouse(&self) -> bool {
        self.emulates_mouse && self.mouse_touch.is_none()
    }

    /// Records a touch event. Returns `None` for a move or end of a touch that isn't down
    /// (its start came before the game did, or it was already cancelled).
    pub(crate) fn apply(&mut self, update: TouchUpdate) -> Option<AppliedTouch> {
        let timestamp = self.start.elapsed().as_secs_f64();
        let existing_index = self.active.iter().position(|touch| touch.id == update.id);
        let previous_position = match (update.phase, existing_index) {
            (TouchPhase::Started, _) => update.position,
            (_, Some(index)) => self.active[index].position,
            (_, None) => return None,
        };
        let touch = Touch {
            id: update.id,
            phase: update.phase,
            tool: update.tool,
            position: update.position,
            previous_position,
            force: update.force,
            altitude: update.altitude,
            azimuth: update.azimuth,
            roll: update.roll,
            timestamp,
        };
        let drives_mouse = match update.phase {
            TouchPhase::Started => {
                // A second start for an id that's down means its end was lost; start over.
                self.active.retain(|active| active.id != touch.id);
                self.active.push(touch);
                self.started_this_frame.push(touch);
                if self.mouse_touch.is_none() && self.emulates_mouse {
                    self.mouse_touch = Some(touch.id);
                }
                self.mouse_touch == Some(touch.id)
            }
            TouchPhase::Moved => {
                if let Some(index) = existing_index {
                    self.active[index] = touch;
                }
                self.mouse_touch == Some(touch.id)
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.active.retain(|active| active.id != touch.id);
                self.ended_this_frame.push(touch);
                let was_mouse = self.mouse_touch == Some(touch.id);
                if was_mouse {
                    self.mouse_touch = None;
                }
                was_mouse
            }
        };
        let applied = AppliedTouch {
            touch,
            drives_mouse,
        };
        self.pending.push(applied);
        Some(applied)
    }

    /// Cancels every touch that's down, for when their ends won't arrive (the window lost
    /// focus, or the app was suspended).
    pub(crate) fn cancel_all(&mut self) {
        let timestamp = self.start.elapsed().as_secs_f64();
        for active in &self.active {
            let touch = Touch {
                phase: TouchPhase::Cancelled,
                previous_position: active.position,
                timestamp,
                ..*active
            };
            self.ended_this_frame.push(touch);
            self.pending.push(AppliedTouch {
                touch,
                drives_mouse: self.mouse_touch == Some(touch.id),
            });
        }
        self.active.clear();
        self.mouse_touch = None;
    }

    /// The touch events recorded for the current window event (see `pending`). Hand the list
    /// back with `return_pending_buffer`, so its memory is reused.
    pub(crate) fn take_pending(&mut self) -> Vec<AppliedTouch> {
        std::mem::take(&mut self.pending)
    }

    /// Takes back the list from `take_pending`, emptied, to reuse its memory.
    pub(crate) fn return_pending_buffer(&mut self, mut buffer: Vec<AppliedTouch>) {
        buffer.clear();
        if self.pending.is_empty() {
            self.pending = buffer;
        }
    }

    /// The touch events recorded for the current window event.
    pub(crate) fn pending(&self) -> &[AppliedTouch] {
        &self.pending
    }

    /// Forgets the recorded touch events, before the next window event is read.
    pub(crate) fn clear_pending(&mut self) {
        self.pending.clear();
    }

    /// Clears the started and ended lists. Called after each frame.
    pub fn save_touch_state(&mut self) {
        self.started_this_frame.clear();
        self.ended_this_frame.clear();
        self.pending.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(id: u64, phase: TouchPhase, x: f32) -> TouchUpdate {
        TouchUpdate {
            id,
            phase,
            tool: TouchTool::Finger,
            position: mint::Point2 { x, y: 0.0 },
            force: None,
            altitude: None,
            azimuth: None,
            roll: None,
        }
    }

    #[test]
    fn twist_becomes_roll_in_radians() {
        assert_eq!(roll_from_twist(None), None);
        assert_eq!(roll_from_twist(Some(180)), Some(std::f32::consts::PI));
    }

    #[test]
    fn touches_are_tracked_from_start_to_end() {
        let mut touches = TouchContext::new();
        assert!(touches
            .apply(update(1, TouchPhase::Started, 10.0))
            .is_some());
        assert!(touches
            .apply(update(2, TouchPhase::Started, 20.0))
            .is_some());
        let moved = touches
            .apply(update(1, TouchPhase::Moved, 15.0))
            .expect("touch 1 is down");
        assert_eq!(moved.touch.previous_position.x, 10.0);
        assert_eq!(touches.count(), 2);
        assert_eq!(touches.touch(1).map(|touch| touch.position.x), Some(15.0));

        assert!(touches.apply(update(1, TouchPhase::Ended, 16.0)).is_some());
        assert_eq!(touches.count(), 1);
        assert_eq!(touches.touches()[0].id, 2);
        assert_eq!(touches.just_started().len(), 2);
        assert_eq!(touches.just_ended()[0].previous_position.x, 15.0);

        touches.save_touch_state();
        assert!(touches.just_started().is_empty());
        assert!(touches.just_ended().is_empty());
        assert_eq!(touches.count(), 1);
    }

    #[test]
    fn events_for_unknown_touches_are_ignored() {
        let mut touches = TouchContext::new();
        assert_eq!(touches.apply(update(7, TouchPhase::Moved, 1.0)), None);
        assert_eq!(touches.apply(update(7, TouchPhase::Ended, 1.0)), None);
        assert!(touches.just_ended().is_empty());
    }

    #[test]
    fn only_the_first_touch_drives_the_mouse() {
        let mut touches = TouchContext::new();
        let first = touches.apply(update(1, TouchPhase::Started, 0.0));
        let second = touches.apply(update(2, TouchPhase::Started, 0.0));
        assert!(first.is_some_and(|applied| applied.drives_mouse));
        assert!(second.is_some_and(|applied| !applied.drives_mouse));
        // The second finger doesn't take over when the first lifts.
        let first_end = touches.apply(update(1, TouchPhase::Ended, 0.0));
        assert!(first_end.is_some_and(|applied| applied.drives_mouse));
        let second_move = touches.apply(update(2, TouchPhase::Moved, 0.0));
        assert!(second_move.is_some_and(|applied| !applied.drives_mouse));
        assert!(touches
            .apply(update(2, TouchPhase::Cancelled, 0.0))
            .is_some());
        let third = touches.apply(update(3, TouchPhase::Started, 0.0));
        assert!(third.is_some_and(|applied| applied.drives_mouse));

        // Switching emulation off affects the next touch, so the third one still releases
        // the button it pressed.
        touches.set_emulates_mouse(false);
        let third_end = touches.apply(update(3, TouchPhase::Ended, 0.0));
        assert!(third_end.is_some_and(|applied| applied.drives_mouse));
        let fourth = touches.apply(update(4, TouchPhase::Started, 0.0));
        assert!(fourth.is_some_and(|applied| !applied.drives_mouse));
        assert!(!touches.hover_moves_mouse());
    }

    #[test]
    fn cancel_all_ends_every_touch() {
        let mut touches = TouchContext::new();
        assert!(touches.apply(update(1, TouchPhase::Started, 1.0)).is_some());
        assert!(touches.apply(update(2, TouchPhase::Started, 2.0)).is_some());
        assert!(!touches.hover_moves_mouse());
        touches.clear_pending();
        touches.cancel_all();
        assert_eq!(touches.count(), 0);
        let cancelled = touches.take_pending();
        assert_eq!(cancelled.len(), 2);
        assert!(cancelled
            .iter()
            .all(|applied| applied.touch.phase == TouchPhase::Cancelled));
        assert!(cancelled[0].drives_mouse && !cancelled[1].drives_mouse);
        assert_eq!(touches.just_ended().len(), 2);
        assert!(touches.hover_moves_mouse());
    }

    #[test]
    fn a_repeated_start_replaces_the_touch() {
        let mut touches = TouchContext::new();
        assert!(touches.apply(update(1, TouchPhase::Started, 0.0)).is_some());
        assert!(touches.apply(update(1, TouchPhase::Started, 5.0)).is_some());
        assert_eq!(touches.count(), 1);
        assert_eq!(touches.touches()[0].position.x, 5.0);
    }

    #[test]
    fn pen_kinds_map_to_tools() {
        assert_eq!(
            TouchTool::from_tablet_tool(TabletToolKind::Pencil),
            TouchTool::Stylus
        );
        assert_eq!(
            TouchTool::from_tablet_tool(TabletToolKind::Eraser),
            TouchTool::Eraser
        );
        assert_eq!(
            TouchTool::from_tablet_tool(TabletToolKind::Lens),
            TouchTool::Unknown
        );
    }
}
