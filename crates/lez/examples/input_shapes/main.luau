-- input_shapes: exercises the keyboard, mouse, mesh and text bindings.
--
--   Arrow keys    move the circle (or any gamepad's left stick)
--   Left mouse    hold to turn the rectangle red
--   Space         print a message once per press (is_just_pressed)
--   Escape        quit
--
-- Run with: cargo run -p lez -- crates/lez/examples/input_shapes

local CIRCLE_SPEED = 200 -- pixels per second

local circle_position = ggez.Vec2.new(200, 200)
local circle_mesh: Mesh
local rectangle_mesh: Mesh
local highlighted_rectangle_mesh: Mesh

function setup(ctx: Context)
    ctx.window:set_title("lez input_shapes")
    circle_mesh = ctx.graphics:new_circle("fill", 0, 0, 30, ggez.Color.new(0.3, 0.8, 1))
    local rectangle_bounds = ggez.Rect.new(0, 0, 120, 80)
    rectangle_mesh = ctx.graphics:new_rectangle("line", rectangle_bounds, ggez.Color.WHITE)
    highlighted_rectangle_mesh = ctx.graphics:new_rectangle(4, rectangle_bounds, ggez.Color.new(1, 0.2, 0.2))
end

function update(ctx: Context)
    local distance = CIRCLE_SPEED * ctx.time:delta()
    if ctx.keyboard:is_down("ArrowLeft") then circle_position.x -= distance end
    if ctx.keyboard:is_down("ArrowRight") then circle_position.x += distance end
    if ctx.keyboard:is_down("ArrowUp") then circle_position.y -= distance end
    if ctx.keyboard:is_down("ArrowDown") then circle_position.y += distance end
    -- Every connected gamepad's left stick moves the circle too (stick up is positive, screen
    -- y grows downwards).
    for _, gamepad in ctx.gamepad:list() do
        circle_position.x += ctx.gamepad:axis(gamepad, "LeftStickX") * distance
        circle_position.y -= ctx.gamepad:axis(gamepad, "LeftStickY") * distance
    end

    if ctx.keyboard:is_just_pressed("Space") then
        print("Space pressed")
    end
    if ctx.keyboard:is_down("Escape") then
        ctx:request_quit()
    end
end

function draw(ctx: Context)
    local mouse_x, mouse_y = ctx.mouse:position()
    local window_width, window_height = ctx.window:drawable_size()

    local canvas = ctx.graphics:new_canvas(ggez.Color.from_hex("#202030"))
    canvas:draw(circle_mesh, { dest = circle_position })

    local active_rectangle = if ctx.mouse:is_down("Left") then highlighted_rectangle_mesh else rectangle_mesh
    canvas:draw(active_rectangle, { x = window_width - 160, y = 40 })

    local status_text = ctx.graphics:new_text(
        string.format("fps %.0f   mouse %.0f, %.0f   window %.0fx%.0f", ctx.time:fps(), mouse_x, mouse_y, window_width, window_height)
    )
    status_text:set_scale(24)
    local _, text_height = status_text:measure(ctx)
    canvas:draw(status_text, { x = 16, y = window_height - text_height - 16 })

    canvas:finish(ctx)
end
