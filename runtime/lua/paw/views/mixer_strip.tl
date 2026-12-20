--- One column of the mixer (paw/views/mixer.tl): the strip of a part, a
--- bus, a VCA or the master. Top to bottom: the name on a plate in the
--- part's colour; where it plays into, its first devices and its sends when
--- there is room; a row that says what the column is (`bus`, `⧉`) with
--- the counts of its devices and sends; the level meters for both sides
--- beside the fader, with the loudest of late held, a clip light on top and
--- 0 dB marked on the fader's rail; the peak and the fader in dB; the pan;
--- and the switches of its kind (paw/head_kind.tl).
---
--- A column is drawn again only when what it shows changes: its cells are
--- kept (`buf:keep`) by a key of all that it reads, with its hit regions.
--- The meters and the peak are live parts: they are marked on each draw.
local api = require("paw.api")
local util = require("paw.util")
local graph = require("paw.graph")
local head_kind = require("paw.head_kind")
local kernel = require("paw.events.kernel")
local options = require("paw.options")
local type types = require("paw.types")
local type contracts = require("paw.contracts")

local type Buf = contracts.Buf
local type Hit = contracts.HitAction
local type Part = types.Part

--- A row of a strip that `j` `k` move along (paw/mixer_rows.tl): an
--- insert, a send, the fader, the pan or a switch.
local record Row
  key: string
  kind: string
  index: integer
  device: integer
  send: types.Send
  field: string
end

--- Where each piece of a drawn column is, in the lines and columns of the
--- mixer's body, for the pointer and for `mark_row`.
local record Placed
  x: integer
  w: integer
  id: integer
  y: integer
  output: integer
  devices: integer
  slots: integer
  sends: integer
  compact: integer
  fader: integer
  rows: integer
  vol: integer
  pan: integer
  pan_w: integer
  chips: integer
  chip_gap: integer
  --- The switches of the column, in the order of its chips.
  flags: {string}
end

--- A hit region of a kept column, to give again when its cells come back.
local record KeptHit
  x: integer
  y: integer
  w: integer
  h: integer
  action: Hit
end

--- What a column drew, kept: the key it was drawn from, its places and
--- its hit regions.
local record Kept
  key: string
  placed: Placed
  hits: {KeptHit}
end

--- What `draw` takes: the part, its place among the columns (nil for the
--- master), whether the cursor is on it, the row of the cursor there, the
--- column's width with its gap, the mark before its name (`▸` on a folded
--- group), and the first line of the strip: the line under the brackets.
--- How much a strip shows goes by the height of the whole mixer.
--- The volume and the pan that a strip shows, and whether a lane drives
--- the volume.
local record Shown
  volume: number
  pan: number
  driven: boolean
end

local record Column
  part: Part
  --- What the strip shows of the values of the part, read once for each
  --- draw by `M.draw`.
  shown: Shown
  index: integer
  selected: boolean
  here: Row
  width: integer
  mark: string
  top: integer
end

--- What `draw_lane` takes: the node of a lane strip, the part that owns
--- it, whether the cursor is on it, the column's width with its gap and
--- the first line of the strip.
local record LaneColumn
  node: types.GraphNode
  part: Part
  index: integer
  selected: boolean
  width: integer
  top: integer
end

local record M
  type Row = Row
  type Placed = Placed
  type Column = Column
  type LaneColumn = LaneColumn
  --- How many columns the mixer drew since paw started: tests count work
  --- with it. A kept column does not count.
  draws: integer
  fader_position: function(volume: number): number
  fader_volume: function(position: number): number
  fader_row: function(volume: number, rows: integer): integer
  above_fader: function(height: integer): integer
end
M.draws = 0

--- The fader's travel: most of it is the top twenty decibels, as on a desk.
--- Where the cap is for a level, from 0 at the bottom to 1 at the top, and
--- the level for a place.
function M.fader_position(volume: number): number
  return paw.draw.fader_position(volume)
end
function M.fader_volume(position: number): number
  return util.clamp(position, 0, 1) ^ (1 / 2.5) * 66 - 60
end
function M.fader_row(volume: number, rows: integer): integer
  return math.floor(M.fader_position(volume) * (rows - 1) + 0.5)
