-- audio: exercises sources, spatial sources, shared sound data and ctx.audio:play.
--
--   M             start / restart the looping music (sound.ogg)
--   P             pause / resume the music
--   Up / Down     music volume
--   Left / Right  music pitch
--   Space         fire-and-forget "pew" (press quickly: the sounds overlap)
--   B             a spatial "boom" heard from where the mouse is (move it left and right)
--   Escape        quit
--
-- Run with: cargo run -p lez -- crates/lez/examples/audio

local VOLUME_STEP = 0.1
local PITCH_STEP = 0.1

local music: Source
local pew_data: SoundData
local boom: SpatialSource
local music_pitch = 1.0
local status_line = "press M to start the music"

function setup(ctx: Context)
    ctx.window:set_title("lez audio")
    music = ctx.audio:new_source("/sound.ogg")
    music:set_repeat(true)
    music:set_fade_in(0.5)
    pew_data = ctx.audio:new_sound_data("/pew.ogg")
    boom = ctx.audio:new_spatial_source("/boom.ogg")
    -- Ears one unit apart on the x axis; the boom's x position comes from the mouse.
    boom:set_ears(ggez.Vec3.new(-1, 0, 0), ggez.Vec3.new(1, 0, 0))
end

function key_down_event(ctx: Context, key_name: KeyName?, repeated: boolean)
    if repeated then
        return
    end
    if key_name == "KeyM" then
        music:play()
    elseif key_name == "KeyP" then
        if music:is_paused() then music:resume() else music:pause() end
    elseif key_name == "ArrowUp" then
        music:set_volume(music:volume() + VOLUME_STEP)
    elseif key_name == "ArrowDown" then
        music:set_volume(math.max(0, music:volume() - VOLUME_STEP))
    elseif key_name == "ArrowRight" or key_name == "ArrowLeft" then
        local direction = if key_name == "ArrowRight" then 1 else -1
        music_pitch = math.max(PITCH_STEP, music_pitch + direction * PITCH_STEP)
        music:set_pitch(music_pitch)
        music:play() -- pitch applies on the next play()
    elseif key_name == "Space" then
        ctx.audio:play(pew_data, 0.6)
    elseif key_name == "KeyB" then
        local mouse_x = ctx.mouse:position()
        local window_width = ctx.window:drawable_size()
        -- Map the mouse from the left edge (-2) to the right edge (+2) of the window.
        boom:set_position(ggez.Vec3.new((mouse_x / window_width) * 4 - 2, 1, 0))
        boom:play()
    elseif key_name == "Escape" then
        ctx:request_quit()
    end
end

function update(ctx: Context)
    local playback_state = if music:is_paused() then "paused" elseif music:is_playing() then "playing" else "stopped"
    status_line = string.format(
        "music: %s   volume %.1f   pitch %.1f   elapsed %.1fs",
        playback_state,
        music:volume(),
        music_pitch,
        music:elapsed()
    )
end

function draw(ctx: Context)
    local canvas = ctx.graphics:new_canvas(ggez.Color.from_hex("#202030"))
    local help_text = ctx.graphics:new_text(
        "M music   P pause   Up/Down volume   Left/Right pitch\n"
            .. "Space pew   B boom at the mouse position   Escape quit\n\n"
            .. status_line
    )
    help_text:set_scale(22)
    canvas:draw(help_text, { x = 16, y = 16 })
    canvas:finish(ctx)
end
