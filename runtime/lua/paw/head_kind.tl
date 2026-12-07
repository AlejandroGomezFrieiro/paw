--- What the head node of a part is, for the views that show it: the
--- arrange view's heads and the mixer's columns. The role of the head
--- (paw/graph.tl) gives the switches of its row and the word in place of
--- an input: a strip has `M S R I`, a bus, a VCA and a folder `M S`. The
--- switches of a folder act on its parts.
local api = require("paw.api")
local graph = require("paw.graph")
local type types = require("paw.types")
local type GroupsModule = require("paw.groups")

local record M
  --- A switch of a head: the field of the part that it shows.
  enum Flag
    "mute"
    "solo"
    "armed"
    "monitor"
  end
end

local ALL: {M.Flag} = {"mute", "solo", "armed", "monitor"}
local MIX: {M.Flag} = {"mute", "solo"}
local NONE: {M.Flag} = {}

--- True when the lanes of a part can record: its head is a strip, and
--- the part is not the return row of a subproject, whose lane of blocks
--- does not record. `map` is the row map of the window, as for
--- `paw.nest.returns`.
function M.records(part: integer, map?: types.RowMap): boolean
  return graph.role(part) == "strip" and not (paw.nest and paw.nest.returns(part, map))
end

--- The switches of the head of a part, in the order of its chips: `M S
--- R I` for a strip that records, `M S` for a bus, a VCA, a folder or a
--- return row of a subproject, none for the master. `map` as for
--- `records`.
function M.flags(part: integer, map?: types.RowMap): {M.Flag}
  local role: types.Role = graph.role(part)
  if role == nil then
    return graph.is_folder(part) and MIX or NONE
  end
  if role == "master" then
    return NONE
  end
  return M.records(part, map) and ALL or MIX
end

--- How a chip shows switch `flag` of a part whose field is `on`: lit
--- (`on`), and in lower case when only some parts of a folder have it
--- on (`some`).
function M.chip(part: integer, flag: M.Flag, on: boolean): boolean, boolean
  if (flag == "mute" or flag == "solo") and graph.is_folder(part) then
    local share = paw.groups.share(part, flag as GroupsModule.Switch)
    return share ~= "none", share == "some"
  end
  return on, false
end

--- The word that a head shows in place of the input of a strip: `bus`,
--- `bus ←2` for a bus that two sends feed, `vca 3` for a VCA over three
--- parts, `sum` for a folder. Nil for a strip and the master.
function M.word(part: integer): string
  local role = graph.role(part)
  if role == "bus" then
    local sends = graph.sends_in(part)
    return sends > 0 and ("bus " .. paw.draw.g.send_in .. sends) or "bus"
  elseif role == "vca" then
    return "vca " .. #paw.vca.members(part)
  elseif graph.is_folder(part) then
    return "sum"
  end
  return nil
end

local part_name = api.part_get as function(integer, string): string

--- The names of parts, joined: `Kick, Snare`.
local function names(ids: {integer}): string
  local out: {string} = {}
  for _, id in ipairs(ids) do
    local ok, name = pcall(part_name, id, "name")
    if ok then
      out[#out + 1] = name
    end
  end
  return table.concat(out, ", ")
end

--- The parts that play into `part` (their output is it), and the parts
--- that send to it.
local function fed_by(part: integer): {integer}, {integer}
  local outputs, sends: {integer}, {integer} = {}, {}
  for _, id in ipairs(api.part_list()) do
    local t = api.part_get(id)
    if id ~= part and t.output == part then
      outputs[#outputs + 1] = id
    end
    for _, send in ipairs(t.sends or {}) do
      if send.target == part then
        sends[#sends + 1] = id
      end
    end
  end
  return outputs, sends
end

--- What `K` says of the head of a part, a line each: the role and its
--- values, what feeds it, where it goes, its lanes, its sends and its
--- VCAs. A folder says that it has no head.
function M.describe(part: integer): {string}
  local t = api.part_get(part)
  local role = graph.role(part)
  local lines: {string} = {}
  local function add(label: string, text: string)
    if text and text ~= "" then
      lines[#lines + 1] = string.format("%-8s%s", label, text)
    end
  end
  if role == nil then
    add("folder", "no strip: its parts play straight into " .. (t.output and names({t.output}) or "Master"))
  else
    local states: {string} = {}
    if t.mute then
      states[#states + 1] = "muted"
    end
    if t.solo then
      states[#states + 1] = "solo"
    end
    if t.armed then
      states[#states + 1] = "armed"
    end
    local value = string.format("%+.1f dB", t.volume)
    if role ~= "vca" then
      value = value .. ", pan " .. paw.draw.pan_text(t.pan or 0)
    end
    add(role as string, table.concat({value, table.unpack(states)}, ", "))
  end
  local outputs, sends = fed_by(part)
  if role == "vca" then
    add("moves", names(paw.vca.members(part)))
  else
    add("fed by", names(outputs))
    add("sent by", names(sends))
    if t.master then
      add("feeds", "out")
    elseif role ~= nil then
      add("feeds", t.output and names({t.output}) or "Master")
    end
  end
  add("VCA", names(paw.vca.of(part)))
  local lanes: {string} = {}
  for _, lane in ipairs(paw.lanes.clip_lanes(part)) do
    lanes[#lanes + 1] = lane.name
  end
  if #lanes > 0 then
    local silent = not graph.lanes_feed(part)
    add("lanes", table.concat(lanes, ", ") .. (silent and " (silent: they feed no strip)" or ""))
  end
  for _, send in ipairs(t.sends or {}) do
    add("send", string.format("%s at %+.1f dB", names({send.target}), send.level))
  end
  return lines
end

return M
