-- A folder module: `require("@lib/vector")` loads this init.luau.
-- `@self` is this folder, so the helpers file next to it loads with "@self/math_helpers".
local math_helpers = require("@self/math_helpers")

local vector = {}

function vector.add(first: Vec2, second: Vec2): Vec2
    return { x = first.x + second.x, y = first.y + second.y }
end

function vector.scale(vector_value: Vec2, factor: number): Vec2
    return { x = vector_value.x * factor, y = vector_value.y * factor }
end

-- Scales to length 1; the zero vector stays zero.
function vector.normalize(vector_value: Vec2): Vec2
    local length = math_helpers.length(vector_value.x, vector_value.y)
    if length == 0 then
        return { x = 0, y = 0 }
    end
    return vector.scale(vector_value, 1 / length)
end

return vector
