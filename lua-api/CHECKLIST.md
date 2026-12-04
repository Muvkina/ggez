# lez: Lua API coverage checklist

Which parts of ggez's public API scripts can reach, and what's left. The design rules live in
`CLAUDE.md` (architecture) and `PLAN.md` (Phase 0); the exact script-facing signatures live in
`lez.d.luau`. Update this file in the same change as a binding.

Priority tiers:

- **P0**: needed to make a playable game (draw shapes/images/text, input, time).
- **P1**: common game needs (audio, files, window control, more drawables).
- **P2**: advanced or niche (shaders, instancing, gamepad, sampler/blend, projection).
- **Skip**: Rust-only plumbing that shouldn't be exposed.

Status markers: `[*]` done, `[~]` partly done (see the note), `[ ]` not started.
**Deferred:** notes say why an item waits, so "not started" doesn't read as "forgotten".

Last status update: 2026-12-02, checked against `crates/lez/src`.

---

## Open issues

- [ ] **Hot reload must clear the `require` cache** (PLAN Phase 5, `lez_reload_script`).
- [*] **Drift test** between the bindings and `lez.d.luau`
  (`crates/lez/src/api/definition_file_tests.rs`): userdata methods, value types and the `ggez`
  table, both directions. Not covered: `Context`'s fields, argument and return types.
- [*] **Booleans are strict**: arguments and option fields take only `true` / `false`
  (`values::LBool`); mlua's own `bool` turned any other value into `true`. `quit_event`'s
  return value stays lenient (nil or false quits).

## 0. Infrastructure

- [*] `lez` is lib + bin (`src/lib.rs`, thin `src/main.rs`)
- [*] Error bridge between `GameError` and `mlua::Error`, keeping the Lua traceback (`error.rs`)
- [*] `LuaGame` runner implementing `EventHandler` with one `call_hook` helper (`runtime.rs`)
- [*] Script loading: `/main.luau` through ggez's `Filesystem`, chunk name `@/main.luau`
- [*] CLI: `lez [project_folder]`
- [*] `require` for multi-file games (`require.rs`, `VfsRequirer`): `./`, `../`, `init.luau` folder
  modules, `.luaurc` aliases, `@self`; project files only, case-sensitive everywhere
- [*] `conf.luau` read before the window opens (`conf.rs`); ggez's `conf.toml` turned off
- [*] Global `ggez` table for functions and constants that don't need ctx (`api/globals.rs`)
- [*] Optional hooks: a missing global is a no-op
- [*] `lez::register(lua, filesystem)` entry point; `lua.sandbox(true)` is its last step
- [*] ctx namespaces (`ctx.time`, `ctx.keyboard`, `ctx.mouse`, `ctx.window`, `ctx.graphics`,
  `ctx.audio`, `ctx.fs`), each borrowing `Context` per call through `ContextHandle`

## 1. Event hooks (`event::EventHandler`)

- [*] P0 `setup(ctx)`: lez-only, once after the script loads
- [*] P0 `update(ctx)`, `draw(ctx)`
- [*] P0 `key_down_event(ctx, key_name, repeated)` / `key_up_event(ctx, key_name)`: physical key
  names (`"KeyA"`); no logical key or modifiers yet
- [*] P0 `mouse_button_down_event` / `mouse_button_up_event(ctx, button, x, y)`: button name
  (`"Left"` ... `"Forward"`, `"Button6"` to `"Button32"`)
- [*] P1 `mouse_motion_event(ctx, x, y, dx, dy)`, `mouse_wheel_event(ctx, x, y)`
- [*] P1 `text_input_event(ctx, text)`: lez-only, derived from key presses (control characters
  filtered out)