end

--- The rows of a strip `height` tall that name its devices: none (they fold
--- into one row that counts them), or four, the last saying how many more.
local function device_rows(height: integer): integer
  return height >= 20 and 4 or 0
end

--- The rows above the fader, for a strip `height` tall: the most any kind of
--- strip (a part, a VCA, the master) fills there. Every strip starts its
--- fader on this row, so that one scale on the left serves them all.
function M.above_fader(height: integer): integer
  local plain = 1 + (height >= 14 and 1 or 0) + device_rows(height) + (height >= 12 and 1 or 0) + (
    height >= 10 and height < 24 and 1 or 0
  ) + (height >= 24 and 2 or 0)
  local vca = 1 + (height >= 12 and 3 or 0) + (height >= 24 and 2 or 0)
  return math.max(plain, vca)
end

--- The macros of the root of the chain of the part `id` on its strip: the
--- first with its value, and how many more. Nil when it has none.
local function macro_words(id: integer): string
  local ok, chain = pcall(api.chain_get, {part = id}) as (boolean, types.Chain)
  local macros = ok and chain and chain.root.macros or {}
  local m = macros[1]
  if not m then
    return nil
  end
  local more = #macros > 1 and (" +" .. (#macros - 1)) or ""
  return string.format("%s %d%%%s", m.name, math.floor(m.value * 100 + 0.5), more)
end

local part_name = api.part_get as function(integer, string): string

--- The name of a part, or `?` for one that is gone.
local function name_of(id: integer): string
  local ok, name = pcall(part_name, id, "name")
  return ok and name or "?"
end

--- The names of the VCAs that move a part: `Rhythm, Drive`.
local function vca_words(id: integer): string
  local names: {string} = {}
  for i, other in ipairs(paw.vca.of(id)) do
    names[i] = name_of(other)
  end
  return table.concat(names, ", ")
end

--- The names of the parts under the VCA `id`, which its column draws.
local function member_words(id: integer): string
  local names: {string} = {}
  for i, member in ipairs(paw.vca.members(id)) do
    names[i] = name_of(member)
  end
  return table.concat(names, ", ")
end

local SEND_NAME = 3

