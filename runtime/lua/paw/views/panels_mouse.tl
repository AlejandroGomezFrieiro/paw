-- The pointer in the mixer and the devices view: faders,
-- pans, sends and parameters dragged and buttons clicked,
-- as in the window, through `paw.frontend.act`. A
-- control follows the pointer as it moves; moves of one control close
-- together are one undo step.
local type contracts = require("paw.contracts")
local type types = require("paw.types")
local type InspectorView = require("paw.views.inspector")
local type MixerView = require("paw.views.mixer")
local api = paw.api
local gestures = require("paw.gestures")
local songmaster = require("paw.songmaster")
local util = paw.util
local mouse = paw.mouse
local menus = require("paw.mouse_menus")
local A = gestures.act

local type MouseEvent = contracts.MouseEvent
local type Rect = types.Rect
local type Gesture = function(self: contracts.View, e: MouseEvent): boolean

--- What the curve editor adds to the gestures (paw/views/curve.lua).
local record MoreActs
  automate_param: function(device: integer, key: string)
end

local function screen(e: MouseEvent): contracts.MenuOptions
  return {x = e.x + (e.view_x or 0), y = e.y + (e.view_y or 0)}
end

--- Drag a value: `set(start, d)` is called as the pointer moves, with the
--- value when the button went down. A fader or a pan held writes
--- automation in touch mode for as long as it is held.
local function drag(
  e: MouseEvent, get: function(): number, set: function(start: number, d: MouseEvent), part?: integer, target?: string
)
  local start = get()
  if target then
    A.hold(part, target, 0, "", true)
  end
  local function let_go()
    if target then
      A.hold(part, target, 0, "", false)
    end
  end
  mouse.grab(e, {drag = function(d: MouseEvent) set(start, d) end, up = let_go, cancel = let_go})
end

-- The mixer ------------------------------------------------------------------------------

local mixer = paw.ui.views:get("mixer") as MixerView
local fader_position, fader_volume = mixer.fader_position, mixer.fader_volume

local function draw_db(volume: number): string
  return paw.draw.db_text(volume) .. " dB"
end

--- Where the pointer is along a row of cells, from 0 at the first to 1 at
--- the last: a terminal gives the cell, a window the point in it.
local function along(x: number, rect: Rect, fine: boolean): number
  local at = x - rect.x - (fine and 0.5 or 0)
  return util.clamp(at / math.max(1, rect.w - 1), 0, 1)
end

--- A piece of the column of a lane strip (`hit.node`): as on a part's
--- column, the wheel and a drag move the fader, a drag the pan, a click
--- switches, a double click puts the fader or the pan back, and a press
--- puts the cursor on the column. Moves of one control close together
--- are one undo step, and a drag says where it ended when it lets go.
local function lane_gesture(e: MouseEvent)
  local h = e.hit
  local id = h.node
  local rows = require("paw.mixer_rows")
  local set = rows.lane_set
  local function node(): types.GraphNode
    return api.node_get(id)
  end
  local function gain(db: number, quiet?: boolean)
    db = util.clamp(db, -120, 24)
    set(id, {gain = db}, not quiet and "volume " .. draw_db(db) or nil)
  end
  local function pan(p: number, quiet?: boolean)
    p = util.clamp(util.round(p, 0.01), -1, 1)
    set(id, {pan = p}, not quiet and string.format("pan %+.2f", p) or nil)
  end
  local function held(get: function(): number, move: function(start: number, d: MouseEvent), say: function())
    local start = get()
    mouse.grab(e, {drag = function(d: MouseEvent) move(start, d) end, up = say})
  end
  local step, sideways = mouse.wheel(e)
  if step then
    if sideways or mouse.has(e, "S") then
      paw.cursor.move_part(step)
    else
      gain(util.fader_db(node().gain, node().gain - step))
    end
    return
  end
  if e.kind == "move" then
    return mouse.hint(
      rows.lane_name(id) .. " · " .. draw_db(node().gain) .. " · drag the fader or the pan · double click resets"
    )
  end
  if e.kind ~= "down" or e.button ~= "left" then
    return
  end
  paw.cursor.set_part(h.part)
  mixer.lane_strip = id
  local kind = h.kind
  local function said_gain()
    gain(node().gain)
  end
  if kind == "fader" then
    if e.double then
      return gain(0)
    end
    local tall = e.rect.h
    return held(
      function(): number return fader_position(node().gain) end,
      function(start: number, d: MouseEvent)
        local per = (mouse.has(d, "S") and 0.25 or 1) / math.max(1, tall - 1)
        gain(fader_volume(start - d.dy * per), true)
      end,
      said_gain
    )
  elseif kind == "volume" then
    if e.double then
      return gain(0)
    end
    return held(
      function(): number return node().gain end,
      function(start: number, d: MouseEvent) gain(start + d.dx * (mouse.has(d, "S") and 0.1 or 1), true) end,
      said_gain
    )
  elseif kind == "pan" then
    if e.double then
      return pan(0)
    end
    local rect, fine = e.rect, e.fine
    local function pan_at(d: MouseEvent): number
      return along(d.x, rect, fine) * 2 - 1
    end
    pan(pan_at(e), true)
    return held(
      function(): number return 0 end,
      function(_: number, d: MouseEvent) pan(pan_at(d), true) end,
      function() pan(node().pan) end
    )
  elseif kind == "flag" then
    local n = node()
    local on = not (h.flag == "mute" and n.mute or h.flag == "solo" and n.solo)
    local patch: types.NodeChanges = h.flag == "mute" and {mute = on} or {solo = on}
    set(id, patch, h.flag == "mute" and (on and "muted" or "unmuted") or (on and "soloed" or "unsoloed"))
  end
