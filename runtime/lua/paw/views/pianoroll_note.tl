local util = require("paw.util")
local music = require("paw.music")
local lanes = require("paw.editor.lanes")
local noteline = require("paw.editor.noteline")
local note_data = require("paw.note_data")
local strip = require("paw.views.pianoroll_strip")
local controls = require("paw.editor.controls")
local roll_draw = require("paw.roll_draw")
local written = require("paw.written")
local type types = require("paw.types")
local type objects = require("paw.objects")
local type contracts = require("paw.contracts")
local type Roll = require("paw.views.pianoroll")
local type RollClips = require("paw.roll_clips")

local type Lane = contracts.EditorLane
local type Context = lanes.Context
local type PianoRoll = Roll.PianoRoll
local type Layer = Roll.Layer
local type Portion = RollClips.Portion

local view = paw.ui.views:get("pianoroll") as PianoRoll

--- The data of one note in the piano roll: the note lanes (the note's own
--- pitch bend in cents, its pressure, its controllers), each the curve of
--- the note at the cursor over the time of the note; the note line, the
--- fields of that note; `gX`, `:note.set`, and the line of the bent pitch
--- over the rows of pitch. A note lane takes the keys of the curve editor,
--- and `h` `l` `w` `b` `e` of its own: they stay inside the note, and `w`
--- after the last move of a note goes to the next note.
local record M
  --- The note at the cursor in any clip edited, with its place and clip.
  note_here: function(): types.Note, integer, Portion
end

local EPS = 1e-9

--- The kind of move that a note lane shows, by the kind of the lane.
local CONTROL: {string: types.ControlType} = {pitch = "bend", touch = "pressure", note_cc = "cc"}

--- The note under the cursor, its start in the beats of its own clip, its
--- place there and its clip.
function M.note_here(): types.Note, integer, Portion
  local note, place, portion = view:note_at(view.pitch, view:beat())
  if not place then
    return nil
  end
  note.start = note.start - portion.offset
  return note, place, portion
end

--- The curve control of the singer of the roll's clip that the lane
--- `lane` of kind `producer` shows, and the singer.
local function producer_curve(lane: Lane): contracts.ProducerControl, controls.Singer
  local clip = view:clip()
  local singer = clip and controls.singer(clip:get())
  return singer and controls.curve(singer, lane.number), singer
end

--- The type of the moves that the lane `lane` shows, and their number
--- for a controller (nil for the other types).
local function move_of(lane: Lane): types.ControlType, integer
  if lane.kind == "producer" then
    local c = producer_curve(lane)
    if not c then
      return nil
    end
    return c.move, c.move == "cc" and c.number or nil
  end
  return CONTROL[lane.kind], lane.kind == "note_cc" and lane.number or nil
end