--- The first characters of `text` that fit in `cells` cells.
local function first_cells(text: string, cells: integer): string
  local out, used = {}, 0
  for ch in text:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
    used = used + api.str_width(ch)
    if used > cells then
      break
    end
    out[#out + 1] = ch
  end
  return table.concat(out)
end

--- A send in a few cells: `↗Rev -9`.
local function send_text(send: types.Send): string
  return paw.draw.g.send
    .. first_cells(name_of(send.target), SEND_NAME)
    .. " "
    .. string.format("%g", math.floor(send.level + 0.5))
end

--- A device in a few cells: its name, after `◌` when it is bypassed.
local function device_text(id: integer): string, types.Device
  local ok, d = pcall(api.device_get, id)
  if not ok then
    return "?", nil
  end
  return (d.bypass and paw.draw.g.bypass or " ") .. d.name, d
end

--- The words of the row under the name that says what a column is: `bus`
--- on a bus, `⧉` on the return row of a subproject, then how many devices
--- it has, how many parts it sends to (`↗1`), how many sends feed it
--- (`←2`), and `F` when it is frozen: `bus 1 ←2`. A strip with rows of
--- its own for the devices or the sends leaves their count out.
function M.info_words(t: Part, devices_shown?: boolean, sends_shown?: boolean): string
  local g = paw.draw.g
  local words: {string} = {}
  local role = graph.role(t.id)
  if role == "bus" then
    words[#words + 1] = "bus"
  elseif paw.nest.returns(t.id) then
    words[#words + 1] = (g.nest:gsub("%s", ""))
  end
  if #(t.devices or {}) > 0 and not devices_shown then
    words[#words + 1] = tostring(#t.devices)
  end
  if #(t.sends or {}) > 0 and not sends_shown then
    words[#words + 1] = g.send .. #t.sends
  end
  local sends_in = role == "bus" and graph.sends_in(t.id) or 0
  if sends_in > 0 then
    words[#words + 1] = g.send_in .. sends_in
  end
  local frozen = not t.master and paw.freeze.state(t.id) as string
  if frozen then
    words[#words + 1] = frozen == "frozen" and "F" or "f"
  end
  return table.concat(words, " ")
end

--- What the devices are called changes with an event of a device, not of
--- the part: the generation of what the device rows read.
local devices_seen = 0
local function devices_changed()
  devices_seen = devices_seen + 1
end
paw.on(kernel.device_changed, devices_changed)
paw.on(kernel.device_ready, devices_changed)
paw.on(kernel.project_loaded, devices_changed)

--- The glyphs and colors of a column follow the options: the generation of
--- the options that the kept cells read.
local options_seen = 0
local option_reads = options.watch(
  {"ascii", "termcolors", "termpalette"}, function() options_seen = options_seen + 1 end
)

--- All that a column reads, as text: when it is the same, the kept cells
--- are the same.
--- The volume and the pan that the strip of `t` shows: the value of a
--- lane at the playhead when a lane drives them (the lane is on and has
--- points, and the automation of the part is not off), else the value of
--- the part. `driven` is true when a lane drives the volume. The kernel's
--- strip reads the same (`Session::lane_value`).
local function shown_values(t: Part): Shown
  local shown: Shown = {volume = t.volume, pan = t.pan or 0, driven = false}
  if t.automation == "off" then
    return shown
  end
  local beat: number
  for _, lane in ipairs(api.lane_list(t.id)) do
    local target = lane.target as string
    if lane.enabled and (target == "volume" or target == "pan") then
      if not beat then
        local _, at = api.transport_playhead()
        beat = at
      end
      local value = api.lane_value_at(lane.id, beat)
      if value and target == "volume" and not shown.driven then
        shown.volume, shown.driven = value, true
      elseif value and target == "pan" then
        shown.pan = value
      end
    end
  end
  return shown
end

local function key_of(c: Column, full: integer): string
  local t = c.part
  local role = graph.role(t.id)
  local list: {string} = {
    tostring(t.id),
    tostring(c.index),
    tostring(c.selected),
    c.here and c.here.key or "",
    tostring(c.width),
    tostring(full),
    c.mark or "",
    tostring(c.top),
    t.name,
    t.color or "",
    string.format("%.4f %.4f %s", c.shown.volume, c.shown.pan, tostring(c.shown.driven)),
    tostring(t.mute) .. tostring(t.solo) .. tostring(t.armed) .. tostring(t.monitor),
    tostring(role),
    M.info_words(t),
    t.output and name_of(t.output) or "",
    table.concat(t.devices or {}, ","),
    tostring(devices_seen),
    tostring(options_seen),
    vca_words(t.id),
    role == "vca" and member_words(t.id) or "",
    macro_words(t.id) or "",
  }
  for _, send in ipairs(t.sends or {}) do
    list[#list + 1] = send_text(send)
  end
  return table.concat(list, "\0")
end

--- What one draw of a column records: its places and its hit regions.
local record Drawn
  placed: Placed
  hits: {KeptHit}
end

local function hit(buf: Buf, drawn: Drawn, x: integer, y: integer, w: integer, h: integer, action: Hit)
  buf:hit(x, y, w, h, action)
  drawn.hits[#drawn.hits + 1] = {x = x, y = y, w = w, h = h, action = action}
end

--- A mark whose props have a hit region: kept with the column.
local function mark(
  buf: Buf, drawn: Drawn, role: string, x: integer, y: integer, w: integer, h: integer, props: contracts.MarkProps
)
  buf:mark(role, x, y, w, h, props)
  if props.hit then
    drawn.hits[#drawn.hits + 1] = {x = x, y = y, w = w, h = h, action = props.hit}
  end
end

--- The rows where the strip names where it plays into, its devices, the
--- VCAs it is under and its sends, from `y`. Returns the row after them.
local function upper_rows(buf: Buf, drawn: Drawn, c: Column, height: integer, y: integer): integer
  local g = paw.draw.g
  local t, p = c.part, drawn.placed
  local x, w, id = p.x, p.w, t.id
  local vca = graph.role(id) == "vca"
  if not vca and height >= 14 then
    p.output = y
    if t.master then
      buf:text(x + 1, y, util.fit(g.out .. " out", w - 1), "PartIndex")
    else
      local button: contracts.ButtonMark = {
        text = g.out .. " " .. (t.output and name_of(t.output) or "Master"),
        style = "PartInfo",
        hit = {kind = "output", part = id},
      }
      mark(buf, drawn, "button", x + 1, y, w - 1, 1, button)
    end
    y = y + 1
  end
  if vca and height >= 12 then
    local members = paw.vca.members(id)
    for i = 1, 3 do
      local name = members[i] and name_of(members[i])
      if i == 3 and #members > 3 then
        name = "+" .. (#members - 2) .. " more"
      end
      buf:text(x + 1, y, util.fit(name or (i == 1 and "no parts" or ""), w - 1), name and "PartInfo" or "PartIndex")
      y = y + 1
    end
  elseif device_rows(height) > 0 then
    p.devices, p.slots = y, device_rows(height)
    local list = t.devices or {}
    for i = 1, p.slots do
      local device = list[i]
      local text, d: string, types.Device
      if device then
        text, d = device_text(device)
      end
      if d and i == p.slots and #list > i then
        local here = c.here
        local at = here and here.kind == "insert" and here.index >= i and here.index or nil
        local more = "+" .. (#list - i + 1) .. " more"
        local button: contracts.ButtonMark = {
          text = at and device_text(list[at]) or more,
          style = "PartInfo",
          hit = {kind = "insert", part = id, index = at or i},
        }
        mark(buf, drawn, "button", x + 1, y, w - 1, 1, button)
      elseif d then
        local button: contracts.ButtonMark = {
          text = text,
          style = d.bypass and "PartIndex" or "PartInfo",
          off = d.bypass,
          hit = {kind = "insert", part = id, index = i},
        }
        mark(buf, drawn, "button", x + 1, y, w - 1, 1, button)
      else
        buf:text(x + 1, y, util.fit(i == 1 and g.dot or "", w - 1), "PartIndex")
      end
      y = y + 1
    end
  end
  if not vca and not t.master and height >= 12 then
    local words = vca_words(id)
    local macros = words == "" and macro_words(id) or nil
    if words ~= "" then
      buf:text(x + 1, y, util.fit("vca " .. words, w - 1), "PartInfo")
    elseif macros then
      buf:text(x + 1, y, util.fit(macros, w - 1), "PartInfo")
    end
    y = y + 1
  end
  if height >= 24 then
    p.sends = y
    for i = 1, 2 do
      local send = (t.sends or {})[i]
      if send then
        local button: contracts.ButtonMark = {
          text = send_text(send),
          style = "PartInfo",
          hit = {kind = "send", part = id, index = i},
        }
        mark(buf, drawn, "button", x + 1, y, w - 1, 1, button)
      end
      y = y + 1
    end
  end
  return y
end

--- The row that says what the column is and counts its devices and sends,
--- or names the one the cursor is on when the strip has no room for
--- their own rows: they are rows of the strip for `j` `k`, and must show.
local function info_row(buf: Buf, drawn: Drawn, c: Column, full: integer, y: integer)
  local t, p = c.part, drawn.placed
  if graph.role(t.id) == "vca" or full < 10 then
    return
  end
  local here = c.here
  local text: string
  if here and here.kind == "insert" and not p.devices then
    text = device_text((t.devices or {})[here.index])
  elseif here and here.kind == "send" and not p.sends then
    text = send_text((t.sends or {})[here.index])
  else
    text = M.info_words(t, p.devices ~= nil, p.sends ~= nil)
  end
  if text == "" then
    return
  end
  p.compact = y
  buf:text(p.x + 1, y, util.fit(text, p.w - 1), "PartInfo")
end

--- The meters and the peak of a column: live parts, marked on each draw
--- with the levels of now.
local function live_marks(buf: Buf, p: Placed)
  local id = p.id
  local left, right, hold, clipped = paw.draw.part_peak(id)
  local meter: contracts.MeterMark = {
    levels = {left, right},
    hold = hold,
    clipped = clipped,
    bind = "meter:" .. id,
  }
  buf:mark("meter", p.x + 1, p.fader, 2, p.rows, meter)
  buf:hit(p.x + 1, p.fader, 2, 1, {kind = "peak", part = id})
  local peak_w = math.min(5, p.w - 1)
  local peak: contracts.PeakMark = {
    hold = hold,
    clipped = clipped,
    bind = "meter:" .. id,
    hit = {kind = "peak", part = id},
  }
  buf:mark("peak", p.x + p.w - peak_w, p.fader + p.rows, peak_w, 1, peak)
end

--- The fader, the volume, the pan and the switches, from line `y` of the
--- strip's `height`.
local function lower_rows(buf: Buf, drawn: Drawn, c: Column, area: integer, y: integer)
  local t, p = c.part, drawn.placed
  local x, w, id = p.x, p.w, t.id
  local volume, pan, driven = c.shown.volume, c.shown.pan, c.shown.driven
  local rows = math.max(1, area - y - 4)
  p.fader, p.rows = y, rows
  hit(buf, drawn, x, y, w, rows, {kind = "fader", part = id})
  local fader: contracts.FaderMark = {
    at = M.fader_position(volume),
    zero = M.fader_position(0),
    value = volume,
    selected = c.selected,
  }
  buf:mark("fader", x + math.floor(w / 2), y, 3, rows, fader)
  y = y + rows
  local vol = paw.draw.db_text(volume) .. (driven and " A" or "")
  hit(buf, drawn, x, y + 1, w, 1, {kind = "volume", part = id})
  local label: contracts.LabelMark = {
    text = vol,
    style = c.selected and "Bright" or "PartInfo",
    tone = c.selected and "text" or "text_2",
  }
  buf:mark("label", x + w - #vol, y + 1, #vol, 1, label)
  local pan_w = math.min(7, w - 1)
  local vca = graph.role(id) == "vca"
  if not vca then
    local knob: contracts.KnobMark = {value = pan, hit = {kind = "pan", part = id}}
    mark(buf, drawn, "knob", x + 1, y + 2, pan_w, 1, knob)
  end
  p.vol, p.pan, p.pan_w, p.chips = y + 1, y + 2, pan_w, y + 3
  p.chip_gap = w >= 8 and 1 or 0
  local fields = t as {string: boolean}
  local looks: {string: {string, string, string}} = {
    mute = {"M", "Mute", "mute"},
    solo = {"S", "Solo", "solo"},
    armed = {"R", "Armed", "rec"},
    monitor = {"I", "Monitor", "play_on"},
  }
  p.flags = {}
  for i, flag in ipairs(head_kind.flags(id)) do
    local look = looks[flag as string]
    p.flags[i] = flag as string
    local switch: contracts.SwitchMark = {
      letter = look[1],
      on = fields[flag as string] == true,
      style = look[2],
      tone = look[3],
      hit = {kind = "flag", part = id, flag = flag as string},
    }
    mark(buf, drawn, "switch", x + 1 + (i - 1) * (1 + p.chip_gap), y + 3, 1, 1, switch)
  end
  if vca then
    buf:text(x + 1, y + 2, "vca", "PartIndex")
  elseif t.master then
    buf:text(x + 1, y + 3, "master", "PartIndex")
  end
end

--- The `M` and `S` switches of a folder at `x` on its second line: lit
--- when all its parts have the switch on, in lower case when some have.
local function folder_switches(buf: Buf, drawn: Drawn, id: integer, x: integer)
  local looks: {{string, string, string}} = {{"mute", "M", "Mute"}, {"solo", "S", "Solo"}}
  for i, look in ipairs(looks) do
    local flag = look[1]
    local on, some = head_kind.chip(id, flag as head_kind.Flag, false)
    local switch: contracts.SwitchMark = {
      letter = some and look[2]:lower() or look[2],
      on = on,
      style = look[3],
      tone = flag,
      hit = {kind = "flag", part = id, flag = flag},
    }
    mark(buf, drawn, "switch", x + (i - 1) * 2, 1, 1, 1, switch)
  end
end

--- Draw a column at `x` from scratch, from line `c.top` of the mixer's
--- body `buf`.
local function fresh(buf: Buf, x: integer, c: Column): Drawn
  M.draws = M.draws + 1
  local t = c.part
  local w = c.width - 1
  local full = buf.height
  local area = full - c.top
  local drawn: Drawn = {placed = {x = x, w = w, id = t.id}, hits = {}}
  local body = buf:sub(0, c.top, buf.width, area)
  body:fill(x, 0, w, area, " ", c.selected and "PartHeaderSel" or "PartHeader")
  hit(body, drawn, x, 0, w, area, {kind = "strip", part = t.id})
  local hue = paw.draw.part_hue(t)
  local chip: contracts.ChipMark = {
    text = (c.mark or "") .. t.name,
    style = c.selected and hue.title_cur or hue.plate,
    selected = c.selected,
    color = paw.draw.part_colour(t),
    number = c.index,
  }
  body:mark("chip", x, 0, w, 1, chip)
  if graph.is_folder(t.id) then
    drawn.placed.fader, drawn.placed.rows = area, 0
    body:text(x + 1, 1, util.fit("sum", w - 1), "PartInfo")
    if w >= 8 then
      folder_switches(body, drawn, t.id, x + 5)
    end
    return drawn
  end
  local y = upper_rows(body, drawn, c, full, 1)
  info_row(body, drawn, c, full, y)
  lower_rows(body, drawn, c, area, M.above_fader(full))
  return drawn
end

--- What a column kept by the place of its cells on the screen.
local kept: {string: Kept} = {}

--- Stop to hear the options that a column read, and drop the kept cells:
--- the next draw reads and hears them again. A test that draws leaves the
--- options heard, and the kernel then counts a Lua turn for each change.
function M.forget_reads()
  option_reads:forget()
  for place in pairs(kept) do
    kept[place] = nil
  end
end

--- The places of `p` in the lines of the mixer's body: `top` lines down.
local function moved(p: Placed, top: integer): Placed
  local out: Placed = {}
  for k, v in pairs(p as {string: integer}) do
    (out as {string: integer})[k] = v
  end
  out.flags = p.flags
  for _, k in ipairs({"y", "output", "devices", "sends", "compact", "fader", "vol", "pan", "chips"}) do
    local v = (p as {string: integer})[k]
    if v then
      (out as {string: integer})[k] = v + top
    end
  end
  return out
end

--- Draw the column of `c.part` at `x` of the mixer's body `buf`, from its
--- kept cells when nothing that it shows changed. Returns where its pieces
--- are, in the lines of `buf`.
function M.draw(buf: Buf, x: integer, c: Column): Placed
  local height = buf.height - c.top
  local body = buf:sub(0, c.top, buf.width, height)
  local place = "mixer:" .. buf.x + x .. ":" .. buf.y + c.top
  c.shown = shown_values(c.part)
  local key = not paw.ui.scene_drawing and key_of(c, buf.height)
  local was = key and kept[place]
  local placed: Placed
  if was and was.key == key and body:put_kept(place, x, 0, c.width - 1, height) then
    for _, h in ipairs(was.hits) do
      body:hit(h.x, h.y, h.w, h.h, h.action)
    end
    placed = was.placed
  else
    local drawn: Drawn
    option_reads:run(function() drawn = fresh(buf, x, c) end)
    if key then
      body:keep(place, x, 0, c.width - 1, height)
      kept[place] = {key = key, placed = drawn.placed, hits = drawn.hits}
    end
    placed = drawn.placed
  end
  if placed.rows > 0 then
    live_marks(body, placed)
  end
  paw.ui.paint("mixer", "strip", {buf = body, x = x, y = 0, width = placed.w, height = height, part = placed.id})
  paw.ui.paint(
    "mixer",
    "strip_foot",
    {buf = body, x = x + 1, y = placed.fader + placed.rows, width = placed.w - 1, part = placed.id}
  )
  local out = moved(placed, c.top)
  out.y = out.fader
  return out
end

--- Draw the column of a lane strip at `x` of the mixer's body `buf`: the
--- name of its lane on a plate in the colour of its part, the part that
--- it plays into, the meters, the fader, the pan and its mute and solo.
--- Each piece is a hit region with the node of the strip (`hit.node`).
function M.draw_lane(buf: Buf, x: integer, c: LaneColumn): Placed
  M.draws = M.draws + 1
  local g = paw.draw.g
  local node = c.node
  local w = c.width - 1
  local area = buf.height - c.top
  local body = buf:sub(0, c.top, buf.width, area)
  local function on(kind: string, flag?: string): Hit
    return {kind = kind, part = c.part.id, node = node.id, flag = flag}
  end
  body:fill(x, 0, w, area, " ", c.selected and "PartHeaderSel" or "PartHeader")
  body:hit(x, 0, w, area, on("strip"))
  local hue = paw.draw.part_hue(c.part)
  local chip: contracts.ChipMark = {
    text = node.name:match("[^/]*$"),
    style = c.selected and hue.title_cur or hue.plate,
    selected = c.selected,
    color = paw.draw.part_colour(c.part),
  }
  body:mark("chip", x, 0, w, 1, chip)
  if buf.height >= 14 then
    body:text(x + 1, 1, util.fit(g.out .. " " .. c.part.name, w - 1), "PartInfo")
  end
  local y = M.above_fader(buf.height)
  local rows = math.max(1, area - y - 4)
  local volume = node.gain or 0
  body:hit(x, y, w, rows, on("fader"))
  local fader: contracts.FaderMark = {
    at = M.fader_position(volume),
    zero = M.fader_position(0),
    value = volume,
    selected = c.selected,
  }
  body:mark("fader", x + math.floor(w / 2), y, 3, rows, fader)
  local pan_w = math.min(7, w - 1)
  local placed: Placed = {
    x = x,
    w = w,
    id = node.id,
    fader = y,
    rows = rows,
    vol = y + rows + 1,
    pan = y + rows + 2,
    pan_w = pan_w,
    chips = y + rows + 3,
    chip_gap = w >= 8 and 1 or 0,
    flags = {"mute", "solo"},
  }
  live_marks(body, placed)
  local vol = paw.draw.db_text(volume)
  body:hit(x, placed.vol, w, 1, on("volume"))
  local label: contracts.LabelMark = {
    text = vol,
    style = c.selected and "Bright" or "PartInfo",
    tone = c.selected and "text" or "text_2",
  }
  body:mark("label", x + w - #vol, placed.vol, #vol, 1, label)
  local knob: contracts.KnobMark = {value = node.pan or 0, hit = on("pan")}
  body:mark("knob", x + 1, placed.pan, pan_w, 1, knob)
  for i, look in ipairs({{"M", "Mute", "mute", node.mute}, {"S", "Solo", "solo", node.solo}}) do
    local switch: contracts.SwitchMark = {
      letter = look[1] as string,
      on = look[4] == true,
      style = look[2] as string,
      tone = look[3] as string,
      hit = on("flag", look[3] as string),
    }
    body:mark("switch", x + 1 + (i - 1) * (1 + placed.chip_gap), placed.chips, 1, 1, switch)
  end
  local out = moved(placed, c.top)
  out.y = out.fader
  return out
end

--- Mark the row of the strip the cursor is on (`j` `k` move it), in the
--- groups of `groups`: a mark on the strip's left edge beside the row, or
--- the chip itself lit. A row the strip has no room to show is named in
--- the title bar alone.
function M.mark_row(buf: Buf, p: Placed, row: Row, groups: types.MixerRowMark)
  local g = paw.draw.g
  local y: integer
  if row.kind == "insert" and p.devices then
    y = p.devices + math.min(row.index, p.slots) - 1
  elseif row.kind == "send" and p.sends and row.index <= 2 then
    y = p.sends + row.index - 1
  elseif (row.kind == "insert" or row.kind == "send") and p.compact then
    y = p.compact
  elseif row.kind == "volume" then
    y = p.vol
  elseif row.kind == "pan" then
    y = p.pan
  end
  if y then
    buf:fill(p.x + 1, y, p.w - 1, 1, nil, groups.line)
    buf:text(p.x, y, g.mark, groups.mark)
    return
  end
  if row.kind == "toggle" then
    for i, flag in ipairs(p.flags or {}) do
      if flag == row.field then
        buf:fill(p.x + 1 + (i - 1) * (1 + p.chip_gap), p.chips, 1, 1, nil, groups.switch)
      end
    end
  end
end

return M
