--- The keys of a rack template: the parts that its devices listen to.
--- A device line of a template names its key in a comment at its end,
--- `compressor ratio=4 -- key Kick`, so that the text stays a chain of
--- inserts that `paw chain test` checks. When paw makes a rack, it fills
--- each key with a part of the song: the one that the caller chose, else
--- the part with that name, else the one part whose name holds it.
local api = require("paw.api")
local type types = require("paw.types")

local record M
  --- A key of a template and the part that fills it: nil when none does.
  --- `why` says how paw found the part, for the form and the message.
  record Key
    name: string
    part: integer
    why: string
  end
  --- A device line of a template that names a key: the place of the device
  --- among the devices of the text, from 1, and the name of the key.
  record Wanted
    device: integer
    name: string
  end
  --- The field of the meta of a device that keeps the name of its key
  --- when no part filled it, so that a diagnostic can say what to set.
  META: string
end

--- The comment that names the key of a device line.
local KEY_COMMENT = "%-%-%s*key%s+(.-)%s*$"

--- True when a line whose first word is `word` is a node line of a
--- device: not a branch, a split, `mods` or `checks`.
local function device_line(word: string, splits: {string: boolean}): boolean
  return word ~= nil and not splits[word] and word ~= "mods" and word ~= "checks" and word ~= "|"
end

--- The kinds of split, and `rack`.
local function split_kinds(): {string: boolean}
  local out: {string: boolean} = {rack = true}
  for _, kind in ipairs(api.chain_kinds()) do
    out[kind] = true
  end
  return out
end

--- Each device line of `body` (the lines of the inserts of a rack
--- template) that names a key, the names of the keys in their order, each
--- once, and the count of devices.
function M.wanted(body: {string}): {M.Wanted}, {string}, integer
  local splits = split_kinds()
  local list: {M.Wanted} = {}
  local names: {string} = {}
  local seen: {string: boolean} = {}
  local devices = 0
  local mods_indent: integer
  for _, line in ipairs(body) do
    local indent, word = line:match("^(%s*)(%S+)")
    local depth = indent and #indent or 0
    if mods_indent and depth <= mods_indent then
      mods_indent = nil
    end
    if word == "mods" then
      mods_indent = depth
    elseif not mods_indent and device_line(word, splits) then
      devices = devices + 1
      local name = line:match(KEY_COMMENT)
      if name and name ~= "" then
        list[#list + 1] = {device = devices, name = name}
        if not seen[name] then
          seen[name] = true
          names[#names + 1] = name
        end
      end
    end
  end
  return list, names, devices
end

--- The count of devices of the lines `body`.
function M.count(body: {string}): integer
  local _, _, devices = M.wanted(body)
  return devices
end

--- The line `line` of a device with the key comment of the part `name`.
function M.with_key(line: string, name: string): string
  return line .. " -- key " .. name
end

--- The parts that can fill a key: each part of the song.
local function parts(): {integer}
  return api.part_list({all = true})
end

--- The part that fills the key `name` when the caller chose none: the
--- part of that name (in any case), else the one part whose name holds it.
--- Nil when no part, or more than one, has it. The second result says how.
function M.guess(name: string): integer, string
  local want = name:lower()
  local holds: integer
  local count = 0
  for _, id in ipairs(parts()) do
    local part = api.part_get(id).name:lower()
    if part == want then
      return id, "a part named " .. name
    elseif part:find(want, 1, true) then
      holds, count = id, count + 1
    end
  end
  if count == 1 then
    return holds, "a part named *" .. want .. "*"
  end
  return nil, count > 1 and "more than one part holds the name" or "no part of that name"
end

--- The part named `name` (the whole name, in any case), or nil.
function M.part_named(name: string): integer
  for _, id in ipairs(parts()) do
    if api.part_get(id).name:lower() == name:lower() then
      return id
    end
  end
  return nil
end

--- The keys `names` filled: from `chosen` (a part name, or an empty text
--- for no part) where it names the key, else guessed. A key never takes
--- the part `own` that the rack goes on, because a device cannot listen to
--- its own part.
function M.fill(names: {string}, chosen?: {string: string}, own?: integer): {M.Key}
  local out: {M.Key} = {}
  for i, name in ipairs(names) do
    local given = chosen and chosen[name]
    local key: M.Key
    if given == "" then
      key = {name = name, why = "left empty"}
    elseif given then
      local part = M.part_named(given)
      key = {name = name, part = part, why = part and "chosen" or ("no part named " .. given)}
    else
      local part, why = M.guess(name)
      key = {name = name, part = part, why = why}
    end
    if own and key.part == own then
      key.part, key.why = nil, "the rack's own part"
    end
    out[i] = key
  end
  return out
end

--- The devices of the split `split`, in the order of the signal.
function M.devices_of(split: types.ChainSplit): {integer}
  local out: {integer} = {}
  local function walk(s: types.ChainSplit)
    for _, b in ipairs(s.branches) do
      for _, n in ipairs(b.nodes) do
        if n.split then
          walk(n.split)
        elseif n.device then
          out[#out + 1] = n.device
        end
      end
    end
  end
  walk(split)
  return out
end

M.META = "rack_key"

--- Give each device of `devices` that `wanted` names the part of its key,
--- or note the key that it waits for. Gives the names of the keys that no
--- part filled.
function M.apply(devices: {integer}, wanted: {M.Wanted}, keys: {M.Key}): {string}
  local by_name: {string: M.Key} = {}
  for _, key in ipairs(keys) do
    by_name[key.name] = key
  end
  local empty: {string} = {}
  local noted: {string: boolean} = {}
  for _, w in ipairs(wanted) do
    local id = devices[w.device]
    local key = by_name[w.name]
    if id and key and key.part then
      api.device_set(id, {sidechain = key.part})
    elseif id then
      local meta = api.device_get(id).meta or {}
      meta[M.META] = w.name
      api.device_set(id, {meta = meta})
      if not noted[w.name] then
        noted[w.name] = true
        empty[#empty + 1] = w.name
      end
    end
  end
  return empty
end

--- The keys in the words of a message: `Kick ▸ Kick, Vocal empty`.
function M.words(keys: {M.Key}): string
  local out: {string} = {}
  for _, key in ipairs(keys) do
    out[#out + 1] = key.part and (key.name .. " ▸ " .. api.part_get(key.part).name) or (key.name .. " empty")
  end
  return table.concat(out, ", ")
end

return M
