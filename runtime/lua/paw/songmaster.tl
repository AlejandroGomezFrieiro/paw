--- The master part of the song, found by the project and not by an id: a
--- project file can give the master any id.
local api = require("paw.api")

local M = {}

local project_integer = api.project_get as function(string): integer

--- The id of the master part of the song.
function M.id(): integer
  return project_integer("master")
end

--- True if `part` is the master part of the song.
function M.is(part: integer): boolean
  return part ~= nil and part == project_integer("master")
end

return M