--- The moves of `note` that the lane `lane` shows, in time order.
local function moves(lane: Lane, note: types.Note, portion: Portion, info?: types.Clip): {types.Control}
  local out: {types.Control} = {}
  local kind, number = move_of(lane)
  if not kind then
    return out
  end
  local mine = portion.clip.id == (info and info.id) and info or nil
  local all = strip.all_controls(portion.clip, mine)
  for _, c in ipairs(note_data.own(all, note, roll_draw.owners_of(portion.clip, mine))) do
    if c.type == kind and (number == nil or c.number == number) then
      out[#out + 1] = c
    end
  end
  return out
end

--- The address of the curve of the lane over `note` of the clip of `portion`.
local function curve_of(lane: Lane, note: types.Note, portion: Portion): string
  local kind, number = move_of(lane)
  return string.format(
    "%s/control/%s%s#key=%d&from=%.17g&to=%.17g&note=%d",
    paw.address.clip(portion.id),
    kind,
    number and "/" .. number or "",
    note.pitch - (rawget(portion.clip as {string: integer}, "shift") or 0),
    note.start,
    note.start + note.length,
    note.id
  )
end

--- The value of the moves `list` at `beat` (of the clip): the last move
--- at or before it, the rest of the wheel (0) for a bend before its first.
local function value_at(list: {types.Control}, beat: number, kind: types.ControlType): number
  local value: number = kind == "bend" and 0 or nil
  for _, c in ipairs(list) do
    if c.start > beat + EPS then
      break
    end
    value = c.value
  end
  return value
end

--- The value of a lane as a fraction of its height: a bend between the
--- most cents of the curve each way, else 0 to 1.
local function fraction(kind: types.ControlType, value: number, reach: number): number
  if kind == "bend" then
    return (value / reach + 1) / 2
  end
  return value
end

--- How far a bend lane reaches each way: 100 cents at least, else the
--- largest bend of the note in whole hundreds of cents.
local function reach_of(list: {types.Control}): number
  local most = 100
  for _, c in ipairs(list) do
    most = math.max(most, math.abs(note_data.cents(c.value)))
  end
  return math.ceil(most / 100) * 100 / (note_data.BEND_RANGE * 100)
end

local NO_NOTE = noteline.NO_NOTE

--- A note lane: the edges of the note at the cursor on the first row, and
--- under them its curve, a dot at each move. With the keys, the cursor at
--- its beat and value. Gives the value at the cursor.
local function draw_note_lane(ctx: Context): string
  local buf, rows = ctx.buf, ctx.rows
  local note, _, portion = M.note_here()
  if not note then
    buf:text(0, 0, util.fit(NO_NOTE, ctx.width), "Faint")
    return nil
  end
  local glyph = paw.draw.g
  local ascii = paw.opt.ascii
  local offset = portion.offset
  local x0, x1 = ctx.axis:range(note.start + offset, note.start + note.length + offset)
  x1 = math.max(x0 + 1, x1)
  local name = "of " .. music.name(note.pitch)
  if x0 > #name then
    buf:text(x0 - #name - 1, 0, name, "Faint")
  end
  buf:text(x0, 0, ascii and "[" or "┌", ctx.hue.fg)
  if x1 - x0 > 2 then
    buf:fill(x0 + 1, 0, x1 - x0 - 2, 1, ascii and "-" or "─", ctx.hue.fg)
  end
  buf:text(x1 - 1, 0, ascii and "]" or "┐", ctx.hue.fg)
  local kind = move_of(ctx.lane)
  local list = moves(ctx.lane, note, portion, ctx.info)
  local reach = reach_of(list)
  local plot = math.max(1, rows - 1)
  local function row_of(value: number): integer
    local f = util.clamp(fraction(kind, value, reach), 0, 1)
    return math.min(rows - 1, (rows > 1 and 1 or 0) + math.floor((1 - f) * (plot - 1) + 0.5))
  end
  local at = 1
  local value: number = kind == "bend" and 0 or nil
  for x = x0, x1 - 1 do
    local _, to = ctx.axis:cell_span(x)
    local here = false
    while list[at] and list[at].start + offset < to - EPS do
      value, here, at = list[at].value, true, at + 1
    end
    if value and rows > 1 then
      buf:text(x, row_of(value), here and (ascii and "o" or glyph.point) or (ascii and "-" or "─"), ctx.hue.fg)
    end
  end
  local now = value_at(list, ctx.cursor - offset, kind)
  if ctx.focused then
    local cx = ctx.axis:x_of(ctx.cursor)
    if cx >= 0 and cx < ctx.width then
      buf:fill(cx, row_of(now or 0), 1, 1, nil, paw.keymap.mode == "i" and "InsertCursor" or "RollCursor")
    end
  end
  return now and note_data.format(kind, now) or nil
end

--- The address of a note lane's curve: the curve of the note at the cursor.
local function note_curve(lane: Lane): string
  local note, _, portion = M.note_here()
  return note and curve_of(lane, note, portion) or nil
end

--- `K` in a note lane: the note, its value at the cursor, whether a move is
--- there, and how many moves it has of the lane.
local function describe_note_lane(lane: Lane): contracts.Description
  local lines: contracts.Description = {only = true, title = lanes.label(lane)}
  local note, _, portion = M.note_here()
  if not note then
    lines[#lines + 1] = "  " .. NO_NOTE
    return lines
  end
  local kind = move_of(lane)
  local list = moves(lane, note, portion)
  local beat = view:beat() - portion.offset
  local start = portion.clip.start + note.start
  lines[#lines + 1] = string.format(
    "  the note %s from %s, %s", music.name(note.pitch), paw.time.format(start), note_data.beats(note.length)
  )
  local value = value_at(list, beat, kind)
  lines[#lines + 1] = value
    and string.format(
      "  %s at %s", note_data.format(kind, value), paw.time.format(portion.clip.start + beat)
    ) or string.format("  no move before %s", paw.time.format(portion.clip.start + beat))
  local here = false
  for _, c in ipairs(list) do
    here = here or math.abs(c.start - beat) < 1e-6
  end
  lines[#lines + 1] = here and "  a move at the cursor: `+` `-` change it, `x` removes it"
    or "  no move at the cursor: `o` adds one"
  lines[#lines + 1] = string.format("  %d move%s on the note", #list, #list == 1 and "" or "s")
  return lines
end

lanes.define(
  {
    name = "pitch",
    over = "note",
    label = function(): string return "Pitch bend of the note" end,
    short = function(): string return "pitch" end,
    draw = draw_note_lane,
    describe = describe_note_lane,
    curve = note_curve,
    scope = "pianoroll.lane.note",
  }
)
lanes.define(
  {
    name = "touch",
    over = "note",
    label = function(): string return "Pressure of the note" end,
    short = function(): string return "touch" end,
    draw = draw_note_lane,
    describe = describe_note_lane,
    curve = note_curve,
    scope = "pianoroll.lane.note",
  }
)
lanes.define(
  {
    name = "note_cc",
    over = "note",
    label = function(lane: Lane): string return "CC " .. lane.number .. " of the note" end,
    short = function(lane: Lane): string return "n" .. lane.number end,
    choices = function(_: objects.Clip): {Lane}
      local out: {Lane} = {}
      for n = 0, 127 do
        out[#out + 1] = {kind = "note_cc", number = n}
      end
      return out
    end,
    draw = draw_note_lane,
    describe = describe_note_lane,
    curve = note_curve,
    scope = "pianoroll.lane.note",
  }
)

--- A lane for each curve of the singer `singer`.
local function curves_of(singer: controls.Singer): {Lane}
  local out: {Lane} = {}
  for n in ipairs(singer and controls.controls(singer, "curve") or {}) do
    out[#out + 1] = {kind = "producer", number = n}
  end
  return out
end

lanes.define(
  {
    name = "producer",
    over = "note",
    label = function(lane: Lane): string
      local c, singer = producer_curve(lane)
      if not c then
        return "A curve of the producer (none here)"
      end
      return string.format("%s of the note (%s%s)", c.label or c.key, singer.name, c.unit and ", " .. c.unit or "")
    end,
    short = function(lane: Lane): string
      local c = producer_curve(lane)
      return c and (c.label or c.key):sub(1, 4) or "prod"
    end,
    choices = function(clip: objects.Clip): {Lane} return curves_of(clip and controls.singer(clip:get())) end,
    used = function(clip: objects.Clip): {Lane} return curves_of(controls.singer(clip:get())) end,
    draw = function(ctx: Context): string
      if not move_of(ctx.lane) then
        ctx.buf:text(0, 0, util.fit("the clip's singer has no such curve", ctx.width), "Faint")
        return nil
      end
      return draw_note_lane(ctx)
    end,
    describe = describe_note_lane,
    curve = function(lane: Lane): string
      local _, singer = producer_curve(lane)
      if singer and controls.absent(singer) then
        return nil
      end
      return move_of(lane) and note_curve(lane) or nil
    end,
    scope = "pianoroll.lane.note",
  }
)

--- The note line of the window of the roll that has the keys, or nil.
local function note_line(): Lane
  local clip = view:clip()
  local state = clip and view:lanes(clip)
  local lane = state and lanes.focused(state)
  return lane and lane.kind == "note" and lane or nil
end

local function describe_note_line(lane: Lane, _: objects.Clip): contracts.Description
  local note, _, portion = M.note_here()
  return noteline.describe(lane, note, portion and portion.clip)
end

lanes.define(
  {
    name = "note",
    over = "note",
    label = function(): string return "Note line" end,
    short = function(): string return "note" end,
    before = "producer",
    used = function(clip: objects.Clip): {Lane} return controls.singer(clip:get()) and {{kind = "note"}} or {} end,
    here = noteline.here,
    describe = describe_note_line,
    scope = "pianoroll.lane.noteline",
  }
)

--- Make `change` of the note at the cursor, and say it.
local function change_here(change: objects.NoteChangeInput, said: string)
  local note, place, portion = M.note_here()
  if not note then
    return paw.notify(NO_NOTE, "warn")
  end
  local moved = change.pitch ~= nil or change.start ~= nil
  portion.clip:set_note(place, change)
  if moved then
    view:set(change.pitch as integer or note.pitch, (change.start or note.start) + portion.offset)
  end
  paw.notify(said)
end

--- The notes that `:note.set` changes: the notes of the visual selection
--- of the roll, else the note at the cursor; each clip with the places.
local function targets(range: paw.commands.Range): {Portion: {integer}}
  local out: {Portion: {integer}} = {}
  local region = range and range.selection and range.region
  if region then
    for _, portion in ipairs(view:portions()) do
      local _, places = paw.edit.roll.notes(portion.clip, region)
      if #places > 0 then
        out[portion] = places
      end
    end
    return out
  end
  local note, place, portion = M.note_here()
  if note then
    out[portion] = {place}
  end
  return out
end

--- The fields of the notes of the roll's clip: of every note, then of its singer.
local function fields_here(): {note_data.Field}
  return noteline.fields(view:clip())
end

--- The field `key` of the notes of `clip`, or nil.
local function field_named(key: string, clip: objects.Clip): note_data.Field
  for _, f in ipairs(noteline.fields(clip)) do
    if f.key == key then
      return f
    end
  end
  return nil
end

--- The field names, for a message.
local function keys_text(): string
  local names: {string} = {}
  for _, f in ipairs(fields_here()) do
    if not f.readonly then
      names[#names + 1] = f.key
    end
  end
  return table.concat(names, ", ")
end

--- Put the fields that `got` changes into `change`.
local function merge(change: objects.NoteChangeInput, got: objects.NoteChangeInput)
  change.start = got.start or change.start
  change.length = got.length or change.length
  change.pitch = got.pitch or change.pitch
  change.velocity = got.velocity or change.velocity
  change.lyric = got.lyric or change.lyric
  change.meta = got.meta or change.meta
  if got.attr ~= nil then
    change.attr = got.attr
  end
end

local function note_set(ctx: contracts.CommandContext)
  local usage = "`:note.set` takes key=value, with a key of " .. keys_text()
  if #ctx.args > 0 then
    return paw.notify(usage, "error")
  end
  local pairs_given: {{string, string}} = {}
  for key, value in pairs(ctx.args as {string: contracts.CommandArg}) do
    local f = field_named(key, view:clip())
    if not f then
      return paw.notify("a note has no field `" .. key .. "`: " .. keys_text(), "error")
    elseif f.readonly or not f.parse then
      return paw.notify(f.readonly or ("the " .. key .. " cannot be set"), "error")
    end
    pairs_given[#pairs_given + 1] = {key, tostring(value)}
  end
  if #pairs_given == 0 then
    return paw.notify(usage, "error")
  end
  local order: {string: integer} = {}
  for i, f in ipairs(fields_here()) do
    order[f.key] = i
  end
  table.sort(
    pairs_given, function(a: {string, string}, b: {string, string}): boolean return order[a[1]] < order[b[1]] end
  )
  local count = 0
  for portion, places in pairs(targets(ctx.range)) do
    local notes = portion.clip:notes()
    local set: {objects.NoteChangeInput} = {}
    for _, place in ipairs(places) do
      local change: objects.NoteChangeInput = {index = place}
      local note = notes[place]
      for _, kv in ipairs(pairs_given) do
        local f = field_named(kv[1], portion.clip)
        if not (f and f.parse) then
          return paw.notify("the notes of " .. portion.clip.name .. " have no field `" .. kv[1] .. "`", "error")
        end
        local got, why = f.parse(kv[2], note, portion.clip)
        if not got then
          return paw.notify(kv[1] .. ": " .. why, "error")
        end
        merge(change, got)
        note.meta = got.meta or note.meta
      end
      set[#set + 1] = change
    end
    portion.clip:edit_notes({set = set})
    count = count + #places
  end
  if count == 0 then
    return paw.notify(NO_NOTE, "warn")
  end
  local keys: {string} = {}
  for _, kv in ipairs(pairs_given) do
    keys[#keys + 1] = kv[1]
  end
  paw.notify(string.format("set %s of %d note%s", table.concat(keys, " and "), count, count == 1 and "" or "s"))
end

--- The completion of `:note.set`: the keys of the fields, and after `=`
--- the value of the note at the cursor.
local function complete_note_set(_: string, info: paw.commands.Info): {contracts.CompleteCandidate}
  local out: {contracts.CompleteCandidate} = {}
  local word = info and info.word or ""
  local key = word:match("^([%w_]+)=")
  if key then
    local note, _, portion = M.note_here()
    local f = note and field_named(key, portion.clip)
    if f and note then
      out[1] = {text = key .. "=" .. f.text(note, portion.clip), desc = f.label}
    end
    return out
  end
  for _, f in ipairs(fields_here()) do
    if not f.readonly and f.key:sub(1, #word) == word then
      out[#out + 1] = {text = f.key .. "=", desc = f.label}
    end
  end
  return out
end

paw.command(
  "note.set",
  note_set,
  {
    range = true,
    complete = complete_note_set,
    desc = "Set fields of the note at the cursor, or of the chosen notes: :note.set velocity=90 lyric=la",
  }
)

local map = paw.keymap.set
local motion = {motion = true}

--- The note lane `pitch` of the window: added if it is not there, then focused.
local function focus_pitch_lane()
  if not M.note_here() then
    return paw.notify("no note under the cursor: `gX` shows the pitch bend of a note", "warn")
  end
  local state = view:lanes(view:clip())
  local at, new = lanes.add(state, {kind = "pitch"})
  lanes.focus(state, at)
  paw.notify((new and "lane added: " or "lane ") .. lanes.label({kind = "pitch"}))
end

map("gX", focus_pitch_lane, {view = "pianoroll", desc = "Focus the pitch bend lane of the note under the cursor"})

local function focused_lane(): Lane
  local state = view:lanes(view:clip())
  return (lanes.focused(state))
end

--- `w` (`dir` 1) and `b`: the next move of the note, else the first move of
--- the next note (its start when it has none); `b` the move before, else
--- the last move of the note before.
local function by_move(dir: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local lane = focused_lane()
    if not lane then
      return
    end
    for _ = 1, ctx.count or 1 do
      local beat = view:beat()
      local note, _, portion = M.note_here()
      local target: number
      if note then
        local list = moves(lane, note, portion)
        local here = beat - portion.offset
        for _, c in ipairs(list) do
          if dir > 0 and c.start > here + EPS and not target then
            target = c.start + portion.offset
          elseif dir < 0 and c.start < here - EPS then
            target = c.start + portion.offset
          end
        end
      end
      if target then
        view:set(view.pitch, target)
      else
        if dir < 0 and note then
          view:set(view.pitch, note.start + portion.offset)
        end
        local tick = view.tick
        view:to_note(dir)
        local next_one, _, there = M.note_here()
        if view.tick == tick or not next_one then
          view:set(view.pitch, beat)
          break
        end
        local list = moves(lane, next_one, there)
        local first = dir > 0 and list[1] or list[#list]
        if first then
          view:set(view.pitch, first.start + there.offset)
        end
      end
    end
  end
end

--- `h` `l` in a note lane: a step of the grid, inside the note.
local function by_step(dir: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local note, _, portion = M.note_here()
    if not note then
      return paw.notify(NO_NOTE, "warn")
    end
    local before = view.tick
    view:move_time(dir, ctx.count or 1)
    local beat = view:beat() - portion.offset
    if beat < note.start - EPS or beat >= note.start + note.length - EPS then
      view:set_tick(before)
      paw.notify(dir > 0 and "the end of the note: `w` goes to the next note" or "the start of the note", "warn")
    end
  end
end

local function nmap(lhs: string, rhs: contracts.KeyFn, desc: string, opts?: paw.keymap.MapOptions)
  local o: paw.keymap.MapOptions = opts or {}
  o.view, o.desc = "pianoroll.lane.note", desc
  map(lhs, rhs, o)
end
nmap("h", by_step(-1), "A grid step earlier, inside the note", motion)
nmap("l", by_step(1), "A grid step later, inside the note", motion)
nmap("<Left>", by_step(-1), "A grid step earlier, inside the note", motion)
nmap("<Right>", by_step(1), "A grid step later, inside the note", motion)
nmap("w", by_move(1), "The next move; after the last, the next note", motion)
nmap("e", by_move(1), "The next move; after the last, the next note", motion)
nmap("b", by_move(-1), "The move before; before the first, the note before", motion)

paw.ui.keybar.set("pianoroll.lane.note", "n", {{"h", "step"}, {"w", "next move"}, {"b", "move before"}})

--- `h` `l` in the note line: the field before or after.
local function by_field(dir: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local lane = note_line()
    if lane then
      local _, _, portion = M.note_here()
      paw.notify("field " .. noteline.step(lane, dir * (ctx.count or 1), portion and portion.clip or view:clip()).key)
    end
  end
end

--- The field of the note line that has the cursor, for the notes of `clip`.
local function field_here(clip: objects.Clip): note_data.Field
  return noteline.field(note_line() or {kind = "note"}, clip)
end

--- What a change of field `f` says: its text, after the name of the field
--- when the text does not start with it.
local function said_of(f: note_data.Field, text: string): string
  if text:sub(1, #f.key) == f.key then
    return text
  end
  return f.key .. " " .. text
end

--- `+` (`dir` 1) and `-` in the note line: a step of the field.
local function step_field(dir: integer): contracts.KeyFn
  return function(ctx: contracts.KeyContext)
    local note, _, portion = M.note_here()
    if not note then
      return paw.notify(NO_NOTE, "warn")
    end
    local f = field_here(portion.clip)
    if f.readonly then
      return paw.notify(f.readonly, "warn")
    elseif not f.step then
      return paw.notify("the " .. f.key .. " has no steps: `c` types it", "warn")
    end
    if written.settle(portion.id) then
      note = M.note_here()
    end
    local change = f.step(note, dir * (ctx.count or 1), portion.clip, view:grid_step())
    local after: types.Note = {
      start = change.start or note.start,
      length = change.length or note.length,
      pitch = change.pitch as integer or note.pitch,
      velocity = change.velocity or note.velocity,
      lyric = note.lyric,
      meta = change.meta or note.meta,
    }
    change_here(change, said_of(f, f.text(after, portion.clip)))
  end
end

--- `~` in the note line: the switch of the field (a record of a producer).
local function toggle_field()
  local note, _, portion = M.note_here()
  if not note then
    return paw.notify(NO_NOTE, "warn")
  end
  local f = field_here(portion.clip)
  if f.readonly then
    return paw.notify(f.readonly, "warn")
  elseif not f.toggle then
    return paw.notify("the " .. f.key .. " has no switch: `h` `l` go to a field with one", "warn")
  end
  local change = f.toggle(note, portion.clip)
  note.meta = change.meta
  change_here(change, said_of(f, f.text(note, portion.clip)))
end

local function type_field()
  local note, _, portion = M.note_here()
  if not note then
    return paw.notify(NO_NOTE, "warn")
  end
  local f = field_here(portion.clip)
  if f.readonly or not f.parse then
    return paw.notify(f.readonly or ("the " .. f.key .. " cannot be typed"), "warn")
  end
  paw.ui.input(
    {prompt = string.format("%s (%s): ", f.key, f.text(note, portion.clip))},
    function(text: string)
      local change, why = f.parse(text, note, portion.clip)
      if not change then
        return paw.notify(f.key .. ": " .. why, "warn")
      end
      change_here(change, f.key .. " " .. text)
    end
  )
end

local function lmap(lhs: string, rhs: contracts.KeyFn, desc: string, opts?: paw.keymap.MapOptions)
  local o: paw.keymap.MapOptions = opts or {}
  o.view, o.desc = "pianoroll.lane.noteline", desc
  map(lhs, rhs, o)
end
lmap("h", by_field(-1), "The field before", motion)
lmap("l", by_field(1), "The field after", motion)
lmap("<Left>", by_field(-1), "The field before", motion)
lmap("<Right>", by_field(1), "The field after", motion)
lmap("w", function(ctx: contracts.KeyContext) view:to_note(1, ctx.count) end, "The next note", motion)
lmap("b", function(ctx: contracts.KeyContext) view:to_note(-1, ctx.count) end, "The note before", motion)
lmap("+", step_field(1), "The field up a step", {role = "main+"})
lmap("-", step_field(-1), "The field down a step", {role = "main-"})
lmap("<C-a>", step_field(1), "The field up by the count", {role = "main+"})
lmap("<C-x>", step_field(-1), "The field down by the count", {role = "main-"})
lmap("c", function() type_field() end, "Type the field")
lmap("~", function() toggle_field() end, "Switch the field on or off")

paw.ui.keybar.set(
  "pianoroll.lane.noteline",
  "n",
  {{"h", "field"}, {"+", "up"}, {"-", "down"}, {"c", "type"}, {"~", "switch"}, {"w", "next note"}, {"K", "fields"}}
)

--- While a window shows the lane `pitch`, the pitch that the note at the
--- cursor bends to is a line over the rows of pitch: in each column of the
--- note, on the row of its pitch with the bend there, where the bend
--- reaches half a semitone or more.
view.layer(
  "pitch line",
  30,
  function(L: Layer)
    local state = view:lanes(L.clip)
    if not lanes.find(state, {kind = "pitch"}) then
      return
    end
    local note, _, portion = M.note_here()
    if not note then
      return
    end
    local list = moves({kind = "pitch"}, note, portion, L.data)
    if #list == 0 then
      return
    end
    local offset = portion.offset
    local x0, x1 = L.axis:range(note.start + offset, note.start + note.length + offset)
    local glyph = paw.opt.ascii and "~" or "╌"
    local at, value = 1, 0.0
    for x = math.max(0, x0), math.min(L.width, x1) - 1 do
      local _, until_beat = L.axis:cell_span(x)
      while list[at] and list[at].start + offset < until_beat - EPS do
        value, at = list[at].value, at + 1
      end
      local semis = value * note_data.BEND_RANGE
      if math.abs(semis) >= 0.5 then
        local row = L.row(note.pitch + math.floor(semis + 0.5))
        if row then
          L.roll:fill(x, row, 1, L.per, glyph, "RollBend")
        end
      end
    end
  end
)

--- A motion to the next (`dir` 1) or previous (-1) note of the pitch at
--- the cursor, in any clip edited.
local function to_same_note(dir: integer): function(contracts.KeyContext)
  return function(ctx: contracts.KeyContext)
    local roll = view
    if not roll:clip() then
      return
    end
    local pitch = roll.pitch
    local beat = roll:beat()
    local notes = roll:ordered()
    local found: RollClips.Note
    for _ = 1, ctx.count or 1 do
      local step: RollClips.Note
      for i = dir > 0 and 1 or #notes, dir > 0 and #notes or 1, dir do
        local n = notes[i]
        if n.pitch == pitch and (dir > 0 and n.start > beat + EPS or dir < 0 and n.start < beat - EPS) then
          step = n
          break
        end
      end
      if not step then
        break
      end
      found, beat = step, step.start
    end
    if not found then
      return paw.notify("no other " .. paw.music.name(pitch) .. (dir > 0 and " after it" or " before it"), "warn")
    end
    roll:set(pitch, found.start)
  end
end

map("]n", to_same_note(1), {view = "pianoroll", desc = "The next note of the same pitch", motion = true, jump = true})
map(
  "[n", to_same_note(-1), {view = "pianoroll", desc = "The note of the same pitch before", motion = true, jump = true}
)

return M
