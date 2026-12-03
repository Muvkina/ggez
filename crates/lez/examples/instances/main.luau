-- instances: drawing many copies in one draw call with instance arrays.
--
-- A 3D wave of cubes (an InstanceArray3d, rebuilt every frame with set) under 2D sparks (an
-- InstanceArray drawing a circle mesh per instance, moved with update).
--
--   Space    burst of sparks at the mouse
--   O        toggle ordered drawing of the sparks (by z: bigger sparks on top)
--   Escape   quit
--
-- Run with: cargo run -p lez -- crates/lez/examples/instances

local GRID_SIZE = 24 -- cubes per side
local SPACING = 1.2
local SPARK_COUNT = 400
local SPARK_GRAVITY = 300 -- pixels per second squared

type Spark = { position: Vec2, velocity: Vec2, size: number, color: Color }

local camera = ggez.Camera3d.new(ggez.Vec3.new(-20, 14, -20))
local cube: Mesh3d
local cubes: InstanceArray3d
local circle: Mesh
local sparks: { Spark } = {}
local unordered_sparks: InstanceArray
local ordered_sparks: InstanceArray
local use_ordered = false
local elapsed = 0

local function spark_param(spark: Spark): DrawParam
    -- The circle mesh has radius 1, so scale is the radius in pixels; z orders by size.
    return { dest = spark.position, scale = spark.size, color = spark.color, z = math.floor(spark.size) }
end

local function new_spark(position: Vec2): Spark
    local angle = math.random() * math.pi * 2
    local speed = 100 + math.random() * 250
    return {
        position = position,
        velocity = ggez.Vec2.new(math.cos(angle) * speed, math.sin(angle) * speed - 200),
        size = 2 + math.random() * 6,
        color = ggez.Color.new(1, 0.5 + math.random() * 0.5, math.random() * 0.3),
    }
end

-- Sets every spark in both arrays. Both are kept in step so O switches without a jump.
local function fill_spark_arrays()
    local params = {}
    for index, spark in sparks do
        params[index] = spark_param(spark)
    end
    unordered_sparks:set(params)
    ordered_sparks:set(params)
end

function setup(ctx: Context)
    ctx.window:set_title("lez instances")
    camera:look_at(ggez.Vec3.new(0, 0, 0))

    cube = ctx.graphics:new_cube(ggez.Vec3.new(1, 1, 1))
    cubes = ctx.graphics:new_instance_array3d(cube)

    circle = ctx.graphics:new_circle("fill", 0, 0, 1, ggez.Color.WHITE)
    unordered_sparks = ctx.graphics:new_instance_array()
    ordered_sparks = ctx.graphics:new_instance_array(nil, true)
    local width, height = ctx.window:drawable_size()
    for index = 1, SPARK_COUNT do
        sparks[index] = new_spark(ggez.Vec2.new(width / 2, height / 2))
    end
    fill_spark_arrays()
end

function update(ctx: Context)
    local delta = ctx.time:delta()
    elapsed += delta
    if ctx.keyboard:is_just_pressed("Escape") then ctx:request_quit() end
    if ctx.keyboard:is_just_pressed("KeyO") then use_ordered = not use_ordered end

    -- 3D: rebuild the whole grid; set replaces every instance in one call.
    local params: { DrawParam3d } = {}
    local half_grid = (GRID_SIZE - 1) * SPACING / 2
    for row = 0, GRID_SIZE - 1 do
        for column = 0, GRID_SIZE - 1 do
            local x = row * SPACING - half_grid
            local z = column * SPACING - half_grid
            local wave = math.sin(elapsed * 2 + math.sqrt(x * x + z * z) * 0.5)
            table.insert(params, {
                position = ggez.Vec3.new(x, wave * 1.5, z),
                rotation = ggez.Quat.from_euler(wave, 0),
                color = ggez.Color.new(0.3 + wave * 0.3, 0.5, 1 - wave * 0.3),
            })
        end
    end
    cubes:set(params)

    -- 2D: move each spark and update only its own instance.
    local width, height = ctx.window:drawable_size()
    local burst = ctx.keyboard:is_just_pressed("Space")
    local mouse_x, mouse_y = ctx.mouse:position()
    for index, spark in sparks do
        spark.velocity += ggez.Vec2.new(0, SPARK_GRAVITY * delta)
        spark.position += spark.velocity * delta
        if burst then
            sparks[index] = new_spark(ggez.Vec2.new(mouse_x, mouse_y))
        elseif spark.position.y > height + 20 then
            sparks[index] = new_spark(ggez.Vec2.new(width / 2, height / 2))
        end
        local param = spark_param(sparks[index])
        unordered_sparks:update(index, param)
        ordered_sparks:update(index, param)
    end
end

function draw(ctx: Context)
    local scene = ctx.graphics:new_canvas3d(ggez.Color.from_hex("#10141c"))
    scene:set_camera(camera)
    scene:set_alpha_mode("Opaque")
    scene:draw(cubes)
    scene:finish(ctx)

    local overlay = ctx.graphics:new_canvas()
    local spark_array = if use_ordered then ordered_sparks else unordered_sparks
    overlay:draw_instanced_mesh(circle, spark_array)
    overlay:finish(ctx)
end
