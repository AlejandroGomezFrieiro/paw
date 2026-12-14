local api = require("paw.api")
local util = require("paw.util")
local lanes = require("paw.editor.lanes")
local controls = require("paw.editor.controls")
local velocity = require("paw.editor.velocity")
local type contracts = require("paw.contracts")
local type objects = require("paw.objects")
local type types = require("paw.types")
local type CurvesModule = require("paw.curves")
local type AddressModule = require("paw.address")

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

local record Paw
  curves: CurvesModule
  address: AddressModule
  time: objects.Time
end
local paw = (_G as {string: Paw}).paw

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

--- The device of a lane, or nil when it is gone.
local function device_of(lane: Lane): types.Device
  local ok, device = pcall(api.device_get, lane.number) as (boolean, types.Device)
  return ok and device or nil
end

--- The address of the curve of a lane of a parameter, or nil when its
--- device is gone.
local function uri_of(lane: Lane): string
  return device_of(lane) and paw.address.param(lane.number, lane.param) or nil
end

--- The curve of a lane, or nil when its device or parameter is gone.
local function target_of(lane: Lane): Target
  local uri = uri_of(lane)
  return uri and (paw.curves.target(uri))
end

--- The information of the parameter of a lane, or nil.
local function info_of(lane: Lane): types.ParamInfo
  local ok, info = pcall(api.device_param, lane.number, lane.param) as (boolean, types.ParamInfo)
  return ok and info or nil
end

local function label(lane: Lane): string
  local device, info = device_of(lane), info_of(lane)
  if not (device and info) then
    return "A parameter that is gone (" .. tostring(lane.param) .. ")"
  end
  return device.name .. " › " .. info.name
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

--- The lane: each column as high as the value of the parameter there, in
--- the color of the part where a lane moves it, faint where the value
--- of the device holds. With the keys, the cursor of the curve editor.
--- Gives the value at the cursor.
local function draw(ctx: Context): string
  local t = target_of(ctx.lane)
  if not t then
    return "gone"
  end
  local win = window(ctx)
  local points = win and editor_of().shown_points(win, t) or t.points()
  local flat = #points == 0 and t.flat and t.flat() or nil
  local style = flat and "Faint" or ctx.hue.fg
  local start, rows = ctx.info.start, ctx.rows
  for x = 0, ctx.width - 1 do
    local from = ctx.axis:cell_span(x)
    if from >= ctx.info.length then
      break
    end
    local value = flat or paw.curves.value_at(points, start + from)
    if value then
      velocity.bar(ctx.buf, x, rows, util.clamp(t.frac(value), 0, 1) * rows * 8, style)
    end
  end
  local now = flat or paw.curves.value_at(points, start + ctx.cursor)
  if win then
    local f = util.clamp(t.frac(win.state.value or now or t.lo), 0, 1)
    local row = math.floor(util.clamp(rows - 1 - math.floor(f * rows - 1e-9), 0, rows - 1))
    local x = ctx.axis:x_of(ctx.cursor)
    if x >= 0 and x < ctx.width then
      ctx.buf:fill(x, row, 1, 1, nil, "RollCursor")
    end
  end
  return now and short(ctx.lane) .. " " .. t.format(now) or nil
end

--- `K` in the lane: the parameter, its value at the cursor, and whether a
--- lane of the part moves it.
local function describe(lane: Lane, clip: objects.Clip): contracts.Description
  local lines: contracts.Description = {only = true, title = label(lane)}
  local t = target_of(lane)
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
  local value = #points == 0 and t.flat and t.flat() or paw.curves.value_at(points, beat)
  if value then
    lines[#lines + 1] = "  " .. t.format(value) .. " at " .. paw.time.format(beat)
  end
  lines[#lines + 1] = #points == 0 and "  no lane moves it yet: `A` or `o` adds a point and makes the lane"
    or string.format("  a lane of the part moves it: %d points", #points)
  lines[#lines + 1] = "  `)e` `(e` show the next or the previous parameter in this lane"
  return lines
end

lanes.define(
  {
    name = "param",
    label = label,
    short = short,
    choices = choices,
    used = used,
    draw = draw,
    describe = describe,
    curve = function(lane: Lane, _: objects.Clip): string return uri_of(lane) end,
    scope = "curve",
  }
)

return M
