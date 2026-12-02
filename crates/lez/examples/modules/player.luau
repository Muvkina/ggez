-- The player: position, movement and drawing. `@lib` is an alias from .luaurc.
local vector = require("@lib/vector")

local SPEED = 260 -- pixels per second
local RADIUS = 24

local player = {}

export type Player = {
    position: Vec2,
    mesh: Mesh,
}

function player.new(ctx: Context, position: Vec2): Player
    return {
        position = position,
        mesh = ctx.graphics:new_circle("fill", 0, 0, RADIUS, ggez.color_from_hex("#f2c14e")),
    }
end

-- Arrow keys or WASD; diagonal movement is normalized so it isn't faster.
function player.update(player_state: Player, ctx: Context)
    local direction: Vec2 = { x = 0, y = 0 }
    if ctx.keyboard:is_down("ArrowLeft") or ctx.keyboard:is_down("KeyA") then direction.x -= 1 end
    if ctx.keyboard:is_down("ArrowRight") or ctx.keyboard:is_down("KeyD") then direction.x += 1 end
    if ctx.keyboard:is_down("ArrowUp") or ctx.keyboard:is_down("KeyW") then direction.y -= 1 end
    if ctx.keyboard:is_down("ArrowDown") or ctx.keyboard:is_down("KeyS") then direction.y += 1 end

    local step = vector.scale(vector.normalize(direction), SPEED * ctx.time:delta())
    player_state.position = vector.add(player_state.position, step)
end

function player.draw(player_state: Player, canvas: Canvas)
    canvas:draw(player_state.mesh, { dest = player_state.position })
end

return player
