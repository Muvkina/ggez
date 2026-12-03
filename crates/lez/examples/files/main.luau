-- files: exercises ctx.fs and ggez.json_encode / json_decode.
--
-- Counts how many times the game has started. The count and the last click position are
-- saved as JSON in the project's save folder, so they survive restarts.
--
--   Left mouse    remember the click position (saved on quit)
--   L             add a line to /saves/log.txt
--   R             delete the save files
--   Escape        quit
--
-- Run with: cargo run -p lez -- crates/lez/examples/files

local SAVE_PATH = "/save.json"
-- Inside a folder: ctx.fs:write and append create missing parent folders.
local LOG_PATH = "/saves/log.txt"

type SaveData = {
    launches: number,
    last_click: Vec2?,
}

local save_data: SaveData = { launches = 0 }
local status_message = ""

-- File information shown on screen. Reading files every frame would be wasteful, so these are
-- refreshed only after the files change.
local visible_files = ""
local log_line_count = 0

local function refresh_file_info(ctx: Context)
    -- read_dir merges every searched folder, so this also lists the project's own files
    -- (main.luau), not just the save folder.
    local file_paths = {}
    for _, entry_path in ctx.fs:read_dir("/") do
        if ctx.fs:is_file(entry_path) then
            table.insert(file_paths, entry_path)
        end
    end
    visible_files = table.concat(file_paths, "  ")

    log_line_count = 0
    if ctx.fs:exists(LOG_PATH) then
        for _ in string.gmatch(ctx.fs:read(LOG_PATH), "\n") do
            log_line_count += 1
        end
    end
end

local function write_save(ctx: Context)
    ctx.fs:write(SAVE_PATH, ggez.json_encode(save_data, true))
end

function setup(ctx: Context)
    ctx.window:set_title("lez files")
    if ctx.fs:exists(SAVE_PATH) then
        local loaded = ggez.json_decode(ctx.fs:read(SAVE_PATH))
        -- JSON gives back plain tables; `from` turns them into values with methods again.
        save_data = {
            launches = loaded.launches,
            last_click = if loaded.last_click then ggez.Vec2.from(loaded.last_click) else nil,
        }
    end
    save_data.launches += 1
    write_save(ctx)
    status_message = "saved " .. SAVE_PATH
    refresh_file_info(ctx)
end

function update(ctx: Context)
    if ctx.mouse:is_just_pressed("Left") then
        local mouse_x, mouse_y = ctx.mouse:position()
        save_data.last_click = ggez.Vec2.new(mouse_x, mouse_y)
    end
    if ctx.keyboard:is_just_pressed("KeyL") then
        ctx.fs:append(LOG_PATH, string.format("launch %d, %.1f s in\n", save_data.launches, os.clock()))
        status_message = "appended to " .. LOG_PATH
        refresh_file_info(ctx)
    end
    if ctx.keyboard:is_just_pressed("KeyR") then
        if ctx.fs:exists(SAVE_PATH) then
            ctx.fs:delete(SAVE_PATH)
        end
        if ctx.fs:is_dir("/saves") then
            ctx.fs:delete_dir("/saves")
        end
        save_data = { launches = 0 }
        status_message = "deleted the save files (the next start counts from 1)"
        refresh_file_info(ctx)
    end
    if ctx.keyboard:is_just_pressed("Escape") then
        ctx:request_quit()
    end
end

-- Saves the click position on the way out. Returning nothing lets the quit go ahead.
function quit_event(ctx: Context)
    if save_data.launches > 0 then
        write_save(ctx)
    end
end

function draw(ctx: Context)
    local canvas = ctx.graphics:new_canvas(ggez.Color.from_hex("#1d2b3a"))

    local last_click = save_data.last_click
    local click_description = if last_click
        then string.format("%.0f, %.0f", last_click.x, last_click.y)
        else "none yet"

    local lines = {
        string.format("launches: %d", save_data.launches),
        "last saved click: " .. click_description,
        string.format("%s: %d lines", LOG_PATH, log_line_count),
        "visible files in /: " .. visible_files,
        status_message,
        "",
        "click: remember position   L: append to log   R: delete saves   Esc: quit",
    }
    local info_text = ctx.graphics:new_text(table.concat(lines, "\n"))
    info_text:set_scale(22)
    canvas:draw(info_text, { x = 24, y = 24 })

    canvas:finish(ctx)
end
