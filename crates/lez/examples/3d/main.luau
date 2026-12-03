-- 3d: a small 3D scene with a fly camera, built-in meshes, a loaded model, tinting, alpha
-- modes, a transform hierarchy built from matrices, and a 2D overlay.
--
--   W / S, A / D   move forward / back, left / right
--   Space / Shift  move up / down
--   arrows         look around
--   R              look back at the center
--   Escape         quit
--
-- Run with: cargo run -p lez -- crates/lez/examples/3d
-- (lez builds with the 3d, gltf and obj features by default.)

local MOVE_SPEED = 4 -- units per second
local TURN_SPEED = 1.5 -- radians per second
local MAX_PITCH = math.rad(89) -- looking straight up or down would flip the view

local camera = ggez.Camera3d.new(ggez.Vec3.new(-8, 3, 0))
local ground: Mesh3d
local crate: Mesh3d
local plain_cube: Mesh3d
local pyramid: Mesh3d
local bunny_card: Mesh3d
local octahedron: Model
local help_text: Text
local elapsed = 0

function setup(ctx: Context)
    ctx.window:set_title("lez 3d")
    camera:look_at(ggez.Vec3.new(0, 0, 0))

    local tile = ctx.graphics:new_image("/tile.png")
    ground = ctx.graphics:new_plane(ggez.Vec2.new(20, 20), tile)
    crate = ctx.graphics:new_cube(ggez.Vec3.new(1.5, 1.5, 1.5), tile)
    -- Untextured meshes are white, so their draw color shows as is.
    plain_cube = ctx.graphics:new_cube(ggez.Vec3.new(1, 1, 1))
    pyramid = ctx.graphics:new_pyramid(ggez.Vec2.new(1.5, 1.5), 2)
    -- A cut-out: the transparent pixels around the bunny are discarded.
    bunny_card = ctx.graphics:new_plane(ggez.Vec2.new(1.5, 1.5), ctx.graphics:new_image("/wabbit_alpha.png"))
    octahedron = ctx.graphics:load_model("/octahedron.obj")

    help_text = ctx.graphics:new_text("WASD move, Space/Shift up/down, arrows look, R recenter")
    help_text:set_scale(20)
end

function update(ctx: Context)
    local delta = ctx.time:delta()
    elapsed += delta
    if ctx.keyboard:is_just_pressed("Escape") then ctx:request_quit() end
    if ctx.keyboard:is_just_pressed("KeyR") then camera:look_at(ggez.Vec3.new(0, 0, 0)) end

    if ctx.keyboard:is_down("ArrowLeft") then camera.yaw -= TURN_SPEED * delta end
    if ctx.keyboard:is_down("ArrowRight") then camera.yaw += TURN_SPEED * delta end
    if ctx.keyboard:is_down("ArrowUp") then camera.pitch += TURN_SPEED * delta end
    if ctx.keyboard:is_down("ArrowDown") then camera.pitch -= TURN_SPEED * delta end
    camera.pitch = math.clamp(camera.pitch, -MAX_PITCH, MAX_PITCH)

    local step = MOVE_SPEED * delta
    local movement = ggez.Vec3.new(0, 0, 0)
    if ctx.keyboard:is_down("KeyW") then movement += camera:forward() end
    if ctx.keyboard:is_down("KeyS") then movement -= camera:forward() end
    if ctx.keyboard:is_down("KeyD") then movement += camera:right() end
    if ctx.keyboard:is_down("KeyA") then movement -= camera:right() end
    if ctx.keyboard:is_down("Space") then movement += ggez.Vec3.new(0, 1, 0) end
    if ctx.keyboard:is_down("ShiftLeft") then movement -= ggez.Vec3.new(0, 1, 0) end
    camera.position += movement:normalized() * step
end

function draw(ctx: Context)
    local scene = ctx.graphics:new_canvas3d(ggez.Color.from_hex("#1d2b3a"))
    scene:set_camera(camera)

    -- Opaque things first.
    scene:set_alpha_mode("Opaque")
    scene:draw(ground)
    -- The crate's matrix is the parent of a small moon: the moon's own matrix (an orbit around
    -- the crate) is applied first, then the crate's, so the moon follows the crate's spin.
    local crate_matrix = ggez.Mat4.from_scale_rotation_translation(
        ggez.Vec3.new(1, 1, 1),
        ggez.Quat.from_euler(elapsed, elapsed * 0.5),
        ggez.Vec3.new(0, 1, 0)
    )
    scene:draw(crate, { transform = crate_matrix })
    local moon_matrix = ggez.Mat4.from_quat(ggez.Quat.from_euler(elapsed * 2, 0))
        * ggez.Mat4.from_translation(ggez.Vec3.new(1.6, 0, 0))
        * ggez.Mat4.from_scale(0.3)
    scene:draw(plain_cube, { transform = crate_matrix * moon_matrix, color = ggez.Color.GREEN })
    scene:draw(plain_cube, { position = ggez.Vec3.new(3, 0.5, -2), color = ggez.Color.CYAN })
    scene:draw(pyramid, { position = ggez.Vec3.new(-2, 1, 3), color = ggez.Color.YELLOW })
    scene:draw(octahedron, {
        position = ggez.Vec3.new(3, 1.5, 3),
        rotation = ggez.Quat.from_axis_angle(ggez.Vec3.new(0, 1, 0), elapsed),
        scale = 0.75,
        color = ggez.Color.MAGENTA,
    })

    -- The card stands up (the plane faces +Y; turning it around Z makes it face -X, towards
    -- the camera's start) and its transparent pixels are left out.
    scene:set_alpha_mode("Discard", 0.5)
    scene:draw(bunny_card, {
        position = ggez.Vec3.new(-2, 0.75, -3),
        rotation = ggez.Quat.from_axis_angle(ggez.Vec3.new(0, 0, 1), math.pi / 2),
    })

    -- Blended things last, so what's behind them is already drawn.
    scene:set_alpha_mode("Blend", "Alpha")
    scene:draw(plain_cube, {
        position = ggez.Vec3.new(0, 1, -4),
        scale = 1.5,
        color = ggez.Color.new(1, 0.3, 0.3, 0.4),
    })
    scene:finish(ctx)

    -- A 2D overlay over the scene: no clear color, so the scene stays.
    local overlay = ctx.graphics:new_canvas()
    local safe_area = ctx.window:safe_area()
    overlay:draw(help_text, { x = safe_area.x + 10, y = safe_area.y + 10 })
    overlay:finish(ctx)
end
