-- Luau definition file for the lez scripting API (crates/lez).
--
-- This describes the Lua-facing API for editor completion and type checking with
-- luau-lsp. It does not run any code: the real implementations are the mlua bindings
-- in crates/lez. Keep the two in sync: when a binding is added, changed or removed in
-- Rust, update the matching line here in the same commit.
--
-- Status: covers the planned P0 API from the coverage checklist. Not every entry is
-- implemented in crates/lez yet.
--
-- Editor setup (VS Code, "Luau Language Server" extension), in the game folder's
-- .vscode/settings.json:
--
--   {
--       "luau-lsp.platform.type": "standard",
--       "luau-lsp.types.definitionFiles": ["<path to>/lua-api/lez.d.luau"]
--   }
--
-- (The definitionFiles format has changed between luau-lsp versions; check the
-- extension's README if the array form is rejected.)
--
-- Hooks are global functions defined by the game script; all are optional. luau-lsp can't
-- infer their parameter types, so copy the annotated signatures below to get completion.
--
--   function setup(ctx: Context) end                      -- once, after the script loads
--   function update(ctx: Context) end
--   function draw(ctx: Context) end
--
--   -- key_name is the physical key (layout-independent, nil for keys winit can't identify);
--   -- logical_key what it types with the current layout (see LogicalKeyName; nil for dead
--   -- keys). Escape does NOT quit automatically; call ctx:request_quit() yourself if you
--   -- want that.
--   function key_down_event(ctx: Context, key_name: KeyName?, repeated: boolean, logical_key: LogicalKeyName?) end
--   function key_up_event(ctx: Context, key_name: KeyName?, logical_key: LogicalKeyName?) end
--   -- Printable text typed by a key press (layout- and shift-aware); for text fields.
--   -- Control keys (Enter, Backspace, Tab, ...) come only through key events.
--   function text_input_event(ctx: Context, text: string) end
--
--   -- A finger or stylus touched the screen, moved, lifted or was cancelled (touch.phase).
--   -- The first touch also arrives as left-button mouse events unless
--   -- ctx.touch:set_emulates_mouse(false).
--   function touch_event(ctx: Context, touch: Touch) end
--   -- A stylus above the screen without touching it (web, Windows, Wayland).
--   function hover_event(ctx: Context, hover: Hover) end
--   function mouse_button_down_event(ctx: Context, button: MouseButtonName, x: number, y: number) end
--   function mouse_button_up_event(ctx: Context, button: MouseButtonName, x: number, y: number) end
--   function mouse_motion_event(ctx: Context, x: number, y: number, delta_x: number, delta_y: number) end
--   -- Raw device movement, e.g. for mouse-look with a grabbed cursor.
--   function raw_mouse_motion_event(ctx: Context, delta_x: number, delta_y: number) end
--   -- Gamepads (see ctx.gamepad): gamepad is the gamepad's number.
--   function gamepad_button_down_event(ctx: Context, button: GamepadButtonName, gamepad: number) end
--   function gamepad_button_up_event(ctx: Context, button: GamepadButtonName, gamepad: number) end
--   function gamepad_axis_event(ctx: Context, axis: GamepadAxisName, value: number, gamepad: number) end
--   function mouse_wheel_event(ctx: Context, x: number, y: number) end
--   function mouse_enter_or_leave(ctx: Context, entered: boolean) end
--
--   function resize_event(ctx: Context, width: number, height: number) end
--   function focus_event(ctx: Context, gained: boolean) end
--   -- iOS, Android and web only: the app was paused by the system (sent to the background) and
--   -- later continues. update and draw don't run in between; save progress in suspend_event.
--   function suspend_event(ctx: Context) end
--   function resume_event(ctx: Context) end
--   -- Return true to cancel quitting (e.g. to ask "save first?"); nil or false quits.
--   function quit_event(ctx: Context): boolean? end
--
-- An error in a hook prints the Lua message and stack traceback, then ends the game.

--------------------------------------------------------------------------------
-- Value types
--------------------------------------------------------------------------------

-- Vec2, Vec3, Rect, Color, Quat, Mat4 and Camera3d are tables with methods, made with their
-- constructors: `ggez.Vec2.new(x, y)`, `ggez.Rect.new(x, y, w, h)`, `ggez.Color.new(r, g, b, a?)`.
-- The API only accepts values made that way, so a plain `{ x = 1, y = 2 }` is an error
-- (also here, at type-check time). Convert plain tables, e.g. from `ggez.json_decode`, with
-- `ggez.Vec2.from(table)`. Fields can be read and changed directly (`position.x += 1`);
-- `table.clone(value)` copies a value and keeps its methods. Methods are also reachable as
-- `ggez.Vec2.length(vector)`. Declared as extern types so luau-lsp rejects plain tables;
-- at runtime they are tables (implemented in crates/lez/src/values/value_types.luau).

declare extern type Vec2 with
    x: number
    y: number
    function length(self): number
    function length_squared(self): number
    -- A zero vector stays zero.
    function normalized(self): Vec2
    function dot(self, other: Vec2): number
    function distance(self, other: Vec2): number
    -- amount 0 gives self, 1 gives other.
    function lerp(self, other: Vec2, amount: number): Vec2
    function __add(self, other: Vec2): Vec2
    function __sub(self, other: Vec2): Vec2
    -- `vector * number`, `number * vector`, or component-wise `vector * vector`.
    function __mul(self, other: number | Vec2): Vec2
    function __div(self, other: number | Vec2): Vec2
    function __unm(self): Vec2
    -- Compares the fields.
    function __eq(self, other: Vec2): boolean
end

-- Used by spatial audio and 3D.
declare extern type Vec3 with
    x: number
    y: number
    z: number
    function length(self): number
    function length_squared(self): number
    function normalized(self): Vec3
    function dot(self, other: Vec3): number
    function cross(self, other: Vec3): Vec3
    function distance(self, other: Vec3): number
    function lerp(self, other: Vec3, amount: number): Vec3
    function __add(self, other: Vec3): Vec3
    function __sub(self, other: Vec3): Vec3
    function __mul(self, other: number | Vec3): Vec3
    function __div(self, other: number | Vec3): Vec3
    function __unm(self): Vec3
    function __eq(self, other: Vec3): boolean
end

declare extern type Rect with
    x: number
    y: number
    w: number
    h: number
    function left(self): number
    function right(self): number
    function top(self): number
    function bottom(self): number
    function center(self): Vec2
    -- Edges count as inside.
    function contains(self, point: Vec2): boolean
    -- Touching edges count as overlapping.
    function overlaps(self, other: Rect): boolean
    -- The smallest Rect containing both.
    function combine_with(self, other: Rect): Rect
    function __eq(self, other: Rect): boolean
end

-- Components are 0..1.
declare extern type Color with
    r: number
    g: number
    b: number
    a: number
    -- r, g, b, a as whole numbers 0..255 (rounded).
    function to_rgba(self): (number, number, number, number)
    function __eq(self, other: Color): boolean
end

-- A rotation (a unit quaternion). Build one with ggez.Quat.from_euler or from_axis_angle rather
-- than from its fields.
declare extern type Quat with
    x: number
    y: number
    z: number
    w: number
    function length(self): number
    function dot(self, other: Quat): number
    -- Back to unit length; rounding errors add up when rotations are combined many times.
    function normalized(self): Quat
    -- The opposite rotation.
    function inverse(self): Quat
    -- The vector rotated by this rotation.
    function rotate(self, vector: Vec3): Vec3
    -- Interpolates along the shorter way: amount 0 gives self, 1 gives other.
    function slerp(self, other: Quat, amount: number): Quat
    -- `first * second` is second's rotation followed by first's.
    function __mul(self, other: Quat): Quat
    function __eq(self, other: Quat): boolean
end

-- A 4x4 matrix: 16 numbers, column-major (like glam and WGSL), so matrix[13], matrix[14] and
-- matrix[15] are a transform's translation. Right-handed, depth 0..1 (WebGPU's).
declare extern type Mat4 with
    [number]: number
    -- Entry at row, column (both 1-based).
    function get(self, row: number, column: number): number
    -- Sets the entry at row, column (both 1-based), changing this matrix.
    function set(self, row: number, column: number, value: number): ()
    function transpose(self): Mat4
    -- nil if the matrix can't be inverted.
    function inverse(self): Mat4?
    -- point transformed, translation included.
    function transform_point(self, point: Vec3): Vec3
    -- vector transformed without translation.
    function transform_vector(self, vector: Vec3): Vec3
    -- point transformed and divided by w, for projection matrices.
    function project_point(self, point: Vec3): Vec3
    -- `first * second` applies second first, then first.
    function __mul(self, other: Mat4): Mat4
    function __eq(self, other: Mat4): boolean
end

-- A 3D camera for canvas3d:set_camera, which takes the aspect ratio from the canvas.
-- yaw turns around Y (0 looks along +X, pi/2 along +Z); pitch turns up (positive) or down.
declare extern type Camera3d with
    position: Vec3
    yaw: number
    pitch: number
    -- Vertical field of view in radians, between 0 and pi (default 70 degrees).
    fovy: number
    -- Nothing nearer than znear or farther than zfar is drawn (defaults 0.1 and 1000);
    -- 0 < znear < zfar.
    znear: number
    zfar: number
    -- The unit direction the camera looks in.
    function forward(self): Vec3
    -- The unit direction to the camera's right, level with the ground (ignores pitch).
    function right(self): Vec3
    -- Turns this camera (changing its yaw and pitch) to look at target.
    function look_at(self, target: Vec3): ()
    -- World to camera space, as canvas3d:set_camera uses it.
    function view_matrix(self): Mat4
    -- The perspective for a target aspect (width / height) wide.
    function projection_matrix(self, aspect: number): Mat4
end

-- "fill", "line" (1px stroke), or a number for a stroke of that width.
export type DrawMode = "fill" | "line" | number

-- Every field is optional; `nil` / omitted means the ggez default. Unknown keys are errors.
export type DrawParam = {
    -- Position. Either x/y directly, or dest.
    x: number?,
    y: number?,
    dest: Vec2?,
    -- Rotation in radians.
    rotation: number?,
    -- A single number scales uniformly.
    scale: (number | Vec2)?,
    -- Origin for rotation/scale, as a fraction of the drawable's size (0..1).
    offset: Vec2?,
    color: Color?,
    -- Source rectangle in UV space (0..1). See Image:uv_rect.
    src: Rect?,
    z: number?,
    -- A whole transform matrix instead of x, y, dest, rotation, scale, offset and dest_rect;
    -- combining it with them is an error.
    transform: Mat4?,
    -- ggez shorthand for position AND scale: x/y are the position, w/h are scale factors
    -- (not pixels). Can't be combined with x/y, dest or scale.
    dest_rect: Rect?,
}

-- Every field is optional; unknown keys are errors.
export type DrawParam3d = {
    position: Vec3?,
    rotation: Quat?,
    -- A single number scales uniformly.
    scale: (number | Vec3)?,
    -- The point rotation and scale happen around (default: the drawable's center).
    pivot: Vec3?,
    -- Moves the drawable before rotation and scale (default: its center to the origin).
    offset: Vec3?,
    -- Multiplied with the texture and vertex colors; white (the default) leaves them as is.
    color: Color?,
    -- Draw order: canvases and ordered instance arrays draw lower z first.
    z: number?,
    -- The whole model matrix instead of position, rotation, scale, pivot and offset; combining
    -- it with them is an error. Unlike those fields it rotates and scales around the mesh's
    -- origin, not its center.
    transform: Mat4?,
}

-- WGSL sources for ctx.graphics:new_shader: a project path or code per stage (not both). A
-- stage left out uses ggez's default.
export type ShaderSources = {
    vertex: string?,
    fragment: string?,
    vertex_code: string?,
    fragment_code: string?,
}

-- Uniform types in a shader params schema, with the WGSL type each one matches:
-- F32 f32, I32 i32, U32 u32, Vec2 vec2<f32>, Vec3 vec3<f32>, Vec4 vec4<f32>,
-- Mat4 mat4x4<f32>.
export type UniformTypeName = "F32" | "I32" | "U32" | "Vec2" | "Vec3" | "Vec4" | "Mat4"

-- Images and samplers for shader params, bound after the uniforms in order.
export type ShaderParamsOptions = {
    images: { Image }?,
    samplers: { SamplerName }?,
}

-- How canvas3d draws transparency; see Canvas3d:set_alpha_mode.
export type AlphaModeName = "Opaque" | "Discard" | "Blend"

export type BlendModeName = "Alpha" | "Add" | "Subtract" | "Invert" | "Multiply" | "Replace" | "Lighten" | "Darken" | "Premultiplied"

-- "Nearest" keeps pixel art crisp when scaled; "Linear" smooths it.
export type SamplerName = "Nearest" | "Linear"

-- Alignment along one axis: start (left/top), center, or end (right/bottom).
export type TextAlign = "Begin" | "Middle" | "End"

-- Part of a Text with its own font, scale or color (each defaults to the Text's own).
export type TextFragment = {
    text: string,
    -- A name from ctx.graphics:load_font, or "LiberationMono-Regular" (built in).
    font: string?,
    -- Pixel height; above 0.
    scale: number?,
    color: Color?,
}

export type ModifierName = "Shift" | "Control" | "Alt" | "Meta"

export type TouchPhaseName = "Started" | "Moved" | "Ended" | "Cancelled"
export type TouchToolName = "Finger" | "Stylus" | "Eraser" | "Unknown"

-- One finger or stylus, as of its latest event (a snapshot: it doesn't update). Positions are
-- in physical pixels, like the mouse.
export type Touch = {
    -- Stays the same while the touch is down; may be reused by a later touch.
    id: number,
    phase: TouchPhaseName,
    tool: TouchToolName,
    x: number,
    y: number,
    -- Position at the touch's previous event (same as x, y when it started).
    previous_x: number,
    previous_y: number,
    -- 0 to 1; nil when the device doesn't report pressure.
    force: number?,
    -- Stylus only, radians: 0 flat on the screen, pi/2 upright.
    altitude: number?,
    -- Stylus only, radians clockwise from the screen's x axis.
    azimuth: number?,
    -- Stylus only, radians clockwise: how far the pen is turned around its length (barrel
    -- roll). Windows and Wayland pens, Apple Pencil Pro; 0 on the web for pens without it.
    roll: number?,
    -- Seconds since the game started.
    timestamp: number,
}

-- A stylus above the screen (hover_event). Angles as in Touch.
export type Hover = {
    tool: TouchToolName,
    x: number,
    y: number,
    altitude: number?,
    azimuth: number?,
    roll: number?,
}

-- "Button6" to "Button32" are extra buttons on mice that have them.
export type MouseButtonName =
      "Left"
    | "Right"
    | "Middle"
    | "Back"
    | "Forward"
    | "Button6"
    | "Button7"
    | "Button8"
    | "Button9"
    | "Button10"
    | "Button11"
    | "Button12"
    | "Button13"
    | "Button14"
    | "Button15"
    | "Button16"
    | "Button17"
    | "Button18"
    | "Button19"
    | "Button20"
    | "Button21"
    | "Button22"
    | "Button23"
    | "Button24"
    | "Button25"
    | "Button26"
    | "Button27"
    | "Button28"
    | "Button29"
    | "Button30"
    | "Button31"
    | "Button32"

-- Mouse cursor shapes: winit CursorIcon variant names.
export type CursorName =
      "Default"
    | "ContextMenu"
    | "Help"
    | "Pointer"
    | "Progress"
    | "Wait"
    | "Cell"
    | "Crosshair"
    | "Text"
    | "VerticalText"
    | "Alias"
    | "Copy"
    | "Move"
    | "NoDrop"
    | "NotAllowed"
    | "Grab"
    | "Grabbing"
    | "EResize"
    | "NResize"
    | "NeResize"
    | "NwResize"
    | "SResize"
    | "SeResize"
    | "SwResize"
    | "WResize"
    | "EwResize"
    | "NsResize"
    | "NeswResize"
    | "NwseResize"
    | "ColResize"
    | "RowResize"
    | "AllScroll"
    | "ZoomIn"
    | "ZoomOut"
    | "DndAsk"
    | "AllResize"

-- "True" is exclusive fullscreen at the window's size; "Desktop" is borderless fullscreen.
export type FullscreenType = "Windowed" | "True" | "Desktop"

-- Fields for ctx.window:set_mode (and conf.luau's `mode`). Only the fields given change;
-- sizes are physical pixels. Unknown keys are errors.
export type WindowMode = {
    width: number?,
    height: number?,
    maximized: boolean?,
    fullscreen_type: FullscreenType?,
    borderless: boolean?,
    transparent: boolean?,
    min_width: number?,
    min_height: number?,
    -- 0 means no maximum.
    max_width: number?,
    max_height: number?,
    resizable: boolean?,
    visible: boolean?,
    resize_on_scale_factor_change: boolean?,
    -- Overrides width/height with a size in logical (scale-independent) pixels.
    logical_size: Vec2?,
}

export type Resolution = { width: number, height: number }

-- Graphics backends ggez can use. "All" (the default) picks the right one for the platform.
export type BackendName = "All" | "OnlyPrimary" | "Vulkan" | "Metal" | "Dx12" | "Gl" | "BrowserWebGpu"

-- Settings for when the window opens (conf.luau's `window` table).
export type WindowSetup = {
    title: string?,
    -- Path inside the project, e.g. "/icon.png".
    icon: string?,
    vsync: boolean?,
    -- MSAA: 1 or 4.
    samples: number?,
    srgb: boolean?,
}

-- What conf.luau returns. Every field is optional, and unknown keys are errors. Annotate it
-- for completion: `local conf: Conf = { ... } return conf`.
export type Conf = {
    -- Names the save folder (default: the project folder's name). Letters, digits, '-', '_'
    -- and '.'.
    id: string?,
    window: WindowSetup?,
    -- The same table ctx.window:set_mode takes.
    mode: WindowMode?,
    backend: BackendName?,
}

-- Physical key names: winit 0.31 KeyCode (keyboard-types 0.8 `Code`) variant names.
-- A logical key: one character as typed ("a", "A" with Shift, "!"), "Space", or a winit
-- NamedKey name ("Enter", "Escape", "Backspace", "Tab", "ArrowLeft", "F1", ...).
export type LogicalKeyName = string

export type KeyName =
      "Backquote"
    | "Backslash"
    | "BracketLeft"
    | "BracketRight"
    | "Comma"
    | "Digit0"
    | "Digit1"
    | "Digit2"
    | "Digit3"
    | "Digit4"
    | "Digit5"
    | "Digit6"
    | "Digit7"
    | "Digit8"
    | "Digit9"
    | "Equal"
    | "IntlBackslash"
    | "IntlRo"
    | "IntlYen"
    | "KeyA"
    | "KeyB"
    | "KeyC"
    | "KeyD"
    | "KeyE"
    | "KeyF"
    | "KeyG"
    | "KeyH"
    | "KeyI"
    | "KeyJ"
    | "KeyK"
    | "KeyL"
    | "KeyM"
    | "KeyN"
    | "KeyO"
    | "KeyP"
    | "KeyQ"
    | "KeyR"
    | "KeyS"
    | "KeyT"
    | "KeyU"
    | "KeyV"
    | "KeyW"
    | "KeyX"
    | "KeyY"
    | "KeyZ"
    | "Minus"
    | "Period"
    | "Quote"
    | "Semicolon"
    | "Slash"
    | "AltLeft"
    | "AltRight"
    | "Backspace"
    | "CapsLock"
    | "ContextMenu"
    | "ControlLeft"
    | "ControlRight"
    | "Enter"
    | "MetaLeft"
    | "MetaRight"
    | "ShiftLeft"
    | "ShiftRight"
    | "Space"
    | "Tab"
    | "Convert"
    | "KanaMode"
    | "Lang1"
    | "Lang2"
    | "Lang3"
    | "Lang4"
    | "Lang5"
    | "NonConvert"
    | "Delete"
    | "End"
    | "Help"
    | "Home"
    | "Insert"
    | "PageDown"
    | "PageUp"
    | "ArrowDown"
    | "ArrowLeft"
    | "ArrowRight"
    | "ArrowUp"
    | "NumLock"
    | "Numpad0"
    | "Numpad1"
    | "Numpad2"
    | "Numpad3"
    | "Numpad4"
    | "Numpad5"
    | "Numpad6"
    | "Numpad7"
    | "Numpad8"
    | "Numpad9"
    | "NumpadAdd"
    | "NumpadBackspace"
    | "NumpadClear"
    | "NumpadClearEntry"
    | "NumpadComma"
    | "NumpadDecimal"
    | "NumpadDivide"
    | "NumpadEnter"
    | "NumpadEqual"
    | "NumpadHash"
    | "NumpadMemoryAdd"
    | "NumpadMemoryClear"
    | "NumpadMemoryRecall"
    | "NumpadMemoryStore"
    | "NumpadMemorySubtract"
    | "NumpadMultiply"
    | "NumpadParenLeft"
    | "NumpadParenRight"
    | "NumpadStar"
    | "NumpadSubtract"
    | "Escape"
    | "Fn"
    | "FnLock"
    | "PrintScreen"
    | "ScrollLock"
    | "Pause"
    | "BrowserBack"
    | "BrowserFavorites"
    | "BrowserForward"
    | "BrowserHome"
    | "BrowserRefresh"
    | "BrowserSearch"
    | "BrowserStop"
    | "Eject"
    | "LaunchApp1"
    | "LaunchApp2"
    | "LaunchMail"
    | "MediaPlayPause"
    | "MediaSelect"
    | "MediaStop"
    | "MediaTrackNext"
    | "MediaTrackPrevious"
    | "Power"
    | "Sleep"
    | "AudioVolumeDown"
    | "AudioVolumeMute"
    | "AudioVolumeUp"
    | "WakeUp"
    | "Hyper"
    | "Super"
    | "Turbo"
    | "Abort"
    | "Resume"
    | "Suspend"
    | "Again"
    | "Copy"
    | "Cut"
    | "Find"
    | "Open"
    | "Paste"
    | "Props"
    | "Select"
    | "Undo"
    | "Hiragana"
    | "Katakana"
    | "F1"
    | "F2"
    | "F3"
    | "F4"
    | "F5"
    | "F6"
    | "F7"
    | "F8"
    | "F9"
    | "F10"
    | "F11"
    | "F12"
    | "F13"
    | "F14"
    | "F15"
    | "F16"
    | "F17"
    | "F18"
    | "F19"
    | "F20"
    | "F21"
    | "F22"
    | "F23"
    | "F24"
    | "F25"
    | "F26"
    | "F27"
    | "F28"
    | "F29"
    | "F30"
    | "F31"
    | "F32"
    | "F33"
    | "F34"
    | "F35"
    | "BrightnessDown"
    | "BrightnessUp"
    | "DisplayToggleIntExt"
    | "KeyboardLayoutSelect"
    | "LaunchAssistant"
    | "LaunchControlPanel"
    | "LaunchScreenSaver"
    | "MailForward"
    | "MailReply"
    | "MailSend"
    | "MediaFastForward"
    | "MediaPause"
    | "MediaPlay"
    | "MediaRecord"
    | "MediaRewind"
    | "MicrophoneMuteToggle"
    | "PrivacyScreenToggle"
    | "KeyboardBacklightToggle"
    | "SelectTask"
    | "ShowAllWindows"
    | "ZoomToggle"

--------------------------------------------------------------------------------
-- The `ggez` table: functions that don't need ctx (registered in register_globals)
--------------------------------------------------------------------------------

declare ggez: {
    -- `new` errors if a component isn't a number; `from` reads the fields of any table.
    Vec2: {
        new: (x: number, y: number) -> Vec2,
        from: (table: { x: number, y: number }) -> Vec2,
        length: (vector: Vec2) -> number,
        length_squared: (vector: Vec2) -> number,
        normalized: (vector: Vec2) -> Vec2,
        dot: (vector: Vec2, other: Vec2) -> number,
        distance: (vector: Vec2, other: Vec2) -> number,
        lerp: (vector: Vec2, other: Vec2, amount: number) -> Vec2,
    },
    Vec3: {
        new: (x: number, y: number, z: number) -> Vec3,
        from: (table: { x: number, y: number, z: number }) -> Vec3,
        length: (vector: Vec3) -> number,
        length_squared: (vector: Vec3) -> number,
        normalized: (vector: Vec3) -> Vec3,
        dot: (vector: Vec3, other: Vec3) -> number,
        cross: (vector: Vec3, other: Vec3) -> Vec3,
        distance: (vector: Vec3, other: Vec3) -> number,
        lerp: (vector: Vec3, other: Vec3, amount: number) -> Vec3,
    },
    Rect: {
        new: (x: number, y: number, w: number, h: number) -> Rect,
        from: (table: { x: number, y: number, w: number, h: number }) -> Rect,
        left: (rect: Rect) -> number,
        right: (rect: Rect) -> number,
        top: (rect: Rect) -> number,
        bottom: (rect: Rect) -> number,
        center: (rect: Rect) -> Vec2,
        contains: (rect: Rect, point: Vec2) -> boolean,
        overlaps: (rect: Rect, other: Rect) -> boolean,
        combine_with: (rect: Rect, other: Rect) -> Rect,
    },
    Color: {
        -- Components 0..1; alpha defaults to 1.
        new: (r: number, g: number, b: number, a: number?) -> Color,
        -- `a` defaults to 1.
        from: (table: { r: number, g: number, b: number, a: number? }) -> Color,
        -- Components 0..255; alpha defaults to 255.
        from_rgba: (r: number, g: number, b: number, a: number?) -> Color,
        -- "#rrggbb" or "#rrggbbaa" (the leading '#' is optional). Errors on any other format.
        from_hex: (hex: string) -> Color,
        to_rgba: (color: Color) -> (number, number, number, number),
        -- ggez's named colors. They're read-only: copy one to change it
        -- (`local tint = table.clone(ggez.Color.RED)`).
        WHITE: Color,
        BLACK: Color,
        RED: Color,
        GREEN: Color,
        BLUE: Color,
        CYAN: Color,
        MAGENTA: Color,
        YELLOW: Color,
    },
    Quat: {
        -- Fields are normalized when a Quat is used; all zeros is an error.
        new: (x: number, y: number, z: number, w: number) -> Quat,
        from: (table: { x: number, y: number, z: number, w: number }) -> Quat,
        -- No rotation.
        identity: () -> Quat,
        -- angle radians around axis (any length but zero).
        from_axis_angle: (axis: Vec3, angle: number) -> Quat,
        -- yaw around Y, then pitch around the turned X axis, then roll (default 0) around the
        -- turned Z axis (glam's EulerRot::YXZ).
        from_euler: (yaw: number, pitch: number, roll: number?) -> Quat,
        length: (rotation: Quat) -> number,
        dot: (rotation: Quat, other: Quat) -> number,
        normalized: (rotation: Quat) -> Quat,
        inverse: (rotation: Quat) -> Quat,
        rotate: (rotation: Quat, vector: Vec3) -> Vec3,
        slerp: (rotation: Quat, other: Quat, amount: number) -> Quat,
    },
    Mat4: {
        -- 16 numbers, column by column.
        new: (...number) -> Mat4,
        -- A list of 16 numbers, column by column.
        from: (table: { number }) -> Mat4,
        identity: () -> Mat4,
        from_translation: (translation: Vec3) -> Mat4,
        -- A Vec3, or a number for every axis.
        from_scale: (scale: number | Vec3) -> Mat4,
        from_quat: (rotation: Quat) -> Mat4,
        -- Scale, then rotate, then translate: a model matrix.
        from_scale_rotation_translation: (scale: Vec3, rotation: Quat, translation: Vec3) -> Mat4,
        -- View matrices; up is usually ggez.Vec3.new(0, 1, 0).
        look_at: (eye: Vec3, target: Vec3, up: Vec3) -> Mat4,
        look_to: (eye: Vec3, direction: Vec3, up: Vec3) -> Mat4,
        -- fovy in radians, aspect = width / height.
        perspective: (fovy: number, aspect: number, znear: number, zfar: number) -> Mat4,
        orthographic: (left: number, right: number, bottom: number, top: number, znear: number, zfar: number) -> Mat4,
        get: (matrix: Mat4, row: number, column: number) -> number,
        set: (matrix: Mat4, row: number, column: number, value: number) -> (),
        transpose: (matrix: Mat4) -> Mat4,
        inverse: (matrix: Mat4) -> Mat4?,
        transform_point: (matrix: Mat4, point: Vec3) -> Vec3,
        transform_vector: (matrix: Mat4, vector: Vec3) -> Vec3,
        project_point: (matrix: Mat4, point: Vec3) -> Vec3,
    },
    Camera3d: {
        -- At position (default the origin), turned yaw and pitch (default 0) radians, with the
        -- default fovy, znear and zfar.
        new: (position: Vec3?, yaw: number?, pitch: number?) -> Camera3d,
        -- position (a Vec3 or plain table), yaw and pitch are required; the rest default.
        from: (table: {
            position: { x: number, y: number, z: number },
            yaw: number,
            pitch: number,
            fovy: number?,
            znear: number?,
            zfar: number?,
        }) -> Camera3d,
        forward: (camera: Camera3d) -> Vec3,
        right: (camera: Camera3d) -> Vec3,
        look_at: (camera: Camera3d, target: Vec3) -> (),
        view_matrix: (camera: Camera3d) -> Mat4,
        projection_matrix: (camera: Camera3d, aspect: number) -> Mat4,
    },
    -- Table, string, number, boolean or nil -> JSON text (keys sorted). Lists (keys 1..n)
    -- become arrays, with holes as null. Other tables need string keys: JSON has no number
    -- keys, and decoding always gives string keys back. Errors on functions, userdata,
    -- self-containing tables, number keys (also lists mixed with named keys), and NaN or
    -- infinite numbers. `pretty` adds indentation and newlines. Value types (Vec2, Rect, ...)
    -- are written as their fields; read them back with `ggez.Rect.from(...)` and so on.
    json_encode: (value: any, pretty: boolean?) -> string,
    -- JSON text -> Lua value. JSON null becomes nil. Errors on invalid JSON.
    json_decode: (json_text: string) -> any,
}

--------------------------------------------------------------------------------
-- Userdata types
--------------------------------------------------------------------------------

-- A GPU texture. Cheap to keep around; create once (e.g. in load) and reuse.
declare extern type Image with
    function width(self): number
    function height(self): number
    -- UV-space rectangle for a pixel region, for use as DrawParam.src (sprite sheets).
    -- Returns x, y, w, h.
    function uv_rect(self, x: number, y: number, width: number, height: number): (number, number, number, number)
end

-- An image sized as a fraction of the window, recreated automatically when the window is
-- resized. Draw into it with ctx.graphics:new_screen_image_canvas.
declare extern type ScreenImage with
    -- The current underlying image, e.g. to draw what was rendered into it.
    function image(self, ctx: Context): Image
end

-- Geometry stored on the GPU. Create once and reuse.
declare extern type Mesh with
    -- The smallest Rect containing every vertex, in the mesh's own coordinates.
    function bounding_box(self): Rect
end

-- 3D geometry stored on the GPU, with its texture. Create once and reuse.
declare extern type Mesh3d with
    -- The box containing every vertex, in the mesh's own coordinates: its center and half its
    -- size, or nil, nil for a mesh without vertices.
    function bounding_box(self): (Vec3?, Vec3?)
end

-- One image (or mesh) drawn many times in a single draw call, each instance with its own
-- param. Draw it with canvas:draw (the image per instance) or canvas:draw_instanced_mesh.
-- Indexes are 1-based.
declare extern type InstanceArray with
    function push(self, param: DrawParam?): ()
    -- Replaces every instance.
    function set(self, params: { DrawParam }): ()
    -- Errors if index isn't between 1 and count().
    function update(self, index: number, param: DrawParam?): ()
    function clear(self): ()
    function count(self): number
    -- How many instances fit before the GPU buffers grow (they grow by themselves).
    function capacity(self): number
    -- The area the instances cover when each draws mesh, without the draw call's param; nil if
    -- there are no instances.
    function bounding_box(self, mesh: Mesh): Rect?
end

-- One Mesh3d drawn many times in a single draw call. Draw it with canvas3d:draw.
declare extern type InstanceArray3d with
    function push(self, param: DrawParam3d?): ()
    function set(self, params: { DrawParam3d }): ()
    function update(self, index: number, param: DrawParam3d?): ()
    function clear(self): ()
    function count(self): number
    function capacity(self): number
end

-- A compiled WGSL shader. Fragment entry point fs_main, vertex entry point vs_main.
declare extern type Shader with
end

-- Uniforms (laid out by a schema), images and samplers for a shader, bound at group 3:
-- binding 0 is the uniform struct, then each image, then each sampler.
declare extern type ShaderParams with
    -- Sets the named uniforms (the rest keep their values) and uploads them. Values: a number
    -- for F32, a whole number for I32/U32, Vec2, Vec3, a Color for Vec4 (as is), and a Mat4. Errors on
    -- an unknown name or a wrong type. Call canvas:set_shader_params(params) again afterwards:
    -- a canvas keeps the values from when params were set.
    function set_uniforms(self, ctx: Context, values: { [string]: any }): ()
end

-- The meshes of a glTF or OBJ file, drawn together.
declare extern type Model with
    -- Like Mesh3d's, around all of the model's meshes.
    function bounding_box(self): (Vec3?, Vec3?)
end

-- ctx.time
declare extern type Time with
    -- Seconds since the previous frame.
    function delta(self): number
    function fps(self): number
    -- For fixed timesteps: `while ctx.time:check_update_time(60) do ... end`
    function check_update_time(self, target_fps: number): boolean
    -- Seconds per frame, averaged over recent frames (steadier than delta).
    function average_delta(self): number
    -- Seconds since the game started.
    function time_since_start(self): number
    -- Frames since the game started.
    function ticks(self): number
    function remaining_update_time(self): number
end

-- ctx.keyboard: physical keys, named by winit KeyCode (layout-independent).
declare extern type Keyboard with
    -- Physical keys: the same position on every keyboard layout (WASD stays WASD).
    function is_down(self, key_name: KeyName): boolean
    function is_just_pressed(self, key_name: KeyName): boolean
    function is_just_released(self, key_name: KeyName): boolean
    -- Logical keys: what the key types with the current layout, e.g. for "press Z to undo".
    function is_logical_down(self, key: LogicalKeyName): boolean
    function is_logical_just_pressed(self, key: LogicalKeyName): boolean
    function is_logical_just_released(self, key: LogicalKeyName): boolean
    -- Whether the last key press was the OS repeating a held key.
    function is_repeated(self): boolean
    -- "Meta" is Command on macOS and the Windows key elsewhere.
    function is_modifier_down(self, modifier: ModifierName): boolean
end

-- gilrs's names; "Unknown" only comes from events, for buttons and axes gilrs can't map.
-- South/East/North/West are the face buttons by position (A/B/Y/X on an Xbox pad).
export type GamepadButtonName =
    "South" | "East" | "North" | "West" | "C" | "Z"
    | "LeftTrigger" | "LeftTrigger2" | "RightTrigger" | "RightTrigger2"
    | "Select" | "Start" | "Mode" | "LeftThumb" | "RightThumb"
    | "DPadUp" | "DPadDown" | "DPadLeft" | "DPadRight" | "Unknown"
export type GamepadAxisName =
    "LeftStickX" | "LeftStickY" | "LeftZ" | "RightStickX" | "RightStickY" | "RightZ"
    | "DPadX" | "DPadY" | "Unknown"

-- ctx.gamepad. Gamepads are numbers, stable while connected. A number that isn't connected
-- reads as nothing pressed and axes at 0 (gamepads come and go while a game runs).
declare extern type Gamepad with
    -- The numbers of the connected gamepads.
    function list(self): { number }
    -- nil if the gamepad isn't connected.
    function name(self, gamepad: number): string?
    function is_down(self, gamepad: number, button: GamepadButtonName): boolean
    -- -1 to 1 for sticks (right and up are positive), 0 to 1 for triggers.
    function axis(self, gamepad: number, axis: GamepadAxisName): number
end

-- ctx.mouse
declare extern type Mouse with
    -- Returns x, y.
    function position(self): (number, number)
    function is_down(self, button: MouseButtonName): boolean
    function is_just_pressed(self, button: MouseButtonName): boolean
    function is_just_released(self, button: MouseButtonName): boolean
    function set_visible(self, visible: boolean): ()
    -- Keeps the cursor inside the window.
    function set_grabbed(self, grabbed: boolean): ()
    function set_cursor(self, cursor: CursorName): ()
    -- Moves the cursor, in window coordinates.
    function set_position(self, x: number, y: number): ()
    -- Movement since the last frame. Returns dx, dy.
    function delta(self): (number, number)
    -- Raw movement since the last frame. Returns dx, dy.
    function raw_delta(self): (number, number)
    function is_visible(self): boolean
    function is_grabbed(self): boolean
    function cursor(self): CursorName
end

-- ctx.touch: fingers and styluses on the screen.
declare extern type Touches with
    -- The touches that are down, in the order they started.
    function touches(self): { Touch }
    -- The touch with this id, or nil if it isn't down.
    function get(self, id: number): Touch?
    function count(self): number
    -- Touches that started this frame (some may have ended already).
    function just_started(self): { Touch }
    -- Touches that ended or were cancelled this frame.
    function just_ended(self): { Touch }
    -- Whether the first touch also acts as the left mouse button (on by default).
    function emulates_mouse(self): boolean
    function set_emulates_mouse(self, emulates_mouse: boolean): ()
end

-- One reading of the device's motion sensors. Vectors use the device's axes: held in its natural
-- orientation (portrait on phones), x points right, y up, z out of the screen.
export type MotionSample = {
    -- Rotation from a fixed frame (z up, away from gravity) to the device's axes.
    attitude: Quat,
    -- Radians per second around each device axis.
    rotation_rate: Vec3,
    -- m/s^2, pointing down: about (0, 0, -9.81) with the device flat, screen up.
    gravity: Vec3,
    -- m/s^2 the user moves the device with, without gravity.
    user_acceleration: Vec3,
}

-- ctx.motion: gyroscope and accelerometer on phones and tablets.
declare extern type Motion with
    -- false on desktop, and until the device reports motion.
    function available(self): boolean
    function sample(self): MotionSample?
end

-- ctx.window. Sizes and positions are in physical pixels.
declare extern type Window with
    -- Size of the drawable area. Returns width, height.
    function drawable_size(self): (number, number)
    -- The part of the drawable nothing covers (a phone's notch, rounded corners, home indicator,
    -- system bars), in drawable pixels. Keep text and buttons inside it; backgrounds can fill the
    -- whole drawable. The whole drawable on desktop. Can change when the device rotates, so read
    -- it in resize_event or each frame. When drawing into another app (the editor), that app
    -- reports it.
    function safe_area(self): Rect
    -- Size of the whole window, including borders and title bar. Returns width, height.
    function size(self): (number, number)
    function set_drawable_size(self, width: number, height: number): ()
    -- Position of the window's outer frame. Returns x, y.
    function position(self): (number, number)
    function set_position(self, x: number, y: number): ()
    function set_title(self, title: string): ()
    -- Path inside the resource filesystem, e.g. "/icon.png".
    function set_icon(self, path: string): ()
    function set_resizable(self, resizable: boolean): ()
    function set_fullscreen(self, fullscreen: FullscreenType): ()
    -- Changes only the fields given, e.g. set_mode({ borderless = true }).
    function set_mode(self, mode: WindowMode): ()
    -- The current monitor's video modes.
    function supported_resolutions(self): { Resolution }
end

-- The file contents of a sound, loaded once. One SoundData can feed many sources.
declare extern type SoundData with
end

-- A playable sound. Created with ctx.audio:new_source / new_source_from_data.
declare extern type Source with
    -- Restarts the sound if it's already playing.
    function play(self): ()
    -- Queues playback after whatever is currently playing.
    function play_later(self): ()
    -- Plays to the end in the background. The source can't be used afterwards.
    function play_detached(self): ()
    function pause(self): ()
    function resume(self): ()
    function stop(self): ()
    function is_playing(self): boolean
    function is_paused(self): boolean
    function is_stopped(self): boolean
    function is_repeating(self): boolean
    function volume(self): number
    -- 0 or more; 1 is the original volume.
    function set_volume(self, volume: number): ()
    -- Takes effect on the next play().
    function set_repeat(self, repeat_playback: boolean): ()
    -- Playback speed ratio above 0 (1 = original); takes effect on the next play().
    function set_pitch(self, pitch_ratio: number): ()
    function set_fade_in(self, seconds: number): ()
    -- Starts playback this far into the sound.
    function set_start(self, seconds: number): ()
    -- Seconds played since the last play().
    function elapsed(self): number
end

-- A Source with a 3D position, heard through two "ears".
declare extern type SpatialSource with
    function play(self): ()
    function play_later(self): ()
    function play_detached(self): ()
    function pause(self): ()
    function resume(self): ()
    function stop(self): ()
    function is_playing(self): boolean
    function is_paused(self): boolean
    function is_stopped(self): boolean
    function is_repeating(self): boolean
    function volume(self): number
    function set_volume(self, volume: number): ()
    function set_repeat(self, repeat_playback: boolean): ()
    function set_pitch(self, pitch_ratio: number): ()
    function set_fade_in(self, seconds: number): ()
    function set_start(self, seconds: number): ()
    function elapsed(self): number
    function set_position(self, position: Vec3): ()
    function set_ears(self, left_ear: Vec3, right_ear: Vec3): ()
end

-- ctx.fs: whole-file access. Paths start with "/" and can't contain "..".
-- Reads search the project folder first, then the save folder; writes always go to the save
-- folder (one per project). A save written under a project file's path (e.g. "/main.luau")
-- is never read back, so give saves their own names. Failures raise an error naming the path.
declare extern type Fs with
    -- The file's contents. Luau strings can hold any bytes, so this works for binary files too.
    function read(self, path: string): string
    -- Creates or replaces the file, creating missing parent folders.
    function write(self, path: string, contents: string): ()
    -- Adds to the end of the file, creating it and missing parent folders if needed.
    function append(self, path: string, contents: string): ()
    function exists(self, path: string): boolean
    function is_file(self, path: string): boolean
    function is_dir(self, path: string): boolean
    -- Full paths of the folder's entries, sorted, merged from the project and save folders.
    -- Errors if the folder doesn't exist.
    function read_dir(self, path: string): { string }
    -- Also creates missing parent folders.
    function create_dir(self, path: string): ()
    function delete(self, path: string): ()
    -- Deletes the folder and everything in it. Refuses "/" (the whole save folder).
    function delete_dir(self, path: string): ()
end

-- ctx.audio. Paths are inside the resource filesystem, e.g. "/pew.ogg".
declare extern type Audio with
    function new_source(self, path: string): Source
    function new_sound_data(self, path: string): SoundData
    function new_source_from_data(self, sound_data: SoundData): Source
    function new_spatial_source(self, path: string): SpatialSource
    function new_spatial_source_from_data(self, sound_data: SoundData): SpatialSource
    -- Fire-and-forget: plays sound_data once in the background (volume defaults to 1).
    function play(self, sound_data: SoundData, volume: number?): ()
end

-- ctx.graphics: constructors for graphics objects.
declare extern type Graphics with
    -- Images
    -- Paths are inside the ggez resource filesystem, e.g. "/player.png".
    function new_image(self, path: string): Image
    -- A solid image, white if color is nil. Both sides must be at least 1.
    function new_image_from_color(self, width: number, height: number, color: Color?): Image
    -- An encoded image (PNG, JPEG, ...) held in a string, e.g. from ctx.fs:read.
    function new_image_from_bytes(self, bytes: string): Image
    -- A fixed-size render target. samples is 1 (default) or 4 (MSAA).
    function new_canvas_image(self, width: number, height: number, samples: number?): Image
    -- A render target sized as a fraction of the window (both default 1.0). samples is 1 or 4.
    function new_screen_image(self, width_fraction: number?, height_fraction: number?, samples: number?): ScreenImage

    -- Canvases. Each is cleared to clear_color first (or not cleared if nil), and must be
    -- finished with canvas:finish(ctx) within the same hook.
    -- Draws to the window.
    function new_canvas(self, clear_color: Color?): Canvas
    -- Draws into an image from new_canvas_image.
    function new_image_canvas(self, image: Image, clear_color: Color?): Canvas
    function new_screen_image_canvas(self, screen_image: ScreenImage, clear_color: Color?): Canvas
    -- Draws into a 4-sample image and resolves the result into a 1-sample image.
    function new_msaa_canvas(self, msaa_image: Image, resolve_image: Image, clear_color: Color?): Canvas
    function new_screen_msaa_canvas(self, msaa_screen_image: ScreenImage, resolve_screen_image: ScreenImage, clear_color: Color?): Canvas

    -- 3D canvases: the same clear_color rule as the 2D ones. For a HUD, finish the 3D canvas
    -- first, then draw with a 2D canvas that has no clear color.
    function new_canvas3d(self, clear_color: Color?): Canvas3d
    function new_image_canvas3d(self, image: Image, clear_color: Color?): Canvas3d

    -- 3D meshes, centered on the origin. image is the texture (white if nil). Back faces aren't
    -- drawn; invert flips the side the faces point to (a plane facing down, a pyramid seen
    -- from inside).
    -- A box size.x wide, size.y high and size.z deep.
    function new_cube(self, size: Vec3, image: Image?): Mesh3d
    -- A base_size.x by base_size.y base on the XZ plane with its tip height above.
    function new_pyramid(self, base_size: Vec2, height: number, image: Image?, invert: boolean?): Mesh3d
    -- A size.x by size.y rectangle on the XZ plane, facing up (+Y).
    function new_plane(self, size: Vec2, image: Image?, invert: boolean?): Mesh3d
    -- A glTF (.gltf, .glb) or OBJ (.obj) file from the project. image textures an OBJ model
    -- (OBJ materials aren't read); glTF files bring their own textures.
    function load_model(self, path: string, image: Image?): Model

    -- Instance arrays. ordered (default false) draws instances by z, lowest first, instead of in
    -- the order they were added.
    -- Each instance draws image (a white pixel if nil: scale it for solid rectangles).
    function new_instance_array(self, image: Image?, ordered: boolean?): InstanceArray
    -- Each instance draws mesh, textured with image or else the mesh's own texture.
    function new_instance_array3d(self, mesh: Mesh3d, image: Image?, ordered: boolean?): InstanceArray3d

    -- Shaders. Invalid WGSL is an error with the compiler's message.
    function new_shader(self, sources: ShaderSources): Shader
    -- schema lists the uniform struct's fields in the WGSL order, e.g.
    -- { { "tint", "Vec4" }, { "time", "F32" } } for struct { tint: vec4<f32>, time: f32 }.
    -- The schema must match the WGSL struct: a smaller one makes canvas:finish raise an error,
    -- and fields in the wrong order silently swap values. Uniforms start at zero.
    function new_shader_params(self, schema: { { string } }, options: ShaderParamsOptions?): ShaderParams

    -- Meshes. tolerance (default 0.1): max distance from the true curve; smaller is smoother.
    function new_circle(self, mode: DrawMode, x: number, y: number, radius: number, color: Color, tolerance: number?): Mesh
    function new_ellipse(self, mode: DrawMode, x: number, y: number, radius_x: number, radius_y: number, color: Color, tolerance: number?): Mesh
    function new_rectangle(self, mode: DrawMode, bounds: Rect, color: Color): Mesh
    function new_rounded_rectangle(self, mode: DrawMode, bounds: Rect, corner_radius: number, color: Color): Mesh
    -- An open line through at least two points.
    function new_line(self, points: { Vec2 }, width: number, color: Color): Mesh
    function new_polyline(self, mode: DrawMode, points: { Vec2 }, color: Color): Mesh
    -- A closed shape through the points.
    function new_polygon(self, mode: DrawMode, points: { Vec2 }, color: Color): Mesh

    -- Text
    -- A string, or a list of fragments (strings or TextFragment tables).
    function new_text(self, content: string | { string | TextFragment }): Text
    -- Loads a TTF/OTF font from the project and registers it under name, for
    -- text:set_font(name) and fragments. Loading a name again replaces it.
    function load_font(self, name: string, path: string): ()
end

-- The ctx passed to every hook. Only valid during that hook call: storing ctx (or one of
-- its namespaces, e.g. ctx.mouse) and using it later raises an error.
declare extern type Context with
    time: Time
    keyboard: Keyboard
    mouse: Mouse
    touch: Touches
    motion: Motion
    window: Window
    graphics: Graphics
    audio: Audio
    fs: Fs
    gamepad: Gamepad

    -- Ends the game at the start of the next frame.
    function request_quit(self): ()
end

declare extern type Text with
    -- Pixel height; above 0.
    function set_scale(self, scale: number): ()
    -- A name from ctx.graphics:load_font, or "LiberationMono-Regular" (built in).
    function set_font(self, font_name: string): ()
    -- Returns width, height.
    function measure(self, ctx: Context): (number, number)
    function add(self, fragment: string | TextFragment): ()
    function clear(self): ()
    -- All fragments' text joined together.
    function contents(self): string
    -- The box the text is laid out in; math.huge means unbounded (the default).
    function set_bounds(self, width: number, height: number): ()
    -- Whether lines wrap at the bounds' width (default true).
    function set_wrap(self, wrap: boolean): ()
    -- Alignment relative to the draw position: with "Middle" the text is centered on it.
    -- vertical defaults to "Begin".
    function set_layout(self, horizontal: TextAlign, vertical: TextAlign?): ()
end

-- Anything canvas:draw accepts: a built-in drawable, or any table with a
-- `draw(self, canvas, param)` method.
export type Drawable = Image | Mesh | Text | InstanceArray | { draw: (any, Canvas, DrawParam?) -> () }

declare extern type Canvas with
    -- `canvas:draw(image)`, `canvas:draw(mesh, {x = 10, y = 20})`, `canvas:draw(my_table)`
    function draw(self, drawable: Drawable, param: DrawParam?): ()
    -- canvas:draw draws meshes untextured; this textures mesh with image using its UVs.
    function draw_textured_mesh(self, mesh: Mesh, image: Image, param: DrawParam?): ()
    -- Draws mesh once per instance, textured with the array's image; param applies on top of
    -- every instance's.
    function draw_instanced_mesh(self, mesh: Mesh, instances: InstanceArray, param: DrawParam?): ()
    -- Submits the canvas. A canvas can only be finished once. Raises an error if the GPU
    -- rejects a draw, e.g. a shader without fs_main or params that don't match the shader.
    function finish(self, ctx: Context): ()
    -- The shader for the following draws, and its params as they are now (set them again
    -- after params:set_uniforms).
    function set_shader(self, shader: Shader): ()
    function set_shader_params(self, params: ShaderParams): ()
    -- Back to the default shader; also clears the shader params.
    function set_default_shader(self): ()
    function set_text_shader(self, shader: Shader): ()
    function set_text_shader_params(self, params: ShaderParams): ()
    function set_default_text_shader(self): ()
    function set_sampler(self, sampler: SamplerName): ()
    function set_default_sampler(self): ()
    -- Off by default. Merges consecutive draws with the same image, mesh and state into
    -- one draw call when the canvas finishes; the picture is the same.
    function set_batching(self, batching: boolean): ()
    function batching(self): boolean
    function set_blend_mode(self, mode: BlendModeName): ()
    -- "Custom" never comes from scripts; it's only for modes built in Rust.
    function blend_mode(self): BlendModeName | "Custom"
    -- Only pixels inside rect are drawn. Errors for an empty rect or one starting outside
    -- the canvas; the rest is clamped to the canvas.
    function set_scissor_rect(self, rect: Rect): ()
    function scissor_rect(self): Rect
    function set_default_scissor_rect(self): ()
    -- The part of the game world that fills the canvas, e.g. ggez.Rect.new(0, 0, 320, 180)
    -- for a fixed virtual resolution scaled to the window.
    function set_screen_coordinates(self, rect: Rect): ()
    -- nil unless set_screen_coordinates was used.
    function screen_coordinates(self): Rect?
    -- The raw projection matrix; replaces set_screen_coordinates (which then returns nil).
    function set_projection(self, projection: Mat4): ()
    -- Sets the projection to transform * projection: transform applies after the projection,
    -- in clip space (-1 to 1 across the canvas). For a camera in world units, use
    -- canvas:set_projection(canvas:projection() * view) instead.
    function mul_projection(self, transform: Mat4): ()
    function projection(self): Mat4
end

-- Anything canvas3d:draw accepts: a 3D mesh or model, or any table with a
-- `draw(self, canvas3d, param)` method.
export type Drawable3d = Mesh3d | Model | InstanceArray3d | { draw: (any, Canvas3d, DrawParam3d?) -> () }

declare extern type Canvas3d with
    -- `canvas3d:draw(cube, { position = ggez.Vec3.new(0, 1, 0) })`
    function draw(self, drawable: Drawable3d, param: DrawParam3d?): ()
    -- Draws the following meshes as seen from camera. Set it before drawing.
    function set_camera(self, camera: Camera3d): ()
    -- How the following meshes treat transparency:
    --   "Opaque": no transparency.
    --   "Discard", cutoff: pixels with alpha below cutoff (0..1, default 0.5, rounded to
    --     tenths) aren't drawn; the rest are opaque. The default mode; suits cut-outs like
    --     leaves and fences and needs no sorting.
    --   "Blend", blend_mode: blends with what's behind (default "Alpha"). Depth is still
    --     written, so draw blended meshes after opaque ones, farthest first.
    function set_alpha_mode(self, mode: AlphaModeName, setting: (number | BlendModeName)?): ()
    -- The mode and its setting (the cutoff, the blend mode name, or nil for "Opaque").
    function alpha_mode(self): (AlphaModeName, (number | BlendModeName | "Custom")?)
    -- The raw view-projection matrix instead of set_camera (whichever is set last wins).
    function set_projection(self, projection: Mat4): ()
    -- transform * projection, in clip space like Canvas's.
    function mul_projection(self, transform: Mat4): ()
    function projection(self): Mat4
    -- Like Canvas's; a 3D shader reads 3D vertices and the 3D uniforms.
    function set_shader(self, shader: Shader): ()
    function set_shader_params(self, params: ShaderParams): ()
    function set_default_shader(self): ()
    function set_sampler(self, sampler: SamplerName): ()
    function set_default_sampler(self): ()
    -- Off by default. Merges consecutive draws with the same image, mesh and state into
    -- one draw call when the canvas finishes; the picture is the same.
    function set_batching(self, batching: boolean): ()
    function batching(self): boolean
    function set_scissor_rect(self, rect: Rect): ()
    function scissor_rect(self): Rect
    function set_default_scissor_rect(self): ()
    -- Submits the canvas. A canvas can only be finished once.
    function finish(self, ctx: Context): ()
end
