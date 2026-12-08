-- The notes that the piano roll shows behind its own (`paw.roll_clips`):
-- the notes of the other parts that sound in the span of the edited
-- clips. The kernel finds them in one call (`paw.api.roll_context`): the
-- parts by `paw.opt.roll_context` and the toggles of the window, the MIDI
-- clips of those parts in the span, and the notes that they play through
-- their stacks. This module turns the option into the choice of the
-- kernel, gives each part its colour, and keeps each context by its key,
-- so a frame with no change makes no notes.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local options = require("paw.options")
local type types = require("paw.types")
local type partial = require("paw.partial")
local type DrawModule = require("paw.draw")
local type GroupsModule = require("paw.groups")

-- What this module reads of `paw`, which paw/init.lua makes. paw/scope.tl
-- names many types: this module declares only what it calls.
local record Scope
  parts: function(): {integer}
  breadcrumb: function(): string
end
local record Paw is partial.Paw
  draw: DrawModule
  groups: GroupsModule
end
local runtime = (_G as {string: Paw}).paw
local opt = options.opt

--- What the roll asks for: `id` names the request, `ask` is what the
--- kernel reads, `active` is the active clip.
local record Request
  id: string
  active: types.Clip
  ask: types.RollContextAsk
end

--- A part near the roll, as `paw.roll_clips.parts` gives it.
local record Part
  id: integer
  name: string
  color: string
  drums: boolean
  on: boolean
end

--- A note behind the roll, in the beats of the roll.
local record Note
  pitch: integer
  start: number
  length: number
  velocity: integer
  clip: integer
  part: integer
  color: string
end

local record M
  type Request = Request
  type Part = Part
  type Note = Note
end

--- The context of one request, as the kernel last gave it.
local record Kept
  key: integer
  parts: {Part}
  notes: {Note}
end

--- How many contexts stay kept: one for each window of the roll, and a
--- few more.
local LIMIT = 16
local kept: {string: Kept} = {}
local kept_count = 0

local function scope(): Scope
  return rawget(runtime as {string: Scope}, "scope")
end

--- The parts of the group of the active clip's part `part`, in the parts
--- `ids`: `paw.opt.roll_context = "group"`.
local function group_parts(part: integer, ids: {integer}): {integer}
  local groups = runtime.groups
  local group = groups.of(part) or (groups.is_group(part) and part) or nil
  local out: {integer} = {}
  if not group then
    return out
  end
  for _, id in ipairs(ids) do
    if id == group or groups.of(id) == group then
      out[#out + 1] = id
    end
  end
  return out
end

--- The choice of the parts that `paw.opt.roll_context` gives: the parts
--- whose notes show (nil: each part), and whether drum parts show.
local function choice(part: integer, among: {integer}): {integer}, boolean
  local option = opt.roll_context
  if option is {string | number} then
    local listed: {integer} = {}
    for _, id in ipairs(option) do
      listed[#listed + 1] = math.tointeger(id)
    end
    return listed, true
  elseif option == "group" then
    return group_parts(part, among or api.part_list()), false
  elseif option == "none" then
    return {}, false
  end
  return nil, false
end

local function by_part(a: types.RollContextToggle, b: types.RollContextToggle): boolean
  return a.part < b.part
end

--- What the roll asks for: the active clip, the ids of the edited clips,
--- the span in song beats, and the toggles of the parts.
function M.request(active: types.Clip, ids: {integer}, from: number, to: number, shown: {integer: boolean}): Request
  local toggles: {types.RollContextToggle} = {}
  for id, on in pairs(shown) do
    toggles[#toggles + 1] = {part = id, on = on}
  end
  table.sort(toggles, by_part)
  local marks: {string} = {}
  for i, t in ipairs(toggles) do
    marks[i] = t.part .. (t.on and "+" or "-")
  end
  local s = scope()
  local among = s and s.parts() or nil
  local only, drums = choice(active.part, among)
  local option = opt.roll_context
  local id = table.concat(
    {
      active.id,
      active.part,
      active.start,
      table.concat(ids, ","),
      from,
      to,
      table.concat(marks, ","),
      option is {string | number} and "[" .. table.concat(option as {string}, ",") .. "]" or tostring(option),
      opt.roll_context_max,
      s and s.breadcrumb() or "",
    },
    "|"
  )
  local ask: types.RollContextAsk = {
    active = active.id,
    edited = ids,
    from = from,
    to = to,
    only = only,
    drums = drums,
    toggles = toggles,
    among = among,
    max = math.tointeger(math.floor(opt.roll_context_max)),
  }
  return {id = id, active = active, ask = ask}
end

--- The colour of the part of the active clip.
local function own_colour(part: integer): string
  local ok, t = pcall(api.part_get, part)
  return ok and runtime.draw.part_colour(t) or nil
end

--- The context that the kernel gave, with the colour of each part.
local function made(req: Request, got: types.RollContext): Kept
  local colours: {integer: string} = {}
  local parts: {Part} = {}
  for _, p in ipairs(got.parts) do
    local c = runtime.draw.colour_of(p.id, p.color, false, p.index)
    colours[p.id] = c
    parts[#parts + 1] = {id = p.id, name = p.name, color = c, drums = p.drums, on = p.on}
  end
  local own = req.active.part
  local notes: {Note} = {}
  for _, n in ipairs(got.notes) do
    if n.part == own and not colours[own] then
      colours[own] = own_colour(own)
    end
    notes[#notes + 1] = {
      pitch = n.pitch,
      start = n.start,
      length = n.length,
      velocity = n.velocity,
      clip = n.clip,
      part = n.part,
      color = colours[n.part],
    }
  end
  return {key = got.key, parts = parts, notes = notes}
end

--- The context of a request: the kept one while its key holds.
local function read(req: Request): Kept
  local old = kept[req.id]
  local got = api.roll_context(req.ask, old and old.key or nil)
  if not got then
    return old
  end
  if not old then
    if kept_count >= LIMIT then
      kept, kept_count = {}, 0
    end
    kept_count = kept_count + 1
  end
  local new = made(req, got)
  kept[req.id] = new
  return new
end

--- The parts near the roll: `{ id, name, color, drums, on }` each.
function M.parts(req: Request): {Part}
  return read(req).parts
end

--- The context notes of a request: `{ pitch, start, length, velocity,
--- clip, part, color }` each.
function M.notes(req: Request): {Note}
  return read(req).notes
end

return M
