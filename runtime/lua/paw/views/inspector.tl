-- The inspector: the window under the devices view (paw/views/devices.tl).
-- It shows the node under the cursor of the graph. On a device, that
-- device and the devices in series with it, each with every parameter: on
-- a part with no splits, the whole chain. On a split or a rack, its macros
-- and links (its macro face). On a branch, its gain and pan, then its
-- devices. Then where the part's sound goes. The row of the inspector and
-- the cursor of the graph go together: a row on another device puts the
-- cursor of the graph on it. One
-- view for both frontends: its parts are roles (paw/roles/widgets.lua) and
-- hit regions, which a window paints as widgets and the pointer works
-- through `view.gestures` (paw/views/panels_mouse.lua) in a terminal and
-- in a window alike.
--
-- Written in Teal (paw/lang.tl): the build compiles it to Lua.
local api = require("paw.api")
local util = require("paw.util")
local devices = require("paw.views.devices")
local type types = require("paw.types")
local type contracts = require("paw.contracts")
local type objects = require("paw.objects")
local type LayoutModule = require("paw.layout")
local type UiModule = require("paw.ui")
local device_pictures = require("paw.views.device_pictures")
local type Picture = device_pictures.Picture
local pictures = device_pictures as {string: Picture}

local type Place = devices.Place
local type Buf = contracts.Buf

--- A row of the inspector. A device has a heading, then its picture and
--- its parameters. A split or a rack has a heading, its macros, its
--- modulators and its links. A branch has a heading, its gain and its pan.
local record Row
  device: types.Device
  picture: Picture
  line: integer
  param: types.ParamInfo
  value: number
  host: boolean
  container: Place
  macro: types.ChainMacro
  modulator: types.ChainModulator
  link: types.ChainLink
  branch: types.ChainBranch
  place: Place
  field: string
end

--- The rows of the inspector, kept until the project changes.
local record Cache
  revision: integer
  edits: string
  parts: {string: {Row}}
end

--- Where the parts of a row are in a panel (`view.layout`).
local record Layout
  name_w: integer
  bar_at: integer
  bar: integer
  value_w: integer
  tools: integer
  right: integer
end

--- What the last draw of a window knows, for its mouse and its keys.
local record Geometry
  list: integer
  foot: integer
  lay: Layout
  pictures: boolean
end

--- A parameter drawn bound to a lane: what the live values read.
local record Bound
  param: types.ParamInfo
  value: number
  lane: integer
end

--- What a device says of itself in place of its power button.
local record StatusMark
  text: string
  style: string
  status: string
  icon: string
end

--- A button of the part's routing line: its text and the kind of its hit.
local record Chip
  text: string
  kind: string
end

local record Inspector is contracts.View
  type Row = Row
  row: integer
  scroll: integer
  --- The part and the series of the graph that the rows show.
  row_node: string
  --- The node of the graph that the row was put on last.
  seen: integer
  --- The devices that the value keys change together: the nodes of the
  --- set that `Enter` in visual mode brought from the devices view, until the keys go
  --- to another view.
  members: {integer}
  geometry: Geometry
  carry: function(ids: {integer})
  devices_words: function(n: integer): string
  targets: function(row: Row): {integer: {string: number}}, integer
  say_changed: function(name: string, changed: integer, gone: integer): string
  part_id: function(self: Inspector): integer
  part: function(self: Inspector): objects.Part
  node: function(self: Inspector): Place
  rows: function(self: Inspector): {Row}
  set_row: function(self: Inspector, index: integer)
  to_heading: function(self: Inspector, index: integer)
  step_node: function(self: Inspector, dir: integer): string
  show: function(self: Inspector, device: integer, key?: string): integer
  set_pin: function(self: Inspector, part: integer)
  adjust: function(self: Inspector, steps: number)
  links_of: function(self: Inspector, row: Row): {types.ChainLink}
  second: function(self: Inspector, steps: number)
  selected: function(self: Inspector): objects.Device, Row
  layout: function(w: integer): Layout
  depth: function(link: types.ChainLink, steps: number)
  value: function(row: Row): number
  empty_note: function(d: types.Device): string
  float_full: function()
  close_float: function(): boolean
end

local graph = devices.view

-- Each window of the inspector has its own row and scroll. `row_node` is
-- the part and the series of the graph that the rows show, and `seen` the
-- node of the graph that the row was put on last.
local view = Inspector
view.row = 1
view.scroll = 0
view.window_state = {"row", "scroll", "geometry", "row_node", "seen"}
view.window_fresh = {"geometry"}
-- A parameter that a lane moves is drawn bound to its live value: a
-- window moves it as the song plays with no new scene.
view.live_roles = {"param"}

--- The devices window whose node the inspector shows: the one with the
--- keys, else the one that had the keys last in this tab. Two devices
--- windows pinned to two parts each keep their own cursor, and the
--- inspector reads the state of this one, not of the window drawn last.
local function graph_window(): LayoutModule.Node
  return paw.layout.find(paw.ui.layout, "devices", true)
end

--- Run `fn` with the state of the graph window in the table of the devices
--- view.
local function on_graph(fn: function())
  local win = graph_window()
  if win then
    paw.layout.within(win, fn)
    return
  end
  fn()
end

-- Reading a plugin with hundreds of parameters is not free, so the rows are
-- kept until the project changes: an edit made by the key just typed counts
-- at once, for the keys typed after it in the same breath (a macro, `ddj`).
-- Each part's rows are kept on their own: two windows on two parts do not
-- read each other's again.
local cache: Cache = {revision = -1, parts = {}}

