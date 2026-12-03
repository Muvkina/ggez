-- The player: position, movement and drawing. `@lib` is an alias from .luaurc.
local movement = require("@lib/movement")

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
        mesh = ctx.graphics:new_circle("fill", 0, 0, RADIUS, ggez.Color.from_hex("#f2c14e")),
    }
end

function player.update(player_state: Player, ctx: Context)
    local direction = movement.input_direction(ctx)
    player_state.position += direction * (SPEED * ctx.time:delta())
end

function player.draw(player_state: Player, canvas: Canvas)
    canvas:draw(player_state.mesh, { dest = player_state.position })
end

return player
