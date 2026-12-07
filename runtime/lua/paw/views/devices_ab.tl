--- A/B in the devices view (paw/views/devices.tl): `\b` bypasses the
--- effects of the chain, keeps the instrument on and keeps the state of
--- each effect, `\a` flips between two
--- variants of the chain, and `:chain.ab.store` and `:chain.ab.clear` keep
--- and forget the other variant.
---
--- The state is in the part's `meta`, under `chain_ab`, so that it is saved
--- with the project, and each change is one undo step with the edits of
--- the devices. With `paw.opt.ab_match`, a change moves the part's volume
--- so that what plays next is as loud as the chain was over the last 3 s,
--- and the next change takes that move back.
---
--- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local util = require("paw.util")
local devices = require("paw.views.devices")
local type types = require("paw.types")

local view = devices.view

--- A variant of a chain: the parameters and the bypass of each device, by
--- the device's id as a string.
local record Variant
  params: {string: {string: number}}
  bypass: {string: boolean}
end

--- What a part's `meta.chain_ab` holds.
local record State
  --- The variant that does not play now.
  other: Variant
  --- True while variant B plays.
  b: boolean
  --- The bypass of each device before `\b`, while `\b` holds the chain.
  held: {string: boolean}
  --- The dB that `\b` and `\a` added to the part's volume. `\a` keeps what
  --- plays as loud as what played before it, so its dB adds up.
  bypass_db: number
  variant_db: number
  --- The loudness in LUFS of the output of each variant (`a`, `b`) when
  --- it played last.
  loudness: {string: number}
end

local record Ab
  --- The words of the chips of the part's A/B state in the header.
  chips: function(part: integer): {string}
  --- The dB that makes the loudness `to` as loud as `from`, both in
  --- LUFS, or nil when either is silent or unknown.
  gain_to_match: function(from: number, to: number): number
  --- The loudness in LUFS that a meter reads for silence, and under it.
  SILENCE: number
end

local part_meta = api.part_get as function(integer, string): types.Meta

local function state_of(part: integer): State
  local ok, meta = pcall(part_meta, part, "meta")
  local s = ok and meta and (meta as {string: State}).chain_ab
  return s or {}
end

--- A part with a stored variant whose level `\a` matches has its
--- loudness measured as each variant plays, also while no devices window
--- shows it: the meter watcher `ab:<part>` (`api.meter_watch_set`).
local function watch_pending(part: integer, s: State)
  local want = s and s.other ~= nil and paw.opt.ab_match == true
  pcall(api.meter_watch_set, "ab:" .. part, want and part or nil)
end

local function watch_all_pending()
  for _, part in ipairs(api.part_list()) do
    watch_pending(part, state_of(part))
  end
end

local kernel = require("paw.events.kernel")
local options = require("paw.options")
local events = require("paw.events")

-- An undo, a redo or another tool changes the meta: the watch follows it.
events.on(
  kernel.part_changed,
  function(e: kernel.PartChange)
    for _, field in ipairs(e.fields or {}) do
      if field == "meta" then
        watch_pending(e.id, state_of(e.id))
      end
    end
  end
)

events.on(kernel.part_removed, function(e: kernel.PartId) watch_pending(e.id, nil) end)

events.on(kernel.part_added, function(e: kernel.PartId) watch_pending(e.id, state_of(e.id)) end)

events.on(kernel.project_loaded, function() watch_all_pending() end)

events.on(
  options.changed,
  function(e: options.Changed)
    if e.name == "ab_match" then
      watch_all_pending()
    end
  end,
  {names = {"ab_match"}}
)

--- Keep `s` in the part's `meta`, or take it away when it holds nothing.
local function keep(part: integer, s: State)
  local meta = util.copy(part_meta(part, "meta") or {}) as {string: State}
  local empty = not (s.other or s.b or s.held or s.bypass_db or s.variant_db)
  meta.chain_ab = (not empty) and s or nil
  api.part_set(part, {meta = meta as types.Meta})
  watch_pending(part, s)
end

--- The loudness in LUFS that a meter reads for silence, and under it.
local SILENCE = -70

local function meters_of(part: integer): types.ChainMeters
  local ok, meters = pcall(paw.chain.meters, {part = part}) as (boolean, types.ChainMeters)
  return ok and meters or nil
end

--- The dB that makes the loudness `to` as loud as `from`, both in LUFS,
--- or nil when either is silent or unknown.
local function gain_to_match(from: number, to: number): number
  if not (from and to and from > SILENCE and to > SILENCE) then
    return nil
  end
  return from - to
end

--- `gain_to_match`, or nil when `paw.opt.ab_match` is off.
local function match_db(from: number, to: number): number
  return paw.opt.ab_match and gain_to_match(from, to) or nil
end

local function is_instrument(id: integer): boolean
  local info = api.device_find({kind = api.device_get(id).kind})
  return info ~= nil and info.category == "instrument"
end

--- Move the volume of `part` by `db`.
local function move_volume(part: integer, db: number)
  if db and db ~= 0 then
    local volume = api.part_get(part).volume or 0
    api.part_set(part, {volume = util.clamp(volume + db, -120, 24)})
  end
end

--- " (level matched, +2.5 dB)" for a move of the volume, or "", with the
--- device it matched to when there is a choice.
local function matched(db: number, to?: string): string
  local against = to and (" to " .. to) or ""
  return db and string.format(" (level matched%s, %+.1f dB)", against, db) or ""
end

local function devices_of(part: integer): {integer}
  return api.part_get(part).devices