--- Why a plugin shows none of its own parameters, only those that paw
--- adds, in one line: the parameters that it has and that paw does not
--- show. Nil when it shows some, or has none.
function view.empty_note(d: types.Device): string
  local hidden = d.hidden_params
  if not hidden then
    return nil
  end
  for _, param in ipairs(d.param_info) do
    if not paw.fx.host_params[param.key] then
      return nil
    end
  end
  if hidden.midi_controllers > 0 then
    return string.format(
      "Played by MIDI: its %d parameters are MIDI controllers. Send CC from a lane, or use its window (ge).",
      hidden.midi_controllers
    )
  end
  return string.format("The plugin hides %s. Use its window (ge).", util.amount(#hidden.flagged, "parameter"))
end

--- The rows under a plugin that shows no parameters: why it shows none,
--- wrapped to the width of the inspector.
local empty_note: Picture = {
  rows = 3,
  draw = function(buf: Buf, d: types.Device)
    for y, line in ipairs(util.wrap(view.empty_note(d), buf.width)) do
      buf:text(0, y - 1, util.fit(line, buf.width), "Dim")
    end
  end,
}

--- The rows of a device: its heading, its picture, then its parameters.
local function device_rows(rows: {Row}, device: types.Device)
  rows[#rows + 1] = {device = device}
  local picture = device.format == "builtin" and pictures[device.kind]
  if picture and not device.missing then
    for line = 1, picture.rows do
      rows[#rows + 1] = {device = device, picture = picture, line = line}
    end
  end
  if view.empty_note(device) then
    for line = 1, empty_note.rows do
      rows[#rows + 1] = {device = device, picture = empty_note, line = line}
    end
  end
  local host = paw.fx.host_params
  for _, param in ipairs(device.param_info) do
    rows[#rows + 1] = {device = device, param = param, value = device.params[param.key], host = host[param.key]}
  end
end

--- The rows of a split or a rack: its heading, a row for each macro (its
--- macro face) and each modulator, and a row for each link of a source to
--- a parameter.
local function container_rows(rows: {Row}, place: Place)
  local split = place.chain_split
  rows[#rows + 1] = {container = place}
  for _, macro in ipairs(split.macros or {}) do
    rows[#rows + 1] = {container = place, macro = macro}
  end
  for _, m in ipairs(split.modulators or {}) do
    rows[#rows + 1] = {container = place, modulator = m}
  end
  for _, link in ipairs(split.links or {}) do
    rows[#rows + 1] = {container = place, link = link}
  end
end

--- The rows of a branch: its heading, its gain and its pan.
local function branch_rows(rows: {Row}, place: Place, chain: types.Chain)
  local found = chain and paw.chain.find(chain, place.node.id)
  local branch = found and found.branch
  if not branch then
    return
  end
  rows[#rows + 1] = {branch = branch, place = place}
  rows[#rows + 1] = {branch = branch, place = place, field = "gain"}
  rows[#rows + 1] = {branch = branch, place = place, field = "pan"}
end

--- What the rows of the node at `place` show: a key that is the same for
--- each node of one series.
local function series_key(part_id: integer, place: Place): string
  if not place then
    return tostring(part_id) .. ":"
  end
  if place.chain_split then
    return tostring(part_id) .. ":split:" .. tostring(place.node.id)
  end
  return tostring(part_id) .. ":" .. tostring(place.branch or "top")
end

--- The inspector as a flat list of rows, for the node `place` of the
--- graph of the part `part_id`.
local function rows_for(part_id: integer, place: Place): {Row}
  local edits = (api.project_get as function(key: string): string)("edits")
  if cache.revision ~= paw.frontend.revision or cache.edits ~= edits then
    cache = {revision = paw.frontend.revision, edits = edits, parts = {}}
  end
  local key = series_key(part_id, place)
  local kept = cache.parts[key]
  if kept then
    return kept
  end
  local rows: {Row} = {}
  if place and place.chain_split then
    container_rows(rows, place)
  elseif place then
    if not place.device then
      branch_rows(rows, place, paw.chain.get({part = part_id}))
    end
    local ids: {integer}
    on_graph(function() ids = graph:series(place) end)
    for _, id in ipairs(ids) do
      device_rows(rows, api.device_get(id))
    end
  end
  cache.parts[key] = rows
  return rows
end

--- The part and the node of the graph that the inspector shows.
local function graph_node(): integer, Place
  local id: integer
  local place: Place
  on_graph(
    function()
      id = graph:part_id()
      if id then
        place = graph:node()
      end
    end
  )
  return id, place
end

--- The id of the part whose devices the inspector shows: the graph's.
function view:part_id(): integer
  local id = graph_node()
  return id
end

--- The part the window shows, as a `paw.Part`, or nil.
function view:part(): objects.Part
  local id = self:part_id()
  return id and paw.part(id) or nil
end

--- The node of the graph that the inspector shows, or nil.
function view:node(): Place
  local _, place = graph_node()
  return place
end

--- The row of the heading of the device `id` in `rows`, or nil.
local function heading_of(rows: {Row}, id: integer): integer
  for i, row in ipairs(rows) do
    if row.device and row.device.id == id and not row.param and not row.picture then
      return i
    end
  end
end

--- What the inspector shows now, with no write: the rows, the row of the
--- cursor, the node of the graph and the key of its series. On another
--- series the row starts again on the first row. When the cursor of the
--- graph moved since the last `rows()`, the row is the heading of its
--- device, and the last result is true: the list scrolls to put that
--- heading at its top.
local function current(self: Inspector): {Row}, integer, Place, string, boolean
  local id, place = graph_node()
  local key = series_key(id, place)
  local rows = rows_for(id, place)
  local again = self.row_node ~= key
  local row = again and 1 or self.row
  local cursor = place and place.node.id
  local moved = again or cursor ~= self.seen
  if moved then
    row = place and place.device and heading_of(rows, cursor) or row
  end
  return rows, row, place, key, moved
end

--- Put the cursor of the graph on the device of the row, when the row is
--- on another device than the cursor.
local function follow_row(self: Inspector, rows: {Row}, place: Place)
  local row = rows[self.row]
  if row and row.device and row.device.id ~= (place and place.node.id) then
    on_graph(function() graph.cursor = row.device.id end)
    self.seen = row.device.id
  end
end

--- The rows, after the row and the cursor of the graph agree: keys and
--- commands call it before they act. A window draws with `current`.
function view:rows(): {Row}
  local rows, row, place, key, moved = current(self)
  if moved then
    self.scroll = row - 1
  end
  self.row_node, self.row = key, row
  if (place and place.node.id) ~= self.seen then
    self.seen = place and place.node.id
  else
    follow_row(self, rows, place)
  end
  return rows
end

--- Put the cursor on the row `index`: the cursor of the graph goes to its
--- device.
function view:set_row(index: integer)
  local rows = self:rows()
  self.row = math.tointeger(util.clamp(index, 1, math.max(1, #rows)))
  local _, place = graph_node()
  follow_row(self, rows, place)
end

--- Show the device `device` in the inspector, on the row of its parameter
--- `key` when one is given: the cursor of the graph goes to the device.
--- Gives the row.
function view:show(device: integer, key?: string): integer
  on_graph(function() graph:go(device) end)
  local rows = self:rows()
  for i, row in ipairs(rows) do
    if key and row.param and row.device.id == device and row.param.key == key then
      self.row = i
      return i
    end
  end
  self.row = heading_of(rows, device) or 1
  return self.row
end

--- Put the cursor on the row `index`, and that row at the top of the
--- list: the heading of a device that `w` or `b` goes to.
function view:to_heading(index: integer)
  self:set_row(index)
  self.scroll = self.row - 1
end

--- Put the cursor of the graph on the node after (`dir` 1) or before
--- (-1) its node, in the order of `w` in the devices view, and its first
--- row at the top of the list. Nil when it moved, else what stops it: the
--- end of the graph, or a cursor on a node that `w` does not stop on (in
--- a closed rack).
function view:step_node(dir: integer): string
  local target: integer
  local found = false
  on_graph(
    function()
      local cursor = graph:cursor_id()
      local stops = graph:stops()
      for i, id in ipairs(stops) do
        if id == cursor then
          found, target = true, stops[i + dir]
        end
      end
    end
  )
  if not found then
    return "the cursor of the devices graph is on a node that `w` does not go to, in a closed rack: open the rack in the devices view"
  end
  if not target then
    return dir > 0 and "the last device of the part" or "the first device of the part"
  end
  self:to_heading(self:show(target))
end

-- Another project can have a node with the same id: its cursor starts
-- again on the first row too.
paw.on(require("paw.events.kernel").project_loaded, function() view.row_node = nil end)

--- Its title where a window shows one over it: the node it shows.
function view:title_of(): string
  local place = self:node()
  local title = place and ("Inspector · " .. place.node.name) or "Inspector"
  if view.members then
    title = title .. " · " .. view.devices_words(#view.members)
  end
  return title
end

--- Change the parameters of the devices `ids` together with the keys of
--- the inspector, until the keys go to another view: what `Enter`
--- in visual mode does on a set of nodes in the devices view.
function view.carry(ids: {integer})
  view.members = #ids > 1 and ids or nil
end

--- "1 device" or "N devices".
function view.devices_words(n: integer): string
  return n == 1 and "1 device" or n .. " devices"
end

--- The parameters of the devices that the keys change, by id: the devices
--- carried that still exist, else the device of `row`. The second result
--- is how many carried devices are gone, and they leave the set.
function view.targets(row: Row): {integer: {string: number}}, integer
  if not view.members then
    local ok, d = pcall(api.device_get, row.device.id)
    return {[row.device.id] = ok and d.params or {}}, 0
  end
  local out: {integer: {string: number}} = {}
  local kept: {integer} = {}
  for _, id in ipairs(view.members) do
    local ok, d = pcall(api.device_get, id)
    if ok and d then
      out[id] = d.params
      kept[#kept + 1] = id
    end
  end
  local gone = #view.members - #kept
  view.members = #kept > 0 and kept or nil
  return out, gone
end

--- What a change of the parameter `name` on the carried devices says:
--- how many changed, and how many are gone.
function view.say_changed(name: string, changed: integer, gone: integer): string
  local text = name .. " on " .. view.devices_words(changed)
  if gone > 0 then
    text = text .. "; " .. view.devices_words(gone) .. " gone"
  end
  return text
end

paw.on(
  (paw.ui as UiModule).view_focused,
  function(e: UiModule.ViewFocused)
    if e.view ~= "inspector" then
      view.members = nil
    end
  end
)

--- Pin the devices view to a part (an id), or with nil follow the cursor.
function view:set_pin(part: integer)
  on_graph(function() graph:set_pin(part) end)
end

-- Automation ------------------------------------------------------------------------------

--- The lanes that play on a part, by device and parameter: `lanes[device][key]`.
local function playing_lanes(part: objects.Part): {integer: {string: integer}}
  local out: {integer: {string: integer}} = {}
  if not part or part.automation == "off" then
    return out
  end
  for _, lane in ipairs(api.lane_list(part.id)) do
    if lane.target == "param" and lane.enabled and lane.point_count > 0 then
      out[lane.device] = out[lane.device] or {}
      out[lane.device][lane.param] = lane.id
    end
  end
  return out
end

-- The parameters each window of each seat last drew bound to a lane, by
-- their binding, for the live values (`view.live_values`), by seat and
-- window.
local bound: {integer: {integer: {string: Bound}}} = {}

--- Where a parameter sits and what it reads, at the song's position when a
--- lane moves it.
local function shown_value(p: types.ParamInfo, value: number, lane: integer): number, string
  if lane then
    local ok, v = pcall(api.lane_value_at, lane, api.transport_get().position) as (boolean, number)
    if ok and v then
      value = v
    end
  end
  local range = p.max - p.min
  return range ~= 0 and paw.params.fraction(p, value) or 0, paw.params.format(p, value)
end

--- What the live values carry for the parameters drawn bound (paw/scene.tl):
--- `params[bind]` is `{ fraction, text }`.
function view.live_values(): contracts.LiveValues
  local out: {string: {string: number | string | boolean}} = {}
  for _, wins in pairs(bound) do
    for _, binds in pairs(wins) do
      for bind, b in pairs(binds) do
        local fraction, text = shown_value(b.param, b.value, b.lane)
        out[bind] = {fraction = math.floor(fraction * 10000 + 0.5) / 10000, text = text}
      end
    end
  end
  return {params = out}
end

--- Whether it shows what moves on its own beside the bound parameters: an
--- effect's picture (gain reduction, loudness, a tuner's needle). A
--- window then gets it drawn again ten times a second while the song plays.
function view:moving(): boolean
  return self.geometry ~= nil and self.geometry.pictures == true
end
view.redraw_every = 100

-- Drawing ---------------------------------------------------------------------------------

--- Where the parts of a row of a panel `w` wide are: the name's width, the
--- slider's first column and width, the value's width, and the column of
--- the automate and learn buttons (nil when there is no room for them).
function view.layout(w: integer): Layout
  local tools = w >= 36 and w - 4 or nil
  local right = tools and tools - 1 or w - 1
  local name_w = math.min(12, math.max(4, w - 24))
  local value_w = 9
  local bar_at = 2 + name_w + 1
  return {
    name_w = name_w,
    bar_at = bar_at,
    bar = math.max(3, right - bar_at - value_w),
    value_w = value_w,
    tools = tools,
    right = right,
  }
end

--- A button of the heading of a device, `glyph` two columns wide at `x`.
local function tool(
  buf: Buf,
  x: integer,
  y: integer,
  glyph: string,
  icon: string,
  hit: contracts.HitAction,
  enabled: boolean,
  label: string
)
  buf:mark(
    "button",
    x,
    y,
    2,
    1,
    {
      text = glyph,
      style = enabled == false and "Faint" or "DeviceFormat",
      icon = icon,
      quiet = true,
      off = enabled == false,
      hit = hit,
      label = label,
    } as contracts.ButtonMark
  )
end

--- What a device says of itself in place of its power button, or nil when
--- it runs.
local function status_mark(d: types.Device): StatusMark
  local status = d.status
  if status == "loading" then
    return {text = "loading", style = "Warn", icon = "circle"}
  end
  if status == "offline" then
    return {text = "offline: o", style = "Dim", status = "offline", icon = "plugs"}
  end
  if status == "missing" then
    return {text = "not installed", style = "Error", icon = "warning"}
  end
  if status == "failed" then
    return {text = "did not load: gR restarts", style = "Error", status = "failed", icon = "warning"}
  end
  if d.stopped or status == "stopped" then
    return {text = "stopped: gR restarts", style = "Error", status = "stopped", icon = "warning"}
  end
end

--- The buttons of the heading that name where more of the device's sound
--- goes: its further outputs and its side-chain.
local function routing_chips(d: types.Device): {Chip}
  local chips: {Chip} = {}
  local further = #(d.ports and d.ports.outputs or {}) - 1
  local routed = 0
  for _ in pairs(d.outputs or {}) do
    routed = routed + 1
  end
  if further > 0 then
    chips[#chips + 1] = {text = string.format("outs %d/%d", routed, further), kind = "outputs"}
  end
  local sidechain = paw.routes.sidechain_text(d)
  if sidechain then
    chips[#chips + 1] = {text = "key " .. sidechain, kind = "sidechain"}
  end
  return chips
end

--- A device's heading on row `y`: its name and preset on the left; on the
--- right its power, its buttons and what it says of itself.
local function heading(
  buf: Buf, y: integer, w: integer, index: integer, d: types.Device, device_count: integer, chosen: boolean
)
  local g = paw.draw.g
  buf:mark("band", 0, y, w, 1, {off = d.bypass, selected = chosen or nil} as contracts.BandMark)
  buf:hit(0, y, w, 1, {kind = "row", index = index})
  local name = util.fit(d.name, math.max(1, w - 16)):gsub("%s+$", "")
  local style = d.bypass and "DeviceOff" or "DeviceName"
  buf:text(1, y, g.open .. " ", style)
  buf:mark(
    "label",
    3,
    y,
    api.str_width(name),
    1,
    {
      text = name,
      style = style,
      font = "title",
      strike = d.bypass,
      tone = d.bypass and "text_3" or "text",
      hit = {kind = "device", index = index, device = d.id},
    } as contracts.LabelMark
  )
  local after = 4 + api.str_width(name)
  -- The preset it holds, if one was loaded or saved; a caret when none was.
  -- Either opens the menu of presets.
  local preset = d.meta and d.meta.preset
  local room = w - 16 - api.str_width(name) - 6
  if preset is string and room > 3 then
    local preset_text = util.fit(preset, room):gsub("%s+$", "")
    buf:mark(
      "button",
      after,
      y,
      api.str_width(preset_text),
      1,
      {
        text = preset_text,
        style = "Param",
        menu = true,
        quiet = true,
        tone = "text_2",
        hit = {kind = "preset", device = d.id},
      } as contracts.ButtonMark
    )
    after = after + api.str_width(preset_text) + 1
  elseif room > 1 then
    buf:mark(
      "button",
      after - 1,
      y,
      2,
      1,
      {text = " " .. g.open, style = "Faint", menu = true, quiet = true, hit = {kind = "preset", device = d.id}}
        as contracts.ButtonMark
    )
    after = after + 2
  end
  -- What modules mark on the device (`paw.ui.layer("inspector", "device", ...)`):
  -- from `x`, `width` columns up to its on/off chip.
  paw.ui.paint("inspector", "device", {buf = buf, x = after, y = y, width = math.max(0, w - 6 - after), device = d.id})
  -- A device that is not running says so, and what brings it back.
  local mark = status_mark(d)
  local at: integer
  if mark then
    at = math.max(2, w - #mark.text - 1)
    buf:mark(
      "button",
      at,
      y,
      #mark.text,
      1,
      {
        text = mark.text,
        style = mark.style,
        quiet = true,
        tone = mark.style == "Error" and "error" or "text_3",
        icon = mark.icon,
        hit = mark.status and {kind = "status", device = d.id, status = mark.status} or nil,
      } as contracts.ButtonMark
    )
  else
    at = w - (d.bypass and 6 or 5)
    buf:mark(
      "power",
      at,
      y,
      d.bypass and 5 or 4,
      1,
      {on = not d.bypass, hit = {kind = "power", device = d.id}, label = "power of " .. d.name} as contracts.PowerMark
    )
  end
  if not mark then
    if d.format ~= "builtin" and at - #d.format - 1 > after then
      at = at - #d.format - 1
      buf:mark(
        "label",
        at,
        y,
        #d.format,
        1,
        {text = d.format, style = "DeviceFormat", font = "sans", tone = "text_3"} as contracts.LabelMark
      )
    end
    -- How much of it is heard, when not all of it: `+` `-` here change it.
    local wet = d.params.fx_wet
    if wet and wet < 100 then
      local text = string.format("wet %d%%", math.floor(wet + 0.5))
      if at - #text - 1 > after then
        at = at - #text - 1
        buf:mark("label", at, y, #text, 1, {text = text, style = "ParamValue", tone = "text_2"} as contracts.LabelMark)
      end
    end
    -- The part it listens to as its side-chain (`gS` chooses it), and how
    -- many of its further output pairs play somewhere (`O`): a click on
    -- either chooses in a menu.
    for _, chip in ipairs(routing_chips(d)) do
      local width = api.str_width(chip.text)
      if at - width - 1 > after then
        at = at - width - 1
        buf:mark(
          "button",
          at,
          y,
          width,
          1,
          {
            text = chip.text,
            style = "ParamValue",
            quiet = true,
            tone = "text_2",
            menu = true,
            hit = {kind = chip.kind, device = d.id},
          } as contracts.ButtonMark
        )
      end
    end
  end
  -- Its buttons, with the room left: away, down and up the chain, its window.
  local list: {{string, string, string, boolean}} = {
    {g.remove, "remove", "remove"},
    {g.move_down, "down", "down", d.index < device_count},
    {g.move_up, "up", "up", d.index > 1},
  }
  if d.editor ~= nil and d.format ~= "builtin" then
    list[#list + 1] = {g.editor, "window", "editor"}
  end
  for _, b in ipairs(list) do
    if at - 2 <= after then
      break
    end
    at = at - 2
    tool(buf, at, y, b[1], b[2], {kind = b[3], device = d.id}, b[4], b[3] .. " " .. d.name)
  end
end

--- A parameter's row `y`: its name, its slider and value, and its buttons.
local function param_row(
  buf: Buf,
  y: integer,
  lay: Layout,
  index: integer,
  row: Row,
  chosen: boolean,
  lanes: {integer: {string: integer}},
  binds: {string: Bound}
)
  local d, p = row.device, row.param
  buf:hit(0, y, lay.right, 1, {kind = "row", index = index})
  buf:mark(
    "label",
    2,
    y,
    lay.name_w,
    1,
    {
      text = p.name,
      style = chosen and "Bright" or row.host and "DeviceFormat" or "Param",
      font = "sans",
      capital = true,
      tone = chosen and "text" or row.host and "text_3" or "text_2",
      hit = {kind = "row", index = index},
    } as contracts.LabelMark
  )
  paw.ui.paint("inspector", "param", {buf = buf, x = 1, y = y, width = buf.width, device = d.id, param = p.key})
  local lane = lanes[d.id] and lanes[d.id][p.key]
  local fraction, text = shown_value(p, row.value, lane)
  local bind = lane and ("param:" .. d.id .. ":" .. p.key) or nil
  if bind then
    binds[bind] = {param = p, value = row.value, lane = lane}
  end
  buf:mark(
    "param",
    lay.bar_at,
    y,
    lay.right - lay.bar_at,
    1,
    {
      fraction = fraction,
      text = text,
      bar = lay.bar,
      steps = #p.choices > 0 and #p.choices or nil,
      centred = p.min < 0 and p.max > 0 or nil,
      dim = d.bypass or nil,
      bind = bind,
      style = chosen and "ParamBar" or "ParamBarDim",
      off_style = "ParamBarOff",
      value_style = chosen and "Bright" or "ParamValue",
      label = p.name .. " of " .. d.name,
      hit = {kind = "param", index = index, device = d.id, key = p.key, bar = lay.bar},
    } as contracts.ParamMark
  )
  if lay.tools then
    local learning = paw.learn.learning
    local waits = learning ~= nil and learning.device == d.id and learning.param == p.key
    local mapped = paw.learn.bound_params()[d.id .. ":" .. p.key] == true
    local learns = waits or mapped
    local automate_hit: contracts.HitAction = {kind = "automate", device = d.id, key = p.key}
    local learn_hit: contracts.HitAction = {kind = "learn", device = d.id, key = p.key}
    if chosen or lane ~= nil then
      buf:mark(
        "button",
        lay.tools,
        y,
        2,
        1,
        {
          text = "A",
          style = lane and "ParamBar" or "Faint",
          icon = "automate",
          quiet = true,
          on = lane ~= nil,
          hit = automate_hit,
        } as contracts.ButtonMark
      )
    else
      buf:hit(lay.tools, y, 2, 1, automate_hit)
    end
    if chosen or learns then
      buf:mark(
        "button",
        lay.tools + 2,
        y,
        2,
        1,
        {
          text = "L",
          style = learns and "ParamBar" or "Faint",
          icon = "learn",
          quiet = true,
          on = learns,
          hit = learn_hit,
        } as contracts.ButtonMark
      )
    else
      buf:hit(lay.tools + 2, y, 2, 1, learn_hit)
    end
  end
end

--- Where the part's sound goes, from row `y`: the add line, then (not
--- for the master) the part it plays into and its sends. Returns how many
--- rows that takes, with `draw` false to only count them.
local function footer(buf: Buf, y: integer, w: integer, part: objects.Part, draw: boolean): integer
  local g = paw.draw.g
  local routing = not part.master and paw.frontend.routing(part.id) or nil
  local n = 1 + (routing and 1 + #routing.sends or 0)
  if not draw then
    return n
  end
  buf:mark(
    "button",
    1,
    y,
    math.min(w - 2, 16),
    1,
    {
      text = "+ add a device",
      style = "EmptyKey",
      icon = "plus",
      hit = {kind = "add"},
      label = "add a device",
    } as contracts.ButtonMark
  )
  if not routing then
    return n
  end
  local out = util.fit(g.out .. " " .. routing.output, math.max(1, w - 12)):gsub("%s+$", "")
  buf:mark(
    "button",
    1,
    y + 1,
    api.str_width(out) + 2,
    1,
    {
      text = out .. " " .. g.open,
      style = "PartInfo",
      menu = true,
      hit = {kind = "output", part = part.id},
      label = "output",
    } as contracts.ButtonMark
  )
  if w >= 20 then
    buf:mark(
      "button",
      w - 8,
      y + 1,
      7,
      1,
      {text = "+ send", style = "PartInfo", icon = "plus", hit = {kind = "send_add", part = part.id}}
        as contracts.ButtonMark
    )
  end
  -- Each send: the part, its level on a slider, before the fader or not, and away.
  local name_w = math.min(10, math.max(4, w - 26))
  for i, send in ipairs(routing.sends) do
    local sy = y + 1 + i
    buf:mark(
      "label",
      1,
      sy,
      name_w,
      1,
      {
        text = util.fit(g.send .. " " .. send.name, name_w):gsub("%s+$", ""),
        style = "PartInfo",
        font = "sans",
        tone = "text_2",
      } as contracts.LabelMark
    )
    local level = string.format("%.1f dB", send.level)
    local width = math.max(4, w - name_w - 2 - 6 - 1)
    buf:mark(
      "param",
      name_w + 2,
      sy,
      width,
      1,
      {
        fraction = util.clamp((send.level + 60) / 66, 0, 1),
        text = level,
        bar = math.max(3, width - 9),
        style = "ParamBarDim",
        off_style = "ParamBarOff",
        value_style = "ParamValue",
        hit = {kind = "send", part = part.id, index = i, bar = math.max(3, width - 9)},
        label = "send to " .. send.name,
      } as contracts.ParamMark
    )
    buf:mark(
      "button",
      w - 5,
      sy,
      3,
      1,
      {
        text = "pre",
        style = send.pre and "Bright" or "Faint",
        on = send.pre,
        hit = {kind = "send_pre", part = part.id, index = i},
      } as contracts.ButtonMark
    )
    buf:mark(
      "button",
      w - 2,
      sy,
      2,
      1,
      {
        text = g.remove,
        style = "Faint",
        icon = "remove",
        quiet = true,
        hit = {kind = "send_remove", part = part.id, index = i},
      } as contracts.ButtonMark
    )
  end
  return n
end

--- A row of a split, a rack or a branch: its heading, a macro, a link,
--- or the gain or the pan of a branch.
local function chain_row(buf: Buf, y: integer, w: integer, lay: Layout, index: integer, row: Row, chosen: boolean)
  buf:hit(0, y, w, 1, {kind = "row", index = index})
  local function slider(name: string, fraction: number, text: string, label: string)
    buf:mark(
      "label",
      2,
      y,
      lay.name_w,
      1,
      {
        text = name,
        style = chosen and "Bright" or "Param",
        font = "sans",
        capital = true,
        tone = chosen and "text" or "text_2",
      } as contracts.LabelMark
    )
    buf:mark(
      "param",
      lay.bar_at,
      y,
      lay.right - lay.bar_at,
      1,
      {
        fraction = fraction,
        text = text,
        bar = lay.bar,
        style = chosen and "ParamBar" or "ParamBarDim",
        off_style = "ParamBarOff",
        value_style = chosen and "Bright" or "ParamValue",
        label = label,
      } as contracts.ParamMark
    )
  end
  if row.macro then
    local m = row.macro
    slider(m.name, m.value, string.format("%d %%", math.floor(m.value * 100 + 0.5)), "macro " .. m.name)
  elseif row.modulator then
    local m = row.modulator
    local words: {string} = {}
    for k, v in pairs(m.values or {}) do
      words[#words + 1] = k .. " " .. tostring(v)
    end
    table.sort(words)
    local name = (m.name and m.name ~= "") and m.name or m.kind
    buf:text(
      2,
      y,
      util.fit("~ " .. name .. "  " .. table.concat(words, "  "), math.max(1, w - 3)),
      chosen and "Bright" or "Param"
    )
  elseif row.link then
    local link = row.link
    local d = api.device_get(link.device)
    local found = paw.chain.find(row.container.chain_split and {root = row.container.chain_split}, link.source)
    local source = "?"
    if found and found.macro then
      source = found.macro.name
    elseif found and found.modulator then
      source = found.modulator.name ~= "" and found.modulator.name or found.modulator.kind
    end
    local text = string.format("↳ %s: %s.%s %+d %%", source, d.name, link.param, math.floor(link.depth * 100 + 0.5))
    buf:text(2, y, util.fit(text, math.max(1, w - 3)), "Dim")
  elseif row.field == "gain" then
    local gain = row.branch.gain or 0
    slider(
      "gain", util.clamp((gain + 60) / 72, 0, 1), string.format("%.1f dB", gain), "gain of " .. row.place.node.name
    )
  elseif row.field == "pan" then
    local pan = row.branch.pan or 0
    slider("pan", (pan + 1) / 2, string.format("%d", math.floor(pan * 100 + 0.5)), "pan of " .. row.place.node.name)
  else
    local place = row.container or row.place
    local node = place.node
    local kind = row.container and (node.kind == "rack" and "rack" or place.chain_split.kind .. " split") or "branch"
    local words = row.container
      and string.format("%s · %d device%s", kind, node.devices, node.devices == 1 and "" or "s") or kind
    buf:mark("band", 0, y, w, 1, {selected = chosen or nil} as contracts.BandMark)
    buf:text(
      1, y, paw.draw.g.open .. " " .. util.fit(node.name, math.max(1, w - 4 - api.str_width(words) - 2)), "DeviceName"
    )
    buf:text(math.max(2, w - 1 - api.str_width(words)), y, words, "DeviceFormat")
    if node.warn then
      buf:text(1, y, paw.draw.g.open, "Warn")
    end
  end
end

--- The scroll that puts the heading of a device, a container or a
--- branch at the top of the list when `scroll` does, else 0: the list
--- may end in empty rows under the last device so that its rows show
--- under its title.
local function heading_on_top(rows: {Row}, scroll: integer): integer
  local row = rows[scroll + 1]
  local on_top = row
    and not row.param
    and not row.picture
    and not row.macro
    and not row.modulator
    and not row.link
    and not row.field
  return on_top and scroll or 0
end

function view:render(buf: Buf, ctx: contracts.RenderContext)
  local g = paw.draw.g
  local part = self:part()
  local rows, row_now, place, _, moved = current(self)
  if moved then
    self.scroll = row_now - 1
  end
  local device_count = part and #api.part_get(part.id).devices or 0
  local inner = paw.ui.titlebar(
    buf,
    {
      name = "Inspector",
      context = place and place.node.name or nil,
      right = place and place.node.warn and "plays branch 1" or nil,
    }
  )
  if ctx.focused then
    buf:fill(0, 0, buf.width, 1, nil, "TitleBarSel")
  end
  local w, h = inner.width, inner.height
  -- The bound parameters of this window, kept apart from its other windows'.
  local mine = bound[paw.seats.current] or {}
  bound[paw.seats.current] = mine
  for id in pairs(mine) do
    if not paw.layout.alive(id) then
      mine[id] = nil
    end
  end
  local binds: {string: Bound} = {}
  mine[ctx.win and ctx.win.id or 0] = binds
  -- Where the part's sound goes, after the chain, when there is room for
  -- it and three rows of the chain above.
  local foot = part and footer(inner, 0, w, part, false) or 0
  if foot > 0 and h - foot - 1 < 3 then
    foot = h >= 5 and 1 or 0
  end
  if #rows == 0 then
    inner:text(2, 1, "No devices.", "Empty")
    inner:text(2, 3, "a", "EmptyKey")
    inner:text(5, 3, "add one", "Empty")
    self.geometry = {list = 0, foot = 5}
    if foot > 0 and h > 6 then
      footer(inner, 5, w, part, true)
    end
    return
  end
  local list = math.max(1, h - (foot > 0 and foot + 1 or 0))
  local cursor_row = math.tointeger(util.clamp(row_now, 1, #rows))
  if cursor_row <= self.scroll then
    self.scroll = cursor_row - 1
  end
  if cursor_row > self.scroll + list then
    self.scroll = cursor_row - list
  end
  self.scroll = math.tointeger(util.clamp(self.scroll, 0, math.max(0, #rows - list, heading_on_top(rows, self.scroll))))
  local lay = view.layout(w)
  local lanes = playing_lanes(part)
  local drawn, drawn_pictures = 0, false
  for y = 0, list - 1 do
    local index = y + 1 + self.scroll
    local row = rows[index]
    if not row then
      break
    end
    drawn = y + 1
    local chosen = index == cursor_row and ctx.focused
    local d = row.device
    -- The row of the keyboard's cursor, lit under what is drawn there.
    if chosen then
      inner:fill(0, y, w, 1, " ", "Selected")
    end
    if row.picture then
      -- Drawn whole from its first row, or from the top when scrolled into it.
      inner:hit(0, y, w, 1, {kind = "row", index = index})
      drawn_pictures = drawn_pictures or row.picture ~= empty_note
      if row.line == 1 or y == 0 then
        local box = inner:sub(2, y - (row.line - 1), math.max(1, w - 3), row.picture.rows)
        row.picture.draw(box, d, chosen)
      end
    elseif not d then
      chain_row(inner, y, w, lay, index, row, chosen)
    elseif not row.param then
      heading(inner, y, w, index, d, device_count, chosen)
    else
      param_row(inner, y, lay, index, row, chosen, lanes, binds)
    end
    if chosen then
      inner:text(0, y, g.mark, "SelectedMark")
    end
  end
  self.geometry = {list = list, foot = foot > 0 and drawn + 1 or nil, lay = lay, pictures = drawn_pictures}
  if foot > 0 then
    footer(inner, drawn + 1, w, part, true)
  end
end

--- Move the selected parameter by `steps` out of 100 across its range.
function view:adjust(steps: number)
  local row = self:rows()[self.row]
  if not row then
    return
  end
  if row.picture then
    return
  end
  local h = {part = self:part_id()}
  -- A macro moves by a step of its range; a branch's gain by a dB, its pan
  -- by a step of 1 %.
  if row.macro then
    paw.chain.set(h, row.macro.id, {value = util.clamp(row.macro.value + steps / 100, 0, 1)})
    return
  elseif row.link then
    view.depth(row.link, steps)
    return
  elseif row.modulator then
    local m = row.modulator
    local values = m.values or {}
    local key: string
    if values.sync then
      key = nil
    elseif m.kind == "lfo" or m.kind == "random" then
      key = "rate"
    elseif m.kind == "follower" then
      key = "release"
    end
    if not key then
      paw.notify(
        "+ and - change the rate of an LFO or a random source, and the release of a follower: :mod edits the rest",
        "warn"
      )
      return
    end
    local kept = values[key]
    local now: number = kept is number and kept or (key == "release" and 200 or (m.kind == "lfo" and 1 or 4))
    local value = key == "release" and math.max(0, now + 10 * steps) or util.clamp(now + steps / 10, 0.01, 50)
    paw.chain.set(h, m.id, {values = {[key] = value}})
    return
  elseif row.field == "gain" then
    paw.chain.set(h, row.branch.id, {gain = util.clamp((row.branch.gain or 0) + steps, -60, 12)})
    return
  elseif row.field == "pan" then
    paw.chain.set(h, row.branch.id, {pan = util.clamp((row.branch.pan or 0) + steps / 100, -1, 1)})
    return
  elseif not row.device then
    return
  end
  -- On the device's own line: its wet/dry mix.
  if not row.param then
    local wet = api.device_get(row.device.id).params.fx_wet
    if wet then
      api.device_set_param(row.device.id, "fx_wet", util.clamp(wet + steps, 0, 100))
    end
    return
  end
  -- The value now, not the row's: the rows are kept until the screen is
  -- drawn again, and keys typed faster than that (a macro, `.`) each count.
  local p = row.param
  local params = paw.params
  local carried = view.members ~= nil
  local targets, gone = view.targets(row)
  local changed = 0
  for _, id in ipairs(view.members or {row.device.id}) do
    local now = id == row.device.id and view.value(row) or targets[id][p.key]
    if now then
      api.device_set_param(id, p.key, params.step(p, now, steps))
      changed = changed + 1
    end
  end
  if carried then
    paw.notify(view.say_changed(p.name, changed, gone))
  end
end

--- Change the depth of the link `link` by `steps` out of 100, from -100 %
--- to 100 %, as one undo step, and say so.
function view.depth(link: types.ChainLink, steps: number)
  local depth = util.clamp(link.depth + steps / 100, -1, 1)
  paw.chain.link({part = view:part_id()}, link.source, link.device, link.param, depth)
end

--- The links that move the parameter of a parameter row.
function view:links_of(row: Row): {types.ChainLink}
  local out: {types.ChainLink} = {}
  local chain = row and row.param and api.chain_get({part = self:part_id()})
  local function walk(split: types.ChainSplit)
    for _, link in ipairs(split.links or {}) do
      if link.device == row.device.id and link.param == row.param.key then
        out[#out + 1] = link
      end
    end
    for _, b in ipairs(split.branches) do
      for _, n in ipairs(b.nodes) do
        if n.split then
          walk(n.split)
        end
      end
    end
  end
  if chain then
    walk(chain.root)
  end
  return out
end

--- The second value of the selected row: the depth of a link, or of the
--- one link of a parameter.
function view:second(steps: number)
  local row = self:rows()[self.row]
  local link = row and row.link
  if not link and row and row.param then
    local links = self:links_of(row)
    if #links > 1 then
      paw.notify("more links move " .. row.param.name .. ": change each on its row under the container", "warn")
      return
    end
    link = links[1]
  end
  if not link then
    paw.notify("no link here: ] and [ change the depth of a link", "warn")
    return
  end
  view.depth(link, steps)
end

--- A parameter row's value as it is now.
function view.value(row: Row): number
  return api.device_get(row.device.id).params[row.param.key]
end

function view:selected(): objects.Device, Row
  local row = self:rows()[self.row]
  return row and row.device and paw.device(row.device.id) or nil, row
end

-- The float -------------------------------------------------------------------------------

--- The inspector is a window under the graph on a screen with this many
--- rows or more. With less, the graph keeps the rows, and the inspector
--- floats over it when it gets the keys (`paw.ui.focus`).
view.hide_below = 24

--- Whether the inspector floats now.
local function floating(): boolean
  return paw.ui.float ~= nil and paw.ui.float.name == "inspector"
end

--- Float the inspector over all of the screen.
function view.float_full()
  local width, height = paw.ui.size()
  paw.ui.open("inspector", {width = width - 2, height = height - 2})
end

--- Close the float of the inspector. False when it does not float.
function view.close_float(): boolean
  if not floating() then
    return false
  end
  paw.ui.close()
  return true
end

paw.ui.view("inspector", view)
return Inspector
