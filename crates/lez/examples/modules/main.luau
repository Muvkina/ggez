-- modules: a project split into several files with `require`.
--
--   main.luau                    this file
--   player.luau                  require("./player")      (relative to this file)
--   lib/movement/init.luau       require("@lib/movement") (alias from .luaurc, folder module)
--   lib/movement/key_axis.luau   require("@self/key_axis") inside lib/movement/init.luau
--   conf.luau                    window title, size and save id, read before the window opens
--
--   Arrow keys / WASD   move
--   Escape              quit
--
-- Run with: cargo run -p lez -- crates/lez/examples/modules

local player = require("./player")

local player_state: player.Player

function setup(ctx: Context)
    player_state = player.new(ctx, ggez.Vec2.new(200, 200))
end

function update(ctx: Context)
    player.update(player_state, ctx)
    if ctx.keyboard:is_just_pressed("Escape") then
        ctx:request_quit()
    end
end

function draw(ctx: Context)
    local canvas = ctx.graphics:new_canvas(ggez.Color.from_hex("#22313f"))
    player.draw(player_state, canvas)

    local help_text = ctx.graphics:new_text("Arrow keys / WASD to move. The code is split across four files.")
    help_text:set_scale(20)
    canvas:draw(help_text, { x = 16, y = 16 })

    canvas:finish(ctx)
end
