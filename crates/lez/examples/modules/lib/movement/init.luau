-- A folder module: `require("@lib/movement")` loads this init.luau.
-- `@self` is this folder, so the helper file next to it loads with "@self/key_axis".
local key_axis = require("@self/key_axis")

local movement = {}

-- The direction the arrow keys or WASD point in, with length 1 (or 0 when no key is held),
-- so diagonal movement isn't faster.
function movement.input_direction(ctx: Context): Vec2
    local direction = ggez.Vec2.new(
        key_axis(ctx, { "ArrowLeft", "KeyA" }, { "ArrowRight", "KeyD" }),
        key_axis(ctx, { "ArrowUp", "KeyW" }, { "ArrowDown", "KeyS" })
    )
    return direction:normalized()
end

return movement
