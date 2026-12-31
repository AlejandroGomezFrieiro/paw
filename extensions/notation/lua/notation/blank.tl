--- The staff of a part that has no clip yet. The score shows it, the cursor
--- goes over it, and the first edit on it makes its clip. Until then a blank
--- clip stands for it: it reads as a MIDI clip with no notes that is as long
--- as the score, and the project does not have it. Its id is below 0.
---
---   blank.of(part)     the id of the blank clip of a part
---   blank.open(id)     the clip of an id, blank or not; nil when it is gone
---   blank.get(id)      what `paw.api.clip_get` gives for it
---   blank.make(clip)   the clip itself, made now when it was blank

local type types = require("paw.types")
local kernel = require("paw.events.kernel")
local api = paw.api
local edit_count = api.project_get as function(key: string): integer

local record M
  make: function(clip: paw.Clip): paw.Clip
end

--- The bars of a score that has no music yet.
local bars = paw.option.define("score_bars", 32, {min = 1, max = 2000})

--- The clips that were made of blank ones, by part, and their parts. After
--- an undo the staff is blank again, and a redo shows the same clip.
local made: {integer: integer} = {}
local part_of: {integer: integer} = {}
local function there(id: integer): boolean
  return (pcall(api.clip_get, id))
end

local function has_part(id: integer): boolean
  return (pcall(api.part_get, id))
end

function M.of(part: integer): integer
  return -part
end

--- The length that the MIDI clips give the score, and the count of edits
--- of the project when it was read.
local length: number
local edits = -1

--- The ids that `now_id` was asked for since the last edit, 0 for none now:
--- a score asks for each of them many times a key.
local asked: {integer: integer} = {}
local asked_at = -1
paw.on(kernel.project_loaded, function() made, part_of, edits, asked_at = {}, {}, -1, -1 end)

--- How long a blank clip is, in beats: to the end of the music.
function M.length(): number
  local now = edit_count("edits")
  if now ~= edits then
    edits, length = now, 0
    for _, part in ipairs(api.part_list()) do
      for _, c in ipairs(api.clip_list(part)) do
        if c.kind == "midi" then
          length = math.max(length, c.start + c.length)
        end
      end
    end
  end
  return length > 0 and length or paw.time.bar_start(bars:get() + 1)
end

--- The id that the clip of `id` has now. A blank clip that was made has the
--- id of a clip, and that clip has its blank id again after an undo.
local function find_now(id: integer): integer
  if id < 0 then
    local clip = made[-id]
    if clip and there(clip) then
      return clip
    end
    return has_part(-id) and id or nil
  end
  if there(id) then
    return id
  end
  return part_of[id] and find_now(-part_of[id]) or nil
end

local function now_id(id: integer): integer
  local now = edit_count("edits")
  if now ~= asked_at then
    asked, asked_at = {}, now
  end
  local kept = asked[id]
  if not kept then
    kept = find_now(id) or 0
    asked[id] = kept
  end
  return kept ~= 0 and kept or nil
end

--- What the kernel gives for a clip, and the same fields for a blank one.
function M.get(id: integer): types.Clip
  local now = now_id(id) or id
  if now > 0 then
    return api.clip_get(now)
  end
  return {
    id = now,
    part = -now,
    name = api.part_get(-now).name,
    kind = "midi",
    start = 0,
    length = M.length(),
    note_count = 0,
    control_count = 0,
  } as types.Clip
end

--- The notes of a clip, to read.
function M.notes(id: integer): {types.Note}
  local now = now_id(id) or id
  return now > 0 and api.clip_notes(now) or {}
end

--- A blank clip as a handle: it answers what a `paw.Clip` answers, and the
--- first field that is set makes the clip.
local record Handle
  id: integer
  get: function(self: Handle): types.Clip
  part: function(self: Handle): paw.Part
  notes: function(self: Handle): {types.Note}, {integer}
  controls: function(self: Handle): {types.Control}
  exists: function(self: Handle): boolean
end

local methods: Handle = {
  get = function(self: Handle): types.Clip return M.get(self.id) end,
  part = function(self: Handle): paw.Part return paw.part(M.get(self.id).part) end,
  notes = function(): {types.Note}, {integer} return {}, {} end,
  controls = function(): {types.Control} return {} end,
  exists = function(): boolean return false end,
}

--- The value of a field of a clip.
local record Value
end

local handle_mt: metatable<Handle> = {
  __index = function(self: Handle, key: string): Value
    local method = (methods as {string: Value})[key]
    if method then
      return method
    end
    return (M.get(rawget(self as {string: integer}, "id")) as {string: Value})[key]
  end,
  __newindex = function(self: Handle, key: string, value: Value)
    local clip = M.make(self as paw.Clip) as {string: Value}
    clip[key] = value
  end,
}

--- The clip of an id as a handle: a blank one, or a `paw.Clip`. Nil when
--- neither the clip nor its part is there.
function M.open(id: integer): paw.Clip
  local now = id and now_id(id)
  if not now then
    return nil
  end
  if now > 0 then
    return paw.clip(now)
  end
  return setmetatable({id = now} as Handle, handle_mt) as paw.Clip
end

--- The clip to write in: a blank one is made now, as long as the score.
function M.make(clip: paw.Clip): paw.Clip
  local id = now_id(clip.id)
  if not id or id > 0 then
    return id and paw.clip(id) or clip
  end
  local c = M.get(id)
  local new = api.clip_add(c.part, {start = c.start, length = c.length, name = c.name})
  made[c.part], part_of[new] = new, c.part
  return paw.clip(new)
end

return M