end

-- Every part of a strip (paw/views/mixer_strip.tl marks them) answers the
-- pointer the same in the terminal and in a window: the wheel moves the
-- fader (with Shift, or sideways, the strips), a move says what is there, a
-- right click opens the part's menu, a press puts the cursor on the part.
local function strip_gesture(_: contracts.View, e: MouseEvent): boolean
  local h = e.hit
  if h.node then
    return lane_gesture(e)
  end
  local id = h.part
  local step, sideways = mouse.wheel(e)
  if step then
    if sideways or mouse.has(e, "S") then
      -- The strips scroll with the part the cursor is on.
      paw.cursor.move_part(step)
    else
      A.set_volume(id, api.part_get(id).volume - step)
    end
    return
  end
  if e.kind == "move" then
    local t = api.part_get(id)
    if h.kind == "peak" then
      return mouse.hint("the loudest of late · click to put out the clip light")
    end
    if h.kind == "output" then
      return mouse.hint(t.name .. " plays into " .. paw.frontend.routing(id).output .. " · click to choose another")
    end
    return mouse.hint(
      t.name
        .. " · "
        .. draw_db(t.volume)
        .. " · drag the fader or the pan · double click resets · right click for more"
    )
  end
  if e.kind ~= "down" then
    return
  end
  mixer.lane_strip = nil
  if not songmaster.is(id) then
    paw.cursor.set_part(id)
  end
  if e.button == "left" and h.kind == "peak" then
    paw.draw.clear_peak(id)
    return
  end
  if e.button == "left" and h.kind == "output" then
    paw.commands.exec("part.output")
    return
  end
  if e.button == "right" then
    if songmaster.is(id) then
      return
    end
    return mouse.grab(
      e,
      {
        up = function(u: MouseEvent)
          if not u.moved then
            paw.ui.menu(menus.part(id), screen(e))
          end
        end,
      }
    )
  end
  if e.button ~= "left" then
    return
  end
  local kind = h.kind
  if kind == "fader" then
    if e.double then
      return A.set_volume(id, 0)
    end
    local rows = e.rect.h
    return drag(
      e,
      function(): number return fader_position(api.part_get(id).volume) end,
      function(start: number, d: MouseEvent)
        local per = (mouse.has(d, "S") and 0.25 or 1) / math.max(1, rows - 1)
        A.set_volume(id, fader_volume(start - d.dy * per))
      end,
      id,
      "volume"
    )
  elseif kind == "volume" then
    if e.double then
      return A.set_volume(id, 0)
    end
    return drag(
      e,
      function(): number return api.part_get(id).volume end,
      function(start: number, d: MouseEvent) A.set_volume(id, start + d.dx * (mouse.has(d, "S") and 0.1 or 1)) end,
      id,
      "volume"
    )
  elseif kind == "pan" then
    if e.double then
      return A.set_pan(id, 0)
    end
    local rect, fine = e.rect, e.fine
    local function pan_at(d: MouseEvent): number
      return along(d.x, rect, fine) * 2 - 1
    end
    A.set_pan(id, pan_at(e))
    return drag(
      e, function(): number return 0 end, function(_: number, d: MouseEvent) A.set_pan(id, pan_at(d)) end, id, "pan"
    )
  elseif kind == "flag" then
    A.toggle(id, h.flag)
  elseif kind == "insert" then
    if (api.part_get(id).devices or {})[h.index] then
      A.pick_device(id, h.index)
    end
  elseif kind == "send" then
    local send = (api.part_get(id).sends or {})[h.index]
    if not send then
      return
    end
    return drag(
      e,
      function(): number return send.level end,
      function(start: number, d: MouseEvent)
        A.set_send(id, h.index, start + d.dx * (mouse.has(d, "S") and 0.1 or 1))
      end
    )
  end
