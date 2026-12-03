--!strict
-- lez's value types: Vec2, Vec3, Rect, Color, Quat and Camera3d, exposed as `ggez.Vec2` and so on.
--
-- Each type is one table that is both its namespace (`ggez.Vec2.new`) and the metatable of its
-- values (`__index` points back to it), so `vector:length()` and `ggez.Vec2.length(vector)` are
-- the same function. lez's Rust side (`values/value_types.rs`) keeps these tables: bindings only
-- accept tables whose metatable is the matching one, and returned values get it attached. Rust
-- also adds `Color.from_hex` and the named colors, then makes every table read-only.
--
-- Rect and Color methods mirror ggez's `Rect` and `Color` (`crates/ggez/src/graphics/types.rs`),
-- Quat follows glam's `Quat`, and Camera3d ggez's `Camera3d` (`graphics/camera3d.rs`).
-- The scripts' view of these types is declared in `lua-api/lez.d.luau`; keep both in sync.

-- The fields of each type, for annotating the functions below.
type Vec2Fields = { x: number, y: number }
type Vec3Fields = { x: number, y: number, z: number }
type RectFields = { x: number, y: number, w: number, h: number }
type ColorFields = { r: number, g: number, b: number, a: number }
type QuatFields = { x: number, y: number, z: number, w: number }
type Camera3dFields = {
	position: Vec3Fields,
	yaw: number,
	pitch: number,
	fovy: number,
	znear: number,
	zfar: number,
}

-- Errors point at the script calling `new`/`from` (level 3: check_number, then new/from).
local function check_number(value: any, type_name: string, field_name: string): number
	if type(value) ~= "number" then
		error(`{type_name} field '{field_name}' must be a number, got {typeof(value)}`, 3)
	end
	return value
end

local function check_table(value: any, type_name: string): { [any]: any }
	if type(value) ~= "table" then
		error(`{type_name}.from expects a table, got {typeof(value)}`, 3)
	end
	return value
end

-- Vec2 -------------------------------------------------------------------------------------------

local Vec2 = {}
Vec2.__index = Vec2

-- Unchecked constructor for results of operations on values that are already valid.
local function make_vec2(x: number, y: number)
	return setmetatable({ x = x, y = y }, Vec2)
end

function Vec2.new(x: number, y: number)
	return make_vec2(check_number(x, "Vec2", "x"), check_number(y, "Vec2", "y"))
end

function Vec2.from(table: any)
	check_table(table, "Vec2")
	return make_vec2(check_number(table.x, "Vec2", "x"), check_number(table.y, "Vec2", "y"))
end

function Vec2.length(vector: Vec2Fields)
	return math.sqrt(vector.x * vector.x + vector.y * vector.y)
end

function Vec2.length_squared(vector: Vec2Fields)
	return vector.x * vector.x + vector.y * vector.y
end

-- A zero vector stays zero instead of becoming NaN.
function Vec2.normalized(vector: Vec2Fields)
	local length = Vec2.length(vector)
	if length == 0 then
		return make_vec2(0, 0)
	end
	return make_vec2(vector.x / length, vector.y / length)
end

function Vec2.dot(vector: Vec2Fields, other: Vec2Fields)
	return vector.x * other.x + vector.y * other.y
end

function Vec2.distance(vector: Vec2Fields, other: Vec2Fields)
	local delta_x, delta_y = other.x - vector.x, other.y - vector.y
	return math.sqrt(delta_x * delta_x + delta_y * delta_y)
end

-- `amount` 0 gives `vector`, 1 gives `other`.
function Vec2.lerp(vector: Vec2Fields, other: Vec2Fields, amount: number)
	return make_vec2(
		vector.x + (other.x - vector.x) * amount,
		vector.y + (other.y - vector.y) * amount
	)
end

function Vec2.__add(left: Vec2Fields, right: Vec2Fields)
	return make_vec2(left.x + right.x, left.y + right.y)
end

function Vec2.__sub(left: Vec2Fields, right: Vec2Fields)
	return make_vec2(left.x - right.x, left.y - right.y)
