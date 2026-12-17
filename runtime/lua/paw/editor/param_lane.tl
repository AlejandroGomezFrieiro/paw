local api = require("paw.api")
local util = require("paw.util")
local lanes = require("paw.editor.lanes")
local controls = require("paw.editor.controls")
local type contracts = require("paw.contracts")
local type objects = require("paw.objects")
local type types = require("paw.types")
local type CurvesModule = require("paw.curves")

local type Lane = contracts.EditorLane
local type Context = lanes.Context
local type Target = CurvesModule.Target

--- The part of the curve editor (paw/views/curve.lua) that the lane reads:
--- the curve window that has the keys, and the points that it shows while
--- insert mode draws.
local record CurveEditor
  current: function(): contracts.CurveWindow
  shown_points: function(win: contracts.CurveWindow, t: Target): {CurvesModule.Point}
end

--- `paw.editor.param_lane`: the lane of a parameter of a device of the
--- part, under the notes of an editor and on its time. The lane is
--- `{kind = "param", number = <device id>, param = <key>}`. Its curve is
--- the automation lane of the parameter (`paw://part/<p>/device/<d>/param/<key>`),
--- which the first edit makes. Its keys are the keys of the curve editor.
--- A clip shows the lanes of the parameters that its singer names (a
--- control of kind `param`) and the parameters that a lane of its part
--- moves.
local record M
end

--- The curve editor, once paw/views/curve.lua loaded it.
local function editor_of(): CurveEditor
  return (paw.curves as {string: CurveEditor}).editor
end

--- What a lane reads of its device and its curve, kept while the project
--- does not change: the address of the curve (nil when the device or the
--- parameter is gone), the label, the curve (with the range and the text
--- of a value), and the value of the device while no lane of the part
--- moves the parameter (nil when one does).
local record Read
  uri: string
  label: string
  target: Target
  flat: number
end

local reads: {string: Read} = {}
local reads_edits = -1
local project_edits = api.project_get as function(key: string): integer

--- Read the device of a lane once, and its curve.
local function read(lane: Lane): Read
  local gone: Read = {label = "A parameter that is gone (" .. tostring(lane.param) .. ")"}
  local ok, device = pcall(api.device_get, lane.number) as (boolean, types.Device)
  if not (ok and device) then
    return gone
  end
  local info: types.ParamInfo
  for _, p in ipairs(device.param_info or {}) do
    if p.key == lane.param then
      info = p
    end
  end
  if not info then
    return gone
  end
  local uri = paw.address.part(device.part) .. "/device/" .. lane.number .. "/param/" .. paw.address.encode(lane.param)
  local target = paw.curves.target(uri)
  if not target then
    return gone
  end
  local flat: number
  if #target.points() == 0 then
    flat = device.params[lane.param]
  end
  return {uri = uri, label = device.name .. " › " .. info.name, target = target, flat = flat}
end

--- What the lane reads, from one read for each edit of the project: a
--- move of the cursor or a frame reads nothing again.
local function read_of(lane: Lane): Read
  local now = project_edits("edits")
  if now ~= reads_edits then
    reads, reads_edits = {}, now
  end
  local id = lanes.id(lane)
  local r = reads[id]
  if not r then
    r = read(lane)
    reads[id] = r
  end
  return r
end

local function uri_of(lane: Lane): string
  return read_of(lane).uri
end

local function label(lane: Lane): string
  return read_of(lane).label
end

local function short(lane: Lane): string
  return lane.param or "param"
end

