type Object = {
    position: Vec2,
    velocity: Vec2
}
local circle: Object = {
    position = { x = 50.0, y = 20.0 },
    velocity = { x = 5.0, y = 10.0 }
}
local dragon_img


function setup(ctx: Context)
    local supported_resolutions = ctx.window:supported_resolutions()
    ctx.window:set_resizable(true)
    ctx.window:set_drawable_size({ x = supported_resolutions[1][1], y = supported_resolutions[1][2]})
    ctx.window:set_fullscreen("windowed")
    -- ctx.window:set_mode({borderless = true})
    dragon_img = ctx.graphics:new_image("/dragon1.png")
end

function update(ctx: Context)
    print(ctx.window:position()[1])
    circle.position.x += circle.velocity.x * ctx.time:delta()
    circle.position.y += circle.velocity.y * ctx.time:delta()
end

function draw(ctx: Context)
    local canvas: Canvas = ctx.graphics:new_canvas(ggez.color_from_hex("#ff0000"))
    canvas:draw(dragon_img, { dest = circle.position, scale = 0.25 })
    canvas:finish(ctx)
end