end

-- `vector * number`, `number * vector`, or component-wise `vector * vector`.
function Vec2.__mul(left: any, right: any)
	if type(left) == "number" then
		return make_vec2(left * right.x, left * right.y)
	elseif type(right) == "number" then
		return make_vec2(left.x * right, left.y * right)
	end
	return make_vec2(left.x * right.x, left.y * right.y)
end

-- `vector / number` or component-wise `vector / vector`.
function Vec2.__div(left: any, right: any)
	if type(right) == "number" then
		return make_vec2(left.x / right, left.y / right)
	end
	return make_vec2(left.x / right.x, left.y / right.y)
end

function Vec2.__unm(vector: Vec2Fields)
	return make_vec2(-vector.x, -vector.y)
end

function Vec2.__eq(left: Vec2Fields, right: Vec2Fields)
	return left.x == right.x and left.y == right.y
end

function Vec2.__tostring(vector: Vec2Fields)
	return `Vec2({vector.x}, {vector.y})`
end

-- Vec3 -------------------------------------------------------------------------------------------

local Vec3 = {}
Vec3.__index = Vec3

-- Typed as the plain fields (the cast drops the metatable from the type) so results can be
-- passed to the functions here, which take the fields; the same for `make_quat`.
local function make_vec3(x: number, y: number, z: number): Vec3Fields
	return setmetatable({ x = x, y = y, z = z }, Vec3) :: any
end

function Vec3.new(x: number, y: number, z: number)
	return make_vec3(
		check_number(x, "Vec3", "x"),
		check_number(y, "Vec3", "y"),
		check_number(z, "Vec3", "z")
	)
end

function Vec3.from(table: any)
	check_table(table, "Vec3")
	return make_vec3(
		check_number(table.x, "Vec3", "x"),
		check_number(table.y, "Vec3", "y"),
		check_number(table.z, "Vec3", "z")
	)
end

function Vec3.length(vector: Vec3Fields)
	return math.sqrt(vector.x * vector.x + vector.y * vector.y + vector.z * vector.z)
end

function Vec3.length_squared(vector: Vec3Fields)
	return vector.x * vector.x + vector.y * vector.y + vector.z * vector.z
end

function Vec3.normalized(vector: Vec3Fields)
	local length = Vec3.length(vector)
	if length == 0 then
		return make_vec3(0, 0, 0)
	end
	return make_vec3(vector.x / length, vector.y / length, vector.z / length)
end

function Vec3.dot(vector: Vec3Fields, other: Vec3Fields)
	return vector.x * other.x + vector.y * other.y + vector.z * other.z
end

function Vec3.cross(vector: Vec3Fields, other: Vec3Fields)
	return make_vec3(
		vector.y * other.z - vector.z * other.y,
		vector.z * other.x - vector.x * other.z,
		vector.x * other.y - vector.y * other.x
	)
end

function Vec3.distance(vector: Vec3Fields, other: Vec3Fields)
	local delta_x, delta_y, delta_z = other.x - vector.x, other.y - vector.y, other.z - vector.z
	return math.sqrt(delta_x * delta_x + delta_y * delta_y + delta_z * delta_z)
end

function Vec3.lerp(vector: Vec3Fields, other: Vec3Fields, amount: number)
	return make_vec3(
		vector.x + (other.x - vector.x) * amount,
		vector.y + (other.y - vector.y) * amount,
		vector.z + (other.z - vector.z) * amount
	)
end

function Vec3.__add(left: Vec3Fields, right: Vec3Fields)
	return make_vec3(left.x + right.x, left.y + right.y, left.z + right.z)
end

function Vec3.__sub(left: Vec3Fields, right: Vec3Fields)
	return make_vec3(left.x - right.x, left.y - right.y, left.z - right.z)
end

function Vec3.__mul(left: any, right: any)
	if type(left) == "number" then
		return make_vec3(left * right.x, left * right.y, left * right.z)
	elseif type(right) == "number" then
		return make_vec3(left.x * right, left.y * right, left.z * right)
	end
	return make_vec3(left.x * right.x, left.y * right.y, left.z * right.z)
