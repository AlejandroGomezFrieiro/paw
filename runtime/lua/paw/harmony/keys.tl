local api = require("paw.api")
local events = require("paw.events")
local command = require("paw.command")
local type types = require("paw.types")
local type TempoModule = require("paw.tempo")

local type Context = command.Context
local type Result = command.Result
local type Change = TempoModule.Change
local type ChangeAsk = TempoModule.ChangeAsk

--- The payload of `key.changed`: the project's key after the change, nil
--- when it has none.
local record KeyChanged
  key: string
end

--- The commands of the song's key and its key changes: `:key`,
--- `:key.remove` and `:key.move`. A key change is a key from a beat on, and
--- the project's key holds before the first one. Each command is one undo
--- step and says what plays on. A command takes the change at the place
--- that it names, never one far from it (`paw.tempo.change_at`).
local record M
  type KeyChanged = KeyChanged
  --- The event `key.changed`: `:key` set or cleared the key of the song.
  changed: events.Event<KeyChanged>
end

M.changed = events.event("key.changed")

local EPS = 1e-6

--- The key changes as `paw.tempo.change_at` reads them.
local function changes(): {Change}
  local out: {Change} = {}
  for _, k in ipairs(paw.harmony.key_changes()) do
    out[#out + 1] = {beat = k.beat, text = k.key}
  end
  return out
end

--- The key that holds just before `beat` by the written key changes, and
--- where it starts: the last change before it, else the project's key from
--- the start. Nil when no key is written there.
local function key_before(beat: number): string, number
  local found, from: string, number
  for _, k in ipairs(paw.harmony.key_changes()) do
    if k.beat < beat - EPS then
      found, from = k.key, k.beat
    end
  end
  if found then
    return found, from
  end
  local key = paw.harmony.project_key()
  return key and paw.harmony.key_name(key), 0
end

--- What plays on after a key change goes: "C major from 1.1.00 goes on".
local function goes_on(beat: number): string
  local key, from = key_before(beat)
  if not key then
    return "no key is written before it"
  end
  return key .. " from " .. paw.tempo.place_text(from) .. " goes on"
end

--- The region with a key that starts at the place, for the words of a
--- refusal: a region's key is no key change, and `:region.set` changes it.
local function region_key_at(place: string): types.Region
  local beat = paw.tempo.place(place)
  local by_beat = place ~= nil and tostring(place):match("^@?%d+%.%d+$") ~= nil
  local from = by_beat and beat or paw.time.bar_floor(beat + 1e-9)
  local to = by_beat and beat + EPS or paw.time.bar_ceil(from + EPS)
  for _, r in ipairs(paw.regions.list()) do
    if r.key and r.beat >= from - EPS and r.beat < to then
      return r
    end
  end
  return nil
end

--- The key change at the place, or an error that says why there is none.
local function change_at(place: string, ask: ChangeAsk): Change
  local c, why = paw.tempo.change_at(changes(), place, ask)
  if c then
    return c
  end
  local r = why:match("^no ") and region_key_at(place)
  if r then
    error(
      string.format(
        "the key %s at %s comes from the region %s: :region.set %s key= removes it",
        r.key,
        paw.tempo.place_text(r.beat),
        r.name,
        r.name
      ),
      0
    )
  end
  error(why, 0)
end

--- The project's key and its changes in words: "key: C major, then A minor
--- from 85.1.00 and C major from 101.1.00". With no key set, the key that
--- paw works in at the start: "no key set, so paw works in C major".
local function summary(): string
  local key = paw.harmony.project_key()
  local list: {string} = {}
  for _, k in ipairs(paw.harmony.key_changes()) do
    list[#list + 1] = k.key .. " from " .. paw.tempo.place_text(k.beat)
  end
  local text = key and ("key: " .. paw.harmony.key_name(key))
    or ("no key set, so paw works in " .. paw.harmony.key(0, true).name)
  if #list == 0 then
    return text
  end
  local last = table.remove(list)
  local tail = #list > 0 and (table.concat(list, ", ") .. " and " .. last) or last
  return text .. ", then " .. tail
end

--- The name of a key as typed, or an error in words.
local function key_of(text: string): string
  local ok, key = pcall(paw.harmony.parse_key, text) as (boolean, string)
  if not ok then
    error((tostring(key):gsub("^.-:%d+: ", "")), 0)
  end
  return paw.harmony.key_name(key)
end

local function words(ctx: Context): {string}
  local out: {string} = {}
  for _, w in ipairs(ctx.args as {string}) do
    out[#out + 1] = tostring(w)
  end
  return out
end

command.define(
  "key",
  function(ctx: Context): Result
    local list = words(ctx)
    local at: string
    if #list >= 2 and list[#list - 1] == "at" then
      at = list[#list]
      list[#list], list[#list - 1] = nil, nil
    end
    local text = table.concat(list, " ")
    if text == "" then
      paw.notify(summary())
      return
    end
    if text == "off" or text == "none" then
      paw.harmony.set_key(nil)
      events.emit(M.changed, {})
      paw.notify("key cleared")
      return
    end
    local name = key_of(text)
    if at then
      local beat = paw.tempo.place(at)
      paw.harmony.set_key(name, beat)
      paw.notify("key: " .. name .. " from " .. paw.tempo.place_text(beat))
      return
    end
    paw.harmony.set_key(name)
    events.emit(M.changed, {key = name})
    paw.notify("key: " .. name)
  end,
  {
    desc = "Show the key and its changes, set the song's key, or write a key change: `key D minor`, `key A minor at 85`, `key off`",
    label = "Set the key",
    complete = function(): {string} return paw.harmony.scale_names() end,
  }
)

command.define(
  "key.remove",
  function(ctx: Context): Result
    local place = ctx.args[1] and tostring(ctx.args[1]) or nil
    local c = change_at(place, {what = "key change", command = ":key.remove", verb = "removes"})
    paw.harmony.remove_key(c.beat)
    paw.notify(
      string.format("removed the key change to %s at %s: %s", c.text, paw.tempo.place_text(c.beat), goes_on(c.beat))
    )
  end,
  {
    desc = "Remove the key change at the cursor or in its bar, or in a bar or at a beat: `key.remove 85`, `key.remove 85.3`",
    label = "Remove a key change",
  }
)

command.define(
  "key.move",
  function(ctx: Context): Result
    local to = ctx.args[1]
    if not to then
      error("key.move: say where to, a bar (17) or a bar and beat (17.3)", 0)
    end
    local place = ctx.args[2] and tostring(ctx.args[2]) or nil
    local ask: ChangeAsk = {what = "key change", command = ":key.move " .. tostring(to), verb = "moves"}
    local c = change_at(place, ask)
    local target = paw.tempo.place(to)
    local list: {types.KeyChange} = {}
    for _, k in ipairs(paw.harmony.key_changes()) do
      if math.abs(k.beat - c.beat) > EPS and math.abs(k.beat - target) > EPS then
        list[#list + 1] = k
      end
    end
    list[#list + 1] = {beat = target, key = c.text}
    api.project_set({key_changes = list} as types.ProjectChanges)
    paw.notify(
      string.format(
        "moved the key change to %s from %s to %s", c.text, paw.tempo.place_text(c.beat), paw.tempo.place_text(target)
      )
    )
  end,
  {
    desc = "Move the key change at the cursor or in its bar (or in a bar, or at a beat) to another place: `key.move 77`, `key.move 77 85`",
    label = "Move a key change",
  }
)

return M
