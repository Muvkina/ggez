local math_helpers = {}

function math_helpers.length(x: number, y: number): number
    return math.sqrt(x * x + y * y)
end

return math_helpers