end

function Vec3.__div(left: any, right: any)
	if type(right) == "number" then
		return make_vec3(left.x / right, left.y / right, left.z / right)
	end
	return make_vec3(left.x / right.x, left.y / right.y, left.z / right.z)
end

function Vec3.__unm(vector: Vec3Fields)
	return make_vec3(-vector.x, -vector.y, -vector.z)
end

function Vec3.__eq(left: Vec3Fields, right: Vec3Fields)
	return left.x == right.x and left.y == right.y and left.z == right.z
end

function Vec3.__tostring(vector: Vec3Fields)
	return `Vec3({vector.x}, {vector.y}, {vector.z})`
end

-- Rect -------------------------------------------------------------------------------------------

local Rect = {}
Rect.__index = Rect

local function make_rect(x: number, y: number, w: number, h: number)
	return setmetatable({ x = x, y = y, w = w, h = h }, Rect)
end

function Rect.new(x: number, y: number, w: number, h: number)
	return make_rect(
		check_number(x, "Rect", "x"),
		check_number(y, "Rect", "y"),
		check_number(w, "Rect", "w"),
		check_number(h, "Rect", "h")
	)
end

function Rect.from(table: any)
	check_table(table, "Rect")
	return make_rect(
		check_number(table.x, "Rect", "x"),
		check_number(table.y, "Rect", "y"),
		check_number(table.w, "Rect", "w"),
		check_number(table.h, "Rect", "h")
	)
end

function Rect.left(rect: RectFields)
	return rect.x
end

function Rect.right(rect: RectFields)
	return rect.x + rect.w
end

function Rect.top(rect: RectFields)
	return rect.y
end

function Rect.bottom(rect: RectFields)
	return rect.y + rect.h
end

function Rect.center(rect: RectFields)
	return make_vec2(rect.x + rect.w / 2, rect.y + rect.h / 2)
end

-- Edges count as inside, like ggez's `Rect::contains`.
function Rect.contains(rect: RectFields, point: Vec2Fields)
	return point.x >= rect.x
		and point.x <= rect.x + rect.w
		and point.y >= rect.y
		and point.y <= rect.y + rect.h
end

-- Touching edges count as overlapping, like ggez's `Rect::overlaps`.
function Rect.overlaps(rect: RectFields, other: RectFields)
	return rect.x <= other.x + other.w
		and rect.x + rect.w >= other.x
		and rect.y <= other.y + other.h
		and rect.y + rect.h >= other.y
end

-- The smallest rect containing both, like ggez's `Rect::combine_with`.
function Rect.combine_with(rect: RectFields, other: RectFields)
	local x = math.min(rect.x, other.x)
	local y = math.min(rect.y, other.y)
	local right = math.max(rect.x + rect.w, other.x + other.w)
	local bottom = math.max(rect.y + rect.h, other.y + other.h)
	return make_rect(x, y, right - x, bottom - y)
end

function Rect.__eq(left: RectFields, right: RectFields)
	return left.x == right.x and left.y == right.y and left.w == right.w and left.h == right.h
end

function Rect.__tostring(rect: RectFields)
	return `Rect({rect.x}, {rect.y}, {rect.w}, {rect.h})`
end

-- Color ------------------------------------------------------------------------------------------

local Color = {}
Color.__index = Color

local function make_color(r: number, g: number, b: number, a: number)
	return setmetatable({ r = r, g = g, b = b, a = a }, Color)
end

-- Components are 0..1; alpha defaults to 1.
function Color.new(r: number, g: number, b: number, a: number?)
	return make_color(
		check_number(r, "Color", "r"),
		check_number(g, "Color", "g"),
		check_number(b, "Color", "b"),
		if a == nil then 1 else check_number(a, "Color", "a")
	)
end

function Color.from(table: any)
	check_table(table, "Color")
	return make_color(
		check_number(table.r, "Color", "r"),
		check_number(table.g, "Color", "g"),
		check_number(table.b, "Color", "b"),
		if table.a == nil then 1 else check_number(table.a, "Color", "a")
	)