end

mixer.gestures = {
  strip = strip_gesture,
  fader = strip_gesture,
  volume = strip_gesture,
  pan = strip_gesture,
  flag = strip_gesture,
  insert = strip_gesture,
  send = strip_gesture,
  peak = strip_gesture,
  output = strip_gesture,
}

-- The devices view ---------------------------------------------------------------------

local devices = paw.ui.views:get("inspector") as InspectorView

--- A menu of the window's (paw/window_menus.tl) at the pointer, on the
--- button's release.
local function menu_at(e: MouseEvent, kind: string, args: {integer})
  local items = require("paw.window_menus").items(kind, args)
  if #items == 0 then
    return
  end
  return mouse.grab(
    e,
    {
      up = function(u: MouseEvent)
        if not u.moved then
          paw.ui.menu(items, screen(e))
        end
      end,
    }
  )
end

--- Where along a slider of `bar` columns from the left of its region the
--- pointer is, from 0 to 1: the middle of a terminal's cell, a window's
--- point.
local function on_bar(x: number, rect: Rect, bar: integer, fine: boolean): number
  return util.clamp((x - rect.x + (fine and 0 or 0.5)) / math.max(1, bar), 0, 1)
end

--- What the pointer says over each part of the panel.
local device_hints: {string: string} = {
  row = "click chooses the row · right click: automate a parameter, its curve · Ctrl and the wheel nudge a parameter",
  device = "click chooses the device · drag up or down to move it along the chain",
  param = "drag the slider · double click puts it back · Ctrl and the wheel nudge it",
  power = "on or off: bypass the device",
  preset = "the presets of the device: choose one, or save one",
  outputs = "where the further outputs of the device play",
  sidechain = "the part the device listens to (side-chain)",
  up = "move the device up the chain",
  down = "move the device down the chain",
  remove = "remove the device",
  editor = "show or hide the plugin's own window",
  status = "click to bring the plugin back",
  automate = "automate: a lane for this parameter, with a point at its value",
  learn = "learn: move a knob of a MIDI controller, and it moves this parameter from then on",
  add = "add a device or a plugin to the part (a)",
  output = "the part this one plays into; a bus or a group takes several",
  send_add = "send: also feed this part's sound to another, a reverb for one",
  send = "drag the level of the send · double click: 0 dB",
  send_pre = "before the fader: the send keeps its level when the fader moves",
  send_remove = "remove the send",
}

--- Choose a row of the panel, as `j` `k` do.
local function choose(index: integer)
  devices:set_row(index)
end

