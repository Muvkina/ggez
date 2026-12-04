-- events: shows every hook as it fires.
--
--   Type          text appears in the typing line (text_input_event)
--   Backspace     deletes the last character (key_down_event)
--   Mouse         buttons, motion, wheel, entering and leaving the window
--   Touch         fingers and styluses (touch screens, pen tablets): logged, and a circle
--                 follows each touch; a stylus above the screen logs hover_event
--   Resize/focus  resize the window or switch to another app
--   Escape        requests quitting with ctx:request_quit (lez doesn't quit on Escape by itself)
--   Quitting      closing the window or Escape both go through quit_event, which cancels the
--                 first attempt; the second one quits
--
-- Mouse motion events are frequent, so they're shown on screen but not printed.
-- Run with: cargo run -p lez -- crates/lez/examples/events

local MAX_LOG_LINES = 14

local log_lines: { string } = {}
local typed_text = ""
local last_mouse_motion = "none yet"
local quit_attempts = 0
-- A circle of radius 1, scaled to draw each touch (made once in setup, not every frame).
local touch_circle: Mesh

local function log(message: string)
    print(message)
    table.insert(log_lines, message)
    if #log_lines > MAX_LOG_LINES then
        table.remove(log_lines, 1)
    end
end

function setup(ctx: Context)
    ctx.window:set_title("lez events")
    touch_circle = ctx.graphics:new_circle("fill", 0, 0, 1, ggez.Color.YELLOW, 0.01)
    log("setup")
end

function key_down_event(ctx: Context, key_name: KeyName?, repeated: boolean, logical_key: LogicalKeyName?)
    log(string.format(
        "key_down_event %s (types %s)%s",
        tostring(key_name),
        tostring(logical_key),
        if repeated then " (repeat)" else ""
    ))
    if key_name == "Backspace" then
        typed_text = string.sub(typed_text, 1, -2)
    elseif key_name == "Escape" then
        ctx:request_quit()
    end
end

function key_up_event(ctx: Context, key_name: KeyName?, logical_key: LogicalKeyName?)
    log(string.format("key_up_event %s (types %s)", tostring(key_name), tostring(logical_key)))
end

function text_input_event(ctx: Context, text: string)
    typed_text ..= text
    log(string.format("text_input_event %q", text))
end

function mouse_button_down_event(ctx: Context, button: MouseButtonName?, x: number, y: number)
    log(string.format("mouse_button_down_event %s at %.0f, %.0f", tostring(button), x, y))
end

function mouse_button_up_event(ctx: Context, button: MouseButtonName?, x: number, y: number)
    log(string.format("mouse_button_up_event %s at %.0f, %.0f", tostring(button), x, y))
end

function mouse_motion_event(ctx: Context, x: number, y: number, delta_x: number, delta_y: number)
    last_mouse_motion = string.format("%.0f, %.0f (moved %.1f, %.1f)", x, y, delta_x, delta_y)
end

function touch_event(ctx: Context, touch: Touch)
    -- Moves are frequent: show them on screen (the circles in draw) but don't log them.
    if touch.phase ~= "Moved" then
        log(string.format(
            "touch_event %s %s #%d at %.0f, %.0f (force %s)",
            touch.phase,
            touch.tool,
            touch.id,
            touch.x,
            touch.y,
            tostring(touch.force)
        ))
    end
end

function hover_event(ctx: Context, x: number, y: number, altitude: number?, azimuth: number?)
    last_mouse_motion = string.format("stylus hovering at %.0f, %.0f", x, y)
end

function mouse_wheel_event(ctx: Context, x: number, y: number)
    log(string.format("mouse_wheel_event %.2f, %.2f", x, y))
end

function mouse_enter_or_leave(ctx: Context, entered: boolean)
    log("mouse_enter_or_leave " .. (if entered then "entered" else "left"))
end

function resize_event(ctx: Context, width: number, height: number)
    log(string.format("resize_event %.0f x %.0f", width, height))
end

function focus_event(ctx: Context, gained: boolean)
    log("focus_event " .. (if gained then "gained" else "lost"))
end

function quit_event(ctx: Context): boolean?
    quit_attempts += 1
    if quit_attempts == 1 then
        log("quit_event: cancelled once, close again to quit")
        return true
    end
    log("quit_event: quitting")
    return nil
end

function draw(ctx: Context)
    local canvas = ctx.graphics:new_canvas(ggez.Color.from_hex("#202030"))

    local lines = {
        "Type here: " .. typed_text .. "_",
        "Mouse: " .. last_mouse_motion,
        "",
    }
    for _, log_line in log_lines do
        table.insert(lines, log_line)
    end

    local text = ctx.graphics:new_text(table.concat(lines, "\n"))
    text:set_scale(20)
    canvas:draw(text, { x = 16, y = 16 })

    for _, touch in ctx.touch:touches() do
        local radius = 20 + 40 * (touch.force or 0.5)
        canvas:draw(touch_circle, { x = touch.x, y = touch.y, scale = ggez.Vec2.new(radius, radius) })
    end
    canvas:finish(ctx)
end
