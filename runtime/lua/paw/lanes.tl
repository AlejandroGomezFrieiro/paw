-- Automation lanes as rows of the arrange view: under a part whose lanes are
-- open, each of its lanes (volume, pan, a device's parameter) is a row of its
-- own, two lines high, that the cursor can stand on.
--
--   paw.lanes.open(part)             -- show the part's lanes as rows
--   paw.lanes.toggle(part)
--   paw.lanes.lines()                 -- every row: { part = id } or { part = id, lane = id }
--   paw.lanes.sources(part)          -- the clip lanes that show as rows
--   paw.lanes.name(lane), paw.lanes.format(lane, value)
--
-- A part with two clip lanes or more shows each of them as a row too,
-- above its automation lanes, while its lanes are open. A part with one
-- clip lane shows it in the row of the part.
--
-- Which parts have their lanes open is kept for the session (it survives
-- `:reload`), not in the project: opening lanes is not an edit to undo.
-- The kernel keeps it (paw/view_state.tl).
-- `paw.groups.rows({ lanes = true })` is `lines()`; the cursor is on a lane
-- when `paw.cursor.lane_id()` says so.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local events = require("paw.events")
local graph = require("paw.graph")
local kernel = require("paw.events.kernel")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local util = require("paw.util")
local view_state = require("paw.view_state")

--- A part: its id, or the part itself (`paw.part`).
local type PartRef = integer | contracts.PartHandle

--- A lane: its id, or the lane as `paw.api.lane_get` gives it.
local type LaneRef = integer | types.Lane

--- A row of the arrange view: a part, one of its clip lanes (`source`,
--- the id of the lane), one of its take lanes (`take`, the number of the
--- take), or an automation lane shown under it (`lane`).
local type Row = types.MapRow

--- The payload of `lanes.changed`: nothing but that the shown lanes changed.
local record Changed
end

local record M
  type Row = Row
  --- What `K` says more of a derived lane (paw/lane_derive.tl sets it).
  derived_lines: function(part: integer, lane: types.ClipLane): {string}
  type LaneRef = LaneRef
  type Changed = Changed
  --- The automation modes a part can be in (`part.automation`), in the
  --- order `:automation` steps through them, and what each does.
  modes: {types.AutoMode}
  mode_text: {types.AutoMode: string}
  --- The event `lanes.changed`: the lanes shown (automation or takes) changed.
  changed: events.Event<Changed>
  param_of: function(lane: types.Lane): types.ParamInfo, types.Device
  --- Goes up each time the lanes shown under a part change.
  generation: integer
end
M.generation = 0

M.changed = events.event("lanes.changed")

--- The parts with their lanes open, as the kernel keeps them.
local function open(): {integer: boolean}
  return view_state.open_rows().lanes
end

--- The lanes shown changed: the views draw again.
local function changed()
  M.generation = M.generation + 1
  api.ui_redraw()
  -- A graphical frontend draws them too.
  events.emit(M.changed, {})
end

local function id_of(part: PartRef): integer
  if part is contracts.PartHandle then
    return part.id
  end
  return part
end

local function lane_of(lane: LaneRef): types.Lane
  -- A test of the table, as `is integer` is a test with math.type, which LuaJIT does not have.
  if lane is types.Lane then
    return lane
  end
  return api.lane_get(lane)
end

--- True if the lanes of a part show as rows.
function M.is_open(part: PartRef): boolean
  return open()[id_of(part)] == true
end

--- Show a part's lanes as rows, or hide them (`on` false).
function M.open(part: PartRef, on?: boolean)
  local id = id_of(part)
  view_state.set_open("lanes", id, on ~= false)
  changed()
end

--- Show the automation lanes of a part, or hide them. Returns true if they show.
function M.toggle(part: PartRef): boolean
  M.open(part, not M.is_open(part))
  return M.is_open(part)
end

--- True if a part shows rows under it: its automation lanes or its take
--- lanes.
function M.any_open(): boolean
  return next(open()) ~= nil or (paw.takes ~= nil and paw.takes.any_lanes_shown())
end

--- The lanes shown under a part: none when they are closed.
function M.shown(part: PartRef): {types.Lane}
  local id = id_of(part)
  if not open()[id] then
    return {}
  end
  local ok, list = pcall(api.lane_list, id)
  return ok and list or {}
end

-- `part_get(id, "lanes")`: one field, without the clips of the part.
local lanes_of = api.part_get as function(integer, string): {types.PartLane}

--- The lanes of a part, of every kind, in order: each clip lane with
--- its takes, and each curve and state lane without its points.
function M.all(part: PartRef): {types.PartLane}
  local ok, list = pcall(lanes_of, id_of(part), "lanes")
  return ok and list or {}
end

--- The clip lanes of a part, in order: the lanes that hold its clips.
function M.clip_lanes(part: PartRef): {types.ClipLane}
  local out: {types.ClipLane} = {}
  for _, lane in ipairs(M.all(part)) do
    if lane.takes then
      out[#out + 1] = lane as types.ClipLane
    end
  end
  return out
end

--- The clip lanes shown as rows under a part: each of them while its lanes
--- are open and it has two or more, else none.
function M.sources(part: PartRef): {types.ClipLane}
  local id = id_of(part)
  if not open()[id] then
    return {}
  end
  local list = M.clip_lanes(id)
  return #list > 1 and list or {}
end

--- The input of a clip lane as text: its channels, the port of a MIDI
--- lane, or nil when it has none.
function M.input_text(lane: types.ClipLane): string
  local input = lane.arm and lane.arm.input
  if input is string then
    return input
  elseif input is types.MidiInput then
    return (input.port or "all") .. (input.channel and (":" .. input.channel) or "")
  end
end

--- The clip lane of `part` that holds take `take`, or nil.
function M.lane_of_take(part: PartRef, take: integer): types.ClipLane
  for _, lane in ipairs(M.clip_lanes(part)) do
    for _, t in ipairs(lane.takes) do
      if t.id == take then
        return lane
      end
    end
  end
end

--- True when a clip lane records: its kind is MIDI or audio.
function M.records(lane: types.ClipLane): boolean
  return lane.kind == "midi" or lane.kind == "audio"
end

--- The node that the lanes of a part feed, or nil when they feed no
--- strip and are silent (paw/graph.tl).
function M.feeds(part: PartRef): integer
  return graph.lanes_feed(id_of(part))
end

--- What `K` says of a clip lane of a part, a line each: what it feeds,
--- or that it is silent, then its mute, its arm and its input.
function M.describe(part: PartRef, lane: types.ClipLane): {string}
  local id = id_of(part)
  local name = (api.part_get as function(integer, string): string)(id, "name")
  local lines: {string} = {}
  if M.feeds(id) then
    lines[1] = string.format("  %s lane, feeds %s", lane.kind, name)
  else
    lines[1] = string.format("  %s lane, feeds nothing and is silent: %s has no strip", lane.kind, name)
  end
  if lane.mute then
    lines[#lines + 1] = "  muted"
  end
  if lane.arm and lane.arm.armed then
    lines[#lines + 1] = "  armed"
  end
  local input = M.input_text(lane)
  if input then
    lines[#lines + 1] = "  input   " .. input
  end
  for _, line in ipairs(M.derived_lines and M.derived_lines(id, lane) or {}) do
    lines[#lines + 1] = line
  end
  return lines
end

--- The flags of a clip lane row: `M` when it is muted, `R` when it is
--- armed, `I` and its input when it has one.
function M.flags(lane: types.ClipLane): string
  local out: {string} = {}
  if lane.mute then
    out[#out + 1] = "M"
  end
  if lane.arm and lane.arm.armed then
    out[#out + 1] = "R"
  end
  local input = M.input_text(lane)
  if input then
    out[#out + 1] = "I" .. input
  end
  return table.concat(out, " ")
end

--- Every row of the arrange view in order: each part drawn, then its clip
--- lanes, its take lanes when they show, then its automation lanes when
--- they are open.
function M.lines(): {Row}
  local rows = paw.groups.row_map().rows
  local out: {Row} = {}
  for i = 1, #rows do
    out[i] = rows[i]
  end
  return out
end

--- The parameter a lane moves: its name, and the parameter's description
--- for a device's lane.
local function param_of(lane: types.Lane): types.ParamInfo, types.Device
  if lane.target ~= "param" then
    return nil
  end
  local ok, d = pcall(api.device_get, lane.device)
  if not ok then
    return nil
  end
  for _, p in ipairs(d.param_info) do
    if p.key == lane.param then
      return p, d
    end
  end
end

M.modes = {"read", "touch", "latch", "write", "off"}
M.mode_text = {
  read = "the lanes play; moving a control writes nothing",
  touch = "a control writes while it is held or moved, then the lane takes over again",
  latch = "a control writes from its first move until the song stops",
  write = "everything the lanes move is written over while the song plays",
  off = "the lanes are kept but do not play",
}

--- What a lane is called: Volume, Pan, Mute, its device and parameter, or
--- the name of a send lane.
function M.name(lane: LaneRef): string
  local l = lane_of(lane)
  if l.target == "volume" then
    return "Volume"
  end
  if l.target == "pan" then
    return "Pan"
  end
  if l.target == "mute" then
    return "Mute"
  end
  if l.target == "send" then
    return l.name
  end
  if l.target == "state" then
    local ok, d = pcall(api.device_get, l.device)
    return (ok and d and d.name or "?") .. " › state"
  end
  local p, d = param_of(l)
  return (d and d.name or "?") .. " › " .. (p and p.name or tostring(l.param))
end

--- A value of a lane as its target shows it: "-6.0 dB", "L30", "800 Hz".
function M.format(lane: LaneRef, value: number): string
  local l = lane_of(lane)
  if l.target == "volume" or (l.target == "send" and l.param == "level") then
    return string.format("%.1f dB", value)
  end
  if l.target == "send" or l.target == "mute" then
    return value >= 0.5 and "muted" or "on"
  end
  if l.target == "pan" then
    return paw.draw.pan_text(value)
  end
  if l.target == "state" then
    local index = math.floor((value or 0) + 0.5)
    return (l.states or {})[index + 1] or "-"
  end
  local p = param_of(l)
  return p and paw.params.format(p, value) or string.format("%g", value)
end

--- How far `+` and `-` move a point: a dB, 5% of pan, one choice, or a
--- hundredth of the parameter's range.
function M.step(lane: LaneRef): number
  local l = lane_of(lane)
  if l.target == "volume" or l.target == "send" or l.target == "mute" then
    return 1
  end
  if l.target == "pan" then
    return 0.05
  end
  if l.target == "state" then
    return 1
  end
  local p = param_of(l)
  if p and #p.choices > 0 then
    return 1
  end
  return (l.max - l.min) / 100
end

--- The parameter's description, for reading typed values.
M.param_of = param_of

-- One entry of a part: quicker than the whole part, which lists its clips (api.rs).
local part_number = api.part_get as function(integer, string): number
local part_flag = api.part_get as function(integer, string): boolean

--- What a lane's target is at a beat: the curve's value, or with no points
--- yet the target's own value.
function M.value_at(lane: LaneRef, beat: number): number
  local l = lane_of(lane)
  local ok, v = pcall(api.lane_value_at, l.id, beat)
  if ok and v then
    return v
  end
  if l.target == "volume" or l.target == "pan" then
    return part_number(l.part, l.target)
  end
  if l.target == "mute" then
    return part_flag(l.part, "mute") and 1 or 0
  end
  if l.target == "send" then
    local node = api.node_get(l.node)
    return l.param == "level" and node.level or (node.mute and 1 or 0)
  end
  if l.target == "state" then
    return 0
  end
  local d = api.device_get(l.device)
  return d.params[l.param] or 0
end

--- The point at a beat, within `reach` beats: its index in the lane's
--- points, and the point { beat, value }.
function M.point_at(lane_id: integer, beat: number, reach?: number): integer, types.LanePoint
  local best: types.LanePoint
  local at: integer
  for i, p in ipairs(api.lane_points(lane_id)) do
    local d = math.abs(p[1] - beat)
    if d <= (reach or 1e-9) and (not best or d < math.abs(best[1] - beat)) then
      best, at = p, i
    end
  end
  return at, best
end

--- Change the lane's points with `fn(points)`, which edits the list in place.
function M.edit(lane_id: integer, fn: function({types.LanePoint}))
  local points = api.lane_points(lane_id)
  fn(points)
  table.sort(points, function(a: types.LanePoint, b: types.LanePoint): boolean return a[1] < b[1] end)
  api.lane_set_points(lane_id, points)
end

-- A part that goes away takes its open lanes with it.
events.on(
  kernel.part_removed,
  function(event: kernel.PartId)
    if open()[event.id] then
      view_state.set_open("lanes", event.id, false)
      changed()
    end
  end
)

--- The command that turns automation off for exactly the parts `ids`, as
--- typed now: nil when no range names them.
local function off_command(ids: {integer}): string
  local places: {integer: integer} = {}
  local all = paw.scope.parts()
  for n, id in ipairs(all) do
    places[id] = n
  end
  local low, high = math.huge as integer, 0
  for _, id in ipairs(ids) do
    local n = places[id]
    if not n then
      return nil
    end
    low, high = math.min(low, n), math.max(high, n)
  end
  local here = paw.cursor.part()
  if #ids == 1 and here and here.id == ids[1] then
    return ":automation off"
  end
  if high - low + 1 ~= #ids then
    return nil
  end
  return #ids == 1 and string.format(":t%d automation off", low)
    or string.format(":t%d,t%d automation off", low, high)
end

--- The words for a change of the fader (`target` "volume") or the pan of the
--- parts `ids` that is not heard, because a lane sets the value in read
--- mode. Nil when no part has such a lane.
function M.fader_note(ids: {integer}, target: string): string
  local held: {integer} = {}
  local names: {string} = {}
  for _, id in ipairs(ids) do
    local part = api.part_get(id)
    if (part.automation or "read") == "read" then
      for _, lane in ipairs(api.lane_list(id)) do
        if lane.target as string == target and lane.enabled and lane.point_count > 0 then
          held[#held + 1], names[#names + 1] = id, part.name
          break
        end
      end
    end
  end
  if #held == 0 then
    return nil
  end
  local lane = #ids == 1 and "its lane sets"
    or #held == 1 and "the lane of " .. names[1] .. " sets"
    or #held == #ids and "their lanes set"
    or string.format("the lanes of %d of them set", #held)
  local command = off_command(held)
  return string.format(
    "but %s the %s%s", lane, target == "volume" and "level" or "pan", command and ": " .. command or ""
  )
end

return M
