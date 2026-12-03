-- text_and_pixels: fonts and text layout, pixel art, blend modes, scissoring and a fixed
-- virtual resolution.
--
-- The world is drawn at 320x180 and scaled to the window; the text overlay is drawn on a
-- second canvas in window pixels, so it stays sharp, and placed inside ctx.window:safe_area()
-- so a phone's notch or home indicator doesn't cover it.
--
--   N         toggle the sampler (Nearest: crisp pixels, Linear: smooth)
--   B         cycle blend modes for the colored squares
--   S         toggle a scissor rect that clips the world
--   Shift+arrows / arrows   move the sprite (Shift is faster)
--   Escape    quit
--
-- Run with: cargo run -p lez -- crates/lez/examples/text_and_pixels
-- Tangerine_Regular.ttf is under the SIL Open Font License (see the .txt next to it).

local VIRTUAL_SCREEN = ggez.Rect.new(0, 0, 320, 180)
local BLEND_MODES: { BlendModeName } = { "Alpha", "Add", "Multiply", "Lighten", "Darken" }
local SPRITE_SPEED = 60 -- virtual pixels per second

local sprite: Image
local square: Image
local outline: Mesh
local title_text: Text
local use_nearest = true
local blend_mode_index = 1
local use_scissor = false
local sprite_position = ggez.Vec2.new(144, 74)

function setup(ctx: Context)
    ctx.window:set_title("lez text_and_pixels")
    ctx.graphics:load_font("Tangerine", "/Tangerine_Regular.ttf")

    -- Loaded from bytes to show new_image_from_bytes; new_image("/player.png") does the same.
    sprite = ctx.graphics:new_image_from_bytes(ctx.fs:read("/player.png"))
    square = ctx.graphics:new_image_from_color(24, 24, ggez.Color.WHITE)
    outline = ctx.graphics:new_rectangle("line", ggez.Rect.new(0, 0, 40, 40), ggez.Color.YELLOW)

    -- Fragments: each part can have its own font, scale and color.
    title_text = ctx.graphics:new_text({
        { text = "Text ", font = "Tangerine", scale = 64, color = ggez.Color.YELLOW },
        { text = "and ", scale = 28 },
        { text = "Pixels", font = "Tangerine", scale = 64, color = ggez.Color.CYAN },
    })
end

function update(ctx: Context)
    if ctx.keyboard:is_just_pressed("KeyN") then use_nearest = not use_nearest end
    if ctx.keyboard:is_just_pressed("KeyS") then use_scissor = not use_scissor end
    if ctx.keyboard:is_just_pressed("KeyB") then
        blend_mode_index = blend_mode_index % #BLEND_MODES + 1
    end
    if ctx.keyboard:is_just_pressed("Escape") then ctx:request_quit() end

    local speed = SPRITE_SPEED * (if ctx.keyboard:is_modifier_down("Shift") then 3 else 1)
    local step = speed * ctx.time:delta()
    if ctx.keyboard:is_down("ArrowLeft") then sprite_position.x -= step end
    if ctx.keyboard:is_down("ArrowRight") then sprite_position.x += step end
    if ctx.keyboard:is_down("ArrowUp") then sprite_position.y -= step end
    if ctx.keyboard:is_down("ArrowDown") then sprite_position.y += step end
end

local function draw_world(ctx: Context)
    local world = ctx.graphics:new_canvas(ggez.Color.from_hex("#1b1b2f"))
    world:set_screen_coordinates(VIRTUAL_SCREEN)
    world:set_sampler(if use_nearest then "Nearest" else "Linear")
    if use_scissor then
        -- Scissor rects are in the canvas's real pixels, not virtual ones.
        local window_width, window_height = ctx.window:drawable_size()
        world:set_scissor_rect(ggez.Rect.new(window_width * 0.25, window_height * 0.25, window_width * 0.5, window_height * 0.5))
    end

    -- Overlapping squares show the blend mode.
    world:set_blend_mode(BLEND_MODES[blend_mode_index])
    world:draw(square, { x = 40, y = 40, color = ggez.Color.RED })
    world:draw(square, { x = 52, y = 52, color = ggez.Color.GREEN })
    world:draw(square, { x = 64, y = 40, color = ggez.Color.BLUE })
    world:set_blend_mode("Alpha")

    -- dest_rect: position plus scale factors (w/h are scale, not pixels).
    world:draw(sprite, { dest_rect = ggez.Rect.new(sprite_position.x, sprite_position.y, 1, 1) })
    world:draw(sprite, { x = 220, y = 60, scale = 2 })

    -- An outline around the sprite, sized from the mesh's bounding box.
    local outline_bounds = outline:bounding_box()
    world:draw(outline, {
        x = sprite_position.x - (outline_bounds.w - 32) / 2,
        y = sprite_position.y - (outline_bounds.h - 32) / 2,
    })

    world:finish(ctx)
end

local function draw_overlay(ctx: Context)
    -- UI stays inside the safe area, clear of a phone's notch and home indicator (on desktop it's
    -- the whole window). The world canvas behind still fills everything.
    local safe_area = ctx.window:safe_area()
    -- nil clear color: draws on top of the world canvas.
    local overlay = ctx.graphics:new_canvas(nil)

    -- Centered on its position with "Middle".
    title_text:set_layout("Middle", "Begin")
    overlay:draw(title_text, { x = safe_area:center().x, y = safe_area:top() + 12 })

    local mouse_dx, mouse_dy = ctx.mouse:delta()
    local status_text = ctx.graphics:new_text(string.format(
        "sampler %s   blend %s   scissor %s\ntime %.1f s   frames %d   avg frame %.1f ms   mouse delta %.0f, %.0f",
        if use_nearest then "Nearest" else "Linear",
        BLEND_MODES[blend_mode_index],
        if use_scissor then "on" else "off",
        ctx.time:time_since_start(),
        ctx.time:ticks(),
        ctx.time:average_delta() * 1000,
        mouse_dx,
        mouse_dy
    ))
    status_text:set_scale(18)
    local _, status_height = status_text:measure(ctx)
    overlay:draw(status_text, { x = safe_area:left() + 16, y = safe_area:bottom() - status_height - 16 })

    -- Wrapped text in a fixed-width box, aligned to its right edge.
    local help_text = ctx.graphics:new_text("N: sampler   B: blend mode   S: scissor   arrows: move (Shift: faster)   Esc: quit")
    help_text:set_scale(16)
    help_text:set_bounds(260, math.huge)
    help_text:set_wrap(true)
    help_text:set_layout("End")
    overlay:draw(help_text, { x = safe_area:right() - 16, y = safe_area:top() + 90 })

    overlay:finish(ctx)
end

function draw(ctx: Context)
    draw_world(ctx)
    draw_overlay(ctx)
end