- [*] P1 `resize_event(ctx, width, height)`, `focus_event(ctx, gained)`
- [*] P1 `suspend_event(ctx)` / `resume_event(ctx)`: iOS, Android and web only
- [*] P1 `quit_event(ctx)`: return `true` to cancel; no automatic Escape-to-quit
- [*] P1 `mouse_enter_or_leave(ctx, entered)`
- [*] P2 `raw_mouse_motion_event(ctx, dx, dy)`
- [*] Errors: printed with hook name and traceback (`on_error`), then ggez's default (close)
- [*] P2 `touch_event(ctx, touch)`: fingers and styluses (id, phase, tool, position, force, angles,
  barrel roll);
  the first touch also drives the mouse hooks unless `ctx.touch:set_emulates_mouse(false)`
- [*] P2 `hover_event(ctx, hover)`: stylus above the screen (`{ tool, x, y, altitude, azimuth, roll }`)
- [*] P2 `gamepad_button_down_event(ctx, button, id)` / `gamepad_button_up_event` /
  `gamepad_axis_event(ctx, axis, value, id)`

## 2. Context

- [*] P0 `ctx:request_quit()`
- [ ] P2 `ctx:conf()`: read-only snapshot of the current `Conf`. Deferred: niche.

## 3. Time (`ctx.time`)

- [*] P0 `delta()` (seconds), `fps()`
- [*] P1 `check_update_time(target_fps)`
- [*] P1 `average_delta()`, `time_since_start()` (seconds), `ticks()`
- [*] P2 `remaining_update_time()`. Deferred: niche; add when someone needs it.
- [ ] Skip: `tick`, `sleep`, `yield_now`, `new`

## 4. Keyboard (`ctx.keyboard`)

- [*] P0 `is_down(key)`, `is_just_pressed(key)`, `is_just_released(key)`: physical keys by winit
  `KeyCode` name
- [*] P1 `is_modifier_down("Shift" | "Control" | "Alt" | "Meta")` (winit 0.31 renamed Super to Meta)
- [*] P1 logical keys: `is_logical_down` / `is_logical_just_pressed` / `is_logical_just_released`
  (one character as typed, `"Space"`, or a winit `NamedKey` name), and the logical key as the
  last argument of `key_down_event` / `key_up_event`
- [*] P1 `is_repeated()`
- [ ] Skip: `save_keyboard_state`, `new`

## 5. Mouse (`ctx.mouse`)

- [*] P0 `position()` -> x, y
- [*] P0 `is_down(button)`, `is_just_pressed(button)`, `is_just_released(button)`
- [*] P1 `set_visible(bool)`, `set_grabbed(bool)`, `set_position(x, y)`
- [*] P2 `set_cursor(name)`: winit `CursorIcon` names
- [*] P1 `delta()` -> dx, dy
- [*] P1 getters: `is_visible()`, `is_grabbed()`, `cursor()`
- [*] P2 `raw_delta()`. Deferred: `raw_mouse_motion_event` covers it; add if needed.
- [ ] Skip: `handle_move`, `handle_motion`, `reset_delta`, `save_mouse_state`, `last_delta`

## 6. Gamepad (`ctx.gamepad`)

Done 2026-12-03 (`api/gamepad.rs`).

- [*] Gamepads are numbers: ggez's new `GamepadId::index()` (gilrs's id), looked up again by
  searching the connected gamepads (a handful at most, so no map to keep in sync)
- [*] `list()`, `name(id)`, `is_down(id, button)`, `axis(id, axis)`; a disconnected id reads
  as nothing pressed
- [*] Hooks in section 1
- [ ] P2 connect/disconnect hooks. Deferred: ggez's event loop doesn't forward gilrs's
  `Connected` / `Disconnected` events yet; `list()` changes instead.
- [ ] P2 rumble (force feedback), power info. Deferred: niche.

## 7. Window (`ctx.window`)

