-- What is wrong with the notes of a part that has a map, as diagnostics
-- (`paw.diagnostic`, namespace "articulations"), each with its fixes:
-- notes the instrument cannot play (outside its range, or the range of
-- their articulation), notes on keyswitch rows, articulations the map does
-- not have (played by M2-123's fallback), and chords of two articulations
-- that keyswitches cannot tell apart. A part with no map is checked too
-- when its instrument tells its range (a map that names its plugin, or a
-- device that describes itself): its notes outside the range, and an
-- instrument that makes no sound. On each part, the notes that the
-- instrument says it does not sound: no region for the key, or a gap in its
-- round robin.
local api = paw.api
local music = paw.music
local art = require("articulations")
local maps = require("articulations.maps")
local silent = require("articulations.silent")
local m2 = art.m2

local M = { namespace = "articulations" }

local function inside(range, pitch) return pitch >= range[1] and pitch <= range[2] end

local function range_text(r) return music.name(r[1]) .. "–" .. music.name(r[2]) end

--- Whether a map tells its instrument by keyswitch notes.
local function keyswitched(map)
  for _, a in ipairs(map.arts) do
    for _, e in ipairs(a.events) do
      if e.type == "note" or e.type == "hold" then return true end
    end
  end
  return false
end

local instruments = {}

local function described(device)
  local ok, answer = pcall(api.device_call, device.id, "describe")
  local d = ok and type(answer) == "string" and paw.json.decode(answer)
  if type(d) ~= "table" then return nil end
  local range = type(d.range) == "table" and d.range[1] and { d.range[1], d.range[2] } or nil
  if not range and not d.silent then return nil end
  local name = (d.name and d.name ~= "") and d.name or device.name
  local keys = {}
  for _, k in ipairs(type(d.keyswitches) == "table" and d.keyswitches or {}) do
    if type(k) == "table" and type(k.pitch) == "number" then keys[k.pitch] = k.name or true end
  end
  return { name = name, range = range, silent = d.silent, keys = keys }
end

--- What a device (as `api.device_get` gives it) tells of its instrument,
--- `{ name, range, silent, map, keys }`, or nil: the `range` of a map whose
--- `match` names the plugin (with the map, for its keyswitches), else
--- what a running device that describes itself says. paw moves no note
--- into the range: the check only tells.
function M.instrument_of(device)
  for _, f in ipairs(maps.list()) do
    local map = maps.load(f.file, f.id)
    for _, entry in ipairs(map and map.range and map.match or {}) do
      if maps.plugin_matches(entry, device) then return { name = map.name, range = map.range, map = map } end
    end
  end
  if device.status == nil or device.status == "running" then return described(device) end
end

--- What each device says of its instrument (`instrument_of`), by device
--- id, or false when it says nothing. Asked once for each device, because
--- a check runs after each edit.
local function instrument_of_device(id)
  if instruments[id] == nil then
    local ok, device = pcall(api.device_get, id)
    instruments[id] = ok and M.instrument_of(device) or false
  end
  return instruments[id] or nil
end

--- What the first device of a part that tells of its instrument tells
--- (`instrument_of`), or nil.
function M.instrument(part)
  local ok, devices = pcall(api.part_get, part, "devices")
  for _, id in ipairs(ok and devices or {}) do
    local found = instrument_of_device(id)
    if found then return found end
  end
end

paw.harmony.compasses:put("articulations", function(part)
  local map = art.map_of(part)
  local instrument = not (map and map.range) and M.instrument(part)
  local range = map and map.range or instrument and instrument.range
  return range and { range[1], range[2], silent = silent.keys(part) } or nil
end)

--- What the instrument of a part tells of `notes` that it does not sound
--- (`silent.of`), by place. A note goes with its attribute only when the
--- instrument gets it: a map sends most articulations in another way.
function M.silent_of(part, notes)
  local map = art.map_of(part)
  return silent.of(part, notes, function(note)
    local attr = art.attr_of(note)
    local plays = map and attr and art.resolve(map, attr)
    local sent = plays and (plays.send or plays.out) or ""
    return (not map or sent:find("%f[%w]attr%f[%W]")) and attr or nil
  end)
end

--- What `told` says of a note of `pitch`, in words.
function M.silent_text(pitch, told) return music.name(pitch) .. " " .. told.why end

--- Add to `out` a note that the instrument of `part` does not sound, when
--- no rule before it names the note.
local function add_silent(out, part, notes)
  local named = {}
  for _, d in ipairs(out) do
    for _, place in ipairs(d.notes or {}) do
      named[place] = true
    end
  end
  local told = M.silent_of(part, notes)
  for place, note in ipairs(notes) do
    local found = told[place]
    if found and found.silent ~= "switch" and not named[place] then
      local always = found.silent == "always"
      out[#out + 1] = {
        notes = { place },
        severity = "warning",
        rule = always and "silent-key" or "round-robin-gap",
        message = M.silent_text(note.pitch, found)
          .. (always and ": it does not sound" or ": not each of its notes sounds"),
      }
    end
  end
  return out
end

for _, pattern in ipairs({
  "device.added",
  "device.removed",
  "device.ready",
  "device.stopped",
  "device.state_applied",
  "sampler.loaded",
  "project.loaded",
}) do
  paw.on(pattern, function()
    instruments = {}
    silent.forget()
    paw.emit("harmony.compass_changed", {})
  end)
end

--- A note outside `range`, with the fix that moves it into it by octaves.
local function out_of_range(place, pitch, range, name, as)
  local fixes = {}
  for _, step in ipairs({ 12, -12, 24, -24 }) do
    if inside(range, pitch + step) and #fixes == 0 then
      fixes[1] = {
        title = "Move it an octave " .. (step > 0 and "up" or "down") .. (math.abs(step) == 24 and " twice" or ""),
        edits = { { note = place, pitch = pitch + step } },
      }
    end
  end
  return {
    notes = { place },
    severity = "warning",
    rule = "out-of-range",
    fixes = fixes,
    message = string.format(
      "%s is outside what %s plays%s (%s)",
      music.name(pitch),
      name,
      as and (" as " .. as) or "",
      range_text(range)
    ),
  }
end

--- The diagnostics of `notes` (`{ pitch }`, by place) on a part with no
--- map, from what its `instrument` tells (`instrument_of`). A keyswitch
--- of the plugin's map, or of the instrument that describes itself
--- (`keys`), is no problem. A note in its keyswitch zone that
--- is no keyswitch does nothing.
function M.of_instrument(notes, instrument)
  local out = {}
  if instrument.silent then
    out[1] = {
      severity = "error",
      rule = "silent",
      message = instrument.name .. " makes no sound: " .. instrument.silent,
    }
  end
  local map = instrument.map
  local keys = map and require("articulations.roll").keyswitch_keys(map) or instrument.keys or {}
  for place, n in ipairs(instrument.range and notes or {}) do
    local keyswitch = keys[n.pitch] ~= nil
    if not keyswitch and map and map.keyswitches and inside(map.keyswitches, n.pitch) then
      out[#out + 1] = {
        notes = { place },
        severity = "warning",
        rule = "keyswitch-row",
        message = music.name(n.pitch)
          .. " is in the keyswitch zone of "
          .. map.name
          .. ", and it is no keyswitch: it does not sound",
      }
    elseif not keyswitch and not inside(instrument.range, n.pitch) then
      out[#out + 1] = out_of_range(place, n.pitch, instrument.range, instrument.name)
    end
  end
  return out
end

--- The diagnostics of one clip, and its notes.
function M.of_clip(clip_id)
  local c = api.clip_get(clip_id)
  if c.kind ~= "midi" then return {} end
  local map = art.map_of(c.part)
  local instrument = M.instrument(c.part)
  if not map then
    local notes = api.clip_notes(clip_id)
    local out = instrument and M.of_instrument(notes, instrument) or {}
    return instrument and instrument.silent and out or add_silent(out, c.part, notes), notes
  end
  local keys = require("articulations.roll").keyswitch_keys(map)
  local out = {}
  local notes = api.clip_notes(clip_id)
  local by_start = {}
  for place, n in ipairs(notes) do
    local attr = art.attr_of(n)
    local a, exact = art.resolve(map, attr)
    if not attr then
      a, exact = art.default_of(c.part, map), true
    end
    local ks = keys[n.pitch]
    if ks or (map.keyswitches and inside(map.keyswitches, n.pitch)) then
      out[#out + 1] = {
        notes = { place },
        severity = "warning",
        rule = "keyswitch-row",
        message = music.name(n.pitch)
          .. " is a keyswitch row"
          .. (ks and (" (" .. ks.name .. ")") or "")
          .. ": it switches the instrument, it does not sound",
        fixes = {
          {
            title = "Make the keyswitches of the clip the articulation of the notes after them",
            apply = function() require("articulations.commands").from_keyswitches(clip_id) end,
          },
        },
      }
    else
      local range = a and a.range or map.range or (instrument and instrument.range)
      if range and not inside(range, n.pitch) then
        out[#out + 1] = out_of_range(place, n.pitch, range, map.name, a and a.range and a.name)
      end
    end
    if attr and not exact then
      local fixes = {}
      if a then
        fixes[#fixes + 1] = {
          title = "Make it " .. a.name .. " (" .. a.code .. ")",
          apply = function() art.set({ { clip = clip_id, place = place } }, { attr = a.attr }) end,
        }
      end
      fixes[#fixes + 1] = {
        title = "Take the articulation away",
        apply = function() art.set({ { clip = clip_id, place = place } }, false) end,
      }
      out[#out + 1] = {
        notes = { place },
        severity = "info",
        rule = "unknown-articulation",
        fixes = fixes,
        message = m2.describe(attr)
          .. " is not in "
          .. map.name
          .. (a and (": it plays as " .. a.name .. " (" .. a.code .. ")") or ": it plays as the instrument decides"),
      }
    end
    if not ks then
      local key = string.format("%.6f", n.start)
      by_start[key] = by_start[key] or {}
      table.insert(by_start[key], { place = place, art = a })
    end
  end
  if not (instrument and instrument.silent) then
    add_silent(out, c.part, notes)
  else
    table.insert(out, 1, {
      severity = "error",
      rule = "silent",
      message = instrument.name .. " makes no sound: " .. instrument.silent,
    })
  end
  if keyswitched(map) then
    for _, chord in pairs(by_start) do
      local first = chord[1].art
      for i = 2, #chord do
        if chord[i].art ~= first then
          local places = {}
          for k, x in ipairs(chord) do
            places[k] = x.place
          end
          out[#out + 1] = {
            notes = places,
            severity = "warning",
            rule = "mixed-chord",
            message = "a chord of two articulations: keyswitches cannot play both at once, the last switched wins",
          }
          break
        end
      end
    end
  end
  return out, notes
end

local untold = {}
paw.on("project.loaded", function()
  untold = {}
  for _, part in ipairs(api.part_list()) do
    untold[part] = true
  end
end)

--- Tell, once for each part of the project that opened, the notes that do
--- not sound: outside the range of its instrument, on its keyswitch rows,
--- or on keys that the instrument has no sound for.
local function tell_first(checked, found)
  for _, part in ipairs(checked) do
    if untold[part] then
      untold[part] = nil
      local rules = found[part] or {}
      local mute = rules["silent-key"] or 0
      local outside = (rules["out-of-range"] or 0) + (rules["keyswitch-row"] or 0) + mute
      if outside > 0 then
        local map = art.map_of(part)
        local instrument = M.instrument(part)
        paw.notify(
          string.format(
            mute > 0 and "%s: %d %s not sound on %s: :art.check lists %s"
              or "%s: %d %s outside what %s plays: :art.check lists %s",
            api.part_get(part, "name"),
            outside,
            mute > 0 and (outside == 1 and "note does" or "notes do") or (outside == 1 and "note is" or "notes are"),
            map and map.name or instrument and instrument.name or "its instrument",
            outside == 1 and "it" or "them"
          ),
          "warn"
        )
      end
    end
  end
end

local pending = false

--- Check every MIDI clip of the parts that have a map, soon (once for many edits).
function M.schedule()
  if pending then return end
  pending = true
  paw.defer(function()
    pending = false
    tell_first(M.check())
  end, 150)
end

--- What was said about each clip (`text_of`), to take it back, and to say
--- it again only when it changed.
local published = {}
paw.on("project.loaded", function() published = {} end)

--- The diagnostics of a clip as one text, with the id and the time of each
--- of the `notes` that they name: a diagnostic keeps both.
local function text_of(list, notes)
  local each = {}
  for _, d in ipairs(list) do
    each[#each + 1] = d.rule .. " " .. d.message
    for _, place in ipairs(d.notes or {}) do
      local note = notes[place]
      each[#each + 1] = table.concat({ place, note.id, note.start, note.length }, " ")
    end
  end
  return table.concat(each, "\n")
end

--- Check every MIDI clip of the parts that have a map, or whose
--- instrument tells its range or its silent notes, now. Returns the parts checked and, by
--- part, the count of what was found by rule.
function M.check()
  local now = {}
  local checked, found = {}, {}
  for _, part in ipairs(api.part_list()) do
    local info = art.info(part)
    if (info and info.map) or M.instrument(part) or silent.tells(part) then
      checked[#checked + 1] = part
      for _, c in ipairs(api.clip_list(part)) do
        if c.kind == "midi" then
          local ok, list, notes = pcall(M.of_clip, c.id)
          if ok and #list > 0 then
            now[c.id] = text_of(list, notes)
            found[part] = found[part] or {}
            for _, d in ipairs(list) do
              found[part][d.rule] = (found[part][d.rule] or 0) + 1
            end
            if published[c.id] ~= now[c.id] then paw.diagnostic.set(M.namespace, c.id, list) end
          end
        end
      end
    end
  end
  for id in pairs(published) do
    if not now[id] then paw.diagnostic.set(M.namespace, id, {}) end
  end
  published = now
  return checked, found
end

--- What `:art.check` says when it ends.
function M.summary(checked, found)
  local entries, parts = 0, 0
  for _, rules in pairs(found) do
    parts = parts + 1
    for _, count in pairs(rules) do
      entries = entries + count
    end
  end
  local of = #checked == 1 and "1 part" or (#checked .. " parts")
  if entries == 0 then return "art.check: nothing to fix in " .. of end
  return string.format(
    "art.check: %d %s in %d of %s in the quickfix list: ]q goes to the next",
    entries,
    entries == 1 and "thing" or "things",
    parts,
    of
  )
end

-- Check again after each change of the notes or the maps. Undo and redo
-- need no handler of their own: the changes that they put back come as
-- these events too, with `restored = true`.
for _, pattern in ipairs({
  "clip.*",
  "part.*",
  "project.loaded",
  "articulations.bound",
  "device.ready",
  "sampler.loaded",
}) do
  paw.on(pattern, function() M.schedule() end)
end

-- A Lua device is not asked while the song plays: its notes wait for the end.
paw.on("transport.stop", function()
  if silent.take_waiting() then M.schedule() end
end)

paw.command("art.check", function()
  local checked, found = M.check()
  paw.diagnostic.setqflist({ namespace = M.namespace })
  local waits = silent.waits() and "; stop the song to ask the instruments in Lua for their silent keys too" or ""
  paw.notify(M.summary(checked, found) .. waits, next(found) and "warn" or "info")
end, {
  desc = "List the notes that do not sound or play wrong in the quickfix list: outside the range, on a key with no sound or on a keyswitch, or with an articulation that the map lacks",
})

return M
