--- What more than one file of the default commands and keys uses.
local type types = require("paw.types")
local type KeymapModule = require("paw.keymap")
local type InspectorView = require("paw.views.inspector")
local util = paw.util
local cursor = paw.cursor
local map = paw.keymap.set

local type Part = paw.Part
local type Clip = paw.Clip

local enum PartField
  "volume"
  "pan"
end

local record M
  type Inspector = InspectorView
  type InspectorRow = InspectorView.Row
  motion: KeymapModule.MapOptions
end

--- The inspector, as the default keys call it.
function M.inspector(): InspectorView
  return paw.ui.views:get("inspector") as InspectorView
end

function M.need_part(): Part
  local part = cursor.part()
  if not part then
    paw.notify("no part selected", "warn")
  end
  return part
end

--- The parts of the selection in the arrange view, or else the part of
--- the cursor: ids, empty when there is no part.
function M.chosen_parts(): {integer}
  local selection = paw.selection.extent()
  if selection and selection.view == "arrange" then
    local rows: {integer} = paw.groups.rows()
    local out: {integer} = {}
    for row = math.max(1, math.floor(selection.r0)), math.floor(selection.r1) do
      if rows[row] then
        out[#out + 1] = rows[row]
      end
    end
    if #out > 0 then
      return out
    end
  end
  local id = cursor.part_id()
  return id and {id} or {}
end

function M.need_clip(): Clip
  local clip = cursor.clip()
  if not clip then
    paw.notify("no clip under the cursor", "warn")
  end
  return clip
end

--- Pan as it is shown, L30 C R25, read back into -100..100.
function M.read_pan(text: string): number, string
  text = text:upper()
  if text == "C" then
    return 0
  end
  local side, n = text:match("^([LR])%s*([%d%.]+)")
  if side then
    return (side == "L" and -1 or 1) * tonumber(n)
  end
  return tonumber((text:match("^([%+%-]?[%d%.]+)")))
end

--- The unit of the parameter `p` as its value `now` shows it: `ms` for
--- `400 ms`. Nil when the value shows no unit.
function M.shown_unit(p: types.ParamInfo, now: number): string
  return paw.params.format(p, now):match("^[%+%-]?[%d%.]+%s*([^%d%s]+)$")
end

--- Read a value of the parameter `p` of the device `device` as it is
--- shown: a choice by name or by the start of its name, or the text that
--- the kernel reads (`paw.api.device_param_parse`: a number with or
--- without a unit). A number with no unit is in `unit`, the unit that the
--- row shows (`shown_unit`), the same rule on each row. When that number
--- is above the range in `unit` but inside it in the parameter's own unit,
--- it is read in its own unit, and the value comes with a note that says
--- so. A number below the range stays in `unit`: 50 on a row of
--- milliseconds is not 50 seconds. Nil and the reason when the text is not
--- a value.
function M.param_reader(device: integer, p: types.ParamInfo, unit?: string): function(string): (number, string)
  local function parse(text: string): number, string
    local ok, value = pcall(paw.api.device_param_parse, device, p.key, text) as (boolean, number)
    if ok then
      return value
    end
    return nil, tostring(value):match("^[^\n]*")
  end
  local function inside(value: number): boolean
    return value >= p.min and value <= p.max
  end
  return function(text: string): number, string
    if #p.choices > 0 then
      local low = text:lower()
      for i, choice in ipairs(p.choices) do
        if tostring(choice):lower() == low then
          return i - 1
        end
      end
      for i, choice in ipairs(p.choices) do
        if tostring(choice):lower():sub(1, #low) == low then
          return i - 1
        end
      end
    end
    local number = text:match("^%s*([%+%-]?[%d%.]+)%s*$")
    if not (unit and number) then
      return parse(text)
    end
    local shown, why = parse(number .. " " .. unit)
    if shown == nil or shown <= p.max or unit == p.unit then
      return shown, why
    end
    local own = parse(number)
    if own == nil or not inside(own) then
      return shown, why
    end
    return own, string.format("read as %s: %s %s is past the range", p.unit, number, unit)
  end
end

local record FieldKind
  unit: string
  read: function(value: number): string
  nudge: function(now: number, by: number): number
  words: function(by: number): string
end

local fields: {PartField: FieldKind} = {
  volume = {
    unit = " dB",
    read = function(value: number): string return paw.draw.db_text(value) end,
    nudge = function(now: number, by: number): number return util.fader_db(now, now + by) end,
    words = function(by: number): string
      return (by > 0 and "up " or "down ") .. string.format("%g", math.abs(by)) .. " dB"
    end,
  },
  pan = {
    unit = "",
    read = function(value: number): string return string.format("%+.2f", value) end,
    nudge = function(now: number, by: number): number return util.clamp(util.round(now + by, 0.01), -1, 1) end,
    words = function(by: number): string
      return (by > 0 and "right " or "left ") .. string.format("%g", util.round(math.abs(by), 0.01))
    end,
  },
}

local function field_of(part: Part, field: PartField): number
  return field == "volume" and part.volume or part.pan
end

--- Change `field` (volume or pan) of the parts `ids`: by `by` from each
--- value, or to `value`. The undo step and the message have the same
--- words, `Bass volume +1.0 dB` for one part and `3 parts volume up 1 dB`
--- for more.
function M.change_parts(ids: {integer}, field: PartField, by?: number, value?: number)
  local kind = fields[field]
  local parts: {Part} = {}
  local wanted: {number} = {}
  for i, id in ipairs(ids) do
    parts[i] = paw.part(id)
    wanted[i] = value or kind.nudge(field_of(parts[i], field), by)
  end
  if #parts == 0 then
    return
  end
  local text: string
  if #parts == 1 then
    text = parts[1].name .. " " .. field .. " " .. kind.read(wanted[1]) .. kind.unit
  elseif by then
    text = #parts .. " parts " .. field .. " " .. kind.words(by)
  else
    text = #parts .. " parts " .. field .. " " .. kind.read(value) .. kind.unit
  end
  paw.api.undo_label(nil)
  paw.api.undo_label(text)
  for i, part in ipairs(parts) do
    if field == "volume" then
      part.volume = wanted[i]
    else
      part.pan = wanted[i]
    end
  end
  local note = paw.lanes.fader_note(ids, field)
  if note then
    paw.notify(text .. ", " .. note, "warn")
  else
    paw.notify(text)
  end
end

function M.amap(lhs: string, rhs: KeymapModule.Rhs, desc: string, opts?: KeymapModule.MapOptions)
  local options: KeymapModule.MapOptions = opts and util.shallow_copy(opts) or {}
  options.view = options.view or "arrange"
  options.desc = options.desc or desc
  map(lhs, rhs, options)
end

M.motion = {motion = true}

return M
