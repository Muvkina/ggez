--!strict
-- lez's value types: Vec2, Vec3, Rect and Color, exposed as `ggez.Vec2` and so on.
--
-- Each type is one table that is both its namespace (`ggez.Vec2.new`) and the metatable of its
-- values (`__index` points back to it), so `vector:length()` and `ggez.Vec2.length(vector)` are
-- the same function. lez's Rust side (`values/value_types.rs`) keeps these tables: bindings only
-- accept tables whose metatable is the matching one, and returned values get it attached. Rust
-- also adds `Color.from_hex` and the named colors, then makes every table read-only.
--
-- Rect and Color methods mirror ggez's `Rect` and `Color` (`crates/ggez/src/graphics/types.rs`).
-- The scripts' view of these types is declared in `lua-api/lez.d.luau`; keep both in sync.

-- The fields of each type, for annotating the functions below.
type Vec2Fields = { x: number, y: number }
type Vec3Fields = { x: number, y: number, z: number }
type RectFields = { x: number, y: number, w: number, h: number }
type ColorFields = { r: number, g: number, b: number, a: number }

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

local function make_vec3(x: number, y: number, z: number)
	return setmetatable({ x = x, y = y, z = z }, Vec3)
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

return {
	Vec2 = Vec2,
	Vec3 = Vec3,
	Rect = Rect,
	Color = Color,
}
