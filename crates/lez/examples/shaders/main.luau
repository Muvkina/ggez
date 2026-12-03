-- shaders: custom WGSL fragment shaders with uniforms set from Lua.
--
-- Left: wave.wgsl bends and tints the dragon; its uniforms change every frame.
-- Right: pattern.wgsl blends in a second image passed through the shader params.
--
--   Up / Down   wave strength
--   T           cycle the tint
--   E           try to compile broken WGSL (the error shows on screen instead of crashing)
--   Escape      quit
--
-- Run with: cargo run -p lez -- crates/lez/examples/shaders

local TINTS = { ggez.Color.WHITE, ggez.Color.CYAN, ggez.Color.YELLOW, ggez.Color.MAGENTA }

local dragon: Image
local wave_shader: Shader
local wave_params: ShaderParams
local pattern_shader: Shader
local pattern_params: ShaderParams
local info_text: Text
local tint_index = 1
local strength = 0.02
local elapsed = 0
local compile_message = "Press E to compile broken WGSL"

function setup(ctx: Context)
    ctx.window:set_title("lez shaders")
    dragon = ctx.graphics:new_image("/dragon1.png")

    wave_shader = ctx.graphics:new_shader({ fragment = "/wave.wgsl" })
    -- Same fields, same order as `struct Effect` in wave.wgsl.
    wave_params = ctx.graphics:new_shader_params({
        { "tint", "Vec4" },
        { "time", "F32" },
        { "strength", "F32" },
    })

    pattern_shader = ctx.graphics:new_shader({ fragment = "/pattern.wgsl" })
    pattern_params = ctx.graphics:new_shader_params({ { "amount", "F32" } }, {
        images = { ctx.graphics:new_image("/tile.png") },
        samplers = { "Linear" },
    })
    pattern_params:set_uniforms(ctx, { amount = 0.5 })

    info_text = ctx.graphics:new_text("")
    info_text:set_scale(20)
end

function update(ctx: Context)
    local delta = ctx.time:delta()
    elapsed += delta
    if ctx.keyboard:is_just_pressed("Escape") then ctx:request_quit() end
    if ctx.keyboard:is_down("ArrowUp") then strength = math.min(strength + 0.05 * delta, 0.1) end
    if ctx.keyboard:is_down("ArrowDown") then strength = math.max(strength - 0.05 * delta, 0) end
    if ctx.keyboard:is_just_pressed("KeyT") then tint_index = tint_index % #TINTS + 1 end
    if ctx.keyboard:is_just_pressed("KeyE") then
        -- In an editor this is how a typo in a shader shows up: as a Lua error to report.
        local compiled, error_message = pcall(function()
            return ctx.graphics:new_shader({ fragment_code = "@fragment fn fs_main( -> vec4<f32> {" })
        end)
        compile_message = if compiled then "Compiled (unexpected)" else tostring(error_message)
    end

    -- New values every frame; the canvas picks them up when the params are set on it.
    wave_params:set_uniforms(ctx, { tint = TINTS[tint_index], time = elapsed, strength = strength })

    info_text:clear()
    info_text:add(`Wave strength {string.format("%.3f", strength)} (Up/Down), tint (T)\n{compile_message}`)
end

function draw(ctx: Context)
    local canvas = ctx.graphics:new_canvas(ggez.Color.from_hex("#202830"))

    canvas:set_shader(wave_shader)
    canvas:set_shader_params(wave_params)
    canvas:draw(dragon, { x = 60, y = 80 })

    canvas:set_shader(pattern_shader)
    canvas:set_shader_params(pattern_params)
    canvas:draw(dragon, { x = 400, y = 80 })

    -- Back to the default for the text.
    canvas:set_default_shader()
    local safe_area = ctx.window:safe_area()
    info_text:set_bounds(safe_area.w - 20, math.huge)
    canvas:draw(info_text, { x = safe_area.x + 10, y = safe_area.y + 400 })
    canvas:finish(ctx)
end