--- The lanes of every parameter that a lane can move, of each device of
--- the part of `clip`, in the order of the chain.
local function choices(clip: objects.Clip): {Lane}
  local out: {Lane} = {}
  local ok, part = pcall(api.part_get, clip and clip:get().part) as (boolean, types.Part)
  for _, id in ipairs(ok and part and part.devices or {}) do
    for _, info in ipairs(api.device_get(id).param_info or {}) do
      if info.automatable and not info.read_only then
        out[#out + 1] = {kind = "param", number = id, param = info.key}
      end
    end
  end
  return out
end

--- The lanes that a clip shows first: the parameters of its singer, then
--- the parameters that a lane of its part moves.
local function used(clip: objects.Clip): {Lane}
  local c = clip:get()
  local out: {Lane} = {}
  local seen: {string: boolean} = {}
  local function add(device: integer, key: string)
    local lane: Lane = {kind = "param", number = device, param = key}
    if device and not seen[lanes.id(lane)] then
      seen[lanes.id(lane)] = true
      out[#out + 1] = lane
    end
  end
  local s = controls.singer(c)
  for _, control in ipairs(s and controls.controls(s, "param") or {}) do
    local key = control.param or control.key
    add(controls.param_device(c.part, key), key)
  end
  local ok, list = pcall(api.lane_list, c.part) as (boolean, {types.Lane})
  for _, l in ipairs(ok and list or {}) do
    if l.target == "param" and l.device and l.param then
      add(l.device, l.param)
    end
  end
  return out
end

--- The window of the curve editor while the lane has the keys, or nil.
local function window(ctx: Context): contracts.CurveWindow
  local editor = editor_of()
  local win = ctx.focused and editor and editor.current()
  return win and win.uri == uri_of(ctx.lane) and win or nil
end

--- The points that the lane shows: those of the curve editor while it
--- has the keys, else those of the curve.
local function points_of(ctx: Context, t: Target): {CurvesModule.Point}
  local win = window(ctx)
  return win and editor_of().shown_points(win, t) or t.points()
end

--- The lane along its time: each column as high as the value of the
--- parameter there, in the color of the part where a lane moves it, faint
--- where the value of the device holds.
local function along(ctx: Context): types.RollLaneAlong
  local r = read_of(ctx.lane)
  local t = r.target
  if not t then
    return {}
  end
  local points = points_of(ctx, t)
  local flat = #points == 0 and r.flat or nil
  local columns: {number} = {}
  local start = ctx.info.start
  for x = 0, ctx.width - 1 do
    local from = ctx.axis:cell_span(x)
    if from >= ctx.info.length then
      break
    end
    local value = flat or paw.curves.value_at(points, start + from)
    columns[x + 1] = value and util.clamp(t.frac(value), 0, 1) or -1
  end
  return {levels = {columns = columns, style = flat and "Faint" or ctx.hue.fg}}
end

--- The lane at the cursor: the value of the parameter there, and with the
--- keys, the cursor of the curve editor.
local function here(ctx: Context): types.RollLaneHere
  local r = read_of(ctx.lane)
  local t = r.target
  if not t then
    return {text = "gone"}
  end
  local points = points_of(ctx, t)
  local flat = #points == 0 and r.flat or nil
  local now = flat or paw.curves.value_at(points, ctx.info.start + ctx.cursor)
  local out: types.RollLaneHere = {text = now and short(ctx.lane) .. " " .. t.format(now) or nil}
  local win = window(ctx)
  if win then
    local rows = ctx.rows
    local f = util.clamp(t.frac(win.state.value or now or t.lo), 0, 1)
    local row = math.floor(util.clamp(rows - 1 - math.floor(f * rows - 1e-9), 0, rows - 1))
    out.cell = {x = ctx.axis:x_of(ctx.cursor), row = row, style = "RollCursor"}
  end
  return out
end

--- `K` in the lane: the parameter, its value at the cursor, and whether a
--- lane of the part moves it.
local function describe(lane: Lane, clip: objects.Clip): contracts.Description
  local lines: contracts.Description = {only = true, title = label(lane)}
  local r = read_of(lane)
  local t = r.target
  if not t then
    lines[#lines + 1] = "  the device or the parameter is gone: `\\l` chooses another lane"
    return lines
  end
  local points = t.points()
  local beat = clip:get().start
  local editor = editor_of()
  local win = editor and editor.current()
  if win and win.uri == t.uri then
    beat = win.state.beat or beat
  end
  local value = #points == 0 and r.flat or paw.curves.value_at(points, beat)
  if value then
    lines[#lines + 1] = "  " .. t.format(value) .. " at " .. paw.time.format(beat)
  end
  lines[#lines + 1] = #points == 0 and "  no lane moves it yet: `A` or `o` adds a point and makes the lane"
    or string.format("  a lane of the part moves it: %d points", #points)
  lines[#lines + 1] = "  `]e` `[e` show the next or the previous parameter in this lane"
  return lines
end

lanes.define(
  {
    name = "param",
    label = label,
    short = short,
    choices = choices,
    used = used,
    along = along,
    here = here,
    describe = describe,
    curve = function(lane: Lane, _: objects.Clip): string return uri_of(lane) end,
    scope = "curve",
  }
)

return M
