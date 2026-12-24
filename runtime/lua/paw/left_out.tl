local api = require("paw.api")
local objects = require("paw.objects")
local type types = require("paw.types")

--- The parts that the open project is without, because their files cannot
--- be read (`:recover` opened the rest). A save keeps their files.
local record M
  names: function(parts: {types.LeftOut}): string
  notice: function(): string
  saved: function(path: string, note?: string): string
  save: function(path?: string, over?: boolean): string, string
end

--- The names of `parts`, for a message: `Cellos`, `Cellos and Horns`, or
--- `5 parts`.
function M.names(parts: {types.LeftOut}): string
  if #parts > 2 then
    return #parts .. " parts"
  end
  return parts[1].name .. (parts[2] and " and " .. parts[2].name or "")
end

--- What a view of the song shows while a part is left out, or nil.
function M.notice(): string
  local parts = api.project_left_out()
  if #parts == 0 then
    return nil
  end
  return string.format("%s %s left out: `:checkhealth parts` tells why", M.names(parts), #parts == 1 and "is" or "are")
end

--- The message of a save of the open project to `path`. `note` tells how
--- the save went when it is not only a save. The parts that are left out come
--- before the path, which a narrow screen cuts.
function M.saved(path: string, note?: string): string
  local parts = api.project_left_out()
  local without = #parts > 0 and " without " .. M.names(parts) or ""
  if note then
    return note .. without .. ": " .. path
  end
  return "saved" .. without .. (#parts > 0 and ": " or " ") .. path
end

--- Save the project as `paw.project.write` does. Gives the message of the
--- save, and the path saved. The message names the parts that are left out:
--- a save under another name does not have them.
function M.save(path?: string, over?: boolean): string, string
  local before = api.project_left_out()
  local saved, note = objects.project.write(path, over)
  if #before == 0 or #api.project_left_out() > 0 then
    return M.saved(saved, note), saved
  end
  return string.format("%s without %s, which only the project before has: %s", note or "saved", M.names(before), saved),
    saved
end

return M
