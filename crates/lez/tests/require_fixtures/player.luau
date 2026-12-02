-- Uses an alias from .luaurc and a folder module (lib/vector/init.luau).
local vector = require("@lib/vector")
return { speed = vector.length(3, 4) }