--- Every part of the panel (paw/views/devices.lua marks them) answers the
--- pointer the same in the terminal and in a window: the wheel moves the
--- row (with Ctrl over a parameter, the parameter), a move says what is
--- there, a press does what the part is for.
local function device_gesture(view: contracts.View, e: MouseEvent): boolean
  local self = view as InspectorView
  local h = e.hit
  local step = mouse.wheel(e)
  if step then
    if mouse.has(e, "C") and h.kind == "param" then
      choose(h.index)
      self:adjust(-step)
    else
      self:set_row(self.row + step)
    end
    return
  end
  if e.kind == "move" then
    return mouse.hint(device_hints[h.kind])
  end
  if e.kind ~= "down" then
    return
  end
  local kind, id = h.kind, h.device
  -- A right click on a row: automating a parameter, its fixes and what the
  -- servers say of it.
  if e.button == "right" then
    local row = h.index and self:rows()[h.index]
    if not row or row.picture then
      return
    end
    choose(h.index)
    local uri = row.param and paw.address.param(row.device.id, row.param.key) or paw.address.device(row.device.id)
    local items = row.param and menus.param(row.device.id, row.param.key) or {}
    local lens = menus.lens({uri = uri})
    if #items > 0 and #lens > 0 then
      items[#items + 1] = "-"
    end
    for _, item in ipairs(lens) do
      items[#items + 1] = item
    end
    if #items == 0 then
      return
    end
    return mouse.grab(
      e,
      {
        up = function(u: MouseEvent)
          if not u.moved then
            paw.ui.menu(items, screen(e))
          end
        end,
      }
    )
  end
  if e.button ~= "left" then
    return
  end
  if h.index then
    choose(h.index)
  end
  if kind == "param" then
    if e.double then
      return A.reset_param(id, h.key)
    end
    local row = self:rows()[h.index]
    local rect, fine, part = e.rect, e.fine, row.device.part
    A.set_param(id, h.key, on_bar(e.x, rect, h.bar, fine))
    local start = paw.params.fraction(row.param, api.device_get(id).params[h.key])
    -- Held, it writes automation in touch mode, as a fader does.
    A.hold(part, "param", id, h.key, true)
    local function let_go()
      A.hold(part, "param", id, h.key, false)
    end
    return mouse.grab(
      e,
      {
        drag = function(m: MouseEvent)
          if mouse.has(m, "S") then
            A.set_param(id, h.key, util.clamp(start + m.dx / (h.bar * 8), 0, 1))
          else
            A.set_param(id, h.key, on_bar(m.x, rect, h.bar, fine))
          end
        end,
        up = let_go,
        cancel = let_go,
      }
    )
  elseif kind == "device" then
    -- Dragged up or down the panel, the device goes before the device of
    -- the row it is let go on (after the last, below them).
    -- The heading's row in the view is its region's; the title is row 0.
    local top = e.rect.y
    return mouse.grab(
      e,
      {
        up = function(u: MouseEvent)
          if not u.moved then
            return
          end
          local rows = self:rows()
          local target = rows[self.scroll + math.floor(top + u.dy + 0.5)]
          local d = api.device_get(id)
          local index = target and target.device.index or #api.part_get(d.part).devices + 1
          if target and target.device.id ~= id and target.device.index > d.index then
            index = index + 1
          end
          if index ~= d.index then
            A.place_device(id, index, mouse.has(u, "C"))
          end
        end,
      }
    )
  elseif kind == "power" then
    A.toggle_bypass(id)
  elseif kind == "preset" then
    return menu_at(e, "preset", {id})
  elseif kind == "outputs" or kind == "sidechain" then
    return menu_at(e, kind, {id})
  elseif kind == "up" or kind == "down" then
    A.move_device(id, kind == "up" and -1 or 1)
  elseif kind == "remove" then
    api.device_remove(id)
  elseif kind == "editor" then
    api.device_editor(id)
  elseif kind == "status" then
    if h.status == "offline" then
      A.toggle_offline(id)
    else
      A.restart_device(id)
    end
  elseif kind == "automate" then
    (A as MoreActs).automate_param(id, h.key)
  elseif kind == "learn" then
    paw.commands.exec("learn.param " .. id .. " " .. h.key)
  elseif kind == "add" then
    paw.commands.exec("device.add")
  elseif kind == "output" then
    return menu_at(e, "output", {h.part})
  elseif kind == "send_add" then
    return menu_at(e, "send", {h.part})
  elseif kind == "send" then
    if e.double then
      return A.set_send(h.part, h.index, 0)
    end
    local rect, fine = e.rect, e.fine
    local function level(x: number): number
      return on_bar(x, rect, h.bar, fine) * 66 - 60
    end
    A.set_send(h.part, h.index, level(e.x))
    return mouse.grab(e, {drag = function(m: MouseEvent) A.set_send(h.part, h.index, level(m.x)) end})
  elseif kind == "send_pre" then
    A.set_send(h.part, h.index, nil, not api.part_get(h.part).sends[h.index].pre)
  elseif kind == "send_remove" then
    A.remove_send(h.part, h.index)
  end
end

local device_gestures: {string: Gesture} = {}
for kind in pairs(device_hints) do
  device_gestures[kind] = device_gesture
end
devices.gestures = device_gestures