- [*] P0 `drawable_size()` -> width, height
- [*] P1 `safe_area()` -> `ggez.Rect` (PLAN Phase 1 step 9; Android still reports the whole drawable)
- [*] P1 `size()`, `set_title(title)`, `set_resizable(bool)`, `set_drawable_size(width, height)`
- [*] P1 `set_fullscreen("Windowed" | "True" | "Desktop")`
- [*] P1 `position()` / `set_position(x, y)` (physical pixels, so they round-trip)
- [*] P2 `set_mode(table)`: partial `WindowMode`, merged over the current mode; unknown keys error
- [*] P2 `set_icon(path)`, `supported_resolutions()` -> `{ { width, height } }`
- [*] P1 fonts: `ctx.graphics:load_font(name, path)` (section 13)
- [ ] Skip: `wgpu`, `window`, `commands`, `begin_frame`, `end_frame`, `present`, `frame`,
      `surface_format`, `new`

## 8. Canvas (`ctx.graphics:new_*canvas`)

- [*] P0 `new_canvas(clear_color?)`: draws to the window
- [*] P1 `new_image_canvas(image, clear_color?)`: render to texture
- [*] P2 `new_screen_image_canvas`, `new_msaa_canvas`, `new_screen_msaa_canvas`
- [*] P0 `draw(drawable, param?)`: Image, Mesh, Text, and Lua tables with a `draw(self, canvas,
param)` method
- [*] P0 `finish(ctx)`: consumes the canvas; a second call errors
- [*] P1 `set_screen_coordinates(rect)` / `screen_coordinates()` (zero or non-finite size errors)
- [*] P1 `set_scissor_rect(rect)` / `scissor_rect()` / `set_default_scissor_rect()`
- [*] P1 `set_blend_mode(name)` / `blend_mode()`: CamelCase names (`"Alpha"`, `"Add"`, ...)
- [*] P1 `set_sampler("Nearest" | "Linear")` / `set_default_sampler()`
- [*] P2 `set_batching(bool)` / `batching()`: merges consecutive compatible draws (Canvas and
      Canvas3d)
