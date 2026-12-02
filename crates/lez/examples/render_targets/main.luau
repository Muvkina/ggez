-- render_targets: exercises image canvases, screen images, MSAA and the extra mesh shapes.
--
-- Top left:  a small scene drawn into a 256x256 canvas image, then drawn scaled and rotated.
-- Top right: the same star drawn without MSAA (jagged edges) ...
-- Bottom:    ... and through a 4-sample MSAA screen canvas (smooth edges).
--
-- Run with: cargo run -p lez -- crates/lez/examples/render_targets

local SCENE_SIZE = 256

local scene_image: Image
local msaa_screen_image: ScreenImage
local resolve_screen_image: ScreenImage
local scene_shapes: { Mesh } = {}
local star_mesh: Mesh
local elapsed_seconds = 0

-- Points of a five-pointed star centred on (0, 0).
local function star_points(outer_radius: number, inner_radius: number): { Vec2 }
    local points: { Vec2 } = {}
    for point_index = 0, 9 do
        local radius = if point_index % 2 == 0 then outer_radius else inner_radius
        local angle = point_index * math.pi / 5 - math.pi / 2
        table.insert(points, { x = radius * math.cos(angle), y = radius * math.sin(angle) })
    end
    return points
end

function setup(ctx: Context)
    ctx.window:set_title("lez render_targets")

    scene_image = ctx.graphics:new_canvas_image(SCENE_SIZE, SCENE_SIZE)
    msaa_screen_image = ctx.graphics:new_screen_image(1, 1, 4)
    resolve_screen_image = ctx.graphics:new_screen_image(1, 1, 1)

    local white = { r = 1, g = 1, b = 1 }
    scene_shapes = {
        ctx.graphics:new_ellipse("fill", 128, 128, 100, 60, { r = 0.2, g = 0.5, b = 0.9 }),
        ctx.graphics:new_rounded_rectangle(3, { x = 20, y = 20, w = 216, h = 216 }, 24, white),
        ctx.graphics:new_line({ { x = 30, y = 230 }, { x = 128, y = 40 }, { x = 226, y = 230 } }, 4, white),
        ctx.graphics:new_polyline("line", { { x = 40, y = 128 }, { x = 128, y = 200 }, { x = 216, y = 128 } }, { r = 1, g = 0.8, b = 0.2 }),
    }
    star_mesh = ctx.graphics:new_polygon("fill", star_points(90, 36), { r = 1, g = 0.9, b = 0.3 })
end

function update(ctx: Context)
    elapsed_seconds += ctx.time:delta()
    if ctx.keyboard:is_down("Escape") then
        ctx:request_quit()
    end
end

function draw(ctx: Context)
    local window_width, window_height = ctx.window:drawable_size()

    -- 1. Draw the scene into the 256x256 image.
    local scene_canvas = ctx.graphics:new_image_canvas(scene_image, { r = 0.1, g = 0.1, b = 0.15 })
    for _, shape in scene_shapes do
        scene_canvas:draw(shape)
    end
    scene_canvas:finish(ctx)

    -- 2. Draw a rotating star into the MSAA screen image (resolved into resolve_screen_image).
    local msaa_canvas = ctx.graphics:new_screen_msaa_canvas(msaa_screen_image, resolve_screen_image, { r = 0, g = 0, b = 0, a = 0 })
    msaa_canvas:draw(star_mesh, { x = window_width * 0.5, y = window_height * 0.75, rotation = elapsed_seconds })
    msaa_canvas:finish(ctx)

    -- 3. Compose everything on the window.
    local window_canvas = ctx.graphics:new_canvas(ggez.color_from_hex("#202030"))
    window_canvas:draw(scene_image, {
        x = 180,
        y = 180,
        offset = { x = 0.5, y = 0.5 },
        rotation = math.sin(elapsed_seconds) * 0.3,
        scale = 1.2,
    })
    window_canvas:draw(star_mesh, { x = window_width - 150, y = 150, rotation = elapsed_seconds })
    window_canvas:draw(resolve_screen_image:image(ctx))
    window_canvas:finish(ctx)
end