end

--- `\b`: bypass the effects of the chain and keep the state of each one;
--- again, each effect as it was. An instrument stays on, and so does an
--- effect before the first instrument (it plays on the notes): what plays
--- is the instrument alone, and the level match is against the output of
--- the last instrument. The
--- kept states count only while each effect is still bypassed: after a
--- change by hand, `\b` bypasses the effects again.
local function toggle_bypass()
  local part = view:part_id()
  if not part then
    return paw.notify("no part here", "warn")
  end
  local s = state_of(part)
  local list = devices_of(part)
  local effects: {integer} = {}
  local instrument: integer
  local instruments = 0
  for _, id in ipairs(list) do
    if is_instrument(id) then
      instrument, instruments = id, instruments + 1
    end
  end
  local after = instruments == 0
  for _, id in ipairs(list) do
    if is_instrument(id) then
      after = true
    elseif after then
      effects[#effects + 1] = id
    end
  end
  if #effects == 0 then
    return paw.notify("the part has no effect to bypass", "warn")
  end
  local still = s.held ~= nil
  for _, id in ipairs(effects) do
    still = still and api.device_get(id).bypass == true
  end
  if still then
    for _, id in ipairs(effects) do
      local was = s.held[tostring(id)]
      if was ~= nil then
        api.device_set(id, {bypass = was})
      end
    end
    move_volume(part, s.bypass_db and -s.bypass_db)
    s.held, s.bypass_db = nil, nil
    keep(part, s)
    return paw.notify("the effects play again, each one as it was")
  end
  local meters = meters_of(part)
  local db: number
  if meters then
    local source = instrument and meters.loudness[instrument] or meters.loudness_in
    db = match_db(meters.loudness_out, source)
  end
  s.held = {}
  for _, id in ipairs(effects) do
    s.held[tostring(id)] = api.device_get(id).bypass or false
    api.device_set(id, {bypass = true})
  end
  move_volume(part, db)
  s.bypass_db = db
  keep(part, s)
  local what = instrument and "bypassed the effects, the instrument plays" or "bypassed the effects"
  local source = db and instruments > 1 and api.device_get(instrument).name or nil
  paw.notify(what .. matched(db, source) .. ": `\\b` again brings them back")
end

local function variant_now(part: integer): Variant
  local v: Variant = {params = {}, bypass = {}}
  for _, id in ipairs(devices_of(part)) do
    local d = api.device_get(id)
    v.params[tostring(id)] = util.copy(d.params) as {string: number}
    v.bypass[tostring(id)] = d.bypass or false
  end
  return v
end

local function name(b: boolean): string
  return b and "B" or "A"
end

--- `:chain.ab.store`: keep the chain as it is now as the other variant.
local function store()
  local part = view:part_id()
  if not part then
    return paw.notify("no part here", "warn")
  end
  local s = state_of(part)
  s.other = variant_now(part)
  keep(part, s)
  paw.notify(string.format("stored the chain as variant %s: `\\a` flips", name(not s.b)))
end

--- `:chain.ab.clear`: forget the other variant, and what `\a` did to the volume.
local function clear()
  local part = view:part_id()
  local s = part and state_of(part)
  if not (s and s.other) then
    return paw.notify("no variant to forget", "warn")
  end
  move_volume(part, s.variant_db and -s.variant_db)
  s.other, s.b, s.variant_db, s.loudness = nil, nil, nil, nil
  keep(part, s)
  paw.notify("forgot the other variant: the chain plays as it is")
end

--- `\a`: flip to the other variant.
local function flip()
  local part = view:part_id()
  local s = part and state_of(part)
  if not (s and s.other) then
    return paw.notify("no variant stored: `:chain.ab.store` stores this chain as the other one", "warn")
  end
  local other = s.other
  s.other = variant_now(part)
  for key, params in pairs(other.params) do
    local id = math.tointeger(tonumber(key))
    if id and pcall(api.device_get, id) then
      for param, value in pairs(params) do
        api.device_set_param(id, param, value)
      end
      api.device_set(id, {bypass = other.bypass[key]})
    end
  end
  local meters = meters_of(part)
  local output = meters and meters.loudness_out or SILENCE
  local left, playing = name(s.b):lower(), name(not s.b):lower()
  s.loudness = s.loudness or {}
  s.loudness[left] = output > SILENCE and output or s.loudness[left]
  s.b = not s.b or nil
  local before = s.variant_db or 0
  local step = match_db(output, s.loudness[playing])
  local after = paw.opt.ab_match and before + (step or 0) or 0
  move_volume(part, after - before)
  s.variant_db = after ~= 0 and after or nil
  keep(part, s)
  paw.notify("variant " .. name(s.b) .. " plays" .. matched(step and after))
end

local function map(lhs: string, fn: function(), desc: string)
  paw.keymap.set(lhs, fn, {view = "devices", desc = desc})
end

map(
  "<localleader>b",
  toggle_bypass,
  "Bypass the effects of the chain, keep the instrument and the state of each effect; again: back"
)
map("<localleader>a", flip, "Flip between the two variants of the chain")
paw.command("chain.ab.store", store, {desc = "Store the chain of the part as the other variant, which `\\a` flips to"})
paw.command("chain.ab.clear", clear, {desc = "Forget the other variant of the chain of the part"})

local M: Ab = {gain_to_match = gain_to_match, SILENCE = SILENCE}

function M.chips(part: integer): {string}
  return state_of(part).b and {"B"} or {}
end

return M