- [*] P1 `draw_textured_mesh(mesh, image, param?)`
- [*] P2 `draw` for `InstanceArray` (the array's image per instance)
- [ ] P2 `draw` for `Quad`. Skip for now: an instance array with no image covers solid
      rectangles.
- [*] P2 `set_projection(mat4)` / `mul_projection(mat4)` / `projection()`
- [*] P2 `set_shader(shader)` / `set_shader_params(params)` / `set_default_shader()`, and the
      text shader variants
- [*] P2 `draw_instanced_mesh(mesh, instances, param?)`
- [ ] P2 `set_premultiplied_text(bool)`. Deferred: niche.
- [ ] Skip / hard: `set_sort_by` (takes a `fn` pointer, not a closure)

## 9. DrawParam (optional table, `values/draw_param.rs`)

- [*] Read in one pass over the table's pairs; unknown keys are errors (like DrawParam3d)

- [*] P0 `x`, `y` or `dest`, `rotation`, `scale` (number or Vec2), `offset`, `color`
- [*] P1 `src` (Rect in UV space; see `image:uv_rect`), `z`
- [*] P1 `dest_rect`: ggez's meaning (x/y position, w/h _scale_); errors if combined with
  `x`/`y`/`dest`/`scale`
- [*] P2 `transform` (a Mat4; can't be combined with the positioning fields)

## 10. Value types (`values/`)

- [*] P0 Value types `ggez.Vec2`, `ggez.Vec3`, `ggez.Rect`, `ggez.Color`, `ggez.Quat`,
  `ggez.Mat4`, `ggez.Camera3d`: tables with a read-only, lez-owned metatable (`values/value_types.luau` for
  the methods, `values/value_types.rs` for the Rust side). Bindings accept only values made with
  `new` or `from`; plain tables are an error naming both. Returned values (`scissor_rect`,
  `bounding_box`, ...) get the metatable.
  - `new(...)` checks every component; `from(table)` converts a plain table (from
    `json_decode` or other code). JSON encoding writes only the fields.
  - `__eq`, `__tostring`; no `__metatable` lock, because `table.clone` (the way to copy) errors
    on locked tables.
  - `lez.d.luau` declares them as extern types, so luau-lsp rejects plain literals.
- [*] P1 `Vec2` / `Vec3`: `length`, `length_squared`, `normalized`, `dot`, `distance`, `lerp`,
  `+ - * / unm` (`Vec3` also `cross`)
- [*] P1 `Rect`: `left`, `right`, `top`, `bottom`, `center`, `contains`, `overlaps`,
  `combine_with` (same edge rules as ggez)
- [*] P1 `Color`: `from_rgba` (0..255), `to_rgba` (rounded, unlike ggez's truncation, so it
  round-trips), `from_hex`, named colors `WHITE`, `BLACK`, `RED`, `GREEN`, `BLUE`, `CYAN`,
  `MAGENTA`, `YELLOW` (read-only)
- [*] P1 `Quat`: `identity`, `from_axis_angle`, `from_euler` (YXZ, like glam), `length`, `dot`,
  `normalized`, `inverse`, `rotate(vec3)`, `slerp`, `*` (combine). Normalized when passed to
  ggez; an all-zero Quat is an error.
- [*] P1 `Mat4`: 16 numbers, column-major (`matrix[13]` is the x translation); `identity`,
  `from_translation`, `from_scale`, `from_quat`, `from_scale_rotation_translation`, `look_at`,
  `look_to`, `perspective`, `orthographic` (right-handed, depth 0..1, checked against glam),
  `get`/`set(row, column)` (1-based), `transpose`, `inverse` (nil if singular),
  `transform_point`, `transform_vector`, `project_point`, `*`
- [*] P1 `Camera3d`: `position` (Vec3), `yaw`, `pitch`, `fovy`, `znear`, `zfar`; `forward`,
  `right`, `look_at` (changes the camera), `view_matrix`, `projection_matrix(aspect)`. No aspect field: `canvas3d:set_camera` takes it
  from the canvas.
- [ ] P2 `Rect`: `overlaps_circle`, `translate`, `move_to`, `scale`, `rotate`. Deferred: add when a
  game needs them (in `value_types.luau`).
- [*] P0 `DrawMode`: `"fill"`, `"line"`, or a stroke width number
- [*] P1 `ggez.json_encode(value, pretty?)` / `ggez.json_decode(text)`
- [ ] P2 `LinearColor`. Deferred: niche.

## 11. Image (`ctx.graphics`)

- [*] P0 `new_image(path)`; `width()`, `height()`
- [*] P1 `uv_rect(x, y, width, height)` -> x, y, w, h (sprite sheets)
- [*] P1 `new_canvas_image(width, height, samples?)`: fixed-size render target
- [*] P2 `new_screen_image(width_fraction?, height_fraction?, samples?)` and
  `ScreenImage:image(ctx)`
- [*] P1 `new_image_from_color(width, height, color?)` (size checked)
- [*] P1 `new_image_from_bytes(bytes)` (encoded PNG etc. in a Lua string)
- [ ] P2 `from_pixels`, `to_pixels(ctx)`, `encode(ctx, format, path)` (screenshots). Deferred:
      niche until someone needs screenshots or pixel access.
- [ ] Skip: `wgpu`, `format`, `samples` (maybe as read-only info)

## 12. Mesh (`ctx.graphics`)

- [*] P0 `new_circle`, `new_rectangle`
- [*] P1 `new_ellipse`, `new_rounded_rectangle`, `new_line`, `new_polyline`, `new_polygon`
- [*] P1 `bounding_box()`
- [ ] P1 `MeshBuilder` userdata: chained shapes, then `build(ctx)`. Deferred: designed together
      with the 3D mesh builders (`Mesh3dBuilder`) so both share one shape.
- [ ] P2 `from_triangles`, `from_data` (raw vertices). Deferred with `MeshBuilder`.
- [ ] P2 `new_path` (needs a lyon path-builder binding; probably skip)
- [ ] P2 `Quad` drawable. Skip for now (see section 8).
- [ ] Skip: `wgpu`, `vertex_count`, `index_count`, `polyline_with_vertex_builder`

## 13. Text (`ctx.graphics`)

- [*] P0 `new_text(string | { fragment })`
- [*] P0 `set_scale(number)` (above 0), `set_font(name)`, `measure(ctx)` -> width, height
- [*] P1 `add(fragment)`, `clear()`, `contents()`
- [*] P1 fragments: a string or `{ text, font?, scale?, color? }` (unknown keys error)
- [*] P1 `set_bounds(width, height)`, `set_wrap(bool)`, `set_layout(horizontal, vertical?)`
  with `"Begin" | "Middle" | "End"`
- [*] P1 `ctx.graphics:load_font(name, path)`
- [ ] P2 `glyph_positions(ctx)`. Deferred: niche.

## 14. InstanceArray

Unblocked: PLAN Phase 1 step 8 (done 2026-12-03) consolidated the 2D/3D instance internals
(`graphics/instance_buffer.rs`); the public `InstanceArray` API didn't change.

Done 2026-12-03 (`api/graphics/instance.rs`, example `crates/lez/examples/instances`).

- [*] `ctx.graphics:new_instance_array(image?, ordered?)`; `ordered` draws by `z`
- [*] `push(param)`, `set(params)`, `update(index, param)` (1-based; out of range errors, where
  ggez ignores it), `clear()`
- [*] `count()`, `capacity()`, `bounding_box(mesh)`
- [ ] Skip: `resize` (the buffers grow by themselves), `image()`, `set_sort_by` (takes a `fn`
  pointer), `instances()` (would copy every param per call)

## 15. Shaders / Sampler / BlendMode

Done 2026-12-03 (`api/graphics/shader.rs`, `values/uniforms.rs`, example
`crates/lez/examples/shaders`).

- [*] `ctx.graphics:new_shader({ vertex?, fragment?, vertex_code?, fragment_code? })`: paths or
  WGSL code per stage; invalid WGSL is a Lua error with the compiler's message
- [*] `ctx.graphics:new_shader_params(schema, { images?, samplers? }?)`: an explicit schema
  (`{ { "tint", "Vec4" }, { "time", "F32" } }`, ggez's `UniformLayout`), not read from the WGSL
- [*] `params:set_uniforms(ctx, { name = value })`: partial updates; unknown names and wrong
  types error. Same rule as ggez: set the params on the canvas again afterwards.
- [*] Canvas3d `set_shader` / `set_shader_params` / `set_default_shader`
- [*] P2 `Mat4` uniforms from Lua
- [ ] P2 Images visible to the vertex shader (`images_vs_visible`). Deferred: add when needed.
- [*] GPU validation errors (a schema smaller than the WGSL struct, a missing `fs_main`, a
  shader reading params that weren't set) are Lua errors from `canvas:finish`, not panics.
  Errors from GPU work outside a canvas are reported as an `update` error. A
  schema with the right size but fields in the wrong order can't be detected: values land in
  the wrong fields.
- [~] `Sampler`: the `"Nearest"` / `"Linear"` presets are done (section 8); custom clamp and
  wrap modes aren't. Deferred: add when someone needs repeating textures.
- [*] `BlendMode` names (section 8)

## 16. Audio (`ctx.audio`)

- [*] P1 `new_source(path)`, `new_sound_data(path)`, `new_source_from_data(sound_data)`
- [*] P1 `play(sound_data, volume?)`: fire-and-forget convenience
- [*] P1 `play`, `play_later`, `play_detached` (consumes the source), `pause`, `resume`, `stop`
- [*] P1 `is_playing`, `is_paused`, `is_stopped`, `is_repeating`
- [*] P1 `volume` / `set_volume`, `set_repeat`, `set_pitch` (validated)
- [*] P2 `set_fade_in(seconds)`, `set_start(seconds)`, `elapsed()`
- [*] P2 `new_spatial_source(_from_data)` with `set_position(Vec3)`, `set_ears(Vec3, Vec3)`
- [ ] P2 `set_query_interval(seconds)`. Deferred: niche.
- [ ] P2 `SoundData` from bytes. Deferred: niche until sounds come from somewhere other than
      the project's files.

## 17. Filesystem (`ctx.fs`)

- [*] P1 `read(path)` (bytes as a string), `write(path, contents)`, `append(path, contents)`;
  writes create parent folders
- [*] P1 `exists`, `is_file`, `is_dir`, `read_dir` (sorted; errors on a missing folder)
- [*] P1 `create_dir`, `delete`, `delete_dir` (refuses `/`)
- [*] Per-project save folder (`lez-<id>`); project files are searched first and are read-only
- [ ] Skip, deliberately: streaming `File` handles, `mount` / `add_zip_file`, host paths
      (`user_data_dir()` etc.), `read_config` / `write_config`, `print_all`, `log_all`

## 18. Conf (`conf.luau`)

- [*] P1 `id`, `window` (`title`, `icon`, `vsync`, `samples`, `srgb`), `mode` (same table as
  `set_mode`), `backend`
- [ ] Skip: `Has`/`HasMut` traits, custom context types, `event::run` generics

## 19. Later phases (see PLAN.md)

- [*] `ctx.touch`: `touches()`, `get(id)`, `count()`, `just_started()`, `just_ended()`,
  `emulates_mouse()` / `set_emulates_mouse(bool)` (Phase 2)
- [ ] Stylus gestures (Pencil double-tap/squeeze): with the Swift host (Phase 5)
- [*] `ctx.motion`: `available()`, `sample()` -> `{ attitude, rotation_rate, gravity,
  user_acceleration }` or nil (Phase 3; samples come from a host app until the iOS/Android
  backends exist)
- [ ] Window methods on embedded hosts return a Lua error (Phase 1, `SurfaceHost`)

## 20. 3D (`3d` feature, on by default with `gltf` and `obj`)

- [*] P1 `ctx.graphics:new_canvas3d(clear_color?)`, `new_image_canvas3d(image, clear_color?)`
- [*] P1 Canvas3d `draw(drawable, param?)` (Mesh3d, Model, or a table with
  `draw(self, canvas3d, param)`), `set_camera(camera)`, `finish(ctx)`
- [*] P1 Canvas3d `set_alpha_mode("Opaque" | "Discard", cutoff? | "Blend", blend_mode?)`,
  `alpha_mode()`, sampler and scissor methods
- [*] P1 DrawParam3d (optional table, unknown keys error): `position`, `rotation` (Quat),
  `scale` (number or Vec3), `pivot`, `offset`, `color`
- [*] P1 `new_cube(size, image?)`, `new_pyramid(base_size, height, image?, invert?)`,
  `new_plane(size, image?, invert?)`, Mesh3d `bounding_box()`
- [*] P1 `load_model(path, image?)` (glTF/OBJ), Model `bounding_box()`
- [*] P2 `new_instance_array3d(mesh, image?, ordered?)` (`image` defaults to the mesh's texture),
  same methods as the 2D array without `bounding_box`; drawn with `canvas3d:draw`
- [*] P2 DrawParam3d `z`: draw order for canvases and ordered arrays
- [ ] P2 MSAA and screen-image 3D canvases (`from_msaa`, `from_screen_image`). Deferred: the
  window canvas already uses the window's MSAA.
- [*] P2 Canvas3d `set_projection` / `mul_projection` / `projection()`, DrawParam3d `transform`
- [ ] P2 Custom 3D shaders. Deferred with section 15.
- [ ] P2 Mesh3d from raw vertices (`Mesh3dBuilder::from_data`). Deferred: designed with the 2D
  `MeshBuilder` (section 12).
- [ ] Skip: `set_sort_by` (takes a `fn` pointer), `Model::from_bytes`, mesh/model fields
  (`vertices`, `indices`)

## 21. Skipped modules

- `coroutine` module: Luau has its own coroutines
- `vfs`: internal
- Anything returning `wgpu::*` or `winit::window::Window`
