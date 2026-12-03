-- -1 if a key in `negative_keys` is held, 1 for `positive_keys`, 0 for both or neither.
local function key_axis(ctx: Context, negative_keys: { KeyName }, positive_keys: { KeyName }): number
    local axis = 0
    for _, key in negative_keys do
        if ctx.keyboard:is_down(key) then
            axis -= 1
            break
        end
    end
    for _, key in positive_keys do
        if ctx.keyboard:is_down(key) then
            axis += 1
            break
        end
    end
    return axis
end

return key_axis
