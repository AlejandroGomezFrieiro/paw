--- The parts whose articulation map is not the one that its file gives
--- now. paw says so in one line when a project opens, `:art.maps` and
--- `:checkhealth articulations` name the same parts, and nothing changes a
--- part.
local type kernel = require("paw.events.kernel")

local record Map
  file: string
  hash: string
end

local record Listed
  id: string
  file: string
  kind: string
end

local record Maps
  list: function(): {Listed}
  load: function(file: string, id?: string): Map, string
  shift: function(map: Map, shift: integer): Map
  origin: function(file: string): string
  hidden: function(file: string): string
  forget: function()
end

local record Arts
  arts: {string: Compiled}
  send: string
  chase: {integer}
  delay: number
  default: string | Compiled
  by_type: {integer: Compiled}
end

local record Compiled where self.out ~= nil
  out: string
  delay: number
end

local record Info
  map: string
  file: string
  hash: string
  shift: integer
  default: string
end

local record Art
  info: function(part: integer): Info
  attr_map: function(part: integer): Arts
  compile: function(map: Map, default: string): Arts
end

local maps = (require as function(string): Maps)("articulations.maps")
local art = (require as function(string): Art)("articulations")

local record M
end

--- The parts that one line of text names, and what the line says of them.
local record Group
  say: string
  parts: {string}
end

--- The file that a new bind reads, and the words for `:art.map`.
local record Target
  file: string
  words: string
end

--- What one look at the parts keeps, so that each map file is read once and
--- each kept place is followed once.
local record Look
  listed: {Listed}
  targets: {string: Target}
  read: {string: Map}
  unread: {string: boolean}
end

local function read(look: Look, file: string): Map
  if not look.read[file] and not look.unread[file] then
    local map = maps.load(file)
    look.read[file] = map
    look.unread[file] = map == nil
  end
  return look.read[file]
end

local function name_of(file: string): string
  return file:match("[^/]+$")
end

local function by_id(look: Look, id: string): string
  for _, listed in ipairs(look.listed) do
    if listed.id == id then
      return listed.file
    end
  end
end

--- The user's map that hides the bundled map `file`, if there is one.
local function hiding(look: Look, file: string): Listed
  for _, listed in ipairs(look.listed) do
    if listed.kind == "user" and name_of(listed.file) == name_of(file) then
      if maps.hidden(listed.file) == file then
        return listed
      end
    end
  end
end

--- The file that a new bind of a part's map reads, and the words that
--- follow `:art.map` for it. A bundled map moves with each version of paw,
--- so the place that the part keeps can hold an old copy: a map of a map
--- folder is found again by its id. A file of its own stays itself.
local function follow(look: Look, info: Info): string, string
  local kept = info.file or ""
  local listed = by_id(look, info.map)
  local tail = "/articulations/" .. info.map .. ".art.toml"
  local in_folder = kept:sub(-#tail) == tail or maps.origin(kept) ~= "beside its library"
  if not in_folder and read(look, kept) then
    return kept, paw.util.tilde(kept)
  end
  local file = listed or (read(look, kept) and kept)
  if not file then
    return nil
  end
  local own = hiding(look, file)
  if own then
    return own.file, own.id
  end
  return file, listed and info.map or paw.util.tilde(file)
end

local function current(look: Look, info: Info): Target
  local key = info.map .. "\n" .. (info.file or "")
  if not look.targets[key] then
    local file, words = follow(look, info)
    look.targets[key] = {file = file, words = words}
  end
  return look.targets[key]
end

local function sends(one: string | Compiled): string
  if one is string then
    return one .. " 0"
  end
  if one is Compiled then
    return one.out .. " " .. tostring(one.delay or 0)
  end
  return ""
end

--- A downgrade map as one text, the same for two maps that send the same.
local function sent(map: Arts): string
  local lines: {string} = {}
  for code, one in pairs(map.arts or {}) do
    lines[#lines + 1] = "a" .. code .. " " .. sends(one)
  end
  for kind, one in pairs(map.by_type or {}) do
    lines[#lines + 1] = "t" .. tostring(kind) .. " " .. sends(one)
  end
  table.sort(lines)
  lines[#lines + 1] = (map.send or "change") .. " " .. table.concat(map.chase or {}, ",")
  lines[#lines + 1] = tostring(map.delay or 0) .. " " .. sends(map.default)
  return table.concat(lines, "\n")
end

--- What a line says of one bound part, or nil when its map is the one that
--- its file gives.
local function finding(look: Look, part: integer, info: Info): string
  local target = current(look, info)
  local file = target.file
  if not file then
    return "no file of the map `" .. info.map .. "` is left, so the part keeps what it has"
  end
  local map = read(look, file)
  if not map then
    return "`" .. paw.util.tilde(file) .. "` does not read"
  end
  if map.hash == info.hash then
    return nil
  end
  local played = info.shift and maps.shift(map, info.shift) or map
  local have = art.attr_map(part)
  if have and sent(have) == sent(art.compile(played, info.default)) then
    return nil
  end
  return "`:art.map " .. target.words .. "`"
end

local function groups(): {Group}
  local look: Look
  local out: {Group} = {}
  local of: {string: Group} = {}
  for _, part in ipairs(paw.api.part_list()) do
    local info = art.info(part)
    if info and info.map then
      look = look or {listed = maps.list(), targets = {}, read = {}, unread = {}}
      local say = finding(look, part, info)
      if say then
        if not of[say] then
          of[say] = {say = say, parts = {}}
          out[#out + 1] = of[say]
        end
        table.insert(of[say].parts, paw.api.part_get(part).name)
      end
    end
  end
  return out
end

--- One entry for each thing to say, as `Bass, Bass 2 (`:art.map bass`)`.
--- Empty when each part has the map of its file.
function M.list(): {string}
  local out: {string} = {}
  for _, group in ipairs(groups()) do
    out[#out + 1] = table.concat(group.parts, ", ") .. " (" .. group.say .. ")"
  end
  return out
end

--- The one line that names each such part, or nil.
function M.line(): string
  local list = M.list()
  if #list == 0 then
    return nil
  end
  return "articulation maps that differ from their files: " .. table.concat(list, "; ")
end

local pending = false

--- Say the line soon: after the other things that an opening says, so that
--- it stays on the screen.
local function tell()
  if pending then
    return
  end
  pending = true
  paw.defer(
    function()
      pending = false
      maps.forget()
      local line = M.line()
      if line then
        paw.notify(line, "warn")
      end
    end,
    200
  )
end

local events = (require as function(string): kernel)("paw.events.kernel")
paw.on(events.project_loaded, function() tell() end)
tell()

return M