end

-- Components are 0..255; alpha defaults to 255.
function Color.from_rgba(r: number, g: number, b: number, a: number?)
	return make_color(
		check_number(r, "Color", "r") / 255,
		check_number(g, "Color", "g") / 255,
		check_number(b, "Color", "b") / 255,
		if a == nil then 1 else check_number(a, "Color", "a") / 255
	)
end

-- Returns r, g, b, a as whole numbers 0..255. Rounded, unlike ggez's `Color::to_rgba`, which
-- truncates: with truncation `Color.from_rgba(200, 0, 0):to_rgba()` can give 199 back.
function Color.to_rgba(color: ColorFields)
	local function to_byte(component: number): number
		return math.clamp(math.floor(component * 255 + 0.5), 0, 255)
	end
	return to_byte(color.r), to_byte(color.g), to_byte(color.b), to_byte(color.a)
end

function Color.__eq(left: ColorFields, right: ColorFields)
	return left.r == right.r and left.g == right.g and left.b == right.b and left.a == right.a
end

function Color.__tostring(color: ColorFields)
	return `Color({color.r}, {color.g}, {color.b}, {color.a})`
end

-- Quat -------------------------------------------------------------------------------------------

-- A rotation, as a unit quaternion (x, y, z is the vector part, w the scalar part).
local Quat = {}
Quat.__index = Quat

local function make_quat(x: number, y: number, z: number, w: number): QuatFields
	return setmetatable({ x = x, y = y, z = z, w = w }, Quat) :: any
end

function Quat.new(x: number, y: number, z: number, w: number)
	return make_quat(
		check_number(x, "Quat", "x"),
		check_number(y, "Quat", "y"),
		check_number(z, "Quat", "z"),
		check_number(w, "Quat", "w")
	)
end

function Quat.from(table: any)
	check_table(table, "Quat")
	return make_quat(
		check_number(table.x, "Quat", "x"),
		check_number(table.y, "Quat", "y"),
		check_number(table.z, "Quat", "z"),
		check_number(table.w, "Quat", "w")
	)
end

-- No rotation.
function Quat.identity()
	return make_quat(0, 0, 0, 1)
end

