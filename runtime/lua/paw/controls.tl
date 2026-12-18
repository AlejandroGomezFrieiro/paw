-- Controller moves of a MIDI clip, one at a time: the moves of a lane
-- under the piano roll chosen, moved and taken away with the pointer, and
-- drawn as a straight line; and every note and move of a clip as the rows
-- of a list (the event list), each cell changed in place.
--
-- A lane shows one kind of move: `kind` is "bend", "pressure" or "cc"
-- with `number`, moves of the whole channel (not those of one note).
-- Heights in it are fractions, 0 at the bottom; the wheel rests in the
-- middle.
local api = require("paw.api")
local util = require("paw.util")
local music = require("paw.music")
local note_data = require("paw.note_data")
local objects = require("paw.objects")
local options = require("paw.options")
local seats = require("paw.seats")
local time = require("paw.time")
local timegrid = require("paw.timegrid")
local type types = require("paw.types")
local type contracts = require("paw.contracts")

local type Control = types.Control

local record M
  --- A row of the event list: a note or a move, its place in the clip's
  --- notes or moves, and its start in beats from the clip's start.
  record Row
    kind: string
    place: integer
    start: number
    note: types.Note
    control: Control
  end
  --- What the list's columns hold.
  columns: {string}
end

local type Stamps = {integer: integer}

local stamps: Stamps = {}
seats.keep(
  "controls.stamps",
  function(): Stamps return stamps end,
  function(s: Stamps) stamps = s end,
  function(): Stamps return {} end
)

local function stamp_of(clip: integer): integer
  local ok, data = pcall(api.clip_get, clip)
  return ok and data.control_stamp or nil
end

local type SetOf = function(): contracts.Selection
local type ChooseSet = function(refs: {contracts.ObjectRef})

local set_of: SetOf = function(): contracts.Selection return nil end
local choose_set: ChooseSet = function(_: {contracts.ObjectRef}) end

--- Give the module the set of the piano roll: `get()` gives it, and
--- `choose(refs)` makes the moves `refs` (kind `move`) the set, none ending
--- a set of moves.
function M.connect(get: SetOf, choose: ChooseSet)
  set_of, choose_set = get, choose
end

--- True while the places of the moves of `clip` in a set still name the
--- moves that were chosen.
function M.fresh(clip: integer): boolean
  return stamps[clip] ~= nil and stamps[clip] == stamp_of(clip)
end