-- A rotation of `angle` radians around `axis` (any length but zero; it's normalized).
function Quat.from_axis_angle(axis: Vec3Fields, angle: number)
	local unit_axis = Vec3.normalized(axis)
	if unit_axis.x == 0 and unit_axis.y == 0 and unit_axis.z == 0 then
		error("Quat.from_axis_angle needs a non-zero axis", 2)
	end
	local half_sin = math.sin(angle / 2)
	return make_quat(
		unit_axis.x * half_sin,
		unit_axis.y * half_sin,
		unit_axis.z * half_sin,
		math.cos(angle / 2)
	)
end

-- `yaw` radians around Y, then `pitch` around the turned X axis, then `roll` (default 0) around
-- the turned Z axis. Same as glam's `Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)`.
function Quat.from_euler(yaw: number, pitch: number, roll: number?)
	local yaw_rotation = make_quat(0, math.sin(yaw / 2), 0, math.cos(yaw / 2))
	local pitch_rotation = make_quat(math.sin(pitch / 2), 0, 0, math.cos(pitch / 2))
	local roll_angle = roll or 0
	local roll_rotation = make_quat(0, 0, math.sin(roll_angle / 2), math.cos(roll_angle / 2))
	return Quat.__mul(Quat.__mul(yaw_rotation, pitch_rotation), roll_rotation)
end

function Quat.length(rotation: QuatFields)
	return math.sqrt(Quat.dot(rotation, rotation))
end

function Quat.dot(rotation: QuatFields, other: QuatFields)
	return rotation.x * other.x + rotation.y * other.y + rotation.z * other.z + rotation.w * other.w
end

-- Back to unit length (rounding errors add up when rotations are combined many times). A zero
-- quaternion becomes the identity.
function Quat.normalized(rotation: QuatFields)
	local length = Quat.length(rotation)
	if length == 0 then
		return make_quat(0, 0, 0, 1)
	end
	return make_quat(
		rotation.x / length,
		rotation.y / length,
		rotation.z / length,
		rotation.w / length
	)
end

-- The opposite rotation.
function Quat.inverse(rotation: QuatFields)
	local length_squared = Quat.dot(rotation, rotation)
	if length_squared == 0 then
		return make_quat(0, 0, 0, 1)
	end
	return make_quat(
		-rotation.x / length_squared,
		-rotation.y / length_squared,
		-rotation.z / length_squared,
		rotation.w / length_squared
	)
end

-- `vector` rotated by this rotation.
function Quat.rotate(rotation: QuatFields, vector: Vec3Fields)
	-- v + w * t + u x t, with u the vector part and t = 2 * (u x v).
	local twice_cross_x = 2 * (rotation.y * vector.z - rotation.z * vector.y)
	local twice_cross_y = 2 * (rotation.z * vector.x - rotation.x * vector.z)
	local twice_cross_z = 2 * (rotation.x * vector.y - rotation.y * vector.x)
	return make_vec3(
		vector.x
			+ rotation.w * twice_cross_x
			+ (rotation.y * twice_cross_z - rotation.z * twice_cross_y),
		vector.y
			+ rotation.w * twice_cross_y
			+ (rotation.z * twice_cross_x - rotation.x * twice_cross_z),
		vector.z
			+ rotation.w * twice_cross_z
			+ (rotation.x * twice_cross_y - rotation.y * twice_cross_x)
	)
end

-- Spherical interpolation along the shorter way: `amount` 0 gives `rotation`, 1 gives `other`.
function Quat.slerp(rotation: QuatFields, other: QuatFields, amount: number)
	local cosine = Quat.dot(rotation, other)
	-- q and -q are the same rotation; flipping one takes the shorter way.
	local target_sign = 1
	if cosine < 0 then
		cosine = -cosine
		target_sign = -1
	end
	local start_weight, end_weight
	if cosine > 0.9995 then
		-- Nearly the same rotation: interpolate linearly (the angle is too small to divide by).
		start_weight, end_weight = 1 - amount, amount
	else
		local angle = math.acos(cosine)
		local angle_sin = math.sin(angle)
		start_weight = math.sin((1 - amount) * angle) / angle_sin
		end_weight = math.sin(amount * angle) / angle_sin
	end
	end_weight *= target_sign
	return Quat.normalized(make_quat(
		rotation.x * start_weight + other.x * end_weight,
		rotation.y * start_weight + other.y * end_weight,
		rotation.z * start_weight + other.z * end_weight,
		rotation.w * start_weight + other.w * end_weight
	))
end

-- `first * second` is `second`'s rotation followed by `first`'s, like glam.
function Quat.__mul(first: QuatFields, second: QuatFields)
	return make_quat(
		first.w * second.x + first.x * second.w + first.y * second.z - first.z * second.y,
		first.w * second.y - first.x * second.z + first.y * second.w + first.z * second.x,
		first.w * second.z + first.x * second.y - first.y * second.x + first.z * second.w,
		first.w * second.w - first.x * second.x - first.y * second.y - first.z * second.z
	)
end

function Quat.__eq(left: QuatFields, right: QuatFields)
	return left.x == right.x and left.y == right.y and left.z == right.z and left.w == right.w
end

function Quat.__tostring(rotation: QuatFields)
	return `Quat({rotation.x}, {rotation.y}, {rotation.z}, {rotation.w})`
end

-- Camera3d ---------------------------------------------------------------------------------------

-- A 3D camera: where it is, where it looks, and its perspective. `canvas3d:set_camera` takes the
-- aspect ratio from the canvas, so there's none here. Unlike the other value types, `look_at`
-- changes the camera itself, like setting its fields does.
local Camera3d = {}
Camera3d.__index = Camera3d

-- ggez's `Projection::default()`.
local DEFAULT_FIELD_OF_VIEW = math.rad(70)
local DEFAULT_NEAR_PLANE = 0.1
local DEFAULT_FAR_PLANE = 1000

-- A copy of `position`, so changing the camera's position doesn't change the caller's Vec3.
local function copy_position(position: any): Vec3Fields
	if getmetatable(position) ~= Vec3 then
		error(`Camera3d field 'position' must be a Vec3, got {typeof(position)}`, 3)
	end
	return make_vec3(position.x, position.y, position.z)
end

local function make_camera3d(
	position: Vec3Fields,
	yaw: number,
	pitch: number,
	fovy: number,
	znear: number,
	zfar: number
)
	return setmetatable({
		position = position,
		yaw = yaw,
		pitch = pitch,
		fovy = fovy,
		znear = znear,
		zfar = zfar,
	}, Camera3d)
end

-- At `position` (default the origin), turned `yaw` radians around Y (0 looks along +X) and
-- `pitch` radians up (both default 0). The field of view (`fovy`, vertical, radians) and the
-- near and far planes (`znear`, `zfar`) get ggez's defaults: 70 degrees, 0.1 and 1000.
function Camera3d.new(position: Vec3Fields?, yaw: number?, pitch: number?)
	return make_camera3d(
		if position == nil then make_vec3(0, 0, 0) else copy_position(position),
		if yaw == nil then 0 else check_number(yaw, "Camera3d", "yaw"),
		if pitch == nil then 0 else check_number(pitch, "Camera3d", "pitch"),
		DEFAULT_FIELD_OF_VIEW,
		DEFAULT_NEAR_PLANE,
		DEFAULT_FAR_PLANE
	)
end

-- `position`, `yaw` and `pitch` are required; `position` may be a plain table. `fovy`, `znear`
-- and `zfar` default as in `new`.
function Camera3d.from(table: any)
	check_table(table, "Camera3d")
	local position = table.position
	if type(position) ~= "table" then
		error(`Camera3d field 'position' must be a table, got {typeof(position)}`, 2)
	end
	local function optional_number(field_name: string, default: number): number
		local value = table[field_name]
		if value == nil then
			return default
		end
		return check_number(value, "Camera3d", field_name)
	end
	return make_camera3d(
		make_vec3(
			check_number(position.x, "Vec3", "x"),
			check_number(position.y, "Vec3", "y"),
			check_number(position.z, "Vec3", "z")
		),
		check_number(table.yaw, "Camera3d", "yaw"),
		check_number(table.pitch, "Camera3d", "pitch"),
		optional_number("fovy", DEFAULT_FIELD_OF_VIEW),
		optional_number("znear", DEFAULT_NEAR_PLANE),
		optional_number("zfar", DEFAULT_FAR_PLANE)
	)
end

-- The unit direction the camera looks in.
function Camera3d.forward(camera: Camera3dFields)
	local pitch_cos = math.cos(camera.pitch)
	return make_vec3(
		pitch_cos * math.cos(camera.yaw),
		math.sin(camera.pitch),
		pitch_cos * math.sin(camera.yaw)
	)
end

-- The unit direction to the camera's right. It's level with the ground (it ignores pitch), so
-- moving along it never changes height.
function Camera3d.right(camera: Camera3dFields)
	return make_vec3(-math.sin(camera.yaw), 0, math.cos(camera.yaw))
end

-- Turns the camera to look at `target`. Does nothing if `target` is the camera's position.
function Camera3d.look_at(camera: Camera3dFields, target: Vec3Fields)
	local direction = Vec3.normalized(Vec3.__sub(target, camera.position))
	if direction.x == 0 and direction.y == 0 and direction.z == 0 then
		return
	end
	camera.pitch = math.asin(math.clamp(direction.y, -1, 1))
	camera.yaw = math.atan2(direction.z, direction.x)
end

function Camera3d.__tostring(camera: Camera3dFields)
	local position = camera.position
	return `Camera3d(position = ({position.x}, {position.y}, {position.z}), yaw = {camera.yaw}, pitch = {camera.pitch})`
end

return {
	Vec2 = Vec2,
	Vec3 = Vec3,
	Rect = Rect,
	Color = Color,
	Quat = Quat,
	Camera3d = Camera3d,
}