--- The places of the chosen moves of `clip`, in order: the members of the
--- set of the piano roll.
function M.chosen(clip: integer): {integer}
  local sel = set_of()
  if not (sel and sel.kind == "move" and M.fresh(clip)) then
    return {}
  end
  local out: {integer} = {}
  for _, m in ipairs(sel.members) do
    if m.ref.owner == clip then
      out[#out + 1] = m.ref.id
    end
  end
  table.sort(out)
  return out
end

--- Make the moves at `places` of `clip` the set of the piano roll, the
--- last its primary member. None ends a set of moves.
local function choose(clip: integer, places: {integer})
  stamps[clip] = stamp_of(clip)
  table.sort(places)
  local refs: {contracts.ObjectRef} = {}
  for i, place in ipairs(places) do
    refs[i] = {kind = "move", id = place, owner = clip}
  end
  choose_set(refs)
end

--- True if a move is of the kind of the lane.
function M.is(control: Control, kind: string, number: integer): boolean
  return control.type as string == kind and control.key == nil and (kind ~= "cc" or control.number == number)
end

--- A move's value as a height in the lane, and a height as a value.
function M.fraction(kind: string, value: number): number
  return kind == "bend" and (value + 1) / 2 or value
end

--- A height in the lane, from 0 to 1, as a move's value.
function M.value(kind: string, fraction: number): number
  fraction = util.clamp(fraction, 0, 1)
  return kind == "bend" and fraction * 2 - 1 or fraction
end

--- The step of the editor's note grid: `step` beats, else the step of the
--- note grid of the note editors at the zoom of `paw.opt.note_zoom`.
local function step_of(step: number): number
  return step or timegrid.step("note")
end

--- A beat on the note grid of `step` beats, or unless `free` to the nearest
--- of 960 ticks a beat.
local function snap(beat: number, free: boolean, step: number): number
  if free or not options.opt.snap then
    return math.floor(beat * 960 + 0.5) / 960
  end
  return util.round(beat, step_of(step))
end

local record Entry
  control: Control
  i: integer
end

--- Put a clip's moves back, sorted by time as the core keeps them, and
--- choose those of `marked` (moves of the new list, by identity).
local function store(clip: integer, list: {Control}, marked?: {Control: boolean})
  local order: {Entry} = {}
  for i, control in ipairs(list) do
    order[i] = {control = control, i = i}
  end
  table.sort(
    order,
    function(a: Entry, b: Entry): boolean
      if a.control.start ~= b.control.start then
        return a.control.start < b.control.start
      end
      return a.i < b.i
    end
  )
  local sorted: {Control} = {}
  local places: {integer} = {}
  for i, entry in ipairs(order) do
    sorted[i] = entry.control
    if marked and marked[entry.control] then
      places[#places + 1] = i
    end
  end
  objects.clip(clip):set_controls(sorted as {objects.ControlInput})
  choose(clip, places)
end

--- The places of a set, in any order.
local function places_of(set: {integer: boolean}): {integer}
  local out: {integer} = {}
  for p in pairs(set) do
    out[#out + 1] = p
  end
  return out
end

--- The chosen moves as a set, when `mode` adds to them or toggles them.
local function kept(clip: integer, mode: string): {integer: boolean}
  local set: {integer: boolean} = {}
  if mode == "add" or mode == "toggle" then
    for _, p in ipairs(M.chosen(clip)) do
      set[p] = true
    end
  end
  return set
end

--- Choose one move by its place: `mode` "only", "add" or "toggle".
function M.select(clip: integer, place: integer, mode?: string)
  local set = kept(clip, mode)
  if mode == "toggle" and set[place] then
    set[place] = nil
  else
    set[place] = true
  end
  choose(clip, places_of(set))
end

--- Choose the moves of the lane's kind that a box touches: from `beat0`
--- to `beat1` and from height `low` to `high`, in any order. `mode` as for
--- `select`. Returns how many are chosen.
function M.select_box(
  clip: integer, kind: string, number: integer, beat0: number, low: number, beat1: number, high: number, mode?: string
): integer
  if beat0 > beat1 then
    beat0, beat1 = beat1, beat0
  end
  if low > high then
    low, high = high, low
  end
  local set = kept(clip, mode)
  for place, control in ipairs(objects.clip(clip):controls()) do
    local f = M.fraction(kind, control.value)
    if
      M.is(control, kind, number)
      and control.start >= beat0 - 1e-9
      and control.start <= beat1 + 1e-9
      and f >= low - 1e-9
      and f <= high + 1e-9
    then
      if mode == "toggle" and set[place] then
        set[place] = nil
      else
        set[place] = true
      end
    end
  end
  local out = places_of(set)
  choose(clip, out)
  return #out
end

--- Choose none of the clip's controller moves.
function M.clear(clip: integer)
  choose(clip, {})
end

local HEIGHTS: {string: boolean} = {bend = true, pressure = true, cc = true, registered = true, assignable = true}

--- Move the selected moves `dbeat` later and `dfraction` of the height of
--- the lane up. The first move goes onto the grid unless `free`. The other
--- moves keep their distance from it. No move leaves the clip or the lane.
--- `step` is the step of the editor's note grid in beats.
function M.move(clip: integer, dbeat: number, dfraction: number, free: boolean, step?: number): integer
  local places = M.chosen(clip)
  if #places == 0 then
    return 0
  end
  local c = objects.clip(clip)
  local list = c:controls()
  local first = list[places[1]]
  local by = snap(first.start + (dbeat or 0), free, step) - first.start
  for _, place in ipairs(places) do
    by = util.clamp(by, -list[place].start, c.length - 1e-6 - list[place].start)
  end
  local marked: {Control: boolean} = {}
  for _, place in ipairs(places) do
    local control = list[place]
    local kind = control.type
    control.start = control.start + by
    if HEIGHTS[kind] then
      control.value = M.value(kind, M.fraction(kind, control.value) + (dfraction or 0))
    end
    marked[control] = true
  end
  store(clip, list, marked)
  return #places
end

--- Take the chosen moves away, or those at `places`. Returns how many
--- went.
function M.remove(clip: integer, places?: {integer}): integer
  places = places or M.chosen(clip)
  if #places == 0 then
    return 0
  end
  local gone: {integer: boolean} = {}
  for _, place in ipairs(places) do
    gone[place] = true
  end
  local out: {Control} = {}
  for place, control in ipairs(objects.clip(clip):controls()) do
    if not gone[place] then
      out[#out + 1] = control
    end
  end
  store(clip, out)
  return #places
end

--- Draw a straight line of moves of the kind of the lane, from `beat0` at
--- height `f0` to `beat1` at `f1`. It replaces the moves of that kind
--- between them, with one move on each step of the grid (each 32nd of a
--- beat when `free`), with the two ends. The new moves are then selected.
--- `step` is the step of the editor's note grid in beats.
function M.line(
  clip: integer,
  kind: string,
  number: integer,
  beat0: number,
  f0: number,
  beat1: number,
  f1: number,
  free: boolean,
  step?: number
): integer
  if beat0 > beat1 then
    beat0, f0, beat1, f1 = beat1, f1, beat0, f0
  end
  local c = objects.clip(clip)
  beat0, beat1 = math.max(0, snap(beat0, free, step)), math.min(c.length - 1e-6, snap(beat1, free, step))
  if beat1 < beat0 then
    return 0
  end
  local out: {Control} = {}
  for _, control in ipairs(c:controls()) do
    if not (M.is(control, kind, number) and control.start >= beat0 - 1e-9 and control.start <= beat1 + 1e-9) then
      out[#out + 1] = control
    end
  end
  local spacing = (free or not options.opt.snap) and 1 / 32 or step_of(step)
  local steps = math.max(0, math.floor((beat1 - beat0) / spacing + 1e-6))
  local marked: {Control: boolean} = {}
  local made = 0
  local function add(beat: number)
    local t = beat1 > beat0 and (beat - beat0) / (beat1 - beat0) or 1
    local control: Control = {
      start = beat,
      type = kind as types.ControlType,
      number = kind == "cc" and number or nil,
      value = M.value(kind, f0 + (f1 - f0) * t),
    }
    out[#out + 1], marked[control], made = control, true, made + 1
  end
  for i = 0, steps do
    add(beat0 + i * spacing)
  end
  if beat1 - (beat0 + steps * spacing) > 1e-6 then
    add(beat1)
  end
  store(clip, out, marked)
  return made
end

M.columns = {"time", "kind", "which", "value", "length"}

--- Every note and move of a clip, in time order, as rows of the list: a
--- note `{ kind = "note", place, start, note }`, a move `{ kind = "control",
--- place, start, control }`. Notes come before moves at the same time.
--- Notes and moves hidden by a trim of the clip's edges are left out.
function M.rows(clip: integer): {M.Row}
  local c = objects.clip(clip)
  local length = c.length
  local rows: {M.Row} = {}
  local notes = c:notes()
  for place, n in ipairs(notes) do
    if n.start >= 0 and n.start < length then
      rows[#rows + 1] = {kind = "note", place = place, start = n.start, note = n}
    end
  end
  for place, control in ipairs(c:controls()) do
    if control.start >= 0 and control.start < length then
      rows[#rows + 1] = {kind = "control", place = place, start = control.start, control = control}
    end
  end
  table.sort(
    rows,
    function(a: M.Row, b: M.Row): boolean
      if math.abs(a.start - b.start) > 1e-9 then
        return a.start < b.start
      end
      if a.kind ~= b.kind then
        return a.kind == "note"
      end
      return a.place < b.place
    end
  )
  return rows
end

local function trim(x: number): string
  local text = string.format("%.2f", x):gsub("0+$", ""):gsub("%.$", "")
  return text
end

--- A move's value in the units the list shows it in: seven-bit steps (with
--- the finer part as decimals) for controllers and pressure, -8192 to 8191
--- for the pitch wheel, cents for a note's own bend, the number of a
--- program.
local function shown_value(control: Control): string
  if control.type == "program" then
    return tostring(control.program)
  end
  if control.type == "bend" and control.key then
    return note_data.format("bend", control.value)
  end
  if control.type == "bend" then
    return trim(control.value * 8192)
  end
  return trim(control.value * 127)
end

--- The text of each column of a row, by the names in `M.columns`.
function M.cells(clip: integer, row: M.Row): {string: string}
  local c = api.clip_get(clip)
  local at = time.format(c.start + row.start)
  if row.kind == "note" then
    local n = row.note
    return {
      time = at,
      kind = "note",
      which = music.name(n.pitch),
      value = tostring(n.velocity),
      length = trim(n.length),
    }
  end
  local m = row.control
  local which = ""
  if m.type == "cc" then
    which = tostring(m.number)
  elseif m.type == "registered" or m.type == "assignable" then
    which = m.key and tostring(m.index) or (m.bank or 0) .. ":" .. m.index
  elseif m.type == "program" and m.bank then
    which = "bank " .. m.bank
  end
  if m.key then
    which = music.name(m.key) .. (which ~= "" and " " .. which or "")
  end
  return {time = at, kind = m.type, which = which, value = shown_value(m), length = ""}
end

--- A time as the list writes it, `bar.beat.hundredths` (or `bar.beat`, or
--- `bar`), as beats from the clip's start.
local function parse_time(clip: integer, text: string): number
  local beat, why = note_data.parse_time(text)
  if not beat then
    error(why, 0)
  end
  return beat - api.clip_get(clip).start
end

local function number_of(text: string, what: string): number
  local value = tonumber((text:gsub("^%s*%+?", ""):gsub("%s+$", "")))
  if not value then
    error(what, 0)
  end
  return value
end

local function edit_note(c: objects.Clip, row: M.Row, column: string, text: string)
  local change: objects.NoteChangeInput = {}
  if column == "time" then
    change.start = parse_time(c.id, text)
    if change.start < 0 or change.start >= c.length then
      error("that time is outside the clip", 0)
    end
  elseif column == "which" then
    local spoken: number | string = tonumber(text) or text:gsub("%s", "")
    local ok, pitch = pcall(music.pitch, spoken)
    if not ok or pitch < 0 or pitch > 127 then
      error("a pitch is a name like E4 or a number to 127", 0)
    end
    change.pitch = pitch
  elseif column == "value" then
    change.velocity = math.floor(util.clamp(math.floor(number_of(text, "a velocity is 1 to 127") + 0.5), 1, 127))
  elseif column == "length" then
    change.length = number_of(text, "a length is a number of beats")
    if change.length <= 0 then
      error("a length is above 0", 0)
    end
  end
  c:set_note(row.place, change)
end

--- Change the column `which` of a move: a note's name first makes it the
--- move of that note.
local function edit_which(m: Control, text: string)
  local key, rest = text:match("^%s*([A-Ga-g][#b]?%-?%d+)%s*(.-)%s*$")
  if key then
    m.key = music.pitch(key)
  else
    rest = text
  end
  if m.type == "cc" then
    local n = tonumber(rest)
    if not n or n < 0 or n > 127 then
      error("a control change is numbered 0 to 127", 0)
    end
    m.number = math.floor(n)
  elseif m.type == "registered" or m.type == "assignable" then
    local bank, index_text = rest:match("^(%d+):(%d+)$")
    local index = tonumber(index_text or rest)
    if not index then
      error("a registered or assignable controller is bank:index", 0)
    end
    m.bank, m.index = math.tointeger(tonumber(bank)) or m.bank, math.floor(index)
  end
end

--- Change one cell of a row from text written as the list shows it.
--- Errors say what is wrong.
function M.edit(clip: integer, row: M.Row, column: string, value: string | number)
  local c = objects.clip(clip)
  local text = tostring(value)
  if column == "kind" then
    error("a row's kind stays; delete it and add another", 0)
  end
  if row.kind == "note" then
    return edit_note(c, row, column, text)
  end
  local list = c:controls()
  local m = list[row.place]
  if column == "time" then
    m.start = parse_time(clip, text)
    if m.start < 0 or m.start >= c.length then
      error("that time is outside the clip", 0)
    end
  elseif column == "length" then
    error("a controller move has no length", 0)
  elseif column == "value" then
    if m.type == "bend" and m.key then
      local bend, why = note_data.parse("bend", text)
      if not bend then
        error(why, 0)
      end
      m.value = bend
      c:set_controls(list as {objects.ControlInput})
      return
    end
    local v = number_of(text, "a value is a number")
    if m.type == "program" then
      m.program = math.floor(util.clamp(math.floor(v + 0.5), 0, 127))
    elseif m.type == "bend" then
      m.value = util.clamp(v / 8192, -1, 1)
    else
      m.value = util.clamp(v / 127, 0, 1)
    end
  elseif column == "which" then
    edit_which(m, text)
  end
  c:set_controls(list as {objects.ControlInput})
end

--- Take a row away.
function M.remove_row(clip: integer, row: M.Row)
  local c = objects.clip(clip)
  if row.kind == "note" then
    return c:remove_note(row.place)
  end
  local list = c:controls()
  table.remove(list, row.place)
  c:set_controls(list as {objects.ControlInput})
end

--- Add a move at `start` beats into the clip: of `kind` ("cc" with
--- `number`, "bend", "pressure", "program"), at rest or 0. Returns it.
function M.add(clip: integer, start: number, kind: string, number?: integer): Control
  local c = objects.clip(clip)
  local control: Control = {start = start, type = kind as types.ControlType}
  if kind == "cc" then
    control.number, control.value = number or 1, 0
  end
  if kind == "bend" or kind == "pressure" then
    control.value = 0
  end
  if kind == "program" then
    control.program, control.value = 0, 0
  end
  local list = c:controls()
  list[#list + 1] = control
  c:set_controls(list as {objects.ControlInput})
  return control
end

return M
